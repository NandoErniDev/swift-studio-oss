//! SourceKit-LSP client: JSON-RPC over the server's stdin/stdout.
//!
//! Requests are fire-and-forget from the UI thread; answers arrive as events on
//! a channel. Reads run on their own thread so typing never waits on the
//! language server.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_channel::{Receiver, Sender};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct LspDiagnostic {
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub message: String,
    pub severity: u8,
}

#[derive(Debug, Clone)]
pub struct Completion {
    pub label: String,
    pub detail: String,
    pub insert: String,
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub line: usize,
}

#[derive(Debug)]
#[allow(dead_code)]
pub enum LspEvent {
    Ready,
    Diagnostics { uri: String, items: Vec<LspDiagnostic> },
    Response { id: u64, result: Value },
    Failed(String),
    Exited,
}

pub struct LspClient {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
    next_id: AtomicU64,
    pub events: Receiver<LspEvent>,
}

impl Drop for LspClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn uri_for(path: &Path) -> String {
    let mut text = String::from("file://");
    for c in path.to_string_lossy().chars() {
        match c {
            ' ' => text.push_str("%20"),
            '#' => text.push_str("%23"),
            '?' => text.push_str("%3F"),
            other => text.push(other),
        }
    }
    text
}

fn find_server() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("SWIFTSTUDIO_SOURCEKIT") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    for candidate in [
        "/usr/bin/sourcekit-lsp",
        "/Applications/Xcode.app/Contents/Developer/usr/bin/sourcekit-lsp",
        "/Library/Developer/CommandLineTools/usr/bin/sourcekit-lsp",
    ] {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(output) = Command::new("xcrun")
        .args(["--find", "sourcekit-lsp"])
        .output()
    {
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(PathBuf::from(path));
            }
        }
    }
    None
}

impl LspClient {
    pub fn start(root: &Path) -> Option<Self> {
        let server = find_server()?;
        let mut command = Command::new(server);
        command
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // The command line tools ship no SwiftUIMacros plugin, so `@State` would
        // look broken. Prefer Xcode's toolchain when the caller did not choose one.
        if std::env::var_os("DEVELOPER_DIR").is_none() {
            let xcode = "/Applications/Xcode.app/Contents/Developer";
            if std::path::Path::new(xcode).is_dir() {
                command.env("DEVELOPER_DIR", xcode);
            }
        }
        let mut child = command.spawn().ok()?;
        let stdin = child.stdin.take()?;
        let stdout = child.stdout.take()?;
        let (event_tx, event_rx) = async_channel::unbounded();
        let stdin = Arc::new(Mutex::new(stdin));

        let writer = stdin.clone();

        let sender = event_tx.clone();
        std::thread::Builder::new()
            .name("lsp-reader".into())
            .spawn(move || read_loop(stdout, sender))
            .ok()?;

        let client = Self {
            child,
            stdin,
            next_id: AtomicU64::new(1),
            events: event_rx,
        };

        // Initialize handshake.
        let id = client.request(
            "initialize",
            json!({
                "processId": std::process::id(),
                "rootUri": uri_for(root),
                "capabilities": {
                    "textDocument": {
                        "completion": { "completionItem": { "snippetSupport": false } },
                        "hover": { "contentFormat": ["markdown", "plaintext"] },
                        "definition": {},
                        "documentSymbol": {},
                        "publishDiagnostics": {}
                    }
                },
                "initializationOptions": {}
            }),
        );
        // The first response without a pending request is the initialize answer.
        let _ = (id, writer);
        Some(client)
    }

    fn write_message(&self, message: &Value) {
        let body = message.to_string();
        let mut locked = match self.stdin.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        let _ = write!(locked, "Content-Length: {}\r\n\r\n{}", body.len(), body);
        let _ = locked.flush();
    }

    pub fn request(&self, method: &str, params: Value) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        }));
        id
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }));
    }

    pub fn did_open(&self, path: &Path, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": uri_for(path),
                    "languageId": "swift",
                    "version": 1,
                    "text": text
                }
            }),
        );
    }

    pub fn did_change(&self, path: &Path, text: &str, version: i32) {
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri_for(path), "version": version },
                "contentChanges": [{ "text": text }]
            }),
        );
    }

    pub fn did_save(&self, path: &Path, text: &str) {
        self.notify(
            "textDocument/didSave",
            json!({ "textDocument": { "uri": uri_for(path) }, "text": text }),
        );
    }

    fn position_params(&self, path: &Path, line: usize, character: usize) -> Value {
        json!({
            "textDocument": { "uri": uri_for(path) },
            "position": { "line": line, "character": character }
        })
    }

    pub fn completion(&self, path: &Path, line: usize, character: usize) -> u64 {
        let params = self.position_params(path, line, character);
        self.request("textDocument/completion", params)
    }

    pub fn hover(&self, path: &Path, line: usize, character: usize) -> u64 {
        let params = self.position_params(path, line, character);
        self.request("textDocument/hover", params)
    }

    pub fn definition(&self, path: &Path, line: usize, character: usize) -> u64 {
        let params = self.position_params(path, line, character);
        self.request("textDocument/definition", params)
    }

    pub fn symbols(&self, path: &Path) -> u64 {
        self.request(
            "textDocument/documentSymbol",
            json!({ "textDocument": { "uri": uri_for(path) } }),
        )
    }

    pub fn after_initialize(&self) {
        self.notify("initialized", json!({}));
    }
}

fn read_loop(stdout: impl Read, sender: Sender<LspEvent>) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut header = String::new();
        let mut length: Option<usize> = None;
        loop {
            header.clear();
            if reader.read_line(&mut header).is_err() {
                let _ = sender.send_blocking(LspEvent::Exited);
                return;
            }
            if header.trim().is_empty() {
                break;
            }
            if let Some(value) = header
                .to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|v| v.trim().to_string())
            {
                length = value.parse().ok();
            }
        }
        let Some(length) = length else {
            let _ = sender.send_blocking(LspEvent::Exited);
            return;
        };
        let mut buffer = vec![0u8; length];
        if reader.read_exact(&mut buffer).is_err() {
            let _ = sender.send_blocking(LspEvent::Exited);
            return;
        }
        let Ok(message) = serde_json::from_slice::<Value>(&buffer) else { continue };

        if let Some(id) = message.get("id").and_then(|v| v.as_u64()) {
            if let Some(result) = message.get("result") {
                let _ = sender.send_blocking(LspEvent::Response { id, result: result.clone() });
            }
            continue;
        }
        let method = message.get("method").and_then(|v| v.as_str()).unwrap_or("");
        match method {
            "textDocument/publishDiagnostics" => {
                let params = message.get("params").cloned().unwrap_or(Value::Null);
                let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let mut items = Vec::new();
                if let Some(list) = params.get("diagnostics").and_then(|v| v.as_array()) {
                    for item in list {
                        let line = item
                            .pointer("/range/start/line")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize;
                        let start = item
                            .pointer("/range/start/character")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize;
                        let end = item
                            .pointer("/range/end/character")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(start as u64 + 1) as usize;
                        items.push(LspDiagnostic {
                            line,
                            start,
                            end: end.max(start + 1),
                            message: item
                                .get("message")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                            severity: item.get("severity").and_then(|v| v.as_u64()).unwrap_or(1) as u8,
                        });
                    }
                }
                let _ = sender.send_blocking(LspEvent::Diagnostics { uri, items });
            }
            "window/logMessage" | "window/showMessage" => {
                if let Some(text) = message.pointer("/params/message").and_then(|v| v.as_str()) {
                    eprintln!("[lsp] {text}");
                }
            }
            "$/progress" => {}
            _ => {}
        }
    }
}

pub fn completions_from(result: &Value) -> Vec<Completion> {
    let items = result
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .or_else(|| result.as_array().cloned())
        .unwrap_or_default();
    items
        .into_iter()
        .take(60)
        .map(|item| {
            let label = item.get("label").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let detail = item
                .get("detail")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let insert = item
                .get("insertText")
                .and_then(|v| v.as_str())
                .or_else(|| item.get("label").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string();
            Completion { label, detail, insert }
        })
        .filter(|c| !c.label.is_empty())
        .collect()
}

pub fn hover_text(result: &Value) -> Option<String> {
    let contents = result.get("contents")?;
    if let Some(value) = contents.get("value").and_then(|v| v.as_str()) {
        return Some(value.to_string());
    }
    if let Some(value) = contents.as_str() {
        return Some(value.to_string());
    }
    if let Some(array) = contents.as_array() {
        let joined = array
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.is_empty() {
            return Some(joined);
        }
    }
    None
}

pub fn definition_target(result: &Value) -> Option<(String, usize, usize)> {
    let first = if let Some(array) = result.as_array() {
        array.first().cloned()?
    } else {
        result.clone()
    };
    let uri = first.get("uri")?.as_str()?.to_string();
    let line = first.pointer("/range/start/line")?.as_u64()? as usize;
    let character = first
        .pointer("/range/start/character")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    Some((uri, line, character))
}

pub fn symbols_from(result: &Value) -> Vec<Symbol> {
    let mut out = Vec::new();
    let Some(array) = result.as_array() else { return out };
    for item in array {
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let line = item
            .pointer("/selectionRange/start/line")
            .or_else(|| item.pointer("/range/start/line"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        if !name.is_empty() {
            out.push(Symbol { name, line });
        }
        if let Some(children) = item.get("children").and_then(|v| v.as_array()) {
            for child in children.iter().take(40) {
                if let Some(name) = child.get("name").and_then(|v| v.as_str()) {
                    let line = child
                        .pointer("/selectionRange/start/line")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                    out.push(Symbol {
                        name: format!("  {name}"),
                        line,
                    });
                }
            }
        }
    }
    out.truncate(80);
    out
}

pub fn path_from_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let decoded = rest.replace("%20", " ").replace("%23", "#").replace("%3F", "?");
    Some(PathBuf::from(decoded))
}

#[allow(dead_code)]
fn unused(_: HashMap<u64, Value>) {}
