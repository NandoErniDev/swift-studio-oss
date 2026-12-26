// Dev tool: translate a .swift file to preview IR JSON (and optionally render a PNG).
use std::io::Read;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: ssir <file.swift> [--out out.json] [--entry Name]");
    let mut src = String::new();
    std::fs::File::open(path).expect("open").read_to_string(&mut src).expect("read");
    let mut doc = swiftstudio::swift::SwiftDoc::new();
    let t0 = std::time::Instant::now();
    doc.parse(&src);
    let parse_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let entry = args.iter().position(|a| a == "--entry").and_then(|i| args.get(i + 1)).map(|s| s.as_str());
    let t1 = std::time::Instant::now();
    let res = doc.program(&src, entry);
    let ir_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let json = serde_json::to_string_pretty(&res.program).expect("json");
    if let Some(i) = args.iter().position(|a| a == "--out") {
        std::fs::write(&args[i + 1], &json).expect("write");
    } else {
        println!("{}", json);
    }
    eprintln!(
        "parse {parse_ms:.2}ms  ir {ir_ms:.2}ms  diagnostics {}  root {:?}  bytes {}",
        res.diagnostics.len(),
        res.root_name,
        src.len()
    );
    for d in &res.diagnostics {
        eprintln!("  line {}:{} {} - {}", d.line, d.column, d.severity, d.message);
    }
}
