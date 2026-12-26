import AppKit
import SwiftUI

/// A text field for the preview.
///
/// SwiftUI's `TextField` draws its caret with AppKit's field editor, and AppKit
/// stops blinking the caret when the system preference
/// `PrefersNonBlinkingCursorIndicator` is on (Accessibility settings). The
/// preview must blink in any case, so this view owns the caret: the field editor
/// draws no insertion point of its own, and a timer toggles a small layer at the
/// caret position.
public struct KitTextField: NSViewRepresentable {
    @Binding private var text: String
    private let placeholder: String
    private let dark: Bool
    private let secure: Bool
    private let onFocus: (Bool) -> Void

    public init(
        text: Binding<String>,
        placeholder: String,
        dark: Bool,
        secure: Bool = false,
        onFocus: @escaping (Bool) -> Void = { _ in }
    ) {
        self._text = text
        self.placeholder = placeholder
        self.dark = dark
        self.secure = secure
        self.onFocus = onFocus
    }

    public func makeNSView(context: Context) -> KitFieldHost {
        let host = KitFieldHost(secure: secure, dark: dark)
        host.field.stringValue = text
        host.field.placeholderString = placeholder
        host.field.delegate = context.coordinator
        host.onFocusChange = onFocus
        context.coordinator.attach(host)
        if text != context.coordinator.lastText {
            context.coordinator.lastText = text
            host.update(text: text)
        }
        return host
    }

    public func updateNSView(_ host: KitFieldHost, context: Context) {
        context.coordinator.parent = self
        if host.field.stringValue != text, context.coordinator.lastText != text {
            host.update(text: text)
        }
        host.field.placeholderString = placeholder
    }

    public func makeCoordinator() -> Coordinator {
        let coordinator = Coordinator(text: $text)
        coordinator.parent = self
        return coordinator
    }

    @MainActor
    public final class Coordinator: NSObject, NSTextFieldDelegate {
        var parent: KitTextField?
        var text: Binding<String>
        /// Guards against feeding a change back into the field while typing.
        var lastText: String = ""
        private weak var host: KitFieldHost?

        init(text: Binding<String>) {
            self.text = text
        }

        func attach(_ host: KitFieldHost) {
            self.host = host
        }

        public func controlTextDidChange(_ notification: Notification) {
            guard let field = notification.object as? NSTextField else { return }
            lastText = field.stringValue
            text.wrappedValue = field.stringValue
            host?.caretDidMove()
        }

        public func controlTextDidBeginEditing(_ notification: Notification) {
            host?.setFocused(true)
        }

        public func controlTextDidEndEditing(_ notification: Notification) {
            host?.setFocused(false)
        }

        public func control(
            _ control: NSControl,
            textView: NSTextView,
            doCommandBy selector: Selector
        ) -> Bool {
            // Return ends editing in a form, like SwiftUI's TextField.
            if selector == #selector(NSResponder.insertNewline(_:)) {
                control.window?.makeFirstResponder(nil)
                return true
            }
            return false
        }
    }
}

/// The field itself. A click focuses it directly: in the borderless child
/// window AppKit does not always send the begin-editing notification, so the
/// preview would miss the keyboard.
final class KitNSTextField: NSTextField {
    var onMouseDown: (() -> Void)?

    override func mouseDown(with event: NSEvent) {
        onMouseDown?()
        super.mouseDown(with: event)
    }
}

/// Container with the borderless text field and the caret layer.
public final class KitFieldHost: NSView {
    let field: NSTextField
    private let caret = CALayer()
    private var blinkTimer: Timer?
    private var caretVisible = true
    private var focused = false
    private let dark: Bool
    var onFocusChange: ((Bool) -> Void)?

    init(secure: Bool, dark: Bool) {
        self.dark = dark
        field = secure ? NSSecureTextField(frame: .zero) : KitNSTextField(frame: .zero)
        field.font = .systemFont(ofSize: 17)
        field.textColor = .labelColor
        field.isEditable = true
        field.isSelectable = true
        field.isBordered = false
        field.isBezeled = false
        field.drawsBackground = false
        field.focusRingType = .none
        field.usesSingleLineMode = true
        field.lineBreakMode = .byClipping
        field.alignment = .left
        field.cell?.isScrollable = true
        field.autoresizingMask = [.width, .height]
        super.init(frame: .zero)
        wantsLayer = true
        layer?.addSublayer(caret)
        caret.backgroundColor = NSColor.controlAccentColor.cgColor
        caret.cornerRadius = 1
        caret.isHidden = true
        addSubview(field)
        field.frame = bounds
        (field as? KitNSTextField)?.onMouseDown = { [weak self] in self?.setFocused(true) }
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(editingBegan(_:)),
            name: NSControl.textDidBeginEditingNotification,
            object: field
        )
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(editingEnded(_:)),
            name: NSControl.textDidEndEditingNotification,
            object: field
        )
    }

    @objc private func editingBegan(_ note: Notification) {
        setFocused(true)
    }

    @objc private func editingEnded(_ note: Notification) {
        setFocused(false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    public override var isFlipped: Bool { false }

    public override func hitTest(_ point: NSPoint) -> NSView? {
        let result = super.hitTest(point)
        return result
    }

    public override func layout() {
        super.layout()
        field.frame = bounds
        placeCaret()
    }

    func update(text: String) {
        field.stringValue = text
        placeCaret()
    }

    func setFocused(_ value: Bool) {
        guard focused != value else { return }
        focused = value
        onFocusChange?(value)
        if value {
            hideSystemCaret()
            startBlinking()
        } else {
            stopBlinking()
        }
    }

    func caretDidMove() {
        caretVisible = true
        caret.isHidden = false
        placeCaret()
        restartBlink()
    }

    private func startBlinking() {
        caretVisible = true
        caret.isHidden = false
        placeCaret()
        restartBlink()
    }

    private func restartBlink() {
        stopBlinking()
        let timer = Timer(timeInterval: 0.5, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, self.focused else { return }
                self.caretVisible.toggle()
                self.caret.isHidden = !self.caretVisible
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        blinkTimer = timer
    }

    private func stopBlinking() {
        blinkTimer?.invalidate()
        blinkTimer = nil
        caret.isHidden = true
    }

    /// AppKit's field editor keeps its own insertion point. Hide it, because the
    /// preview draws the caret itself.
    private func hideSystemCaret() {
        if let editor = field.currentEditor() as? NSTextView {
            editor.insertionPointColor = .clear
        }
    }

    private func placeCaret() {
        guard focused,
              let editor = field.currentEditor() as? NSTextView,
              let window else {
            caret.isHidden = true
            return
        }
        editor.insertionPointColor = .clear
        let range = editor.selectedRange()
        guard range.length == 0 else {
            caret.isHidden = true
            return
        }
        let line = editor.firstRect(forCharacterRange: NSRange(location: range.location, length: 0), actualRange: nil)
        guard line.height > 0 else {
            caret.isHidden = true
            return
        }
        let inWindow = window.convertFromScreen(line)
        let local = convert(inWindow, from: nil)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        caret.frame = CGRect(x: local.minX, y: local.minY, width: 2, height: max(local.height, 14))
        CATransaction.commit()
        caret.isHidden = !caretVisible
    }
}


/// The look of a SwiftUI text field: rounded fill, thin border, accent ring on
/// focus. The field itself is `KitTextField`, so the caret blinks here too.
public struct PreviewTextField: View {
    @Binding var text: String
    let placeholder: String
    let dark: Bool
    /// Tells the preview to show the keyboard while the field is active.
    let onFocus: ((Bool) -> Void)?
    @State private var focused = false

    public init(
        text: Binding<String>,
        placeholder: String,
        dark: Bool,
        onFocus: ((Bool) -> Void)? = nil
    ) {
        self._text = text
        self.placeholder = placeholder
        self.dark = dark
        self.onFocus = onFocus
    }

    public var body: some View {
        KitTextField(text: $text, placeholder: placeholder, dark: dark) { value in
            focused = value
            onFocus?(value)
        }
            .padding(.horizontal, 14)
            .frame(height: 44)
            .background(
                IOSGlass(
                    shape: RoundedRectangle(cornerRadius: 16),
                    dark: dark,
                    shadow: false
                )
            )
            .overlay(
                RoundedRectangle(cornerRadius: 16)
                    .strokeBorder(
                        focused ? IOS.blue.opacity(0.65) : Color.white.opacity(dark ? 0.20 : 0.65),
                        lineWidth: focused ? 1.2 : 0.8
                    )
            )
    }
}
