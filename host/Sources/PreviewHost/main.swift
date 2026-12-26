import SwiftUI
import AppKit
import Foundation

// MARK: - Preview panel (never activates the host app, so the editor keeps focus)

final class PreviewPanel: NSPanel {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }
}

@MainActor
final class HostController: NSObject, NSApplicationDelegate {
    var panel: PreviewPanel!
    let model = PreviewModel()
    let settings = HostSettings()
    var client: SocketClient?
    let socketPath: String
    var hostView: NSHostingView<AnyView>!

    init(socketPath: String) {
        self.socketPath = socketPath
        super.init()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let device = settings.device
        let rect = NSRect(x: 0, y: 0, width: device.width, height: device.height)
        panel = PreviewPanel(
            contentRect: rect,
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.level = .floating
        panel.hidesOnDeactivate = false
        panel.becomesKeyOnlyIfNeeded = false
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        panel.isMovable = false
        panel.isReleasedWhenClosed = false
        panel.acceptsMouseMovedEvents = true

        rebuildContent()
        panel.orderFrontRegardless()

        client = SocketClient(path: socketPath)
        client?.onMessage = { [weak self] env in
            self?.handle(env)
        }
        client?.onClose = { [weak self] in
            log("socket closed, exiting")
            self?.client?.stop()
            NSApp.terminate(nil)
        }
        guard client?.start() == true else {
            log("cannot connect to \(socketPath)")
            NSApp.terminate(nil)
            return
        }
        client?.send(["type": "ready", "pid": Int(ProcessInfo.processInfo.processIdentifier)])
        log("connected to \(socketPath)")
    }

    func rebuildContent() {
        let root = AnyView(PreviewRoot(model: model, settings: settings))
        hostView = NSHostingView(rootView: root)
        hostView.frame = NSRect(x: 0, y: 0, width: settings.device.width, height: settings.device.height)
        panel.contentView = hostView
    }

    func handle(_ env: Envelope) {
        switch env.type {
        case "render":
            guard let program = env.program else { return }
            let t0 = CFAbsoluteTimeGetCurrent()
            model.renderError = nil
            model.load(program)
            if let d = env.device { apply(device: d) }
            if let theme = env.theme { settings.dark = (theme == "dark") }
            let ms = (CFAbsoluteTimeGetCurrent() - t0) * 1000
            client?.send(["type": "rendered", "gen": env.gen ?? 0, "ms": ms])

        case "settings":
            if let d = env.device { apply(device: d) }
            if let theme = env.theme { settings.dark = (theme == "dark") }
            layout(env)
            client?.send(["type": "rendered", "gen": env.gen ?? 0, "ms": 0])

        case "layout":
            layout(env)

        case "reset":
            model.path = []
            model.tab = 0

        case "ping":
            client?.send(["type": "pong"])

        case "shutdown":
            NSApp.terminate(nil)

        default:
            break
        }
    }

    func apply(device d: DeviceSpec) {
        settings.device = DeviceDef(
            name: d.name, width: d.width, height: d.height,
            cornerRadius: d.cornerRadius, topInset: d.topInset,
            bottomInset: d.bottomInset, island: d.island, scale: d.scale
        )
        panel.setContentSize(NSSize(width: d.width, height: d.height))
    }

    func layout(_ env: Envelope) {
        guard let x = env.x, let y = env.y, let w = env.w, let h = env.h else { return }
        let visible = env.visible ?? true
        let zoom = CGFloat(env.scale ?? 1)
        let device = settings.device
        if abs(device.width - w) > 0.5 || abs(device.height - h) > 0.5 {
            settings.device = DeviceDef(
                name: device.name, width: w, height: h,
                cornerRadius: device.cornerRadius, topInset: device.topInset,
                bottomInset: device.bottomInset, island: device.island, scale: device.scale
            )
        }
        let screenH = NSScreen.screens.first?.frame.height ?? 900
        let frame = NSRect(x: x, y: screenH - y - h, width: w * zoom, height: h * zoom)
        if !visible {
            panel.orderOut(nil)
            return
        }
        panel.setFrame(frame, display: false)
        if !panel.isVisible { panel.orderFrontRegardless() }
    }
}

// MARK: - Root view

struct PreviewRoot: View {
    @ObservedObject var model: PreviewModel
    @ObservedObject var settings: HostSettings

    var body: some View {
        PhoneScreen(model: model, settings: settings)
    }
}

// MARK: - Headless render to PNG (used by tests and by `--render`)

@MainActor
func renderToPNG(program: Program, out: String, deviceName: String?, theme: String?, scale: CGFloat) -> Int32 {
    let device = Devices.named(deviceName ?? "iPhone 15 Pro")
    SnapshotMode.isOn = true
    let model = PreviewModel()
    model.load(program)
    let settings = HostSettings()
    settings.device = device
    settings.dark = (theme == "dark")

    let view = PhoneScreen(model: model, settings: settings)
    let renderer = ImageRenderer(content: view)
    renderer.scale = scale
    guard let cg = renderer.cgImage else {
        log("renderer produced no image")
        return 1
    }
    let rep = NSBitmapImageRep(cgImage: cg)
    guard let data = rep.representation(using: .png, properties: [:]) else { return 1 }
    do {
        try data.write(to: URL(fileURLWithPath: out))
    } catch {
        log("write failed: \(error)")
        return 1
    }
    print("wrote \(out) \(cg.width)x\(cg.height)")
    return 0
}

// MARK: - main

let args = CommandLine.arguments
func argValue(_ name: String) -> String? {
    if let i = args.firstIndex(of: name), i + 1 < args.count { return args[i + 1] }
    return nil
}

if let input = argValue("--render") {
    let out = argValue("--out") ?? "/tmp/preview.png"
    let scale = CGFloat(Double(argValue("--scale") ?? "2") ?? 2)
    guard let data = FileManager.default.contents(atPath: input) else {
        log("cannot read \(input)")
        exit(2)
    }
    let program: Program
    do {
        program = try JSONDecoder().decode(Program.self, from: data)
    } catch {
        log("cannot decode program: \(error)")
        exit(2)
    }
    let app = NSApplication.shared
    app.setActivationPolicy(.prohibited)
    let code = MainActor.assumeIsolated { () -> Int32 in
        renderToPNG(program: program, out: out, deviceName: argValue("--device"), theme: argValue("--theme"), scale: scale)
    }
    exit(code)
}

if let socketPath = argValue("--socket") {
    MainActor.assumeIsolated {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let controller = HostController(socketPath: socketPath)
        app.delegate = controller
        app.run()
    }
    exit(0)
}

log("usage: PreviewHost --socket <path> | --render <program.json> --out <png>")
exit(2)
