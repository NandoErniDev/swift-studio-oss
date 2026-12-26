//! View-builder translation: SwiftUI call expressions -> IR nodes.

use std::collections::BTreeMap;
use tree_sitter::Node as TsNode;

use super::translate::{first_named, named_vec, TranslateResult, Translator};
use crate::ir::*;

impl<'a> Translator<'a> {
    // MARK: program assembly

    pub fn build_program(mut self, root_node: TsNode<'a>, entry_hint: Option<&str>) -> TranslateResult {
        self.root_node = Some(root_node);
        self.error_diags(root_node);
        self.collect_declarations(root_node);

        let entry = entry_hint
            .map(|s| s.to_string())
            .filter(|s| self.views.contains_key(s))
            .or_else(|| {
                if self.views.contains_key("ContentView") {
                    Some("ContentView".to_string())
                } else {
                    self.view_names.first().cloned()
                }
            });

        let mut views: BTreeMap<String, ViewDef> = BTreeMap::new();
        let names: Vec<String> = self.view_names.clone();
        let mut root = Node::new("empty");
        let mut root_state: Vec<StateVar> = Vec::new();

        for name in &names {
            let info = match self.views.get(name) {
                Some(i) => i,
                None => continue,
            };
            let params = info.params.clone();
            let state = info.state.clone();
            let body_range = info.body;
            let body = match body_range {
                Some((start, end)) => self.translate_body(start, end, &params, &state),
                None => Node::new("empty"),
            };
            if entry.as_deref() == Some(name.as_str()) {
                root = body.clone();
                root_state = state.clone();
            }
            views.insert(
                name.clone(),
                ViewDef {
                    name: name.clone(),
                    params,
                    state,
                    body,
                },
            );
        }

        if root.k == "empty" {
            self.diagnostics.push(Diagnostic {
                line: 1,
                column: 1,
                message: "No SwiftUI View found in this file".into(),
                severity: "error".into(),
                end_line: None,
                end_column: None,
            });
        }

        TranslateResult {
            program: Program {
                version: 1,
                root,
                views,
                state: root_state,
                theme: Some("auto".into()),
                diagnostics: Some(self.diagnostics.clone()),
            },
            diagnostics: self.diagnostics,
            root_name: entry,
        }
    }

    fn translate_body(
        &mut self,
        start: usize,
        end: usize,
        params: &[ParamSpec],
        _state: &[StateVar],
    ) -> Node {
        let root = match self.root_node {
            Some(r) => r,
            None => return Node::new("empty"),
        };
        let computed = match find_node_at(root, start, end) {
            Some(n) => n,
            None => return Node::new("empty"),
        };
        // computed_property -> statements
        let mut c = computed.walk();
        let statements = computed
            .named_children(&mut c)
            .find(|n| n.kind() == "statements");
        let items = match statements {
            Some(s) => self.statements(s),
            None => Vec::new(),
        };
        let _ = params;
        let filtered: Vec<Node> = items.into_iter().filter(|n| n.k != "empty").collect();
        match filtered.len() {
            0 => Node::new("empty"),
            1 => filtered.into_iter().next().unwrap(),
            _ => Node::new("vstack").children(filtered),
        }
    }

    // MARK: statements -> nodes

    pub fn statements(&mut self, node: TsNode<'a>) -> Vec<Node> {
        let mut out = Vec::new();
        let mut c = node.walk();
        for ch in node.named_children(&mut c) {
            if let Some(n) = self.view_statement(ch) {
                out.push(n);
            }
        }
        out
    }

    fn view_statement(&mut self, n: TsNode<'a>) -> Option<Node> {
        self.depth += 1;
        if self.depth > 60 {
            self.depth -= 1;
            return None;
        }
        let result = match n.kind() {
            "call_expression" => self.call(n),
            "navigation_expression" => {
                let mut c = n.walk();
                let first = first_named(n);
                match (first, find_color_path(self.src, n)) {
                    (_, Some(c)) => Some(Node {
                        k: "color".into(),
                        color: Some(c),
                        ..Default::default()
                    }),
                    (Some(f), _) => self.view_statement(f),
                    _ => None,
                }
            }
            "if_statement" => self.if_node(n),
            "switch_statement" => {
                self.diag(n, "switch is not part of the preview subset");
                None
            }
            "for_statement" => {
                self.diag(n, "for loops are not part of the preview subset, use ForEach");
                None
            }
            "line_string_literal" | "multi_line_string_literal" => {
                self.str_literal(n).map(Node::text)
            }
            "simple_identifier" => {
                // A bare view instance by name, e.g. `ContentView()`
                Some(Node {
                    k: "custom".into(),
                    name: Some(self.src[n.byte_range()].to_string()),
                    ..Default::default()
                })
            }
            _ => {
                if n.is_error() {
                    None
                } else {
                    self.diag(n, format!("Unsupported view statement: {}", n.kind()));
                    None
                }
            }
        };
        self.depth -= 1;
        result
    }

    fn if_node(&mut self, n: TsNode<'a>) -> Option<Node> {
        let mut c = n.walk();
        let kids: Vec<TsNode> = n.named_children(&mut c).collect();
        let mut cond = None;
        let mut then_nodes = Vec::new();
        let mut else_nodes = Vec::new();
        let mut in_else = false;
        for k in kids {
            match k.kind() {
                "statements" => {
                    let nodes = self.statements(k);
                    if in_else {
                        else_nodes.extend(nodes);
                    } else {
                        then_nodes.extend(nodes);
                    }
                }
                "else" => in_else = true,
                "if_statement" if in_else => {
                    if let Some(nested) = self.if_node(k) {
                        else_nodes.push(nested);
                    }
                }
                _ if cond.is_none() => {
                    cond = self.cond(k);
                }
                _ => {}
            }
        }
        Some(Node {
            k: "if".into(),
            cond: Some(cond.unwrap_or(Cond::False)),
            then: Some(then_nodes),
            otherwise: Some(else_nodes),
            ..Default::default()
        })
    }

    // MARK: calls and modifier chains

    pub fn call(&mut self, n: TsNode<'a>) -> Option<Node> {
        let callee = {
            let mut c = n.walk();
            first_named(n)?
        };
        if callee.kind() == "navigation_expression" {
            let mut c = callee.walk();
            let kids: Vec<TsNode> = callee.named_children(&mut c).collect();
            if kids.is_empty() {
                return None;
            }
            let receiver = kids[0];
            let mut mod_name = None;
            if kids.len() >= 2 && kids[1].kind() == "navigation_suffix" {
                let mut sc = kids[1].walk();
                mod_name = kids[1]
                    .named_children(&mut sc)
                    .find(|x| x.kind() == "simple_identifier")
                    .map(|m| self.src[m.byte_range()].to_string());
            }
            let mut inner = if receiver.kind() == "call_expression" {
                self.call(receiver)?
            } else if receiver.kind() == "navigation_expression" {
                // e.g. Color.blue
                return self.color_expr(n);
            } else {
                return None;
            };
            if let Some(mname) = mod_name {
                let args = self.call_args(n);
                let lambdas = self.call_lambdas(n);
                let mods = self.modifier(&mname, args, lambdas, n, &mut inner);
                inner = inner.with_mods(mods);
            }
            return Some(inner);
        }
        let name = &self.src[callee.byte_range()].to_string();
        let args = self.call_args(n);
        let lambdas = self.call_lambdas(n);
        self.base_call(&name, args, lambdas, n)
    }

    fn color_expr(&mut self, n: TsNode<'a>) -> Option<Node> {
        if let Some(c) = find_color_path(self.src, n) {
            return Some(Node {
                k: "color".into(),
                color: Some(c),
                ..Default::default()
            });
        }
        // Color.blue -> node "color"
        let raw = &self.src[n.byte_range()];
        if let Some(rest) = raw.strip_prefix("Color.") {
            let name = rest.split('(').next().unwrap_or(rest).to_lowercase();
            return Some(Node {
                k: "color".into(),
                color: Some(ColorRef::new(&name)),
                ..Default::default()
            });
        }
        None
    }

    fn base_call(
        &mut self,
        name: &str,
        args: Vec<(Option<String>, TsNode<'a>)>,
        lambdas: Vec<TsNode<'a>>,
        n: TsNode<'a>,
    ) -> Option<Node> {
        let arg_node = |label: &str| -> Option<TsNode<'a>> {
            args.iter()
                .find(|(l, _)| l.as_deref() == Some(label))
                .map(|(_, v)| *v)
        };
        let first_arg = args.first().map(|(_, v)| *v);
        let content = |me: &mut Self| -> Vec<Node> {
            match lambdas.first() {
                Some(l) => me.lambda_nodes(*l),
                None => Vec::new(),
            }
        };
        let num = |me: &mut Self, l: &str| -> Option<f64> {
            arg_node(l).and_then(|v| me.expr_value(v)).map(|v| v.as_f64())
        };
        let dot = |me: &mut Self, l: &str| -> Option<String> {
            arg_node(l).map(|v| {
                me.src[v.byte_range()]
                    .trim()
                    .trim_start_matches('.')
                    .to_string()
            })
        };

        match name {
            "VStack" | "HStack" | "ZStack" => {
                let kind = match name {
                    "VStack" => "vstack",
                    "HStack" => "hstack",
                    _ => "zstack",
                };
                let mut node = Node::new(kind);
                if let Some(a) = dot(self, "alignment") {
                    node.align = Some(a);
                }
                if let Some(s) = num(self, "spacing") {
                    node.spacing = Some(s);
                }
                node.children = Some(content(self));
                Some(node)
            }
            "Group" => Some(Node {
                k: "group".into(),
                children: Some(content(self)),
                ..Default::default()
            }),
            "List" | "Form" => Some(Node {
                k: "vstack".into(),
                spacing: Some(0.0),
                children: Some(content(self)),
                ..Default::default()
            }),
            "ScrollView" => {
                let axis = args
                    .first()
                    .filter(|(l, _)| l.is_none())
                    .map(|(_, v)| self.src[v.byte_range()].trim().to_string())
                    .unwrap_or_default();
                let shows = arg_node("showsIndicators")
                    .map(|v| self.src[v.byte_range()].trim() == "true")
                    .unwrap_or(false);
                Some(Node {
                    k: "scroll".into(),
                    axis: Some(if axis.contains("horizontal") {
                        "horizontal".into()
                    } else {
                        "vertical".into()
                    }),
                    shows_indicator: Some(shows),
                    children: Some(content(self)),
                    ..Default::default()
                })
            }
            "LazyVStack" | "LazyHStack" => {
                let mut node = Node::new(if name == "LazyVStack" {
                    "lazyvstack"
                } else {
                    "lazyhstack"
                });
                if let Some(s) = num(self, "spacing") {
                    node.spacing = Some(s);
                }
                if let Some(a) = dot(self, "alignment") {
                    node.align = Some(a);
                }
                node.children = Some(content(self));
                Some(node)
            }
            "LazyVGrid" | "Grid" => {
                let columns = arg_node("columns").map(|c| {
                    self.src[c.byte_range()]
                        .matches("GridItem")
                        .count()
                        .max(1) as i64
                });
                Some(Node {
                    k: "lazyvgrid".into(),
                    columns: columns.or(Some(2)),
                    children: Some(content(self)),
                    ..Default::default()
                })
            }
            "Text" => {
                if let Some(v) = arg_node("verbatim") {
                    return Some(Node::text(Str::plain(self.src[v.byte_range()].trim_matches('"'))));
                }
                let text = match first_arg {
                    Some(v) => match self.str_literal(v) {
                        Some(s) => s,
                        None => match self.expr(v) {
                            Some(e) => Str {
                                parts: vec![StrPart::E(e)],
                            },
                            None => Str::plain(self.src[v.byte_range()].trim_matches('"')),
                        },
                    },
                    None => Str::plain(""),
                };
                Some(Node::text(text))
            }
            "Image" => {
                if let Some(sys) = arg_node("systemName") {
                    return Some(Node {
                        k: "image".into(),
                        system: Some(self.src[sys.byte_range()].trim_matches('"').to_string()),
                        ..Default::default()
                    });
                }
                let img = first_arg.map(|v| self.src[v.byte_range()].trim_matches('"').to_string());
                Some(Node {
                    k: "image".into(),
                    image_name: img,
                    ..Default::default()
                })
            }
            "Label" => {
                let text = first_arg
                    .and_then(|v| self.str_literal(v))
                    .unwrap_or_else(|| Str::plain(""));
                let sys = arg_node("systemImage").map(|v| self.src[v.byte_range()].trim_matches('"').to_string());
                Some(Node {
                    k: "label".into(),
                    value: Some(text),
                    system: sys,
                    ..Default::default()
                })
            }
            "Button" => {
                let label = if let Some(v) = first_arg {
                    match self.str_literal(v) {
                        Some(s) => Node::text(s),
                        None => self.view_statement(v)?.into(),
                    }
                } else if lambdas.len() > 1 {
                    let body = self.lambda_nodes(lambdas[1]);
                    if body.len() == 1 {
                        body.into_iter().next().unwrap()
                    } else {
                        Node::vstack(body)
                    }
                } else {
                    Node::text_plain("Button")
                };
                let actions = lambdas
                    .first()
                    .map(|l| self.actions(*l))
                    .unwrap_or_default();
                Some(Node {
                    k: "button".into(),
                    label: Some(Box::new(label)),
                    actions: Some(actions),
                    ..Default::default()
                })
            }
            "TextField" | "SecureField" => {
                let prompt = first_arg
                    .and_then(|v| self.str_literal(v))
                    .unwrap_or_else(|| Str::plain(""));
                let binding = arg_node("text")
                    .map(|v| self.src[v.byte_range()].trim().trim_start_matches('$').to_string());
                Some(Node {
                    k: if name == "SecureField" {
                        "securefield".into()
                    } else {
                        "textfield".into()
                    },
                    prompt: Some(prompt),
                    binding,
                    ..Default::default()
                })
            }
            "TextEditor" => {
                let binding = first_arg
                    .map(|v| self.src[v.byte_range()].trim().trim_start_matches('$').to_string());
                Some(Node {
                    k: "textarea".into(),
                    binding,
                    ..Default::default()
                })
            }
            "Toggle" => {
                let text = first_arg
                    .and_then(|v| self.str_literal(v))
                    .unwrap_or_else(|| Str::plain(""));
                let binding = arg_node("isOn")
                    .map(|v| self.src[v.byte_range()].trim().trim_start_matches('$').to_string());
                Some(Node {
                    k: "toggle".into(),
                    value: Some(text),
                    binding,
                    ..Default::default()
                })
            }
            "Slider" => {
                let binding = arg_node("value")
                    .map(|v| self.src[v.byte_range()].trim().trim_start_matches('$').to_string());
                let mut min_v = Some(0.0);
                let mut max_v = Some(1.0);
                if let Some(range) = arg_node("in") {
                    if let Some((a, b)) = parse_range(self.src, range) {
                        min_v = Some(a);
                        max_v = Some(b);
                    }
                }
                Some(Node {
                    k: "slider".into(),
                    binding,
                    min_value: min_v,
                    max_value: max_v,
                    ..Default::default()
                })
            }
            "ProgressView" => {
                let value = arg_node("value").and_then(|v| self.expr(v));
                Some(Node {
                    k: "progress".into(),
                    expr: value,
                    ..Default::default()
                })
            }
            "Spacer" => Some(Node {
                k: "spacer".into(),
                min_length: num(self, "minLength"),
                ..Default::default()
            }),
            "Divider" => Some(Node::new("divider")),
            "Circle" | "Capsule" | "Ellipse" | "Rectangle" | "RoundedRectangle" => {
                let shape = match name {
                    "Circle" => "circle",
                    "Capsule" => "capsule",
                    "Ellipse" => "ellipse",
                    "RoundedRectangle" => "rounded",
                    _ => "rect",
                };
                Some(Node {
                    k: "shape".into(),
                    shape: Some(shape.into()),
                    radius: num(self, "cornerRadius"),
                    ..Default::default()
                })
            }
            "NavigationStack" => {
                if let Some(a) = args.first() {
                    if self.src[a.1.byte_range()].trim_start().starts_with("path:") {
                        self.diag(a.1, "NavigationStack(path:) is not supported");
                    }
                }
                Some(Node {
                    k: "navstack".into(),
                    children: Some(content(self)),
                    ..Default::default()
                })
            }
            "NavigationLink" => {
                let mut dest_name = None;
                let mut dest_args: BTreeMap<String, Expr> = BTreeMap::new();
                let mut label = None;
                if let Some(v) = first_arg {
                    if let Some(s) = self.str_literal(v) {
                        label = Some(Node::text(s));
                    } else if v.kind() == "call_expression" {
                        dest_name = self.callee_name(v);
                        for (k, a) in self.call_args(v) {
                            if let (Some(k), Some(e)) = (k, self.expr(a)) {
                                dest_args.insert(k, e);
                            }
                        }
                    }
                }
                if let Some(l) = lambdas.first() {
                    let nodes = self.lambda_nodes(*l);
                    if nodes.len() == 1 {
                        let body = nodes.into_iter().next().unwrap();
                        if body.k == "custom" {
                            dest_name = body.name.clone();
                            dest_args = body.args.clone().unwrap_or_default();
                        } else {
                            label = Some(body);
                        }
                    }
                }
                let label = label.unwrap_or_else(|| Node::text_plain("Link"));
                Some(Node {
                    k: "navlink".into(),
                    label: Some(Box::new(label)),
                    name: dest_name,
                    args: if dest_args.is_empty() {
                        None
                    } else {
                        Some(dest_args)
                    },
                    ..Default::default()
                })
            }
            "TabView" => {
                let mut tabs: Vec<TabSpec> = Vec::new();
                for mut child in content(self) {
                    let mut found: Option<TabSpec> = None;
                    if let Some(mods) = child.mods.as_mut() {
                        if let Some(pos) = mods.iter().position(|m| m.m == "tabitem") {
                            let m = mods.remove(pos);
                            let mut label = "Tab".to_string();
                            let mut system = None;
                            if let Some(node) = m.node {
                                if let Some(s) = node.value.and_then(|s| s.text()) {
                                    label = s;
                                }
                                system = node.system;
                            }
                            found = Some(TabSpec {
                                label,
                                system,
                                content: Node::default(),
                            });
                        }
                    }
                    match found {
                        Some(mut tab) => {
                            tab.content = child;
                            tabs.push(tab);
                        }
                        None => tabs.push(TabSpec {
                            label: format!("Tab {}", tabs.len() + 1),
                            system: None,
                            content: child,
                        }),
                    }
                }
                Some(Node {
                    k: "tabview".into(),
                    tabs: Some(tabs),
                    ..Default::default()
                })
            }
            "ForEach" => {
                let mut from = None;
                let mut to = None;
                let mut items: Vec<Expr> = Vec::new();
                if let Some(v) = first_arg {
                    if v.kind() == "range_expression" {
                        let raw = &self.src[v.byte_range()];
                        let (a, b) = raw
                            .split_once("..<")
                            .or_else(|| raw.split_once("..."))
                            .unwrap_or(("0", "0"));
                        from = a.trim().parse::<f64>().ok().map(|x| Expr::int(x as i64)).or_else(|| {
                            if a.trim().chars().all(|c| c.is_alphanumeric() || c == '_') {
                                Some(Expr::r(a.trim()))
                            } else {
                                None
                            }
                        });
                        to = b.trim().parse::<f64>().ok().map(|x| Expr::int(x as i64)).or_else(|| {
                            if b.trim().chars().all(|c| c.is_alphanumeric() || c == '_') {
                                Some(Expr::r(b.trim()))
                            } else {
                                None
                            }
                        });
                    } else if v.kind() == "array_literal" || v.kind() == "collection_literal" {
                        let mut c = v.walk();
                        for el in v.named_children(&mut c) {
                            if let Some(e) = self.expr(el) {
                                items.push(e);
                            }
                        }
                    }
                }
                let var = lambdas
                    .first()
                    .and_then(|l| lambda_param(self.src, *l))
                    .unwrap_or_else(|| "item".to_string());
                self.loops.push(var.clone());
                let nodes = self
                    .call_lambdas_node(n)
                    .map(|l| self.lambda_nodes(l))
                    .unwrap_or_default();
                self.loops.pop();
                Some(Node {
                    k: "foreach".into(),
                    from,
                    to,
                    items: if items.is_empty() { None } else { Some(items) },
                    variable: Some(var),
                    children: Some(nodes),
                    ..Default::default()
                })
            }
            other => {
                // user-defined view?
                if self.views.contains_key(other) {
                    let mut map: BTreeMap<String, Expr> = BTreeMap::new();
                    for (k, a) in &args {
                        if let Some(e) = self.expr(*a) {
                            map.insert(k.clone().unwrap_or_else(|| "_".into()), e);
                        }
                    }
                    return Some(Node {
                        k: "custom".into(),
                        name: Some(other.to_string()),
                        args: if map.is_empty() { None } else { Some(map) },
                        ..Default::default()
                    });
                }
                if matches!(
                    other,
                    "AnyView" | "Group" | "EmptyView" | "Color" | "GeometryReader" | "Canvas"
                ) {
                    if other == "Color" {
                        return self.color_expr(n);
                    }
                    if other == "GeometryReader" {
                        self.diag(n, "GeometryReader is not part of the preview subset");
                    }
                    return None;
                }
                if other.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                    self.diag(n, format!("View \"{other}\" is not in the preview subset"));
                }
                None
            }
        }
    }

    fn call_lambdas_node(&self, call: TsNode<'a>) -> Option<TsNode<'a>> {
        let lambdas = self.call_lambdas(call);
        lambdas.last().copied()
    }

    pub fn lambda_nodes(&mut self, lambda: TsNode<'a>) -> Vec<Node> {
        let params = lambda_param_list(self.src, lambda);
        for p in &params {
            self.loops.push(p.clone());
        }
        let mut out = Vec::new();
        let mut c = lambda.walk();
        if let Some(stmts) = named_vec(lambda).into_iter().find(|n| n.kind() == "statements") {
            out = self.statements(stmts);
        }
        for _ in &params {
            self.loops.pop();
        }
        out
    }

    // MARK: actions

    fn actions(&mut self, lambda: TsNode<'a>) -> Vec<Action> {
        let mut out = Vec::new();
        let mut c = lambda.walk();
        let stmts = match named_vec(lambda).into_iter().find(|n| n.kind() == "statements") {
            Some(s) => s,
            None => return out,
        };
        let mut sc = stmts.walk();
        for st in stmts.named_children(&mut sc) {
            match st.kind() {
                "assignment" => {
                    let mut ac = st.walk();
                    let kids: Vec<TsNode> = st.named_children(&mut ac).collect();
                    if kids.len() < 2 {
                        continue;
                    }
                    let raw = &self.src[st.byte_range()];
                    let op = if raw.contains("+=") {
                        "+="
                    } else if raw.contains("-=") {
                        "-="
                    } else if raw.contains("*=") {
                        "*="
                    } else if raw.contains("/=") {
                        "/="
                    } else {
                        "="
                    };
                    let target = kids[0];
                    let target_name = &self.src[target.byte_range()]
                        .trim()
                        .trim_start_matches("self.")
                        .to_string();
                    let value = kids.last().unwrap();
                    let expr = if op == "=" {
                        if let Some(e) = self.expr(*value) {
                            e
                        } else if self.src[value.byte_range()].trim() == "false" {
                            Expr::lit(Value::bool(false))
                        } else if self.src[value.byte_range()].trim() == "true" {
                            Expr::lit(Value::bool(true))
                        } else {
                            self.diag(*value, "Unsupported assignment value");
                            continue;
                        }
                    } else {
                        self.expr(*value).unwrap_or(Expr::int(1))
                    };
                    out.push(Action {
                        k: "set".into(),
                        target: Some(target_name.to_string()),
                        op: Some(op.to_string()),
                        expr: Some(expr),
                        ..Default::default()
                    });
                }
                "call_expression" => {
                    let raw = &self.src[st.byte_range()];
                    if raw.contains("append") {
                        self.diag(st, "Arrays are not part of the preview subset");
                    } else {
                        self.diag(st, format!("Unsupported action: {}", raw.trim()));
                    }
                }
                _ => {}
            }
        }
        out
    }

    // MARK: modifiers

    fn modifier(
        &mut self,
        name: &str,
        args: Vec<(Option<String>, TsNode<'a>)>,
        lambdas: Vec<TsNode<'a>>,
        n: TsNode<'a>,
        base: &mut Node,
    ) -> Vec<Mod> {
        let arg = |l: &str| args.iter().find(|(k, _)| k.as_deref() == Some(l)).map(|(_, v)| *v);
        let first = args.first().map(|(_, v)| *v);
        let num = |v: Option<TsNode<'a>>| v.and_then(|v| self.expr_value(v)).map(|x| x.as_f64());
        let dot = |v: Option<TsNode<'a>>| {
            v.map(|v| {
                self.src[v.byte_range()]
                    .trim()
                    .trim_start_matches('.')
                    .to_string()
            })
        };
        let color = |v: Option<TsNode<'a>>| v.and_then(|v| find_color_path(self.src, v));
        match name {
            "padding" => {
                let mut m = Mod::new("padding");
                if let Some(v) = first {
                    let raw = &self.src[v.byte_range()].trim();
                    if let Some(edge) = raw.strip_prefix('.') {
                        // .padding(.horizontal, 8)
                        let amount = num(args.get(1).map(|(_, v)| *v)).unwrap_or(8.0);
                        let edge = edge.split(',').next().unwrap_or(edge).trim().to_string();
                        m = apply_edge_padding(m, &edge, amount);
                    } else if let Some(v) = num(Some(v)) {
                        m.all = Some(v);
                    }
                } else if let Some(v) = arg("horizontal") {
                    m.h = num(Some(v));
                    m.v = arg("vertical").and_then(|v| num(Some(v)));
                }
                vec![m]
            }
            "frame" => {
                let w = num(arg("width"));
                let h = num(arg("height"));
                let min_w = num(arg("minWidth"));
                let max_w = num(arg("maxWidth"));
                let min_h = num(arg("minHeight"));
                let max_h = num(arg("maxHeight"));
                let align = dot(arg("alignment"));
                let max_w = max_w.map(|v| if v >= 9999.0 { -1.0 } else { v });
                let max_h = max_h.map(|v| if v >= 9999.0 { -1.0 } else { v });
                if w.is_some() || h.is_some() {
                    vec![Mod {
                        m: "fixedframe".into(),
                        w,
                        h2: h,
                        align,
                        ..Default::default()
                    }]
                } else {
                    vec![Mod {
                        m: "frame".into(),
                        min_w,
                        max_w,
                        min_h,
                        max_h,
                        align,
                        ..Default::default()
                    }]
                }
            }
            "background" => {
                if let Some(c) = first.and_then(|v| find_color_path(self.src, v)) {
                    vec![Mod {
                        m: "bg".into(),
                        color: Some(c),
                        ..Default::default()
                    }]
                } else if let Some(l) = lambdas.first() {
                    let nodes = self.lambda_nodes(*l);
                    let node = if nodes.len() == 1 {
                        nodes.into_iter().next().unwrap()
                    } else {
                        Node::vstack(nodes)
                    };
                    vec![Mod {
                        m: "background".into(),
                        node: Some(Box::new(node)),
                        ..Default::default()
                    }]
                } else if let Some(v) = first {
                    let raw = &self.src[v.byte_range()].trim().to_string();
                    if raw.contains("Material") {
                        vec![Mod {
                            m: "bg".into(),
                            color: Some(ColorRef::with_opacity("gray", 0.6)),
                            ..Default::default()
                        }]
                    } else {
                        self.diag(n, format!("Unsupported background: {raw}"));
                        vec![]
                    }
                } else {
                    vec![]
                }
            }
            "foregroundStyle" | "foregroundColor" => match color(first) {
                Some(c) => vec![Mod {
                    m: "fg".into(),
                    color: Some(c),
                    ..Default::default()
                }],
                None => {
                    let raw = first.map(|v| self.src[v.byte_range()].trim()).unwrap_or("");
                    self.diag(n, format!("Unsupported foreground style: {raw}"));
                    vec![]
                }
            },
            "font" => {
                let mut m = Mod {
                    m: "font".into(),
                    ..Default::default()
                };
                if let Some(v) = first {
                    let raw = &self.src[v.byte_range()].trim().to_string();
                    if raw == ".system" || raw.starts_with(".system(") {
                        if let Some(size) = num(arg("size")) {
                            m.size = Some(size);
                        }
                        if let Some(w) = dot(arg("weight")) {
                            m.weight = Some(w);
                        }
                        if let Some(d) = dot(arg("design")) {
                            if d == "monospaced" {
                                m.style = Some("mono".into());
                            }
                        }
                        if m.size.is_none() && m.style.is_none() {
                            m.style = Some("body".into());
                        }
                    } else {
                        m.style = Some(raw.trim_start_matches('.').to_string());
                    }
                }
                vec![m]
            }
            "fontWeight" => vec![Mod {
                m: "weight".into(),
                weight: dot(first),
                ..Default::default()
            }],
            "bold" => vec![Mod::new("bold")],
            "italic" => vec![Mod::new("italic")],
            "cornerRadius" => vec![Mod {
                m: "corner".into(),
                r: num(first),
                ..Default::default()
            }],
            "clipShape" => {
                let raw = first.map(|v| self.src[v.byte_range()].to_string()).unwrap_or_default();
                let shape = if raw.contains("Circle") {
                    "circle"
                } else if raw.contains("Capsule") {
                    "capsule"
                } else if raw.contains("RoundedRectangle") {
                    "rounded"
                } else {
                    "rect"
                };
                let r = parse_named_number(&raw, "cornerRadius");
                vec![Mod {
                    m: "clip".into(),
                    shape: Some(shape.into()),
                    r,
                    ..Default::default()
                }]
            }
            "overlay" => {
                let align = dot(arg("alignment"));
                if let Some(l) = lambdas.first() {
                    let nodes = self.lambda_nodes(*l);
                    let node = if nodes.len() == 1 {
                        nodes.into_iter().next().unwrap()
                    } else {
                        Node::vstack(nodes)
                    };
                    vec![Mod {
                        m: "overlay".into(),
                        node: Some(Box::new(node)),
                        align,
                        ..Default::default()
                    }]
                } else {
                    vec![]
                }
            }
            "opacity" => vec![Mod {
                m: "opacity".into(),
                alpha: num(first),
                ..Default::default()
            }],
            "shadow" => vec![Mod {
                m: "shadow".into(),
                r: num(arg("radius")),
                x: num(arg("x")),
                y: num(arg("y")),
                ..Default::default()
            }],
            "offset" => vec![Mod {
                m: "offset".into(),
                x: num(arg("x")),
                y: num(arg("y")),
                ..Default::default()
            }],
            "scaleEffect" => vec![Mod {
                m: "scale".into(),
                alpha: num(first),
                ..Default::default()
            }],
            "rotationEffect" => {
                let raw = first.map(|v| self.src[v.byte_range()].to_string()).unwrap_or_default();
                let deg = if raw.contains("radians") {
                    parse_named_number(&raw, "radians").map(|r| r.to_degrees())
                } else {
                    parse_named_number(&raw, "degrees")
                };
                vec![Mod {
                    m: "rotate".into(),
                    deg,
                    ..Default::default()
                }]
            }
            "border" => vec![Mod {
                m: "border".into(),
                color: color(first),
                width2: num(arg("width")),
                ..Default::default()
            }],
            "lineLimit" => vec![Mod {
                m: "lineLimit".into(),
                n: num(first).map(|x| x as i64),
                ..Default::default()
            }],
            "tint" => vec![Mod {
                m: "tint".into(),
                color: color(first),
                ..Default::default()
            }],
            "disabled" => vec![Mod {
                m: "disabled".into(),
                flag: Some(true),
                ..Default::default()
            }],
            "ignoresSafeArea" => vec![Mod::new("ignoresSafeArea")],
            "navigationTitle" => {
                let t = first
                    .and_then(|v| self.str_literal(v))
                    .and_then(|s| s.text())
                    .unwrap_or_default();
                vec![Mod {
                    m: "navtitle".into(),
                    style: Some(t),
                    ..Default::default()
                }]
            }
            "tabItem" => {
                let label = lambdas
                    .first()
                    .map(|l| {
                        let nodes = self.lambda_nodes(*l);
                        nodes.into_iter().next().unwrap_or_default()
                    })
                    .unwrap_or_default();
                vec![Mod {
                    m: "tabitem".into(),
                    node: Some(Box::new(label)),
                    ..Default::default()
                }]
            }
            "fill" => {
                if let Some(c) = color(first) {
                    base.color = Some(c);
                }
                vec![]
            }
            // Known, intentionally ignored (documented)
            "listRowSeparator" | "listRowInsets" | "buttonStyle" | "textFieldStyle" | "labelStyle"
            | "resizable" | "aspectRatio" | "scaledToFit" | "scaledToFill" | "shadow_"
            | "multilineTextAlignment" | "textCase" | "textInputAutocapitalization"
            | "autocorrectionDisabled" | "keyboardType" | "submitLabel" | "accentColor"
            | "symbolRenderingMode" | "imageScale" | "menuStyle" | "pickerStyle"
            | "listStyle" | "toolbar" | "task" | "onAppear" | "onTapGesture" | "animation"
            | "transition" | "allowsHitTesting" | "help" | "accessibilityLabel" => vec![],
            other => {
                self.diag(
                    n,
                    format!("Modifier .{other} is not part of the preview subset"),
                );
                vec![]
            }
        }
    }
}

fn apply_edge_padding(mut m: Mod, edge: &str, amount: f64) -> Mod {
    match edge {
        "horizontal" => m.h = Some(amount),
        "vertical" => m.v = Some(amount),
        "top" => m.top = Some(amount),
        "bottom" => m.bottom = Some(amount),
        "leading" => m.leading = Some(amount),
        "trailing" => m.trailing = Some(amount),
        "all" => m.all = Some(amount),
        _ => m.all = Some(amount),
    }
    m
}

fn parse_range(src: &str, n: TsNode) -> Option<(f64, f64)> {
    let raw = &src[n.byte_range()];
    let (a, b) = raw
        .split_once("..<")
        .or_else(|| raw.split_once("..."))?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn parse_named_number(raw: &str, label: &str) -> Option<f64> {
    let idx = raw.find(label)?;
    let rest = &raw[idx + label.len()..];
    let start = rest.find(|c: char| c.is_ascii_digit() || c == '-')?;
    let tail = &rest[start..];
    let end = tail
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(tail.len());
    tail[..end].parse().ok()
}

/// Recognise `.blue`, `.gray.opacity(0.15)`, `.secondary`, `Color.red`.
pub fn find_color_path(src: &str, n: TsNode) -> Option<ColorRef> {
    let raw = src[n.byte_range()].trim();
    let cleaned = raw.trim_start_matches('.');
    let cleaned = cleaned.strip_prefix("Color.").unwrap_or(cleaned);
    let base: String = cleaned
        .chars()
        .take_while(|c| c.is_alphanumeric())
        .collect();
    if base.is_empty() {
        return None;
    }
    let known = [
        "primary",
        "secondary",
        "blue",
        "red",
        "pink",
        "purple",
        "indigo",
        "teal",
        "cyan",
        "mint",
        "green",
        "yellow",
        "orange",
        "brown",
        "gray",
        "grey",
        "black",
        "white",
        "clear",
        "accent",
        "background",
    ];
    if !known.contains(&base.to_lowercase().as_str()) {
        return None;
    }
    let mut color = ColorRef::new(&base.to_lowercase());
    if let Some(idx) = cleaned.find("opacity(") {
        let rest = &cleaned[idx + 8..];
        let end = rest.find(')').unwrap_or(rest.len());
        if let Ok(v) = rest[..end].trim().parse::<f64>() {
            color.opacity = OrderedF64(v);
        }
    }
    Some(color)
}

fn lambda_param(src: &str, lambda: TsNode) -> Option<String> {
    let mut c = lambda.walk();
    let ty = lambda
        .named_children(&mut c)
        .find(|n| n.kind() == "lambda_function_type")?;
    let mut tc = ty.walk();
    let params = named_vec(ty).into_iter().find(|n| n.kind() == "lambda_function_type_parameters")?;
    let mut pc = params.walk();
    let first = first_named(params)?;
    let mut fc = first.walk();
    let id = first_named(first)?;
    Some(src[id.byte_range()].to_string())
}

fn lambda_param_list(src: &str, lambda: TsNode) -> Vec<String> {
    let mut out = Vec::new();
    let mut c = lambda.walk();
    if let Some(ty) = named_vec(lambda)
        .into_iter()
        .find(|n| n.kind() == "lambda_function_type")
    {
        if let Some(params) = named_vec(ty)
            .into_iter()
            .find(|n| n.kind() == "lambda_function_type_parameters")
        {
            let mut pc = params.walk();
            for p in params.named_children(&mut pc) {
                let mut ppc = p.walk();
                if let Some(id) = first_named(p) {
                    out.push(src[id.byte_range()].to_string());
                }
            }
        }
    }
    out
}

fn find_node_at(root: TsNode, start: usize, end: usize) -> Option<TsNode> {
    if root.start_byte() == start && root.end_byte() == end {
        return Some(root);
    }
    if root.start_byte() > start || root.end_byte() < end {
        return None;
    }
    let mut c = root.walk();
    for ch in root.named_children(&mut c) {
        if ch.start_byte() <= start && ch.end_byte() >= end {
            if let Some(n) = find_node_at(ch, start, end) {
                return Some(n);
            }
        }
    }
    None
}
