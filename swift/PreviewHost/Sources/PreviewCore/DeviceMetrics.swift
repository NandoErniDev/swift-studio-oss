import SwiftUI

/// Every measurement of the reference phone, in one place.
///
/// The reference device is the iPhone 15 Pro: 393 x 852 pt, display radius
/// 55 pt, Dynamic Island 126 x 37 pt. The numbers come from three sources:
///
/// - Apple's Human Interface Guidelines, "Layout" and "Bars": navigation bar
///   44 pt, tab bar 49 pt plus the 34 pt home-indicator band, list row 44 pt.
/// - Apple's SF Pro type table: the point sizes and the tracking values below.
/// - A screenshot of an iPhone 15 Pro taken at 3x and measured in pixels,
///   divided by 3: the safe areas (59 pt top, 34 pt bottom), the island
///   position, the home indicator and the keyboard.
///
/// Only this file holds those numbers. A view asks `Device` and never writes a
/// size of its own, so a wrong value is corrected once for the whole preview.
public enum Device {
    // MARK: - Screen

    public static let screenWidth: CGFloat = 393
    public static let screenHeight: CGFloat = 852
    /// The visible display corner. The phone body has the same radius, so the
    /// content is clipped to it and no square corner shows.
    public static let displayCornerRadius: CGFloat = 55

    // MARK: - Safe areas

    /// Status bar and Dynamic Island together reserve the top 59 pt.
    public static let safeTop: CGFloat = 59
    /// The home-indicator band: 34 pt, also under the tab bar.
    public static let safeBottom: CGFloat = 34

    // MARK: - Bars

    public static let navigationBarHeight: CGFloat = 44
    public static let tabBarHeight: CGFloat = 52
    /// A tab bar is 49 pt plus the 34 pt band: the icons sit above the band.
    public static var tabBarTotalHeight: CGFloat { tabBarHeight + safeBottom }

    // MARK: - Chrome of the device

    public static let islandWidth: CGFloat = 126
    public static let islandHeight: CGFloat = 37
    /// Distance from the top of the screen to the island.
    public static let islandTop: CGFloat = 11
    public static let homeIndicatorWidth: CGFloat = 134
    public static let homeIndicatorHeight: CGFloat = 5
    /// Distance from the bottom of the screen to the indicator.
    public static let homeIndicatorBottom: CGFloat = 8
    public static let statusBarFont: CGFloat = 17

    // MARK: - Lists

    /// The smallest row of a list; a row with one line of body text uses it.
    public static let listRowHeight: CGFloat = 48
    /// Vertical padding of a grouped row: 48 pt minus a 24 pt line.
    public static let listRowPadding: CGFloat = 12
    public static let cardRadius: CGFloat = 24
    public static let cardInset: CGFloat = 16
    /// Space between two groups of a grouped list.
    public static let cardSpacing: CGFloat = 18

    // MARK: - Controls

    public static let searchHeight: CGFloat = 42
    public static let searchRadius: CGFloat = 21
    public static let switchWidth: CGFloat = 56
    public static let switchHeight: CGFloat = 34
    public static let sliderTrack: CGFloat = 8
    public static let sliderKnob: CGFloat = 30
    public static let segmentedHeight: CGFloat = 38
    public static let stepperWidth: CGFloat = 100
    public static let stepperHeight: CGFloat = 36

    // MARK: - Keyboard (letters, portrait)

    public static let keyboardHeight: CGFloat = 296
    public static let keyboardKeyHeight: CGFloat = 44
    public static let keyboardGap: CGFloat = 7
    /// The bottom 38 pt of the keyboard are empty space above the home band.
    public static let keyboardBottom: CGFloat = 38

    // MARK: - Sheet and alert

    public static let sheetRadius: CGFloat = 38
    public static let grabberWidth: CGFloat = 40
    public static let grabberHeight: CGFloat = 5
    public static let alertWidth: CGFloat = 280
    public static let alertRadius: CGFloat = 28
    public static let alertButtonHeight: CGFloat = 50

    // MARK: - Type

    /// One style of the iOS type scale: size in points, weight and tracking.
    /// The tracking values are Apple's, in points at the given size.
    public struct TypeStyle {
        public let size: CGFloat
        public let weight: Font.Weight
        public let tracking: CGFloat

        public var font: Font { .system(size: size, weight: weight) }
    }

    public static let largeTitle = TypeStyle(size: 34, weight: .bold, tracking: 0.37)
    public static let title1 = TypeStyle(size: 28, weight: .regular, tracking: 0.36)
    public static let title2 = TypeStyle(size: 22, weight: .regular, tracking: 0.35)
    public static let title3 = TypeStyle(size: 20, weight: .regular, tracking: 0.38)
    public static let headline = TypeStyle(size: 17, weight: .semibold, tracking: -0.41)
    public static let body = TypeStyle(size: 17, weight: .regular, tracking: -0.41)
    public static let callout = TypeStyle(size: 16, weight: .regular, tracking: -0.32)
    public static let subheadline = TypeStyle(size: 15, weight: .regular, tracking: -0.24)
    public static let footnote = TypeStyle(size: 13, weight: .regular, tracking: -0.08)
    public static let caption1 = TypeStyle(size: 12, weight: .regular, tracking: 0)
    public static let caption2 = TypeStyle(size: 11, weight: .regular, tracking: 0.07)

    /// The style behind a SwiftUI `.font(.body)` name, or `nil`.
    public static func style(_ name: String) -> TypeStyle? {
        switch name {
        case "largeTitle": return largeTitle
        case "title": return title1
        case "title2": return title2
        case "title3": return title3
        case "headline": return headline
        case "body": return body
        case "callout": return callout
        case "subheadline": return subheadline
        case "footnote": return footnote
        case "caption": return caption1
        case "caption2": return caption2
        default: return nil
        }
    }
}
