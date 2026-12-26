//! Swift language support: incremental parsing, syntax highlighting,
//! symbols, and the SwiftUI -> preview IR translator.

pub mod translate;
pub mod views;

use tree_sitter::{InputEdit, Parser, Point, Tree};

use self::translate::named_vec;

pub use translate::{TranslateResult, Translator};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Highlight {
    Keyword,
    Type,
    String,
    Number,
    Comment,
    Attribute,
    Function,
    Constant,
    Property,
    Operator,
    Punctuation,
}

pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Highlight,
}

pub struct SwiftDoc {
    parser: Parser,
    tree: Option<Tree>,
}

impl Default for SwiftDoc {
    fn default() -> Self {
        Self::new()
    }
}

impl SwiftDoc {
    pub fn new() -> Self {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_swift::LANGUAGE.into())
            .expect("tree-sitter-swift language");
        SwiftDoc {
            parser,
            tree: None,
        }
    }

    /// Parse `new_src` incrementally against the previous tree.
    /// `edit` describes how the text changed (byte range + start/end points).
    pub fn apply_edit(
        &mut self,
        new_src: &str,
        start_byte: usize,
        old_end_byte: usize,
        new_end_byte: usize,
        start_point: (usize, usize),
        old_end_point: (usize, usize),
        new_end_point: (usize, usize),
    ) {
        if let Some(tree) = self.tree.as_mut() {
            tree.edit(&InputEdit {
                start_byte,
                old_end_byte,
                new_end_byte,
                start_position: Point::new(start_point.0, start_point.1),
                old_end_position: Point::new(old_end_point.0, old_end_point.1),
                new_end_position: Point::new(new_end_point.0, new_end_point.1),
            });
        }
        let old = self.tree.take();
        self.tree = self.parser.parse(new_src, old.as_ref());
    }

    pub fn parse(&mut self, src: &str) {
        let old = self.tree.take();
        self.tree = self.parser.parse(src, old.as_ref());
    }

    pub fn has_tree(&self) -> bool {
        self.tree.is_some()
    }

    pub fn has_error(&self) -> bool {
        self.tree
            .as_ref()
            .map(|t| t.root_node().has_error())
            .unwrap_or(true)
    }

    pub fn highlight(&self, src: &str, max_bytes: usize) -> Vec<Span> {
        let tree = match &self.tree {
            Some(t) => t,
            None => return Vec::new(),
        };
        let mut spans = Vec::new();
        collect_highlights(tree.root_node(), src, &mut spans, max_bytes);
        spans
    }

    pub fn program(&self, src: &str, entry: Option<&str>) -> TranslateResult {
        let tree = match &self.tree {
            Some(t) => t,
            None => {
                let mut p = Parser::new();
                p.set_language(&tree_sitter_swift::LANGUAGE.into()).ok();
                let t = p.parse(src, None).expect("parse");
                return Translator::new(src).build_program(t.root_node(), entry);
            }
        };
        Translator::new(src).build_program(tree.root_node(), entry)
    }

    /// Byte range of the innermost brace block that contains `byte`, for folding.
    pub fn fold_ranges(&self, src: &str) -> Vec<(usize, usize, usize)> {
        let tree = match &self.tree {
            Some(t) => t,
            None => return Vec::new(),
        };
        let mut out = Vec::new();
        collect_folds(tree.root_node(), src, &mut out);
        out
    }

    /// Names of all `struct X: View` in the file, for the preview picker.
    pub fn view_names(&self, src: &str) -> Vec<String> {
        let tree = match &self.tree {
            Some(t) => t,
            None => return Vec::new(),
        };
        let mut names = Vec::new();
        let mut stack = vec![tree.root_node()];
        while let Some(n) = stack.pop() {
            if n.kind() == "class_declaration" {
                let raw = &src[n.byte_range()];
                if raw.contains(": View") || raw.contains(": SwiftUI.View") {
                    if let Some(t) = named_vec(n)
                        .into_iter()
                        .find(|x| x.kind() == "type_identifier")
                    {
                        names.push(src[t.byte_range()].to_string());
                    }
                }
            }
            let mut c = n.walk();
            for ch in n.named_children(&mut c) {
                stack.push(ch);
            }
        }
        names
    }

    pub fn symbols(&self, src: &str) -> Vec<(usize, String, String, usize)> {
        let tree = match &self.tree {
            Some(t) => t,
            None => return Vec::new(),
        };
        let mut out = Vec::new();
        let mut stack = vec![tree.root_node()];
        while let Some(n) = stack.pop() {
            let kind = match n.kind() {
                "class_declaration" => {
                    let raw = &src[n.byte_range()];
                    if raw.starts_with("struct") {
                        "struct"
                    } else if raw.starts_with("class") {
                        "class"
                    } else if raw.starts_with("enum") {
                        "enum"
                    } else {
                        "type"
                    }
                }
                "function_declaration" => "func",
                _ => "",
            };
            if !kind.is_empty() {
                let mut c = n.walk();
                let name_node = n.named_children(&mut c).find(|x| {
                    matches!(
                        x.kind(),
                        "type_identifier" | "simple_identifier" | "navigation_expression"
                    )
                });
                if let Some(nn) = name_node {
                    let name = src[nn.byte_range()].to_string();
                    let row = n.start_position().row;
                    if !name.contains('(') {
                        out.push((row, name, kind.to_string(), n.start_byte()));
                    }
                }
            }
            let mut c = n.walk();
            for ch in n.named_children(&mut c) {
                stack.push(ch);
            }
        }
        out.sort_by_key(|s| s.0);
        out
    }
}

fn collect_highlights(node: tree_sitter::Node, src: &str, out: &mut Vec<Span>, max_bytes: usize) {
    if node.start_byte() > max_bytes {
        return;
    }
    if node.child_count() == 0 {
        if node.start_byte() >= src.len() || node.end_byte() > src.len() {
            return;
        }
        let kind = classify(node.kind(), &src[node.byte_range()]);
        if let Some(kind) = kind {
            out.push(Span {
                start: node.start_byte(),
                end: node.end_byte(),
                kind,
            });
        }
        return;
    }
    let mut c = node.walk();
    for ch in node.named_children(&mut c) {
        collect_highlights(ch, src, out, max_bytes);
    }
}

fn classify(kind: &str, text: &str) -> Option<Highlight> {
    match kind {
        "line_comment" | "multiline_comment" | "comment" => Some(Highlight::Comment),
        "line_string_literal" | "multi_line_string_literal" | "line_str_text" => {
            Some(Highlight::String)
        }
        "integer_literal" | "real_literal" | "hex_literal" => Some(Highlight::Number),
        "attribute" | "type_identifier" | "attribute_name" | "user_type" => Some(Highlight::Attribute),
        "simple_identifier" => match text {
            "self" | "nil" | "true" | "false" | "super" => Some(Highlight::Constant),
            _ => None,
        },
        "boolean_literal" => Some(Highlight::Constant),
        "struct" | "class" | "enum" | "protocol" | "extension" | "func" | "let" | "var" | "if"
        | "else" | "guard" | "return" | "for" | "while" | "in" | "switch" | "case" | "default"
        | "import" | "init" | "deinit" | "some" | "any" | "async" | "await" | "throw" | "throws"
        | "try" | "private" | "public" | "internal" | "fileprivate" | "static" | "mutating"
        | "override" | "final" | "where" | "as" | "is" | "inout" | "lazy" | "weak" | "typealias" => {
            Some(Highlight::Keyword)
        }
        _ => None,
    }
}

fn collect_folds(node: tree_sitter::Node, src: &str, out: &mut Vec<(usize, usize, usize)>) {
    if matches!(
        node.kind(),
        "class_body" | "lambda_literal" | "statements" | "computed_property"
    ) {
        let start_row = node.start_position().row;
        let end_row = node.end_position().row;
        if end_row > start_row {
            let raw = &src[node.byte_range()];
            let header_end = raw.find('\n').map(|i| node.start_byte() + i).unwrap_or(node.start_byte());
            out.push((start_row, header_end, node.end_byte()));
        }
    }
    let mut c = node.walk();
    for ch in node.named_children(&mut c) {
        collect_folds(ch, src, out);
    }
}
