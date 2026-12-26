//! The folder the user works in: settings (last folder, recent folders) and a
//! small tree of its `.swift` files.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Written to `~/Library/Application Support/SwiftStudio/settings.json`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Settings {
    pub folder: Option<PathBuf>,
    pub recent: Vec<PathBuf>,
}

impl Settings {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Library/Application Support/SwiftStudio/settings.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    /// Put `folder` first in the recent list, drop duplicates, keep eight.
    pub fn remember(&mut self, folder: &Path) {
        self.folder = Some(folder.to_path_buf());
        self.recent.retain(|path| path != folder);
        self.recent.insert(0, folder.to_path_buf());
        self.recent.truncate(8);
        self.save();
    }
}

/// One row of the file tree.
#[derive(Clone, Debug)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub expanded: bool,
}

/// A folder with its `.swift` files, flattened to rows for drawing.
#[derive(Clone, Debug)]
pub struct Tree {
    pub root: PathBuf,
    expanded: HashSet<PathBuf>,
}

impl Tree {
    pub fn new(root: PathBuf) -> Self {
        let mut expanded = HashSet::new();
        // Open the first level so a new folder is not a single closed row.
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && !is_skipped(&path) {
                    expanded.insert(path);
                }
            }
        }
        Self { root, expanded }
    }

    /// Open every folder between the root and `path`.
    pub fn expand_to(&mut self, path: &Path) {
        let mut current = path.parent();
        while let Some(dir) = current {
            if dir == self.root || !dir.starts_with(&self.root) {
                break;
            }
            self.expanded.insert(dir.to_path_buf());
            current = dir.parent();
        }
    }

    pub fn toggle(&mut self, path: &Path) {
        if self.expanded.contains(path) {
            self.expanded.remove(path);
        } else {
            self.expanded.insert(path.to_path_buf());
        }
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        self.walk(&self.root, 0, &mut rows);
        rows
    }

    fn walk(&self, dir: &Path, depth: usize, rows: &mut Vec<Row>) {
        if depth > 6 || rows.len() > 900 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut dirs: Vec<PathBuf> = Vec::new();
        let mut files: Vec<PathBuf> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                if !is_skipped(&path) {
                    dirs.push(path);
                }
            } else if path.extension().and_then(|e| e.to_str()) == Some("swift") {
                files.push(path);
            }
        }
        dirs.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        for path in dirs {
            let expanded = self.expanded.contains(&path);
            rows.push(Row {
                name: path.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_string(),
                path: path.clone(),
                depth,
                is_dir: true,
                expanded,
            });
            if expanded {
                self.walk(&path, depth + 1, rows);
            }
        }
        for path in files {
            rows.push(Row {
                name: path.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_string(),
                path,
                depth,
                is_dir: false,
                expanded: false,
            });
        }
    }
}

/// One search hit: line number (0 based) and the line text, trimmed.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub line: usize,
    pub column: usize,
    pub text: String,
}

/// All hits in one file, in file order.
#[derive(Clone, Debug, PartialEq)]
pub struct FileHits {
    pub path: PathBuf,
    pub hits: Vec<Hit>,
}

/// Search every `.swift` file in `root` for `query`, case-insensitive.
/// Stops at 400 hits and 20 hits per file so the list stays readable.
pub fn search_folder(root: &Path, query: &str) -> Vec<FileHits> {
    let needle = query.to_lowercase();
    if needle.trim().is_empty() {
        return Vec::new();
    }
    let mut files = Vec::new();
    collect(root, 0, &mut files);
    files.sort();
    let mut groups = Vec::new();
    let mut total = 0usize;
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let mut hits = Vec::new();
        for (line, raw) in text.lines().enumerate() {
            let lower = raw.to_lowercase();
            let mut from = 0;
            while let Some(found) = lower[from..].find(&needle) {
                let column = from + found;
                hits.push(Hit {
                    line,
                    column: raw[..column].chars().count(),
                    text: raw.trim().chars().take(120).collect(),
                });
                total += 1;
                from = column + needle.len().max(1);
                if hits.len() >= 20 || total >= 400 {
                    break;
                }
            }
            if hits.len() >= 20 || total >= 400 {
                break;
            }
        }
        if !hits.is_empty() {
            groups.push(FileHits { path, hits });
        }
        if total >= 400 {
            break;
        }
    }
    groups
}

fn collect(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 6 || out.len() > 900 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !is_skipped(&path) {
                collect(&path, depth + 1, out);
            }
        } else if path.extension().and_then(|e| e.to_str()) == Some("swift") {
            out.push(path);
        }
    }
}

/// How much project source the preview reads. A larger project keeps working,
/// but only the first files are drawn.
pub const PREVIEW_LIMIT: usize = 600_000;
/// Most files the preview reads, even when they are small.
pub const PREVIEW_FILE_LIMIT: usize = 300;

/// All Swift sources of a project, joined for one parse.
pub struct ProjectSource {
    pub text: String,
    /// File and the line range it occupies in `text` (marker line included).
    pub spans: Vec<(PathBuf, usize, usize)>,
    pub bytes: usize,
    /// Lines that did not fit into the limit. The file itself is cut at a line
    /// boundary, so the files after it still reach the preview.
    pub missing_lines: usize,
    pub truncated: bool,
}

/// Join every `.swift` file into one source, with a comment that marks where
/// each file starts. The active file uses the buffer text, so unsaved edits
/// show up. The file with the app entry view comes first, so a project without
/// `ContentView` still has an entry.
pub fn preview_project(root: &Path, active: Option<&Path>, active_text: &str) -> ProjectSource {
    let mut files = Vec::new();
    collect(root, 0, &mut files);
    files.sort();
    files.dedup();
    if let Some(entry) = app_root_view(root) {
        files.retain(|path| path != &entry);
        files.insert(0, entry);
    }

    let mut text = String::new();
    let mut spans = Vec::new();
    let mut bytes = 0usize;
    let mut truncated = false;
    let mut missing_lines = 0usize;
    let mut line = 1usize;
    // Keep room for the files that come after: one generated file must not
    // use the whole budget and hide the views next to it.
    let count = files.len().min(PREVIEW_FILE_LIMIT);
    for (index, path) in files.iter().take(PREVIEW_FILE_LIMIT).enumerate() {
        let mut source = if Some(path.as_path()) == active {
            active_text.to_string()
        } else {
            match std::fs::read_to_string(path) {
                Ok(text) => text,
                Err(_) => continue,
            }
        };
        if source.trim().is_empty() {
            continue;
        }
        let reserve = ((count - index - 1) * 4096).min(PREVIEW_LIMIT / 2);
        let budget = PREVIEW_LIMIT.saturating_sub(reserve);
        if bytes + source.len() > budget {
            // Cut at a line boundary instead of dropping the file: the start of
            // a large file often holds the types the other files use, and the
            // files after it must still reach the preview.
            truncated = true;
            let room = budget.saturating_sub(bytes);
            let mut cut = room.min(source.len());
            while cut > 0 && !source.is_char_boundary(cut) {
                cut -= 1;
            }
            let end = source[..cut].rfind('\n').map(|at| at + 1).unwrap_or(0);
            let total_lines = source.lines().count();
            let kept_lines = source[..end].lines().count();
            missing_lines += total_lines.saturating_sub(kept_lines);
            source.truncate(end);
            if source.trim().is_empty() {
                continue;
            }
        }
        bytes += source.len();
        let relative = path.strip_prefix(root).unwrap_or(path).display();
        text.push_str(&format!("// Datei: {relative}\n"));
        let first = line;
        line += 1;
        let mut source = source;
        if !source.ends_with('\n') {
            source.push('\n');
        }
        let lines = source.matches('\n').count();
        line += lines;
        text.push_str(&source);
        spans.push((path.clone(), first, first + lines));
    }
    ProjectSource { text, spans, bytes, missing_lines, truncated }
}

/// The file the app starts with: it defines a `: App` type (with or without
/// `@main`), and its `WindowGroup` names the root view. Returns the file that
/// defines that root view, so the preview can render a plain `View` file.
pub fn app_root_view(root: &Path) -> Option<PathBuf> {
    let mut files = Vec::new();
    collect(root, 0, &mut files);
    files.sort();
    let mut view_name: Option<String> = None;
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        if !(text.contains(": App") || text.contains(":App")) {
            continue;
        }
        view_name = window_view(&text);
        if view_name.is_some() {
            break;
        }
    }
    let name = view_name.or_else(|| {
        // No WindowGroup: the app file may still hold the only view.
        files.iter().find_map(|path| {
            let text = std::fs::read_to_string(path).ok()?;
            if text.contains(": App") || text.contains(":App") {
                Some(first_view_name(&text))
            } else {
                None
            }
        })
    })?;
    files.into_iter().find(|path| {
        std::fs::read_to_string(path)
            .map(|text| defines_view(&text, &name) || defines_view(&text, &first_view_name(&text)))
            .unwrap_or(false)
    })
}

/// The identifier inside a `WindowGroup { … }` block.
fn window_view(text: &str) -> Option<String> {
    let start = text.find("WindowGroup")? + "WindowGroup".len();
    let rest = &text[start..];
    let open = rest.find('{')? + 1;
    let body = &rest[open..];
    identifier(body)
}

fn identifier(body: &str) -> Option<String> {
    let mut name = String::new();
    for ch in body.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            name.push(ch);
        } else if name.is_empty() {
            if ch.is_whitespace() {
                continue;
            }
            return None;
        } else {
            break;
        }
    }
    if name.is_empty() { None } else { Some(name) }
}

fn first_view_name(text: &str) -> String {
    let marker = "struct ";
    let mut rest = text;
    while let Some(found) = rest.find(marker) {
        let after = &rest[found + marker.len()..];
        let name: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let body = &after[name.len().min(after.len())..];
        let head: String = body.chars().take(80).collect();
        if head.contains(": View") {
            return name;
        }
        rest = body;
        if rest.is_empty() {
            break;
        }
    }
    String::new()
}

fn defines_view(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let marker = format!("struct {name}");
    let Some(found) = text.find(&marker) else { return false };
    let after = &text[found + marker.len()..];
    let head: String = after.chars().take(80).collect();
    head.replace(' ', "").starts_with(":View")
}

fn is_skipped(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name == ".build" || name == ".git" || name == "node_modules" || name.starts_with('.')
}

/// Write a new file, but never replace an existing one.
pub fn create_file(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let name = if name.trim().is_empty() { "NeueDatei" } else { name.trim() };
    let name = if name.ends_with(".swift") { name.to_string() } else { format!("{name}.swift") };
    let path = dir.join(name);
    if path.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Datei gibt es schon",
        ));
    }
    std::fs::write(&path, "import SwiftUI\n\nstruct ContentView: View {\n    var body: some View {\n        Text(\"Hallo\")\n    }\n}\n")?;
    Ok(path)
}
