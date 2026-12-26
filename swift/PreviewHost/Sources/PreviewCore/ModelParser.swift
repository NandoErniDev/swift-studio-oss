import CoreFoundation
import Foundation

/// Where the open project lives. Sample data written as JSON is read from this
/// folder, so `Buch.all` shows the same rows as the real app.
public enum PreviewProject {
    /// Absolute path of the project folder, set by the app.
    public static var root: String?
}

/// Reads the data types of a project: fields with defaults, nested structs,
/// arrays, computed properties and small methods, plus sample rows from an
/// array literal or a JSON file in the folder.
public enum ModelParser {
    typealias Result = (models: [String: ModelDecl], samples: [String: [Record]])

    private struct Member {
        var property: String
        var isStatic: Bool
        var elementType: String?
        var scalarType: String?
        var initializer: ArraySlice<Token>?
        /// Body of a computed property or a method.
        var body: ArraySlice<Token>?
        var isMethod: Bool
    }

    private struct TypeSpan {
        var name: String
        var open: Int
        var close: Int
        var isClass: Bool
        var tokens: [Token]
    }

    static func collect(_ tokens: [Token]) -> Result {
        let spans = typeSpans(tokens)
        var models: [String: ModelDecl] = [:]
        var memberTable: [String: [Member]] = [:]

        // Pass 1: fields, defaults, types, computed properties and methods.
        for span in spans {
            let list = members(span)
            memberTable[span.name] = list
            var fields: [String] = []
            var defaults: [String: StateValue] = [:]
            var fieldTypes: [String: String] = [:]
            var computed: [String: String] = [:]
            var methods: [String: String] = [:]
            for member in list {
                if member.isMethod {
                    if let body = member.body {
                        methods[member.property] = source(body)
                    }
                    continue
                }
                if member.isStatic { continue }
                if let body = member.body, member.initializer == nil {
                    // `var preisInFranken: Double { … }`
                    computed[member.property] = source(body)
                    continue
                }
                fields.append(member.property)
                if let type = member.scalarType {
                    fieldTypes[member.property] = type
                } else if let element = member.elementType {
                    fieldTypes[member.property] = "[\(element)]"
                }
                if let initializer = member.initializer, let first = initializer.first,
                   let value = literal(first) {
                    defaults[member.property] = value
                } else if member.elementType != nil {
                    defaults[member.property] = .number(0)
                } else {
                    defaults[member.property] = .string("")
                }
            }
            models[span.name] = ModelDecl(
                name: span.name,
                fields: fields,
                defaults: defaults,
                isClass: span.isClass,
                fieldTypes: fieldTypes,
                computed: computed,
                methods: methods
            )
        }

        // Pass 2: sample data, now that every type is known.
        var samples: [String: [Record]] = [:]
        for span in spans {
            for member in memberTable[span.name] ?? [] where member.isStatic {
                guard let initializer = member.initializer else { continue }
                if let element = member.elementType {
                    let list: [Record]
                    if let file = jsonFile(in: initializer) {
                        list = loadJSON(file, type: element, models: models)
                    } else {
                        list = records(from: initializer, type: element, models: models)
                    }
                    guard !list.isEmpty else { continue }
                    samples["\(span.name).\(member.property)"] = list
                    samples[member.property] = list
                } else if let file = jsonFile(in: initializer), let type = member.scalarType {
                    let list = loadJSON(file, type: type, models: models)
                    guard !list.isEmpty else { continue }
                    samples["\(span.name).\(member.property)"] = list
                    samples[member.property] = list
                }
            }
        }
        for (key, list) in topLevelSamples(tokens, models: models) {
            samples[key] = list
        }
        return (models, samples)
    }

    // MARK: - Types and members

    private static func typeSpans(_ tokens: [Token]) -> [TypeSpan] {
        var spans: [TypeSpan] = []
        var i = 0
        while i < tokens.count {
            guard let word = ident(tokens[i]), word == "struct" || word == "class",
                  i + 1 < tokens.count, let name = ident(tokens[i + 1]),
                  name.first?.isUppercase == true
            else {
                i += 1
                continue
            }
            var j = i + 2
            var isView = false
            while j < tokens.count, tokens[j].kind != .symbol("{") {
                if ident(tokens[j]) == "View" { isView = true }
                j += 1
            }
            guard j < tokens.count, let close = matchingBrace(tokens, from: j) else {
                i += 1
                continue
            }
            if !isView {
                spans.append(TypeSpan(name: name, open: j, close: close, isClass: word == "class", tokens: tokens))
            }
            i = close + 1
        }
        return spans
    }

    private static func members(_ span: TypeSpan) -> [Member] {
        var result: [Member] = []
        let tokens = span.tokens
        let close = span.close
        var i = span.open + 1
        while i < close {
            if tokens[i].kind == .symbol("@") {
                i += 1
                if ident(tokens[i]) != nil {
                    i += 1
                    if i < close, tokens[i].kind == .symbol("(") {
                        i = skipParens(tokens, from: i)
                    }
                }
                continue
            }
            var isStatic = false
            if ident(tokens[i]) == "static" {
                isStatic = true
                i += 1
            }
            // `func name(…) -> T { … }`
            if i < close, ident(tokens[i]) == "func",
               i + 1 < close, let name = ident(tokens[i + 1]) {
                var k = i + 2
                while k < close, tokens[k].kind != .symbol("{") {
                    k += 1
                }
                guard k < close, let bodyEnd = matchingBrace(tokens, from: k) else {
                    i = max(k, i + 1)
                    continue
                }
                result.append(Member(
                    property: name,
                    isStatic: isStatic,
                    elementType: nil,
                    scalarType: nil,
                    initializer: nil,
                    body: tokens[(k + 1)..<bodyEnd],
                    isMethod: true
                ))
                i = bodyEnd + 1
                continue
            }
            guard i < close, let keyword = ident(tokens[i]), keyword == "let" || keyword == "var",
                  i + 1 < close, let property = ident(tokens[i + 1])
            else {
                i = max(nextMember(tokens, from: i, close: close), i + 1)
                continue
            }
            let end = nextMember(tokens, from: i + 2, close: close)
            var elementType: String?
            var scalarType: String?
            var initializer: ArraySlice<Token>?
            var body: ArraySlice<Token>?
            var k = i + 2
            if k < end, tokens[k].kind == .symbol(":") {
                k += 1
                if k < end, tokens[k].kind == .symbol("[") {
                    k += 1
                    if k < end, let element = ident(tokens[k]) { elementType = element }
                    while k < end, tokens[k].kind != .symbol("]") { k += 1 }
                    if k < end { k += 1 }
                } else if k < end, let type = ident(tokens[k]) {
                    scalarType = type
                }
                while k < end, tokens[k].kind != .symbol("="), tokens[k].kind != .symbol("{") {
                    k += 1
                }
            }
            if k < end, tokens[k].kind == .symbol("=") {
                initializer = tokens[(k + 1)..<end]
            } else if k < end, tokens[k].kind == .symbol("{") {
                if let bodyEnd = matchingBrace(tokens, from: k) {
                    body = tokens[(k + 1)..<bodyEnd]
                }
            }
            result.append(Member(
                property: property,
                isStatic: isStatic,
                elementType: elementType,
                scalarType: scalarType,
                initializer: initializer,
                body: body,
                isMethod: false
            ))
            i = max(end, i + 1)
        }
        return result
    }

    // MARK: - Top level samples

    private static func topLevelSamples(
        _ tokens: [Token],
        models: [String: ModelDecl]
    ) -> [String: [Record]] {
        var result: [String: [Record]] = [:]
        var depth = 0
        var i = 0
        while i + 2 < tokens.count {
            if tokens[i].kind == .symbol("{") { depth += 1 }
            if tokens[i].kind == .symbol("}") { depth -= 1 }
            guard depth == 0, let keyword = ident(tokens[i]), keyword == "let" || keyword == "var",
                  let name = ident(tokens[i + 1])
            else {
                i += 1
                continue
            }
            var k = i + 2
            var elementType: String?
            if tokens[k].kind == .symbol(":") {
                k += 1
                if k + 1 < tokens.count, tokens[k].kind == .symbol("["),
                   let element = ident(tokens[k + 1]) {
                    elementType = element
                }
            }
            while k < tokens.count, tokens[k].kind != .symbol("=") {
                if tokens[k].kind == .symbol("{") { break }
                k += 1
            }
            guard let type = elementType, k < tokens.count, tokens[k].kind == .symbol("=") else {
                i += 1
                continue
            }
            let end = min(tokens.count, k + 1 + 6000)
            let slice = tokens[(k + 1)..<end]
            let list: [Record]
            if let file = jsonFile(in: slice) {
                list = loadJSON(file, type: type, models: models)
            } else {
                list = records(from: slice, type: type, models: models)
            }
            if !list.isEmpty {
                result["\(type).\(name)"] = list
                result[name] = list
            }
            i = k + 1
        }
        return result
    }

    // MARK: - Records

    /// `[Buch(titel: "A", autor: Autor(name: "B"))]`
    private static func records(
        from slice: ArraySlice<Token>,
        type: String,
        models: [String: ModelDecl]
    ) -> [Record] {
        var result: [Record] = []
        var i = slice.startIndex
        while i < slice.endIndex {
            if let (record, next) = record(from: slice, at: i, type: type, models: models) {
                result.append(record)
                i = next
            } else {
                i += 1
            }
        }
        return result
    }

    private static func record(
        from slice: ArraySlice<Token>,
        at start: Int,
        type: String,
        models: [String: ModelDecl]
    ) -> (Record, Int)? {
        guard start < slice.endIndex, ident(slice[start]) == type,
              start + 1 < slice.endIndex, slice[start + 1].kind == .symbol("(")
        else { return nil }
        let decl = models[type]
        let record = Record(type: type, fields: decl?.defaults ?? [:])
        record.decl = decl
        var k = start + 2
        while k < slice.endIndex, slice[k].kind != .symbol(")") {
            guard let label = ident(slice[k]), k + 1 < slice.endIndex,
                  slice[k + 1].kind == .symbol(":")
            else {
                k += 1
                continue
            }
            let (value, next) = memberValue(slice, at: k + 2, label: label, decl: decl, models: models)
            switch value {
            case .scalar(let scalar):
                record.fields[label] = scalar
            case .object(let child):
                record.children[label] = child
            case .list(let items):
                record.lists[label] = items
            case .objects(let items):
                record.records[label] = items
            case .none:
                break
            }
            k = max(next, k + 2)
        }
        return (record, k + 1)
    }

    private enum ParsedValue {
        case scalar(StateValue)
        case object(Record)
        case list([StateValue])
        case objects([Record])
    }

    private static func memberValue(
        _ slice: ArraySlice<Token>,
        at start: Int,
        label: String,
        decl: ModelDecl?,
        models: [String: ModelDecl]
    ) -> (ParsedValue?, Int) {
        guard start < slice.endIndex else { return (nil, start) }
        let declaredType = decl?.fieldTypes[label]
        if let scalar = literal(slice[start]) {
            return (.scalar(scalar), start + 1)
        }
        if let name = ident(slice[start]), let model = models[name] {
            var index = start
            if let (record, next) = record(from: slice, at: start, type: name, models: models) {
                return (.object(record), next)
            }
            _ = model
            _ = index
            index += 1
        }
        if slice[start].kind == .symbol("[") {
            var items: [StateValue] = []
            var objects: [Record] = []
            var k = start + 1
            let element = declaredType?.trimmingCharacters(in: CharacterSet(charactersIn: "[]"))
            while k < slice.endIndex, slice[k].kind != .symbol("]") {
                if let scalar = literal(slice[k]) {
                    items.append(scalar)
                    k += 1
                    continue
                }
                if let name = ident(slice[k]), let (record, next) = record(from: slice, at: k, type: name, models: models) {
                    objects.append(record)
                    k = next
                    continue
                }
                k += 1
            }
            if !objects.isEmpty {
                return (.objects(objects), k + 1)
            }
            _ = element
            return (.list(items), k + 1)
        }
        return (nil, start + 1)
    }

    private static func literal(_ token: Token) -> StateValue? {
        switch token.kind {
        case .string(let text): return .string(text)
        case .number(let value): return .number(value)
        case .identifier("true"): return .bool(true)
        case .identifier("false"): return .bool(false)
        default: return nil
        }
    }

    // MARK: - JSON

    private static func jsonFile(in tokens: ArraySlice<Token>) -> String? {
        for token in tokens {
            if case .string(let text) = token.kind, text.lowercased().hasSuffix(".json") {
                return text
            }
        }
        return nil
    }

    /// Read a JSON array and fill the fields of `type`. Nested objects become
    /// nested records when the type declares that field as a model; arrays of
    /// objects become record lists.
    private static func loadJSON(
        _ file: String,
        type: String,
        models: [String: ModelDecl]
    ) -> [Record] {
        guard let path = find(file), let data = try? Data(contentsOf: URL(fileURLWithPath: path)),
              let object = try? JSONSerialization.jsonObject(with: data)
        else { return [] }
        let raw: [Any]
        if let array = object as? [Any] {
            raw = array
        } else if let dictionary = object as? [String: Any],
                  let array = dictionary.values.first as? [Any] {
            raw = array
        } else {
            return []
        }
        let decl = models[type]
        return raw.compactMap { item in
            guard let dictionary = item as? [String: Any] else { return nil }
            return record(from: dictionary, type: type, decl: decl, models: models)
        }
    }

    private static func record(
        from dictionary: [String: Any],
        type: String,
        decl: ModelDecl?,
        models: [String: ModelDecl]
    ) -> Record {
        let entry = Record(type: type, fields: decl?.defaults ?? [:])
        entry.decl = decl
        let declared = decl?.fields ?? []
        let extra = dictionary.keys.filter { !declared.contains($0) }.sorted()
        for key in declared + extra {
            guard let raw = dictionary[key] else { continue }
            let fieldType = decl?.fieldTypes[key]
            if let fieldType, fieldType.hasPrefix("["),
               let array = raw as? [Any] {
                let element = String(fieldType.dropFirst().dropLast())
                entry.fields.removeValue(forKey: key)
                if models[element] != nil {
                    entry.records[key] = array.compactMap { item in
                        (item as? [String: Any]).map {
                            record(from: $0, type: element, decl: models[element], models: models)
                        }
                    }
                } else {
                    entry.lists[key] = array.compactMap { stateValue($0) }
                }
            } else if let fieldType, models[fieldType] != nil, let nested = raw as? [String: Any] {
                entry.fields.removeValue(forKey: key)
                entry.children[key] = record(
                    from: nested,
                    type: fieldType,
                    decl: models[fieldType],
                    models: models
                )
            } else if let value = stateValue(raw) {
                entry.fields[key] = value
            }
        }
        return entry
    }

    private static func stateValue(_ raw: Any) -> StateValue? {
        if let number = raw as? NSNumber {
            if CFGetTypeID(number) == CFBooleanGetTypeID() {
                return .bool(number.boolValue)
            }
            return .number(number.doubleValue)
        }
        if let text = raw as? String { return .string(text) }
        return nil
    }

    /// The file inside the project folder; a nested `Resources/` is fine.
    private static func find(_ file: String) -> String? {
        guard let root = PreviewProject.root else { return nil }
        let direct = (root as NSString).appendingPathComponent(file)
        if FileManager.default.fileExists(atPath: direct) { return direct }
        return search(URL(fileURLWithPath: root), name: file, depth: 0)
    }

    private static func search(_ folder: URL, name: String, depth: Int) -> String? {
        guard depth < 6 else { return nil }
        let entries = (try? FileManager.default.contentsOfDirectory(
            at: folder,
            includingPropertiesForKeys: [.isDirectoryKey],
            options: [.skipsHiddenFiles]
        )) ?? []
        for entry in entries {
            if entry.lastPathComponent == ".build" || entry.lastPathComponent == "node_modules" {
                continue
            }
            if entry.lastPathComponent == name { return entry.path }
        }
        for entry in entries where entry.hasDirectoryPath {
            if let found = search(entry, name: name, depth: depth + 1) { return found }
        }
        return nil
    }

    // MARK: - Token helpers

    /// Rebuild source text of a token slice, so a computed body can be
    /// evaluated later. Spacing is only what the expression parser needs.
    static func source(_ tokens: ArraySlice<Token>) -> String {
        var text = ""
        var previous: Token?
        for token in tokens {
            if let previous, needsSpace(previous, token) {
                text.append(" ")
            }
            switch token.kind {
            case .identifier(let name): text += name
            case .string(let value): text += "\"" + value.replacingOccurrences(of: "\"", with: "\\\"") + "\""
            case .number(let value): text += StateValue.number(value).text
            case .symbol(let character): text.append(character)
            case .arrow: text += "->"
            case .other: break
            }
            previous = token
        }
        return text
    }

    private static func needsSpace(_ left: Token, _ right: Token) -> Bool {
        if left.kind == .symbol("(") || left.kind == .symbol("[") || left.kind == .symbol(".")
            || left.kind == .symbol("@") || left.kind == .symbol("!")
        {
            return false
        }
        if right.kind == .symbol(")") || right.kind == .symbol("]") || right.kind == .symbol(",")
            || right.kind == .symbol(".") || right.kind == .symbol("(")
        {
            return false
        }
        if left.kind == .symbol(",") { return true }
        return true
    }

    private static func ident(_ token: Token) -> String? {
        if case .identifier(let name) = token.kind { return name }
        return nil
    }

    private static func matchingBrace(_ tokens: [Token], from start: Int) -> Int? {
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

    private static func skipParens(_ tokens: [Token], from start: Int) -> Int {
        var depth = 0
        var i = start
        while i < tokens.count {
            if tokens[i].kind == .symbol("(") { depth += 1 }
            if tokens[i].kind == .symbol(")") {
                depth -= 1
                if depth == 0 { return i + 1 }
            }
            i += 1
        }
        return i
    }

    /// Start of the next declaration at the same depth.
    private static func nextMember(_ tokens: [Token], from start: Int, close: Int) -> Int {
        var i = start
        var depth = 0
        while i < close {
            if let symbol = symbol(tokens[i]) {
                if "([{".contains(symbol) { depth += 1 }
                if ")]}".contains(symbol) {
                    if depth == 0 { return i + 1 }
                    depth -= 1
                }
            }
            if depth == 0 {
                if tokens[i].kind == .symbol("@") { return i }
                if let word = ident(tokens[i]),
                   ["let", "var", "func", "init", "static", "case", "subscript"].contains(word) {
                    return i
                }
            }
            i += 1
        }
        return min(close, i)
    }

    private static func symbol(_ token: Token) -> String? {
        if case .symbol(let character) = token.kind { return String(character) }
        return nil
    }
}
