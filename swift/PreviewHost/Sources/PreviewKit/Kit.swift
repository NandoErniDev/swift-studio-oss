import AppKit
import Combine
import PreviewCore
import SwiftUI

/// A borderless child window: it moves with the app window and takes real
/// clicks and keys, so SwiftUI handles them the normal way.
final class KitWindow: NSWindow {
    /// Called when the user presses ⌘Q while the preview has the keyboard.
    var onQuit: (() -> Void)?

    override var canBecomeKey: Bool { true }
    // The field editor only blinks the caret in a main window.
    override var canBecomeMain: Bool { true }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if isQuitKey(event), onQuit != nil {
            if event.type == .keyDown {
                onQuit?()
            }
            return true
        }
        return super.performKeyEquivalent(with: event)
    }

    override func keyDown(with event: NSEvent) {
        if isQuitKey(event), onQuit != nil {
            onQuit?()
            return
        }
        super.keyDown(with: event)
    }

    private func isQuitKey(_ event: NSEvent) -> Bool {
        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        return flags == .command
            && event.charactersIgnoringModifiers?.lowercased() == "q"
    }
}

/// The standard app menu with "Beenden" (⌘Q). AppKit handles the shortcut even
/// when the preview's borderless child window has the keyboard.
@MainActor
private func installQuitMenu() {
    guard NSApp.mainMenu == nil else { return }
    let main = NSMenu()
    let appItem = NSMenuItem()
    main.addItem(appItem)
    let appMenu = NSMenu()
    appMenu.addItem(
        withTitle: "Swift Studio beenden",
        action: #selector(NSApplication.terminate(_:)),
        keyEquivalent: "q"
    )
    appItem.submenu = appMenu
    NSApp.mainMenu = main
}

/// One live preview inside the app window: a real SwiftUI view hierarchy that
/// takes clicks and keystrokes directly, so nothing is synthesized.
@MainActor
final class KitSurface {
    let store = PreviewStore()
    let root = PreviewContainer()
    let ui = PreviewUI()
    private var hosting: NSHostingView<KitRoot>?
    private var window: NSWindow?
    private var parentView: NSView?
    private var cancellable: AnyCancellable?
    private var keyObserver: NSObjectProtocol?
    private var moveObservers: [NSObjectProtocol] = []
    private var keyMonitor: Any?
    private var mouseMonitor: Any?
    /// The last geometry the app sent, re-applied when the window moves.
    private var lastGeometry: KitGeometry?
    private var onChange: (@convention(c) (UnsafeMutableRawPointer?) -> Void)?
    private var callbackContext: UnsafeMutableRawPointer?
    private var quitCallback: (@convention(c) (UnsafeMutableRawPointer?) -> Void)?
    private var quitContext: UnsafeMutableRawPointer?

    var lastError = ""
    var nodeCount = 0
    /// Everything the parser could not place, with its source line.
    var issues: [PreviewIssue] = []

    init(parent: NSView) {
        parentView = parent
        let view = NSHostingView(rootView: KitRoot(store: store, container: root, ui: ui))
        view.wantsLayer = true
        view.layer?.masksToBounds = true
        let window = KitWindow(
            contentRect: NSRect(x: 0, y: 0, width: 393, height: 852),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.contentView = view
        window.isReleasedWhenClosed = false
        window.hasShadow = false
        window.isMovable = false
        window.isMovableByWindowBackground = false
        window.backgroundColor = .clear
        window.isOpaque = false
        // Stay invisible until the first geometry arrives: a frame at (0, 0)
        // would be wrong, and a background start makes that easy to see.
        window.alphaValue = 0
        if let host = parent.window {
            host.addChildWindow(window, ordered: .above)
        }
        hosting = view
        self.window = window
        window.onQuit = { [weak self] in self?.notifyQuit() }
        installQuitMenu()
        // Scrolling uses SwiftUI's own scroll views. They follow the fingers on
        // a trackpad (with momentum and rubber-banding, as on iOS) and the
        // mouse wheel, in the direction the user chose in System Settings.
        // ⌘Q works while the preview window has the keyboard; if the callback
        // is not ready yet, let the event continue to the app menu instead.
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
            guard flags == .command,
                  event.charactersIgnoringModifiers?.lowercased() == "q"
            else { return event }
            let handled = MainActor.assumeIsolated { () -> Bool in
                guard let self, self.quitCallback != nil else { return false }
                self.notifyQuit()
                return true
            }
            return handled ? nil : event
        }
        keyObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.didBecomeKeyNotification,
            object: window,
            queue: .main
        ) { note in
            MainActor.assumeIsolated { (note.object as? NSWindow)?.makeMain() }
        }
        // Tapping outside a text field dismisses the keyboard, as on iOS.
        mouseMonitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] event in
            guard let self, let window = self.window, event.window === window else { return event }
            if window.firstResponder is NSTextView {
                let hit = window.contentView?.hitTest(event.locationInWindow)
                if !(hit is NSTextField) {
                    window.makeFirstResponder(nil)
                }
            }
            return event
        }
        moveObservers.append(NotificationCenter.default.addObserver(
            forName: NSWindow.didResignKeyNotification,
            object: window,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.ui.keyboard = false
                self?.window?.makeFirstResponder(nil)
            }
        })
        // The app window can move or resize (also right after a background
        // start), so the child follows instead of keeping an old frame.
        if let host = parent.window {
            for name in [NSWindow.didMoveNotification, NSWindow.didResizeNotification] {
                moveObservers.append(NotificationCenter.default.addObserver(
                    forName: name,
                    object: host,
                    queue: .main
                ) { _ in
                    MainActor.assumeIsolated { self.reapplyGeometry() }
                })
            }
        }
        // Every state change (typing, a click, a slider) tells the app.
        cancellable = store.$values.sink { [weak self] _ in
            guard let self else { return }
            if let onChange = self.onChange {
                onChange(self.callbackContext)
            }
        }
    }

    func setProject(_ root: String?) {
        PreviewProject.root = root
    }

    func setSource(_ source: String, dark: Bool) -> Int32 {
        var parser = PreviewParser(source: source)
        parser.parseStates()
        issues = parser.issues
        guard let node = parser.parseBody() else {
            lastError = parser.issues.first?.message ?? "Kein Body gefunden"
            nodeCount = 0
            return -1
        }
        lastError = ""
        issues = parser.issues
        store.load(parser.states, reset: false)
        root.node = node
        root.renderer = Renderer(dark: dark, ui: ui)
        nodeCount = Renderer(dark: dark, ui: ui).count(node)
        let kind = Renderer.rootKind(node)
        lastGeometry?.navRoot = kind.navigation
        lastGeometry?.tabRoot = kind.tabs
        reapplyGeometry()
        return Int32(nodeCount)
    }

    func setGeometry(_ geometry: KitGeometry) {
        lastGeometry = geometry
        applyGeometry(geometry)
    }

    /// The parent window moved: put the preview at the same place again.
    private func reapplyGeometry() {
        guard let lastGeometry else { return }
        applyGeometry(lastGeometry)
    }

    private func applyGeometry(_ geometry: KitGeometry) {
        guard let view = hosting, let parent = parentView else { return }
        let points = CGSize(width: geometry.pointsWidth, height: geometry.pointsHeight)
        let scaled = CGSize(
            width: points.width * geometry.zoom,
            height: points.height * geometry.zoom
        )
        guard let window, let host = parent.window else { return }
        let local = NSRect(
            x: geometry.x,
            y: parent.isFlipped
                ? geometry.y
                : parent.bounds.height - geometry.y - scaled.height,
            width: scaled.width,
            height: scaled.height
        )
        let screen = parent.convert(local, to: nil)
        let screenRect = host.convertToScreen(screen)
        window.setFrame(screenRect, display: false)
        window.alphaValue = 1
        view.frame = NSRect(origin: .zero, size: scaled)
        view.layer?.cornerRadius = geometry.radius * geometry.zoom
        view.layer?.masksToBounds = true
        // Rasterise the preview at a higher scale than the display and let the
        // compositor minify it: text and 1 pt hairlines stay crisp at any zoom.
        let backing = window.screen?.backingScaleFactor ?? host.screen?.backingScaleFactor ?? 2.0
        view.layer?.contentsScale = max(3.0, backing * 1.5)
        view.layer?.minificationFilter = .trilinear
        root.geometry = geometry
        root.dark = geometry.dark
    }

    /// The real folder panel, attached to the app window as a sheet.
    func openFolderPanel(
        start: String?,
        callback: FolderPanelCallback?,
        context: UnsafeMutableRawPointer?
    ) -> Bool {
        showFolderPanel(on: parentView?.window, start: start, callback: callback, context: context)
    }

    func setCallback(_ context: UnsafeMutableRawPointer?, _ function: (@convention(c) (UnsafeMutableRawPointer?) -> Void)?) {
        callbackContext = context
        onChange = function
    }

    func setQuitCallback(_ context: UnsafeMutableRawPointer?, _ function: (@convention(c) (UnsafeMutableRawPointer?) -> Void)?) {
        quitContext = context
        quitCallback = function
    }

    private func notifyQuit() {
        if let quitCallback {
            quitCallback(quitContext)
        }
    }

    func statusJSON() -> String {
        var state: [String: String] = [:]
        for (name, value) in store.values {
            state[name] = value.text
        }
        let payload: [String: Any] = [
            "ok": lastError.isEmpty,
            "error": lastError,
            "nodes": nodeCount,
            "state": state,
            "issues": issues.map { ["line": $0.line, "message": $0.message] },
        ]
        guard let data = try? JSONSerialization.data(withJSONObject: payload),
              let text = String(data: data, encoding: .utf8)
        else { return "{\"ok\":false,\"nodes\":0,\"state\":{}}" }
        return text
    }

    func detach() {
        if let window {
            window.parent?.removeChildWindow(window)
            window.orderOut(nil)
        }
        hosting = nil
        cancellable?.cancel()
        if let keyMonitor {
            NSEvent.removeMonitor(keyMonitor)
        }
        keyMonitor = nil
        if let mouseMonitor {
            NSEvent.removeMonitor(mouseMonitor)
        }
        mouseMonitor = nil
        for observer in moveObservers {
            NotificationCenter.default.removeObserver(observer)
        }
        moveObservers.removeAll()
    }
}

/// View state that belongs to the preview itself: tab selection and the
/// navigation stack. It does not live in the user's source file.
@MainActor
final class PreviewContainer: ObservableObject {
    @Published var node: ViewNode?
    @Published var renderer = Renderer(dark: true)
    @Published var geometry = KitGeometry()
    @Published var dark = true
}

/// Geometry in AppKit points, as the app computes it.
struct KitGeometry {
    var x: CGFloat = 0
    var y: CGFloat = 0
    var pointsWidth: CGFloat = Device.screenWidth
    var pointsHeight: CGFloat = Device.screenHeight
    var zoom: CGFloat = 1
    var radius: CGFloat = Device.displayCornerRadius
    var safeTop: CGFloat = Device.safeTop
    var safeBottom: CGFloat = Device.safeBottom
    var chrome: Int32 = 1
    var home: Bool = true
    var dark: Bool = true
    /// The page paints the status bar strip itself (navigation or tab bar).
    var navRoot: Bool = false
    var tabRoot: Bool = false
}

/// The preview itself: device chrome, safe areas and the user's views.
struct KitRoot: View {
    @ObservedObject var store: PreviewStore
    @ObservedObject var container: PreviewContainer
    @ObservedObject var ui: PreviewUI

    var body: some View {
        let geometry = container.geometry
        let terminal = geometry.navRoot || geometry.tabRoot
        ZStack(alignment: .topLeading) {
            IOS.backgroundView(geometry.dark)
            if let node = container.node {
                VStack(spacing: 0) {
                    if !terminal {
                        Color.clear.frame(height: geometry.safeTop)
                    }
                    container.renderer.build(node, store)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    if !geometry.tabRoot {
                        Color.clear.frame(height: geometry.safeBottom)
                    }
                }
            }
            // A focused text field shows the iOS keyboard at the bottom. It
            // sits above the page but below the status bar and the indicator.
            if ui.keyboard {
                IOSKeyboard(dark: geometry.dark)
                    .frame(width: geometry.pointsWidth, height: Device.keyboardHeight)
                    .frame(maxHeight: .infinity, alignment: .bottom)
                    .transition(.move(edge: .bottom))
            }
            // The device chrome never changes, so it is rasterised once and
            // reused for every frame of the page below it.
            VStack(spacing: 0) {
                statusBar(geometry)
            }
            .drawingGroup()
            if geometry.chrome == 1 {
                ZStack(alignment: .trailing) {
                    Capsule()
                        .fill(Color.black)
                        .overlay(
                            Capsule().strokeBorder(
                                Color.white.opacity(geometry.dark ? 0.05 : 0),
                                lineWidth: 0.5
                            )
                        )
                    ZStack {
                        Circle()
                            .fill(RadialGradient(
                                colors: [
                                    Color(red: 0.17, green: 0.21, blue: 0.34),
                                    Color(red: 0.04, green: 0.05, blue: 0.10),
                                    Color.black,
                                ],
                                center: UnitPoint(x: 0.36, y: 0.34),
                                startRadius: 0.4,
                                endRadius: 5.8
                            ))
                        Circle()
                            .fill(Color.white.opacity(0.20))
                            .frame(width: 1.8, height: 1.8)
                            .offset(x: -1.7, y: -1.8)
                    }
                    .frame(width: 11, height: 11)
                    .padding(.trailing, 17)
                }
                .frame(width: Device.islandWidth, height: Device.islandHeight)
                .offset(x: (geometry.pointsWidth - Device.islandWidth) / 2, y: Device.islandTop)
            } else if geometry.chrome == 2 {
                UnevenRoundedRectangle(
                    bottomLeadingRadius: 18,
                    bottomTrailingRadius: 18
                )
                .fill(Color.black)
                .frame(width: 156, height: 32)
                .offset(x: (geometry.pointsWidth - 156) / 2)
            }
            if geometry.home {
                Capsule()
                    .fill(geometry.dark ? Color.white.opacity(0.86) : Color.black.opacity(0.74))
                    .frame(width: Device.homeIndicatorWidth, height: Device.homeIndicatorHeight)
                    .offset(
                        x: (geometry.pointsWidth - Device.homeIndicatorWidth) / 2,
                        y: geometry.pointsHeight - Device.homeIndicatorBottom - Device.homeIndicatorHeight
                    )
            }
            // An open menu sits above every page and every card.
            if let popup = ui.popup {
                Color.black.opacity(0.02)
                    .contentShape(Rectangle())
                    .onTapGesture {
                        withAnimation(.easeOut(duration: 0.12)) { ui.popup = nil }
                    }
                let height = CGFloat(popup.items.count) * Device.listRowHeight
                let below = popup.anchor.maxY + 6
                let fits = below + height < geometry.pointsHeight - geometry.safeBottom
                let x = min(max(popup.anchor.minX, 8), geometry.pointsWidth - 258)
                let y = fits ? below : max(8, popup.anchor.minY - height - 6)
                IOSPopupCard(popup: popup, dark: geometry.dark) {
                    ui.popup = nil
                }
                .offset(x: x, y: y)
                .zIndex(10)
            }
        }
        .coordinateSpace(name: "iosRoot")
        .animation(.easeInOut(duration: 0.25), value: ui.keyboard)
        .frame(width: geometry.pointsWidth, height: geometry.pointsHeight, alignment: .topLeading)
        .clipped()
        .clipShape(RoundedRectangle(cornerRadius: geometry.radius, style: .continuous))
        .environment(\.colorScheme, geometry.dark ? .dark : .light)
        .environment(\.iosSafeTop, terminal ? geometry.safeTop : 0)
        .environment(\.iosSafeBottom, geometry.tabRoot ? geometry.safeBottom : 0)
        .environment(\.iosKeyboardFocus, { ui.keyboard = $0 })
        .font(.system(size: 17))
        .tint(IOS.blue)
        .scaleEffect(geometry.zoom, anchor: .topLeading)
        .frame(
            width: geometry.pointsWidth * geometry.zoom,
            height: geometry.pointsHeight * geometry.zoom,
            alignment: .topLeading
        )
    }

    /// The iPhone status bar: the time on the left, signal/Wi-Fi/battery on
    /// the right. All three icons are drawn here so they stay SF-style on
    /// every macOS version and keep crisp edges at the preview's 3x scale.
    private func statusBar(_ geometry: KitGeometry) -> some View {
        let tint = geometry.dark ? Color.white : Color.black
        return HStack(spacing: 0) {
            Text("9:41")
                .font(.system(size: Device.statusBarFont, weight: .semibold))
                .tracking(-0.41)
                .monospacedDigit()
            Spacer(minLength: 0)
            HStack(spacing: 6.2) {
                StatusSignalBars(tint: tint)
                    .frame(width: 17, height: 11)
                Image(systemName: "wifi")
                    .font(.system(size: 16, weight: .semibold))
                    .frame(width: 17, height: 13)
                StatusBattery(tint: tint)
                    .frame(width: 27.5, height: 13)
            }
        }
        .foregroundStyle(tint)
        .padding(.leading, 54)
        .padding(.trailing, 19)
        .frame(width: geometry.pointsWidth, height: 36, alignment: .center)
        .offset(y: 11)
    }
}

/// Four rising signal bars, like the iOS status bar.
private struct StatusSignalBars: View {
    let tint: Color

    var body: some View {
        HStack(alignment: .bottom, spacing: 1.5) {
            RoundedRectangle(cornerRadius: 1).fill(tint).frame(width: 3, height: 4.5)
            RoundedRectangle(cornerRadius: 1).fill(tint).frame(width: 3, height: 6.8)
            RoundedRectangle(cornerRadius: 1).fill(tint).frame(width: 3, height: 9.2)
            RoundedRectangle(cornerRadius: 1).fill(tint).frame(width: 3, height: 11.5)
        }
        .frame(maxHeight: .infinity, alignment: .bottom)
    }
}

/// The iOS battery: rounded outline, filled body and the small terminal nub.
private struct StatusBattery: View {
    let tint: Color

    var body: some View {
        ZStack(alignment: .leading) {
            RoundedRectangle(cornerRadius: 4.2)
                .stroke(tint.opacity(0.55), lineWidth: 1.1)
                .frame(width: 25, height: 12.6)
            RoundedRectangle(cornerRadius: 2.4)
                .fill(tint)
                .frame(width: 21.2, height: 8.8)
                .offset(x: 1.9)
            RoundedRectangle(cornerRadius: 0.9)
                .fill(tint.opacity(0.55))
                .frame(width: 1.7, height: 4.6)
                .offset(x: 25.9)
        }
        .frame(width: 27.5, height: 13, alignment: .leading)
    }
}

// MARK: - C interface for the Rust app

/// The C side hands over a bare pointer; the box lets it cross into the
/// main-actor closure without a `Sendable` conformance on the pointer.
private struct RawPointerBox: @unchecked Sendable {
    let value: UnsafeMutableRawPointer
}

@_cdecl("preview_attach")
public func previewAttach(_ parent: UnsafeMutableRawPointer) -> UnsafeMutableRawPointer? {
    let box = RawPointerBox(value: parent)
    // The closure of `assumeIsolated` must return a `Sendable` value, so the
    // address travels as an `Int`.
    let address = MainActor.assumeIsolated { () -> Int in
        let view = Unmanaged<NSView>.fromOpaque(box.value).takeUnretainedValue()
        let surface = KitSurface(parent: view)
        return Int(bitPattern: Unmanaged.passRetained(surface).toOpaque())
    }
    return UnsafeMutableRawPointer(bitPattern: address)
}

private func surface(_ handle: UnsafeMutableRawPointer?) -> KitSurface? {
    guard let handle else { return nil }
    return Unmanaged<KitSurface>.fromOpaque(handle).takeUnretainedValue()
}

@_cdecl("preview_open_folder")
public func previewOpenFolder(
    _ handle: UnsafeMutableRawPointer?,
    _ start: UnsafePointer<CChar>?,
    _ callback: FolderPanelCallback?,
    _ context: UnsafeMutableRawPointer?
) -> Bool {
    guard let surface = surface(handle) else { return false }
    let start = start.map { String(cString: $0) }
    return MainActor.assumeIsolated {
        surface.openFolderPanel(start: start, callback: callback, context: context)
    }
}

@_cdecl("preview_set_project")
public func previewSetProject(
    _ handle: UnsafeMutableRawPointer?,
    _ path: UnsafePointer<CChar>?
) {
    guard let surface = surface(handle) else { return }
    let root = path.map { String(cString: $0) }
    MainActor.assumeIsolated {
        surface.setProject(root)
    }
}

@_cdecl("preview_set_source")
public func previewSetSource(
    _ handle: UnsafeMutableRawPointer?,
    _ source: UnsafePointer<CChar>?,
    _ dark: Bool
) -> Int32 {
    guard let surface = surface(handle), let source else { return -1 }
    return MainActor.assumeIsolated {
        surface.setSource(String(cString: source), dark: dark)
    }
}

@_cdecl("preview_set_geometry")
public func previewSetGeometry(
    _ handle: UnsafeMutableRawPointer?,
    _ x: Double,
    _ y: Double,
    _ pointsWidth: Double,
    _ pointsHeight: Double,
    _ zoom: Double,
    _ radius: Double,
    _ safeTop: Double,
    _ safeBottom: Double,
    _ chrome: Int32,
    _ home: Bool,
    _ dark: Bool
) {
    guard let surface = surface(handle) else { return }
    MainActor.assumeIsolated {
    surface.setGeometry(KitGeometry(
        x: x,
        y: y,
        pointsWidth: pointsWidth,
        pointsHeight: pointsHeight,
        zoom: zoom,
        radius: radius,
        safeTop: safeTop,
        safeBottom: safeBottom,
        chrome: chrome,
        home: home,
        dark: dark
    ))
    }
}

@_cdecl("preview_status")
public func previewStatus(
    _ handle: UnsafeMutableRawPointer?,
    _ buffer: UnsafeMutablePointer<CChar>?,
    _ length: Int32
) -> Int32 {
    guard let surface = surface(handle), let buffer, length > 1 else { return 0 }
    let text = MainActor.assumeIsolated { surface.statusJSON() }
    let bytes = Array(text.utf8.prefix(Int(length) - 1))
    for (index, byte) in bytes.enumerated() {
        buffer[index] = CChar(bitPattern: byte)
    }
    buffer[bytes.count] = 0
    return Int32(bytes.count)
}

@_cdecl("preview_set_callback")
public func previewSetCallback(
    _ handle: UnsafeMutableRawPointer?,
    _ context: UnsafeMutableRawPointer?,
    _ function: (@convention(c) (UnsafeMutableRawPointer?) -> Void)?
) {
    MainActor.assumeIsolated {
        surface(handle)?.setCallback(context, function)
    }
}

@_cdecl("preview_set_quit_callback")
public func previewSetQuitCallback(
    _ handle: UnsafeMutableRawPointer?,
    _ context: UnsafeMutableRawPointer?,
    _ function: (@convention(c) (UnsafeMutableRawPointer?) -> Void)?
) {
    MainActor.assumeIsolated {
        surface(handle)?.setQuitCallback(context, function)
    }
}

@_cdecl("preview_detach")
public func previewDetach(_ handle: UnsafeMutableRawPointer?) {
    guard let handle, let surface = surface(handle) else { return }
    MainActor.assumeIsolated {
        surface.detach()
        Unmanaged<KitSurface>.fromOpaque(handle).release()
    }
}
