//! Text buffer on a rope, with undo history and selections.
//!
//! Positions are character indices, not bytes, so the rest of the editor does
//! not have to care about UTF-8. Rope keeps edits cheap for large files.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use ropey::Rope;

pub const UNDO_GROUP: Duration = Duration::from_millis(600);
pub const UNDO_LIMIT: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub fn caret(at: usize) -> Self {
        Self { anchor: at, head: at }
    }

    pub fn range(self) -> (usize, usize) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }
}

pub struct Buffer {
    pub rope: Rope,
    pub path: Option<PathBuf>,
    pub name: String,
    pub dirty: bool,
    /// When the file was last written or read from disk.
    pub disk_mtime: Option<SystemTime>,
    pub selections: Vec<Selection>,
    undo: Vec<(Rope, Vec<Selection>)>,
    redo: Vec<(Rope, Vec<Selection>)>,
    last_edit: Option<Instant>,
}

impl Buffer {
    pub fn from_text(text: &str) -> Self {
        let mut buffer = Self::empty();
        buffer.rope = Rope::from_str(text);
        buffer.dirty = false;
        buffer.selections = vec![Selection::caret(0)];
        buffer
    }

    pub fn empty() -> Self {
        Self {
            rope: Rope::new(),
            path: None,
            name: "Untitled.swift".into(),
            dirty: false,
            disk_mtime: None,
            selections: vec![Selection::caret(0)],
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: None,
        }
    }

    pub fn open(path: PathBuf) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(&path)?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Untitled.swift")
            .to_string();
        let mut buffer = Self::from_text(&text);
        buffer.disk_mtime = std::fs::metadata(&path).ok().and_then(|meta| meta.modified().ok());
        buffer.path = Some(path);
        buffer.name = name;
        Ok(buffer)
    }

    pub fn save(&mut self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no path",
            ));
        };
        std::fs::write(path, self.rope.to_string())?;
        self.disk_mtime = std::fs::metadata(path).ok().and_then(|meta| meta.modified().ok());
        self.dirty = false;
        Ok(())
    }

    /// Read the file again from disk and drop the unsaved edit.
    pub fn reload(&mut self) -> std::io::Result<()> {
        let Some(path) = self.path.clone() else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no path"));
        };
        let text = std::fs::read_to_string(&path)?;
        self.disk_mtime = std::fs::metadata(&path).ok().and_then(|meta| meta.modified().ok());
        self.rope = Rope::from_str(&text);
        self.dirty = false;
        self.selections = vec![Selection::caret(0)];
        self.undo.clear();
        self.redo.clear();
        Ok(())
    }

    /// True when the file changed on disk after we read or wrote it.
    pub fn changed_on_disk(&self) -> bool {
        let Some(path) = &self.path else { return false };
        let Some(stamp) = self.disk_mtime else { return false };
        match std::fs::metadata(path).and_then(|meta| meta.modified()) {
            Ok(now) => now > stamp,
            // The file is gone: that is a change too.
            Err(_) => true,
        }
    }

    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    pub fn line_count(&self) -> usize {
        self.rope.len_lines().max(1)
    }

    pub fn line_start(&self, line: usize) -> usize {
        if line >= self.rope.len_lines() {
            self.len_chars()
        } else {
            self.rope.line_to_char(line)
        }
    }

    /// Line text without the newline.
    pub fn line_text(&self, line: usize) -> String {
        if line >= self.rope.len_lines() {
            return String::new();
        }
        let slice = self.rope.line(line);
        let mut text = slice.to_string();
        if text.ends_with('\n') {
            text.pop();
            if text.ends_with('\r') {
                text.pop();
            }
        }
        text
    }

    pub fn line_len(&self, line: usize) -> usize {
        self.line_text(line).chars().count()
    }

    pub fn position(&self, index: usize) -> (usize, usize) {
        let index = index.min(self.len_chars());
        let line = self.rope.char_to_line(index);
        (line, index - self.rope.line_to_char(line))
    }

    pub fn index_of(&self, line: usize, column: usize) -> usize {
        let line = line.min(self.line_count().saturating_sub(1));
        let start = self.line_start(line);
        let len = self.line_len(line);
        start + column.min(len)
    }

    pub fn slice(&self, from: usize, to: usize) -> String {
        let from = from.min(self.len_chars());
        let to = to.min(self.len_chars()).max(from);
        self.rope.slice(from..to).to_string()
    }

    // ---- history -----------------------------------------------------------

    fn snapshot(&mut self) {
        let now = Instant::now();
        let grouped = self
            .last_edit
            .map(|last| now.duration_since(last) < UNDO_GROUP)
            .unwrap_or(false);
        if !grouped {
            self.undo.push((self.rope.clone(), self.selections.clone()));
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.last_edit = Some(now);
    }

    pub fn undo(&mut self) {
        if let Some((rope, selections)) = self.undo.pop() {
            self.redo.push((self.rope.clone(), self.selections.clone()));
            self.rope = rope;
            self.selections = selections;
            self.dirty = true;
        }
        self.last_edit = None;
    }

    pub fn redo(&mut self) {
        if let Some((rope, selections)) = self.redo.pop() {
            self.undo.push((self.rope.clone(), self.selections.clone()));
            self.rope = rope;
            self.selections = selections;
            self.dirty = true;
        }
        self.last_edit = None;
    }

    // ---- edits -------------------------------------------------------------

    pub fn insert(&mut self, text: &str) {
        self.snapshot();
        self.replace_selections(text);
        self.dirty = true;
    }

    fn replace_selections(&mut self, text: &str) {
        let selections = normalized(self.selections.clone(), self.len_chars());
        // Apply from the back so earlier indices stay valid; walking backwards
        // means every caret can be computed in original coordinates.
        let mut new_selections: Vec<Selection> = Vec::with_capacity(selections.len());
        let inserted_chars = text.chars().count();
        for selection in selections.iter().rev() {
            let (from, to) = selection.range();
            if to > from {
                self.rope.remove(from..to);
            }
            if !text.is_empty() {
                self.rope.insert(from, text);
            }
            new_selections.push(Selection::caret(from + inserted_chars));
        }
        new_selections.reverse();
        self.selections = new_selections;
    }

    pub fn backspace(&mut self) {
        if self.selections.iter().all(|s| s.is_empty()) && self.selections.iter().all(|s| s.head == 0) {
            return;
        }
        self.snapshot();
        let mut changes: Vec<(Selection, usize)> = Vec::new();
        for selection in &self.selections {
            let (from, to) = selection.range();
            if from != to {
                changes.push((*selection, from));
                continue;
            }
            if selection.head == 0 {
                changes.push((*selection, 0));
                continue;
            }
            // Delete a whole autoclosed pair when the caret sits between it.
            let prev = self.char_before(selection.head);
            let next = self.char_at(selection.head);
            let pair = match (prev, next) {
                (Some('('), Some(')')) => true,
                (Some('['), Some(']')) => true,
                (Some('{'), Some('}')) => true,
                (Some('"'), Some('"')) => true,
                _ => false,
            };
            if pair {
                changes.push((*selection, selection.head - 1));
                // handled below by removing two chars
                self.rope.remove(selection.head - 1..selection.head + 1);
                continue;
            }
            // Remove leading spaces up to the tab width when the line is empty.
            let (line, column) = self.position(selection.head);
            if column > 0 {
                let line_text = self.line_text(line);
                let prefix: String = line_text.chars().take(column).collect();
                if prefix.trim().is_empty() && column % 4 == 0 {
                    let remove = 4.min(column);
                    changes.push((*selection, selection.head - remove));
                    self.rope.remove(selection.head - remove..selection.head);
                    continue;
                }
            }
            changes.push((*selection, selection.head - 1));
            self.rope.remove(selection.head - 1..selection.head);
        }
        self.selections = changes
            .into_iter()
            .map(|(selection, _)| Selection::caret(selection.range().0))
            .collect();
        self.selections.sort_by_key(|s| s.head);
        self.dirty = true;
    }

    pub fn delete_forward(&mut self) {
        self.snapshot();
        let mut new: Vec<Selection> = Vec::new();
        for selection in &self.selections {
            let (from, to) = selection.range();
            if from != to {
                self.rope.remove(from..to);
                new.push(Selection::caret(from));
            } else if from < self.len_chars() {
                self.rope.remove(from..from + 1);
                new.push(Selection::caret(from));
            } else {
                new.push(*selection);
            }
        }
        self.selections = new;
        self.dirty = true;
    }

    pub fn char_at(&self, index: usize) -> Option<char> {
        if index >= self.len_chars() {
            None
        } else {
            Some(self.rope.char(index))
        }
    }

    pub fn char_before(&self, index: usize) -> Option<char> {
        if index == 0 {
            None
        } else {
            Some(self.rope.char(index - 1))
        }
    }

    pub fn indent_of(&self, line: usize) -> usize {
        self.line_text(line)
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum()
    }

    /// Indent the lines that the selection touches.
    pub fn indent(&mut self, outdent: bool) {
        self.snapshot();
        let lines = self.selected_lines();
        // Apply from bottom to top so indices stay valid.
        for line in lines.into_iter().rev() {
            let start = self.line_start(line);
            if outdent {
                let text = self.line_text(line);
                let remove = text.chars().take(4).take_while(|c| *c == ' ').count();
                let remove = if remove == 0 && text.starts_with('\t') { 1 } else { remove };
                if remove > 0 {
                    self.rope.remove(start..start + remove);
                }
            } else {
                self.rope.insert(start, "    ");
            }
        }
        self.dirty = true;
    }

    pub fn selected_lines(&self) -> Vec<usize> {
        let mut lines = Vec::new();
        for selection in &self.selections {
            let (from, to) = selection.range();
            let (first, _) = self.position(from);
            let (mut last, last_column) = self.position(to);
            if last_column == 0 && last > first {
                last -= 1;
            }
            for line in first..=last {
                if !lines.contains(&line) {
                    lines.push(line);
                }
            }
        }
        lines.sort_unstable();
        lines
    }

    pub fn delete_backward_words(&mut self) {
        self.snapshot();
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for selection in &self.selections {
            let (_, to) = selection.range();
            ranges.push((self.word_start(to), to));
        }
        let mut carets: Vec<usize> = Vec::new();
        for (from, to) in ranges.clone().into_iter().rev() {
            self.rope.remove(from..to);
            carets.push(from);
        }
        carets.reverse();
        self.selections = carets.into_iter().map(Selection::caret).collect();
        self.dirty = true;
    }

    pub fn word_start(&self, index: usize) -> usize {
        let mut i = index;
        while i > 0 && self.char_before(i).map(|c| c.is_whitespace()).unwrap_or(false) {
            i -= 1;
        }
        while i > 0
            && self
                .char_before(i)
                .map(|c| c.is_alphanumeric() || c == '_')
                .unwrap_or(false)
        {
            i -= 1;
        }
        i
    }

    pub fn word_end(&self, index: usize) -> usize {
        let mut i = index;
        while i < self.len_chars()
            && self
                .char_at(i)
                .map(|c| c.is_whitespace())
                .unwrap_or(false)
        {
            i += 1;
        }
        while i < self.len_chars()
            && self
                .char_at(i)
                .map(|c| c.is_alphanumeric() || c == '_')
                .unwrap_or(false)
        {
            i += 1
        }
        i
    }
}

/// Sort, dedupe and clamp selections.
pub fn normalized(mut selections: Vec<Selection>, len: usize) -> Vec<Selection> {
    if selections.is_empty() {
        selections.push(Selection::caret(0));
    }
    for selection in &mut selections {
        selection.anchor = selection.anchor.min(len);
        selection.head = selection.head.min(len);
    }
    selections.sort_by_key(|s| s.range());
    selections
}
