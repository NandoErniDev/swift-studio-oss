// Dev tool: print the tree-sitter Swift syntax tree for a file.
// Build: cargo run --bin ts_dump -- <file>
use tree_sitter::{Parser, Node};

fn walk(node: Node, src: &[u8], depth: usize, out: &mut String) {
    let text = node.utf8_text(src).unwrap_or("");
    let preview: String = text.chars().take(40).collect::<String>().replace('\n', "\\n");
    out.push_str(&format!(
        "{}{} [{}-{}] {:?}\n",
        "  ".repeat(depth),
        node.kind(),
        node.start_position().row,
        node.end_position().row,
        preview
    ));
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(child, src, depth + 1, out);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: ts_dump <file.swift>");
    let src = std::fs::read(path).expect("read file");
    let mut parser = Parser::new();
    let lang = tree_sitter_swift::LANGUAGE.into();
    parser.set_language(&lang).expect("language");
    let tree = parser.parse(&src, None).expect("parse");
    let mut out = String::new();
    walk(tree.root_node(), &src, 0, &mut out);
    print!("{}", out);
    println!("has_error: {}", tree.root_node().has_error());
}
