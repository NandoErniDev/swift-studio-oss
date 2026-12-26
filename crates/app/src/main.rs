//! Swift Studio - a fast SwiftUI editing environment.
//! Left: the editor. Right: a live preview that a long-running Swift process
//! renders with real SwiftUI and sends back over a Unix socket.

mod buffer;
mod canvas;
mod editor;
mod fsevents;
mod highlight;
mod lsp;
mod native;
mod theme;
mod workspace;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui::{
    div, px, rgb, size, AnyElement, App, AppContext, Bounds, Context, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, QuitMode, Render, ScrollDelta, ScrollEvent,
    SharedString, StatefulInteractiveElement, Styled, TaskExt, TextRun, Window, WindowBounds,
    WindowOptions, font, point,
};
use gpui::prelude::FluentBuilder;
use gpui_platform::application;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

use editor::{Diagnostic, Editor, FONT_SIZE};
use lsp::{Completion, LspClient, LspEvent, Symbol};
use canvas::{CanvasState, Zoom, DEVICES};
use native::{Geometry as KitGeometry, PreviewKit};
use workspace::{Settings, Tree};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use theme::Theme;

static PROCESS_START: OnceLock<Instant> = OnceLock::new();

/// What the user changed about the layout; kept between launches.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
struct Layout {
    split: f32,
    device: String,
    landscape: bool,
    zoom: f32,
    dark: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            split: 0.52,
            device: "15".into(),
            landscape: false,
            zoom: 0.0,
            dark: true,
        }
    }
}

enum Popup {
    Completion {
        items: Vec<Completion>,
        index: usize,
        anchor: (f32, f32),
    },
    Hover {
        text: String,
        anchor: (f32, f32),
    },
    Symbols {
        items: Vec<Symbol>,
        index: usize,
    },
    Files {
        items: Vec<PathBuf>,
        index: usize,
    },
    Problems {
        items: Vec<Diagnostic>,
        index: usize,
    },
}

/// A small card that asks for a name or a yes/no.
enum Prompt {
    NewFile { dir: PathBuf, text: String },
    Delete { path: PathBuf },
    Close { index: usize },
}

enum Pending {
    Completion { line: usize, column: usize },
    Hover,
    Definition,
    Symbols,
}

/// A search across the project, listed under the find bar.
struct FolderFind {
    query: String,
    groups: Vec<workspace::FileHits>,
}

impl FolderFind {
    fn new() -> Self {
        Self { query: String::new(), groups: Vec::new() }
    }

    fn total(&self) -> usize {
        self.groups.iter().map(|group| group.hits.len()).sum()
    }

    /// Every hit in reading order, for Enter to step through.
    fn flat(&self) -> Vec<(PathBuf, usize, usize)> {
        let mut all = Vec::new();
        for group in &self.groups {
            for hit in &group.hits {
                all.push((group.path.clone(), hit.line, hit.column));
            }
        }
        all
    }
}

struct Studio {
    editor: Editor,
    kit: Option<PreviewKit>,
    focus: FocusHandle,
    status: SharedString,
    latency_ms: f64,
    render_ms: f64,
    version: u64,
    dark: bool,
    started: Instant,
    last_edit_at: Option<Instant>,
    first_frame_logged: bool,
    lsp: Option<LspClient>,
    lsp_pending: HashMap<u64, Pending>,
    lsp_diagnostics: Vec<Diagnostic>,
    preview_diagnostics: Vec<Diagnostic>,
    lsp_ready: bool,
    lsp_version: i32,
    lsp_change_at: Option<Instant>,
    popup: Option<Popup>,
    find_focus: u8,
    project: PathBuf,
    settings: Settings,
    tree: Tree,
    tree_selected: Option<PathBuf>,
    tree_scroll: f32,
    recents_menu: bool,
    prompt: Option<Prompt>,
    folder_find: Option<FolderFind>,
    folder_find_index: usize,
    /// Scroll position per file, so switching tabs does not lose the view.
    scrolls: HashMap<PathBuf, Point<Pixels>>,
    /// The source the preview shows. Sending the same text again would reset it.
    last_source: String,
    last_dark: bool,
    /// Line ranges of the joined project source, for mapping issues back.
    preview_spans: Vec<(PathBuf, usize, usize)>,
    preview_truncated: bool,
    preview_missing_lines: usize,
    preview_bytes: usize,
    watcher: Option<fsevents::Watcher>,
    conflict: Option<PathBuf>,
    mouse_at: Option<(Instant, usize)>,
    canvas: CanvasState,
    split: f32,
    body_width: f32,
    layout_path: PathBuf,
    dragging_split: bool,
    device_menu: bool,
    screen_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    /// Saves changed files when the app quits from outside the editor.
    quit_guard: Option<gpui::Subscription>,
}

impl Studio {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut settings = Settings::load();
        let project = start_folder(&settings);
        settings.remember(&project);
        let layout_path = layout_path_for(&project);
        let layout: Layout = std::fs::read_to_string(&layout_path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let light = std::env::var("SWIFTSTUDIO_LIGHT").is_ok() || !layout.dark;
        let theme = if light { Theme::light() } else { Theme::dark() };
        let mut editor = Editor::new(theme);

        // Measure the monospace advance once; all editor geometry uses it.
        let probe = window.text_system().shape_line(
            "M".into(),
            px(FONT_SIZE),
            &[TextRun {
                len: 1,
                font: font("Menlo").clone(),
                color: theme.text,
                background_color: None,
                underline: None,
                strikethrough: None,
            }],
            None,
        );
        editor.advance = probe.width();

        let tree = Tree::new(project.clone());
        let first = first_file(&project);
        editor.buffers.clear();
        if let Some(first) = first {
            editor.open(first);
            editor.active = 0;
        } else {
            let path = project.join("Scratch.swift");
            editor.open(path).then_some(()).or_else(|| {
                let mut buffer = buffer::Buffer::from_text(SAMPLE_DOC);
                buffer.path = Some(project.join("Scratch.swift"));
                buffer.name = "Scratch.swift".into();
                editor.buffers.push(buffer);
                editor.active = editor.buffers.len() - 1;
                editor.refresh();
                Some(())
            });
        }
        editor.refresh();

        // Attach the real SwiftUI view to this window.
        let view = window
            .window_handle()
            .ok()
            .and_then(|handle| match handle.as_raw() {
                RawWindowHandle::AppKit(appkit) => Some(appkit.ns_view.as_ptr()),
                _ => None,
            });
        let kit = view.and_then(PreviewKit::attach);
        if kit.is_none() {
            eprintln!("[kit] no preview library; the canvas stays empty");
        }
        let started = *PROCESS_START.get().unwrap_or(&Instant::now());

        let mut studio = Self {
            editor,
            kit,
            focus: cx.focus_handle(),
            status: "Bereit".into(),
            latency_ms: 0.0,
            render_ms: 0.0,
            version: 0,
            dark: !light,
            started,
            last_edit_at: None,
            first_frame_logged: false,
            lsp: None,
            lsp_pending: HashMap::new(),
            lsp_diagnostics: Vec::new(),
            preview_diagnostics: Vec::new(),
            lsp_ready: false,
            lsp_version: 0,
            lsp_change_at: None,
            popup: None,
            find_focus: 0,
            project: project.clone(),
            settings,
            tree,
            tree_selected: None,
            tree_scroll: 0.0,
            recents_menu: false,
            prompt: None,
            folder_find: None,
            folder_find_index: 0,
            scrolls: HashMap::new(),
            last_source: String::new(),
            last_dark: false,
            preview_spans: Vec::new(),
            preview_truncated: false,
            preview_missing_lines: 0,
            preview_bytes: 0,
            watcher: None,
            conflict: None,
            mouse_at: None,
            canvas: CanvasState {
                device: canvas::device_by_id(&layout.device).unwrap_or(2),
                landscape: layout.landscape,
                zoom: if layout.zoom <= 0.0 {
                    Zoom::Fit
                } else {
                    Zoom::Fixed(layout.zoom)
                },
                available: (430.0, 700.0),
            },
            split: layout.split.clamp(0.25, 0.85),
            body_width: 1180.0,
            layout_path,
            dragging_split: false,
            device_menu: false,
            screen_bounds: Arc::new(Mutex::new(None)),
            quit_guard: None,
        };
        studio.quit_guard = Some(cx.on_app_quit(|studio, _cx| {
            studio.save_all();
            studio.save_layout();
            async {}
        }));
        studio.start_lsp(&project, cx);
        studio.listen(cx);
        studio.watch_disk(cx);
        studio.request_preview(cx, true);
        studio.run_demo(cx);
        studio
    }

    /// Scripted actions for screenshots and measurements. Off by default.
    fn run_demo(&mut self, cx: &mut Context<Self>) {
        let Ok(kind) = std::env::var("SWIFTSTUDIO_DEMO") else { return };
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            executor.timer(Duration::from_millis(1200)).await;
            match kind.as_str() {
                "type" => {
                    this.update(cx, |studio, cx| {
                        let index = studio.editor.buffer().index_of(6, 0);
                        studio.editor.set_caret(index, false);
                        studio.editor.type_char('/');
                        studio.editor.type_char('/');
                        studio.editor.insert(" neu getippt\n");
                        studio.after_edit(cx);
                    })
                    .ok();
                }
                "find" => {
                    this.update(cx, |studio, cx| {
                        studio.editor.find.visible = true;
                        studio.editor.find.replace_field = true;
                        studio.find_focus = 1;
                        studio.editor.find.query = "Text".into();
                        studio.editor.find.replacement = "Label".into();
                        studio.editor.find_query_changed();
                        studio.editor.find_next(true);
                        cx.notify();
                    })
                    .ok();
                }
                "break" => {
                    executor.timer(Duration::from_millis(6000)).await;
                    this.update(cx, |studio, cx| {
                        let index = studio.editor.buffer().index_of(6, 0);
                        studio.editor.set_caret(index, false);
                        studio.editor.insert("            Text(ohneAnfuehrungszeichen)\n");
                        studio.after_edit(cx);
                    })
                    .ok();
                }
                "complete" => {
                    this.update(cx, |studio, cx| {
                        let index = studio.editor.buffer().index_of(5, 12);
                        studio.editor.set_caret(index, false);
                        studio.request_completion(cx);
                    })
                    .ok();
                }
                _ => {}
            }
        })
        .detach();
    }

    // ---- preview -----------------------------------------------------------

    fn listen(&mut self, cx: &mut Context<Self>) {
        let Some(kit) = &self.kit else { return };
        let (wake_tx, wake_rx) = async_channel::unbounded::<()>();
        kit.set_change_sender(wake_tx);
        cx.spawn(async move |this, cx| {
            while wake_rx.recv().await.is_ok() {
                if this
                    .update(cx, |studio, cx| studio.refresh_status(cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let (quit_tx, quit_rx) = async_channel::unbounded::<()>();
        kit.set_quit_sender(quit_tx);
        cx.spawn(async move |this, cx| {
            while quit_rx.recv().await.is_ok() {
                if this
                    .update(cx, |studio, cx| studio.request_quit(cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    /// Read the state of the live preview and show it in the status bar.
    /// Language-server problems and preview problems share the editor's
    /// underlines; both lists stay separate so one cannot erase the other.
    fn merge_diagnostics(&mut self) {
        let mut all = self.lsp_diagnostics.clone();
        all.extend(self.preview_diagnostics.iter().cloned());
        self.editor.set_diagnostics(all);
    }

    /// The parser counts lines in the joined project source. Keep the issues
    /// that belong to the active file and move them to its own lines.
    fn map_preview_issues(&self, items: &[serde_json::Value]) -> Vec<Diagnostic> {
        let Some(active) = self.editor.buffer().path.as_ref() else {
            return Vec::new();
        };
        let Some((_, first, last)) = self
            .preview_spans
            .iter()
            .find(|(path, _, _)| path == active)
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for item in items {
            let Some(line) = item.get("line").and_then(|value| value.as_u64()) else {
                continue;
            };
            let Some(raw) = item.get("message").and_then(|value| value.as_str()) else {
                continue;
            };
            let line = line as usize;
            // 1-based marker line, the content follows it.
            if line <= *first || line > *last {
                continue;
            }
            let local = line - first - 1;
            let message = raw
                .rsplit_once(" (Zeile ")
                .map(|(head, _)| head.to_string())
                .unwrap_or_else(|| raw.to_string());
            let width = self.editor.buffer().line_text(local).chars().count().max(1);
            out.push(Diagnostic { line: local, start: 0, end: width, message, severity: 1 });
        }
        out
    }

    fn refresh_status(&mut self, cx: &mut Context<Self>) {
        let Some(kit) = &self.kit else { return };
        let json = kit.status();
        if std::env::var("SWIFTSTUDIO_KIT_DEBUG").is_ok() {
            eprintln!("[state] {json}");
        }
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&json) else { return };
        let ok = value.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
        let error = value.get("error").and_then(|v| v.as_str()).unwrap_or("");
        let nodes = value.get("nodes").and_then(|v| v.as_u64()).unwrap_or(0);
        let preview = value
            .get("issues")
            .and_then(|v| v.as_array())
            .map(|items| self.map_preview_issues(items))
            .unwrap_or_default();
        if preview != self.preview_diagnostics {
            self.preview_diagnostics = preview;
            self.merge_diagnostics();
        }
        let mut status = if ok {
            format!("live · {nodes} Nodes · {} Dateien", self.preview_spans.len())
        } else if error.is_empty() {
            "Preview: kein Body".to_string()
        } else {
            format!("Fehler: {error}")
        };
        if self.preview_truncated {
            status.push_str(&format!(
                " · {} Zeilen fehlen (Grenze {} KB, Rest läuft)",
                self.preview_missing_lines,
                workspace::PREVIEW_LIMIT / 1024
            ));
        }
        self.status = SharedString::from(status);
        cx.notify();
    }

    /// The whole project as one source: every `.swift` file, with the active
    /// buffer's text in place of the file on disk.
    fn preview_source(&mut self) -> String {
        if let Some(kit) = &self.kit {
            // JSON sample data lives in the folder, not in the source text.
            kit.set_project(&self.project);
        }
        let active = self.editor.buffer();
        let project =
            workspace::preview_project(&self.project, active.path.as_deref(), &active.text());
        self.preview_spans = project.spans;
        self.preview_truncated = project.truncated;
        self.preview_missing_lines = project.missing_lines;
        self.preview_bytes = project.bytes;
        project.text
    }

    /// Parse the source and hand it to the live preview.
    fn request_preview(&mut self, cx: &mut Context<Self>, immediate: bool) {
        if self.kit.is_none() {
            return;
        }
        self.version += 1;
        let version = self.version;
        let source = self.preview_source();
        let dark = self.dark;

        if immediate {
            self.render_now(source, dark, cx);
            return;
        }

        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            executor.timer(Duration::from_millis(120)).await;
            let _ = this.update(cx, |studio, cx| {
                if studio.version == version {
                    studio.render_now(source, dark, cx);
                }
            });
        })
        .detach();
    }

    /// Synchronous parse plus a status update. The preview draws itself.
    fn render_now(&mut self, source: String, dark: bool, cx: &mut Context<Self>) {
        let Some(kit) = &self.kit else { return };
        // The same text and theme would rebuild the view and throw its state away.
        if source == self.last_source && dark == self.last_dark {
            self.refresh_status(cx);
            return;
        }
        self.last_source = source.clone();
        self.last_dark = dark;
        let started = Instant::now();
        let nodes = kit.set_source(&source, dark);
        self.render_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.latency_ms = self
            .last_edit_at
            .map(|at| at.elapsed().as_secs_f64() * 1000.0)
            .unwrap_or(self.render_ms);
        if !self.first_frame_logged {
            self.first_frame_logged = true;
            eprintln!("[ready] first preview after {:?}", self.started.elapsed());
            if std::env::var("SWIFTSTUDIO_SMOKE_MS").is_ok() {
                let duration = std::env::var("SWIFTSTUDIO_SMOKE_MS")
                    .ok()
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(2000);
                let executor = cx.background_executor().clone();
                cx.spawn(async move |_, cx| {
                    executor.timer(Duration::from_millis(duration)).await;
                    cx.update(|cx| cx.quit());
                })
                .detach();
            }
        }
        eprintln!(
            "[preview] nodes={} parse={:.1}ms since-edit={:.1}ms",
            nodes, self.render_ms, self.latency_ms
        );
        self.refresh_status(cx);
    }

    /// Keep the SwiftUI view over the screen rect as the layout changes.
    fn sync_geometry(&mut self) {
        let Some(kit) = &self.kit else { return };
        let bounds = *self.screen_bounds.lock().unwrap();
        let Some(bounds) = bounds else { return };
        let device = self.canvas.device();
        let (points_width, points_height) = self.canvas.screen_points();
        let chrome = if self.canvas.landscape {
            0
        } else {
            match device.island {
                canvas::Island::Dynamic => 1,
                canvas::Island::Notch => 2,
                canvas::Island::None => 0,
            }
        };
        kit.set_geometry(KitGeometry {
            x: f32::from(bounds.origin.x) as f64,
            y: f32::from(bounds.origin.y) as f64,
            points_width: points_width as f64,
            points_height: points_height as f64,
            zoom: self.canvas.zoom_factor() as f64,
            radius: device.radius as f64,
            safe_top: self.canvas.safe_top() as f64,
            safe_bottom: self.canvas.safe_bottom() as f64,
            chrome,
            home: device.home_indicator,
            dark: self.dark,
        });
    }

    // ---- language server ---------------------------------------------------

    fn start_lsp(&mut self, root: &PathBuf, cx: &mut Context<Self>) {
        match LspClient::start(root) {
            Some(client) => {
                let events = client.events.clone();
                cx.spawn(async move |this, cx| {
                    while let Ok(event) = events.recv().await {
                        if this.update(cx, |studio, cx| studio.handle_lsp(event, cx)).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                self.lsp = Some(client);
            }
            None => {
                self.status = "sourcekit-lsp nicht gefunden".into();
            }
        }
    }

    fn open_lsp_document(&mut self) {
        let Some(lsp) = &self.lsp else { return };
        let buffer = self.editor.buffer();
        if let Some(path) = &buffer.path {
            lsp.did_open(path, &buffer.text());
        }
    }

    fn handle_lsp(&mut self, event: LspEvent, cx: &mut Context<Self>) {
        match event {
            LspEvent::Ready => {}
            LspEvent::Diagnostics { items, .. } => {
                let diagnostics = items
                    .into_iter()
                    .map(|item| Diagnostic {
                        line: item.line,
                        start: item.start,
                        end: item.end,
                        message: item.message,
                        severity: item.severity,
                    })
                    .collect::<Vec<_>>();
                self.lsp_diagnostics = diagnostics;
                self.merge_diagnostics();
                cx.notify();
            }
            LspEvent::Response { id, result } => {
                match self.lsp_pending.remove(&id) {
                    Some(Pending::Completion { line, column }) => {
                        let items = lsp::completions_from(&result);
                        if !items.is_empty() {
                            let anchor = self.anchor_for(line, column);
                            self.popup = Some(Popup::Completion { items, index: 0, anchor });
                        }
                    }
                    Some(Pending::Hover) => {
                        let text = lsp::hover_text(&result);
                        if let Some(text) = text {
                            let anchor = self.mouse_anchor();
                            self.popup = Some(Popup::Hover { text, anchor });
                        }
                    }
                    Some(Pending::Definition) => {
                        if let Some((uri, line, character)) = lsp::definition_target(&result) {
                            if let Some(path) = lsp::path_from_uri(&uri) {
                                if self.editor.open(path) {
                                    self.open_lsp_document();
                                }
                                let buffer = self.editor.buffer();
                                let index = buffer.index_of(line, character);
                                self.editor.reveal(index);
                                self.editor.refresh();
                            }
                        }
                    }
                    Some(Pending::Symbols) => {
                        let items = lsp::symbols_from(&result);
                        if !items.is_empty() {
                            self.popup = Some(Popup::Symbols { items, index: 0 });
                        }
                    }
                    None => {
                        // Initialize response: announce readiness and open the file.
                        if !self.lsp_ready {
                            self.lsp_ready = true;
                            if let Some(lsp) = &self.lsp {
                                lsp.after_initialize();
                            }
                            self.open_lsp_document();
                        }
                    }
                }
                cx.notify();
            }
            LspEvent::Failed(message) => {
                self.status = SharedString::from(format!("LSP: {}", message));
                cx.notify();
            }
            LspEvent::Exited => {
                self.lsp_ready = false;
                self.status = "sourcekit-lsp beendet".into();
                cx.notify();
            }
        }
    }

    fn sync_lsp(&mut self, cx: &mut Context<Self>) {
        if !self.lsp_ready {
            return;
        }
        self.lsp_change_at = Some(Instant::now());
        let version = {
            self.lsp_version += 1;
            self.lsp_version
        };
        let Some(lsp) = &self.lsp else { return };
        let buffer = self.editor.buffer();
        let Some(path) = buffer.path.clone() else { return };
        lsp.did_change(&path, &buffer.text(), version);
        let _ = cx;
    }

    fn request_completion(&mut self, cx: &mut Context<Self>) {
        let Some(lsp) = &self.lsp else {
            self.status = "Kein LSP".into();
            return;
        };
        let buffer = self.editor.buffer();
        let Some(path) = buffer.path.clone() else { return };
        let Some(selection) = buffer.selections.last().copied() else { return };
        let (line, column) = buffer.position(selection.head);
        let id = lsp.completion(&path, line, utf16_column(buffer, line, column));
        self.lsp_pending.insert(id, Pending::Completion { line, column });
        let _ = cx;
    }

    fn request_hover(&mut self) {
        let Some(lsp) = &self.lsp else { return };
        let buffer = self.editor.buffer();
        let Some(path) = buffer.path.clone() else { return };
        let Some(selection) = buffer.selections.last().copied() else { return };
        let (line, column) = buffer.position(selection.head);
        let id = lsp.hover(&path, line, utf16_column(buffer, line, column));
        self.lsp_pending.insert(id, Pending::Hover);
    }

    fn request_definition(&mut self) {
        let Some(lsp) = &self.lsp else { return };
        let buffer = self.editor.buffer();
        let Some(path) = buffer.path.clone() else { return };
        let Some(selection) = buffer.selections.last().copied() else { return };
        let (line, column) = buffer.position(selection.head);
        let id = lsp.definition(&path, line, utf16_column(buffer, line, column));
        self.lsp_pending.insert(id, Pending::Definition);
    }

    fn request_symbols(&mut self) {
        let Some(lsp) = &self.lsp else { return };
        let buffer = self.editor.buffer();
        let Some(path) = buffer.path.clone() else { return };
        let id = lsp.symbols(&path);
        self.lsp_pending.insert(id, Pending::Symbols);
    }

    fn accept_completion(&mut self, insert: &str, cx: &mut Context<Self>) {
        let word = insert.split(['(', ':']).next().unwrap_or(insert).to_string();
        let buffer = self.editor.buffer_mut();
        // Replace the word that is already typed.
        let heads: Vec<usize> = buffer.selections.iter().map(|s| s.head).collect();
        let mut ranges = Vec::new();
        for &head in &heads {
            let mut start = head;
            while start > 0 {
                let c = buffer.rope.char(start - 1);
                if c.is_alphanumeric() || c == '_' {
                    start -= 1;
                } else {
                    break;
                }
            }
            let typed = buffer.slice(start, head);
            ranges.push(if word.starts_with(&typed) { (start, head) } else { (head, head) });
        }
        buffer.selections = ranges
            .into_iter()
            .map(|(anchor, head)| buffer::Selection { anchor, head })
            .collect();
        buffer.insert(&word);
        self.after_edit(cx);
    }

    // ---- editing glue ------------------------------------------------------

    fn after_edit(&mut self, cx: &mut Context<Self>) {
        self.editor.refresh();
        self.last_edit_at = Some(Instant::now());
        self.request_preview(cx, false);
        self.sync_lsp(cx);
        self.editor.find_query_changed();
        cx.notify();
    }

    fn anchor_for(&self, line: usize, column: usize) -> (f32, f32) {
        let doc = &self.editor.paint;
        let row = doc
            .rows
            .iter()
            .position(|r| r.line == line)
            .unwrap_or(line);
        let x = f32::from(doc.gutter) + f32::from(doc.advance) * column as f32 - f32::from(doc.scroll.x) + 4.0;
        let y = row as f32 * f32::from(doc.line_height) - f32::from(doc.scroll.y)
            + f32::from(doc.line_height);
        (x, y)
    }

    fn mouse_anchor(&self) -> (f32, f32) {
        (320.0, 120.0)
    }

    fn open_file_list(&mut self) {
        let mut items = Vec::new();
        collect_swift_files(&self.project, 0, &mut items);
        items.sort();
        if items.is_empty() {
            self.status = "Keine .swift-Dateien im Projektordner".into();
            return;
        }
        self.popup = Some(Popup::Files { items, index: 0 });
    }

    /// Write every changed file that has a path. Returns false if one failed.
    fn save_all(&mut self) -> bool {
        let mut ok = true;
        for buffer in &mut self.editor.buffers {
            if !buffer.dirty || buffer.path.is_none() {
                continue;
            }
            if let Err(error) = buffer.save() {
                eprintln!("[quit] Speichern fehlgeschlagen ({}): {error}", buffer.name);
                ok = false;
            }
        }
        ok
    }

    /// Save all work and leave the app.
    ///
    /// Quitting goes through the platform's normal routine. If that does not
    /// end the process (for example while a native child window still holds
    /// the event loop), the saved state is already on disk, so end it after a
    /// short grace period instead of leaving a hung app behind.
    fn request_quit(&mut self, cx: &mut Context<Self>) {
        let saved = self.save_all();
        self.save_layout();
        cx.quit();
        if saved {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(900));
                std::process::exit(0);
            });
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.editor.save();
        self.conflict = None;
        if self.editor.status.is_empty() {
            self.status = "Gespeichert".into();
        } else {
            self.status = SharedString::from(self.editor.status.clone());
        }
        if let Some(lsp) = &self.lsp {
            let buffer = self.editor.buffer();
            if let Some(path) = &buffer.path {
                lsp.did_save(path, &buffer.text());
            }
        }
        self.sync_lsp(cx);
        cx.notify();
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.selected_text();
        if !text.is_empty() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
    }

    fn cut(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.selected_text();
        if !text.is_empty() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            self.editor.delete_selection();
            self.after_edit(cx);
        }
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        if let Some(text) = text {
            self.editor.paste(&text);
            self.after_edit(cx);
        }
    }

    fn close_popup(&mut self) {
        self.popup = None;
    }

    fn accept_popup(&mut self, cx: &mut Context<Self>) {
        let Some(popup) = self.popup.take() else { return };
        match popup {
            Popup::Completion { items, index, .. } => {
                if let Some(item) = items.get(index) {
                    let insert = item.insert.clone();
                    self.accept_completion(&insert, cx);
                }
            }
            Popup::Symbols { items, index } => {
                if let Some(item) = items.get(index) {
                    let line = item.line;
                    let index = self.editor.buffer().index_of(line, 0);
                    self.editor.reveal(index);
                    self.editor.refresh();
                    cx.notify();
                }
            }
            Popup::Problems { items, index } => {
                if let Some(item) = items.get(index) {
                    let index = self.editor.buffer().index_of(item.line, item.start);
                    self.editor.reveal(index);
                    self.editor.refresh();
                    self.status = SharedString::from(format!("Zeile {}", item.line + 1));
                    cx.notify();
                }
            }
            Popup::Files { items, index } => {
                if let Some(path) = items.get(index).cloned() {
                    if self.editor.open(path) {
                        self.open_lsp_document();
                    }
                    self.after_edit(cx);
                }
            }
            Popup::Hover { .. } => {}
        }
    }

    fn move_popup(&mut self, delta: isize) {
        match &mut self.popup {
            Some(Popup::Completion { items, index, .. }) => {
                let count = items.len() as isize;
                *index = (((*index as isize + delta) % count + count) % count) as usize;
            }
            Some(Popup::Symbols { items, index }) => {
                let count = items.len() as isize;
                *index = (((*index as isize + delta) % count + count) % count) as usize;
            }
            Some(Popup::Problems { items, index }) => {
                let count = items.len() as isize;
                *index = (((*index as isize + delta) % count + count) % count) as usize;
            }
            Some(Popup::Files { items, index }) => {
                let count = items.len() as isize;
                *index = (((*index as isize + delta) % count + count) % count) as usize;
            }
            _ => {}
        }
    }

    // ---- keyboard ----------------------------------------------------------

    fn handle_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let key = keystroke.key.as_str();

        // ⌘Q always quits, even while a prompt holds the keyboard.
        if modifiers.platform
            && !modifiers.control
            && !modifiers.alt
            && !modifiers.shift
            && key == "q"
        {
            self.request_quit(cx);
            cx.stop_propagation();
            return;
        }

        // A prompt takes every key while it is up.
        if self.prompt.is_some() {
            match key {
                "escape" => self.prompt = None,
                "enter" | "return" => self.confirm_prompt(cx),
                "backspace" => {
                    if let Some(Prompt::NewFile { text, .. }) = &mut self.prompt {
                        text.pop();
                    }
                }
                "d" if modifiers.platform => {
                    if let Some(Prompt::Close { index }) = self.prompt {
                        self.discard_tab(index, cx);
                    }
                }
                _ => {
                    if let Some(Prompt::NewFile { text, .. }) = &mut self.prompt {
                        if let Some(chars) = &keystroke.key_char {
                            text.push_str(chars);
                        }
                    }
                }
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }

        // The folder search takes the keyboard while its bar is open.
        if self.folder_find.is_some() && !modifiers.platform && !modifiers.control {
            match key {
                "escape" => {
                    self.folder_find = None;
                    self.folder_find_index = 0;
                }
                "enter" | "return" => self.step_folder_find(!modifiers.shift, cx),
                "backspace" => {
                    if let Some(find) = &mut self.folder_find {
                        find.query.pop();
                    }
                    self.update_folder_find(cx);
                }
                _ => {
                    if let Some(text) = &keystroke.key_char {
                        if let Some(find) = &mut self.folder_find {
                            find.query.push_str(text);
                        }
                        self.update_folder_find(cx);
                    }
                }
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }

        if key == "escape" {
            if self.popup.is_some() {
                self.close_popup();
            } else if self.editor.find.visible {
                self.editor.find.visible = false;
                self.editor.find_query_changed();
                self.find_focus = 0;
            } else {
                self.editor.collapse_cursors();
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }

        // Find bar typing.
        if self.find_focus > 0 && !modifiers.platform && !modifiers.control {
            match key {
                "enter" => {
                    self.editor.find_next(!modifiers.shift);
                }
                "tab" => {
                    self.find_focus = if self.find_focus == 1 && self.editor.find.replace_field {
                        2
                    } else {
                        1
                    };
                }
                "backspace" => {
                    if self.find_focus == 1 {
                        self.editor.find.query.pop();
                    } else {
                        self.editor.find.replacement.pop();
                    }
                    self.editor.find_query_changed();
                }
                _ => {
                    if let Some(text) = &keystroke.key_char {
                        if self.find_focus == 1 {
                            self.editor.find.query.push_str(text);
                        } else {
                            self.editor.find.replacement.push_str(text);
                        }
                        self.editor.find_query_changed();
                    }
                }
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }

        if modifiers.platform {
            let shift = modifiers.shift;
            let alt = modifiers.alt;
            match key {
                "enter" if self.editor.find.visible => {
                    if alt {
                        self.editor.replace_all();
                    } else {
                        self.editor.replace_current();
                    }
                    self.after_edit(cx);
                }
                "s" => self.save(cx),
                "z" => {
                    if shift {
                        self.editor.buffer_mut().redo();
                    } else {
                        self.editor.buffer_mut().undo();
                    }
                    self.after_edit(cx);
                }
                "c" => self.copy(cx),
                "x" => self.cut(cx),
                "v" => self.paste(cx),
                "a" => {
                    self.editor.select_all();
                    cx.notify();
                }
                "f" => {
                    if shift {
                        self.open_folder_find(cx);
                    } else if alt {
                        self.editor.find.visible = true;
                        self.editor.find.replace_field = true;
                        self.find_focus = 2;
                    } else {
                        self.editor.find.visible = true;
                        self.find_focus = 1;
                    }
                    self.editor.find_query_changed();
                    cx.notify();
                }
                "d" => {
                    self.editor.add_next_occurrence();
                    cx.notify();
                }
                "o" => {
                    if shift {
                        self.recents_menu = !self.recents_menu;
                        cx.notify();
                    } else {
                        self.open_folder(cx);
                    }
                }
                "p" => self.open_file_list(),
                "n" => {
                    self.start_new_file();
                    cx.notify();
                }
                "e" => {
                    self.open_problems();
                    cx.notify();
                }

                "backspace" if shift => {
                    self.start_delete();
                    cx.notify();
                }
                "j" => self.request_definition(),
                "h" if shift => self.request_hover(),
                "w" => self.close_tab(cx),
                "left" => {
                    if alt {
                        let count = DEVICES.len();
                        self.set_device((self.canvas.device + count - 1) % count, cx);
                    } else {
                        self.editor.move_line_edge(false, shift);
                        cx.notify();
                    }
                }
                "right" => {
                    if alt {
                        let count = DEVICES.len();
                        self.set_device((self.canvas.device + 1) % count, cx);
                    } else {
                        self.editor.move_line_edge(true, shift);
                        cx.notify();
                    }
                }
                "up" => {
                    if alt {
                        self.editor.add_cursor(false);
                    } else {
                        self.editor.move_document(false, shift);
                    }
                    cx.notify();
                }
                "down" => {
                    if alt {
                        self.editor.add_cursor(true);
                    } else {
                        self.editor.move_document(true, shift);
                    }
                    cx.notify();
                }
                "[" if alt => self.toggle_fold_at_caret(cx),
                "]" if alt => self.toggle_fold_at_caret(cx),
                "0" if alt => {
                    self.editor.unfold_all();
                    cx.notify();
                }
                "9" if alt => {
                    self.editor.fold_all();
                    cx.notify();
                }
                "t" if shift => {
                    self.dark = !self.dark;
                    let theme = if self.dark { Theme::dark() } else { Theme::light() };
                    self.editor.switch_theme(theme);
                    self.save_layout();
                    // A theme switch is not typing; do not report stale latency.
                    self.last_edit_at = None;
                    self.request_preview(cx, true);
                    cx.notify();
                }
                "0" if !alt => self.set_zoom(Zoom::Fit, cx),
                "=" | "+" | "equal" | "plus" => {
                    self.canvas.cycle_zoom(true);
                    let zoom = self.canvas.zoom;
                    self.set_zoom(zoom, cx);
                }
                "-" | "minus" => {
                    self.canvas.cycle_zoom(false);
                    let zoom = self.canvas.zoom;
                    self.set_zoom(zoom, cx);
                }
                "r" if shift => self.rotate(cx),
                "r" if self.conflict.is_some() => self.reload_active(cx),
                other => {
                    if let Some(digit) = other.chars().next().and_then(|c| c.to_digit(10)) {
                        if digit >= 1 && digit as usize <= self.editor.buffers.len() {
                            self.switch_tab(digit as usize - 1, cx);
                        }
                    }
                }
            }
            cx.stop_propagation();
            return;
        }

        if modifiers.control {
            if key == " " {
                self.request_completion(cx);
            } else if key == "o" && modifiers.shift {
                self.request_symbols();
            } else if key == "h" {
                self.request_hover();
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }

        // Popup navigation takes priority.
        if self.popup.is_some() {
            match key {
                "up" => {
                    self.move_popup(-1);
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "down" => {
                    self.move_popup(1);
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "enter" | "tab" => {
                    self.accept_popup(cx);
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }

        let shift = modifiers.shift;
        match key {
            "enter" | "return" => {
                self.editor.newline();
                self.after_edit(cx);
            }
            "backspace" => {
                if modifiers.alt {
                    self.editor.buffer_mut().delete_backward_words();
                } else {
                    self.editor.backspace();
                }
                self.after_edit(cx);
            }
            "delete" => {
                self.editor.delete_forward();
                self.after_edit(cx);
            }
            "tab" => {
                self.editor.indent(shift);
                self.after_edit(cx);
            }
            "left" => {
                if modifiers.alt {
                    self.editor.move_word(false, shift);
                } else {
                    self.editor.move_horizontal(-1, shift);
                }
                cx.notify();
            }
            "right" => {
                if modifiers.alt {
                    self.editor.move_word(true, shift);
                } else {
                    self.editor.move_horizontal(1, shift);
                }
                cx.notify();
            }
            "up" => {
                self.editor.move_vertical(-1, shift);
                cx.notify();
            }
            "down" => {
                self.editor.move_vertical(1, shift);
                cx.notify();
            }
            "pageup" => {
                self.editor.move_vertical(-20, shift);
                cx.notify();
            }
            "pagedown" => {
                self.editor.move_vertical(20, shift);
                cx.notify();
            }
            "home" => {
                self.editor.move_line_edge(false, shift);
                cx.notify();
            }
            "end" => {
                self.editor.move_line_edge(true, shift);
                cx.notify();
            }
            _ => {
                if let Some(text) = &keystroke.key_char {
                    for ch in text.chars() {
                        self.editor.type_char(ch);
                    }
                    self.after_edit(cx);
                }
            }
        }
        cx.stop_propagation();
    }

    fn toggle_fold_at_caret(&mut self, cx: &mut Context<Self>) {
        let buffer = self.editor.buffer();
        let Some(selection) = buffer.selections.last() else { return };
        let (line, _) = buffer.position(selection.head);
        self.editor.toggle_fold(line);
        cx.notify();
    }

    // ---- mouse -------------------------------------------------------------

    fn editor_position(&self, position: Point<Pixels>) -> Point<Pixels> {
        let origin = *self.editor.origin.lock().unwrap();
        point(position.x - origin.x, position.y - origin.y)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        let position = self.editor_position(event.position);
        let doc = self.editor.paint.clone();
        let gutter = f32::from(doc.gutter);
        let y = f32::from(position.y) + f32::from(doc.scroll.y);

        if f32::from(position.x) < gutter {
            // Gutter: fold toggle.
            let line = editor::index_at(&doc, position);
            let (line, _) = doc.position(line);
            if self.editor.fold_candidate(line).is_some()
                || self.editor.folds.iter().any(|f| f.start == line)
            {
                self.editor.toggle_fold(line);
            } else {
                self.editor.select_line_at(line);
            }
            cx.notify();
            return;
        }
        let _ = y;

        if event.click_count >= 3 {
            let index = editor::index_at(&doc, position);
            let (line, _) = doc.position(index);
            self.editor.select_line_at(line);
            cx.notify();
            return;
        }
        if event.click_count == 2 {
            let index = editor::index_at(&doc, position);
            self.editor.select_word_at(index);
            cx.notify();
            return;
        }

        let index = editor::index_at(&doc, position);
        if event.modifiers.platform {
            self.editor.set_caret(index, false);
            self.request_definition();
            cx.notify();
            return;
        }
        self.editor.set_caret(index, event.modifiers.shift);
        self.confirm_fold_click(&doc, index);
        cx.notify();
    }

    fn confirm_fold_click(&mut self, doc: &editor::PaintDoc, index: usize) {
        let (line, _) = doc.position(index);
        if self
            .editor
            .folds
            .iter()
            .any(|f| line > f.start && line <= f.end)
        {
            self.editor.folds.retain(|f| !(line > f.start && line <= f.end));
            self.editor.refresh();
        }
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.dragging() {
            let position = self.editor_position(event.position);
            let doc = self.editor.paint.clone();
            let index = editor::index_at(&doc, position);
            self.editor
                .set_selection(self.editor.buffer().selections[0].anchor, index);
            cx.notify();
            return;
        }
        let position = self.editor_position(event.position);
        let doc = self.editor.paint.clone();
        let index = editor::index_at(&doc, position);
        if let Some((at, _)) = self.mouse_at {
            if at.elapsed() < Duration::from_millis(400) {
                return;
            }
        }
        self.mouse_at = Some((Instant::now(), index));
        cx.notify();
    }

    fn on_mouse_up(&mut self, _event: &MouseUpEvent, _cx: &mut Context<Self>) {}

    // ---- rendering ---------------------------------------------------------

    fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div()
            .h(px(38.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_3()
            .pl(px(84.0))
            .pr(px(12.0))
            .bg(self.editor.theme.chrome)
            .border_b_1()
            .border_color(self.editor.theme.border)
            .text_size(px(12.0))
            .child(
                div()
                    .text_color(self.editor.theme.text)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Swift Studio"),
            );

        for (index, buffer) in self.editor.buffers.iter().enumerate() {
            let active = index == self.editor.active;
            let name = if buffer.dirty {
                format!("{} •", buffer.name)
            } else {
                buffer.name.clone()
            };
            row = row.child(
                div()
                    .id(SharedString::from(format!("tabbtn-{index}")))
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(4.0))
                    .text_size(px(11.5))
                    .text_color(if active {
                        self.editor.theme.text
                    } else {
                        self.editor.theme.dim
                    })
                    .when(active, |this| {
                        this.bg(self.editor.theme.bg_current_line)
                            .border_b_1()
                            .border_color(self.editor.theme.accent)
                    })
                    .hover(move |this| this.bg(self.editor.theme.bg_current_line))
                    .on_click(cx.listener(move |studio, _event, _window, cx| {
                        studio.switch_tab(index, cx);
                    }))
                    .child(SharedString::from(name)),
            );
        }

        row.child(div().flex_1()).child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .text_size(px(11.0))
                .text_color(self.editor.theme.dim)
                .child(SharedString::from(format!(
                    "{:.0} ms Tippen→Bild · {:.1} ms Render",
                    self.latency_ms, self.render_ms
                )))
                .child(SharedString::from(self.status.clone())),
        )
        .into_any_element()
    }

    fn render_find(&self) -> AnyElement {
        let find = &self.editor.find;
        let count = if find.matches.is_empty() {
            "kein Treffer".to_string()
        } else {
            format!("{} von {}", find.current + 1, find.matches.len())
        };
        let mut row = div()
            .h(px(32.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .px(px(10.0))
            .bg(self.editor.theme.chrome)
            .border_b_1()
            .border_color(self.editor.theme.border)
            .text_size(px(11.5))
            .text_color(self.editor.theme.text)
            .child(SharedString::from("Suchen"))
            .child(self.render_field(&find.query, self.find_focus == 1, 240.0));
        if find.replace_field {
            row = row
                .child(SharedString::from("Ersetzen"))
                .child(self.render_field(&find.replacement, self.find_focus == 2, 200.0));
        }
        row.child(
            div()
                .text_color(self.editor.theme.dim)
                .child(SharedString::from(count)),
        )
        .into_any_element()
    }

    fn render_field(&self, text: &str, focused: bool, width: f32) -> AnyElement {
        div()
            .h(px(21.0))
            .w(px(width))
            .px(px(6.0))
            .flex()
            .items_center()
            .rounded(px(4.0))
            .bg(if focused {
                self.editor.theme.bg_selection
            } else {
                self.editor.theme.bg
            })
            .text_color(self.editor.theme.text)
            .child(SharedString::from(if text.is_empty() && !focused {
                "…".to_string()
            } else {
                format!("{text}{}", if focused { "│" } else { "" })
            }))
            .into_any_element()
    }

    fn render_status(&self, cx: &mut Context<Self>) -> AnyElement {
        let buffer = self.editor.buffer();
        let (line, column) = buffer
            .selections
            .last()
            .map(|s| buffer.position(s.head))
            .unwrap_or((0, 0));
        let problems = self.editor.diagnostics.len();
        let lsp_state = if self.lsp.is_some() {
            if self.lsp_ready {
                "SourceKit bereit"
            } else {
                "SourceKit startet"
            }
        } else {
            "ohne SourceKit"
        };
        let message = self
            .editor
            .diagnostics
            .first()
            .map(|d| format!("Zeile {}: {}", d.line + 1, d.message))
            .unwrap_or_default();

        div()
            .h(px(22.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(12.0))
            .bg(self.editor.theme.chrome)
            .border_t_1()
            .border_color(self.editor.theme.border)
            .text_size(px(10.5))
            .text_color(self.editor.theme.dim)
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(SharedString::from(format!(
                        "Ln {}, Sp {} · {} Zeilen",
                        line + 1,
                        column + 1,
                        buffer.line_count()
                    )))
                    .child(
                        div()
                            .id("problems")
                            .px(px(4.0))
                            .rounded(px(3.0))
                            .when(problems > 0, |this| {
                                this.text_color(self.editor.theme.error)
                                    .hover(|this| this.bg(self.editor.theme.bg_current_line))
                                    .on_click(cx.listener(|studio, _event, _window, cx| {
                                        studio.open_problems();
                                        cx.notify();
                                    }))
                            })
                            .child(SharedString::from(format!("{} · {} Probleme", lsp_state, problems))),
                    )
                    .child(SharedString::from(message)),
            )
            .child(SharedString::from("⌘S speichern · ⌘F suchen · Ctrl+Leerzeichen vervollständigen"))
            .into_any_element()
    }

    fn render_popup(&self) -> Option<AnyElement> {
        let popup = self.popup.as_ref()?;
        let theme = self.editor.theme;
        match popup {
            Popup::Completion { items, index, anchor } => {
                let mut list = div()
                    .flex()
                    .flex_col()
                    .p(px(4.0))
                    .rounded(px(6.0))
                    .bg(theme.chrome)
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(11.0))
                    .text_color(theme.text);
                for (position, item) in items.iter().take(10).enumerate() {
                    let selected = position == *index;
                    list = list.child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(3.0))
                            .flex()
                            .gap_2()
                            .when(selected, |this| this.bg(theme.bg_selection))
                            .child(SharedString::from(item.label.clone()))
                            .child(
                                div()
                                    .text_color(theme.dim)
                                    .child(SharedString::from(item.detail.clone())),
                            ),
                    );
                }
                Some(
                    div()
                        .absolute()
                        .left(px(anchor.0))
                        .top(px(anchor.1))
                        .child(list)
                        .into_any_element(),
                )
            }
            Popup::Hover { text, anchor } => Some(
                div()
                    .absolute()
                    .left(px(anchor.0))
                    .top(px(anchor.1))
                    .max_w(px(420.0))
                    .p(px(8.0))
                    .rounded(px(5.0))
                    .bg(theme.chrome)
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(11.0))
                    .text_color(theme.text)
                    .child(SharedString::from(text.clone()))
                    .into_any_element(),
            ),
            Popup::Symbols { items, index } => {
                let mut list = div()
                    .flex()
                    .flex_col()
                    .p(px(4.0))
                    .w(px(340.0))
                    .rounded(px(6.0))
                    .bg(theme.chrome)
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(11.0))
                    .text_color(theme.text);
                for (position, item) in items.iter().take(14).enumerate() {
                    let selected = position == *index;
                    list = list.child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .when(selected, |this| this.bg(theme.bg_selection))
                            .child(SharedString::from(format!("{}  Zeile {}", item.name, item.line + 1))),
                    );
                }
                Some(
                    div()
                        .absolute()
                        .left(px(120.0))
                        .top(px(70.0))
                        .child(list)
                        .into_any_element(),
                )
            }
            Popup::Problems { items, index } => {
                let mut list = div()
                    .flex()
                    .flex_col()
                    .p(px(4.0))
                    .w(px(460.0))
                    .rounded(px(6.0))
                    .bg(theme.chrome)
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(11.0))
                    .text_color(theme.text);
                for (position, item) in items.iter().take(14).enumerate() {
                    let selected = position == *index;
                    list = list.child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(3.0))
                            .text_color(if item.severity <= 2 { theme.error } else { theme.dim })
                            .when(selected, |this| this.bg(theme.bg_selection))
                            .child(SharedString::from(format!(
                                "Zeile {}: {}",
                                item.line + 1,
                                item.message
                            ))),
                    );
                }
                Some(
                    div()
                        .absolute()
                        .left(px(120.0))
                        .top(px(70.0))
                        .child(list)
                        .into_any_element(),
                )
            }
            Popup::Files { items, index } => {
                let mut list = div()
                    .flex()
                    .flex_col()
                    .p(px(4.0))
                    .w(px(320.0))
                    .rounded(px(6.0))
                    .bg(theme.chrome)
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(11.0))
                    .text_color(theme.text);
                for (position, path) in items.iter().take(12).enumerate() {
                    let selected = position == *index;
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("?")
                        .to_string();
                    list = list.child(
                        div()
                            .px(px(6.0))
                            .py(px(3.0))
                            .when(selected, |this| this.bg(theme.bg_selection))
                            .child(SharedString::from(name)),
                    );
                }
                Some(
                    div()
                        .absolute()
                        .left(px(120.0))
                        .top(px(70.0))
                        .child(list)
                        .into_any_element(),
                )
            }
        }
    }

    // ---- folder, files, prompts -------------------------------------------

    fn open_folder(&mut self, cx: &mut Context<Self>) {
        // Start where the user already is, so the folder is one click away.
        let start = self.project.clone();
        self.recents_menu = false;
        // The real macOS panel runs as a sheet, not with `runModal`: it returns
        // at once and reports the choice on the main thread later. The path
        // comes back through a channel, so the app state changes outside any
        // callback.
        let (tx, rx) = async_channel::unbounded::<Option<PathBuf>>();
        let started = self
            .kit
            .as_ref()
            .map(|kit| kit.open_folder(&start, tx))
            .unwrap_or(false);
        if started {
            cx.spawn(async move |this, cx| {
                if let Ok(Some(folder)) = rx.recv().await {
                    this.update(cx, |studio, cx| studio.set_folder(folder, cx))
                        .ok();
                }
            })
            .detach();
        } else if self.kit.is_none() {
            self.status = "Ordnerdialog braucht die Vorschau-Bibliothek".into();
        }
        cx.notify();
    }

    fn set_folder(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if folder == self.project || !folder.is_dir() {
            return;
        }
        self.project = folder.clone();
        self.settings.remember(&folder);
        self.tree = Tree::new(folder.clone());
        self.tree_selected = None;
        self.tree_scroll = 0.0;
        self.layout_path = layout_path_for(&folder);
        self.conflict = None;
        self.prompt = None;
        self.recents_menu = false;
        // Files of the old folder do not belong to this one.
        self.editor.buffers.retain(|buffer| {
            buffer
                .path
                .as_ref()
                .map(|path| path.starts_with(&folder))
                .unwrap_or(false)
        });
        self.editor.active = 0;
        if self.editor.buffers.is_empty() {
            // Open the first file right away, or keep a scratch buffer.
            match first_file(&folder) {
                Some(path) => {
                    self.editor.open(path);
                }
                None => self.editor.buffers.push(buffer::Buffer::empty()),
            }
        }
        self.editor.folds.clear();
        self.preview_diagnostics.clear();
        self.lsp_diagnostics.clear();
        self.merge_diagnostics();
        self.lsp = None;
        self.lsp_pending.clear();
        self.lsp_ready = false;
        self.lsp_version = 0;
        self.start_lsp(&self.project.clone(), cx);
        self.status = SharedString::from(format!(
            "Ordner: {}",
            self.project.file_name().and_then(|n| n.to_str()).unwrap_or("?")
        ));
        self.last_source.clear();
        self.preview_spans.clear();
        self.preview_truncated = false;
        self.watch_disk(cx);
        self.after_edit(cx);
    }

    fn open_tree_row(&mut self, path: PathBuf, is_dir: bool, cx: &mut Context<Self>) {
        if is_dir {
            self.tree.toggle(&path);
            cx.notify();
            return;
        }
        self.tree_selected = Some(path.clone());
        self.tree.expand_to(&path);
        if self.editor.open(path) {
            self.open_lsp_document();
            self.restore_scroll();
            self.after_edit(cx);
        } else {
            self.status = SharedString::from(self.editor.status.clone());
            cx.notify();
        }
    }

    fn start_new_file(&mut self) {
        let dir = self
            .tree_selected
            .as_ref()
            .map(|path| {
                if path.is_dir() {
                    path.clone()
                } else {
                    path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| self.project.clone())
                }
            })
            .unwrap_or_else(|| self.project.clone());
        self.prompt = Some(Prompt::NewFile { dir, text: String::new() });
    }

    fn start_delete(&mut self) {
        let Some(path) = self.tree_selected.clone() else {
            self.status = "Zuerst eine Datei wählen".into();
            return;
        };
        if path.is_dir() {
            return;
        }
        self.prompt = Some(Prompt::Delete { path });
    }

    fn confirm_prompt(&mut self, cx: &mut Context<Self>) {
        match self.prompt.take() {
            Some(Prompt::NewFile { dir, text }) => match workspace::create_file(&dir, &text) {
                Ok(path) => {
                    self.tree_selected = Some(path.clone());
                    self.editor.open(path);
                    self.open_lsp_document();
                    self.status = "Neue Datei angelegt".into();
                    self.after_edit(cx);
                }
                Err(error) => self.status = SharedString::from(format!("Anlegen: {error}")),
            },
            Some(Prompt::Close { index }) => self.save_and_close(index, cx),
            Some(Prompt::Delete { path }) => match std::fs::remove_file(&path) {
                Ok(()) => {
                    if let Some(index) = self
                        .editor
                        .buffers
                        .iter()
                        .position(|buffer| buffer.path.as_deref() == Some(path.as_path()))
                    {
                        self.editor.buffers.remove(index);
                        if self.editor.buffers.is_empty() {
                            self.editor.buffers.push(buffer::Buffer::empty());
                        }
                        self.editor.active = self.editor.active.min(self.editor.buffers.len() - 1);
                    }
                    self.tree_selected = None;
                    self.status = "Datei gelöscht".into();
                    self.after_edit(cx);
                }
                Err(error) => self.status = SharedString::from(format!("Löschen: {error}")),
            },
            None => {}
        }
        cx.notify();
    }

    fn reload_active(&mut self, cx: &mut Context<Self>) {
        match self.editor.buffer_mut().reload() {
            Ok(()) => {
                self.conflict = None;
                self.editor.refresh();
                self.status = "Von der Platte neu geladen".into();
                self.after_edit(cx);
            }
            Err(error) => self.status = SharedString::from(format!("Neu laden: {error}")),
        }
    }

    fn overwrite_active(&mut self, cx: &mut Context<Self>) {
        self.conflict = None;
        self.save(cx);
        self.status = "Auf die Platte geschrieben".into();
    }

    /// Keep the scroll position of the file we leave.
    fn remember_scroll(&mut self) {
        if let Some(path) = self.editor.buffer().path.clone() {
            self.scrolls.insert(path, self.editor.scroll);
        }
    }

    fn restore_scroll(&mut self) {
        let scroll = self
            .editor
            .buffer()
            .path
            .as_ref()
            .and_then(|path| self.scrolls.get(path).copied());
        self.editor.scroll = scroll.unwrap_or(point(px(0.), px(0.)));
    }

    fn switch_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.editor.buffers.len() || index == self.editor.active {
            return;
        }
        self.remember_scroll();
        self.editor.active = index;
        self.editor.folds.clear();
        self.restore_scroll();
        self.editor.refresh();
        let path = self.editor.buffer().path.clone();
        if let Some(path) = path {
            self.tree_selected = Some(path.clone());
            self.tree.expand_to(&path);
        }
        self.open_lsp_document();
        self.sync_lsp(cx);
        self.request_preview(cx, true);
        cx.notify();
    }

    fn close_tab(&mut self, cx: &mut Context<Self>) {
        let index = self.editor.active;
        let Some(buffer) = self.editor.buffers.get(index) else { return };
        if self.editor.buffers.len() == 1 {
            self.status = "Die letzte Datei bleibt offen".into();
            cx.notify();
            return;
        }
        if buffer.dirty {
            self.prompt = Some(Prompt::Close { index });
            cx.notify();
            return;
        }
        self.discard_tab(index, cx);
    }

    fn discard_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        self.remember_scroll();
        if let Some(path) = self.editor.buffers.get(index).and_then(|b| b.path.clone()) {
            self.scrolls.remove(&path);
        }
        self.prompt = None;
        self.editor.close_tab(index);
        self.restore_scroll();
        self.editor.refresh();
        self.sync_lsp(cx);
        self.request_preview(cx, true);
        cx.notify();
    }

    fn save_and_close(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.editor.buffers.len() {
            return;
        }
        self.editor.active = index;
        self.save(cx);
        if !self.editor.buffer().dirty {
            self.discard_tab(index, cx);
        }
    }

    fn open_at(&mut self, path: PathBuf, line: usize, column: usize, cx: &mut Context<Self>) {
        if !self.editor.open(path.clone()) {
            self.status = SharedString::from(self.editor.status.clone());
            return;
        }
        let index = self.editor.buffer().index_of(line, column);
        self.editor.reveal(index);
        self.editor.refresh();
        self.restore_scroll();
        self.tree_selected = Some(path.clone());
        self.tree.expand_to(&path);
        self.open_lsp_document();
        self.after_edit(cx);
        self.status = SharedString::from(format!(
            "{}: Zeile {}",
            self.editor.buffer().name,
            line + 1
        ));
        cx.notify();
    }

    fn open_folder_find(&mut self, cx: &mut Context<Self>) {
        if self.folder_find.is_none() {
            self.folder_find = Some(FolderFind::new());
        }
        self.editor.find.visible = false;
        self.find_focus = 0;
        self.update_folder_find(cx);
    }

    fn update_folder_find(&mut self, cx: &mut Context<Self>) {
        let project = self.project.clone();
        let query = self
            .folder_find
            .as_ref()
            .map(|find| find.query.clone())
            .unwrap_or_default();
        let groups = workspace::search_folder(&project, &query);
        if let Some(find) = &mut self.folder_find {
            find.groups = groups;
        }
        self.folder_find_index = 0;
        cx.notify();
    }

    fn step_folder_find(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(find) = &self.folder_find else { return };
        let flat = find.flat();
        if flat.is_empty() {
            self.status = "Kein Treffer im Ordner".into();
            cx.notify();
            return;
        }
        let index = if forward {
            (self.folder_find_index + 1) % flat.len()
        } else {
            (self.folder_find_index + flat.len() - 1) % flat.len()
        };
        self.folder_find_index = index;
        let (path, line, column) = flat[index].clone();
        self.open_at(path, line, column, cx);
    }

    fn open_problems(&mut self) {
        if self.editor.diagnostics.is_empty() {
            self.status = "Keine Probleme".into();
            return;
        }
        let mut items = self.editor.diagnostics.clone();
        items.sort_by_key(|item| item.line);
        self.popup = Some(Popup::Problems { items, index: 0 });
    }

    /// Watch the project with real file system events, so a change is noticed
    /// at once and nothing polls the disk.
    fn watch_disk(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = async_channel::bounded::<Vec<PathBuf>>(1);
        self.watcher = fsevents::watch(&self.project, tx);
        if self.watcher.is_none() {
            eprintln!("[watch] FSEvents unavailable; no live file watch");
        }
        cx.spawn(async move |this, cx| {
            while let Ok(paths) = rx.recv().await {
                let at = Instant::now();
                // A Swift file that is not open still belongs to the preview.
                let mut source_changed = false;
                let mut data_changed = false;
                for path in &paths {
                    // SourceKit writes its build folder; those files are not the
                    // user's code and would rebuild the preview in a loop.
                    if path
                        .components()
                        .any(|part| part.as_os_str() == ".build" || part.as_os_str() == ".swiftstudio")
                    {
                        continue;
                    }
                    match path.extension().and_then(|ext| ext.to_str()) {
                        Some("swift") => source_changed = true,
                        // A JSON file holds sample data the preview reads; the
                        // source text does not change, so force the rebuild.
                        Some("json") => data_changed = true,
                        _ => {}
                    }
                }
                source_changed = source_changed || data_changed;
                if this
                    .update(cx, |studio, cx| {
                        studio.check_disk(cx);
                        if source_changed {
                            if data_changed {
                                studio.last_source.clear();
                            }
                            studio.request_preview(cx, false);
                        }
                    })
                    .is_err()
                {
                    break;
                }
                eprintln!(
                    "[watch] {} Pfade nach {:.1} ms",
                    paths.len(),
                    at.elapsed().as_secs_f64() * 1000.0
                );
            }
        })
        .detach();
    }

    fn check_disk(&mut self, cx: &mut Context<Self>) {
        let mut reloaded = false;
        let mut conflict: Option<PathBuf> = None;
        for index in 0..self.editor.buffers.len() {
            let buffer = &self.editor.buffers[index];
            if !buffer.changed_on_disk() {
                continue;
            }
            let Some(path) = buffer.path.clone() else { continue };
            if buffer.dirty {
                // Unsaved work: ask instead of throwing it away.
                conflict = Some(path);
            } else if self.editor.buffers[index].reload().is_ok() {
                reloaded = true;
            } else {
                conflict = Some(path);
            }
        }
        if self.conflict != conflict {
            self.conflict = conflict;
            cx.notify();
        }
        if reloaded {
            self.editor.refresh();
            self.request_preview(cx, false);
            self.sync_lsp(cx);
            cx.notify();
        }
    }

    // ---- sidebar -----------------------------------------------------------

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.editor.theme;
        let rows = self.tree.rows();
        let dirty: Vec<PathBuf> = self
            .editor
            .buffers
            .iter()
            .filter(|buffer| buffer.dirty)
            .filter_map(|buffer| buffer.path.clone())
            .collect();
        let folder_name = self
            .project
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Ordner")
            .to_string();

        let mut list = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .pt(px(-self.tree_scroll));
        if rows.is_empty() {
            list = list.child(
                div()
                    .p(px(10.0))
                    .text_size(px(10.5))
                    .text_color(theme.dim)
                    .child("Keine .swift-Dateien"),
            );
        }
        let active_path = self.editor.buffer().path.clone();
        for row in rows {
            let selected = self.tree_selected.as_deref() == Some(row.path.as_path())
                || (!row.is_dir && active_path.as_deref() == Some(row.path.as_path()));
            let is_dirty = !row.is_dir && dirty.iter().any(|path| path == &row.path);
            let marker = if row.is_dir {
                if row.expanded {
                    "▾"
                } else {
                    "▸"
                }
            } else if is_dirty {
                "•"
            } else {
                " "
            };
            let color = if row.is_dir || selected {
                theme.text
            } else {
                theme.dim
            };
            let path = row.path.clone();
            let is_dir = row.is_dir;
            list = list.child(
                div()
                    .id(SharedString::from(format!("tree-{}", path.display())))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(21.0))
                    .flex_shrink_0()
                    .pl(px(6.0 + row.depth as f32 * 12.0))
                    .pr(px(6.0))
                    .text_size(px(11.0))
                    .text_color(color)
                    .when(selected, |this| this.bg(theme.bg_selection))
                    .hover(move |this| this.bg(theme.bg_current_line))
                    .on_click(cx.listener(move |studio, _event, _window, cx| {
                        studio.open_tree_row(path.clone(), is_dir, cx);
                    }))
                    .child(
                        div()
                            .w(px(10.0))
                            .text_color(theme.dim)
                            .child(SharedString::from(marker)),
                    )
                    .child(SharedString::from(row.name.clone())),
            );
        }

        let add = div()
            .id("new-file")
            .px(px(6.0))
            .py(px(3.0))
            .rounded(px(4.0))
            .text_size(px(10.5))
            .text_color(theme.text)
            .hover(move |this| this.bg(theme.bg_current_line))
            .on_click(cx.listener(|studio, _event, _window, cx| {
                studio.start_new_file();
                cx.notify();
            }))
            .child("+ Datei");
        let remove = div()
            .id("delete-file")
            .px(px(6.0))
            .py(px(3.0))
            .rounded(px(4.0))
            .text_size(px(10.5))
            .text_color(theme.dim)
            .hover(move |this| this.bg(theme.bg_current_line))
            .on_click(cx.listener(|studio, _event, _window, cx| {
                studio.start_delete();
                cx.notify();
            }))
            .child("Löschen");

        let mut recents = div()
            .absolute()
            .top(px(34.0))
            .left(px(6.0))
            .w(px(240.0))
            .flex()
            .flex_col()
            .p(px(4.0))
            .rounded(px(6.0))
            .bg(theme.chrome)
            .border_1()
            .border_color(theme.border)
            .text_size(px(11.0))
            .text_color(theme.text);
        let recent = self.settings.recent.clone();
        for (index, path) in recent.iter().take(8).enumerate() {
            let target = path.clone();
            let label = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("?")
                .to_string();
            let full = path.to_string_lossy().to_string();
            recents = recents.child(
                div()
                    .id(SharedString::from(format!("recent-{index}")))
                    .px(px(6.0))
                    .py(px(3.0))
                    .rounded(px(3.0))
                    .hover(move |this| this.bg(theme.bg_current_line))
                    .on_click(cx.listener(move |studio, _event, _window, cx| {
                        studio.recents_menu = false;
                        studio.set_folder(target.clone(), cx);
                        cx.notify();
                    }))
                    .child(SharedString::from(format!("{label}  ·  {full}"))),
            );
        }

        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .px(px(8.0))
            .h(px(34.0))
            .flex_shrink_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(11.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(SharedString::from(folder_name)),
            )
            .child(
                div()
                    .id("open-folder")
                    .px(px(5.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .text_size(px(10.0))
                    .text_color(theme.dim)
                    .hover(move |this| this.bg(theme.bg_current_line))
                    .on_click(cx.listener(|studio, _event, _window, cx| studio.open_folder(cx)))
                    .child("Ordner…"),
            )
            .child(
                div()
                    .id("recents")
                    .px(px(5.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .text_size(px(10.0))
                    .text_color(theme.dim)
                    .hover(move |this| this.bg(theme.bg_current_line))
                    .on_click(cx.listener(|studio, _event, _window, cx| {
                        studio.recents_menu = !studio.recents_menu;
                        cx.notify();
                    }))
                    .child("Zuletzt"),
            );

        div()
            .relative()
            .w(px(196.0))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.chrome)
            .border_r_1()
            .border_color(theme.border)
            .on_scroll(cx.listener(|studio, event: &ScrollEvent, _window, cx| {
                let dy = match event.delta {
                    ScrollDelta::Pixels(delta) => f32::from(delta.y),
                    ScrollDelta::Lines(delta) => delta.y * 20.0,
                };
                studio.tree_scroll = (studio.tree_scroll - dy).max(0.0);
                cx.notify();
            }))
            .child(header)
            .child(list)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px(px(6.0))
                    .h(px(26.0))
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(add)
                    .child(remove),
            )
            .when(self.recents_menu, |this| this.child(recents))
            .into_any_element()
    }

    // ---- prompt and conflict -----------------------------------------------

    fn render_prompt(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let prompt = self.prompt.as_ref()?;
        let theme = self.editor.theme;
        if let Prompt::Close { index } = prompt {
            let index = *index;
            let name = self
                .editor
                .buffers
                .get(index)
                .map(|buffer| buffer.name.clone())
                .unwrap_or_default();
            let button = |id: &'static str, label: &'static str, theme: theme::Theme| {
                div()
                    .id(id)
                    .px(px(9.0))
                    .py(px(3.0))
                    .rounded(px(4.0))
                    .text_size(px(11.0))
                    .text_color(theme.text)
                    .child(label)
            };
            let save = button("close-save", "Speichern", theme)
                .hover(move |this| this.bg(theme.bg_current_line))
                .on_click(cx.listener(move |studio, _event, _window, cx| {
                    studio.save_and_close(index, cx);
                }));
            let discard = button("close-discard", "Verwerfen", theme)
                .hover(move |this| this.bg(theme.bg_current_line))
                .on_click(cx.listener(move |studio, _event, _window, cx| {
                    studio.discard_tab(index, cx);
                }));
            return Some(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(gpui::rgba(0x00000066))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .w(px(380.0))
                            .p(px(16.0))
                            .rounded(px(8.0))
                            .bg(theme.chrome)
                            .border_1()
                            .border_color(theme.border)
                            .text_size(px(12.0))
                            .text_color(theme.text)
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(SharedString::from(format!(
                                        "{name} hat ungespeicherte Änderungen"
                                    ))),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.dim)
                                    .child("Enter speichert · ⌘D verwirft · Esc bricht ab"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(save)
                                    .child(discard),
                            ),
                    )
                    .into_any_element(),
            );
        }
        let (title, hint, field) = match prompt {
            Prompt::NewFile { text, .. } => (
                "Neue Datei",
                "Enter anlegen · Esc abbrechen",
                format!("{text}│"),
            ),
            Prompt::Close { .. } => unreachable!(),
            Prompt::Delete { path } => (
                "Datei löschen?",
                "Enter löschen · Esc abbrechen",
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        };
        Some(
            div()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x00000066))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .w(px(360.0))
                        .p(px(16.0))
                        .rounded(px(8.0))
                        .bg(theme.chrome)
                        .border_1()
                        .border_color(theme.border)
                        .text_size(px(12.0))
                        .text_color(theme.text)
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(SharedString::from(title)),
                        )
                        .child(
                            div()
                                .h(px(24.0))
                                .px(px(6.0))
                                .flex()
                                .items_center()
                                .rounded(px(4.0))
                                .bg(theme.bg)
                                .border_1()
                                .border_color(theme.accent)
                                .child(SharedString::from(field)),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.dim)
                                .child(SharedString::from(hint)),
                        ),
                )
                .into_any_element(),
        )
    }

    fn render_folder_find(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let find = self.folder_find.as_ref()?;
        let theme = self.editor.theme;
        let count = if find.query.is_empty() {
            "Tippen, dann Enter".to_string()
        } else {
            let files = find.groups.len();
            format!(
                "{} Treffer in {} {}",
                find.total(),
                files,
                if files == 1 { "Datei" } else { "Dateien" }
            )
        };
        let bar = div()
            .h(px(32.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .px(px(10.0))
            .bg(theme.chrome)
            .border_b_1()
            .border_color(theme.border)
            .text_size(px(11.5))
            .text_color(theme.text)
            .child("Im Ordner")
            .child(self.render_field(&find.query, true, 240.0))
            .child(div().text_color(theme.dim).child(SharedString::from(count)))
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(theme.dim)
                    .child("Enter nächster Treffer · ⇧Enter zurück · Esc schliesst"),
            );

        let mut list = div()
            .flex()
            .flex_col()
            .max_h(px(260.0))
            .overflow_hidden()
            .flex_shrink_0()
            .bg(theme.chrome)
            .border_b_1()
            .border_color(theme.border)
            .text_size(px(11.0))
            .text_color(theme.text);

        if !find.query.is_empty() && find.groups.is_empty() {
            list = list.child(
                div()
                    .px(px(10.0))
                    .py(px(4.0))
                    .text_color(theme.dim)
                    .child("Kein Treffer"),
            );
        }

        for group in &find.groups {
            let relative = group
                .path
                .strip_prefix(&self.project)
                .unwrap_or(&group.path)
                .display()
                .to_string();
            let mut header = div()
                .id(SharedString::from(format!("group-{}", group.path.display())))
                .px(px(10.0))
                .py(px(2.0))
                .flex()
                .items_center()
                .gap_2()
                .bg(theme.bg_current_line)
                .child(SharedString::from(relative))
                .child(
                    div()
                        .text_color(theme.dim)
                        .child(SharedString::from(format!("{}", group.hits.len()))),
                );
            if let Some(hit) = group.hits.first() {
                let path = group.path.clone();
                let (line, column) = (hit.line, hit.column);
                header = header.on_click(cx.listener(
                    move |studio, _event, _window, cx| {
                        studio.open_at(path.clone(), line, column, cx);
                    },
                ));
            }
            list = list.child(header);
            for hit in group.hits.iter().take(4) {
                let path = group.path.clone();
                let (line, column) = (hit.line, hit.column);
                let text = format!("{:>4}  {}", hit.line + 1, hit.text);
                list = list.child(
                    div()
                        .id(SharedString::from(format!(
                            "hit-{}-{}",
                            group.path.display(),
                            hit.line
                        )))
                        .px(px(22.0))
                        .py(px(1.0))
                        .text_color(theme.dim)
                        .hover(move |this| this.bg(theme.bg_current_line))
                        .on_click(cx.listener(move |studio, _event, _window, cx| {
                            studio.open_at(path.clone(), line, column, cx);
                        }))
                        .child(SharedString::from(text)),
                );
            }
        }

        Some(
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .child(bar)
                .child(list)
                .into_any_element(),
        )
    }

    fn render_conflict(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let path = self.conflict.as_ref()?;
        let theme = self.editor.theme;
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Datei");
        let button = |id: &'static str, label: &'static str, theme: theme::Theme| {
            div()
                .id(id)
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .text_size(px(10.5))
                .text_color(theme.text)
                .child(label)
        };
        let reload = button("conflict-reload", "Neu laden", theme)
            .hover(move |this| this.bg(theme.bg_current_line))
            .on_click(cx.listener(|studio, _event, _window, cx| studio.reload_active(cx)));
        let overwrite = button("conflict-overwrite", "Überschreiben", theme)
            .hover(move |this| this.bg(theme.bg_current_line))
            .on_click(cx.listener(|studio, _event, _window, cx| studio.overwrite_active(cx)));
        let ignore = button("conflict-ignore", "Später", theme)
            .hover(move |this| this.bg(theme.bg_current_line))
            .on_click(cx.listener(|studio, _event, _window, cx| {
                studio.conflict = None;
                cx.notify();
            }));
        Some(
            div()
                .h(px(30.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_3()
                .px(px(10.0))
                .bg(theme.chrome)
                .border_b_1()
                .border_color(theme.error)
                .text_size(px(11.0))
                .text_color(theme.error)
                .child(SharedString::from(format!(
                    "{name} wurde auf der Platte geändert"
                )))
                .child(reload)
                .child(overwrite)
                .child(ignore)
                .into_any_element(),
        )
    }

    // ---- canvas ------------------------------------------------------------

    fn save_layout(&self) {
        let layout = Layout {
            split: self.split,
            device: self.canvas.device().id.to_string(),
            landscape: self.canvas.landscape,
            zoom: match self.canvas.zoom {
                Zoom::Fit => 0.0,
                Zoom::Fixed(value) => value,
            },
            dark: self.dark,
        };
        if let Some(parent) = self.layout_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(&layout) {
            let _ = std::fs::write(&self.layout_path, text);
        }
    }

    fn set_device(&mut self, index: usize, cx: &mut Context<Self>) {
        self.canvas.device = index.min(DEVICES.len() - 1);
        self.device_menu = false;
        self.save_layout();
        self.request_preview(cx, true);
        cx.notify();
    }

    fn rotate(&mut self, cx: &mut Context<Self>) {
        self.canvas.landscape = !self.canvas.landscape;
        self.save_layout();
        self.request_preview(cx, true);
        cx.notify();
    }

    fn set_zoom(&mut self, zoom: Zoom, cx: &mut Context<Self>) {
        self.canvas.zoom = zoom;
        self.save_layout();
        cx.notify();
    }

    fn render_stage(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.editor.theme;
        let slot = self.screen_bounds.clone();
        self.sync_geometry();
        // The first frame records the screen rect while it paints, so the
        // geometry is not known yet. Retry shortly after, also when the window
        // starts in the background and does not get another frame by itself.
        if self.screen_bounds.lock().unwrap().is_none() {
            let executor = cx.background_executor().clone();
            cx.spawn(async move |this, cx| {
                executor.timer(Duration::from_millis(80)).await;
                let _ = this.update(cx, |studio, cx| {
                    studio.sync_geometry();
                    cx.notify();
                });
            })
            .detach();
        }
        let frame = canvas::device_frame(&self.canvas, theme, slot);

        let mut menu = div()
            .absolute()
            .top(px(28.0))
            .left(px(8.0))
            .w(px(200.0))
            .flex()
            .flex_col()
            .p(px(4.0))
            .rounded(px(6.0))
            .bg(theme.chrome)
            .border_1()
            .border_color(theme.border)
            .text_size(px(11.0))
            .text_color(theme.text);
        for (index, device) in DEVICES.iter().enumerate() {
            let selected = index == self.canvas.device;
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("device-{index}")))
                    .px(px(6.0))
                    .py(px(3.0))
                    .rounded(px(3.0))
                    .when(selected, |this| this.bg(theme.bg_selection))
                    .hover(move |this| this.bg(theme.bg_current_line))
                    .child(SharedString::from(device.name))
                    .on_click(cx.listener(move |studio, _event, _window, cx| {
                        studio.set_device(index, cx);
                    })),
            );
        }
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(if theme.dark { rgb(0x17171a) } else { rgb(0xececef) })
            .child(canvas::toolbar(
                &self.canvas,
                theme,
                cx.listener(|studio, _event, _window, cx| {
                    studio.device_menu = !studio.device_menu;
                    cx.notify();
                }),
                cx.listener(|studio, _event, _window, cx| {
                    studio.canvas.cycle_zoom(false);
                    let zoom = studio.canvas.zoom;
                    studio.set_zoom(zoom, cx);
                }),
                cx.listener(|studio, _event, _window, cx| studio.set_zoom(Zoom::Fit, cx)),
                cx.listener(|studio, _event, _window, cx| studio.rotate(cx)),
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(12.0))
                    .child(frame),
            )
            .when(self.device_menu, |this| this.child(menu))
            .into_any_element()
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.editor.theme;
        let doc = self.editor.paint.clone();
        let origin = self.editor.origin.clone();

        let viewport = window.viewport_size();
        self.body_width = f32::from(viewport.width).max(600.0);
        let editor_width = (self.body_width * self.split).max(320.0);
        let chrome = 38.0 + 26.0 + 22.0 + if self.editor.find.visible { 32.0 } else { 0.0 };
        self.canvas.available = (
            (self.body_width - editor_width - 6.0 - 32.0).max(80.0),
            (f32::from(viewport.height) - chrome - 32.0).max(80.0),
        );

        // A wide, quiet grab strip with a one pixel line inside, so a drag does
        // not leave the element before the pointer is released.
        let line = if self.dragging_split {
            theme.accent
        } else {
            theme.border
        };
        let splitter = div()
            .id("splitter")
            .w(px(9.0))
            .h_full()
            .flex_shrink_0()
            .flex()
            .justify_center()
            .hover(move |this| this.bg(theme.bg_current_line))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|studio, _event: &MouseDownEvent, _window, cx| {
                    studio.dragging_split = true;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(
                |studio, event: &MouseMoveEvent, _window, cx| {
                    if !studio.dragging_split {
                        return;
                    }
                    let ratio = f32::from(event.position.x) / studio.body_width.max(1.0);
                    studio.split = ratio.clamp(0.25, 0.85);
                    cx.notify();
                },
            ))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|studio, _event: &MouseUpEvent, _window, cx| {
                    if studio.dragging_split {
                        studio.dragging_split = false;
                        studio.save_layout();
                        cx.notify();
                    }
                }),
            )
            .child(div().w(px(1.0)).h_full().bg(line));

        let mut editor_area = div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .bg(theme.bg)
            .track_focus(&self.focus)
            .key_context("Editor")
            .on_key_down(cx.listener(|studio, event: &KeyDownEvent, _window, cx| {
                studio.handle_key(event, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|studio, event: &MouseDownEvent, window, cx| {
                    studio.on_mouse_down(event, window, cx);
                }),
            )
            .on_mouse_move(cx.listener(|studio, event: &MouseMoveEvent, _window, cx| {
                studio.on_mouse_move(event, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|studio, event: &MouseUpEvent, _window, cx| {
                    studio.on_mouse_up(event, cx);
                }),
            )
            .on_scroll(cx.listener(|studio, event: &ScrollEvent, _window, cx| {
                let (dx, dy) = match event.delta {
                    ScrollDelta::Pixels(delta) => (f32::from(delta.x), f32::from(delta.y)),
                    ScrollDelta::Lines(delta) => (delta.x * 24.0, delta.y * 24.0),
                };
                studio.editor.scroll_by(dx, dy);
                cx.notify();
            }))
            .child(editor::element(doc, origin));

        if let Some(popup) = self.render_popup() {
            // The editor paints on a canvas, which draws after plain elements.
            editor_area = editor_area.child(gpui::deferred(popup));
        }

        let sidebar = self.render_sidebar(cx);
        let folder_panel = self.render_folder_find(cx);
        let mut editor_column = div()
            .h_full()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col();
        if self.editor.find.visible {
            editor_column = editor_column.child(self.render_find());
        }
        if let Some(panel) = folder_panel {
            editor_column = editor_column.child(panel);
        }
        editor_column = editor_column.child(editor_area);
        let left = div()
            .h_full()
            .flex()
            .flex_shrink_0()
            .w(px(editor_width))
            .child(sidebar)
            .child(editor_column);
        let stage = self.render_stage(cx);

        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg)
            .text_color(theme.text)
            .font_family("SF Pro Text")
            .child(self.render_toolbar(cx));
        if let Some(bar) = self.render_conflict(cx) {
            root = root.child(bar);
        }

        root = root
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .on_mouse_move(cx.listener(
                        |studio, event: &MouseMoveEvent, _window, cx| {
                            if studio.dragging_split {
                                let ratio =
                                    f32::from(event.position.x) / studio.body_width.max(1.0);
                                studio.split = ratio.clamp(0.25, 0.85);
                                        cx.notify();
                            }
                        },
                    ))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|studio, _event: &MouseUpEvent, _window, cx| {
                            if studio.dragging_split {
                                studio.dragging_split = false;
                                studio.save_layout();
                                cx.notify();
                            }
                        }),
                    )
                    .child(left)
                    .child(splitter)
                    .child(stage),
            )
            .child(self.render_status(cx));
        if let Some(prompt) = self.render_prompt(cx) {
            root = root.child(gpui::deferred(prompt));
        }
        root
    }
}

fn utf16_column(buffer: &buffer::Buffer, line: usize, column: usize) -> usize {
    buffer
        .line_text(line)
        .chars()
        .take(column)
        .map(|c| c.len_utf16())
        .sum()
}

fn collect_swift_files(dir: &PathBuf, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name == ".build" || name == ".git" || name.starts_with('.') {
                continue;
            }
            collect_swift_files(&path, depth + 1, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("swift") {
            out.push(path);
        }
    }
}

/// The folder to work in: environment, then the last one, then the sample
/// that ships inside the app bundle, then the checkout.
fn start_folder(settings: &Settings) -> PathBuf {
    if let Ok(path) = std::env::var("SWIFTSTUDIO_PROJECT") {
        let path = PathBuf::from(path);
        if path.is_dir() {
            return path;
        }
    }
    if let Some(folder) = &settings.folder {
        if folder.is_dir() {
            return folder.clone();
        }
    }
    if let Some(folder) = bundled_sample() {
        return folder;
    }
    if let Some(folder) = checkout_sample() {
        return folder;
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// `Swift Studio.app/Contents/Resources/Sample`, next to the binary.
fn bundled_sample() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let resources = exe.parent()?.parent()?.join("Resources/Sample");
    resources.is_dir().then_some(resources)
}

fn checkout_sample() -> Option<PathBuf> {
    let starts: Vec<PathBuf> = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
        .into_iter()
        .chain(std::env::current_dir().ok())
        .collect();
    for start in starts {
        let mut base = start;
        for _ in 0..6 {
            for candidate in ["samples/Library", "sample"] {
                let path = base.join(candidate);
                if path.is_dir() {
                    return Some(path.canonicalize().unwrap_or(path));
                }
            }
            if !base.pop() {
                break;
            }
        }
    }
    None
}

/// Where the window layout lives. A read-only folder (the bundle) falls back to
/// the user's Library.
fn layout_path_for(project: &PathBuf) -> PathBuf {
    let local = project.join(".swiftstudio").join("session.json");
    if local.parent().map(|dir| dir.is_dir()).unwrap_or(false) || std::fs::create_dir_all(local.parent().unwrap()).is_ok() {
        return local;
    }
    Settings::path().with_file_name("session.json")
}

/// The file to show when the folder opens.
fn first_file(folder: &PathBuf) -> Option<PathBuf> {
    let mut items = Vec::new();
    collect_swift_files(folder, 0, &mut items);
    items.sort();
    let preferred = ["ContentView.swift", "Library.swift", "App.swift"];
    for name in preferred {
        if let Some(path) = items.iter().find(|path| {
            path.file_name().and_then(|n| n.to_str()) == Some(name)
        }) {
            return Some(path.clone());
        }
    }
    items.into_iter().next()
}

const SAMPLE_DOC: &str = "import SwiftUI\n\nstruct ContentView: View {\n    var body: some View {\n        Text(\"Hallo\")\n    }\n}\n";

fn main() {
    let started = *PROCESS_START.get_or_init(Instant::now);
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1280.0), px(840.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("Swift Studio".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| Studio::new(window, cx));
                    let focus = view.read(cx).focus.clone();
                    window.focus(&focus, cx);
                    view
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
            eprintln!("[smoke] window opened after {:?}", started.elapsed());
        });
}
