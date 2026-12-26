//! Preview IR: the documented subset of SwiftUI that the preview host renders.
//! Serialised as JSON and sent to the Swift host, which rebuilds real SwiftUI views.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t")]
pub enum Value {
    #[serde(rename = "int")]
    Int { i: i64 },
    #[serde(rename = "double")]
    Double { d: f64 },
    #[serde(rename = "string")]
    String { s: String },
    #[serde(rename = "bool")]
    Bool { b: bool },
    #[serde(rename = "null")]
    Null,
}

impl Value {
    pub fn int(i: i64) -> Self {
        Value::Int { i }
    }
    pub fn double(d: f64) -> Self {
        if d == d.trunc() && d.abs() < 1e15 {
            Value::Int { i: d as i64 }
        } else {
            Value::Double { d }
        }
    }
    pub fn string(s: impl Into<String>) -> Self {
        Value::String { s: s.into() }
    }
    pub fn bool(b: bool) -> Self {
        Value::Bool { b }
    }
    pub fn as_f64(&self) -> f64 {
        match self {
            Value::Int { i } => *i as f64,
            Value::Double { d } => *d,
            Value::String { s } => s.parse().unwrap_or(0.0),
            Value::Bool { b } => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Value::Null => 0.0,
        }
    }
    pub fn as_i64(&self) -> i64 {
        self.as_f64() as i64
    }
    pub fn as_bool(&self) -> bool {
        match self {
            Value::Bool { b } => *b,
            Value::Int { i } => *i != 0,
            Value::Double { d } => *d != 0.0,
            Value::String { s } => !s.is_empty(),
            Value::Null => false,
        }
    }
    pub fn display(&self) -> String {
        match self {
            Value::Int { i } => i.to_string(),
            Value::Double { d } => {
                if *d == d.trunc() && d.abs() < 1e15 {
                    format!("{}", *d as i64)
                } else {
                    format!("{}", d)
                }
            }
            Value::String { s } => s.clone(),
            Value::Bool { b } => b.to_string(),
            Value::Null => String::new(),
        }
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Int { .. } => "Int",
            Value::Double { .. } => "Double",
            Value::String { .. } => "String",
            Value::Bool { .. } => "Bool",
            Value::Null => "Any",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "k")]
pub enum Expr {
    #[serde(rename = "lit")]
    Lit { v: Value },
    #[serde(rename = "ref")]
    Ref { name: String },
    #[serde(rename = "member")]
    Member { name: String },
    #[serde(rename = "str")]
    Str { v: Str },
    #[serde(rename = "tern", rename_all = "camelCase")]
    Tern { c: Box<Cond>, a: Box<Expr>, b: Box<Expr> },
    #[serde(rename = "not")]
    Not { e: Box<Expr> },
    #[serde(rename = "neg")]
    Neg { e: Box<Expr> },
    #[serde(rename = "bin")]
    Bin {
        op: String,
        l: Box<Expr>,
        r: Box<Expr>,
    },
    #[serde(rename = "call")]
    Call { f: String, args: Vec<Expr> },
}

impl Expr {
    pub fn lit(v: Value) -> Self {
        Expr::Lit { v }
    }
    pub fn r(name: impl Into<String>) -> Self {
        Expr::Ref { name: name.into() }
    }
    pub fn int(i: i64) -> Self {
        Expr::Lit { v: Value::Int { i } }
    }
    pub fn s(s: impl Into<String>) -> Self {
        Expr::Str { v: Str::plain(s) }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Str {
    pub parts: Vec<StrPart>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum StrPart {
    Lit(String),
    E(Expr),
}

impl Str {
    pub fn plain(s: impl Into<String>) -> Self {
        Str {
            parts: vec![StrPart::Lit(s.into())],
        }
    }
    pub fn is_plain(&self) -> bool {
        self.parts.len() == 1 && matches!(self.parts[0], StrPart::Lit(_))
    }
    pub fn text(&self) -> Option<String> {
        match self.parts.as_slice() {
            [StrPart::Lit(s)] => Some(s.clone()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "k")]
pub enum Cond {
    #[serde(rename = "true")]
    True,
    #[serde(rename = "false")]
    False,
    #[serde(rename = "ref")]
    Ref { name: String },
    #[serde(rename = "not")]
    Not { e: Box<Cond> },
    #[serde(rename = "and")]
    And { items: Vec<Cond> },
    #[serde(rename = "or")]
    Or { items: Vec<Cond> },
    #[serde(rename = "cmp")]
    Cmp { op: String, l: Expr, r: Expr },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct ColorRef {
    pub name: String,
    #[serde(default = "one")]
    pub opacity: OrderedF64,
}

fn one() -> OrderedF64 {
    OrderedF64(1.0)
}

/// f64 wrapper that is Eq + Hash so ColorRef can be used in maps.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OrderedF64(pub f64);

impl Default for OrderedF64 {
    fn default() -> Self {
        OrderedF64(1.0)
    }
}
impl PartialEq for OrderedF64 {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}
impl Eq for OrderedF64 {}
impl std::hash::Hash for OrderedF64 {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state)
    }
}

impl ColorRef {
    pub fn new(name: &str) -> Self {
        ColorRef {
            name: name.to_string(),
            opacity: OrderedF64(1.0),
        }
    }
    pub fn with_opacity(name: &str, o: f64) -> Self {
        ColorRef {
            name: name.to_string(),
            opacity: OrderedF64(o),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mod {
    pub m: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub all: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub h: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leading: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trailing: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(rename = "height", skip_serializing_if = "Option::is_none")]
    pub h2: Option<f64>,
    #[serde(rename = "maxW", skip_serializing_if = "Option::is_none")]
    pub max_w: Option<f64>,
    #[serde(rename = "maxH", skip_serializing_if = "Option::is_none")]
    pub max_h: Option<f64>,
    #[serde(rename = "minW", skip_serializing_if = "Option::is_none")]
    pub min_w: Option<f64>,
    #[serde(rename = "minH", skip_serializing_if = "Option::is_none")]
    pub min_h: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<Box<Node>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width2: Option<f64>,
}

impl Mod {
    pub fn new(name: &str) -> Self {
        Mod {
            m: name.to_string(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Action {
    pub k: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub op: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expr: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<std::collections::BTreeMap<String, Expr>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Node {
    pub k: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<Node>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mods: Option<Vec<Mod>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<Box<Node>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<Vec<Action>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binding: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    #[serde(rename = "imageName", skip_serializing_if = "Option::is_none")]
    pub image_name: Option<String>,
    #[serde(rename = "minLength", skip_serializing_if = "Option::is_none")]
    pub min_length: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<std::collections::BTreeMap<String, Expr>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cond: Option<Cond>,
    #[serde(rename = "then", skip_serializing_if = "Option::is_none")]
    pub then: Option<Vec<Node>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub otherwise: Option<Vec<Node>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variable: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<Expr>>,
    #[serde(rename = "minValue", skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    #[serde(rename = "maxValue", skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expr: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<TabSpec>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<Str>,
    #[serde(rename = "showsIndicator", skip_serializing_if = "Option::is_none")]
    pub shows_indicator: Option<bool>,
}

impl Node {
    pub fn new(k: &str) -> Self {
        Node {
            k: k.to_string(),
            ..Default::default()
        }
    }
    pub fn child(mut self, n: Node) -> Self {
        self.children.get_or_insert_with(Vec::new).push(n);
        self
    }
    pub fn children(mut self, list: Vec<Node>) -> Self {
        let slot = self.children.get_or_insert_with(Vec::new);
        slot.extend(list);
        self
    }
    pub fn spacing(mut self, s: f64) -> Self {
        self.spacing = Some(s);
        self
    }
    pub fn align(mut self, a: &str) -> Self {
        self.align = Some(a.to_string());
        self
    }
    pub fn with_mod(mut self, m: Mod) -> Self {
        self.mods.get_or_insert_with(Vec::new).push(m);
        self
    }
    pub fn with_mods(mut self, list: Vec<Mod>) -> Self {
        let slot = self.mods.get_or_insert_with(Vec::new);
        slot.extend(list);
        self
    }
    pub fn text(s: Str) -> Self {
        Node {
            k: "text".into(),
            value: Some(s),
            ..Default::default()
        }
    }
    pub fn text_plain(s: impl Into<String>) -> Self {
        Node::text(Str::plain(s))
    }
    pub fn vstack(items: Vec<Node>) -> Self {
        Node::new("vstack").children(items)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabSpec {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    pub content: Node,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateVar {
    pub name: String,
    pub kind: String,
    pub initial: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamSpec {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewDef {
    pub name: String,
    pub params: Vec<ParamSpec>,
    pub body: Node,
    pub state: Vec<StateVar>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub line: u32,
    pub column: u32,
    #[serde(rename = "endLine", skip_serializing_if = "Option::is_none")]
    pub end_line: Option<u32>,
    #[serde(rename = "endColumn", skip_serializing_if = "Option::is_none")]
    pub end_column: Option<u32>,
    pub message: String,
    pub severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Program {
    pub version: u32,
    pub root: Node,
    pub views: std::collections::BTreeMap<String, ViewDef>,
    pub state: Vec<StateVar>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<Vec<Diagnostic>>,
}

impl Default for Program {
    fn default() -> Self {
        Program {
            version: 1,
            root: Node::new("empty"),
            views: Default::default(),
            state: Vec::new(),
            theme: None,
            diagnostics: None,
        }
    }
}
