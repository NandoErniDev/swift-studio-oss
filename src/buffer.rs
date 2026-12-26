//! Text buffer: rope storage, undo/redo, line helpers, search.
//! Positions are character indices into the rope (not bytes).

use ropey::Rope;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Sel {
    pub anchor: usize,
    pub head: usize,
}

impl Sel {
    pub fn caret(pos: usize) -> Self {
        Sel {
            anchor: pos,
            head: pos,
        }
    }
    pub fn start(&self) -> usize {
        self.anchor.min(self.head)
    }
    pub fn end(&self) -> usize {
        self.anchor.max(self.head)
    }
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
    pub fn reversed(&self) -> bool {
        self.head < self.anchor
    }
}

#[derive(Clone)]
struct Snapshot {
    rope: Rope,
    selections: Vec<Sel>,
    primary: usize,
}

pub struct Buffer {
    pub rope: Rope,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub version: i32,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_edit_at: Option<Instant>,
}

const UNDO_LIMIT: usize = 200;
const GROUP_WINDOW: Duration = Duration::from_millis(600);

impl Default for Buffer {
    fn default() -> Self {
        Buffer::new()
    }
}

impl Buffer {
    pub fn new() -> Self {
        Buffer {
            rope: Rope::new(),
            path: None,
            dirty: false,
            version: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit_at: None,
        }
    }

    pub fn from_text(text: &str, path: Option<PathBuf>) -> Self {
        let mut b = Buffer::new();
        b.rope = Rope::from_str(text);
        b.path = path;
        b
    }

    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn line_text(&self, i: usize) -> String {
        if i >= self.rope.len_lines() {
            return String::new();
        }
        let l = self.rope.line(i).to_string();
        l.trim_end_matches(['\n', '\r']).to_string()
    }

    pub fn line_of_char(&self, pos: usize) -> usize {
        let pos = pos.min(self.len_chars());
        self.rope.char_to_line(pos)
    }

    pub fn line_start(&self, line: usize) -> usize {
        let line = line.min(self.rope.len_lines().saturating_sub(1));
        self.rope.line_to_char(line)
    }

    pub fn col_of_char(&self, pos: usize) -> usize {
        let pos = pos.min(self.len_chars());
        let line = self.rope.char_to_line(pos);
        pos - self.rope.line_to_char(line)
    }

    pub fn char_of_line_col(&self, line: usize, col: usize) -> usize {
        let line = line.min(self.rope.len_lines().saturating_sub(1));
        let start = self.rope.line_to_char(line);
        let line_len = self.line_text(line).chars().count();
        start + col.min(line_len)
    }

    pub fn line_len(&self, line: usize) -> usize {
        self.line_text(line).chars().count()
    }

    /// Line ending style detected from the text.
    pub fn indent_unit(&self) -> &'static str {
        "    "
    }

    fn push_snapshot(&mut self, selections: &[Sel], primary: usize, force_new: bool) {
        let now = Instant::now();
        let new_group = force_new
            || self
                .last_edit_at
                .map(|t| now.duration_since(t) > GROUP_WINDOW)
                .unwrap_or(true);
        if new_group || self.undo.is_empty() {
            self.undo.push(Snapshot {
                rope: self.rope.clone(),
                selections: selections.to_vec(),
                primary,
            });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
        }
        self.last_edit_at = Some(now);
        self.redo.clear();
        self.version += 1;
        self.dirty = true;
    }

    pub fn insert(&mut self, pos: usize, text: &str, selections: &[Sel], primary: usize) {
        if text.is_empty() {
            return;
        }
        self.push_snapshot(selections, primary, false);
        let pos = pos.min(self.len_chars());
        self.rope.insert(pos, text);
    }

    pub fn remove(&mut self, range: std::ops::Range<usize>, selections: &[Sel], primary: usize) {
        if range.start >= range.end {
            return;
        }
        self.push_snapshot(selections, primary, false);
        let start = range.start.min(self.len_chars());
        let end = range.end.min(self.len_chars());
        self.rope.remove(start..end);
    }

    /// Edit used when replacing a selection or applying a multi-cursor change.
    pub fn replace_range(&mut self, range: std::ops::Range<usize>, text: &str, selections: &[Sel], primary: usize) {
        self.push_snapshot(selections, primary, false);
        let start = range.start.min(self.len_chars());
        let end = range.end.min(self.len_chars());
        if start < end {
            self.rope.remove(start..end);
        }
        if !text.is_empty() {
            self.rope.insert(start, text);
        }
    }

    pub fn undo(&mut self) -> Option<(Vec<Sel>, usize)> {
        let snap = self.undo.pop()?;
        let current = Snapshot {
            rope: self.rope.clone(),
            selections: snap.selections.clone(),
            primary: 0,
        };
        self.redo.push(current);
        self.rope = snap.rope;
        self.last_edit_at = None;
        self.dirty = true;
        self.version += 1;
        let primary = snap.primary.min(snap.selections.len().saturating_sub(1));
        Some((snap.selections, primary))
    }

    pub fn redo(&mut self) -> Option<(Vec<Sel>, usize)> {
        let snap = self.redo.pop()?;
        self.undo.push(Snapshot {
            rope: self.rope.clone(),
            selections: snap.selections.clone(),
            primary: 0,
        });
        self.rope = snap.rope;
        self.version += 1;
        self.dirty = true;
        let primary = snap.primary.min(snap.selections.len().saturating_sub(1));
        Some((snap.selections, primary))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn find_all(&self, needle: &str, case_sensitive: bool, limit: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        if needle.is_empty() {
            return out;
        }
        let hay = self.rope.to_string();
        if case_sensitive {
            let mut from = 0;
            while let Some(idx) = hay[from..].find(needle) {
                let start = from + idx;
                let start_chars = hay[..start].chars().count();
                let end_chars = start_chars + needle.chars().count();
                out.push((start_chars, end_chars));
                if out.len() >= limit {
                    break;
                }
                from = start + needle.len().max(1);
                if from >= hay.len() {
                    break;
                }
            }
        } else {
            let hay_l = hay.to_lowercase();
            let needle_l = needle.to_lowercase();
            let mut from = 0;
            while let Some(idx) = hay_l[from..].find(&needle_l) {
                let start = from + idx;
                let start_chars = hay[..start].chars().count();
                let end_chars = start_chars + needle.chars().count();
                out.push((start_chars, end_chars));
                if out.len() >= limit {
                    break;
                }
                from = start + needle_l.len().max(1);
                if from >= hay_l.len() {
                    break;
                }
            }
        }
        out
    }

    pub fn word_at(&self, pos: usize) -> (usize, usize) {
        let text: Vec<char> = self.rope.to_string().chars().collect();
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut start = pos.min(text.len());
        let mut end = start;
        while start > 0 && is_word(text[start - 1]) {
            start -= 1;
        }
        while end < text.len() && is_word(text[end]) {
            end += 1;
        }
        (start, end)
    }

    pub fn indent_of_line(&self, line: usize) -> String {
        self.line_text(line)
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect()
    }
}
