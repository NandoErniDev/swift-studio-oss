import AppKit
import SwiftUI

/// Holds `@State` values between frames and lets buttons change them.
public final class PreviewStore: ObservableObject {
    @Published public var values: [String: StateValue] = [:]
    /// Bumped when a model object changes (`book.favorite.toggle()`), because
    /// that mutation does not go through `values`.
    @Published public var revision = 0

    public init() {}

    /// Redraw after a record changed.
    public func touch() {
        revision += 1
    }

    public func load(_ declarations: [StateDecl], reset: Bool) {
        if reset {
            values.removeAll()
        }
        for declaration in declarations where values[declaration.name] == nil {
            // `@AppStorage` keeps what the last run wrote.
            values[declaration.name] = PreviewDefaults.stored(declaration.name, kind: declaration.value)
                ?? declaration.value
        }
    }

    public func apply(_ action: Action) {
        apply(action, persist: true)
    }

    public func apply(_ action: Action, persist: Bool) {
        if let list = action.list {
            PreviewModel.shared.arrays[action.name] = list
            values[action.name] = .number(Double(list.count))
            return
        }
        let current = values[action.name]
        switch action.op {
        case "+=":
            switch (current, action.value) {
            case (.string(let text), .string(let add)):
                values[action.name] = .string(text + add)
            default:
                values[action.name] = .number((current?.number ?? 0) + action.value.number)
            }
        case "-=":
            values[action.name] = .number((current?.number ?? 0) - action.value.number)
        case "=":
            values[action.name] = action.value
        case "toggle":
            values[action.name] = .bool(!(current?.number ?? 0).isZero)
        case "append":
            var list = PreviewModel.shared.arrays[action.name] ?? []
            list.append(action.value.text)
            PreviewModel.shared.arrays[action.name] = list
        case "removeAll":
            PreviewModel.shared.arrays[action.name] = []
        case "call":
            break
        default:
            break
        }
        if persist {
            PreviewDefaults.save(action.name, values[action.name] ?? .string(""))
        }
    }

    public func string(_ name: String) -> String {
        values[name]?.text ?? ""
    }

    public func number(_ name: String) -> Double {
        values[name]?.number ?? 0
    }

    public func boolean(_ name: String) -> Bool {
        values[name]?.number != 0
    }

    public func set(_ name: String, _ value: StateValue) {
        values[name] = value
        PreviewDefaults.save(name, value)
    }
}

/// Interpolate `\(name)` in a string literal with the current state.
public func interpolate(_ text: String, _ store: PreviewStore) -> String {
    interpolate(text, scope: [:], objects: [:], store)
}

public func interpolate(
    _ text: String,
    scope: [String: String],
    objects: [String: Record],
    _ store: PreviewStore
) -> String {
    guard text.contains("\\(") else { return text }
    var result = ""
    var index = text.startIndex
    while index < text.endIndex {
        if text[index] == "\\", text.index(after: index) < text.endIndex,
           text[text.index(after: index)] == "(" {
            var cursor = text.index(index, offsetBy: 2)
            var expression = ""
            var depth = 1
            while cursor < text.endIndex {
                if text[cursor] == "(" { depth += 1 }
                if text[cursor] == ")" {
                    depth -= 1
                    if depth == 0 { break }
                }
                expression.append(text[cursor])
                cursor = text.index(after: cursor)
            }
            if cursor < text.endIndex { cursor = text.index(after: cursor) }
            result += resolveExpression(expression, scope: scope, objects: objects, store)
            index = cursor
            continue
        }
        result.append(text[index])
        index = text.index(after: index)
    }
    return result
}

private func resolveExpression(
    _ raw: String,
    scope: [String: String],
    objects: [String: Record],
    _ store: PreviewStore
) -> String {
    var expression = raw.trimmingCharacters(in: .whitespaces)
    if expression.hasPrefix("String("), expression.hasSuffix(")") {
        expression = String(expression.dropFirst(7).dropLast())
    }
    // `Int(ziel * 100)` and `Int(value.rounded())`.
    if (expression.hasPrefix("Int(") || expression.hasPrefix("Double(")), expression.hasSuffix(")") {
        let rounding = expression.contains(".rounded()")
        let inner = expression
            .drop(while: { $0 != "(" }).dropFirst().dropLast()
            .replacingOccurrences(of: ".rounded()", with: "")
            .trimmingCharacters(in: .whitespaces)
        if let value = PreviewExpression.evaluate(
            inner,
            record: nil,
            scope: scope,
            objects: objects,
            store: store
        ) {
            let number = rounding ? value.number.rounded() : value.number
            return String(Int(number))
        }
    }
    // Arithmetic, nested fields, computed properties and formatters.
    if let value = PreviewExpression.evaluate(
        expression,
        record: nil,
        scope: scope,
        objects: objects,
        store: store
    ) {
        return value.text
    }
    // `book.favorit ? "★" : "☆"`
    if let ternary = splitTernary(expression) {
        let yes = truth(ternary.0, scope: scope, objects: objects, store)
        return resolveExpression(yes ? ternary.1 : ternary.2, scope: scope, objects: objects, store)
    }
    if expression.hasSuffix(".count") {
        let base = String(expression.dropLast(6))
        if let list = sample(base) { return String(list.count) }
        // `buecher.count` on a computed list, also with a search filter.
        if let loop = PreviewModel.shared.loops[base] {
            switch loop {
            case .array(let name):
                if let list = sample(name) { return String(list.count) }
            case .filtered(let name, let query):
                if let list = sample(name) {
                    let needle = store.string(query).lowercased()
                    guard !needle.isEmpty else { return String(list.count) }
                    let hits = list.filter { record in
                        record.fields.values.contains { $0.text.lowercased().contains(needle) }
                    }
                    return String(hits.count)
                }
            case .sorted(let name, _, _), .mapped(let name, _):
                if let list = sample(name) { return String(list.count) }
            default:
                break
            }
        }
        if let value = objectPath(base, objects) {
            if case .string(let text) = value { return String(text.count) }
        }
        return String(scope[base]?.count ?? store.string(base).count)
    }
    if let value = objectPath(expression, objects) {
        return value.text
    }
    // `a + b` and `index + 1`
    let parts = expression.split(separator: "+").map { $0.trimmingCharacters(in: .whitespaces) }
    if parts.count > 1 {
        var total = 0.0
        var text = ""
        var numeric = true
        for part in parts {
            if let number = Double(part) {
                total += number
            } else if let value = scope[part] {
                if let number = Double(value) { total += number } else { numeric = false; text += value }
            } else if let number = Double(store.string(part)), store.values[part] != nil {
                total += number
            } else if store.values[part] != nil {
                numeric = false
                text += store.string(part)
            } else {
                numeric = false
            }
        }
        if numeric {
            return StateValue.number(total).text
        }
        return text
    }
    if let value = scope[expression] { return value }
    if let value = store.values[expression] { return value.text }
    return ""
}

/// The sample data behind `Buch.all` or a bare `all`.
private func sample(_ key: String) -> [Record]? {
    let samples = PreviewModel.shared.samples
    if let list = samples[key] { return list }
    if let last = key.split(separator: ".").last, let list = samples[String(last)] { return list }
    return nil
}

/// `book.titel` — the field of a model object in scope.
private func objectPath(_ path: String, _ objects: [String: Record]) -> StateValue? {
    objectPath(path, objects, nil)
}

/// The same, with the store so computed properties can be evaluated.
private func objectPath(_ path: String, _ objects: [String: Record], _ store: PreviewStore?) -> StateValue? {
    let parts = path.split(separator: ".").map(String.init)
    guard let base = parts.first, let record = objects[base] else { return nil }
    guard parts.count > 1 else { return .string(record.title()) }
    if parts[1] == "count" { return .number(Double(record.fields.count)) }
    // A nested model (`buch.autor.name`) or a computed property.
    if let store {
        if let value = PreviewExpression.evaluate(path, record: nil, scope: [:], objects: objects, store: store) {
            return stateValue(value)
        }
    }
    if let child = record.children[parts[1]] {
        guard parts.count > 2 else { return .string(child.title()) }
        return child.fields[parts[2]]
    }
    if let body = record.decl?.computed[parts[1]], let store {
        if let value = PreviewExpression.evaluate(body, record: record, scope: [:], objects: objects, store: store) {
            return stateValue(value)
        }
    }
    return record.fields[parts[1]]
}

private func stateValue(_ value: PreviewValue) -> StateValue {
    switch value {
    case .number(let number): return .number(number)
    case .string(let text): return .string(text)
    case .bool(let flag): return .bool(flag)
    case .list(let items): return .number(Double(items.count))
    }
}

/// `a ? b : c` at the top level.
private func splitTernary(_ text: String) -> (String, String, String)? {
    guard let question = text.firstIndex(of: "?"), let colon = text.lastIndex(of: ":"),
          question < colon
    else { return nil }
    let condition = String(text[text.startIndex..<question]).trimmingCharacters(in: .whitespaces)
    let yes = String(text[text.index(after: question)..<colon]).trimmingCharacters(in: .whitespaces)
    let no = String(text[text.index(after: colon)...]).trimmingCharacters(in: .whitespaces)
    return (condition, yes, no)
}

private func truth(
    _ raw: String,
    scope: [String: String],
    objects: [String: Record],
    _ store: PreviewStore
) -> Bool {
    let text = raw.trimmingCharacters(in: .whitespaces)
    if text.contains("==") || text.contains("!=") || text.contains(">") || text.contains("<") {
        return PreviewExpression.truth(text, record: nil, scope: scope, objects: objects, store: store)
    }
    if text.hasPrefix("!") {
        return !truth(String(text.dropFirst()), scope: scope, objects: objects, store)
    }
    if text == "true" { return true }
    if text == "false" { return false }
    if let value = objectPath(text, objects) {
        switch value {
        case .bool(let flag): return flag
        case .number(let number): return number != 0
        case .string(let string): return !string.isEmpty
        }
    }
    if let value = store.values[text] { return value.number != 0 }
    if let value = scope[text] { return !value.isEmpty }
    return false
}

/// Turns a parsed ViewNode tree into real SwiftUI views.
public struct Renderer {
    public var dark: Bool
    /// Tab and navigation state. `nil` in the headless host.
    public var ui: PreviewUI?

    /// The preview sets this while a text field has focus.
    public var keyboard = false

    public init(dark: Bool, ui: PreviewUI? = nil) {
        self.dark = dark
        self.ui = ui
    }

    // MARK: - Context

    struct Context {
        var store: PreviewStore
        var ui: PreviewUI?
        var scope: [String: String]
        /// Loop elements and parameters that are model objects.
        var objects: [String: Record] = [:]
        /// Child property name -> parent `@State` key, for `@Binding` parameters.
        var bindings: [String: String] = [:]
        /// Alert buttons close the alert after they run their action.
        var dismissAfterAction = false
        /// A button in the navigation bar keeps its small size.
        var toolbar = false
        /// A button inside a sheet spans the sheet width.
        var sheet = false
        var dismiss: () -> Void

        func child(path: String) -> Context { self }
    }

    func makeContext(_ store: PreviewStore, dismiss: @escaping () -> Void) -> Context {
        Context(store: store, ui: ui, scope: [:], objects: [:], bindings: [:], dismiss: dismiss)
    }

    public func build(_ node: ViewNode, _ store: PreviewStore, path: String = "") -> AnyView {
        let context = makeContext(store) {
            if let ui, !ui.path.isEmpty {
                _ = ui.path.popLast()
            }
        }
        let body = build(node, context, path)
        // Only the top-level call owns the modals, so a sheet on a List inside
        // the NavigationStack still appears over the whole preview.
        guard path.isEmpty else { return body }
        return AnyView(withOverlays(body, node, store))
    }

    /// The dimmed layer behind a modal. A `Color` stops clicks, so nothing
    /// behind it reacts. A sheet closes when this layer is tapped; an alert does
    /// not, like in SwiftUI.
    private func backdrop(closes binding: String?, _ store: PreviewStore) -> AnyView {
        let base = Color.black.opacity(0.38)
            .ignoresSafeArea()
            .contentShape(Rectangle())
        guard let binding else { return AnyView(base) }
        return AnyView(base.onTapGesture {
            withAnimation(.easeInOut(duration: 0.2)) {
                store.set(binding, .bool(false))
            }
        })
    }

    private func withOverlays(_ view: AnyView, _ node: ViewNode, _ store: PreviewStore) -> AnyView {
        let alert = activeAlert(node, store)
        let sheet = activeSheet(node, store)
        return AnyView(
            ZStack(alignment: .bottom) {
                view
                // The sheet sits at the bottom.
                if let sheet {
                    backdrop(closes: sheet.binding, store)
                    VStack {
                        Spacer()
                        sheetView(sheet, store)
                    }
                }
                // An alert belongs on top of everything, also over a sheet,
                // so its buttons stay visible.
                if let alert {
                    backdrop(closes: nil, store)
                    alertView(alert, store)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .center)
                }
            }
        )
    }

    func build(_ node: ViewNode, _ context: Context, _ path: String) -> AnyView {
        var view = base(node, context, path)
        for modifier in node.modifiers {
            view = apply(modifier, to: view, context, path)
        }
        return view
    }

    // MARK: - Children and loops

    /// A node plus the context it renders with. `ForEach` expands into one entry
    /// per element.
    private func expand(_ node: ViewNode, _ context: Context, _ path: String) -> [(ViewNode, Context, String)] {
        guard node.name == "ForEach" else { return [(node, context, path)] }
        let values = loopValues(node, context)
        var result: [(ViewNode, Context, String)] = []
        for (index, value) in values.enumerated() {
            var child = context
            if let element = node.element {
                child.scope[element] = value.0
                if let record = value.1 {
                    child.objects[element] = record
                }
            }
            for (offset, body) in node.children.enumerated() {
                result.append((body, child, "\(path).f\(index).\(offset)"))
            }
        }
        return result
    }

    /// Text and, for model rows, the object behind it.
    private func loopValues(_ node: ViewNode, _ context: Context) -> [(String, Record?)] {
        guard let loop = node.loop else { return [] }
        // `ForEach(buecher)` where `buecher` is a computed list.
        if case .array(let name) = loop, let computed = PreviewModel.shared.loops[name] {
            var copy = node
            copy.loop = computed
            return loopValues(copy, context)
        }
        switch loop {
        case .range(let start, let end, let closed):
            let upper = closed ? end : end - 1
            guard upper >= start else { return [] }
            return (start...upper).map { (StateValue.number(Double($0)).text, nil) }
        case .array(let name):
            if let list = sample(name) {
                return list.map { ($0.title(), $0) }
            }
            if let list = PreviewModel.shared.arrays[name] {
                return list.map { ($0, nil) }
            }
            if case .string(let text)? = context.store.values[name], !text.isEmpty {
                return text.split(separator: ",")
                    .map { ($0.trimmingCharacters(in: .whitespaces), nil) }
            }
            return []
        case .sorted(let array, let key, let ascending):
            let list = records(array, context.store)
            let sorted = list.sorted { record, other in
                let a = fieldNumber(key, of: record, store: context.store)
                let b = fieldNumber(key, of: other, store: context.store)
                return ascending ? a < b : a > b
            }
            return sorted.map { ($0.title(), $0) }
        case .mapped(let array, let key):
            let list = records(array, context.store)
            return list.map { record in
                (text(key, of: record, store: context.store), nil)
            }
        case .compared(let array, let key, let op, let value):
            let list = records(array, context.store)
            return list
                .filter { record in
                    let number = fieldNumber(key, of: record, store: context.store)
                    switch op {
                    case ">": return number > value
                    case "<": return number < value
                    case ">=": return number >= value
                    default: return number <= value
                    }
                }
                .map { ($0.title(), $0) }
        case .filtered(let array, let query):
            let needle = context.store.string(query).lowercased()
            let list = records(array, context.store)
            if !list.isEmpty {
                guard !needle.isEmpty else { return list.map { ($0.title(), $0) } }
                return list
                    .filter { record in
                        record.fields.values.contains { $0.text.lowercased().contains(needle) }
                    }
                    .map { ($0.title(), $0) }
            }
            let source = PreviewModel.shared.arrays[array] ?? []
            guard !needle.isEmpty else { return source.map { ($0, nil) } }
            return source.filter { $0.lowercased().contains(needle) }.map { ($0, nil) }
        }
    }

    /// Sample rows for a name, following computed lists (`Buch.alle`).
    private func records(_ name: String, _ store: PreviewStore) -> [Record] {
        if let list = sample(name) { return list }
        guard let loop = PreviewModel.shared.loops[name] else { return [] }
        switch loop {
        case .array(let base):
            return records(base, store)
        case .filtered(let base, let query):
            let needle = store.string(query).lowercased()
            guard !needle.isEmpty else { return records(base, store) }
            return records(base, store).filter { record in
                record.fields.values.contains { $0.text.lowercased().contains(needle) }
            }
        case .sorted(let base, let key, let ascending):
            let list = records(base, store)
            return list.sorted { record, other in
                let a = fieldNumber(key, of: record, store: store)
                let b = fieldNumber(key, of: other, store: store)
                return ascending ? a < b : a > b
            }
        case .compared(let base, let key, let op, let value):
            return records(base, store).filter { record in
                let number = fieldNumber(key, of: record, store: store)
                switch op {
                case ">": return number > value
                case "<": return number < value
                case ">=": return number >= value
                default: return number <= value
                }
            }
        case .mapped(let base, _):
            return records(base, store)
        case .range:
            return []
        }
    }

    /// `$0.preis` or `preis` inside a list closure.
    private func fieldNumber(_ key: String, of record: Record, store: PreviewStore) -> Double {
        PreviewExpression.evaluate(key, record: record, scope: [:], objects: ["row": record], store: store)?.number ?? 0
    }

    private func text(_ key: String, of record: Record, store: PreviewStore) -> String {
        PreviewExpression.evaluate(key, record: record, scope: [:], objects: ["row": record], store: store)?.text ?? ""
    }

    private func buildChildren(_ nodes: [ViewNode], _ context: Context, _ path: String) -> [AnyView] {
        var result: [AnyView] = []
        for (offset, node) in nodes.enumerated() {
            for (child, childContext, childPath) in expand(node, context, "\(path).\(offset)") {
                result.append(build(child, childContext, childPath))
            }
        }
        return result
    }

    // MARK: - Base views

    private func base(_ node: ViewNode, _ context: Context, _ path: String) -> AnyView {
        if let declaration = PreviewModel.shared.views[node.name], node.name != "ContentView" {
            return customView(declaration, node, context, path)
        }
        switch node.name {
        case "VStack":
            let items = buildChildren(node.children, context, path)
            return AnyView(VStack(alignment: horizontalAlignment(node.args), spacing: spacing(node.args)) {
                ForEach(Array(items.enumerated()), id: \.offset) { $0.element }
            })
        case "HStack":
            let items = buildChildren(node.children, context, path)
            return AnyView(HStack(alignment: verticalAlignment(node.args), spacing: spacing(node.args)) {
                ForEach(Array(items.enumerated()), id: \.offset) { $0.element }
            })
        case "ZStack":
            let items = buildChildren(node.children, context, path)
            return AnyView(ZStack(alignment: stackAlignment(node.args)) {
                ForEach(Array(items.enumerated()), id: \.offset) { $0.element }
            })
        case "Group":
            let items = buildChildren(node.children, context, path)
            return AnyView(Group { ForEach(Array(items.enumerated()), id: \.offset) { $0.element } })
        case "ForEach":
            let items = buildChildren([node], context, path)
            return AnyView(VStack(spacing: 0) { ForEach(Array(items.enumerated()), id: \.offset) { $0.element } })
        case "ScrollView":
            let horizontal = node.args.contains { value in
                if case .member(let name) = value { return name == "horizontal" }
                return false
            }
            let vertical = node.args.contains { value in
                if case .member(let name) = value { return name == "vertical" }
                return false
            }
            let items = buildChildren(node.children, context, path)
            if horizontal && !vertical {
                return AnyView(ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 12) { ForEach(Array(items.enumerated()), id: \.offset) { $0.element } }
                        .padding(.horizontal, 16)
                })
            }
            if horizontal && vertical {
                return AnyView(ScrollView([.horizontal, .vertical], showsIndicators: false) {
                    VStack(alignment: .leading, spacing: 0) { ForEach(Array(items.enumerated()), id: \.offset) { $0.element } }
                })
            }
            return AnyView(ScrollView {
                VStack(spacing: 0) { ForEach(Array(items.enumerated()), id: \.offset) { $0.element } }
            })
        case "Text":
            // Every text starts with the iOS body style (17 pt, tracking
            // -0.41). `.font(...)` later replaces the size and its tracking.
            return AnyView(
                Text(resolve(node, context))
                    .font(Device.body.font)
                    .tracking(Device.body.tracking)
            )
        case "Spacer":
            return AnyView(Spacer())
        case "Divider":
            return AnyView(
                Rectangle()
                    .fill(IOS.separator(dark))
                    .frame(maxWidth: .infinity)
                    .frame(height: IOS.hairline)
            )
        case "EmptyView":
            return AnyView(EmptyView())
        case "Color":
            return AnyView(color(node.args).frame(maxWidth: .infinity, maxHeight: .infinity))
        case "Rectangle":
            return AnyView(Rectangle().fill(shapeColor(node, context)))
        case "Circle":
            return AnyView(Circle().fill(shapeColor(node, context)))
        case "Capsule":
            return AnyView(Capsule().fill(shapeColor(node, context)))
        case "RoundedRectangle":
            let radius = firstNumber(node.args) ?? 12
            return AnyView(RoundedRectangle(cornerRadius: CGFloat(radius)).fill(shapeColor(node, context)))
        case "Image":
            return image(node, context)
        case "Button":
            return button(node, context, path)
        case "Toggle":
            let name = bindingName(node.args, context)
            let title = resolve(node, context)
            let isOn = recordBinding(name, context).map { $0.wrappedValue.number != 0 }
                ?? context.store.boolean(name)
            return AnyView(HStack(spacing: 8) {
                Text(title)
                    .font(.system(size: 17))
                Spacer(minLength: 8)
                IOSSwitch(isOn: isOn, dark: dark) { value in
                    if let record = recordBinding(name, context) {
                        record.wrappedValue = .bool(value)
                    } else {
                        withAnimation(.easeInOut(duration: 0.18)) {
                            context.store.set(name, .bool(value))
                        }
                    }
                }
            })
        case "TextField":
            let name = bindingName(node.args, context)
            if let record = recordBinding(name, context) {
                return AnyView(PreviewTextField(
                    text: Binding(
                        get: { record.wrappedValue.text },
                        set: { record.wrappedValue = .string($0) }
                    ),
                    placeholder: resolve(node, context),
                    dark: dark,
                    onFocus: { ui?.keyboard = $0 }
                ))
            }
            return AnyView(PreviewTextField(
                text: Binding(
                    get: { context.store.string(name) },
                    set: { context.store.set(name, .string($0)) }
                ),
                placeholder: resolve(node, context),
                dark: dark,
                onFocus: { ui?.keyboard = $0 }
            ))
        case "SecureField":
            let name = bindingName(node.args, context)
            return AnyView(PreviewTextField(
                text: Binding(
                    get: { context.store.string(name) },
                    set: { context.store.set(name, .string($0)) }
                ),
                placeholder: resolve(node, context),
                dark: dark,
                onFocus: { ui?.keyboard = $0 }
            ))
        case "ProgressView":
            return AnyView(IOSProgressView(value: firstNumber(node.args), dark: dark))
        case "Slider":
            let name = bindingName(node.args, context)
            return AnyView(IOSSlider(
                value: Binding(
                    get: { context.store.number(name) },
                    set: { context.store.set(name, .number($0)) }
                ),
                dark: dark
            ))
        case "Stepper":
            let name = bindingName(node.args, context)
            return AnyView(IOSStepper(
                label: resolve(node, context),
                value: context.store.number(name),
                dark: dark
            ) { value in
                context.store.set(name, .number(value))
            })
        case "Picker":
            return picker(node, context)
        case "Label":
            let title = resolve(node, context)
            let icon = secondString(node.args)
            return AnyView(HStack(spacing: 6) {
                if !icon.isEmpty {
                    Image(systemName: icon)
                }
                Text(title)
            })
        case "Section":
            let header = node.args.isEmpty ? "" : resolve(node, context)
            return AnyView(VStack(alignment: .leading, spacing: 0) {
                if !header.isEmpty {
                    Text(header.uppercased())
                        .font(.system(size: 13, weight: .semibold))
                        .tracking(0.2)
                        .foregroundStyle(IOS.secondaryLabel(dark))
                        .padding(.leading, 32)
                        .padding(.trailing, 16)
                        .padding(.top, 18)
                        .padding(.bottom, 7)
                }
                let items = buildChildren(node.children, context, path)
                ForEach(Array(items.enumerated()), id: \.offset) { $0.element }
            })
        case "Form":
            return list(node, context, path, style: "insetGrouped")
        case "List":
            return list(node, context, path, style: listStyle(node))
        case "TabView":
            return tabView(node, context, path)
        case "NavigationStack", "NavigationView":
            return navigation(node, context, path)
        case "NavigationLink":
            return navigationLink(node, context, path)
        case "ToolbarItem", "ToolbarItemGroup":
            let items = buildChildren(node.children, context, path)
            return AnyView(HStack(spacing: 8) { ForEach(Array(items.enumerated()), id: \.offset) { $0.element } })
        case "Link":
            return AnyView(Text(resolve(node, context)).foregroundStyle(Color.accentColor))
        default:
            // Unsupported views are reported as a diagnostic in the app; the
            // picture itself stays clean instead of showing a placeholder box.
            return AnyView(EmptyView())
        }
    }

    private func customView(_ declaration: ViewDecl, _ node: ViewNode, _ context: Context, _ path: String) -> AnyView {
        var child = context
        for parameter in declaration.parameters {
            if let binding = node.labels.first(where: { $0.label == parameter })?.value {
                if case .member(let member) = binding, member.hasPrefix("$") {
                    // `value: $name` — the child edits the parent's state key.
                    child.bindings[parameter] = String(member.dropFirst())
                    child.scope[parameter] = context.store.string(String(member.dropFirst()))
                } else {
                    child.scope[parameter] = resolve(binding, context)
                    if case .member(let member) = binding, let record = context.objects[member] {
                        child.objects[parameter] = record
                    }
                }
            } else if let positional = nodeLabels(node, parameter) {
                child.scope[parameter] = resolve(positional, context)
            }
        }
        // Unlabelled arguments map to parameters in order.
        let positionalValues = node.args
        for (index, parameter) in declaration.parameters.enumerated()
        where child.scope[parameter] == nil && index < positionalValues.count {
            child.scope[parameter] = resolve(positionalValues[index], context)
            if case .member(let member) = positionalValues[index],
               let record = context.objects[member] {
                child.objects[parameter] = record
            }
        }
        if declaration.hasDismiss {
            for name in PreviewModel.shared.dismissNames[declaration.name] ?? [] {
                child.scope["__dismiss__" + name] = name
            }
        }
        let body = build(declaration.body, child, "\(path).\(declaration.name)")
        return body
    }

    private func nodeLabels(_ node: ViewNode, _ label: String) -> Value? {
        node.labels.first(where: { $0.label == label })?.value
    }

    // MARK: - Composite views

    private func image(_ node: ViewNode, _ context: Context) -> AnyView {
        let labelled = node.labels.first(where: { $0.label == "systemName" })?.value
        let name = labelled.map { resolve($0, context) } ?? resolve(node, context)
        let isAsset = node.labels.contains { $0.label == "systemName" } == false && labelled == nil
        if isAsset && !name.isEmpty && !name.contains(".") {
            // An asset image cannot be loaded here. Draw a quiet photo tile
            // instead of a labelled placeholder box.
            return AnyView(
                RoundedRectangle(cornerRadius: 10)
                    .fill(IOS.fill(dark))
                    .frame(width: 56, height: 56)
                    .overlay(
                        Image(systemName: "photo")
                            .font(.system(size: 22, weight: .regular))
                            .foregroundStyle(IOS.secondaryLabel(dark))
                    )
            )
        }
        return AnyView(Image(systemName: name.isEmpty ? "questionmark" : name))
    }

    private func button(_ node: ViewNode, _ context: Context, _ path: String) -> AnyView {
        let title = resolve(node, context)
        let actions = node.actions.isEmpty ? (node.action.map { [$0] } ?? []) : node.actions
        let label = Group {
            if !title.isEmpty {
                Text(title)
            } else {
                let items = buildChildren(node.children, context, path)
                ForEach(Array(items.enumerated()), id: \.offset) { $0.element }
            }
        }
        let button = Button(action: {
            for action in actions {
                perform(action, context)
            }
            // A button in an alert closes the alert, even when its own
            // closure is empty (`Button("OK") { }`).
            if actions.isEmpty, context.dismissAfterAction {
                context.dismiss()
            }
        }) { label }
        if context.dismissAfterAction {
            return AnyView(button.buttonStyle(IOSAlertButtonStyle(dark: dark)))
        }
        if context.toolbar {
            return AnyView(
                button.buttonStyle(IOSGlassButtonStyle(dark: dark, compact: true))
            )
        }
        if context.sheet {
            return AnyView(
                button.buttonStyle(IOSGlassButtonStyle(dark: dark, prominent: true, fullWidth: true))
            )
        }
        // A button in a row is a glass capsule at the leading edge.
        return AnyView(
            button
                .buttonStyle(IOSGlassButtonStyle(dark: dark))
                .frame(maxWidth: .infinity, alignment: .leading)
        )
    }

    func perform(_ action: Action, _ context: Context) {
        if action.op == "call" || action.name == "dismiss" {
            if let ui = context.ui, !ui.path.isEmpty {
                withAnimation(.easeInOut(duration: 0.2)) {
                    _ = ui.path.popLast()
                    if !ui.scopes.isEmpty { ui.scopes.removeLast() }
                    if !ui.objectScopes.isEmpty { ui.objectScopes.removeLast() }
                }
            } else {
                context.dismiss()
            }
            return
        }
        // `book.favorite.toggle()` changes the object, not the store.
        let parts = action.name.split(separator: ".").map(String.init)
        if parts.count == 2, let record = context.objects[parts[0]] {
            let field = parts[1]
            switch action.op {
            case "toggle":
                record.fields[field] = .bool((record.fields[field]?.number ?? 0) == 0)
                context.store.touch()
            case "=":
                var value = action.value
                if case .string(let text) = value, let resolved = stateValue(text, context) {
                    value = resolved
                }
                record.fields[field] = value
                context.store.touch()
            default:
                break
            }
            if context.dismissAfterAction { context.dismiss() }
            return
        }
        // `notice = title` reaches us as the string "title". If that name is a
        // state value or a parameter of the current view, copy its value.
        var action = action
        if case .string(let text) = action.value, action.op == "=" {
            if let resolved = stateValue(text, context) {
                action.value = resolved
            }
        }
        withAnimation(.easeInOut(duration: 0.22)) {
            context.store.apply(action)
        }
        if context.dismissAfterAction {
            context.dismiss()
        }
    }

    private func picker(_ node: ViewNode, _ context: Context) -> AnyView {
        let selection = node.labels.first(where: { $0.label == "selection" })?.value
        let name = selection.map { bindingName([$0], context) } ?? bindingName(node.args, context)
        let title = resolve(node, context)
        let options = node.children
        let isSegmented = node.modifiers.contains { $0.name == "pickerStyle" && $0.args.contains {
            if case .member(let member) = $0 { return member == "segmented" }
            return false
        } }
        let labels = options.map { resolve($0, context) }
        let tags = options.map { tagValue($0, context) }
        let current = context.store.string(name)
        // `IOSMenuButton` shows the label of the stored value, not the tag.
        let index = tags.firstIndex(of: current)
        let currentLabel = index.flatMap { labels.indices.contains($0) ? labels[$0] : nil } ?? current
        if isSegmented {
            return AnyView(IOSSegmented(options: labels, selected: current, dark: dark) { label in
                let index = labels.firstIndex(of: label) ?? 0
                withAnimation(.easeInOut(duration: 0.18)) {
                    context.store.set(name, .string(tags.indices.contains(index) ? tags[index] : label))
                }
            })
        }
        let isWheel = node.modifiers.contains { $0.name == "pickerStyle" && $0.args.contains {
            if case .member(let member) = $0 { return member == "wheel" }
            return false
        } }
        if isWheel {
            return AnyView(IOSWheelPicker(options: labels, selected: current, dark: dark) { label in
                let index = labels.firstIndex(of: label) ?? 0
                context.store.set(name, .string(tags.indices.contains(index) ? tags[index] : label))
            })
        }
        // A menu-style picker: the row draws itself and the popup belongs to
        // the preview root, not to a macOS menu.
        let items = labels.enumerated().map { index, label in
            IOSMenuItem(label, isSelected: label == current) {
                context.store.set(name, .string(tags.indices.contains(index) ? tags[index] : ""))
            }
        }
        let anchor: (CGRect) -> Void = { frame in
            guard let ui else { return }
            withAnimation(.easeOut(duration: 0.14)) {
                ui.popup = IOSPopup(items: items, anchor: frame)
            }
        }
        return AnyView(IOSMenuButton(
            title: title,
            value: currentLabel,
            dark: dark,
            items: items,
            onOpen: anchor
        ))
    }

    private func tagValue(_ node: ViewNode, _ context: Context) -> String {
        for modifier in node.modifiers where modifier.name == "tag" {
            return resolve(modifier.args.first ?? .none, context)
        }
        return resolve(node, context)
    }

    private func listStyle(_ node: ViewNode) -> String {
        for modifier in node.modifiers where modifier.name == "listStyle" {
            for value in modifier.args {
                if case .member(let name) = value { return name }
            }
        }
        return "insetGrouped"
    }

    private func list(_ node: ViewNode, _ context: Context, _ path: String, style: String) -> AnyView {
        let grouped = style != "plain" && style != "sidebar"
        var sections: [ListSectionBox] = []
        for (offset, child) in node.children.enumerated() {
            if child.name == "Section" {
                let header = child.args.isEmpty ? "" : resolve(child, context)
                let rows = child.children.enumerated().flatMap { inner, row in
                    expand(row, context, "\(path).\(offset).\(inner)")
                }.map { build($0.0, $0.1, $0.2) }
                sections.append(ListSectionBox(header: header, rows: rows))
            } else {
                let rows = expand(child, context, "\(path).\(offset)").map { build($0.0, $0.1, $0.2) }
                if sections.isEmpty { sections.append(ListSectionBox()) }
                sections[sections.count - 1].rows.append(contentsOf: rows)
            }
        }
        let blocks = sections.map { section -> AnyView in
            AnyView(VStack(alignment: .leading, spacing: 7) {
                if !section.header.isEmpty {
                    Text(section.header.uppercased())
                        .font(.system(size: 13, weight: .semibold))
                        .tracking(0.2)
                        .foregroundStyle(IOS.secondaryLabel(dark))
                        .padding(.leading, 32)
                        .padding(.trailing, 16)
                        .padding(.top, 14)
                }
                VStack(spacing: 0) {
                    ForEach(Array(section.rows.enumerated()), id: \.offset) { index, row in
                        row
                            .padding(.vertical, Device.listRowPadding)
                            .frame(maxWidth: .infinity, minHeight: Device.listRowHeight, alignment: .leading)
                            .padding(.horizontal, Device.cardInset)
                            .contentShape(Rectangle())
                            .background(grouped ? Color.clear : IOS.background(dark))
                        if index < section.rows.count - 1 {
                            Rectangle()
                                .fill(IOS.separator(dark))
                                .frame(height: IOS.hairline)
                                .padding(.leading, Device.cardInset)
                                .background(grouped ? Color.clear : IOS.background(dark))
                        }
                    }
                }
                .background {
                    if grouped {
                        IOSGlass(
                            shape: RoundedRectangle(cornerRadius: Device.cardRadius),
                            dark: dark
                        )
                    } else {
                        IOS.background(dark)
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: grouped ? Device.cardRadius : 0))
                .padding(.horizontal, grouped ? Device.cardInset : 0)
            })
        }
        return AnyView(IOSScrollPage(dark: dark) {
            VStack(alignment: .leading, spacing: 0) {
                IOSListHeader(store: context.store, dark: dark)
                VStack(alignment: .leading, spacing: grouped ? Device.cardSpacing : 0) {
                    ForEach(Array(blocks.enumerated()), id: \.offset) { $0.element }
                }
                IOSTabInsetSpacer()
            }
            .padding(.top, grouped ? 2 : 0)
            .frame(maxWidth: .infinity, alignment: .leading)
        })
    }

    private func tabView(_ node: ViewNode, _ context: Context, _ path: String) -> AnyView {
        let tabs = node.children
        let selected = min(max(ui?.tab ?? 0, 0), max(tabs.count - 1, 0))
        // A pushed page hides the tab bar, as on iOS.
        let pushed = !(ui?.path.isEmpty ?? true)
        let items = HStack(spacing: 4) {
            ForEach(Array(tabs.enumerated()), id: \.offset) { index, tab in
                Button {
                    withAnimation(.easeInOut(duration: 0.18)) {
                        if index != selected {
                            ui?.path.removeAll()
                            ui?.scopes.removeAll()
                            ui?.objectScopes.removeAll()
                        }
                        ui?.tab = index
                    }
                } label: {
                    VStack(spacing: 3) {
                        Image(systemName: tabIcon(tab))
                            .font(.system(size: 23, weight: index == selected ? .semibold : .regular))
                            .frame(height: 26)
                        Text(tabLabel(tab))
                            .font(.system(size: 10.5, weight: .semibold))
                            .tracking(0.1)
                    }
                    .frame(maxWidth: .infinity)
                    .frame(height: 48)
                    .foregroundStyle(index == selected ? IOS.blue : IOS.secondaryLabel(dark))
                    .background {
                        if index == selected {
                            IOSGlass(shape: Capsule(), dark: dark, shadow: false)
                                .overlay(
                                    Capsule().strokeBorder(
                                        Color.white.opacity(dark ? 0.20 : 0.65),
                                        lineWidth: 0.8
                                    )
                                )
                        }
                    }
                    .contentShape(Capsule())
                }
                .buttonStyle(.plain)
            }
        }
        return AnyView(IOSTabContainer(dark: dark, hidden: pushed, bar: items) {
            Group {
                if tabs.indices.contains(selected) {
                    build(tabs[selected], context, "\(path).tab\(selected)")
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        })
    }

    private func navigation(_ node: ViewNode, _ context: Context, _ path: String) -> AnyView {
        let current = ui?.path.last ?? node
        var navContext = context
        if let pushed = ui?.scopes.last {
            for (key, value) in pushed where navContext.scope[key] == nil {
                navContext.scope[key] = value
            }
        }
        if let pushed = ui?.objectScopes.last {
            for (key, value) in pushed where navContext.objects[key] == nil {
                navContext.objects[key] = value
            }
        }
        // `DetailView(title: book)`: the page's own parameter names belong to
        // its title, so map them before reading `navigationTitle`.
        if let pushed = ui?.path.last {
            for entry in pushed.labels where navContext.scope[entry.label] == nil {
                navContext.scope[entry.label] = resolve(entry.value, navContext)
            }
        }
        let title = navigationTitle(current, navContext)
        let canGoBack = !(ui?.path.isEmpty ?? true)
        let backLabel = backTitle(node, context)
        let toolbarItems = toolbarButtons(current, navContext, path)
        let page: AnyView
        if PreviewModel.shared.views[current.name] != nil {
            // A pushed custom view: render the view itself, not its children.
            page = build(current, navContext, "\(path).nav")
        } else {
            page = AnyView(VStack(spacing: 0) {
                ForEach(Array(buildChildren(current.children, navContext, "\(path).nav").enumerated()), id: \.offset) { $0.element }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top))
        }
        let depth = ui?.path.count ?? 0
        return AnyView(IOSNavigation(
            title: title,
            backLabel: backLabel,
            canGoBack: canGoBack,
            dark: dark,
            depth: depth,
            onBack: {
                withAnimation(.easeInOut(duration: 0.2)) {
                    _ = ui?.path.popLast()
                    if !(ui?.scopes.isEmpty ?? true) { ui?.scopes.removeLast() }
                    if !(ui?.objectScopes.isEmpty ?? true) { ui?.objectScopes.removeLast() }
                }
            },
            content: {
                IOSPageSlide(depth: depth, dark: dark) { page }
            },
            toolbar: {
                HStack(spacing: 16) {
                    ForEach(Array(toolbarItems.enumerated()), id: \.offset) { $0.element }
                }
                .font(.system(size: 17, weight: .regular))
                .tracking(-0.41)
                .foregroundStyle(IOS.blue)
            }
        ))
    }

    /// The title of the page below: iOS shows it next to the back arrow.
    private func backTitle(_ node: ViewNode, _ context: Context) -> String {
        guard let ui, !ui.path.isEmpty else { return "Zurück" }
        let previous = ui.path.dropLast().last ?? node
        let title = navigationTitle(previous, context)
        return title.isEmpty ? "Zurück" : title
    }

    private func navigationTitle(_ node: ViewNode, _ context: Context) -> String {
        // A custom view names its page inside its own body.
        if let declaration = PreviewModel.shared.views[node.name] {
            for modifier in modifiers(named: ["navigationTitle"], in: declaration.body) {
                if let value = modifier.args.first { return resolve(value, context) }
            }
        }
        for modifier in modifiers(named: ["navigationTitle"], in: node) {
            if let value = modifier.args.first { return resolve(value, context) }
        }
        return ""
    }

    private func toolbarButtons(_ node: ViewNode, _ context: Context, _ path: String) -> [AnyView] {
        var result: [AnyView] = []
        var search = node
        if let declaration = PreviewModel.shared.views[node.name] {
            search = declaration.body
        }
        var toolbarContext = context
        toolbarContext.toolbar = true
        for modifier in modifiers(named: ["toolbar"], in: search) {
            for item in modifier.children {
                for child in item.children {
                    result.append(build(child, toolbarContext, "\(path).tb"))
                }
            }
        }
        return result
    }

    private func navigationLink(_ node: ViewNode, _ context: Context, _ path: String) -> AnyView {
        let title = node.args.isEmpty ? "" : resolve(node.args[0], context)
        // A `destination:` argument pushes that view; the closure is the row.
        let destination = node.destination?.node ?? node.children.first
        let chevron = Image(systemName: "chevron.right")
            .font(.system(size: 14, weight: .semibold))
            .foregroundStyle(IOS.chevron(dark))
        let row: AnyView
        if node.destination != nil {
            let items = buildChildren(node.children, context, "\(path).label")
            row = AnyView(HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(items.enumerated()), id: \.offset) { $0.element }
                }
                Spacer(minLength: 8)
                chevron
            })
        } else {
            row = AnyView(HStack {
                Text(interpolate(title, scope: context.scope, objects: context.objects, context.store))
                Spacer(minLength: 8)
                chevron
            })
        }
        let padded = AnyView(row
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.vertical, 2)
            .contentShape(Rectangle()))
        return AnyView(Button {
            guard let destination, let ui else { return }
            withAnimation(.easeInOut(duration: 0.2)) {
                ui.path.append(destination)
                ui.scopes.append(context.scope)
                ui.objectScopes.append(context.objects)
            }
        } label: { padded }
        .buttonStyle(.plain))
    }

    // MARK: - Modifiers

    private func apply(_ modifier: Modifier, to view: AnyView, _ context: Context, _ path: String) -> AnyView {
        switch modifier.name {
        case "padding":
            if let n = firstNumber(modifier.args) {
                return AnyView(view.padding(CGFloat(n)))
            }
            return AnyView(view.padding())
        case "font":
            let styled = AnyView(view.font(font(modifier.args)))
            if let size = fontPointSize(modifier.args) {
                return AnyView(styled.tracking(IOS.tracking(size)))
            }
            return styled
        case "bold":
            return AnyView(view.bold())
        case "italic":
            return AnyView(view.italic())
        case "fontWeight":
            if let weight = fontWeight(modifier.args) {
                return AnyView(view.fontWeight(weight))
            }
            return view
        case "tracking", "kerning":
            if let value = firstNumber(modifier.args) {
                return AnyView(view.tracking(CGFloat(value)))
            }
            return view
        case "fill", "stroke", "strokeBorder":
            // Shapes take their colour in `base`, so `.fill` must not paint again.
            return view
        case "foregroundStyle", "foregroundColor", "tint", "accentColor":
            return AnyView(view.foregroundStyle(color(modifier.args, context)))
        case "background":
            return AnyView(view.background(color(modifier.args, context)))
        case "opacity":
            return AnyView(view.opacity(firstNumber(modifier.args) ?? 1))
        case "cornerRadius":
            return AnyView(view.clipShape(RoundedRectangle(cornerRadius: CGFloat(firstNumber(modifier.args) ?? 8))))
        case "clipShape":
            return AnyView(view.clipShape(RoundedRectangle(cornerRadius: 12)))
        case "frame":
            let width = labeledNumber(modifier, "width") ?? firstNumber(modifier.args)
            let height = labeledNumber(modifier, "height") ?? secondNumber(modifier.args)
            if let width, let height {
                return AnyView(view.frame(width: CGFloat(width), height: CGFloat(height)))
            }
            if let width {
                return AnyView(view.frame(width: CGFloat(width)))
            }
            if let height {
                return AnyView(view.frame(height: CGFloat(height)))
            }
            return view
        case "lineLimit":
            return AnyView(view.lineLimit(firstNumber(modifier.args).map { Int($0) }))
        case "searchable":
            // The list draws the search field inside its scroll content, under
            // the large title, so it scrolls away like on iOS.
            guard let value = modifier.labels.first(where: { $0.label == "text" })?.value else { return view }
            return AnyView(view.environment(\.iosSearch, lastMember([value])))
        case "tabItem", "badge", "presentationDetents", "presentationDragIndicator", "textCase",
             "monospaced", "help", "scrollDismissesKeyboard",
             "toolbarBackground":
            return view
        case "listStyle", "pickerStyle", "navigationTitle", "toolbar", "tag",
             "scrollIndicators", "navigationBarTitleDisplayMode", "buttonStyle",
             "keyboardType", "submitLabel", "textFieldStyle", "labelsHidden",
             "listRowSeparator", "listRowBackground", "listRowInsets", "environment",
             "scrollContentBackground", "textInputAutocapitalization",
             "autocorrectionDisabled", "imageScale", "symbolRenderingMode",
             "truncationMode", "fixedSize":
            return view
        case "aspectRatio":
            if let ratio = firstNumber(modifier.args) {
                return AnyView(view.aspectRatio(ratio, contentMode: .fit))
            }
            return view
        case "multilineTextAlignment":
            let alignment: TextAlignment = modifier.args.contains {
                if case .member(let name) = $0 { return name == "leading" }
                return false
            } ? .leading : .center
            return AnyView(view.multilineTextAlignment(alignment))
        case "shadow":
            return AnyView(view.shadow(radius: CGFloat(firstNumber(modifier.args) ?? 4)))
        case "overlay":
            let items = buildChildren(modifier.children, context, "\(path).ov")
            return AnyView(view.overlay(Group { ForEach(Array(items.enumerated()), id: \.offset) { $0.element } }))
        case "contentShape":
            return AnyView(view.contentShape(Rectangle()))
        case "transition":
            return AnyView(view.transition(transition(modifier.args)))
        case "animation":
            let duration = firstNumber(modifier.args) ?? 0.25
            return AnyView(view.animation(.easeInOut(duration: duration), value: context.store.values))
        case "task":
            let body = modifier.args.compactMap { value -> String? in
                if case .string(let text) = value { return text }
                return nil
            }.first ?? ""
            let key = "\(path).task.\(modifier.line)"
            return AnyView(view.task {
                guard !PreviewModel.shared.appeared.contains(key) else { return }
                PreviewModel.shared.appeared.insert(key)
                await PreviewNetwork.run(body, store: context.store)
            })
        case "onAppear":
            let actions = modifier.actions
            let key = "\(path).\(modifier.name).\(modifier.line)"
            return AnyView(view.onAppear {
                guard !actions.isEmpty, !PreviewModel.shared.appeared.contains(key) else { return }
                PreviewModel.shared.appeared.insert(key)
                for action in actions {
                    context.store.apply(action)
                }
            })
        case "sheet", "fullScreenCover", "alert", "confirmationDialog":
            // Rendered by PreviewRoot as an overlay.
            return view
        default:
            return view
        }
    }

    private func transition(_ args: [Value]) -> AnyTransition {
        for value in args {
            if case .member(let name) = value {
                switch name {
                case "opacity": return .opacity
                case "scale": return .scale
                case "move": return .move(edge: edge(args))
                default: break
                }
            }
        }
        return .opacity
    }

    private func edge(_ args: [Value]) -> Edge {
        for value in args {
            if case .member(let name) = value {
                switch name {
                case "top": return .top
                case "bottom": return .bottom
                case "leading": return .leading
                case "trailing": return .trailing
                default: break
                }
            }
        }
        return .bottom
    }

    private func labeledNumber(_ modifier: Modifier, _ label: String) -> Double? {
        if let value = modifier.labels.first(where: { $0.label == label })?.value,
           case .number(let number) = value {
            return number
        }
        return nil
    }

    // MARK: - Overlays (sheet and alert)

    struct SheetState {
        var binding: String
        var content: [ViewNode]
    }

    struct AlertState {
        var binding: String
        var title: String
        var message: [ViewNode]
        var buttons: [ViewNode]
    }

    func activeSheet(_ node: ViewNode, _ store: PreviewStore) -> SheetState? {
        var roots = [node]
        roots.append(contentsOf: ui?.path ?? [])
        let all = roots.flatMap { searchRoots($0) }
        for modifier in all.flatMap({ modifiers(named: ["sheet", "fullScreenCover"], in: $0) }) {
            guard let binding = modifier.labels.first(where: { $0.label == "isPresented" })?.value else { continue }
            let name = lastMember([binding])
            if store.boolean(name), !modifier.children.isEmpty {
                return SheetState(binding: name, content: modifier.children)
            }
        }
        return nil
    }

    func activeAlert(_ node: ViewNode, _ store: PreviewStore) -> AlertState? {
        var roots = [node]
        roots.append(contentsOf: ui?.path ?? [])
        let all = roots.flatMap { searchRoots($0) }
        for modifier in all.flatMap({ modifiers(named: ["alert", "confirmationDialog"], in: $0) }) {
            guard let binding = modifier.labels.first(where: { $0.label == "isPresented" })?.value else { continue }
            let name = lastMember([binding])
            if store.boolean(name) {
                return AlertState(
                    binding: name,
                    title: resolveTitle(modifier),
                    message: modifier.messageChildren,
                    buttons: modifier.children
                )
            }
        }
        return nil
    }

    private func resolveTitle(_ modifier: Modifier) -> String {
        for value in modifier.args {
            if case .string(let text) = value { return text }
        }
        return "Hinweis"
    }

    /// A page plus the bodies of the custom views it uses, so a modifier that
    /// sits inside another file (`Katalog` opens `NeuesBuch`) is found.
    private func searchRoots(_ node: ViewNode, depth: Int = 0) -> [ViewNode] {
        var result = [node]
        guard depth < 6 else { return result }
        if let declaration = PreviewModel.shared.views[node.name], node.name != "ContentView" {
            result.append(contentsOf: searchRoots(declaration.body, depth: depth + 1))
        }
        for child in node.children {
            result.append(contentsOf: searchRoots(child, depth: depth + 1))
        }
        return result
    }

    private func modifiers(named names: [String], in node: ViewNode) -> [Modifier] {
        var result: [Modifier] = []
        for modifier in node.modifiers where names.contains(modifier.name) {
            result.append(modifier)
        }
        for child in node.children {
            result.append(contentsOf: modifiers(named: names, in: child))
        }
        return result
    }

    func sheetView(_ sheet: SheetState, _ store: PreviewStore) -> AnyView {
        var context = makeContext(store) {
            withAnimation(.easeInOut(duration: 0.2)) {
                store.set(sheet.binding, .bool(false))
            }
        }
        context.sheet = true
        let items = buildChildren(sheet.content, context, "sheet")
        return AnyView(
            VStack(spacing: 0) {
                Capsule()
                    .fill(Color.white.opacity(dark ? 0.42 : 0.55))
                    .frame(width: Device.grabberWidth, height: Device.grabberHeight)
                    .padding(.top, 9)
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        ForEach(Array(items.enumerated()), id: \.offset) { $0.element }
                    }
                    .padding(.horizontal, 18)
                    .padding(.top, 18)
                    .padding(.bottom, 28)
                }
            }
            .frame(maxWidth: .infinity)
            .frame(height: 460)
            .background(
                IOSGlass(
                    shape: UnevenRoundedRectangle(
                        topLeadingRadius: Device.sheetRadius,
                        bottomLeadingRadius: 0,
                        bottomTrailingRadius: 0,
                        topTrailingRadius: Device.sheetRadius
                    ),
                    dark: dark
                )
            )
            .clipShape(
                UnevenRoundedRectangle(
                    topLeadingRadius: Device.sheetRadius,
                    bottomLeadingRadius: 0,
                    bottomTrailingRadius: 0,
                    topTrailingRadius: Device.sheetRadius
                )
            )
            .transition(.move(edge: .bottom))
        )
    }

    func alertView(_ alert: AlertState, _ store: PreviewStore) -> AnyView {
        let context = makeContext(store) {
            withAnimation(.easeInOut(duration: 0.18)) {
                store.set(alert.binding, .bool(false))
            }
        }
        let items = buildChildren(alert.message, context, "alert")
        // The action block holds buttons and, for a field alert, text fields:
        // `.alert("x", isPresented: $y) { TextField("Titel", text: $name); Button("OK") { } }`.
        let actionChildren = alert.buttons
        let fieldNodes = actionChildren.filter { $0.name != "Button" }
        let buttonNodes = actionChildren.filter { $0.name == "Button" }
        let fields = buildChildren(fieldNodes, context, "alert.field")
        // The alert's own buttons run their action and then close the alert.
        var buttonContext = context
        buttonContext.dismissAfterAction = true
        let buttons = buildChildren(buttonNodes, buttonContext, "alert.btn")
        return AnyView(
            VStack(spacing: 0) {
                VStack(spacing: 5) {
                    Text(alert.title)
                        .font(.system(size: 17, weight: .semibold))
                        .multilineTextAlignment(.center)
                    ForEach(Array(items.enumerated()), id: \.offset) { $0.element }
                        .font(.system(size: 13))
                        .foregroundStyle(IOS.secondaryLabel(dark))
                }
                .padding(.horizontal, 18)
                .padding(.top, 22)
                .padding(.bottom, 18)
                ForEach(Array(fields.enumerated()), id: \.offset) { $0.element }
                    .padding(.horizontal, 16)
                    .padding(.bottom, 12)
                Rectangle()
                    .fill(IOS.separator(dark))
                    .frame(height: IOS.hairline)
                if buttons.isEmpty {
                    Button("OK") {
                        withAnimation(.easeInOut(duration: 0.18)) {
                            store.set(alert.binding, .bool(false))
                        }
                    }
                    .buttonStyle(IOSAlertButtonStyle(dark: dark))
                } else {
                    ForEach(Array(buttons.enumerated()), id: \.offset) { index, button in
                        if index > 0 {
                            Rectangle()
                                .fill(IOS.separator(dark))
                                .frame(height: IOS.hairline)
                        }
                        button
                    }
                }
            }
            .frame(width: Device.alertWidth)
            .background(
                IOSGlass(
                    shape: RoundedRectangle(cornerRadius: Device.alertRadius),
                    dark: dark
                )
            )
            .clipShape(RoundedRectangle(cornerRadius: Device.alertRadius))
            .transition(.opacity.combined(with: .scale(scale: 1.06)))
        )
    }

    // MARK: - Helpers

    /// `.fill(.blue)` wins over the colour in the shape's own arguments.
    private func shapeColor(_ node: ViewNode, _ context: Context) -> Color {
        for modifier in node.modifiers where modifier.name == "fill" {
            return color(modifier.args, context)
        }
        for modifier in node.modifiers where ["foregroundStyle", "foregroundColor", "tint"].contains(modifier.name) {
            return color(modifier.args, context)
        }
        return color(node.args, context)
    }

    private func resolve(_ node: ViewNode, _ context: Context) -> String {
        guard let first = node.args.first else { return "" }
        return resolve(first, context)
    }

    func resolve(_ value: Value, _ context: Context) -> String {
        switch value {
        case .string(let text):
            return interpolate(text, scope: context.scope, objects: context.objects, context.store)
        case .number(let number):
            return StateValue.number(number).text
        case .bool(let flag):
            return flag ? "true" : "false"
        case .list(let items):
            return items.joined(separator: ", ")
        case .range(let start, _, let closed):
            return closed ? "\(start)..." : "\(start)..<"
        case .member(let name):
            if name.hasPrefix("$") {
                return context.store.string(String(name.dropFirst()))
            }
            if name.hasPrefix("ternary:") {
                let parts = name.split(separator: ":", maxSplits: 3, omittingEmptySubsequences: false).map(String.init)
                if parts.count == 4 {
                    let yes = truth(parts[1], scope: context.scope, objects: context.objects, context.store)
                    return yes ? parts[2] : parts[3]
                }
            }
            if let value = objectPath(name, context.objects, context.store) { return value.text }
            if let scoped = context.scope[name] { return scoped }
            if context.store.values[name] != nil { return context.store.string(name) }
            return name
        case .none:
            return ""
        }
    }

    /// `VStack(alignment: .leading)` and the default of each stack.
    private func horizontalAlignment(_ args: [Value]) -> HorizontalAlignment {
        for value in args {
            if case .member(let name) = value {
                switch name {
                case "leading": return .leading
                case "trailing": return .trailing
                default: break
                }
            }
        }
        return .center
    }

    private func verticalAlignment(_ args: [Value]) -> VerticalAlignment {
        for value in args {
            if case .member(let name) = value {
                switch name {
                case "top": return .top
                case "bottom": return .bottom
                case "firstTextBaseline": return .firstTextBaseline
                case "lastTextBaseline": return .lastTextBaseline
                default: break
                }
            }
        }
        return .center
    }

    private func stackAlignment(_ args: [Value]) -> Alignment {
        for value in args {
            if case .member(let name) = value {
                switch name {
                case "topLeading": return .topLeading
                case "topTrailing": return .topTrailing
                case "bottomLeading": return .bottomLeading
                case "bottomTrailing": return .bottomTrailing
                default: break
                }
            }
        }
        return .center
    }

    private func spacing(_ args: [Value]) -> CGFloat {
        for value in args {
            if case .number(let n) = value { return CGFloat(n) }
        }
        return 8
    }

    private func font(_ args: [Value]) -> Font {
        for value in args {
            if case .member(let name) = value, let font = IOS.font(name) {
                return font
            }
        }
        for value in args {
            if case .number(let size) = value {
                return .system(size: CGFloat(size))
            }
        }
        return .system(size: 17)
    }

    /// The point size behind `.font(...)`, for the matching tracking.
    private func fontPointSize(_ args: [Value]) -> CGFloat? {
        for value in args {
            if case .member(let name) = value, let style = Device.style(name) {
                return style.size
            }
        }
        for value in args {
            if case .number(let size) = value {
                return CGFloat(size)
            }
        }
        return nil
    }

    private func fontWeight(_ args: [Value]) -> Font.Weight? {
        for value in args {
            guard case .member(let name) = value else { continue }
            switch name {
            case "ultraLight": return .ultraLight
            case "thin": return .thin
            case "light": return .light
            case "regular": return .regular
            case "medium": return .medium
            case "semibold": return .semibold
            case "bold": return .bold
            case "heavy": return .heavy
            case "black": return .black
            default: continue
            }
        }
        return nil
    }

    /// A colour, also from `cond ? .orange : .secondary`.
    private func color(_ args: [Value], _ context: Context) -> Color {
        for value in args {
            if case .member(let name) = value, name.hasPrefix("ternary:") {
                let parts = name.split(separator: ":", maxSplits: 3, omittingEmptySubsequences: false).map(String.init)
                if parts.count == 4 {
                    let yes = truth(parts[1], scope: context.scope, objects: context.objects, context.store)
                    return color([.member(yes ? parts[2] : parts[3])])
                }
            }
        }
        return color(args)
    }

    public func color(_ args: [Value]) -> Color {
        for value in args {
            if case .member(let name) = value {
                switch name {
                case "red": return IOS.red
                case "blue": return IOS.blue
                case "green": return IOS.green
                case "orange": return IOS.orange
                case "yellow": return IOS.yellow
                case "purple": return IOS.purple
                case "pink": return IOS.pink
                case "teal": return IOS.teal
                case "gray", "secondary": return .secondary
                case "primary": return .primary
                case "white": return .white
                case "black": return .black
                case "accentColor": return IOS.blue
                default: break
                }
            }
        }
        return .primary
    }

    private func firstString(_ args: [Value]) -> String {
        for value in args {
            if case .string(let s) = value { return s }
        }
        return ""
    }

    /// The last `.member` argument names a state property, e.g. `isOn: $show`.
    /// The state key behind a binding argument, following `@Binding` parameters.
    private func bindingName(_ args: [Value], _ context: Context) -> String {
        let name = lastMember(args)
        return context.bindings[name] ?? name
    }

    /// `$book.favorite` -> the field of the object in scope.
    private func recordBinding(_ name: String, _ context: Context) -> Binding<StateValue>? {
        let parts = name.split(separator: ".").map(String.init)
        guard parts.count == 2, let record = context.objects[parts[0]] else { return nil }
        let field = parts[1]
        return Binding(
            get: { record.fields[field] ?? .bool(false) },
            set: { value in
                record.fields[field] = value
                context.store.touch()
            }
        )
    }

    /// A name on the right side of `=`: `@State`, a parameter or a record field.
    private func stateValue(_ text: String, _ context: Context) -> StateValue? {
        if let stored = context.store.values[text] { return stored }
        if let value = objectPath(text, context.objects, context.store) { return value }
        if let scoped = context.scope[text] { return .string(scoped) }
        return nil
    }

    private func lastMember(_ args: [Value]) -> String {
        for value in args.reversed() {
            if case .member(let name) = value {
                // `$name` arrives as one token; the binding is `name`.
                return name.hasPrefix("$") ? String(name.dropFirst()) : name
            }
        }
        return ""
    }

    private func secondString(_ args: [Value]) -> String {
        var seen = false
        for value in args {
            if case .string(let text) = value {
                if seen { return text }
                seen = true
            }
        }
        return ""
    }

    private func tabLabel(_ node: ViewNode) -> String {
        for modifier in node.modifiers where modifier.name == "tabItem" {
            guard let label = modifier.children.first else { continue }
            if label.name == "Label" || label.name == "Text" {
                return firstString(label.args)
            }
        }
        return "Tab"
    }

    private func tabIcon(_ node: ViewNode) -> String {
        for modifier in node.modifiers where modifier.name == "tabItem" {
            guard let label = modifier.children.first else { continue }
            if label.name == "Label" {
                let icon = secondString(label.args)
                return icon.isEmpty ? "circle" : icon
            }
        }
        return "circle"
    }

    private func firstNumber(_ args: [Value]) -> Double? {
        for value in args {
            if case .number(let n) = value { return n }
        }
        return nil
    }

    private func secondNumber(_ args: [Value]) -> Double? {
        var seen = false
        for value in args {
            if case .number(let n) = value {
                if seen { return n }
                seen = true
            }
        }
        return nil
    }

    public func count(_ node: ViewNode) -> Int {
        node.children.reduce(1) { $0 + count($1) }
    }

    /// The root page: does it paint its own status bar strip (navigation bar or
    /// tab bar) or does the screen need a plain safe-area spacer?
    public static func rootKind(_ node: ViewNode) -> (navigation: Bool, tabs: Bool) {
        var current = node
        var name = current.name
        if let declaration = PreviewModel.shared.views[name], name != "ContentView" {
            current = declaration.body
            name = current.name
        }
        let navigation = name == "NavigationStack" || name == "NavigationView"
        let tabs = name == "TabView"
        if !navigation && !tabs && current.children.count == 1 {
            let only = current.children[0].name
            return (only == "NavigationStack" || only == "NavigationView", only == "TabView")
        }
        return (navigation, tabs)
    }
}

/// Rows of one section of a list, already built.
private struct ListSectionBox {
    var header = ""
    var rows: [AnyView] = []
}

/// The root of the preview. Rebuilds when the store changes.
public struct PreviewRoot: View {
    @ObservedObject var store: PreviewStore
    let node: ViewNode
    let renderer: Renderer
    let dark: Bool
    let safeTop: CGFloat
    let safeBottom: CGFloat

    public init(store: PreviewStore, node: ViewNode, renderer: Renderer, dark: Bool, safeTop: CGFloat, safeBottom: CGFloat) {
        self.store = store
        self.node = node
        self.renderer = renderer
        self.dark = dark
        self.safeTop = safeTop
        self.safeBottom = safeBottom
    }

    public var body: some View {
        // The renderer's root `build` already adds sheet and alert on top.
        VStack(spacing: 0) {
            Color.clear.frame(height: safeTop)
            renderer.build(node, store)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            Color.clear.frame(height: safeBottom)
        }
        .background(dark ? Color(white: 0.07) : Color(white: 1))
        .environment(\.colorScheme, dark ? .dark : .light)
    }
}
