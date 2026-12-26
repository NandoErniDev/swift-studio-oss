import SwiftUI

// MARK: - Theme

enum Theme {
    static func color(_ ref: ColorRef) -> Color {
        let base: Color
        switch ref.name.lowercased() {
        case "primary": base = .primary
        case "secondary": base = .secondary
        case "blue": base = .blue
        case "red": base = .red
        case "pink": base = .pink
        case "purple": base = .purple
        case "indigo": base = .indigo
        case "teal": base = .teal
        case "cyan": base = .cyan
        case "mint": base = .mint
        case "green": base = .green
        case "yellow": base = .yellow
        case "orange": base = .orange
        case "brown": base = .brown
        case "gray", "grey": base = .gray
        case "black": base = .black
        case "white": base = .white
        case "clear": base = .clear
        case "accent": base = .accentColor
        case "background": base = Color(.windowBackgroundColor)
        default: base = .primary
        }
        return base.opacity(ref.opacity)
    }

    static func font(_ style: String?, size: CGFloat?, weight: String?) -> Font {
        var font: Font
        if let size {
            font = .system(size: size)
        } else {
            switch style {
            case "largeTitle": font = .system(.largeTitle)
            case "title": font = .system(.title)
            case "title2": font = .system(.title2)
            case "title3": font = .system(.title3)
            case "headline": font = .system(.headline)
            case "subheadline": font = .system(.subheadline)
            case "callout": font = .system(.callout)
            case "caption": font = .system(.caption)
            case "caption2": font = .system(.caption2)
            case "footnote": font = .system(.footnote)
            case "mono": font = .system(.body, design: .monospaced)
            default: font = .system(.body)
            }
        }
        if let weight {
            font = font.weight(weightValue(weight))
        }
        return font
    }

    static func weightValue(_ w: String) -> Font.Weight {
        switch w {
        case "ultraLight": return .ultraLight
        case "thin": return .thin
        case "light": return .light
        case "regular": return .regular
        case "medium": return .medium
        case "semibold": return .semibold
        case "bold": return .bold
        case "heavy": return .heavy
        case "black": return .black
        default: return .regular
        }
    }

    static func alignment(_ name: String?) -> Alignment {
        switch name {
        case "topLeading": return .topLeading
        case "top": return .top
        case "topTrailing": return .topTrailing
        case "leading": return .leading
        case "center": return .center
        case "trailing": return .trailing
        case "bottomLeading": return .bottomLeading
        case "bottom": return .bottom
        case "bottomTrailing": return .bottomTrailing
        default: return .center
        }
    }

    static func horizontalAlignment(_ name: String?) -> HorizontalAlignment {
        switch name {
        case "leading": return .leading
        case "trailing": return .trailing
        default: return .center
        }
    }

    static func verticalAlignment(_ name: String?) -> VerticalAlignment {
        switch name {
        case "top": return .top
        case "bottom": return .bottom
        case "firstTextBaseline": return .firstTextBaseline
        default: return .center
        }
    }
}
