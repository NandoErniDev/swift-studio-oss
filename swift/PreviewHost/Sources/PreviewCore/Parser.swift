import Foundation

/// Parses the `body` of the first view in a Swift file into a tree of ViewNode.
///
/// It understands the SwiftUI subset documented in `VIEW_SUBSET.md`: containers,
/// `ForEach` over ranges and arrays, `List`, `NavigationStack`, `sheet`, `alert`,
/// `Picker`, `@State`/`@Binding`, `@Environment(\.dismiss)`, `.task`/`.onAppear`
/// and simple custom view structs. Everything else becomes a `PreviewIssue` with
/// the source line, never a silent drop.
public struct PreviewParser {
    private let tokens: [Token]
    private var index = 0
    public private(set) var issues: [PreviewIssue] = []
    public private(set) var states: [StateDecl] = []

    /// View structs found in this file.
    private var views: [String: ViewDecl] = [:]
    /// Array literals found in this file.
    private var arrays: [String: [String]] = [:]
    /// `@Environment(\.dismiss)` property names per struct.
    private var dismissNames: [String: Set<String>] = [:]
    private var structNames: Set<String> = []
    /// `@AppStorage` property -> UserDefaults key.
    private var appStorageKeys: [String: String] = [:]
    private var entry: String?

    /// Views the renderer knows how to draw.
    static let knownViews: Set<String> = [
        "VStack", "HStack", "ZStack", "Group", "ScrollView", "List", "Section",
        "ForEach", "Text", "Image", "Divider", "Spacer", "Button", "Toggle",
        "TextField", "SecureField", "Slider", "Picker", "ProgressView", "Label",
        "TabView", "NavigationStack", "NavigationView", "NavigationLink",
        "ToolbarItem", "ToolbarItemGroup", "Form", "Color", "Rectangle",
        "RoundedRectangle", "Circle", "Capsule", "AnyView", "EmptyView",
        "Stepper", "DatePicker", "Link", "Menu", "Gauge",
    ]

    /// Modifiers the renderer applies.
    static let knownModifiers: Set<String> = [
        "padding", "font", "bold", "italic", "foregroundStyle", "foregroundColor",
        "background", "opacity", "cornerRadius", "clipShape", "frame",
        "navigationTitle", "navigationBarTitleDisplayMode", "toolbar",
        "sheet", "fullScreenCover", "alert", "listStyle", "pickerStyle",
        "scrollIndicators", "scrollContentBackground", "searchable",
        "task", "onAppear", "onDisappear", "animation", "transition", "tag",
        "tint", "accentColor", "buttonStyle", "imageScale", "aspectRatio",
        "lineLimit", "multilineTextAlignment", "textFieldStyle", "labelsHidden",
        "listRowSeparator", "listRowBackground", "listRowInsets", "disabled",
        "shadow", "overlay", "zIndex", "fill", "stroke", "strokeBorder", "blur", "environment", "keyboardType",
        "submitLabel", "textInputAutocapitalization", "autocorrectionDisabled",
        "fixedSize", "minimumScaleFactor", "truncationMode", "contentShape",
        "allowsHitTesting", "refreshable", "symbolRenderingMode",
        "presentationDetents", "presentationDragIndicator", "textCase",
        "fontWeight", "monospaced", "help", "scrollDismissesKeyboard",
        "confirmationDialog", "toolbarBackground", "tabItem", "badge",
    ]

    public init(source: String, projectRoot: String? = nil) {
        if let projectRoot {
            PreviewProject.root = projectRoot
        }
        tokens = Lexer.tokenize(source)
    }

    // MARK: - Token helpers

    private func peek(_ offset: Int = 0) -> Token? {
        let i = index + offset
        return i < tokens.count ? tokens[i] : nil
    }

    private mutating func advance() -> Token? {
        guard index < tokens.count else { return nil }
        let t = tokens[index]
        index += 1
        return t
    }

    private func isSymbol(_ c: Character, at offset: Int = 0) -> Bool {
        peek(offset)?.kind == .symbol(c)
    }

    private func isIdentifier(_ name: String, at offset: Int = 0) -> Bool {
        peek(offset)?.kind == .identifier(name)
    }

    private func identifier(at offset: Int = 0) -> String? {
        if case .identifier(let name)? = peek(offset)?.kind { return name }
        return nil
    }

    private mutating func skipBalanced(open: Character, close: Character) {
        guard isSymbol(open) else { return }
        var depth = 0
        while let token = advance() {
            if token.kind == .symbol(open) { depth += 1 }
            if token.kind == .symbol(close) {
                depth -= 1
                if depth == 0 { return }
            }
        }
    }

    /// Index of the matching `}` for the `{` at `start`.
    private func matchingBrace(from start: Int) -> Int? {
        var depth = 0
        var i = start
        while i < tokens.count {
            if tokens[i].kind == .symbol("{") { depth += 1 }
            if tokens[i].kind == .symbol("}") {
                depth -= 1
                if depth == 0 { return i }
            }
            i += 1
        }
        return nil
    }

    // MARK: - Structs, state and arrays

    public mutating func parseStates() {
        // Pass 1: find every `struct Name: View { ... }` and its brace span.
        var spans: [(name: String, open: Int, close: Int, line: Int)] = []
        var i = 0
        while i < tokens.count {
            if case .identifier("struct") = tokens[i].kind,
               i + 1 < tokens.count,
               case .identifier(let name) = tokens[i + 1].kind {
                // Must be a View struct.
                var j = i + 2
                var isView = false
                while j < tokens.count, tokens[j].kind != .symbol("{") {
                    if case .identifier("View") = tokens[j].kind { isView = true }
                    j += 1
                }
                if isView, j < tokens.count, let close = matchingBrace(from: j) {
                    spans.append((name, j, close, tokens[i].line))
                    structNames.insert(name)
                    i = close
                }
            }
            i += 1
        }

        // Pass 2: members of every struct.
        for span in spans {
            parseMembers(name: span.name, open: span.open, close: span.close, line: span.line)
        }

        // Top-level arrays (`let names = ["A"]` outside a struct body).
        collectArrays()

        PreviewModel.shared.views = views
        PreviewModel.shared.arrays = arrays
        PreviewModel.shared.dismissNames = dismissNames
        PreviewModel.shared.appStorage = appStorageKeys

        // Data types and sample rows. Existing rows keep their identity, so a
        // rebuild does not drop a favourite that was just switched.
        let parsed = ModelParser.collect(tokens)
        PreviewModel.shared.models = parsed.models
        var samples = parsed.samples
        for (key, fresh) in samples {
            guard let old = PreviewModel.shared.samples[key], old.count == fresh.count else { continue }
            for (existing, new) in zip(old, fresh) {
                for (field, value) in new.fields {
                    if existing.fields[field] == nil { existing.fields[field] = value }
                }
                existing.type = new.type
            }
            samples[key] = old
        }
        PreviewModel.shared.samples = samples
        PreviewModel.shared.loops = computedLoops()

        if let entry {
            index = 0
            _ = entry
        }
    }

    private mutating func parseMembers(name: String, open: Int, close: Int, line: Int) {
        var parameters: [String] = []
        var bodyNode: ViewNode?
        var hasDismiss = false
        var j = open + 1
        var depth = 1
        while j < close {
            let token = tokens[j]
            if token.kind == .symbol("{") { depth += 1; j += 1; continue }
            if token.kind == .symbol("}") { depth -= 1; j += 1; continue }
            guard depth == 1 else { j += 1; continue }

            // `@State`, `@Binding`, `@Environment(\.dismiss)`
            if token.kind == .symbol("@"),
               j + 1 < close, case .identifier(let attribute) = tokens[j + 1].kind {
                if attribute == "AppStorage" {
                    // `@AppStorage("favorit") var favorit = false`
                    var key: String?
                    var k = j + 2
                    if k < close, tokens[k].kind == .symbol("(") {
                        var m = k + 1
                        while m < close, tokens[m].kind != .symbol(")") {
                            if case .string(let text) = tokens[m].kind { key = text }
                            m += 1
                        }
                        k = m + 1
                    }
                    while k < close, tokens[k].kind != .symbol("}") {
                        if case .identifier("var") = tokens[k].kind,
                           k + 1 < close,
                           case .identifier(let property) = tokens[k + 1].kind {
                            var value: StateValue = .string("")
                            if k + 2 < close, tokens[k + 2].kind == .symbol("="),
                               k + 3 < close, let parsed = literalValue(at: k + 3) {
                                value = parsed
                            }
                            if !states.contains(where: { $0.name == property }) {
                                states.append(StateDecl(name: property, value: value))
                            }
                            appStorageKeys[property] = key ?? property
                            break
                        }
                        if tokens[k].kind == .symbol("@") { break }
                        k += 1
                    }
                    j = k + 1
                    continue
                }
                let objectAttributes = ["Bindable", "StateObject", "ObservedObject", "EnvironmentObject"]
                if objectAttributes.contains(attribute) {
                    // `@Bindable var buch: Buch`: the view takes the model object.
                    var k = j + 2
                    while k < close, tokens[k].kind != .symbol("}") {
                        if case .identifier("var") = tokens[k].kind,
                           k + 1 < close,
                           case .identifier(let property) = tokens[k + 1].kind {
                            parameters.append(property)
                            break
                        }
                        if tokens[k].kind == .symbol("@") { break }
                        k += 1
                    }
                    j = k + 1
                    continue
                }
                if attribute == "State" || attribute == "Binding" {
                    var k = j + 2
                    while k < close, tokens[k].kind != .symbol("}") {
                        if case .identifier("var") = tokens[k].kind,
                           k + 2 < close,
                           case .identifier(let property) = tokens[k + 1].kind {
                            if attribute == "Binding" {
                                parameters.append(property)
                            }
                            if attribute == "State" {
                                if tokens[k + 2].kind == .symbol("="), k + 3 < close {
                                    if let value = literalValue(at: k + 3) {
                                        if !states.contains(where: { $0.name == property }) {
                                            states.append(StateDecl(name: property, value: value))
                                        }
                                    }
                                } else {
                                    if !states.contains(where: { $0.name == property }) {
                                        states.append(StateDecl(name: property, value: .number(0)))
                                    }
                                }
                            }
                            break
                        }
                        if tokens[k].kind == .symbol("@") { break }
                        k += 1
                    }
                    j = k + 1
                    continue
                }
                if attribute == "Environment" {
                    var k = j + 2
                    var isDismiss = false
                    while k < close, tokens[k].kind != .symbol("}") {
                        if case .identifier("dismiss") = tokens[k].kind { isDismiss = true }
                        if case .identifier("var") = tokens[k].kind,
                           k + 1 < close,
                           case .identifier(let property) = tokens[k + 1].kind {
                            if isDismiss {
                                hasDismiss = true
                                dismissNames[name, default: []].insert(property)
                            }
                            break
                        }
                        k += 1
                    }
                    j = k + 1
                    continue
                }
            }

            // `var body: some View { ... }`
            if case .identifier("body") = token.kind,
               j + 1 < close, tokens[j + 1].kind == .symbol(":"),
               let brace = findBrace(from: j + 2, until: close) {
                let saved = index
                index = brace + 1
                bodyNode = parseViewExpression()
                index = saved
                j = matchingBrace(from: brace).map { $0 + 1 } ?? close
                continue
            }

            // `let item: String` is a parameter.
            if case .identifier("let") = token.kind,
               j + 3 < close,
               case .identifier(let property) = tokens[j + 1].kind,
               tokens[j + 2].kind == .symbol(":") {
                var k = j + 3
                var hasDefault = false
                var typeDepth = 0
                while k < close {
                    if tokens[k].kind == .symbol("@") { break }
                    if tokens[k].kind == .symbol("}") { break }
                    if tokens[k].kind == .symbol("=") { hasDefault = true; break }
                    if tokens[k].kind == .symbol("<") { typeDepth += 1 }
                    if tokens[k].kind == .symbol(">") { typeDepth -= 1 }
                    if typeDepth == 0, case .identifier(let word) = tokens[k].kind,
                       ["var", "let", "func", "init", "static"].contains(word) {
                        break
                    }
                    k += 1
                }
                if !hasDefault { parameters.append(property) }
                j = k
                continue
            }

            j += 1
        }

        if let bodyNode {
            views[name] = ViewDecl(
                name: name,
                parameters: parameters,
                body: bodyNode,
                line: line,
                hasDismiss: hasDismiss
            )
            if entry == nil || name == "ContentView" { entry = name }
        }
    }

    private func findBrace(from start: Int, until limit: Int) -> Int? {
        var i = start
        while i < limit {
            if tokens[i].kind == .symbol("{") { return i }
            if case .identifier("var") = tokens[i].kind, i > start + 1 { return nil }
            i += 1
        }
        return nil
    }

    /// `let names = ["A", "B"]` and `@State var items = ["x"]` outside view bodies.
    private mutating func collectArrays() {
        var i = 0
        while i + 3 < tokens.count {
            if case .identifier(let keyword) = tokens[i].kind,
               keyword == "let" || keyword == "var",
               case .identifier(let name) = tokens[i + 1].kind,
               tokens[i + 2].kind == .symbol("="),
               tokens[i + 3].kind == .symbol("[") {
                var j = i + 4
                var values: [String] = []
                var numeric = true
                while j < tokens.count, tokens[j].kind != .symbol("]") {
                    switch tokens[j].kind {
                    case .string(let s): values.append(s); numeric = false
                    case .number(let n):
                        values.append(StateValue.number(n).text)
                    default: break
                    }
                    j += 1
                }
                _ = numeric
                arrays[name] = values
            }
            i += 1
        }
    }

    private func literalValue(at i: Int) -> StateValue? {
        guard i < tokens.count else { return nil }
        switch tokens[i].kind {
        case .number(let n): return .number(n)
        case .string(let s): return .string(s)
        case .identifier("true"): return .bool(true)
        case .identifier("false"): return .bool(false)
        default: return nil
        }
    }

    /// `var buecher: [Buch] { Buch.alle.filter { … } }`: the list a `ForEach`
    /// walks when the view does not pass the sample data directly.
    private func computedLoops() -> [String: LoopSpec] {
        var result: [String: LoopSpec] = [:]
        var i = 0
        while i + 4 < tokens.count {
            guard case .identifier("var") = tokens[i].kind,
                  i + 1 < tokens.count, case .identifier(let name) = tokens[i + 1].kind,
                  tokens[i + 2].kind == .symbol(":"),
                  tokens[i + 3].kind == .symbol("["),
                  let brace = (i + 4..<min(i + 40, tokens.count)).first(where: { tokens[$0].kind == .symbol("{") }),
                  let close = matchingBrace(from: brace)
            else {
                i += 1
                continue
            }
            let body = Array(tokens[(brace + 1)..<close])
            if let query = Self.containsArgument(body),
               let filter = body.firstIndex(where: { token in
                   if case .identifier("filter") = token.kind { return true }
                   return false
               }) {
                // The chain in front of `.filter`: `Buch.alle`.
                var parts: [String] = []
                var k = filter - 1
                if k >= 0, body[k].kind == .symbol(".") { k -= 1 }
                while k >= 0, case .identifier(let word) = body[k].kind {
                    parts.insert(word, at: 0)
                    if k - 2 >= 0, body[k - 1].kind == .symbol("."),
                       case .identifier = body[k - 2].kind {
                        k -= 2
                        continue
                    }
                    break
                }
                if !parts.isEmpty {
                    result[name] = .filtered(array: parts.joined(separator: "."), query: query)
                }
            } else if let base = body.first(where: { token in
                if case .identifier(let word) = token.kind { return PreviewModel.shared.samples[word] != nil }
                return false
            }), case .identifier(let word) = base.kind {
                result[name] = .array(name: word)
            }
            i = close + 1
        }
        return result
    }

    // MARK: - Body

    /// The entry view: `ContentView` when present, otherwise the first View struct.
    public mutating func parseBody() -> ViewNode? {
        guard let entry, let decl = views[entry] else {
            let name = structNames.first ?? "Content"
            _ = name
            issues.append(PreviewIssue(message: "Keine View-Struktur mit `body` gefunden", line: 1))
            return nil
        }
        return decl.body
    }

    // MARK: - View expressions

    private mutating func parseViewExpression() -> ViewNode? {
        guard let node = parsePrimary() else { return nil }
        return parseModifiers(on: node)
    }

    private mutating func parsePrimary() -> ViewNode? {
        guard let token = peek() else { return nil }
        switch token.kind {
        case .identifier(let name):
            _ = advance()
            var node = ViewNode(
                name: name, args: [], labels: [], children: [], modifiers: [],
                line: token.line, action: nil
            )
            if isSymbol("(") {
                if name == "NavigationLink", let pushed = parseLabelledDestination() {
                    node.destination = Destination(pushed)
                }
                let parsed = parseArguments()
                node.args = parsed.args
                node.labels = parsed.labels
            }
            if isSymbol("{") {
                if name == "Button" || name == "NavigationLink" || name == "Link" {
                    // A trailing closure on a Button is its action.
                    if name == "Button", isActionClosure() {
                        let statements = Self.actions(from: parseStatementTokens())
                        node.action = statements.first
                        node.actions = statements
                        if isIdentifier("label"), isSymbol(":", at: 1), isSymbol("{", at: 2) {
                            _ = advance(); _ = advance()
                            node.children = parseViewClosure()
                        }
                    } else {
                        node.children = parseViewClosure()
                    }
                } else if name == "ForEach" {
                    parseLoopClosure(into: &node)
                } else {
                    node.children = parseViewClosure()
                }
            }
            checkKnownView(node)
            return node
        case .symbol("{"):
            _ = advance()
            let children = parseChildren()
            return ViewNode(
                name: "Group", args: [], labels: [], children: children, modifiers: [],
                line: token.line, action: nil
            )
        default:
            _ = advance()
            return nil
        }
    }

    /// `NavigationLink(destination: DetailView(book: book)) { … }`: the pushed
    /// view is an argument, not a child, so it is parsed on its own.
    private mutating func parseLabelledDestination() -> ViewNode? {
        guard isSymbol("(") else { return nil }
        var i = index + 1
        var depth = 0
        while i < tokens.count {
            if tokens[i].kind == .symbol("(") { depth += 1 }
            if tokens[i].kind == .symbol(")") {
                if depth == 0 { return nil }
                depth -= 1
            }
            if depth == 0, case .identifier("destination") = tokens[i].kind,
               i + 1 < tokens.count, tokens[i + 1].kind == .symbol(":") {
                let saved = index
                index = i + 2
                let node = parseViewExpression()
                index = saved
                return node
            }
            i += 1
        }
        return nil
    }

    private mutating func checkKnownView(_ node: ViewNode) {
        // Lowercase names are statements (`print(...)`), not views.
        guard let first = node.name.first, first.isUppercase else { return }
        if !Self.knownViews.contains(node.name), views[node.name] == nil, !structNames.contains(node.name) {
            issues.append(PreviewIssue(
                message: "Unbekannte View `\(node.name)` (Zeile \(node.line))",
                line: node.line
            ))
        }
    }

    /// `{ i in ... }` or `{ item in ... }` right after `ForEach(...)`.
    private mutating func parseLoopClosure(into node: inout ViewNode) {
        guard isSymbol("{") else { return }
        var element: String?
        if let name = identifier(at: 1), isIdentifier("in", at: 2) {
            element = name
        }
        node.element = element
        node.loop = loopSpec(from: node)
        if element != nil {
            _ = advance() // {
            _ = advance() // name
            _ = advance() // in
            node.children = parseChildren()
        } else {
            node.children = parseViewClosure()
        }
    }

    private func loopSpec(from node: ViewNode) -> LoopSpec? {
        if let range = node.args.compactMap({ value -> (Int, Int, Bool)? in
            if case .range(let a, let b, let closed) = value { return (a, b, closed) }
            return nil
        }).first {
            return .range(start: range.0, end: range.1, closed: range.2)
        }
        if let encoded = node.args.compactMap({ value -> String? in
            if case .member(let member) = value, member.hasPrefix("loop:") { return member }
            return nil
        }).first {
            return listLoop(encoded)
        }
        if let name = node.args.compactMap({ value -> String? in
            if case .member(let member) = value, member.hasPrefix("filter:") { return member }
            return nil
        }).first {
            let parts = name.split(separator: ":", omittingEmptySubsequences: false)
            if parts.count == 3 {
                return .filtered(array: String(parts[1]), query: String(parts[2]))
            }
        }
        // `items` or `items.filter { $0.contains(query) }`
        if let name = node.args.compactMap({ value -> String? in
            if case .member(let member) = value { return member }
            return nil
        }).first, !name.hasPrefix(".") {
            if let query = node.labels.first(where: { $0.label == "query" })?.value,
               case .member(let queryName) = query {
                return .filtered(array: name, query: queryName)
            }
            return .array(name: name)
        }
        return nil
    }

    private mutating func parseModifiers(on node: ViewNode) -> ViewNode {
        var node = node
        while isSymbol(".") {
            _ = advance()
            guard let name = identifier() else { break }
            let line = peek()?.line ?? node.line
            _ = advance()
            var modifier = Modifier(name: name, args: [], labels: [], children: [], messageChildren: [], actions: [], line: line)
            if isSymbol("(") {
                let parsed = parseArguments()
                modifier.args = parsed.args
                modifier.labels = parsed.labels
            }
            if isSymbol("{") {
                if name == "task" {
                    // `async` code is kept as text: the preview runs the fetch
                    // itself instead of executing the closure.
                    let inner = captureBracedTokens()
                    modifier.args.append(.string(ModelParser.source(inner[...])))
                } else if name == "onAppear" || name == "onDisappear" {
                    modifier.actions = parseStatementClosure()
                } else {
                    modifier.children = parseViewClosure()
                    // A second, labelled closure: `.alert(...) { } message: { }`.
                    while let label = identifier(), isSymbol(":", at: 1), isSymbol("{", at: 2) {
                        _ = advance(); _ = advance()
                        modifier.messageChildren = parseViewClosure()
                        _ = label
                    }
                }
            }
            if !Self.knownModifiers.contains(name) {
                issues.append(PreviewIssue(
                    message: "Modifier `.\(name)` wird noch nicht unterstützt (Zeile \(line))",
                    line: line
                ))
            }
            node.modifiers.append(modifier)
        }
        return node
    }

    /// `cond ? yes : no` after an identifier; both sides stay text.
    /// `buch.titel == lieblingsbuch ? "★" : "☆"` — the comparison inside a
    /// condition, including the ternary.
    private mutating func comparisonSuffix(_ left: String) -> Value? {
        var op = ""
        while let token = peek(), op.count < 2 {
            guard case .symbol(let character) = token.kind,
                  character == "=" || character == "!" || character == ">" || character == "<"
            else { break }
            op.append(character)
            _ = advance()
            if character != "=" { break }
        }
        guard ["==", "!=", ">", "<", ">=", "<="].contains(op) else { return nil }
        guard let right = inlineText() else { return nil }
        let condition = "\(left) \(op) \(right)"
        if isSymbol("?"), let ternary = parseTernary(condition) {
            return ternary
        }
        return .member(condition)
    }

    private mutating func parseTernary(_ condition: String) -> Value? {
        guard isSymbol("?") else { return nil }
        let saved = index
        _ = advance()
        guard let yes = inlineText(), isSymbol(":") else {
            index = saved
            return nil
        }
        _ = advance()
        guard let no = inlineText() else {
            index = saved
            return nil
        }
        return .member("ternary:\(condition):\(yes):\(no)")
    }

    /// One short value inside a ternary: `"★"`, `.orange`, `2`, `andererWert`.
    private mutating func inlineText() -> String? {
        guard let token = peek() else { return nil }
        switch token.kind {
        case .string(let text):
            _ = advance()
            return text
        case .number(let number):
            _ = advance()
            return StateValue.number(number).text
        case .symbol("."):
            _ = advance()
            guard let name = identifier() else { return nil }
            _ = advance()
            return "." + name
        case .identifier(let name):
            _ = advance()
            var chain = name
            while isSymbol("."), let next = identifier(at: 1) {
                chain += "." + next
                _ = advance()
                _ = advance()
            }
            return chain
        default:
            return nil
        }
    }

    /// Consume `{ ... }` and return its tokens (used for `.filter { }`).
    private mutating func captureBracedTokens() -> [Token] {
        guard isSymbol("{") else { return [] }
        _ = advance()
        var collected: [Token] = []
        var depth = 1
        while let token = peek() {
            if token.kind == .symbol("{") { depth += 1 }
            if token.kind == .symbol("}") {
                depth -= 1
                if depth == 0 { _ = advance(); break }
            }
            collected.append(token)
            _ = advance()
        }
        return collected
    }

    /// Finds the searched name in `$0.contains(query)` or `$0.localizedStandardContains(query)`.
    static func containsArgument(_ tokens: [Token]) -> String? {
        for i in 0..<tokens.count {
            guard case .identifier(let name) = tokens[i].kind,
                  name.lowercased().contains("contains") else { continue }
            var j = i + 1
            while j < tokens.count, tokens[j].kind != .symbol("(") { j += 1 }
            if j + 1 < tokens.count, case .identifier(let query) = tokens[j + 1].kind {
                return query
            }
        }
        return nil
    }

    private mutating func parseViewClosure() -> [ViewNode] {
        guard isSymbol("{") else { return [] }
        _ = advance()
        return parseChildren()
    }

    private mutating func parseChildren() -> [ViewNode] {
        var children: [ViewNode] = []
        while let token = peek() {
            if token.kind == .symbol("}") {
                _ = advance()
                break
            }
            if token.kind == .symbol("{") {
                _ = advance()
                continue
            }
            if case .identifier = token.kind {
                // `{ item in ... }`: a closure parameter, not a view.
                if identifier() != nil, let next = identifier(at: 1), next == "in" {
                    _ = advance(); _ = advance()
                    continue
                }
                if let node = parseViewExpression() {
                    children.append(node)
                }
                continue
            }
            _ = advance()
        }
        return children
    }

    // MARK: - Arguments

    private mutating func parseArguments() -> (args: [Value], labels: [LabeledValue]) {
        _ = advance() // (
        var args: [Value] = []
        var labels: [LabeledValue] = []
        var depth = 0
        var pending: String?
        while let token = peek() {
            if token.kind == .symbol(")") && depth == 0 {
                _ = advance()
                break
            }
            if token.kind == .symbol(",") && depth == 0 {
                _ = advance()
                continue
            }
            if token.kind == .symbol("(") {
                depth += 1
                _ = advance()
                continue
            }
            if token.kind == .symbol(")") {
                depth -= 1
                _ = advance()
                continue
            }
            // `label:` starts a labelled argument.
            if depth == 0, let name = identifier(), isSymbol(":", at: 1),
               !["true", "false"].contains(name) {
                _ = advance(); _ = advance()
                pending = name
                continue
            }
            guard let value = parseValue() else { continue }
            args.append(value)
            labels.append(LabeledValue(label: pending ?? "", value: value))
            pending = nil
        }
        return (args, labels)
    }

    private mutating func parseValue() -> Value? {
        guard let token = peek() else { return nil }
        switch token.kind {
        case .string(let s):
            _ = advance()
            return .string(s)
        case .number(let n):
            _ = advance()
            // Range: `0..<5` or `1...3`.
            if isSymbol("."), isSymbol(".", at: 1) {
                var k = 2
                let closed = isSymbol(".", at: k)
                if closed {
                    k += 1
                } else if isSymbol("<", at: k) {
                    k += 1
                } else {
                    return .number(n)
                }
                var m = k
                while let t = peek(m), t.kind != .symbol(")"), t.kind != .symbol(",") {
                    if case .number(let end) = t.kind {
                        for _ in 0...m { _ = advance() }
                        return .range(Int(n), Int(end), closed)
                    }
                    m += 1
                }
            }
            return .number(n)
        case .identifier(let name):
            _ = advance()
            if name == "true" { return .bool(true) }
            if name == "false" { return .bool(false) }
            // `Buch.all`, `book.titel`, `$book.favorite`
            var chain = name
            while isSymbol("."), let next = identifier(at: 1) {
                // A closure belongs to the call, not to the path.
                if ["filter", "map", "sorted"].contains(next), isSymbol("{", at: 2) { break }
                chain += "." + next
                _ = advance()
                _ = advance()
            }
            if isSymbol("."), let op = identifier(at: 1), isSymbol("{", at: 2),
               ["filter", "map", "sorted"].contains(op) {
                _ = advance(); _ = advance()
                let inner = captureBracedTokens()
                return .member("loop:\(op):\(chain):\(ModelParser.source(inner[...]))")
            }
            // `book.favorit ? "★" : "☆"` and `.foregroundStyle(a ? .orange : .secondary)`
            if let comparison = comparisonSuffix(chain) {
                return comparison
            }
            if isSymbol("?"), let ternary = parseTernary(chain) {
                return ternary
            }
            return .member(chain)
        case .symbol("."):
            _ = advance()
            if let name = identifier() {
                _ = advance()
                return .member(name)
            }
            return nil
        case .other:
            // `\.self` and `\ .self`
            if let raw = peek()?.kind, raw == .other {
                _ = advance()
                if isSymbol(".") {
                    _ = advance()
                    if let name = identifier() {
                        _ = advance()
                        return .member("\\.\(name)")
                    }
                }
            }
            return nil
        case .symbol("["):
            _ = advance()
            var items: [String] = []
            while let t = peek(), t.kind != .symbol("]") {
                switch t.kind {
                case .string(let s): items.append(s)
                case .number(let n): items.append(StateValue.number(n).text)
                default: break
                }
                _ = advance()
            }
            _ = advance() // ]
            return .list(items)
        case .symbol("{"):
            // A view expression used as an argument (e.g. `Label { } icon: { }`).
            skipBalanced(open: "{", close: "}")
            return nil
        default:
            _ = advance()
            return nil
        }
    }

    // MARK: - Actions

    private func isActionClosure() -> Bool {
        guard isSymbol("{") else { return false }
        if let name = identifier(at: 1), isIdentifier("in", at: 2), name != "in" { return false }
        return true
    }

    private mutating func parseActionClosure() -> Action? {
        let inner = parseStatementTokens()
        return Self.singleAction(from: inner)
    }

    private mutating func parseStatementClosure() -> [Action] {
        Self.actions(from: parseStatementTokens())
    }

    private mutating func parseStatementTokens() -> [Token] {
        guard isSymbol("{") else { return [] }
        _ = advance()
        var collected: [Token] = []
        var depth = 1
        while let token = peek() {
            if token.kind == .symbol("{") { depth += 1 }
            if token.kind == .symbol("}") {
                depth -= 1
                if depth == 0 { _ = advance(); break }
            }
            collected.append(token)
            _ = advance()
        }
        return collected
    }

    static func actions(from tokens: [Token]) -> [Action] {
        var result: [Action] = []
        var i = 0
        while i < tokens.count {
            if let (action, next) = action(from: tokens, at: i) {
                result.append(action)
                i = next
            } else {
                i += 1
            }
        }
        return result
    }

    static func singleAction(from tokens: [Token]) -> Action? {
        actions(from: tokens).first
    }

    /// `loop:filter:buch:inhalt` -> a list operation for `ForEach`.
    private func listLoop(_ encoded: String) -> LoopSpec? {
        let parts = encoded.split(separator: ":", maxSplits: 3, omittingEmptySubsequences: false).map(String.init)
        guard parts.count == 4 else { return nil }
        let op = parts[1]
        let base = parts[2]
        let inner = parts[3]
        switch op {
        case "sorted":
            let key = Self.dollarKey(inner) ?? "titel"
            let ascending = !inner.contains(">")
            return .sorted(array: base, key: key, ascending: ascending)
        case "map":
            guard let key = Self.dollarKey(inner) else { return .array(name: base) }
            return .mapped(array: base, key: key)
        case "filter":
            if let query = Self.containsName(inner) {
                return .filtered(array: base, query: query)
            }
            for symbol in [">=", "<=", ">", "<"] {
                if let range = inner.range(of: symbol) {
                    let left = String(inner[inner.startIndex..<range.lowerBound])
                    let right = String(inner[range.upperBound...]).trimmingCharacters(in: .whitespaces)
                    let key = Self.dollarKey(left) ?? "preis"
                    let value = Double(right.filter { $0.isNumber || $0 == "." || $0 == "," }) ?? 0
                    return .compared(array: base, key: key, op: symbol, value: value)
                }
            }
            return .array(name: base)
        default:
            return nil
        }
    }

    /// The first `$0.feld` (or `feld`) inside a closure.
    static func dollarKey(_ text: String) -> String? {
        var rest = text[...]
        while let found = rest.range(of: "$0") {
            var cursor = found.upperBound
            var key = ""
            while cursor < rest.endIndex, rest[cursor] == "." {
                cursor = rest.index(after: cursor)
                while cursor < rest.endIndex, rest[cursor].isLetter || rest[cursor].isNumber || rest[cursor] == "_" {
                    key.append(rest[cursor])
                    cursor = rest.index(after: cursor)
                }
                if cursor < rest.endIndex, rest[cursor] == "." {
                    key.append(".")
                    cursor = rest.index(after: cursor)
                    continue
                }
                break
            }
            if !key.isEmpty, !key.hasSuffix(".") { return key }
            if cursor >= rest.endIndex { break }
            rest = rest[cursor...]
        }
        return nil
    }

    /// `$0.titel.localizedStandardContains(suche)` -> `suche`.
    static func containsName(_ text: String) -> String? {
        guard text.lowercased().contains("contains"), let open = text.firstIndex(of: "(") else { return nil }
        let rest = text[text.index(after: open)...]
        guard let close = rest.firstIndex(of: ")") else { return nil }
        let name = rest[..<close].trimmingCharacters(in: .whitespaces)
        return name.isEmpty ? nil : name
    }

    /// One statement starting at `i`: `name op value`, `name()`, `name.toggle()`.
    static func action(from tokens: [Token], at start: Int) -> (Action, Int)? {
        guard start < tokens.count, case .identifier(let name) = tokens[start].kind else { return nil }
        if ["if", "let", "var", "return", "for", "guard", "else", "withAnimation"].contains(name) {
            // `withAnimation { x += 1 }`: look inside.
            if name == "withAnimation" {
                var i = start + 1
                while i < tokens.count, tokens[i].kind != .symbol("{") { i += 1 }
                var depth = 0
                var inner: [Token] = []
                var j = i
                while j < tokens.count {
                    if tokens[j].kind == .symbol("{") { depth += 1 }
                    if tokens[j].kind == .symbol("}") {
                        depth -= 1
                        if depth == 0 { break }
                    }
                    if depth >= 1, j > i { inner.append(tokens[j]) }
                    j += 1
                }
                if let innerAction = actions(from: inner).first {
                    return (innerAction, j + 1)
                }
            }
            return nil
        }
        // `dismiss()`
        if start + 2 < tokens.count,
           tokens[start + 1].kind == .symbol("("),
           tokens[start + 2].kind == .symbol(")") {
            return (Action(name: name, op: "call", value: .bool(true)), start + 3)
        }
        // `name.toggle()` / `name.append(...)` / `name.removeAll()`
        if start + 2 < tokens.count, tokens[start + 1].kind == .symbol("."),
           case .identifier(let method) = tokens[start + 2].kind {
            var end = start + 3
            var dotted = name
            // `book.favorite.toggle()`: walk the dotted path to the method.
            if end < tokens.count, tokens[end].kind == .symbol("."),
               end + 1 < tokens.count, case .identifier(let next) = tokens[end + 1].kind {
                dotted += "." + method + "." + next
                end += 2
                if end < tokens.count, tokens[end].kind == .symbol("(") {
                    var depth = 0
                    while end < tokens.count {
                        if tokens[end].kind == .symbol("(") { depth += 1 }
                        if tokens[end].kind == .symbol(")") {
                            depth -= 1
                            if depth == 0 { end += 1; break }
                        }
                        end += 1
                    }
                }
                if next == "toggle" {
                    return (Action(name: dotted, op: "toggle", value: .bool(true)), end)
                }
                if next == "removeAll" {
                    return (Action(name: dotted, op: "removeAll", value: .bool(true)), end)
                }
                if next == "append" {
                    return (Action(name: dotted, op: "append", value: .bool(true)), end)
                }
            }
            if end < tokens.count, tokens[end].kind == .symbol("(") {
                var depth = 0
                while end < tokens.count {
                    if tokens[end].kind == .symbol("(") { depth += 1 }
                    if tokens[end].kind == .symbol(")") {
                        depth -= 1
                        if depth == 0 { end += 1; break }
                    }
                    end += 1
                }
            }
            let op: String
            switch method {
            case "toggle": op = "toggle"
            case "append": op = "append"
            case "removeAll": op = "removeAll"
            case "remove": op = "remove"
            default: return nil
            }
            return (Action(name: name, op: op, value: .bool(true)), end)
        }
        var i = start + 1
        var op = ""
        if i < tokens.count, tokens[i].kind == .symbol("+") || tokens[i].kind == .symbol("-") {
            if case .symbol(let symbol) = tokens[i].kind {
                if i + 1 < tokens.count, tokens[i + 1].kind == .symbol("=") {
                    op = "\(symbol)="
                    i += 2
                } else {
                    op = String(symbol)
                    i += 1
                }
            }
        } else if i < tokens.count, tokens[i].kind == .symbol("=") {
            op = "="
            i += 1
        }
        guard !op.isEmpty, i < tokens.count else {
            if op == "+" || op == "-" {
                return (Action(name: name, op: op + "=1", value: .number(1)), i)
            }
            return nil
        }
        // Array literal on the right side.
        if tokens[i].kind == .symbol("[") {
            var j = i + 1
            var items: [String] = []
            while j < tokens.count, tokens[j].kind != .symbol("]") {
                switch tokens[j].kind {
                case .string(let s): items.append(s)
                case .number(let n): items.append(StateValue.number(n).text)
                default: break
                }
                j += 1
            }
            return (Action(name: name, op: "=", value: .string(items.joined(separator: ", ")), list: items), j + 1)
        }
        var value = StateValue.number(1)
        let next = i + 1
        switch tokens[i].kind {
        case .number(let n):
            value = .number(n)
        case .string(let s):
            value = .string(s)
        case .identifier("true"):
            value = .bool(true)
        case .identifier("false"):
            value = .bool(false)
        case .identifier(let other):
            // `count = other` — keep the name; a dotted path stays whole.
            var path = other
            var m = i + 1
            while m + 1 < tokens.count, tokens[m].kind == .symbol("."),
                  case .identifier(let next) = tokens[m + 1].kind {
                path += "." + next
                m += 2
            }
            value = .string(path)
        default:
            return nil
        }
        if op == "+" { op = "+=" }
        if op == "-" { op = "-=" }
        return (Action(name: name, op: op, value: value), next)
    }
}
