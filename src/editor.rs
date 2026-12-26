//! The code editor: buffer, cursors, input, and painting.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::*;
use ropey::Rope;

use crate::buffer::{Buffer, Sel};
use crate::ir::Diagnostic;
use crate::swift::{Highlight, Span, SwiftDoc};
use crate::theme::{highlight_color, Theme};

pub struct Metrics {
    pub text_origin: Point<Pixels>,
    pub char_width: f32,
    pub line_height: f32,
    pub viewport_height: f32,
    pub viewport_width: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        Metrics {
            text_origin: point(px(0.), px(0.)),
            char_width: 7.2,
            line_height: 20.0,
            viewport_height: 600.0,
            viewport_width: 800.0,
        }
    }
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub rope: Rope,
    pub spans: Arc<Vec<Span>>,
    pub selections: Vec<Sel>,
    pub primary: usize,
    pub scroll_y: f32,
    pub scroll_x: f32,
    pub display_lines: Arc<Vec<usize>>,
    pub collapsed: Arc<BTreeSet<usize>>,
    pub current_line: usize,
    pub diagnostics: Arc<Vec<Diagnostic>>,
}

#[derive(Clone, Debug)]
pub struct CompletionItem {
    pub label: String,
    pub detail: String,
    pub insert_text: String,
}

pub struct SearchState {
    pub query: String,
    pub replace: String,
    pub matches: Vec<(usize, usize)>,
    pub index: Option<usize>,
    pub case_sensitive: bool,
    pub field: SearchField,
}

#[derive(PartialEq, Clone, Copy)]
pub enum SearchField {
    Query,
    Replace,
}

pub struct Editor {
    pub buffer: Buffer,
    pub selections: Vec<Sel>,
    pub primary: usize,
    pub scroll_y: f32,
    pub scroll_x: f32,
    pub doc: SwiftDoc,
    pub spans: Arc<Vec<Span>>,
    pub diagnostics: Arc<Vec<Diagnostic>>,
    pub diagnostic_line: Option<usize>,
    pub collapsed: BTreeSet<usize>,
    pub fold_ranges: Vec<(usize, usize, usize)>,
    pub focus_handle: FocusHandle,
    pub metrics: Rc<RefCell<Metrics>>,
    pub search: Option<SearchState>,
    pub completions: Option<Vec<CompletionItem>>,
    pub completion_index: usize,
    pub hover: Option<String>,
    pub show_diagnostics: bool,
    pub last_parse_ms: f64,
    pub last_highlight_ms: f64,
    pub caret_visible: bool,
    pub indent_hint: Option<String>,
    pub sticky_target: Option<usize>,
    pub name: String,
    pub parse_epoch: u64,
    pub theme: Theme,
    pub dragging: bool,
}

impl Editor {
    pub fn new(path: Option<PathBuf>, text: &str, cx: &mut Context<Self>) -> Self {
        let name = path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled.swift".to_string());
        let mut doc = SwiftDoc::new();
        let t0 = std::time::Instant::now();
        doc.parse(text);
        let parse_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = std::time::Instant::now();
        let spans = doc.highlight(text, usize::MAX);
        let hl_ms = t1.elapsed().as_secs_f64() * 1000.0;
        let buffer = Buffer::from_text(text, path);
        let mut editor = Editor {
            buffer,
            selections: vec![Sel::caret(0)],
            primary: 0,
            scroll_y: 0.0,
            scroll_x: 0.0,
            fold_ranges: doc.fold_ranges(text),
            collapsed: BTreeSet::new(),
            doc,
            spans: Arc::new(spans),
            diagnostics: Arc::new(Vec::new()),
            diagnostic_line: None,
            focus_handle: cx.focus_handle(),
            metrics: Rc::new(RefCell::new(Metrics::default())),
            search: None,
            completions: None,
            completion_index: 0,
            hover: None,
            show_diagnostics: true,
            last_parse_ms: parse_ms,
            last_highlight_ms: hl_ms,
            caret_visible: true,
            indent_hint: None,
            sticky_target: None,
            name,
            parse_epoch: 0,
            theme: Theme::light(),
            dragging: false,
        };
        editor.rebuild_folds();
        editor
    }

    pub fn text(&self) -> String {
        self.buffer.text()
    }

    pub fn primary_sel(&self) -> Sel {
        self.selections[self.primary.min(self.selections.len() - 1)]
    }

    pub fn current_line(&self) -> usize {
        self.buffer.line_of_char(self.primary_sel().head)
    }

    pub fn rebuild_folds(&mut self) {
        self.fold_ranges = self.doc.fold_ranges(&self.buffer.text());
    }

    /// Buffer lines currently visible after folding.
    pub fn display_lines(&self) -> Vec<usize> {
        let count = self.buffer.line_count();
        let mut out = Vec::with_capacity(count);
        let mut skip_until: Option<usize> = None;
        for line in 0..count {
            if let Some(until) = skip_until {
                if line <= until {
                    continue;
                }
                skip_until = None;
            }
            out.push(line);
            if self.collapsed.contains(&line) {
                if let Some(end) = self.fold_end_line(line) {
                    if end > line {
                        skip_until = Some(end);
                    }
                }
            }
        }
        out
    }

    pub fn fold_end_line(&self, start: usize) -> Option<usize> {
        let byte = self.buffer.line_start(start);
        self.fold_ranges
            .iter()
            .filter(|(s, _, _)| *s == start)
            .map(|(s, _, end)| {
                let _ = s;
                let end_char = self.byte_to_char(*end);
                self.buffer.line_of_char(end_char)
            })
            .max()
    }

    pub fn toggle_fold(&mut self, line: usize) {
        if self.collapsed.contains(&line) {
            self.collapsed.remove(&line);
        } else if self.fold_end_line(line).map(|e| e > line).unwrap_or(false) {
            self.collapsed.insert(line);
        }
    }

    pub fn fold_all(&mut self) {
        let starts: Vec<usize> = self.fold_ranges.iter().map(|(s, _, _)| *s).collect();
        for s in starts {
            if self.fold_end_line(s).map(|e| e > s).unwrap_or(false) {
                self.collapsed.insert(s);
            }
        }
    }

    pub fn unfold_all(&mut self) {
        self.collapsed.clear();
    }

    fn byte_to_char(&self, byte: usize) -> usize {
        self.buffer.rope.byte_to_char(byte.min(self.buffer.rope.len_bytes()))
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            rope: self.buffer.rope.clone(),
            spans: self.spans.clone(),
            selections: self.selections.clone(),
            primary: self.primary,
            scroll_y: self.scroll_y,
            scroll_x: self.scroll_x,
            display_lines: Arc::new(self.display_lines()),
            collapsed: Arc::new(self.collapsed.clone()),
            current_line: self.current_line(),
            diagnostics: self.diagnostics.clone(),
        }
    }

    // MARK: editing

    pub fn insert_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let mut sels = self.selections.clone();
        sels.sort_by_key(|s| s.start());
        // apply from the end so earlier positions stay valid
        for sel in sels.iter().rev() {
            let range = sel.start()..sel.end();
            self.buffer.replace_range(range, text, &self.selections, self.primary);
        }
        let mut shift = 0i64;
        let mut new_sels = Vec::new();
        for sel in sels.iter() {
            let removed = (sel.end() - sel.start()) as i64;
            let inserted = text.chars().count() as i64;
            let pos = (sel.start() as i64 + shift + inserted) as usize;
            shift += inserted - removed;
            new_sels.push(Sel::caret(pos));
        }
        self.selections = new_sels;
        self.primary = self.selections.len() - 1;
        self.after_edit(cx);
    }

    pub fn after_edit(&mut self, cx: &mut Context<Self>) {
        self.clamp_selections();
        self.ensure_caret_visible();
        cx.notify();
        // parse now (fast, incremental) and refresh folds; highlighting is debounced by the app
        let text = self.buffer.text();
        self.doc.parse(&text);
        self.last_parse_ms = 0.0;
        self.rebuild_folds();
        self.spans = Arc::new(self.doc.highlight(&text, usize::MAX));
    }

    pub fn clamp_selections(&mut self) {
        let len = self.buffer.len_chars();
        for sel in &mut self.selections {
            sel.anchor = sel.anchor.min(len);
            sel.head = sel.head.min(len);
        }
        if self.selections.is_empty() {
            self.selections.push(Sel::caret(0));
        }
        self.primary = self.primary.min(self.selections.len() - 1);
    }

    pub fn set_caret(&mut self, pos: usize, extend: bool, cx: &mut Context<Self>) {
        if extend {
            self.selections[self.primary].head = pos;
        } else {
            self.selections = vec![Sel::caret(pos)];
            self.primary = 0;
        }
        self.ensure_caret_visible();
        cx.notify();
    }

    pub fn move_caret(&mut self, pos: usize, extend: bool, cx: &mut Context<Self>) {
        self.set_caret(pos, extend, cx);
    }

    pub fn ensure_caret_visible(&mut self) {
        let line = self.current_line();
        let display = self.display_lines();
        let row = display.iter().position(|l| *l == line).unwrap_or(0) as f32;
        let metrics = self.metrics.borrow();
        let lh = metrics.line_height;
        let visible = metrics.viewport_height;
        drop(metrics);
        let top = self.scroll_y / lh;
        let rows_visible = (visible / lh).max(1.0);
        if row < top {
            self.scroll_y = row * lh;
        } else if row + 1.5 > top + rows_visible {
            self.scroll_y = ((row + 1.5) - rows_visible) * lh;
        }
        self.scroll_y = self.scroll_y.max(0.0);
    }

    pub fn lh(&self) -> f32 {
        self.metrics.borrow().line_height
    }

    pub fn char_width(&self) -> f32 {
        self.metrics.borrow().char_width
    }

    pub fn visible_rows(&self) -> f32 {
        (self.metrics.borrow().viewport_height / self.lh()).max(1.0)
    }

    pub fn scroll_by(&mut self, dy: f32, dx: f32, cx: &mut Context<Self>) {
        let max = (self.buffer.line_count() as f32 * self.lh() - self.metrics.borrow().viewport_height).max(0.0);
        self.scroll_y = (self.scroll_y + dy).clamp(0.0, max);
        self.scroll_x = (self.scroll_x + dx).max(0.0);
        cx.notify();
    }

    // MARK: selection helpers

    pub fn selection_text(&self) -> String {
        let sel = self.primary_sel();
        if sel.is_empty() {
            return String::new();
        }
        self.buffer
            .rope
            .slice(sel.start()..sel.end())
            .to_string()
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let len = self.buffer.len_chars();
        self.selections = vec![Sel {
            anchor: 0,
            head: len,
        }];
        self.primary = 0;
        cx.notify();
    }

    pub fn add_cursor_at(&mut self, pos: usize) {
        self.selections.push(Sel::caret(pos));
    }

    pub fn add_next_occurrence(&mut self, cx: &mut Context<Self>) {
        let sel = self.primary_sel();
        let (start, end) = if sel.is_empty() {
            self.buffer.word_at(sel.head)
        } else {
            (sel.start(), sel.end())
        };
        if start == end {
            return;
        }
        self.selections[self.primary] = Sel { anchor: start, head: end };
        let needle: String = self.buffer.rope.slice(start..end).to_string();
        let matches = self.buffer.find_all(&needle, true, 500);
        let existing: Vec<usize> = self.selections.iter().map(|s| s.start()).collect();
        if let Some((s, e)) = matches.iter().find(|(s, _)| !existing.contains(s)) {
            self.selections.push(Sel { anchor: *s, head: *e });
            self.primary = self.selections.len() - 1;
        }
        cx.notify();
    }

    // MARK: search

    pub fn open_search(&mut self, replace: bool, cx: &mut Context<Self>) {
        self.search = Some(SearchState {
            query: String::new(),
            replace: String::new(),
            matches: Vec::new(),
            index: None,
            case_sensitive: false,
            field: if replace { SearchField::Replace } else { SearchField::Query },
        });
        cx.notify();
    }

    pub fn close_search(&mut self, cx: &mut Context<Self>) {
        self.search = None;
        cx.notify();
    }

    pub fn update_search(&mut self, cx: &mut Context<Self>) {
        let caret = self.primary_sel().head;
        if let Some(search) = &mut self.search {
            search.matches = self
                .buffer
                .find_all(&search.query.clone(), search.case_sensitive, 5000);
            if !search.matches.is_empty() {
                let idx = search
                    .matches
                    .iter()
                    .position(|(_, e)| *e > caret)
                    .unwrap_or(0);
                search.index = Some(idx);
            } else {
                search.index = None;
            }
        }
        cx.notify();
    }

    pub fn search_next(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(search) = &mut self.search {
            if search.matches.is_empty() {
                return;
            }
            let len = search.matches.len();
            let idx = search.index.unwrap_or(0);
            let next = if forward {
                (idx + 1) % len
            } else {
                (idx + len - 1) % len
            };
            search.index = Some(next);
            let (s, e) = search.matches[next];
            self.selections = vec![Sel { anchor: s, head: e }];
            self.primary = 0;
            self.ensure_caret_visible();
        }
        cx.notify();
    }

    pub fn replace_current(&mut self, cx: &mut Context<Self>) {
        let (s, e, text) = match &self.search {
            Some(search) => match search.index.and_then(|i| search.matches.get(i)) {
                Some((s, e)) => (*s, *e, search.replace.clone()),
                None => return,
            },
            None => return,
        };
        self.buffer.replace_range(s..e, &text, &self.selections, self.primary);
        let new_pos = s + text.chars().count();
        self.selections = vec![Sel::caret(new_pos)];
        self.primary = 0;
        self.whole_search_update(cx);
    }

    fn whole_search_update(&mut self, cx: &mut Context<Self>) {
        let text = self.buffer.text();
        self.doc.parse(&text);
        self.spans = Arc::new(self.doc.highlight(&text, usize::MAX));
        self.rebuild_folds();
        self.update_search(cx);
        cx.notify();
    }

    pub fn replace_all(&mut self, cx: &mut Context<Self>) {
        let (matches, replace_with) = match &self.search {
            Some(s) => (s.matches.clone(), s.replace.clone()),
            None => return,
        };
        if matches.is_empty() {
            return;
        }
        for (s, e) in matches.iter().rev() {
            self.buffer.replace_range(*s..*e, &replace_with, &self.selections, self.primary);
        }
        self.whole_search_update(cx);
    }

    // MARK: typing helpers

    pub fn auto_pairs(&mut self, ch: &str, cx: &mut Context<Self>) -> bool {
        let pair = match ch {
            "(" => Some(")"),
            "[" => Some("]"),
            "{" => Some("}"),
            "\"" => Some("\""),
            _ => None,
        };
        let insert = if let Some(close) = pair {
            let sel = self.primary_sel();
            if !sel.is_empty() {
                let selected: String = self.buffer.rope.slice(sel.start()..sel.end()).to_string();
                self.insert_text(&format!("{ch}{selected}{close}"), cx);
                return true;
            }
            format!("{ch}{close}")
        } else {
            return false;
        };
        self.insert_text(&insert, cx);
        // place caret between the pair
        if let Some(sel) = self.selections.last_mut() {
            sel.head -= 1;
            sel.anchor -= 1;
        }
        cx.notify();
        true
    }

    pub fn newline(&mut self, cx: &mut Context<Self>) {
        // find the line indentation, and add one level after an opening brace
        let caret = self.primary_sel().head;
        let line = self.buffer.line_of_char(caret);
        let line_text = self.buffer.line_text(line);
        let indent: String = line_text
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        let trimmed: String = line_text.trim().to_string();
        let opens = trimmed.ends_with('{') || trimmed.ends_with('(') || trimmed.ends_with('[');
        let unit = self.buffer.indent_unit();
        let extra = if opens {
            unit.to_string()
        } else {
            String::new()
        };
        let closes_next = {
            let next_start = caret;
            let rest: String = self.buffer.rope.slice(next_start..self.buffer.len_chars()).to_string();
            let rest = rest.trim_start();
            rest.starts_with('}') || rest.starts_with(')') || rest.starts_with(']')
        };
        let insert = if opens && closes_next {
            format!("\n{indent}{extra}\n{indent}")
        } else {
            format!("\n{indent}{extra}")
        };
        self.insert_text(&insert, cx);
        if opens && closes_next {
            let caret = self.primary_sel().head;
            let up = format!("\n{indent}");
            let pos = caret - up.chars().count();
            self.selections = vec![Sel::caret(pos)];
            self.primary = 0;
            cx.notify();
        }
    }

    pub fn backspace(&mut self, cx: &mut Context<Self>) {
        let sel = self.primary_sel();
        if !sel.is_empty() {
            self.delete_selections(cx);
            return;
        }
        if sel.head == 0 {
            return;
        }
        // delete an empty pair in one step
        let before: String = if sel.head >= 1 {
            self.buffer.rope.slice(sel.head - 1..sel.head).to_string()
        } else {
            String::new()
        };
        let after: String = if sel.head < self.buffer.len_chars() {
            self.buffer.rope.slice(sel.head..sel.head + 1).to_string()
        } else {
            String::new()
        };
        let paired = matches!(
            (before.as_str(), after.as_str()),
            ("(", ")") | ("[", "]") | ("{", "}") | ("\"", "\"")
        );
        let range = if paired {
            sel.head - 1..sel.head + 1
        } else {
            sel.head - 1..sel.head
        };
        self.buffer.remove(range, &self.selections, self.primary);
        let mut s = sel;
        s.head -= 1;
        s.anchor = s.head;
        self.selections[self.primary] = s;
        self.after_edit(cx);
    }

    pub fn delete_forward(&mut self, cx: &mut Context<Self>) {
        let sel = self.primary_sel();
        if !sel.is_empty() {
            self.delete_selections(cx);
            return;
        }
        if sel.head >= self.buffer.len_chars() {
            return;
        }
        self.buffer
            .remove(sel.head..sel.head + 1, &self.selections, self.primary);
        self.after_edit(cx);
    }

    fn delete_selections(&mut self, cx: &mut Context<Self>) {
        let mut sels = self.selections.clone();
        sels.sort_by_key(|s| s.start());
        for sel in sels.iter().rev() {
            if sel.start() != sel.end() {
                self.buffer
                    .remove(sel.start()..sel.end(), &self.selections, self.primary);
            }
        }
        self.selections = vec![Sel::caret(sels[0].start())];
        self.primary = 0;
        self.after_edit(cx);
    }

    pub fn indent_lines(&mut self, outdent: bool, cx: &mut Context<Self>) {
        let unit = self.buffer.indent_unit().to_string();
        let sel = self.primary_sel();
        let start_line = self.buffer.line_of_char(sel.start());
        let end_line = self.buffer.line_of_char(sel.end());
        let mut sels_new = Vec::new();
        for line in (start_line..=end_line).rev() {
            let line_start = self.buffer.line_start(line);
            let len = self.buffer.line_len(line);
            if outdent {
                let text = self.buffer.line_text(line);
                let remove = if text.starts_with('\t') {
                    1
                } else {
                    text.chars().take_while(|c| *c == ' ').count().min(4)
                };
                if remove > 0 {
                    self.buffer
                        .remove(line_start..line_start + remove, &self.selections, self.primary);
                }
            } else if len > 0 || line < self.buffer.line_count() - 1 {
                self.buffer
                    .insert(line_start, &unit, &self.selections, self.primary);
            }
        }
        let delta = if outdent { -4 } else { 4 };
        for s in [start_line, end_line] {
            let pos = self.buffer.char_of_line_col(s, 0);
            sels_new.push(pos);
        }
        let anchor = self.buffer.line_start(start_line);
        let head = self.buffer.line_start(end_line) + self.buffer.line_len(end_line);
        let _ = delta;
        self.selections = vec![Sel { anchor, head }];
        self.primary = 0;
        self.after_edit(cx);
    }

    // MARK: undo

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some((sels, primary)) = self.buffer.undo() {
            self.selections = sels;
            self.primary = primary;
            self.after_edit(cx);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some((sels, primary)) = self.buffer.redo() {
            self.selections = sels;
            self.primary = primary;
            self.after_edit(cx);
        }
    }

    pub fn save(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(path) = self.buffer.path.clone() else {
            return false;
        };
        if std::fs::write(&path, self.buffer.text()).is_ok() {
            self.buffer.dirty = false;
            cx.notify();
            true
        } else {
            false
        }
    }


}

// MARK: - Painting

fn quad_fill(bounds: Bounds<Pixels>, color: Hsla) -> PaintQuad {
    quad(
        bounds,
        Corners::default(),
        color,
        Edges::default(),
        transparent_black(),
        BorderStyle::Solid,
    )
}

fn font_family_name() -> SharedString {
    SharedString::from("SF Mono")
}

struct Prepaint {
    gutter: f32,
    char_w: f32,
    lh: f32,
    text_origin: Point<Pixels>,
}

fn gutter_width(lines: usize) -> f32 {
    let digits = lines.to_string().len().max(3) as f32;
    digits * 7.6 + 20.0
}

fn text_run(len: usize, color: Hsla) -> TextRun {
    TextRun {
        len,
        font: Font {
            family: font_family_name(),
            ..Default::default()
        },
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

impl Editor {
    pub fn position_for_point(&self, p: Point<Pixels>) -> usize {
        let m = self.metrics.borrow();
        let lh = m.line_height;
        let char_w = m.char_width;
        let origin = m.text_origin;
        let display = self.display_lines();
        let y = p.y.as_f32() - origin.y.as_f32() + self.scroll_y;
        let row = (y / lh).floor().max(0.0) as usize;
        let line = *display.get(row).unwrap_or(display.last().unwrap_or(&0));
        let x = p.x.as_f32() - origin.x.as_f32() + self.scroll_x;
        let col = ((x / char_w).round()).max(0.0) as usize;
        let len = self.buffer.line_len(line);
        self.buffer.char_of_line_col(line, col.min(len))
    }

    pub fn build_canvas(
        &self,
        snapshot: Arc<Snapshot>,
        metrics: Rc<RefCell<Metrics>>,
        theme: Theme,
    ) -> impl IntoElement {
        let snap_for_prepaint = snapshot.clone();
        canvas(
            move |bounds, window, _cx| {
                let snapshot = &snap_for_prepaint;
                let shaped = window
                    .text_system()
                    .shape_line(SharedString::from("M"), theme.font_size(), &[], None);
                let char_w = shaped.width().as_f32();
                let lh = theme.line_height().as_f32();
                let gutter = gutter_width(snapshot.rope.len_lines());
                let text_origin = point(bounds.origin.x + px(gutter), bounds.origin.y);
                {
                    let mut m = metrics.borrow_mut();
                    m.text_origin = text_origin;
                    m.char_width = char_w;
                    m.line_height = lh;
                    m.viewport_height = bounds.size.height.as_f32();
                    m.viewport_width = bounds.size.width.as_f32().max(100.0);
                }
                Prepaint {
                    gutter,
                    char_w,
                    lh,
                    text_origin,
                }
            },
            move |bounds, prep, window, cx| {
                paint_editor(&snapshot, &theme, &prep, bounds, window, cx);
            },
        )
        .size_full()
    }
}

fn paint_editor(
    snapshot: &Snapshot,
    theme: &Theme,
    prep: &Prepaint,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let lh = prep.lh;
    let char_w = prep.char_w;
    let lines = &snapshot.display_lines;
    let first_row = (snapshot.scroll_y / lh).floor().max(0.0) as usize;
    let rows_visible = (bounds.size.height.as_f32() / lh).ceil() as usize + 1;
    let gutter = prep.gutter;
    let text_x = prep.text_origin.x;
    let size = theme.font_size();

    // gutter
    window.paint_quad(quad_fill(
        Bounds::new(bounds.origin, size_(px(gutter), bounds.size.height)),
        theme.bg_raised,
    ));
    // gutter separator
    window.paint_quad(quad_fill(
        Bounds::new(
            point(bounds.origin.x + px(gutter), bounds.origin.y),
            size_(px(1.0), bounds.size.height),
        ),
        theme.border,
    ));

    let row_y = |row: usize| bounds.origin.y + px(row as f32 * lh) - px(snapshot.scroll_y);

    // current line highlight
    if let Some(row) = lines.iter().position(|l| *l == snapshot.current_line) {
        window.paint_quad(quad_fill(
            Bounds::new(
                point(bounds.origin.x + px(gutter), row_y(row)),
                size_(bounds.size.width, px(lh)),
            ),
            theme.current_line,
        ));
    }

    // text
    for r in 0..rows_visible {
        let row = first_row + r;
        let Some(&line) = lines.get(row) else { break };
        let text = snapshot.rope.line(line).to_string();
        let text = text.trim_end_matches(['\n', '\r']);
        let byte_start = snapshot.rope.line_to_byte(line);

        // highlight runs
        let mut runs: Vec<TextRun> = Vec::new();
        let mut current: Option<Highlight> = None;
        let mut len = 0usize;
        for (idx, ch) in text.char_indices() {
            let abs = byte_start + idx;
            let kind = snapshot
                .spans
                .iter()
                .find(|s| abs >= s.start && abs < s.end)
                .map(|s| s.kind);
            if kind != current && len > 0 {
                let color = current.map(|k| highlight_color(theme, k)).unwrap_or(theme.text);
                runs.push(text_run(len, color));
                len = 0;
            }
            current = kind;
            len += ch.len_utf8();
        }
        if len > 0 {
            let color = current.map(|k| highlight_color(theme, k)).unwrap_or(theme.text);
            runs.push(text_run(len, color));
        }
        if runs.is_empty() {
            runs.push(text_run(0, theme.text));
        }

        // selections
        let line_start_char = snapshot.rope.line_to_char(line);
        let line_len = text.chars().count();
        for (sel_idx, sel) in snapshot.selections.iter().enumerate() {
            if sel.is_empty() {
                continue;
            }
            let s = sel.start().max(line_start_char);
            let e = sel.end().min(line_start_char + line_len);
            if s >= e {
                continue;
            }
            let x0 = text_x + px((s - line_start_char) as f32 * char_w) - px(snapshot.scroll_x);
            let x1 = text_x + px((e - line_start_char) as f32 * char_w) - px(snapshot.scroll_x);
            window.paint_quad(quad_fill(
                Bounds::new(point(x0, row_y(row)), size_(x1 - x0, px(lh))),
                theme.selection_for(sel_idx != snapshot.primary),
            ));
        }

        if !text.is_empty() {
            let shaped = window.text_system().shape_line(
                SharedString::from(text.to_string()),
                size,
                &runs,
                None,
            );
            let _ = shaped.paint(
                point(text_x - px(snapshot.scroll_x), row_y(row)),
                px(lh),
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }

        // diagnostics underline
        for diag in snapshot.diagnostics.iter() {
            if diag.line == line as u32 + 1 {
                let col = diag.column.saturating_sub(1) as f32;
                let x = text_x + px(col * char_w) - px(snapshot.scroll_x);
                window.paint_quad(quad_fill(
                    Bounds::new(point(x, row_y(row) + px(lh - 2.0)), size_(px(char_w * 3.0), px(1.5))),
                    theme.error,
                ));
            }
        }

        // line number
        let label = format!("{}", line + 1);
        let number_color = if line == snapshot.current_line {
            theme.text_muted
        } else {
            theme.text_dim
        };
        let num_runs = vec![TextRun {
            len: label.len(),
            font: Font {
                family: font_family_name(),
                ..Default::default()
            },
            color: number_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        }];
        let shaped_num = window.text_system().shape_line(
            SharedString::from(label.clone()),
            px(size.as_f32() - 0.5),
            &num_runs,
            None,
        );
        let nx = bounds.origin.x + px(gutter - 9.0) - shaped_num.width();
        let _ = shaped_num.paint(point(nx, row_y(row)), px(lh), TextAlign::Left, None, window, cx);

        // fold indicator
        if snapshot.collapsed.contains(&line) {
            let cxpos = bounds.origin.x + px(gutter - 22.0);
            window.paint_quad(quad_fill(
                Bounds::new(point(cxpos, row_y(row) + px(lh / 2.0 - 2.0)), size_(px(5.0), px(5.0))),
                theme.text_dim,
            ));
        }
    }

    // carets
    for (i, sel) in snapshot.selections.iter().enumerate() {
        let head_line = snapshot.rope.char_to_line(sel.head);
        let Some(row) = lines.iter().position(|l| *l == head_line) else { continue };
        if row < first_row || row >= first_row + rows_visible {
            continue;
        }
        let col = sel.head - snapshot.rope.line_to_char(head_line);
        let x = text_x + px(col as f32 * char_w) - px(snapshot.scroll_x);
        let is_primary = i == snapshot.primary;
        window.paint_quad(quad_fill(
            Bounds::new(point(x, row_y(row)), size_(px(if is_primary { 1.6 } else { 1.4 }), px(lh))),
            theme.caret,
        ));
    }
}

fn size_(w: Pixels, h: Pixels) -> Size<Pixels> {
    size(w, h)
}

// MARK: - View

impl Render for Editor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let snapshot = Arc::new(self.snapshot());
        let metrics = self.metrics.clone();
        let canvas_el = self.build_canvas(snapshot, metrics, theme);

        div()
            .relative()
            .size_full()
            .bg(theme.bg)
            .track_focus(&self.focus_handle)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    let pos = this.position_for_point(ev.position);
                    this.dragging = true;
                    let extend = ev.modifiers.shift;
                    if ev.click_count >= 2 {
                        let (s, e) = this.buffer.word_at(pos);
                        this.selections = vec![Sel { anchor: s, head: e }];
                        this.primary = 0;
                        cx.notify();
                    } else if ev.modifiers.alt {
                        this.add_cursor_at(pos);
                        this.primary = this.selections.len() - 1;
                        cx.notify();
                    } else {
                        this.set_caret(pos, extend, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                if this.dragging {
                    let pos = this.position_for_point(ev.position);
                    this.selections[this.primary].head = pos;
                    this.ensure_caret_visible();
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev: &MouseUpEvent, _window, _cx| {
                    this.dragging = false;
                }),
            )
            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _window, cx| {
                let (dy, dx) = match ev.delta {
                    ScrollDelta::Lines(p) => (p.y * this.lh() * 3.0, p.x * this.char_width() * 3.0),
                    ScrollDelta::Pixels(p) => (p.y.as_f32(), p.x.as_f32()),
                };
                this.scroll_by(dy, dx, cx);
                cx.stop_propagation();
            }))
            .child(canvas_el)
    }
}
