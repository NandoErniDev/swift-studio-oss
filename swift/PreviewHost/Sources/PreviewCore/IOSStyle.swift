import Combine
import SwiftUI

/// The iPhone look, drawn by hand.
///
/// The preview runs macOS SwiftUI, whose controls and metrics are not iOS:
/// a macOS toggle is smaller, a list has no grouped cards and the body font is
/// 13 pt instead of 17 pt. Everything in this file follows Apple's iOS
/// measurements, so a preview looks like a screenshot from an iPhone.
public enum IOS {
    // MARK: - Colours (Apple system colours, light and dark)

    public static let blue = Color(.sRGB, red: 0.000, green: 0.478, blue: 1.000)
    public static let green = Color(.sRGB, red: 0.204, green: 0.780, blue: 0.349)
    public static let red = Color(.sRGB, red: 1.000, green: 0.231, blue: 0.188)
    public static let orange = Color(.sRGB, red: 1.000, green: 0.584, blue: 0.000)
    public static let yellow = Color(.sRGB, red: 1.000, green: 0.800, blue: 0.000)
    public static let purple = Color(.sRGB, red: 0.686, green: 0.322, blue: 0.871)
    public static let pink = Color(.sRGB, red: 1.000, green: 0.176, blue: 0.333)
    public static let gray = Color(.sRGB, red: 0.557, green: 0.557, blue: 0.576)
    public static let teal = Color(.sRGB, red: 0.188, green: 0.690, blue: 0.780)
    public static let indigo = Color(.sRGB, red: 0.345, green: 0.337, blue: 0.839)

    /// systemGroupedBackground: behind a grouped list.
    public static func background(_ dark: Bool) -> Color {
        dark ? Color(white: 0) : Color(.sRGB, red: 0.949, green: 0.949, blue: 0.969)
    }

    /// secondarySystemGroupedBackground: the card of a grouped list.
    public static func card(_ dark: Bool) -> Color {
        dark ? Color(.sRGB, red: 0.110, green: 0.110, blue: 0.118) : Color.white
    }

    public static func separator(_ dark: Bool) -> Color {
        dark ? Color(.sRGB, white: 0.329, opacity: 0.65) : Color(.sRGB, white: 0.235, opacity: 0.36)
    }

    /// secondarySystemFill: search field, segmented control, text field.
    public static func fill(_ dark: Bool) -> Color {
        dark ? Color(.sRGB, white: 0.463, opacity: 0.24) : Color(.sRGB, white: 0.463, opacity: 0.12)
    }

    public static func chevron(_ dark: Bool) -> Color {
        dark ? Color(.sRGB, white: 0.498) : Color(.sRGB, white: 0.741)
    }

    /// label: the usual text colour. Black is not pure black in iOS, white is
    /// not pure white; these are the values of a system dark/light mode.
    public static func label(_ dark: Bool) -> Color {
        dark ? Color.white : Color(.sRGB, white: 0)
    }

    /// secondaryLabel: subtitles, values on the right of a row.
    public static func secondaryLabel(_ dark: Bool) -> Color {
        dark ? Color(.sRGB, white: 0.922, opacity: 0.6) : Color(.sRGB, white: 0.235, opacity: 0.6)
    }

    /// tertiaryLabel: the placeholder of a search field.
    public static func tertiaryLabel(_ dark: Bool) -> Color {
        dark ? Color(.sRGB, white: 0.922, opacity: 0.3) : Color(.sRGB, white: 0.235, opacity: 0.3)
    }

    /// systemFill: the track of a switch that is off.
    public static func systemFill(_ dark: Bool) -> Color {
        dark ? Color(.sRGB, white: 0.471, opacity: 0.32) : Color(.sRGB, white: 0.471, opacity: 0.2)
    }

    /// opaqueSeparator: a separator over a photo or a coloured card.
    public static func opaqueSeparator(_ dark: Bool) -> Color {
        dark ? Color(.sRGB, red: 0.216, green: 0.216, blue: 0.224) : Color(.sRGB, red: 0.769, green: 0.769, blue: 0.784)
    }

    /// A hairline at 3x is 0.33 pt; a view rounds it to 0.5 pt, the thinnest
    /// line a window can draw at 2x without blurring.
    public static let hairline: CGFloat = 0.5

    // MARK: - Text styles (iOS sizes and tracking, from `Device`)

    public static func font(_ name: String, weight: Font.Weight? = nil) -> Font? {
        guard let style = Device.style(name) else { return nil }
        if let weight {
            return .system(size: style.size, weight: weight)
        }
        return style.font
    }

    /// The tracking an iOS text style needs at this point size.
    public static func tracking(_ size: CGFloat) -> CGFloat {
        switch size {
        case 34: return Device.largeTitle.tracking
        case 28: return Device.title1.tracking
        case 22: return Device.title2.tracking
        case 20: return Device.title3.tracking
        case 17: return Device.body.tracking
        case 16: return Device.callout.tracking
        case 15: return Device.subheadline.tracking
        case 13: return Device.footnote.tracking
        case 12: return Device.caption1.tracking
        case 11: return Device.caption2.tracking
        default: return 0
        }
    }
}

// MARK: - Type helper

extension View {
    /// Sets the iOS font of a text style together with its tracking, so a
    /// title is as wide on screen as on a phone.
    public func iosType(_ style: Device.TypeStyle) -> some View {
        self.font(style.font).tracking(style.tracking)
    }
}

// MARK: - Safe area and page state

/// How much of the top belongs to the status bar. The root view sets it when
/// the page itself paints that strip (a navigation bar or a tab bar).
private struct IOSSafeTopKey: EnvironmentKey {
    static let defaultValue: CGFloat = 0
}

private struct IOSSafeBottomKey: EnvironmentKey {
    static let defaultValue: CGFloat = 0
}

/// The title a navigation bar shows over its page. The list reads it and puts
/// the large title into the scroll content, so it scrolls away like on iOS.
private struct IOSNavTitleKey: EnvironmentKey {
    static let defaultValue: String = ""
}

/// The state name behind `.searchable`, so the list can draw the search field
/// inside its scroll content.
private struct IOSSearchKey: EnvironmentKey {
    static let defaultValue: String? = nil
}

/// The navigation bar state of the current page.
private struct IOSNavKey: EnvironmentKey {
    static let defaultValue: IOSNavModel? = nil
}

/// Tells the preview when a search field takes or gives up focus, so the iOS
/// keyboard appears and hides like it does for a plain text field.
private struct IOSKeyboardFocusKey: EnvironmentKey {
    static let defaultValue: ((Bool) -> Void)? = nil
}

extension EnvironmentValues {
    public var iosSafeTop: CGFloat {
        get { self[IOSSafeTopKey.self] }
        set { self[IOSSafeTopKey.self] = newValue }
    }

    public var iosSafeBottom: CGFloat {
        get { self[IOSSafeBottomKey.self] }
        set { self[IOSSafeBottomKey.self] = newValue }
    }

    public var iosNavTitle: String {
        get { self[IOSNavTitleKey.self] }
        set { self[IOSNavTitleKey.self] = newValue }
    }

    public var iosSearch: String? {
        get { self[IOSSearchKey.self] }
        set { self[IOSSearchKey.self] = newValue }
    }

    public var iosNav: IOSNavModel? {
        get { self[IOSNavKey.self] }
        set { self[IOSNavKey.self] = newValue }
    }

    public var iosKeyboardFocus: ((Bool) -> Void)? {
        get { self[IOSKeyboardFocusKey.self] }
        set { self[IOSKeyboardFocusKey.self] = newValue }
    }
}

/// Shared state of one navigation bar.
public final class IOSNavModel: ObservableObject {
    @Published public var collapsed = false
    public init() {}
}

/// Scroll position of the page, so the large title can become small.
public struct ScrollOffsetKey: PreferenceKey {
    public static var defaultValue: CGFloat = 0
    public static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = nextValue()
    }
}

/// A scrolling page that tells the navigation bar how far it has scrolled.
public struct IOSScrollPage<Content: View>: View {
    private let dark: Bool
    private let content: Content
    @Environment(\.iosNav) private var nav

    public init(dark: Bool, @ViewBuilder content: () -> Content) {
        self.dark = dark
        self.content = content()
    }

    public var body: some View {
        if #available(macOS 15.0, *) {
            scroll
                .onScrollGeometryChange(for: CGFloat.self) { geometry in
                    geometry.contentOffset.y + geometry.contentInsets.top
                } action: { _, value in
                    guard let nav else { return }
                    let should = value > 44
                    if should != nav.collapsed {
                        withAnimation(.easeOut(duration: 0.2)) {
                            nav.collapsed = should
                        }
                    }
                }
        } else {
            scroll
        }
    }

    private var scroll: some View {
        ScrollView(showsIndicators: false) {
            content
        }
        .background(IOS.backgroundView(dark))
    }
}

// MARK: - Bars

/// A Liquid Glass bar: real blur of the page underneath, a neutral body
/// and a thin bright edge along the top.
public struct IOSBar: View {
    private let dark: Bool

    public init(dark: Bool) {
        self.dark = dark
    }

    public var body: some View {
        ZStack {
            GlassEffectView(dark: dark)
            (dark ? Color.black.opacity(0.34) : Color.white.opacity(0.55))
            Rectangle()
                .fill(Color.white.opacity(dark ? 0.20 : 0.60))
                .frame(height: 1)
                .frame(maxHeight: .infinity, alignment: .top)
        }
    }
}

// MARK: - Navigation

/// A navigation bar with a large title that scrolls with the page. The bar
/// floats over the content, so the page scrolls underneath it.
public struct IOSNavigation<Content: View, Toolbar: View>: View {
    private let title: String
    private let backLabel: String
    private let canGoBack: Bool
    private let dark: Bool
    private let depth: Int
    private let onBack: () -> Void
    private let content: Content
    private let toolbar: Toolbar
    @Environment(\.iosSafeTop) private var safeTop
    @StateObject private var nav = IOSNavModel()

    public init(
        title: String,
        backLabel: String,
        canGoBack: Bool,
        dark: Bool,
        depth: Int,
        onBack: @escaping () -> Void,
        @ViewBuilder content: () -> Content,
        @ViewBuilder toolbar: () -> Toolbar
    ) {
        self.title = title
        self.backLabel = backLabel
        self.canGoBack = canGoBack
        self.dark = dark
        self.depth = depth
        self.onBack = onBack
        self.content = content()
        self.toolbar = toolbar()
    }

    public var body: some View {
        ZStack(alignment: .top) {
            content
                .safeAreaInset(edge: .top, spacing: 0) {
                    Color.clear.frame(height: safeTop + Device.navigationBarHeight)
                }
            VStack(spacing: 0) {
                Color.clear.frame(height: safeTop)
                barRow
            }
            // At the large title the bar is transparent; once the page
            // scrolls it becomes a Liquid Glass bar over the content.
            .background(IOSBar(dark: dark).opacity(nav.collapsed ? 1 : 0))
            .overlay(alignment: .bottom) {
                Rectangle()
                    .fill(Color.white.opacity(dark ? 0.18 : 0.55))
                    .frame(height: 1)
                    .opacity(nav.collapsed ? 1 : 0)
            }
            .animation(.easeOut(duration: 0.18), value: nav.collapsed)
            .overlay(alignment: .leading) { edgeSwipe }
        }
        .environment(\.iosNavTitle, title)
        .environment(\.iosNav, nav)
    }

    private var barRow: some View {
        ZStack {
            if !title.isEmpty {
                Text(title)
                    .iosType(Device.headline)
                    .lineLimit(1)
                    .opacity(nav.collapsed ? 1 : 0)
            }
            HStack(spacing: 0) {
                if canGoBack {
                    Button(action: onBack) {
                        HStack(spacing: 4) {
                            Image(systemName: "chevron.left")
                                .font(.system(size: 16, weight: .semibold))
                            Text(backLabel)
                                .font(.system(size: 16, weight: .semibold))
                                .lineLimit(1)
                        }
                        .foregroundStyle(IOS.blue)
                        .padding(.horizontal, 12)
                        .frame(height: 36)
                        .background(
                            IOSGlass(
                                shape: Capsule(),
                                dark: dark,
                                shadow: false
                            )
                        )
                        .contentShape(Capsule())
                    }
                    .buttonStyle(.plain)
                }
                Spacer(minLength: 8)
                toolbar
            }
        }
        .padding(.horizontal, Device.cardInset)
        .frame(height: Device.navigationBarHeight)
    }

    /// A swipe from the left edge goes back, like on iOS.
    private var edgeSwipe: some View {
        Group {
            if canGoBack {
                Color.clear
                    .frame(width: 18)
                    .contentShape(Rectangle())
                    .gesture(
                        DragGesture(minimumDistance: 12)
                            .onEnded { value in
                                if value.translation.width > 40 {
                                    onBack()
                                }
                            }
                    )
            }
        }
    }
}

/// Slides a page in from the right when a new page appears.
public struct IOSPageSlide<Content: View>: View {
    private let depth: Int
    private let dark: Bool
    private let content: Content
    @State private var lastDepth = 0
    @State private var offset: CGFloat = 0

    public init(depth: Int, dark: Bool, @ViewBuilder content: () -> Content) {
        self.depth = depth
        self.dark = dark
        self.content = content()
    }

    public var body: some View {
        GeometryReader { geometry in
            content
                .frame(width: geometry.size.width, height: geometry.size.height)
                .offset(x: offset)
                .background(IOS.backgroundView(dark))
                .onAppear { lastDepth = depth }
                .onChange(of: depth) { _, value in
                    let forward = value > lastDepth
                    lastDepth = value
                    guard value != 0 else {
                        offset = 0
                        return
                    }
                    offset = forward ? geometry.size.width * 0.9 : -geometry.size.width * 0.25
                    withAnimation(.easeOut(duration: 0.28)) {
                        offset = 0
                    }
                }
        }
    }
}

// MARK: - List header

/// The large title and the search field, inside the scroll content so they
/// scroll away with the list.
public struct IOSListHeader: View {
    @Environment(\.iosNavTitle) private var title
    @Environment(\.iosSearch) private var search
    @ObservedObject private var store: PreviewStore
    private let dark: Bool

    public init(store: PreviewStore, dark: Bool) {
        self.store = store
        self.dark = dark
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !title.isEmpty {
                Text(title)
                    .iosType(Device.largeTitle)
                    .lineLimit(1)
                    .minimumScaleFactor(0.7)
                    .padding(.horizontal, Device.cardInset)
                    .padding(.top, 4)
                    .padding(.bottom, search == nil ? 10 : 4)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if let search {
                IOSSearchRow(store: store, name: search, dark: dark)
                    .padding(.horizontal, Device.cardInset)
                    .padding(.top, 8)
                    .padding(.bottom, 10)
            }
        }
    }
}

/// The search field with magnifier and, while active, "Abbrechen".
public struct IOSSearchRow: View {
    @ObservedObject private var store: PreviewStore
    @Environment(\.iosKeyboardFocus) private var keyboardFocus
    private let name: String
    private let dark: Bool
    @State private var focused = false

    public init(store: PreviewStore, name: String, dark: Bool) {
        self.store = store
        self.name = name
        self.dark = dark
    }

    public var body: some View {
        HStack(spacing: 8) {
            HStack(spacing: 7) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(IOS.secondaryLabel(dark))
                KitTextField(
                    text: Binding(
                        get: { store.string(name) },
                        set: { store.set(name, .string($0)) }
                    ),
                    placeholder: "Suchen",
                    dark: dark
                ) { value in
                    focused = value
                    keyboardFocus?(value)
                }
                .frame(height: 24)
                if !store.string(name).isEmpty {
                    Button {
                        store.set(name, .string(""))
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 16))
                            .foregroundStyle(IOS.secondaryLabel(dark))
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 13)
            .frame(height: Device.searchHeight)
            .background(
                IOSGlass(
                    shape: Capsule(),
                    dark: dark,
                    shadow: false
                )
            )
            .overlay(
                Capsule().strokeBorder(
                    focused ? IOS.blue.opacity(0.65) : Color.clear,
                    lineWidth: 1.2
                )
            )
            if focused || !store.string(name).isEmpty {
                Button("Abbrechen") {
                    store.set(name, .string(""))
                    focused = false
                    keyboardFocus?(false)
                }
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(IOS.blue)
                .padding(.horizontal, 14)
                .frame(height: Device.searchHeight)
                .background(
                    IOSGlass(
                        shape: Capsule(),
                        dark: dark,
                        shadow: false
                    )
                )
                .buttonStyle(.plain)
                .transition(.move(edge: .trailing).combined(with: .opacity))
            }
        }
        .animation(.easeInOut(duration: 0.2), value: focused)
        .onDisappear {
            if focused { keyboardFocus?(false) }
        }
    }
}

// MARK: - Tab bar

/// A tab bar with the content above it. The bar covers the home indicator
/// area, as on a real iPhone, and hides when a page is pushed.
public struct IOSTabContainer<Content: View, Bar: View>: View {
    private let dark: Bool
    private let hidden: Bool
    private let content: Content
    private let bar: Bar

    public init(dark: Bool, hidden: Bool, bar: Bar, @ViewBuilder content: () -> Content) {
        self.dark = dark
        self.hidden = hidden
        self.bar = bar
        self.content = content()
    }

    public var body: some View {
        ZStack(alignment: .bottom) {
            content
                .environment(\.iosTabBarInset, hidden ? 0 : 96)
            if !hidden {
                bar
                    .padding(.horizontal, 8)
                    .padding(.vertical, 6)
                    .frame(height: Device.tabBarHeight + 12)
                    .background(
                        IOSGlass(
                            shape: Capsule(),
                            dark: dark
                        )
                    )
                    .padding(.horizontal, 14)
                    .padding(.bottom, 18)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .background(IOS.backgroundView(dark))
        .animation(.easeInOut(duration: 0.25), value: hidden)
    }
}

// MARK: - Keyboard

/// The iOS keyboard, drawn below an active text field. Typing still goes to the
/// real field; the picture only shows how the screen looks on a phone.
public struct IOSKeyboard: View {
    private let dark: Bool
    private let rows = ["qwertzuiop", "asdfghjkl", "yxcvbnm"]

    public init(dark: Bool) {
        self.dark = dark
    }

    public var body: some View {
        VStack(spacing: Device.keyboardGap) {
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                HStack(spacing: Device.keyboardGap) {
                    // The third row carries Shift on the left and Delete on the
                    // right, as on a real iPhone.
                    if index == 2 {
                        special("arrow.up", width: 40)
                    }
                    ForEach(Array(row.map(String.init)), id: \.self) { key in
                        Text(key)
                            .font(.system(size: 23, weight: .medium))
                            .frame(maxWidth: .infinity)
                            .frame(height: Device.keyboardKeyHeight)
                            .background(keyBackground(corner: 10))
                    }
                    if index == 2 {
                        special("delete.left", width: 40)
                    }
                }
                .padding(.horizontal, index == 0 ? 3 : (index == 1 ? 22 : 3))
            }
            HStack(spacing: Device.keyboardGap) {
                Text("123")
                    .font(.system(size: 15, weight: .semibold))
                    .frame(width: 44, height: Device.keyboardKeyHeight)
                    .background(keyBackground(corner: 10))
                special("globe", width: 44)
                Text("Leertaste")
                    .font(.system(size: 15, weight: .medium))
                    .frame(maxWidth: .infinity)
                    .frame(height: Device.keyboardKeyHeight)
                    .background(keyBackground(corner: 10))
                Text("return")
                    .font(.system(size: 15, weight: .semibold))
                    .frame(width: 88, height: Device.keyboardKeyHeight)
                    .background(keyBackground(corner: 10))
            }
            .padding(.horizontal, 3)
            Spacer(minLength: 0)
        }
        .padding(.top, 12)
        .padding(.bottom, Device.safeBottom)
        .frame(height: Device.keyboardHeight)
        .background(
            IOSGlass(
                shape: UnevenRoundedRectangle(
                    topLeadingRadius: 28,
                    bottomLeadingRadius: 0,
                    bottomTrailingRadius: 0,
                    topTrailingRadius: 28
                ),
                dark: dark,
                shadow: false
            )
        )
        .overlay(alignment: .top) {
            Rectangle()
                .fill(Color.white.opacity(dark ? 0.20 : 0.60))
                .frame(height: 1)
        }
        .shadow(color: .black.opacity(dark ? 0.24 : 0.10), radius: 16, x: 0, y: -4)
        .allowsHitTesting(false)
    }

    private func special(_ symbol: String, width: CGFloat) -> some View {
        Image(systemName: symbol)
            .font(.system(size: 17, weight: .semibold))
            .frame(width: width, height: Device.keyboardKeyHeight)
            .background(keyBackground(corner: 10))
    }

    private func keyBackground(corner: CGFloat) -> some View {
        RoundedRectangle(cornerRadius: corner)
            .fill(Color.white.opacity(dark ? 0.14 : 0.78))
            .overlay(
                RoundedRectangle(cornerRadius: corner)
                    .strokeBorder(Color.white.opacity(dark ? 0.20 : 0.90), lineWidth: 0.8)
            )
            .shadow(color: .black.opacity(dark ? 0.18 : 0.10), radius: 1.5, x: 0, y: 1)
    }
}

// MARK: - Controls

/// The iOS progress view: a 4 pt rounded track with a blue fill, instead of
/// the macOS bar or spinner.
public struct IOSProgressView: View {
    private let value: Double?
    private let dark: Bool
    @State private var spin = false

    public init(value: Double?, dark: Bool) {
        self.value = value
        self.dark = dark
    }

    public var body: some View {
        if let value {
            GeometryReader { geometry in
                let fraction = min(max(value, 0), 1)
                ZStack(alignment: .leading) {
                    IOSGlass(
                        shape: Capsule(),
                        dark: dark,
                        shadow: false
                    )
                    Capsule()
                        .fill(IOS.blue)
                        .frame(width: max(0, geometry.size.width * CGFloat(fraction)))
                }
            }
            .frame(height: Device.sliderTrack)
        } else {
            ZStack {
                Circle()
                    .fill(Color.white.opacity(dark ? 0.08 : 0.55))
                Circle()
                    .trim(from: 0.08, to: 0.78)
                    .stroke(
                        IOS.blue,
                        style: StrokeStyle(lineWidth: 3, lineCap: .round)
                    )
                    .rotationEffect(.degrees(spin ? 360 : 0))
            }
            .frame(width: 22, height: 22)
            .onAppear {
                withAnimation(.linear(duration: 0.9).repeatForever(autoreverses: false)) {
                    spin = true
                }
            }
        }
    }
}

/// The iOS switch: 51 x 31, green when on, white knob with a soft shadow.
public struct IOSSwitch: View {
    private let isOn: Bool
    private let dark: Bool
    private let onChange: (Bool) -> Void

    public init(isOn: Bool, dark: Bool, onChange: @escaping (Bool) -> Void) {
        self.isOn = isOn
        self.dark = dark
        self.onChange = onChange
    }

    public var body: some View {
        ZStack(alignment: isOn ? .trailing : .leading) {
            if isOn {
                Capsule().fill(IOS.green)
            } else {
                IOSGlass(shape: Capsule(), dark: dark, shadow: false)
            }
            Circle()
                .fill(Color.white)
                .overlay(Circle().strokeBorder(Color.white.opacity(0.9), lineWidth: 0.6))
                .shadow(color: .black.opacity(0.22), radius: 3, x: 0, y: 1.5)
                .padding(2)
        }
        .frame(width: Device.switchWidth, height: Device.switchHeight)
        .overlay(
            Capsule().strokeBorder(Color.white.opacity(dark ? 0.26 : 0.72), lineWidth: 0.8)
        )
        .animation(.spring(response: 0.28, dampingFraction: 0.78), value: isOn)
        .contentShape(Capsule())
        .onTapGesture { onChange(!isOn) }
    }
}

/// The iOS slider: a 4 pt track, blue fill and a 28 pt white knob.
public struct IOSSlider: View {
    @Binding private var value: Double
    private let dark: Bool

    public init(value: Binding<Double>, dark: Bool) {
        self._value = value
        self.dark = dark
    }

    public var body: some View {
        GeometryReader { geometry in
            let width = max(geometry.size.width, 1)
            let fraction = min(max(value, 0), 1)
            ZStack(alignment: .leading) {
                IOSGlass(
                    shape: Capsule(),
                    dark: dark,
                    shadow: false
                )
                .frame(height: Device.sliderTrack)
                Capsule()
                    .fill(IOS.blue)
                    .frame(width: width * CGFloat(fraction), height: Device.sliderTrack)
                Circle()
                    .fill(Color.white)
                    .overlay(Circle().strokeBorder(Color.white.opacity(0.9), lineWidth: 0.8))
                    .shadow(color: .black.opacity(0.22), radius: 4, x: 0, y: 2)
                    .frame(width: Device.sliderKnob, height: Device.sliderKnob)
                    .offset(x: width * CGFloat(fraction) - Device.sliderKnob / 2)
            }
            .frame(height: Device.sliderKnob)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { drag in
                        value = min(max(Double(drag.location.x / width), 0), 1)
                    }
            )
        }
        .frame(height: Device.sliderKnob)
    }
}

/// A segmented control as iOS draws it: grey track, white selected pill.
public struct IOSSegmented: View {
    private let options: [String]
    private let selected: String
    private let dark: Bool
    private let onSelect: (String) -> Void
    @Namespace private var pill

    public init(options: [String], selected: String, dark: Bool, onSelect: @escaping (String) -> Void) {
        self.options = options
        self.selected = selected
        self.dark = dark
        self.onSelect = onSelect
    }

    public var body: some View {
        HStack(spacing: 0) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                let isSelected = option == selected
                Text(option)
                    .font(.system(size: 14, weight: isSelected ? .semibold : .medium))
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                    .frame(maxWidth: .infinity, minHeight: Device.segmentedHeight - 6)
                    .contentShape(Capsule())
                    .onTapGesture { onSelect(option) }
                    .background {
                        if isSelected {
                            IOSGlass(
                                shape: Capsule(),
                                dark: dark,
                                shadow: false
                            )
                            .shadow(color: .black.opacity(dark ? 0.22 : 0.10), radius: 4, x: 0, y: 2)
                            .matchedGeometryEffect(id: "segmented", in: pill)
                        }
                    }
            }
        }
        .padding(3)
        .background(
            IOSGlass(
                shape: Capsule(),
                dark: dark,
                shadow: false
            )
        )
    }
}

/// A picker wheel, as iOS shows it inside a form.
public struct IOSWheelPicker: View {
    private let options: [String]
    private let selected: String
    private let dark: Bool
    private let onSelect: (String) -> Void
    private let rowHeight: CGFloat = 32

    public init(options: [String], selected: String, dark: Bool, onSelect: @escaping (String) -> Void) {
        self.options = options
        self.selected = selected
        self.dark = dark
        self.onSelect = onSelect
    }

    public var body: some View {
        ZStack {
            IOSGlass(
                shape: RoundedRectangle(cornerRadius: 18),
                dark: dark,
                shadow: false
            )
            .frame(height: rowHeight + 8)
            .padding(.horizontal, 8)
            VStack(spacing: 0) {
                ForEach(Array(options.enumerated()), id: \.offset) { index, option in
                    Text(option)
                        .font(.system(size: 21, weight: index == current ? .medium : .regular))
                        .foregroundStyle(index == current ? IOS.label(dark) : IOS.secondaryLabel(dark))
                        .frame(height: rowHeight)
                        .frame(maxWidth: .infinity)
                        .contentShape(Rectangle())
                        .onTapGesture { onSelect(option) }
                }
            }
            .offset(y: CGFloat(2 - current) * rowHeight)
        }
        .frame(height: rowHeight * 5)
        .clipped()
    }

    private var current: Int {
        options.firstIndex(of: selected) ?? 0
    }
}

/// A stepper with the iOS plus and minus on the right.
public struct IOSStepper: View {
    private let label: String
    private let value: Double
    private let dark: Bool
    private let onChange: (Double) -> Void

    public init(label: String, value: Double, dark: Bool, onChange: @escaping (Double) -> Void) {
        self.label = label
        self.value = value
        self.dark = dark
        self.onChange = onChange
    }

    public var body: some View {
        HStack {
            Text(label)
                .font(.system(size: 17))
            Spacer(minLength: 8)
            HStack(spacing: 0) {
                step(symbol: "minus", enabled: value > 0) { onChange(value - 1) }
                Rectangle()
                    .fill(IOS.separator(dark))
                    .frame(width: IOS.hairline)
                step(symbol: "plus", enabled: true) { onChange(value + 1) }
            }
            .frame(width: Device.stepperWidth, height: Device.stepperHeight)
            .background(
                IOSGlass(
                    shape: Capsule(),
                    dark: dark,
                    shadow: false
                )
            )
            .overlay(Capsule().strokeBorder(Color.white.opacity(dark ? 0.24 : 0.7), lineWidth: 0.8))
        }
    }

    private func step(symbol: String, enabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 16, weight: .semibold))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .opacity(enabled ? 1 : 0.35)
    }
}

/// An alert as iOS draws it: 270 pt wide, stacked buttons and hairlines.
public struct IOSAlertButtonStyle: ButtonStyle {
    private let dark: Bool

    public init(dark: Bool) {
        self.dark = dark
    }

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 17, weight: .medium))
            .foregroundStyle(IOS.blue)
            .frame(maxWidth: .infinity, minHeight: Device.alertButtonHeight)
            .background(configuration.isPressed ? Color.white.opacity(dark ? 0.10 : 0.35) : Color.clear)
            .contentShape(Rectangle())
    }
}

// MARK: - Popup menu

/// One row of a popup menu, as a picker or a context menu shows it.
public struct IOSMenuItem {
    public let title: String
    public let isSelected: Bool
    public let action: () -> Void

    public init(_ title: String, isSelected: Bool = false, action: @escaping () -> Void) {
        self.title = title
        self.isSelected = isSelected
        self.action = action
    }
}

/// A menu that is open over the preview: where it sits, and what it offers.
/// It lives in `PreviewUI`, so the root can draw it above every page and no
/// card or sheet clips it.
public struct IOSPopup {
    public let items: [IOSMenuItem]
    /// The row the menu belongs to, in the preview's own points.
    public let anchor: CGRect

    public init(items: [IOSMenuItem], anchor: CGRect) {
        self.items = items
        self.anchor = anchor
    }
}

/// A popup menu as iOS draws it: 250 pt wide, a blur behind, 44 pt rows and a
/// checkmark on the selected row.
public struct IOSPopupCard: View {
    private let popup: IOSPopup
    private let dark: Bool
    private let onClose: () -> Void

    public init(popup: IOSPopup, dark: Bool, onClose: @escaping () -> Void) {
        self.popup = popup
        self.dark = dark
        self.onClose = onClose
    }

    public var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(popup.items.enumerated()), id: \.offset) { index, item in
                Button {
                    item.action()
                    onClose()
                } label: {
                    HStack(spacing: 8) {
                        Text(item.title)
                            .iosType(Device.body)
                            .lineLimit(1)
                        Spacer(minLength: 8)
                        if item.isSelected {
                            Image(systemName: "checkmark")
                                .font(.system(size: 15, weight: .semibold))
                        }
                    }
                    .foregroundStyle(IOS.label(dark))
                    .padding(.horizontal, 18)
                    .frame(height: 46)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                if index < popup.items.count - 1 {
                    Rectangle()
                        .fill(IOS.separator(dark))
                        .frame(height: IOS.hairline)
                        .padding(.leading, 18)
                }
            }
        }
        .frame(width: 250)
        .background(
            IOSGlass(
                shape: RoundedRectangle(cornerRadius: 22),
                dark: dark
            )
        )
        .clipShape(RoundedRectangle(cornerRadius: 22))
        .transition(.scale(scale: 0.92, anchor: .top).combined(with: .opacity))
    }
}

/// Where a row sits on the screen, so a menu can open next to it.
public struct IOSAnchorKey: PreferenceKey {
    public static var defaultValue: CGRect = .zero
    public static func reduce(value: inout CGRect, nextValue: () -> CGRect) {
        let next = nextValue()
        if next != .zero { value = next }
    }
}

/// A row that opens a popup menu, like `Picker` in a form. It draws its own
/// chevron, so no macOS popup button appears.
public struct IOSMenuButton: View {
    private let title: String
    private let value: String
    private let dark: Bool
    private let items: [IOSMenuItem]
    private let onOpen: (CGRect) -> Void
    @State private var frame: CGRect = .zero

    public init(title: String, value: String, dark: Bool, items: [IOSMenuItem], onOpen: @escaping (CGRect) -> Void) {
        self.title = title
        self.value = value
        self.dark = dark
        self.items = items
        self.onOpen = onOpen
    }

    public var body: some View {
        HStack(spacing: 6) {
            Text(title)
                .iosType(Device.body)
            Spacer(minLength: 8)
            Text(value)
                .iosType(Device.body)
                .foregroundStyle(IOS.secondaryLabel(dark))
                .padding(.horizontal, 10)
                .padding(.vertical, 4)
                .background(Capsule().fill(Color.white.opacity(dark ? 0.07 : 0.45)))
            Image(systemName: "chevron.up.chevron.down")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(IOS.chevron(dark))
        }
        .background(
            GeometryReader { proxy in
                Color.clear.preference(key: IOSAnchorKey.self, value: proxy.frame(in: .named("iosRoot")))
            }
        )
        .onPreferenceChange(IOSAnchorKey.self) { frame = $0 }
        .contentShape(Rectangle())
        .onTapGesture { onOpen(frame) }
    }
}
