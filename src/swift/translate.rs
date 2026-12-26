//! Swift (tree-sitter) -> preview IR translation.
//!
//! This is not a Swift compiler. It recognises the documented subset of SwiftUI
//! declarations and view expressions and turns them into the IR that the preview
//! host renders with real SwiftUI. Anything else becomes a diagnostic, never a crash.

use std::collections::{BTreeMap, HashMap, HashSet};
use tree_sitter::Node as TsNode;

use crate::ir::*;

pub(crate) fn first_named<'t>(n: TsNode<'t>) -> Option<TsNode<'t>> {
    let mut c = n.walk();
    let v: Vec<TsNode<'t>> = n.named_children(&mut c).collect();
    v.into_iter().next()
}

pub(crate) fn named_vec<'t>(n: TsNode<'t>) -> Vec<TsNode<'t>> {
    let mut c = n.walk();
    n.named_children(&mut c).collect()
}

pub(crate) fn child_vec<'t>(n: TsNode<'t>) -> Vec<TsNode<'t>> {
    let mut c = n.walk();
    n.children(&mut c).collect()
}


pub struct ViewInfo {
    pub name: String,
    pub params: Vec<ParamSpec>,
    pub state: Vec<StateVar>,
    pub body: Option<(usize, usize)>,
}

pub struct TranslateResult {
    pub program: Program,
    pub diagnostics: Vec<Diagnostic>,
    pub root_name: Option<String>,
}

pub struct Translator<'a> {
    pub(crate) src: &'a str,
    pub(crate) views: HashMap<String, ViewInfo>,
    pub(crate) view_names: Vec<String>,
    pub(crate) state_names: HashSet<String>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) loops: Vec<String>,
    pub(crate) depth: usize,
    pub(crate) root_node: Option<TsNode<'a>>,
}

fn text<'a>(src: &'a str, n: TsNode) -> &'a str {
    &src[n.byte_range()]
}

impl<'a> Translator<'a> {
    pub fn new(src: &'a str) -> Self {
        Translator {
            src,
            views: HashMap::new(),
            view_names: Vec::new(),
            state_names: HashSet::new(),
            diagnostics: Vec::new(),
            loops: Vec::new(),
            depth: 0,
            root_node: None,
        }
    }

    // MARK: helpers

    fn named(&self, n: TsNode<'a>) -> Vec<TsNode<'a>> {
        let mut c = n.walk();
        n.named_children(&mut c).collect()
    }

    fn find_kind(&self, n: TsNode<'a>, kind: &str) -> Option<TsNode<'a>> {
        let mut c = n.walk();
        child_vec(n).into_iter().find(|x| x.kind() == kind)
    }

    fn find_named_kind(&self, n: TsNode<'a>, kind: &str) -> Option<TsNode<'a>> {
        let mut c = n.walk();
        named_vec(n).into_iter().find(|x| x.kind() == kind)
    }

    pub(crate) fn diag(&mut self, n: TsNode, msg: impl Into<String>) {
        let pos = n.start_position();
        self.diagnostics.push(Diagnostic {
            line: pos.row as u32 + 1,
            column: pos.column as u32 + 1,
            end_line: Some(n.end_position().row as u32 + 1),
            end_column: Some(n.end_position().column as u32 + 1),
            message: msg.into(),
            severity: "warning".into(),
        });
    }

    pub(crate) fn error_diags(&mut self, n: TsNode) {
        if n.is_missing() || n.is_error() {
            let pos = n.start_position();
            self.diagnostics.push(Diagnostic {
                line: pos.row as u32 + 1,
                column: pos.column as u32 + 1,
                end_line: Some(n.end_position().row as u32 + 1),
                end_column: Some(n.end_position().column as u32 + 1),
                message: if n.is_missing() {
                    format!("Expected {}", n.kind())
                } else {
                    "Syntax error".to_string()
                },
                severity: "error".into(),
            });
        }
        let mut c = n.walk();
        for ch in n.children(&mut c) {
            if ch.is_error() || ch.is_missing() || ch.has_error() {
                self.error_diags(ch);
            }
        }
    }

    // MARK: declaration collection

    pub fn collect_declarations(&mut self, root: TsNode<'a>) {
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            if n.kind() == "class_declaration" {
                self.collect_struct(n);
            }
            let mut c = n.walk();
            for ch in n.named_children(&mut c) {
                stack.push(ch);
            }
        }
    }

    fn collect_struct(&mut self, n: TsNode<'a>) {
        let name = match self.find_named_kind(n, "type_identifier") {
            Some(t) => text(self.src, t).to_string(),
            None => return,
        };
        let mut conforms_view = false;
        let mut c = n.walk();
        for ch in n.named_children(&mut c) {
            if ch.kind() == "inheritance_specifier" {
                let t = text(self.src, ch);
                if t.contains("View") {
                    conforms_view = true;
                }
            }
        }
        if !conforms_view {
            return;
        }
        let body = match self.find_named_kind(n, "class_body") {
            Some(b) => b,
            None => return,
        };

        let mut params: Vec<ParamSpec> = Vec::new();
        let mut state: Vec<StateVar> = Vec::new();
        let mut body_range: Option<(usize, usize)> = None;

        let mut c = body.walk();
        for member in body.named_children(&mut c) {
            if member.kind() != "property_declaration" {
                continue;
            }
            let is_state = {
                let mut cc = member.walk();
                let mut found = false;
                for m in member.named_children(&mut cc) {
                    if m.kind() == "modifiers" {
                        let t = text(self.src, m);
                        if t.contains("@State")
                            || t.contains("@Binding")
                            || t.contains("@AppStorage")
                            || t.contains("@StateObject")
                        {
                            found = true;
                        }
                    }
                }
                found
            };
            let pname = match self.find_named_kind(member, "pattern") {
                Some(p) => {
                    let mut pc = p.walk();
                    match first_named(p) {
                        Some(id) => text(self.src, id).to_string(),
                        None => text(self.src, p).to_string(),
                    }
                }
                None => continue,
            };
            let init_expr = {
                let kids: Vec<TsNode> = child_vec(member);
                let mut out = None;
                let mut seen_eq = false;
                for k in &kids {
                    if k.kind() == "=" {
                        seen_eq = true;
                        continue;
                    }
                    if seen_eq {
                        out = Some(*k);
                        break;
                    }
                }
                out
            };

            if pname == "body" {
                if let Some(computed) = self.find_named_kind(member, "computed_property") {
                    body_range = Some((computed.byte_range().start, computed.byte_range().end));
                }
                continue;
            }
            if is_state {
                let init = init_expr
                    .and_then(|e| self.expr_value(e))
                    .unwrap_or(Value::Null);
                state.push(StateVar {
                    name: pname.clone(),
                    kind: init.kind().to_string(),
                    initial: init,
                });
                continue;
            }
            // plain stored property -> view parameter
            let kind = if let Some(init) = init_expr {
                self.expr_value(init)
                    .map(|v| v.kind().to_string())
                    .unwrap_or_else(|| "String".into())
            } else {
                "String".into()
            };
            params.push(ParamSpec {
                name: pname,
                kind,
            });
        }

        for sv in &state {
            self.state_names.insert(sv.name.clone());
        }
        self.view_names.push(name.clone());
        self.views.insert(
            name.clone(),
            ViewInfo {
                name,
                params,
                state,
                body: body_range,
            },
        );
    }

    // MARK: values and expressions

    pub(crate) fn expr_value(&self, n: TsNode<'a>) -> Option<Value> {
        match n.kind() {
            "integer_literal" => text(self.src, n).replace('_', "").parse::<i64>().ok().map(Value::int),
            "real_literal" => text(self.src, n).replace('_', "").parse::<f64>().ok().map(Value::double),
            "boolean_literal" => Some(Value::bool(text(self.src, n) == "true")),
            "line_string_literal" | "multi_line_string_literal" => {
                let raw = text(self.src, n);
                let inner = raw
                    .trim_start_matches('"')
                    .trim_end_matches('"')
                    .trim_matches('#');
                Some(Value::string(inner.trim()))
            }
            "nil" => Some(Value::Null),
            "prefix_expression" => {
                let raw = text(self.src, n);
                if let Some(rest) = raw.strip_prefix('-') {
                    return rest.trim().parse::<f64>().ok().map(Value::double);
                }
                None
            }
            "parenthesized_expression" => {
                let mut c = n.walk();
                let inner = first_named(n)?;
                self.expr_value(inner)
            }
            _ => None,
        }
    }

    pub(crate) fn str_literal(&mut self, n: TsNode<'a>) -> Option<Str> {
        match n.kind() {
            "line_string_literal" | "multi_line_string_literal" => {
                let mut parts = Vec::new();
                let mut c = n.walk();
                for ch in n.named_children(&mut c) {
                    match ch.kind() {
                        "line_str_text" => parts.push(StrPart::Lit(text(self.src, ch).to_string())),
                        "interpolated_expression" => {
                            let mut ic = ch.walk();
                            if let Some(inner) = first_named(ch) {
                                if let Some(e) = self.expr(inner) {
                                    parts.push(StrPart::E(e));
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if parts.is_empty() {
                    parts.push(StrPart::Lit(String::new()));
                }
                Some(Str { parts })
            }
            _ => None,
        }
    }

    /// Translate an expression into a preview Expr.
    pub fn expr(&mut self, n: TsNode<'a>) -> Option<Expr> {
        match n.kind() {
            "integer_literal" => self.expr_value(n).map(Expr::lit),
            "real_literal" => self.expr_value(n).map(Expr::lit),
            "boolean_literal" => self.expr_value(n).map(Expr::lit),
            "nil" => Some(Expr::lit(Value::Null)),
            "line_string_literal" | "multi_line_string_literal" => self.str_literal(n).map(|s| Expr::Str { v: s }),
            "simple_identifier" => {
                let raw = text(self.src, n);
                if let Some(name) = raw.strip_prefix('$') {
                    return Some(Expr::r(name));
                }
                Some(Expr::r(raw))
            }
            "navigation_expression" => {
                let mut c = n.walk();
                let kids: Vec<TsNode> = n.named_children(&mut c).collect();
                if kids.is_empty() {
                    return None;
                }
                let base = kids[0];
                if kids.len() >= 2 && kids[1].kind() == "navigation_suffix" {
                    let mut sc = kids[1].walk();
                    let member = kids[1]
                        .named_children(&mut sc)
                        .find(|x| x.kind() == "simple_identifier");
                    if let Some(m) = member {
                        let name = text(self.src, m);
                        // self.x, item.x -> the bare name is enough for the subset
                        if text(self.src, base) == "self" {
                            return Some(Expr::Member {
                                name: name.to_string(),
                            });
                        }
                        return Some(Expr::Member {
                            name: name.to_string(),
                        });
                    }
                }
                self.expr(base)
            }
            "prefix_expression" => {
                let raw = text(self.src, n);
                if let Some(rest) = raw.strip_prefix('-') {
                    if let Some(v) = rest.trim().parse::<f64>().ok() {
                        return Some(Expr::lit(Value::double(-v)));
                    }
                    let mut c = n.walk();
                    if let Some(inner) = named_vec(n).into_iter().find(|x| x.kind() != ".") {
                        return self.expr(inner).map(|e| Expr::Neg { e: Box::new(e) });
                    }
                }
                let mut c = n.walk();
                if let Some(inner) = first_named(n) {
                    return self.expr(inner);
                }
                None
            }
            "parenthesized_expression" => {
                let mut c = n.walk();
                let inner = first_named(n)?;
                self.expr(inner)
            }
            "additive_expression" | "multiplicative_expression" | "comparison_expression"
            | "conjunction_expression" | "disjunction_expression" | "equality_expression" => {
                self.binary(n).map(|(op, l, r)| Expr::Bin {
                    op,
                    l: Box::new(l),
                    r: Box::new(r),
                })
            }
            "ternary_expression" => {
                let mut c = n.walk();
                let kids: Vec<TsNode> = n.named_children(&mut c).collect();
                if kids.len() == 3 {
                    let cond = self.cond(kids[0])?;
                    let a = self.expr(kids[1])?;
                    let b = self.expr(kids[2])?;
                    return Some(Expr::Tern {
                        c: Box::new(cond),
                        a: Box::new(a),
                        b: Box::new(b),
                    });
                }
                None
            }
            "call_expression" => {
                // String(x), Int(x), max(a,b) ...
                let raw = text(self.src, n);
                let fname = raw.split('(').next().unwrap_or("").to_string();
                if fname.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
                    || matches!(fname.as_str(), "max" | "min" | "abs")
                {
                    let args = self.call_args(n).into_iter().filter_map(|(_, a)| self.expr(a)).collect();
                    return Some(Expr::Call { f: fname, args });
                }
                let mut c = n.walk();
                let first = first_named(n)?;
                self.expr(first)
            }
            _ => None,
        }
    }

    fn binary(&mut self, n: TsNode<'a>) -> Option<(String, Expr, Expr)> {
        let raw = text(self.src, n);
        for op in [
            "==", "!=", ">=", "<=", "&&", "||", "+", "-", "*", "/", "%", "<", ">",
        ] {
            if let Some(idx) = raw.find(op) {
                // avoid splitting "..<" and "..." ranges
                if (op == "<" || op == ">") && raw[idx..].starts_with("..") {
                    continue;
                }
                let left_src = &raw[..idx];
                let right_src = &raw[idx + op.len()..];
                let l = self.expr_by_text(n, left_src)?;
                let r = self.expr_by_text(n, right_src)?;
                return Some((op.to_string(), l, r));
            }
        }
        None
    }

    fn expr_by_text(&mut self, parent: TsNode<'a>, needle: &str) -> Option<Expr> {
        let mut c = parent.walk();
        for ch in parent.named_children(&mut c) {
            if text(self.src, ch).trim() == needle.trim() {
                return self.expr(ch);
            }
        }
        // fall back: try to parse the text as a simple ref/literal
        let t = needle.trim();
        if let Ok(i) = t.parse::<i64>() {
            return Some(Expr::int(i));
        }
        if let Ok(d) = t.parse::<f64>() {
            return Some(Expr::lit(Value::double(d)));
        }
        if !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Some(Expr::r(t));
        }
        None
    }

    pub fn cond(&mut self, n: TsNode<'a>) -> Option<Cond> {
        match n.kind() {
            "boolean_literal" => Some(if text(self.src, n) == "true" {
                Cond::True
            } else {
                Cond::False
            }),
            "simple_identifier" => {
                let raw = text(self.src, n);
                Some(Cond::Ref {
                    name: raw.trim_start_matches('$').to_string(),
                })
            }
            "navigation_expression" => {
                let mut c = n.walk();
                let kids: Vec<TsNode> = n.named_children(&mut c).collect();
                if kids.len() >= 2 {
                    if let Some(m) = named_vec(kids[1])
                        .into_iter()
                        .find(|x| x.kind() == "simple_identifier")
                    {
                        return Some(Cond::Ref {
                            name: text(self.src, m).to_string(),
                        });
                    }
                }
                None
            }
            "prefix_expression" => {
                let raw = text(self.src, n);
                if raw.trim_start().starts_with('!') {
                    let mut c = n.walk();
                    let inner = named_vec(n).into_iter().find(|x| x.kind() != ".")?;
                    return self.cond(inner).map(|e| Cond::Not {
                        e: Box::new(e),
                    });
                }
                None
            }
            "conjunction_expression" | "disjunction_expression" => {
                let is_and = text(self.src, n).contains("&&");
                let mut items = Vec::new();
                let mut c = n.walk();
                for ch in n.named_children(&mut c) {
                    if let Some(cc) = self.cond(ch) {
                        items.push(cc);
                    }
                }
                if items.is_empty() {
                    return None;
                }
                Some(if is_and {
                    Cond::And { items }
                } else {
                    Cond::Or { items }
                })
            }
            "comparison_expression" | "equality_expression" => {
                let raw = text(self.src, n);
                let ops = ["==", "!=", ">=", "<=", "<", ">"];
                for op in ops {
                    if let Some(idx) = raw.find(op) {
                        let l = self.expr_by_text(n, &raw[..idx])?;
                        let r = self.expr_by_text(n, &raw[idx + op.len()..])?;
                        return Some(Cond::Cmp {
                            op: op.to_string(),
                            l,
                            r,
                        });
                    }
                }
                None
            }
            "parenthesized_expression" => {
                let mut c = n.walk();
                let inner = first_named(n)?;
                self.cond(inner)
            }
            _ => {
                let e = self.expr(n)?;
                Some(Cond::Cmp {
                    op: "==".into(),
                    l: e,
                    r: Expr::lit(Value::bool(true)),
                })
            }
        }
    }

    // MARK: call helpers

    pub fn call_args(&self, call: TsNode<'a>) -> Vec<(Option<String>, TsNode<'a>)> {
        let mut out = Vec::new();
        let mut stack = vec![call];
        while let Some(n) = stack.pop() {
            if n.kind() == "value_arguments" {
                let mut c = n.walk();
                for arg in n.named_children(&mut c) {
                    if arg.kind() != "value_argument" {
                        continue;
                    }
                    let mut ac = arg.walk();
                    let kids: Vec<TsNode> = arg.named_children(&mut ac).collect();
                    let mut label = None;
                    let mut value = None;
                    for k in kids {
                        if k.kind() == "value_argument_label" {
                            label = Some(text(self.src, k).trim().to_string());
                        } else if value.is_none() {
                            value = Some(k);
                        }
                    }
                    if let Some(v) = value {
                        out.push((label, v));
                    }
                }
            }
            let mut c = n.walk();
            for ch in n.named_children(&mut c) {
                // do not descend into nested calls' arguments
                if ch.kind() != "lambda_literal" && ch.kind() != "call_expression" {
                    stack.push(ch);
                }
            }
        }
        out
    }

    pub(crate) fn call_lambdas(&self, call: TsNode<'a>) -> Vec<TsNode<'a>> {
        let mut out = Vec::new();
        let mut c = call.walk();
        for ch in call.children(&mut c) {
            if ch.kind() == "lambda_literal" {
                out.push(ch);
            } else if ch.kind() == "call_suffix" {
                let mut sc = ch.walk();
                for sub in ch.children(&mut sc) {
                    if sub.kind() == "lambda_literal" {
                        out.push(sub);
                    }
                }
            }
        }
        out
    }

    pub(crate) fn callee_name(&self, call: TsNode<'a>) -> Option<String> {
        let first = {
            let mut c = call.walk();
            first_named(call)
        }?;
        match first.kind() {
            "simple_identifier" => Some(text(self.src, first).to_string()),
            "navigation_expression" => {
                let mut c = first.walk();
                let inner = first_named(first)?;
                if inner.kind() == "simple_identifier" {
                    Some(text(self.src, inner).to_string())
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
