//! The code editor: buffer tabs, selections, scrolling, folding, search,
//! diagnostics and painting. Geometry uses a monospace font, so a column maps
//! to `column * advance` pixels.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gpui::{
    Bounds, IntoElement, Pixels, Point, Size, Styled, TextAlign, TextRun, canvas, fill, font, point,
    px, size,
};
use ropey::Rope;

use crate::buffer::{Buffer, Selection, normalized};
use crate::highlight::{self, Span};
use crate::theme::Theme;

pub const FONT_SIZE: f32 = 12.5;
pub const LINE_HEIGHT: f32 = 20.0;
pub const TEXT_PAD: f32 = 8.0;
pub const TAB_WIDTH: usize = 4;

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub message: String,
    pub severity: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Fold {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub line: usize,
    /// When the row is folded, the last hidden document line.
    pub hidden_end: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct FindState {
    pub query: String,
    pub replacement: String,
    pub matches: Vec<(usize, usize)>,
    pub current: usize,
    pub replace_field: bool,
    pub visible: bool,
}

pub struct Editor {
    pub buffers: Vec<Buffer>,
    pub active: usize,
    pub scroll: Point<Pixels>,
    pub folds: Vec<Fold>,
    pub find: FindState,
    pub theme: Theme,
    pub viewport: Size<Pixels>,
    pub advance: Pixels,
    pub diagnostics: Vec<Diagnostic>,
    pub caret_visible: bool,
    pub status: String,
    pub paint: Arc<PaintDoc>,
    pub origin: Arc<Mutex<Point<Pixels>>>,
    spans: Arc<Vec<Vec<Span>>>,
    fold_pairs: Vec<(usize, usize)>,
}

pub struct PaintDoc {
    pub rope: Rope,
    pub spans: Arc<Vec<Vec<Span>>>,
    pub rows: Vec<Row>,
    pub selections: Vec<Selection>,
    pub scroll: Point<Pixels>,
    pub folds: Vec<Fold>,
    pub diagnostics: Vec<Diagnostic>,
    pub find_matches: Vec<(usize, usize)>,
    pub find_current: Option<(usize, usize)>,
    pub toggles: Vec<usize>,
    pub theme: Theme,
    pub font_size: Pixels,
    pub line_height: Pixels,
    pub advance: Pixels,
    pub gutter: Pixels,
    pub dim_caret: bool,
}

impl Editor {
    pub fn new(theme: Theme) -> Self {
        let mut editor = Self {
            buffers: vec![Buffer::from_text("")],
            active: 0,
            scroll: point(px(0.), px(0.)),
            folds: Vec::new(),
            find: FindState::default(),
            theme,
            viewport: size(px(800.), px(600.)),
            advance: px(7.5),
            diagnostics: Vec::new(),
            caret_visible: true,
            status: String::new(),
            paint: Arc::new(PaintDoc::empty(theme)),
            origin: Arc::new(Mutex::new(point(px(0.), px(0.)))),
            spans: Arc::new(vec![Vec::new()]),
            fold_pairs: Vec::new(),
        };
        editor.refresh();
        editor
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffers[self.active]
    }

    pub fn buffer_mut(&mut self) -> &mut Buffer {
        &mut self.buffers[self.active]
    }

    pub fn open(&mut self, path: PathBuf) -> bool {
        if let Some(index) = self
            .buffers
            .iter()
            .position(|b| b.path.as_deref() == Some(path.as_path()))
        {
            self.active = index;
            self.refresh();
            return true;
        }
        match Buffer::open(path) {
            Ok(buffer) => {
                self.buffers.push(buffer);
                self.active = self.buffers.len() - 1;
                self.folds.clear();
                self.scroll = point(px(0.), px(0.));
                self.refresh();
                true
            }
            Err(error) => {
                self.status = format!("Öffnen fehlgeschlagen: {error}");
                false
            }
        }
    }

    pub fn close_tab(&mut self, index: usize) {
        if self.buffers.len() == 1 {
            return;
        }
        self.buffers.remove(index);
        if self.active >= self.buffers.len() {
            self.active = self.buffers.len() - 1;
        }
        self.folds.clear();
        self.refresh();
    }

    pub fn save(&mut self) {
        match self.buffer_mut().save() {
            Ok(()) => self.status = "Gespeichert".into(),
            Err(error) => {
                if self.buffer().path.is_none() {
                    self.status = "Kein Pfad — Datei über den Navigator öffnen".into();
                } else {
                    self.status = format!("Speichern fehlgeschlagen: {error}");
                }
            }
        }
    }

    // ---- geometry ----------------------------------------------------------

    pub fn gutter_width(&self) -> Pixels {
        let digits = self.buffer().line_count().to_string().len().max(2);
        px(14.0 + digits as f32 * (f32::from(self.advance) * 0.95) + 8.0)
    }

    pub fn visible_rows(&self) -> Vec<Row> {
        let total = self.buffer().line_count();
        let mut rows = Vec::with_capacity(total.min(400));
        let mut line = 0;
        while line < total {
            if let Some(fold) = self.folds.iter().find(|f| f.start == line) {
                rows.push(Row { line, hidden_end: Some(fold.end) });
                line = fold.end + 1;
                continue;
            }
            rows.push(Row { line, hidden_end: None });
            line += 1;
        }
        rows
    }

    pub fn row_of_line(&self, rows: &[Row], line: usize) -> Option<usize> {
        rows.iter().position(|row| {
            let end = row.hidden_end.unwrap_or(row.line);
            line >= row.line && line <= end
        })
    }

    // ---- painting ----------------------------------------------------------

    pub fn refresh(&mut self) {
        let text = self.buffer().text();
        let spans = Arc::new(highlight::highlight(&text));
        self.spans = spans.clone();
        self.refresh_with_spans(spans);
    }

    fn refresh_with_spans(&mut self, spans: Arc<Vec<Vec<Span>>>) {
        self.fold_pairs = self.compute_fold_pairs();
        let buffer = self.buffer();
        let rows = self.visible_rows();
        let mut toggles: Vec<usize> = self.fold_pairs.iter().map(|pair| pair.0).collect();
        for fold in &self.folds {
            if !toggles.contains(&fold.start) {
                toggles.push(fold.start);
            }
        }
        toggles.sort_unstable();
        toggles.dedup();

        let find_matches = self.find.matches.clone();
        let find_current = if self.find.visible && !find_matches.is_empty() {
            Some(find_matches[self.find.current.min(find_matches.len() - 1)])
        } else {
            None
        };

        self.paint = Arc::new(PaintDoc {
            rope: buffer.rope.clone(),
            spans,
            rows,
            selections: buffer.selections.clone(),
            scroll: self.scroll,
            folds: self.folds.clone(),
            diagnostics: self.diagnostics.clone(),
            find_matches,
            find_current,
            toggles,
            theme: self.theme,
            font_size: px(FONT_SIZE),
            line_height: px(LINE_HEIGHT),
            advance: self.advance,
            gutter: self.gutter_width(),
            dim_caret: !self.caret_visible,
        });
    }

    // ---- folding -----------------------------------------------------------

    /// All block ranges in one pass over the rope, without per-line allocation.
    fn compute_fold_pairs(&self) -> Vec<(usize, usize)> {
        let buffer = self.buffer();
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        let mut stack: Vec<(usize, i32)> = Vec::new();
        let mut depth = 0i32;
        let mut line = 0usize;
        for c in buffer.rope.chars() {
            match c {
                '\n' => line += 1,
                '{' => {
                    stack.push((line, depth));
                    depth += 1;
                }
                '}' => {
                    depth -= 1;
                    if let Some((start, level)) = stack.pop() {
                        if start < line && depth == level {
                            pairs.push((start, line));
                        }
                    }
                }
                _ => {}
            }
        }
        pairs.sort_unstable();
        pairs
    }

    /// If a line opens a block, return the matching closing line.
    pub fn fold_candidate(&self, line: usize) -> Option<usize> {
        self.fold_pairs
            .iter()
            .find(|pair| pair.0 == line)
            .map(|pair| pair.1)
            .or_else(|| {
                // Guard against a stale cache right after an edit.
                if self.fold_pairs.is_empty() {
                    let pairs = self.compute_fold_pairs();
                    pairs.iter().find(|p| p.0 == line).map(|p| p.1)
                } else {
                    None
                }
            })
    }

    pub fn toggle_fold(&mut self, line: usize) {
        if let Some(index) = self.folds.iter().position(|f| f.start == line) {
            self.folds.remove(index);
        } else if let Some(end) = self.fold_candidate(line) {
            self.folds.push(Fold { start: line, end });
        }
        self.refresh();
    }

    pub fn fold_all(&mut self) {
        let pairs = self.compute_fold_pairs();
        let mut folds = Vec::new();
        let mut next_allowed = 0usize;
        for (start, end) in pairs {
            if start >= next_allowed {
                folds.push(Fold { start, end });
                next_allowed = end + 1;
            }
        }
        self.folds = folds;
        self.refresh();
    }

    pub fn unfold_all(&mut self) {
        self.folds.clear();
        self.refresh();
    }

    // ---- editing -----------------------------------------------------------

    fn after_edit(&mut self) {
        self.caret_visible = true;
        self.refresh();
        self.update_find();
    }

    pub fn insert(&mut self, text: &str) {
        self.buffer_mut().insert(text);
        self.after_edit();
    }

    pub fn backspace(&mut self) {
        self.buffer_mut().backspace();
        self.after_edit();
    }

    pub fn delete_forward(&mut self) {
        self.buffer_mut().delete_forward();
        self.after_edit();
    }

    /// Type one character, closing brackets and quotes automatically.
    pub fn type_char(&mut self, ch: char) {
        match ch {
            '(' | '[' | '{' | '"' | '\'' => {
                let pair = match ch {
                    '(' => "()",
                    '[' => "[]",
                    '{' => "{}",
                    '"' => "\"\"",
                    _ => "''",
                };
                let buffer = self.buffer_mut();
                let mut all_closers = true;
                for selection in &buffer.selections {
                    if selection.is_empty()
                        && buffer.char_at(selection.head) != Some(ch)
                    {
                        all_closers = false;
                    }
                }
                if all_closers && !buffer.selections.is_empty() {
                    for selection in &mut buffer.selections {
                        selection.head += 1;
                        selection.anchor = selection.head;
                    }
                    self.after_edit();
                    return;
                }
                let count = buffer.selections.len();
                buffer.insert(pair);
                for index in 0..count {
                    let selection = &mut buffer.selections[index];
                    selection.head = selection.head.saturating_sub(1);
                    selection.anchor = selection.head;
                }
                self.after_edit();
            }
            ')' | ']' | '}' => {
                let buffer = self.buffer_mut();
                let mut skip = true;
                for selection in &buffer.selections {
                    if buffer.char_at(selection.head) != Some(ch) {
                        skip = false;
                    }
                }
                if skip {
                    for selection in &mut buffer.selections {
                        selection.head += 1;
                        selection.anchor = selection.head;
                    }
                    self.after_edit();
                } else if ch == '}' {
                    // Outdent a closing brace typed on its own line.
                    let buffer = self.buffer_mut();
                    let mut changed = false;
                    for selection in &buffer.selections {
                        let (line, column) = buffer.position(selection.head);
                        if column > 0
                            && buffer.line_text(line).chars().take(column).all(|c| c.is_whitespace())
                            && column >= TAB_WIDTH
                        {
                            changed = true;
                        }
                    }
                    if changed {
                        buffer.indent(true);
                        for selection in &mut buffer.selections {
                            selection.head = selection.head.saturating_sub(0);
                        }
                    }
                    buffer.insert(&ch.to_string());
                    self.after_edit();
                } else {
                    self.insert(&ch.to_string());
                }
            }
            _ => self.insert(&ch.to_string()),
        }
    }

    pub fn newline(&mut self) {
        let buffer = self.buffer_mut();
        let mut indents: Vec<usize> = Vec::with_capacity(buffer.selections.len());
        for selection in &buffer.selections {
            let (line, column) = buffer.position(selection.range().1);
            let base = buffer.indent_of(line);
            let before: String = buffer.line_text(line).chars().take(column).collect();
            let extra = if before.trim_end().ends_with('{') || before.trim_end().ends_with('(') {
                TAB_WIDTH
            } else {
                0
            };
            let after = buffer.line_text(line).chars().skip(column).next();
            let less = if after == Some('}') { TAB_WIDTH.min(base + extra) } else { 0 };
            indents.push(base + extra - less);
        }
        buffer.insert("\n");
        for (index, indent) in indents.iter().enumerate() {
            if *indent > 0 {
                let spaces = " ".repeat(*indent);
                let head = buffer.selections[index].head;
                buffer.rope.insert(head, &spaces);
                buffer.selections[index].head += *indent;
                buffer.selections[index].anchor = buffer.selections[index].head;
            }
        }
        self.after_edit();
    }

    pub fn indent(&mut self, outdent: bool) {
        self.buffer_mut().indent(outdent);
        self.after_edit();
    }

    // ---- movement ----------------------------------------------------------

    fn map_selections(&mut self, extend: bool, mut f: impl FnMut(&Buffer, Selection) -> Selection) {
        let buffer = self.buffer_mut();
        let current = buffer.selections.clone();
        let mut result = Vec::with_capacity(current.len());
        for selection in current {
            let mut next = f(buffer, selection);
            if !extend {
                next.anchor = next.head;
            }
            result.push(next);
        }
        buffer.selections = normalized(result, buffer.len_chars());
        self.refresh();
        self.ensure_caret_visible();
    }

    pub fn move_horizontal(&mut self, delta: isize, extend: bool) {
        self.map_selections(extend, |buffer, selection| {
            let (from, to) = selection.range();
            if !extend && from != to {
                return Selection::caret(if delta < 0 { from } else { to });
            }
            let head = (selection.head as isize + delta).clamp(0, buffer.len_chars() as isize) as usize;
            Selection { anchor: selection.anchor, head }
        });
    }

    pub fn move_vertical(&mut self, delta: isize, extend: bool) {
        self.map_selections(extend, |buffer, selection| {
            let (line, column) = buffer.position(selection.head);
            let target = (line as isize + delta).clamp(0, buffer.line_count() as isize - 1) as usize;
            let head = buffer.index_of(target, column);
            Selection { anchor: selection.anchor, head }
        });
    }

    pub fn move_line_edge(&mut self, to_end: bool, extend: bool) {
        self.map_selections(extend, |buffer, selection| {
            let (line, _) = buffer.position(selection.head);
            let head = if to_end {
                buffer.index_of(line, buffer.line_len(line))
            } else {
                buffer.line_start(line)
            };
            Selection { anchor: selection.anchor, head }
        });
    }

    pub fn move_word(&mut self, forward: bool, extend: bool) {
        self.map_selections(extend, |buffer, selection| {
            let head = if forward {
                buffer.word_end(selection.head)
            } else {
                buffer.word_start(selection.head)
            };
            Selection { anchor: selection.anchor, head }
        });
    }

    pub fn move_document(&mut self, to_end: bool, extend: bool) {
        self.map_selections(extend, |buffer, selection| {
            let head = if to_end { buffer.len_chars() } else { 0 };
            Selection { anchor: selection.anchor, head }
        });
    }

    pub fn select_all(&mut self) {
        let buffer = self.buffer_mut();
        let len = buffer.len_chars();
        buffer.selections = vec![Selection { anchor: 0, head: len }];
        self.refresh();
    }

    pub fn select_word_at(&mut self, index: usize) {
        let buffer = self.buffer_mut();
        let start = buffer.word_start(index);
        let end = buffer.word_end(index);
        buffer.selections = vec![Selection { anchor: start, head: end.max(start + 1) }];
        self.refresh();
    }

    pub fn select_line_at(&mut self, line: usize) {
        let buffer = self.buffer_mut();
        let start = buffer.line_start(line);
        let end = if line + 1 < buffer.line_count() {
            buffer.line_start(line + 1)
        } else {
            buffer.len_chars()
        };
        buffer.selections = vec![Selection { anchor: start, head: end }];
        self.refresh();
    }

    pub fn set_caret(&mut self, index: usize, extend: bool) {
        let buffer = self.buffer_mut();
        let index = index.min(buffer.len_chars());
        if extend {
            let anchor = buffer.selections.first().map(|s| s.anchor).unwrap_or(index);
            buffer.selections = vec![Selection { anchor, head: index }];
        } else {
            buffer.selections = vec![Selection::caret(index)];
        }
        self.refresh();
        self.ensure_caret_visible();
    }

    pub fn set_selection(&mut self, anchor: usize, head: usize) {
        let buffer = self.buffer_mut();
        buffer.selections = vec![Selection { anchor, head }];
        self.refresh();
        self.ensure_caret_visible();
    }

    pub fn add_cursor(&mut self, below: bool) {
        let buffer = self.buffer_mut();
        let last = *buffer.selections.last().unwrap_or(&Selection::caret(0));
        let (line, column) = buffer.position(last.head);
        let target = if below { line + 1 } else { line.saturating_sub(1) };
        if target >= buffer.line_count() {
            return;
        }
        let head = buffer.index_of(target, column);
        buffer.selections.push(Selection::caret(head));
        buffer.selections = normalized(std::mem::take(&mut buffer.selections), buffer.len_chars());
        self.refresh();
        self.ensure_caret_visible();
    }

    pub fn add_next_occurrence(&mut self) {
        let buffer = self.buffer_mut();
        let text = buffer.text();
        let words: Vec<String> = buffer
            .selections
            .iter()
            .map(|s| {
                let (from, to) = s.range();
                buffer.slice(from, to)
            })
            .filter(|w| !w.is_empty() && !w.contains('\n'))
            .collect();
        for word in words {
            let mut search_from = buffer
                .selections
                .last()
                .map(|s| s.range().1)
                .unwrap_or(0);
            let mut added = false;
            while search_from <= text.len() {
                let Some(found) = text[search_from..].find(&word) else { break };
                let byte_start = search_from + found;
                let char_start = text[..byte_start].chars().count();
                let char_end = char_start + word.chars().count();
                search_from = byte_start + word.len();
                if buffer
                    .selections
                    .iter()
                    .any(|s| s.range() == (char_start, char_end))
                {
                    continue;
                }
                buffer.selections.push(Selection { anchor: char_start, head: char_end });
                added = true;
                break;
            }
            if !added {
                break;
            }
        }
        buffer.selections = normalized(std::mem::take(&mut buffer.selections), buffer.len_chars());
        self.refresh();
    }

    pub fn collapse_cursors(&mut self) {
        let buffer = self.buffer_mut();
        if let Some(last) = buffer.selections.last().copied() {
            buffer.selections = vec![Selection::caret(last.range().1)];
        }
        self.refresh();
    }

    pub fn selected_text(&self) -> String {
        let buffer = self.buffer();
        let mut parts = Vec::new();
        for selection in &buffer.selections {
            let (from, to) = selection.range();
            if from != to {
                parts.push(buffer.slice(from, to));
            }
        }
        parts.join("\n")
    }

    pub fn delete_selection(&mut self) {
        self.buffer_mut().insert("");
        self.after_edit();
    }

    pub fn paste(&mut self, text: &str) {
        self.buffer_mut().insert(text);
        self.after_edit();
    }

    // ---- scrolling ---------------------------------------------------------

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        let line_height = LINE_HEIGHT;
        let rows = self.paint.rows.len() as f32;
        let content = px(rows * line_height);
        let max_y = (f32::from(content) - f32::from(self.viewport.height)).max(0.0);
        let y = (f32::from(self.scroll.y) + dy).clamp(0.0, max_y);
        let max_x = (self.longest_line_px() - f32::from(self.viewport.width) + 80.0).max(0.0);
        let x = (f32::from(self.scroll.x) + dx).clamp(0.0, max_x);
        self.scroll = point(px(x), px(y));
        self.refresh();
    }

    fn longest_line_px(&self) -> f32 {
        let buffer = self.buffer();
        let advance = f32::from(self.advance);
        let mut longest = 0usize;
        let lines = buffer.line_count().min(2000);
        for line in 0..lines {
            longest = longest.max(buffer.line_len(line));
        }
        longest as f32 * advance + f32::from(self.gutter_width())
    }

    pub fn ensure_caret_visible(&mut self) {
        let buffer = self.buffer();
        let Some(last) = buffer.selections.last() else { return };
        let (line, _) = buffer.position(last.range().1);
        let rows = &self.paint.rows;
        let row = self.row_of_line(rows, line).unwrap_or(0) as f32;
        let top = row * LINE_HEIGHT;
        let height = f32::from(self.viewport.height);
        let y = f32::from(self.scroll.y);
        if top < y {
            self.scroll = point(self.scroll.x, px((top - LINE_HEIGHT).max(0.0)));
            self.refresh();
        } else if top + LINE_HEIGHT > y + height {
            self.scroll = point(self.scroll.x, px((top + LINE_HEIGHT - height + LINE_HEIGHT).max(0.0)));
            self.refresh();
        }
    }

    pub fn reveal(&mut self, index: usize) {
        self.set_caret(index, false);
    }

    // ---- search ------------------------------------------------------------

    pub fn find_query_changed(&mut self) {
        if !self.find.visible {
            if !self.find.matches.is_empty() {
                self.find.matches.clear();
                self.refresh();
            }
            return;
        }
        let text = self.buffer().text();
        let query = self.find.query.clone();
        self.find.matches.clear();
        if !query.is_empty() {
            let mut offset = 0;
            while let Some(found) = text[offset..].find(&query) {
                let byte_start = offset + found;
                let char_start = text[..byte_start].chars().count();
                let char_end = char_start + query.chars().count();
                self.find.matches.push((char_start, char_end));
                offset = byte_start + query.len().max(1);
                if self.find.matches.len() > 5000 {
                    break;
                }
            }
        }
        self.find.current = 0;
        self.update_find();
    }

    fn update_find(&mut self) {
        if !self.find.visible {
            self.find.matches.clear();
        }
        self.refresh();
    }

    pub fn find_next(&mut self, forward: bool) {
        if self.find.matches.is_empty() {
            return;
        }
        let count = self.find.matches.len();
        self.find.current = if forward {
            (self.find.current + 1) % count
        } else {
            (self.find.current + count - 1) % count
        };
        let (from, to) = self.find.matches[self.find.current];
        self.set_selection(from, to);
        self.refresh();
    }

    pub fn replace_current(&mut self) {
        if self.find.matches.is_empty() {
            return;
        }
        let (from, to) = self.find.matches[self.find.current.min(self.find.matches.len() - 1)];
        let replacement = self.find.replacement.clone();
        let buffer = self.buffer_mut();
        buffer.selections = vec![Selection { anchor: from, head: to }];
        buffer.insert(&replacement);
        self.find_query_changed();
    }

    pub fn replace_all(&mut self) {
        let matches = self.find.matches.clone();
        if matches.is_empty() {
            return;
        }
        let replacement = self.find.replacement.clone();
        let buffer = self.buffer_mut();
        for (from, to) in matches.into_iter().rev() {
            buffer.rope.remove(from..to);
            buffer.rope.insert(from, &replacement);
        }
        buffer.dirty = true;
        self.find_query_changed();
        self.refresh();
    }

    // ---- diagnostics -------------------------------------------------------

    pub fn set_diagnostics(&mut self, diagnostics: Vec<Diagnostic>) {
        self.diagnostics = diagnostics;
        self.refresh();
    }

    pub fn switch_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.refresh();
    }
}

impl PaintDoc {
    pub fn empty(theme: Theme) -> Self {
        Self {
            rope: Rope::new(),
            spans: Arc::new(vec![Vec::new()]),
            rows: vec![Row { line: 0, hidden_end: None }],
            selections: Vec::new(),
            scroll: point(px(0.), px(0.)),
            folds: Vec::new(),
            diagnostics: Vec::new(),
            find_matches: Vec::new(),
            find_current: None,
            toggles: Vec::new(),
            theme,
            font_size: px(FONT_SIZE),
            line_height: px(LINE_HEIGHT),
            advance: px(7.5),
            gutter: px(44.),
            dim_caret: false,
        }
    }

    pub fn line_text(&self, line: usize) -> String {
        if line >= self.rope.len_lines() {
            return String::new();
        }
        let slice = self.rope.line(line);
        let mut text = slice.to_string();
        if text.ends_with('\n') {
            text.pop();
        }
        text
    }

    pub fn position(&self, index: usize) -> (usize, usize) {
        let index = index.min(self.rope.len_chars());
        let line = self.rope.char_to_line(index);
        (line, index - self.rope.line_to_char(line))
    }
}

/// Coloured text runs for one line.
pub fn runs_for(doc: &PaintDoc, line: usize, text: &str) -> Vec<TextRun> {
    let font = font("Menlo").clone();
    let spans = doc.spans.get(line).cloned().unwrap_or_default();
    let mut runs: Vec<TextRun> = Vec::new();
    let mut covered = 0usize;
    for span in spans {
        if span.start > covered {
            runs.push(TextRun {
                len: span.start - covered,
                font: font.clone(),
                color: doc.theme.text,
                background_color: None,
                underline: None,
                strikethrough: None,
            });
            covered = span.start;
        }
        if span.end <= covered {
            continue;
        }
        let len = span.end.min(text.len()).saturating_sub(covered);
        if len == 0 {
            continue;
        }
        runs.push(TextRun {
            len,
            font: font.clone(),
            color: doc.theme.color_for(span.kind),
            background_color: None,
            underline: None,
            strikethrough: None,
        });
        covered += len;
    }
    if covered < text.len() {
        runs.push(TextRun {
            len: text.len() - covered,
            font: font.clone(),
            color: doc.theme.text,
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }
    if runs.is_empty() {
        runs.push(TextRun {
            len: 0,
            font,
            color: doc.theme.text,
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }
    runs
}

struct PreparedRow {
    line: usize,
    y: Pixels,
    shaped: gpui::ShapedLine,
    gutter: gpui::ShapedLine,
}

/// Build the editor view. Painting uses the monospace advance, so cursors,
/// selections and hit testing all share one geometry.
pub fn element(doc: Arc<PaintDoc>, origin: Arc<Mutex<Point<Pixels>>>) -> impl IntoElement {
    let prepaint_doc = doc.clone();
    let paint_doc = doc.clone();
    canvas(
        move |bounds, window, _cx| {
            let paint_doc = &prepaint_doc;
            if let Ok(mut guard) = origin.lock() {
                *guard = bounds.origin;
            }
            let line_height = paint_doc.line_height;
            let scroll_y = f32::from(paint_doc.scroll.y);
            let first = (scroll_y / f32::from(line_height)).floor().max(0.0) as usize;
            let visible = (f32::from(bounds.size.height) / f32::from(line_height)).ceil() as usize + 2;
            let mut rows: Vec<PreparedRow> = Vec::new();
            let gutter = f32::from(paint_doc.gutter);
            for row_index in first..(first + visible).min(paint_doc.rows.len()) {
                let row = &paint_doc.rows[row_index];
                let mut text = paint_doc.line_text(row.line);
                if let Some(end) = row.hidden_end {
                    text.push_str(&format!("  … {}", end + 1 - row.line));
                }
                let runs = runs_for(&paint_doc, row.line, &text);
                let shaped = window.text_system().shape_line(
                    text.clone().into(),
                    paint_doc.font_size,
                    &runs,
                    None,
                );
                let number = format!("{}", row.line + 1);
                let gutter_runs = vec![TextRun {
                    len: number.len(),
                    font: font("Menlo").clone(),
                    color: paint_doc.theme.dim,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }];
                let gutter_line = window.text_system().shape_line(
                    number.into(),
                    paint_doc.font_size,
                    &gutter_runs,
                    None,
                );
                let y = px(row_index as f32 * f32::from(line_height) - scroll_y);
                rows.push(PreparedRow { line: row.line, y, shaped, gutter: gutter_line });
            }
            let _ = gutter;
            rows
        },
        move |bounds, rows, window, cx| {
            let doc = &paint_doc;
            let line_height = f32::from(doc.line_height);
            let advance = f32::from(doc.advance);
            let gutter = f32::from(doc.gutter);
            let text_x = gutter + TEXT_PAD - f32::from(doc.scroll.x);

            // Background and gutter.
            window.paint_quad(fill(bounds, doc.theme.bg));
            window.paint_quad(fill(
                Bounds::new(
                    bounds.origin,
                    size(px(gutter), bounds.size.height),
                ),
                doc.theme.bg_gutter,
            ));

            // Error marks in the gutter, so a problem is visible at a glance.
            for diagnostic in &doc.diagnostics {
                if let Some(row) = rows.iter().find(|r| r.line == diagnostic.line) {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(
                                bounds.origin.x + px(4.0),
                                bounds.origin.y + row.y + doc.line_height - px(7.0),
                            ),
                            size(px(5.0), px(5.0)),
                        ),
                        doc.theme.error,
                    ));
                }
            }

            // Current line.
            if let Some(selection) = doc.selections.last() {
                let (line, _) = doc.position(selection.head);
                if let Some(row) = rows.iter().find(|r| r.line == line) {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(bounds.origin.x, bounds.origin.y + row.y),
                            size(bounds.size.width, doc.line_height),
                        ),
                        doc.theme.bg_current_line,
                    ));
                }
            }

            // Search matches.
            for (index, (from, to)) in doc.find_matches.iter().enumerate() {
                let (line, start_column) = doc.position(*from);
                let (_, end_column) = doc.position(*to);
                if let Some(row) = rows.iter().find(|r| r.line == line) {
                    let color = if doc.find_current == Some((*from, *to)) {
                        doc.theme.find_current
                    } else {
                        doc.theme.find_match
                    };
                    window.paint_quad(fill(
                        Bounds::new(
                            point(
                                bounds.origin.x + px(text_x + start_column as f32 * advance),
                                bounds.origin.y + row.y,
                            ),
                            size(px((end_column - start_column) as f32 * advance), doc.line_height),
                        ),
                        color,
                    ));
                    let _ = index;
                }
            }

            // Selections.
            for selection in &doc.selections {
                let (from, to) = if selection.anchor <= selection.head {
                    (selection.anchor, selection.head)
                } else {
                    (selection.head, selection.anchor)
                };
                if from == to {
                    continue;
                }
                let (start_line, start_column) = doc.position(from);
                let (end_line, end_column) = doc.position(to);
                for row in rows.iter() {
                    if row.line < start_line || row.line > end_line {
                        continue;
                    }
                    let (x0, x1) = if start_line == end_line {
                        (start_column, end_column)
                    } else if row.line == start_line {
                        (start_column, doc.line_text(row.line).chars().count())
                    } else if row.line == end_line {
                        (0, end_column)
                    } else {
                        (0, doc.line_text(row.line).chars().count() + 1)
                    };
                    let x = bounds.origin.x + px(text_x + x0 as f32 * advance);
                    let width = ((x1 - x0) as f32 * advance).max(2.0);
                    window.paint_quad(fill(
                        Bounds::new(point(x, bounds.origin.y + row.y), size(px(width), doc.line_height)),
                        doc.theme.bg_selection,
                    ));
                }
            }

            // Text.
            for row in rows.iter() {
                row.shaped
                    .paint(
                        point(bounds.origin.x + px(text_x), bounds.origin.y + row.y),
                        doc.line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    )
                    .ok();
                let number_width = row.gutter.width();
                row.gutter
                    .paint(
                        point(
                            bounds.origin.x + px(gutter - 8.0 - f32::from(number_width)),
                            bounds.origin.y + row.y,
                        ),
                        doc.line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    )
                    .ok();
            }

            // Fold markers.
            for line in &doc.toggles {
                if let Some(row) = rows.iter().find(|r| r.line == *line) {
                    let folded = doc.folds.iter().any(|f| f.start == *line);
                    let marker = if folded { "▸" } else { "▾" };
                    let runs = vec![TextRun {
                        len: marker.len(),
                        font: font("Menlo").clone(),
                        color: doc.theme.dim,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    }];
                    let shaped = window.text_system().shape_line(
                        marker.into(),
                        doc.font_size,
                        &runs,
                        None,
                    );
                    shaped
                        .paint(
                            point(bounds.origin.x + px(3.0), bounds.origin.y + row.y),
                            doc.line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        )
                        .ok();
                }
            }

            // Diagnostics: a thin red underline under the reported range.
            for diagnostic in &doc.diagnostics {
                if let Some(row) = rows.iter().find(|r| r.line == diagnostic.line) {
                    let x = bounds.origin.x + px(text_x + diagnostic.start as f32 * advance);
                    let width = (((diagnostic.end.saturating_sub(diagnostic.start)).max(1)) as f32 * advance)
                        .max(6.0);
                    window.paint_quad(fill(
                        Bounds::new(
                            point(x, bounds.origin.y + row.y + doc.line_height - px(2.0)),
                            size(px(width), px(1.5)),
                        ),
                        doc.theme.error,
                    ));
                }
            }

            // Carets.
            if !doc.dim_caret {
                for selection in &doc.selections {
                    let (line, column) = doc.position(selection.head);
                    if let Some(row) = rows.iter().find(|r| r.line == line) {
                        let x = bounds.origin.x + px(text_x + column as f32 * advance);
                        window.paint_quad(fill(
                            Bounds::new(
                                point(x, bounds.origin.y + row.y + px(2.0)),
                                size(px(1.5), px(line_height - 4.0)),
                            ),
                            doc.theme.caret,
                        ));
                    }
                }
            }
        },
    )
    .size_full()
}

/// Hit testing helper used by the mouse handlers.
pub fn index_at(doc: &PaintDoc, position: Point<Pixels>) -> usize {
    let advance = f32::from(doc.advance);
    let line_height = f32::from(doc.line_height);
    let gutter = f32::from(doc.gutter);
    let x = f32::from(position.x) - gutter - TEXT_PAD + f32::from(doc.scroll.x);
    let y = f32::from(position.y) + f32::from(doc.scroll.y);
    let row_index = (y / line_height).max(0.0) as usize;
    let line = doc
        .rows
        .get(row_index)
        .map(|r| r.line)
        .unwrap_or_else(|| doc.rows.last().map(|r| r.line).unwrap_or(0));
    let column = ((x / advance).round().max(0.0)) as usize;
    let start = if line < doc.rope.len_lines() {
        doc.rope.line_to_char(line)
    } else {
        doc.rope.len_chars()
    };
    let length = doc.line_text(line).chars().count();
    start + column.min(length)
}

