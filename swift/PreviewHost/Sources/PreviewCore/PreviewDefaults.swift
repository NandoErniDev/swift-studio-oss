import Foundation

/// `@AppStorage` and `UserDefaults` for the preview. Each project gets its own
/// suite, so two examples never share a favourite or a counter. The values are
/// real user defaults: they survive a restart and `defaults read` shows them.
public enum PreviewDefaults {
    /// Stable name from the project path, e.g.
    /// `ch.naerdev.swiftstudio.preview.6f2a1c…`.
    public static func suiteName(for root: String?) -> String {
        var hash: UInt64 = 0xcbf2_9ce4_8422_2325
        for byte in (root ?? "").utf8 {
            hash ^= UInt64(byte)
            hash = hash &* 0x0000_0100_0000_01b3
        }
        return "ch.naerdev.swiftstudio.preview." + String(hash, radix: 16)
    }

    public static var suite: UserDefaults {
        let name = suiteName(for: PreviewProject.root)
        return UserDefaults(suiteName: name) ?? .standard
    }

    public static var suiteLabel: String {
        suiteName(for: PreviewProject.root)
    }

    /// The key in UserDefaults for a property name.
    public static func key(_ name: String) -> String {
        PreviewModel.shared.appStorage[name] ?? name
    }

    /// Read a saved value for a declared property, if there is one.
    public static func stored(_ name: String, kind: StateValue) -> StateValue? {
        let key = key(name)
        let defaults = suite
        guard defaults.object(forKey: key) != nil else { return nil }
        switch kind {
        case .string:
            return .string(defaults.string(forKey: key) ?? "")
        case .number:
            return .number(defaults.double(forKey: key))
        case .bool:
            return .bool(defaults.bool(forKey: key))
        }
    }

    public static func save(_ name: String, _ value: StateValue) {
        guard PreviewModel.shared.appStorage[name] != nil else { return }
        let defaults = suite
        switch value {
        case .string(let text): defaults.set(text, forKey: key(name))
        case .number(let number): defaults.set(number, forKey: key(name))
        case .bool(let flag): defaults.set(flag, forKey: key(name))
        }
    }
}
