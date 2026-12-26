//! Translation tests: real Swift in, documented IR out.

use swiftstudio::ir::Node;
use swiftstudio::swift::SwiftDoc;

fn translate(src: &str, entry: Option<&str>) -> swiftstudio::swift::TranslateResult {
    let mut doc = SwiftDoc::new();
    doc.parse(src);
    doc.program(src, entry)
}

fn count_nodes(n: &Node) -> usize {
    let mut total = 1;
    for c in n.children.iter().flatten() {
        total += count_nodes(c);
    }
    if let Some(l) = &n.label {
        total += count_nodes(l);
    }
    total
}

#[test]
fn simple_text_view() {
    let src = r#"
struct Hello: View {
    var body: some View {
        Text("Hi")
    }
}
"#;
    let r = translate(src, None);
    assert_eq!(r.root_name.as_deref(), Some("Hello"));
    assert_eq!(r.program.root.k, "text");
}

#[test]
fn demo_project_translates() {
    let src = std::fs::read_to_string("samples/DemoApp/Sources/DemoApp/ContentView.swift").unwrap();
    let r = translate(&src, None);
    eprintln!("root = {} ({:?})", r.program.root.k, r.root_name);
    eprintln!("views = {:?}", r.program.views.keys().collect::<Vec<_>>());
    eprintln!("diagnostics = {}", r.diagnostics.len());
    for d in &r.diagnostics {
        eprintln!("  {}:{} {}", d.line, d.column, d.message);
    }
    assert_eq!(r.root_name.as_deref(), Some("ContentView"));
    assert_ne!(r.program.root.k, "empty");
    assert!(count_nodes(&r.program.root) > 20, "tree too small: {}", count_nodes(&r.program.root));
}
