import Foundation

/// One literal-ish value in the preview subset.
public enum Value: Equatable {
    case string(String)
    case number(Double)
    case bool(Bool)
    case member(String)        // e.g. .title, .red, .center, $name, \.self
    case range(Int, Int, Bool) // 0..<5 -> (0, 5, false), 1...3 -> (1, 3, true)
    case list([String])        // ["A", "B"]
    case none
}

/// A value that lives in `@State`.
public enum StateValue: Equatable {
    case number(Double)
    case string(String)
    case bool(Bool)

    public var text: String {
        switch self {
        case .number(let value):
            if value.rounded() == value {
                return String(Int(value))
            }
            // Keep counters readable: 0.4 instead of 0.40000000000000002.
            var text = String(format: "%.2f", value)
            while text.hasSuffix("0") { text.removeLast() }
            if text.hasSuffix(".") { text.removeLast() }
            return text
        case .string(let text):
            return text
        case .bool(let value):
            return value ? "true" : "false"
        }
    }

    public var number: Double {
        switch self {
        case .number(let value): return value
        case .bool(let value): return value ? 1 : 0
        case .string: return 0
        }
    }
}

public struct StateDecl {
    var name: String
    var value: StateValue
}

/// `count += 1`, `name = "Buffy"`, `on.toggle()`, `dismiss()`.
public struct Action {
    var name: String
    var op: String
    var value: StateValue
    /// Set when the right side is an array literal, e.g. `items = ["A", "B"]`.
    var list: [String]? = nil
}

/// One argument, with its label when the call site has one (`text: $name`).
public struct LabeledValue: Equatable {
    public var label: String
    public var value: Value

    public init(label: String, value: Value) {
        self.label = label
        self.value = value
    }
}

/// What a `ForEach` walks over.
public enum LoopSpec: Equatable {
    case range(start: Int, end: Int, closed: Bool)
    case array(name: String)
    /// `items.filter { $0.contains(query) }`
    case filtered(array: String, query: String)
    /// `items.sorted { $0.preis < $1.preis }`
    case sorted(array: String, key: String, ascending: Bool)
    /// `items.map { $0.preis }`
    case mapped(array: String, key: String)
    /// `items.filter { $0.preis > 10 }`
    case compared(array: String, key: String, op: String, value: Double)
}

/// A boxed `ViewNode`, for a property that cannot hold one directly.
public final class Destination {
    public var node: ViewNode

    public init(_ node: ViewNode) {
        self.node = node
    }
}

/// A view as written in the source, before it is turned into SwiftUI.
public struct ViewNode {
    var name: String
    var args: [Value]
    var labels: [LabeledValue] = []
    var children: [ViewNode]
    var modifiers: [Modifier]
    var line: Int
    var action: Action?
    /// All statements of a button closure; `action` is the first one.
    var actions: [Action] = []
    /// Set for `ForEach`; `children` holds the loop body.
    var loop: LoopSpec?
    /// `NavigationLink(destination: SomeView())`: the pushed view, while
    /// `children` is the row label. Boxed, because `ViewNode` is a value type.
    var destination: Destination?
    /// Name of the loop variable inside a `ForEach` closure.
    var element: String?
}

public struct Modifier {
    var name: String
    var args: [Value]
    var labels: [LabeledValue] = []
    var children: [ViewNode] = []
    /// Second closure, e.g. `message:` in `.alert(...) { } message: { }`.
    var messageChildren: [ViewNode] = []
    /// Statements from `.task { }` or `.onAppear { }`.
    var actions: [Action] = []
    var line: Int = 0
}

/// Errors are reported, never thrown at the user, so the old preview can stay.
public struct PreviewIssue: Equatable {
    public var message: String
    public var line: Int

    public init(message: String, line: Int) {
        self.message = message
        self.line = line
    }
}

/// One value of a model type (`Buch(titel: "Der Process", ...)`). A class on
/// purpose: a `ForEach` row, a pushed view and a toggle all share the same
/// object, so a favourite flipped in the detail page shows in the list.
public final class Record {
    public var type: String
    public var fields: [String: StateValue]
    /// Nested model values: `buch.autor` is a `Record` too.
    public var children: [String: Record] = [:]
    /// Arrays of simple values: `[String]`, `[Int]`.
    public var lists: [String: [StateValue]] = [:]
    /// Arrays of nested models: `[Kapitel]`.
    public var records: [String: [Record]] = [:]
    /// The type the record belongs to, for computed properties and methods.
    public var decl: ModelDecl?

    public init(type: String, fields: [String: StateValue]) {
        self.type = type
        self.fields = fields
    }

    public func value(_ name: String) -> StateValue? {
        fields[name]
    }

    /// The text a row shows when the record is used without a field name.
    public func title() -> String {
        for key in ["titel", "title", "name", "headline"] {
            if let text = fields[key] { return text.text }
        }
        return type
    }
}

/// A data type from the project: `struct Buch { … }` or
/// `@Observable class Buch { … }` / `ObservableObject`.
public struct ModelDecl {
    public var name: String
    /// Declared order, so a JSON file fills the fields in the same order.
    public var fields: [String]
    public var defaults: [String: StateValue]
    public var isClass: Bool
    /// Field name -> declared type (`Autor`, `[Kapitel]`, `String`).
    public var fieldTypes: [String: String] = [:]
    /// `var preisInFranken: Double { preis * 0.9 }`, body text.
    public var computed: [String: String] = [:]
    /// `func beschreibung() -> String { … }`, body text.
    public var methods: [String: String] = [:]
}

/// A `struct Name: View { ... }` in the same file.
public struct ViewDecl {
    public var name: String
    /// Properties that must be passed at the call site (`let item: String`).
    public var parameters: [String]
    public var body: ViewNode
    public var line: Int
    /// True when the struct declares `@Environment(\.dismiss)`.
    public var hasDismiss: Bool = false
}

/// State that belongs to the parse result and to the running preview.
public final class PreviewModel {
    public static let shared = PreviewModel()

    /// All view structs of the last parse, by name.
    public var views: [String: ViewDecl] = [:]
    /// Literal arrays (`let names = ["A"]`, `@State var items = ["x"]`).
    public var arrays: [String: [String]] = [:]
    /// Data types of the project, by name.
    public var models: [String: ModelDecl] = [:]
    /// Sample data: `Buch.all` (and `all`), from a literal or a JSON file.
    public var samples: [String: [Record]] = [:]
    /// Computed lists (`var buecher: [Buch] { Buch.alle.filter { … } }`).
    public var loops: [String: LoopSpec] = [:]
    /// `@AppStorage("key") var name` -> the key in UserDefaults.
    public var appStorage: [String: String] = [:]
    /// Names declared as `@Environment(\.dismiss)` per view struct.
    public var dismissNames: [String: Set<String>] = [:]
    /// Views whose `.task`/`.onAppear` already ran, so they run only once.
    public var appeared: Set<String> = []

    public func reset() {
        views.removeAll()
        arrays.removeAll()
        models.removeAll()
        samples.removeAll()
        loops.removeAll()
        appStorage.removeAll()
        dismissNames.removeAll()
        appeared.removeAll()
    }
}
