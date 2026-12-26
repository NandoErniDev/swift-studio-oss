//! Swift syntax highlighting for the editor.
//!
//! A byte-level scanner with per-line state. It runs over the whole file on
//! each change; a 3 200-line file costs about a millisecond, so typing stays
//! quick without an incremental cache.
//!
//! This is not a compiler. Strings, comments, numbers, keywords, types and
//! attributes are enough to read code comfortably.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Keyword,
    Type,
    String,
    Number,
    Comment,
    Attribute,
    Function,
    Property,
}

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Normal,
    BlockComment(u32),
    MultilineString,
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "associatedtype"
            | "class"
            | "deinit"
            | "enum"
            | "extension"
            | "fileprivate"
            | "func"
            | "import"
            | "init"
            | "inout"
            | "internal"
            | "let"
            | "open"
            | "operator"
            | "private"
            | "protocol"
            | "public"
            | "rethrows"
            | "static"
            | "struct"
            | "subscript"
            | "typealias"
            | "var"
            | "break"
            | "case"
            | "continue"
            | "default"
            | "defer"
            | "do"
            | "else"
            | "fallthrough"
            | "for"
            | "guard"
            | "if"
            | "in"
            | "repeat"
            | "return"
            | "switch"
            | "where"
            | "while"
            | "as"
            | "catch"
            | "is"
            | "throw"
            | "throws"
            | "try"
            | "await"
            | "async"
            | "some"
            | "any"
            | "nil"
            | "true"
            | "false"
            | "self"
            | "Self"
            | "super"
            | "actor"
            | "mutating"
            | "nonmutating"
            | "override"
            | "final"
            | "lazy"
            | "weak"
            | "unowned"
            | "convenience"
            | "required"
            | "indirect"
            | "prefix"
            | "postfix"
            | "infix"
            | "get"
            | "set"
            | "willSet"
            | "didSet"
    )
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

/// Walk one line, appending spans. `state` carries block comments and
/// multi-line strings across lines.
fn scan_line(line: &str, state: &mut State, out: &mut Vec<Span>) {
    let b = line.as_bytes();
    let n = b.len();
    let mut i = 0usize;

    match *state {
        State::BlockComment(mut depth) => {
            while i < n {
                if b[i] == b'*' && i + 1 < n && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else if b[i] == b'/' && i + 1 < n && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out.push(Span { start: 0, end: i.min(n), kind: Kind::Comment });
            if depth > 0 {
                *state = State::BlockComment(depth);
                return;
            }
            *state = State::Normal;
        }
        State::MultilineString => {
            let mut closed = false;
            while i + 2 < n {
                if &b[i..i + 3] == b"\"\"\"" {
                    i += 3;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                out.push(Span { start: 0, end: n, kind: Kind::String });
                return;
            }
            out.push(Span { start: 0, end: i, kind: Kind::String });
            *state = State::Normal;
        }
        State::Normal => {}
    }

    while i < n {
        let c = b[i];
        if c == b'/' && i + 1 < n && b[i + 1] == b'/' {
            out.push(Span { start: i, end: n, kind: Kind::Comment });
            return;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'*' {
            let start = i;
            let mut depth = 1u32;
            i += 2;
            while i < n {
                if b[i] == b'/' && i + 1 < n && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && i + 1 < n && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push(Span { start, end: i, kind: Kind::Comment });
            if depth > 0 {
                *state = State::BlockComment(depth);
                return;
            }
            continue;
        }
        if c == b'"' {
            let multiline = i + 2 < n && b[i + 1] == b'"' && b[i + 2] == b'"';
            let start = i;
            if multiline {
                i += 3;
                let mut closed = false;
                while i + 2 < n {
                    if &b[i..i + 3] == b"\"\"\"" {
                        i += 3;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                out.push(Span { start, end: i, kind: Kind::String });
                if !closed {
                    *state = State::MultilineString;
                    return;
                }
            } else {
                i += 1;
                while i < n {
                    if b[i] == b'\\' {
                        i += 2;
                    } else if b[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                out.push(Span { start, end: i.min(n), kind: Kind::String });
            }
            continue;
        }
        if c == b'@' {
            let start = i;
            i += 1;
            while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Span { start, end: i, kind: Kind::Attribute });
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || b[i] == b'_') {
                i += 1;
            }
            out.push(Span { start, end: i, kind: Kind::Number });
            continue;
        }
        if is_word_byte(c) {
            let start = i;
            while i < n && is_word_byte(b[i]) {
                i += 1;
            }
            let word = &line[start..i];
            let after_dot = start > 0 && b[start - 1] == b'.';
            let kind = if after_dot {
                if i < n && b[i] == b'(' {
                    Kind::Function
                } else {
                    Kind::Property
                }
            } else if is_keyword(word) {
                Kind::Keyword
            } else if word.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                Kind::Type
            } else if i < n && b[i] == b'(' {
                Kind::Function
            } else {
                Kind::Plain
            };
            out.push(Span { start, end: i, kind });
            continue;
        }
        if c < 0x80 {
            i += 1;
        } else {
            i += line[i..]
                .chars()
                .next()
                .map(|c| c.len_utf8())
                .unwrap_or(1);
        }
    }
}

/// Highlight the whole document, one span list per line.
pub fn highlight(text: &str) -> Vec<Vec<Span>> {
    let mut state = State::Normal;
    let mut lines = Vec::with_capacity(text.len() / 32 + 1);
    for line in text.split('\n') {
        let mut spans = Vec::new();
        scan_line(line, &mut state, &mut spans);
        lines.push(spans);
    }
    if lines.is_empty() {
        lines.push(Vec::new());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<Kind> {
        highlight(text)
            .into_iter()
            .flatten()
            .map(|s| s.kind)
            .collect()
    }

    #[test]
    fn finds_keywords_and_strings() {
        let list = kinds("let name = \"Buffy\" // hi");
        assert_eq!(
            list,
            vec![Kind::Keyword, Kind::Plain, Kind::String, Kind::Comment]
        );
    }

    #[test]
    fn block_comment_spans_lines() {
        let lines = highlight("/* a\n b */ let x = 1");
        assert_eq!(lines[0][0].kind, Kind::Comment);
        assert_eq!(lines[1][0].kind, Kind::Comment);
        assert!(lines[1].iter().any(|s| s.kind == Kind::Keyword));
    }

    #[test]
    fn type_names_get_a_colour() {
        let list = kinds("struct Counter { }");
        assert_eq!(list[0], Kind::Keyword);
        assert_eq!(list[1], Kind::Type);
    }

    #[test]
    fn multiline_strings_continue() {
        let lines = highlight("let a = \"\"\"\ntext\n\"\"\"");
        assert_eq!(lines[0][0].kind, Kind::Keyword);
        assert_eq!(lines[0].last().unwrap().kind, Kind::String);
        assert_eq!(lines[1][0].kind, Kind::String);
        assert_eq!(lines[2][0].kind, Kind::String);
    }
}
