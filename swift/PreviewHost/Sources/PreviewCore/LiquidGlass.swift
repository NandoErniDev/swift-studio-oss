import AppKit
import SwiftUI

/// A real-time blur of everything behind the view inside the preview window.
/// `NSVisualEffectView` with `.withinWindow` samples the window's own layers,
/// so glass bars, cards and sheets show the content that scrolls underneath.
final class PassthroughGlassView: NSVisualEffectView {
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

struct GlassEffectView: NSViewRepresentable {
    let dark: Bool

    func makeNSView(context: Context) -> PassthroughGlassView {
        let view = PassthroughGlassView()
        view.blendingMode = .withinWindow
        view.state = .active
        view.isEmphasized = false
        view.wantsLayer = true
        configure(view)
        return view
    }

    func updateNSView(_ view: PassthroughGlassView, context: Context) {
        configure(view)
    }

    private func configure(_ view: PassthroughGlassView) {
        view.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        view.material = dark ? .hudWindow : .underWindowBackground
        view.blendingMode = .withinWindow
        view.state = .active
    }
}

/// A Liquid Glass surface: real blur of the content behind, a thin neutral
/// bright edge and a quiet shadow. No colour tints and no gradients, so the
/// glass stays clear, neutral and calm in light and dark mode.
public struct IOSGlass<S: InsettableShape>: View {
    private let shape: S
    private let dark: Bool
    private let shadow: Bool
    private let blur: Bool

    public init(
        shape: S,
        dark: Bool,
        shadow: Bool = true,
        blur: Bool = true
    ) {
        self.shape = shape
        self.dark = dark
        self.shadow = shadow
        self.blur = blur
    }

    public var body: some View {
        ZStack {
            if blur {
                GlassEffectView(dark: dark)
            }
            // A thin neutral veil keeps text readable over busy content.
            shape.fill(dark ? Color.black.opacity(0.34) : Color.white.opacity(0.55))
            // A very quiet, neutral highlight edge.
            shape.strokeBorder(
                Color.white.opacity(dark ? 0.22 : 0.65),
                lineWidth: 1
            )
        }
        .clipShape(shape)
        .shadow(
            color: .black.opacity(shadow ? (dark ? 0.24 : 0.10) : 0),
            radius: shadow ? 14 : 0,
            x: 0,
            y: shadow ? 6 : 0
        )
    }
}

/// A glass capsule button, used for toolbar actions, form buttons and the
/// prominent button in a sheet.
public struct IOSGlassButtonStyle: ButtonStyle {
    private let dark: Bool
    private let prominent: Bool
    private let fullWidth: Bool
    private let compact: Bool

    public init(dark: Bool, prominent: Bool = false, fullWidth: Bool = false, compact: Bool = false) {
        self.dark = dark
        self.prominent = prominent
        self.fullWidth = fullWidth
        self.compact = compact
    }

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: compact ? 16 : 17, weight: .semibold))
            .foregroundStyle(prominent ? Color.white : IOS.blue)
            .lineLimit(1)
            .padding(.horizontal, compact ? 13 : 18)
            .frame(height: compact ? 36 : 44)
            .frame(maxWidth: fullWidth ? .infinity : nil)
            .background {
                if prominent {
                    Capsule().fill(IOS.blue)
                } else {
                    IOSGlass(shape: Capsule(), dark: dark, shadow: false)
                }
            }
            .overlay(
                Capsule().strokeBorder(
                    Color.white.opacity(prominent ? 0.20 : (dark ? 0.20 : 0.65)),
                    lineWidth: 0.8
                )
            )
            .shadow(
                color: .black.opacity(prominent ? (dark ? 0.20 : 0.10) : (dark ? 0.20 : 0.08)),
                radius: prominent ? 8 : 8,
                x: 0,
                y: 3
            )
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .opacity(configuration.isPressed ? 0.86 : 1)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
            .contentShape(Capsule())
    }
}

extension IOS {
    /// The page background. A plain system grouped colour, so the glass only
    /// shows the real content behind it and adds no colour of its own.
    public static func backgroundView(_ dark: Bool) -> some View {
        background(dark).ignoresSafeArea()
    }
}

private struct IOSTabInsetKey: EnvironmentKey {
    static let defaultValue: CGFloat = 0
}

extension EnvironmentValues {
    public var iosTabBarInset: CGFloat {
        get { self[IOSTabInsetKey.self] }
        set { self[IOSTabInsetKey.self] = newValue }
    }
}

/// Bottom room inside a scrolling page, so the last row can scroll above the
/// floating glass tab bar while the content still passes underneath it.
public struct IOSTabInsetSpacer: View {
    @Environment(\.iosTabBarInset) private var inset

    public init() {}

    public var body: some View {
        Color.clear.frame(height: max(24, inset + 14))
    }
}
