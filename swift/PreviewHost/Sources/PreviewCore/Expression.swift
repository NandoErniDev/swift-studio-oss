import Foundation

/// A value the small expression evaluator works with.
public enum PreviewValue: Equatable {
    case number(Double)
    case string(String)
    case bool(Bool)
    case list([PreviewValue])

    public var text: String {
        switch self {
        case .number(let value):
            return StateValue.number(value).text
        case .string(let text):
            return text
        case .bool(let value):
            return value ? "true" : "false"
        case .list(let items):
            return items.map(\.text).joined(separator: ", ")
        }
    }

    public var number: Double {
        switch self {
        case .number(let value): return value
        case .bool(let value): return value ? 1 : 0
        case .list(let items): return Double(items.count)
        case .string(let text): return Double(text.replacingOccurrences(of: ",", with: ".")) ?? 0
        }
    }

    public var boolean: Bool {
        switch self {
        case .bool(let value): return value
        case .number(let value): return value != 0
        case .string(let text): return !text.isEmpty
        case .list(let items): return !items.isEmpty
        }
    }
}

/// Evaluates the small expressions a preview shows: arithmetic, field paths
/// (`buch.autor.name`), computed properties and methods of a model, list
/// helpers (`count`, `first`), and number/date formatters.
public enum PreviewExpression {
    public static func evaluate(
        _ raw: String,
        record: Record?,
        scope: [String: String],
        objects: [String: Record],
        store: PreviewStore
    ) -> PreviewValue? {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty { return nil }
        return value(text, record: record, scope: scope, objects: objects, store: store)
    }

    // MARK: - Values

    private static func value(
        _ raw: String,
        record: Record?,
        scope: [String: String],
        objects: [String: Record],
        store: PreviewStore
    ) -> PreviewValue? {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty { return nil }

        // `cond ? a : b`
        if let ternary = splitTernary(text) {
            let condition = truth(ternary.0, record: record, scope: scope, objects: objects, store: store)
            return value(condition ? ternary.1 : ternary.2, record: record, scope: scope, objects: objects, store: store)
        }

        // Parentheses around the whole expression.
        if text.hasPrefix("("), text.hasSuffix(")"), balanced(text) {
            return value(String(text.dropFirst().dropLast()), record: record, scope: scope, objects: objects, store: store)
        }

        // `a + b`, `a * 2` — lowest precedence first.
        for operators: [Character] in [["+", "-"], ["*", "/", "%"]] {
            if let (left, op, right) = splitBinary(text, operators: operators) {
                guard let a = value(left, record: record, scope: scope, objects: objects, store: store),
                      let b = value(right, record: record, scope: scope, objects: objects, store: store)
                else { return nil }
                return apply(op, a, b)
            }
        }

        if text.hasPrefix("\""), text.hasSuffix("\""), text.count >= 2 {
            let inner = String(text.dropFirst().dropLast())
            return .string(interpolateRecord(inner, record: record, scope: scope, objects: objects, store: store))
        }

        if let number = Double(text) { return .number(number) }
        if text == "true" { return .bool(true) }
        if text == "false" { return .bool(false) }
        if text == "nil" { return nil }

        return path(text, record: record, scope: scope, objects: objects, store: store)
    }

    private static func apply(_ op: Character, _ a: PreviewValue, _ b: PreviewValue) -> PreviewValue {
        switch op {
        case "+":
            if case .string(let left) = a, case .string(let right) = b {
                return .string(left + right)
            }
            return .number(a.number + b.number)
        case "-": return .number(a.number - b.number)
        case "*": return .number(a.number * b.number)
        case "/":
            return b.number == 0 ? .number(0) : .number(a.number / b.number)
        case "%":
            return b.number == 0 ? .number(0) : .number(a.number.truncatingRemainder(dividingBy: b.number))
        default: return a
        }
    }

    public static func truth(
        _ raw: String,
        record: Record?,
        scope: [String: String],
        objects: [String: Record],
        store: PreviewStore
    ) -> Bool {
        let text = raw.trimmingCharacters(in: .whitespaces)
        if text.hasPrefix("!") {
            return !truth(String(text.dropFirst()), record: record, scope: scope, objects: objects, store: store)
        }
        if let comparison = splitComparison(text) {
            let left = value(comparison.0, record: record, scope: scope, objects: objects, store: store)
            let right = value(comparison.2, record: record, scope: scope, objects: objects, store: store)
            switch comparison.1 {
            case "==": return left?.text == right?.text
            case "!=": return left?.text != right?.text
            case ">": return (left?.number ?? 0) > (right?.number ?? 0)
            case "<": return (left?.number ?? 0) < (right?.number ?? 0)
            case ">=": return (left?.number ?? 0) >= (right?.number ?? 0)
            default: return (left?.number ?? 0) <= (right?.number ?? 0)
            }
        }
        if let value = value(text, record: record, scope: scope, objects: objects, store: store) {
            return value.boolean
        }
        return false
    }

    // MARK: - Paths

    private static func path(
        _ raw: String,
        record: Record?,
        scope: [String: String],
        objects: [String: Record],
        store: PreviewStore
    ) -> PreviewValue? {
        let text = raw.trimmingCharacters(in: .whitespaces)
        // Index access: `kapitel[0]`.
        if text.hasSuffix("]"), let bracket = text.lastIndex(of: "[") {
            let base = String(text[text.startIndex..<bracket])
            let index = Int(text[text.index(after: bracket)..<text.index(before: text.endIndex)]) ?? 0
            guard path(base, record: record, scope: scope, objects: objects, store: store) != nil else { return nil }
            if let recordList = recordsPath(base, record: record, objects: objects), recordList.indices.contains(index) {
                return .string(recordList[index].title())
            }
            return nil
        }

        var segments = splitPath(text)
        guard !text.isEmpty else { return nil }

        var current: PreviewValue?
        var currentRecord: Record?

        // `buch.beschreibung()`: a method call as the last segment.
        var methodName: String?
        if let last = segments.last, last.hasSuffix("()") {
            methodName = String(last.dropLast(2))
            segments.removeLast()
        }
        guard !segments.isEmpty else { return nil }

        let first = segments.removeFirst()
        if first == "self" {
            currentRecord = record
        } else if let record, first != "self", let child = record.children[first] {
            currentRecord = child
        } else if let record, isMember(first, of: record) {
            current = fieldValue(first, of: record, scope: scope, objects: objects, store: store)
        } else if let base = objects[first] {
            currentRecord = base
        } else if let stored = store.values[first] {
            current = .string(stored.text)
        } else if let scoped = scope[first] {
            current = .string(scoped)
        } else if let sample = PreviewModel.shared.samples[first] {
            current = .list(sample.map { .string($0.title()) })
        }

        for segment in segments {
            if let record = currentRecord {
                if let next = record.children[segment] {
                    currentRecord = next
                    current = nil
                    continue
                }
                if let value = fieldValue(segment, of: record, scope: scope, objects: objects, store: store) {
                    current = value
                    currentRecord = nil
                    continue
                }
                return nil
            }
            if let value = current {
                current = member(segment, value)
                continue
            }
            return nil
        }

        if let methodName, let record = currentRecord ?? record {
            if let body = record.decl?.methods[methodName] {
                return value(body, record: record, scope: scope, objects: objects, store: store)
            }
            return nil
        }
        if let current { return current }
        if let currentRecord { return .string(currentRecord.title()) }
        return nil
    }

    private static func isMember(_ name: String, of record: Record) -> Bool {
        record.fields[name] != nil || record.lists[name] != nil || record.records[name] != nil
            || record.decl?.computed[name] != nil || record.decl?.methods[name] != nil
    }

    private static func recordsPath(
        _ raw: String,
        record: Record?,
        objects: [String: Record]
    ) -> [Record]? {
        let parts = raw.split(separator: ".").map(String.init)
        guard let first = parts.first else { return nil }
        var list = objects[first].map { [$0] }
        if list == nil {
            list = PreviewModel.shared.samples[first]
        }
        _ = record
        guard var result = list else { return nil }
        for part in parts.dropFirst() {
            if let next = result.first?.children[part] {
                result = [next]
            } else {
                return nil
            }
        }
        return result
    }

    private static func fieldValue(
        _ name: String,
        of record: Record?,
        scope: [String: String],
        objects: [String: Record],
        store: PreviewStore
    ) -> PreviewValue? {
        guard let record else { return nil }
        if let scalar = record.fields[name] {
            return scalar.previewValue
        }
        if let child = record.children[name] {
            return .string(child.title())
        }
        if let list = record.lists[name] {
            return .list(list.map(\.previewValue))
        }
        if let records = record.records[name] {
            return .list(records.map { .string($0.title()) })
        }
        if let body = record.decl?.computed[name] {
            return value(body, record: record, scope: scope, objects: objects, store: store)
        }
        if let body = record.decl?.methods[name] {
            return value(body, record: record, scope: scope, objects: objects, store: store)
        }
        return nil
    }

    /// `count`, `first`, `isEmpty`, and the formatters.
    private static func member(_ segment: String, _ value: PreviewValue) -> PreviewValue? {
        if segment == "count" || segment == "count()" {
            switch value {
            case .list(let items): return .number(Double(items.count))
            case .string(let text): return .number(Double(text.count))
            default: return .number(0)
            }
        }
        if segment == "isEmpty" {
            switch value {
            case .list(let items): return .bool(items.isEmpty)
            case .string(let text): return .bool(text.isEmpty)
            default: return .bool(true)
            }
        }
        if segment == "first" {
            if case .list(let items) = value { return items.first }
            return nil
        }
        if segment == "last" {
            if case .list(let items) = value { return items.last }
            return nil
        }
        if segment.hasPrefix("formatted") {
            return .string(format(segment, value))
        }
        if segment == "uppercased()" { return .string(value.text.uppercased()) }
        if segment == "lowercased()" { return .string(value.text.lowercased()) }
        return value
    }

    // MARK: - Formatters

    private static func format(_ segment: String, _ value: PreviewValue) -> String {
        let lower = segment.lowercased()
        if lower.contains("currency") {
            let code = between(segment, "\"", "\"") ?? "CHF"
            let formatter = NumberFormatter()
            formatter.numberStyle = .currency
            formatter.currencyCode = code
            formatter.locale = Locale(identifier: "de_CH")
            return formatter.string(from: NSNumber(value: value.number)) ?? value.text
        }
        if lower.contains("percent") {
            let formatter = NumberFormatter()
            formatter.numberStyle = .percent
            formatter.locale = Locale(identifier: "de_CH")
            return formatter.string(from: NSNumber(value: value.number)) ?? value.text
        }
        if lower.contains("date") || lower.contains("datetime") {
            let date = parseDate(value.text)
            let formatter = DateFormatter()
            formatter.locale = Locale(identifier: "de_CH")
            if lower.contains("time: .omitted") {
                formatter.dateFormat = lower.contains("month") ? "d. MMMM yyyy" : "d. MMM yyyy"
            } else if lower.contains("date: .omitted") {
                formatter.dateFormat = "HH:mm"
            } else if lower.contains("month") && !lower.contains("day") && !lower.contains("year") {
                formatter.dateFormat = "MMMM"
            } else if lower.contains("year") && lower.contains("month") && lower.contains("day") {
                formatter.dateFormat = "d. MMMM yyyy"
            } else {
                formatter.dateFormat = "d. MMM yyyy"
            }
            return formatter.string(from: date)
        }
        if lower.contains("fractionlength") {
            let digits = Int(between(segment, "fractionLength(", ")") ?? "2") ?? 2
            let formatter = NumberFormatter()
            formatter.numberStyle = .decimal
            formatter.minimumFractionDigits = digits
            formatter.maximumFractionDigits = digits
            formatter.locale = Locale(identifier: "de_CH")
            return formatter.string(from: NSNumber(value: value.number)) ?? value.text
        }
        // `.formatted(.number)` and `.formatted()`.
        let formatter = NumberFormatter()
        formatter.numberStyle = .decimal
        formatter.locale = Locale(identifier: "de_CH")
        return formatter.string(from: NSNumber(value: value.number)) ?? value.text
    }

    private static func parseDate(_ text: String) -> Date {
        let iso = ISO8601DateFormatter()
        iso.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let date = iso.date(from: text) { return date }
        iso.formatOptions = [.withInternetDateTime]
        if let date = iso.date(from: text) { return date }
        let plain = DateFormatter()
        plain.dateFormat = "yyyy-MM-dd"
        return plain.date(from: text) ?? Date(timeIntervalSince1970: 0)
    }

    private static func between(_ text: String, _ open: String, _ close: String) -> String? {
        guard let start = text.range(of: open) else { return nil }
        let rest = text[start.upperBound...]
        guard let end = rest.range(of: close) else { return nil }
        return String(rest[..<end.lowerBound])
    }

    /// Split on dots outside parentheses and string literals, so
    /// `preis.formatted(.currency(code: "CHF"))` stays one call.
    static func splitPath(_ text: String) -> [String] {
        var parts: [String] = []
        var current = ""
        var depth = 0
        var quote = false
        for character in text {
            if character == "\"" { quote.toggle() }
            if !quote {
                if character == "(" || character == "[" { depth += 1 }
                if character == ")" || character == "]" { depth -= 1 }
                if character == ".", depth == 0 {
                    parts.append(current)
                    current = ""
                    continue
                }
            }
            current.append(character)
        }
        parts.append(current)
        return parts
    }

    /// A string literal inside a computed property: `"\(titel) von \(autor.name)"`.
    private static func interpolateRecord(
        _ text: String,
        record: Record?,
        scope: [String: String],
        objects: [String: Record],
        store: PreviewStore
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
                let value = evaluate(expression, record: record, scope: scope, objects: objects, store: store)
                result += value?.text ?? ""
                index = cursor
                continue
            }
            result.append(text[index])
            index = text.index(after: index)
        }
        return result
    }

    // MARK: - Splitting

    private static func splitTernary(_ text: String) -> (String, String, String)? {
        var depth = 0
        var question: String.Index?
        var quote = false
        for index in text.indices {
            let character = text[index]
            if character == "\"" { quote.toggle() }
            if quote { continue }
            if character == "(" { depth += 1 }
            if character == ")" { depth -= 1 }
            if depth == 0, character == "?", question == nil { question = index }
        }
        guard let question else { return nil }
        var depth2 = 0
        var quote2 = false
        for index in text.indices where index > question {
            let character = text[index]
            if character == "\"" { quote2.toggle() }
            if quote2 { continue }
            if character == "(" { depth2 += 1 }
            if character == ")" { depth2 -= 1 }
            if depth2 == 0, character == ":" {
                let condition = String(text[text.startIndex..<question]).trimmingCharacters(in: .whitespaces)
                let yes = String(text[text.index(after: question)..<index]).trimmingCharacters(in: .whitespaces)
                let no = String(text[text.index(after: index)...]).trimmingCharacters(in: .whitespaces)
                return (condition, yes, no)
            }
        }
        return nil
    }

    private static func splitComparison(_ text: String) -> (String, String, String)? {
        for op in [">=", "<=", "==", "!=", ">", "<"] {
            var depth = 0
            var quote = false
            var index = text.startIndex
            while index < text.endIndex {
                let character = text[index]
                if character == "\"" { quote.toggle() }
                if !quote {
                    if character == "(" { depth += 1 }
                    if character == ")" { depth -= 1 }
                    if depth == 0, text[index...].hasPrefix(op) {
                        let left = String(text[text.startIndex..<index]).trimmingCharacters(in: .whitespaces)
                        let rest = text[text.index(index, offsetBy: op.count)...]
                        return (left, op, String(rest).trimmingCharacters(in: .whitespaces))
                    }
                }
                index = text.index(after: index)
            }
        }
        return nil
    }

    private static func splitBinary(_ text: String, operators: [Character]) -> (String, Character, String)? {
        var depth = 0
        var quote = false
        var result: (String, Character, String)?
        var index = text.startIndex
        while index < text.endIndex {
            let character = text[index]
            if character == "\"" { quote.toggle() }
            if quote {
                index = text.index(after: index)
                continue
            }
            if character == "(" || character == "[" { depth += 1 }
            if character == ")" || character == "]" { depth -= 1 }
            if depth == 0, operators.contains(character) {
                let atStart = index == text.startIndex
                let previous = atStart ? nil : text[text.index(before: index)]
                let unary = previous == nil || previous == "(" || previous == "[" || previous == ","
                    || previous == "+" || previous == "-" || previous == "*" || previous == "/"
                if !unary {
                    let left = String(text[text.startIndex..<index])
                    let right = String(text[text.index(after: index)...])
                    result = (left, character, right)
                }
            }
            index = text.index(after: index)
        }
        return result
    }

    private static func balanced(_ text: String) -> Bool {
        var depth = 0
        for character in text {
            if character == "(" { depth += 1 }
            if character == ")" {
                depth -= 1
                if depth == 0 { return true }
            }
        }
        return depth == 0
    }
}

extension StateValue {
    var previewValue: PreviewValue {
        switch self {
        case .number(let value): return .number(value)
        case .string(let text): return .string(text)
        case .bool(let value): return .bool(value)
        }
    }
}

extension Dictionary where Key == String, Value == String {
    /// Fields of a record are visible by name inside its computed properties.
    func merged(_ record: Record?) -> [String: String] {
        guard let record else { return self }
        var result = self
        for (key, value) in record.fields {
            result[key] = value.text
        }
        return result
    }
}
