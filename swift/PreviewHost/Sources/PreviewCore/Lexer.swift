import Foundation

/// A small tokenizer for the SwiftUI subset we can preview.
/// It is not a full Swift lexer: it keeps what the preview needs and skips the rest.
enum TokenKind: Equatable {
    case identifier(String)
    case string(String)
    case number(Double)
    case symbol(Character)
    case arrow
    case other
}

struct Token: Equatable {
    var kind: TokenKind
    var line: Int
    var column: Int
}

struct Lexer {
    private let chars: [Character]
    private var index = 0
    private var line = 1
    private var column = 1

    init(_ source: String) {
        chars = Array(source)
    }

    static func tokenize(_ source: String) -> [Token] {
        var lexer = Lexer(source)
        var tokens: [Token] = []
        while let token = lexer.next() {
            tokens.append(token)
        }
        return tokens
    }

    private mutating func advance() -> Character? {
        guard index < chars.count else { return nil }
        let c = chars[index]
        index += 1
        if c == "\n" {
            line += 1
            column = 1
        } else {
            column += 1
        }
        return c
    }

    private func peek(_ offset: Int = 0) -> Character? {
        let i = index + offset
        return i < chars.count ? chars[i] : nil
    }

    private mutating func skipTrivia() {
        while let c = peek() {
            if c == " " || c == "\t" || c == "\n" || c == "\r" {
                _ = advance()
            } else if c == "/" && peek(1) == "/" {
                while let d = peek(), d != "\n" { _ = advance() }
            } else if c == "/" && peek(1) == "*" {
                _ = advance()
                _ = advance()
                while let d = peek() {
                    if d == "*" && peek(1) == "/" {
                        _ = advance()
                        _ = advance()
                        break
                    }
                    _ = advance()
                }
            } else {
                return
            }
        }
    }

    private mutating func next() -> Token? {
        skipTrivia()
        guard let c = peek() else { return nil }
        let startLine = line
        let startColumn = column

        if c.isLetter || c == "_" || c == "$" {
            var value = ""
            while let d = peek(), d.isLetter || d.isNumber || d == "_" || d == "$" {
                value.append(advance()!)
            }
            return Token(kind: .identifier(value), line: startLine, column: startColumn)
        }

        if c.isNumber {
            var value = ""
            while let d = peek(), d.isNumber || d == "." || d == "_" {
                if d == "." && !(peek(1)?.isNumber ?? false) { break }
                value.append(advance()!)
            }
            return Token(kind: .number(Double(value.replacingOccurrences(of: "_", with: "")) ?? 0), line: startLine, column: startColumn)
        }

        if c == "\"" {
            _ = advance()
            var value = ""
            var multiline = false
            if peek() == "\"" && peek(1) == "\"" {
                multiline = true
                _ = advance()
                _ = advance()
            }
            while let d = peek() {
                if multiline {
                    if d == "\"" && peek(1) == "\"" && peek(2) == "\"" {
                        _ = advance(); _ = advance(); _ = advance()
                        break
                    }
                    value.append(advance()!)
                } else {
                    if d == "\"" { _ = advance(); break }
                    if d == "\\" {
                        _ = advance()
                        if let escaped = advance() {
                            switch escaped {
                            case "n": value.append("\n")
                            case "t": value.append("\t")
                            case "\"": value.append("\"")
                            case "\\": value.append("\\")
                            default:
                                value.append("\\")
                                value.append(escaped)
                            }
                        }
                        continue
                    }
                    value.append(advance()!)
                }
            }
            return Token(kind: .string(value), line: startLine, column: startColumn)
        }

        _ = advance()
        if c == "-" && peek() == ">" {
            _ = advance()
            return Token(kind: .arrow, line: startLine, column: startColumn)
        }
        if "{}()[],:.;=<>!+-*/?&|@#%^~".contains(c) {
            return Token(kind: .symbol(c), line: startLine, column: startColumn)
        }
        return Token(kind: .other, line: startLine, column: startColumn)
    }
}
