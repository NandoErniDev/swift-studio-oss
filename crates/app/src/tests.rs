//! Unit tests for the editor logic and a small performance guard.
//! These do not open a window: they drive the buffer and the editor directly.

use std::time::Instant;

use crate::buffer::{Buffer, Selection};
use crate::editor::Editor;
use crate::theme::Theme;

fn text(buffer: &Buffer) -> String {
    buffer.rope.to_string()
}

#[test]
fn insert_and_undo_are_grouped() {
    let mut buffer = Buffer::from_text("");
    buffer.insert("abc");
    buffer.insert("def");
    assert_eq!(text(&buffer), "abcdef");
    buffer.undo();
    assert_eq!(text(&buffer), "", "both edits share one undo group");
    buffer.redo();
    assert_eq!(text(&buffer), "abcdef");
}

#[test]
fn typing_replaces_the_selection() {
    let mut buffer = Buffer::from_text("let name = 1");
    buffer.selections = vec![Selection { anchor: 4, head: 8 }];
    buffer.insert("title");
    assert_eq!(text(&buffer), "let title = 1");
    assert_eq!(buffer.selections[0].head, 9);
}

#[test]
fn block_indent_applies_to_all_selected_lines() {
    let mut buffer = Buffer::from_text("a\nb\nc\n");
    buffer.selections = vec![Selection { anchor: 0, head: 3 }];
    buffer.indent(false);
    assert_eq!(text(&buffer), "    a\n    b\nc\n");
    buffer.selections = vec![Selection { anchor: 0, head: buffer.len_chars() }];
    buffer.indent(true);
    assert_eq!(text(&buffer), "a\nb\nc\n");
}

#[test]
fn word_navigation_stops_at_punctuation() {
    let buffer = Buffer::from_text("let counter = 12");
    assert_eq!(buffer.word_start(8), 4);
    assert_eq!(buffer.word_end(8), 11);
}

#[test]
fn editor_closes_brackets_and_skips_the_closer() {
    let mut editor = Editor::new(Theme::dark());
    editor.buffers[0] = Buffer::from_text("");
    editor.refresh();
    editor.type_char('(');
    assert_eq!(editor.buffer().text(), "()");
    assert_eq!(editor.buffer().selections[0].head, 1);
    editor.type_char(')');
    assert_eq!(editor.buffer().text(), "()", "typing the closer skips over it");
    assert_eq!(editor.buffer().selections[0].head, 2);
}

#[test]
fn newline_keeps_the_indent_and_adds_one_level() {
    let mut editor = Editor::new(Theme::dark());
    editor.buffers[0] = Buffer::from_text("    if ready {");
    editor.refresh();
    editor.set_caret(14, false);
    editor.newline();
    assert_eq!(editor.buffer().text(), "    if ready {\n        ");
}

#[test]
fn folding_finds_the_matching_brace() {
    let source = "struct A {\n    func f() {\n        x()\n    }\n}\nlet b = 1\n";
    let mut editor = Editor::new(Theme::dark());
    editor.buffers[0] = Buffer::from_text(source);
    editor.refresh();
    assert_eq!(editor.fold_candidate(0), Some(4));
    assert_eq!(editor.fold_candidate(1), Some(3));
    editor.toggle_fold(0);
    let rows = editor.visible_rows();
    assert_eq!(rows[0].hidden_end, Some(4), "fold hides the body");
    assert!(
        !rows.iter().any(|r| r.line > 0 && r.line < 5),
        "hidden lines are not painted"
    );
}

#[test]
fn search_finds_and_replaces_all() {
    let mut editor = Editor::new(Theme::dark());
    editor.buffers[0] = Buffer::from_text("Text(\"a\")\nText(\"a\")\n");
    editor.refresh();
    editor.find.query = "Text".into();
    editor.find.replacement = "Label".into();
    editor.find.visible = true;
    editor.find_query_changed();
    assert_eq!(editor.find.matches.len(), 2);
    editor.replace_all();
    assert_eq!(editor.buffer().text(), "Label(\"a\")\nLabel(\"a\")\n");
}

#[test]
fn multiple_cursors_type_at_once() {
    let mut editor = Editor::new(Theme::dark());
    editor.buffers[0] = Buffer::from_text("a\na\n");
    editor.refresh();
    editor.set_caret(0, false);
    editor.add_cursor(true);
    assert_eq!(editor.buffer().selections.len(), 2);
    editor.insert("x");
    assert_eq!(editor.buffer().text(), "xa\nxa\n");
}

#[test]
fn add_next_occurrence_selects_the_same_word() {
    let mut editor = Editor::new(Theme::dark());
    editor.buffers[0] = Buffer::from_text("count = count + count");
    editor.refresh();
    editor.set_selection(0, 5);
    editor.add_next_occurrence();
    assert_eq!(editor.buffer().selections.len(), 2);
    editor.add_next_occurrence();
    assert_eq!(editor.buffer().selections.len(), 3);
}

#[test]
fn profile_edit_path() {
    // Prints a breakdown so a regression in one stage is easy to spot.
    let mut source = String::new();
    for index in 0..400 {
        source.push_str(&format!(
            "struct View{index}: View {{\n    var body: some View {{\n        VStack {{\n            Text(\"row {index}\")\n        }}\n    }}\n}}\n\n"
        ));
    }
    let mut editor = Editor::new(Theme::dark());
    editor.buffers[0] = Buffer::from_text(&source);

    let started = Instant::now();
    let text = editor.buffer().text();
    let text_ms = started.elapsed().as_secs_f64() * 1000.0;

    let started = Instant::now();
    let spans = crate::highlight::highlight(&text);
    let hl_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(!spans.is_empty());

    let started = Instant::now();
    editor.refresh();
    let refresh_ms = started.elapsed().as_secs_f64() * 1000.0;

    eprintln!(
        "text() {text_ms:.2} ms · highlight {hl_ms:.2} ms · refresh {refresh_ms:.2} ms"
    );
}

/// Typing must stay fast in a large file: this guards the whole edit path
/// (rope edit, re-highlight, paint snapshot) per keystroke.
#[test]
fn typing_latency_in_a_large_file() {
    let mut source = String::new();
    for index in 0..400 {
        source.push_str(&format!(
            "struct View{index}: View {{\n    var body: some View {{\n        VStack {{\n            Text(\"row {index}\")\n        }}\n    }}\n}}\n\n"
        ));
    }
    let lines = source.lines().count();
    assert!(lines > 2500, "sample should be large, got {lines} lines");

    let mut editor = Editor::new(Theme::dark());
    editor.buffers[0] = Buffer::from_text(&source);
    editor.refresh();

    let mut samples = Vec::new();
    for index in 0..120 {
        let index = 40 + index * 7;
        editor.set_caret(index, false);
        let started = Instant::now();
        editor.type_char('a');
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = samples[samples.len() / 2];
    let p90 = samples[samples.len() * 9 / 10];
    eprintln!(
        "keystroke in {lines}-line file: median {median:.2} ms, p90 {p90:.2} ms"
    );
    assert!(median < 8.0, "keystroke too slow: {median:.2} ms");
}

#[test]
fn canvas_devices_are_complete() {
    use crate::canvas::{device_by_id, DEVICES};
    assert!(DEVICES.len() >= 6);
    let mut ids: Vec<&str> = DEVICES.iter().map(|device| device.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), DEVICES.len(), "device ids must be unique");
    for device in DEVICES {
        assert!(device.width > 300.0 && device.height > 600.0);
        assert!(device_by_id(device.id).is_some());
    }
}

#[test]
fn canvas_fit_and_rotation() {
    use crate::canvas::{CanvasState, Zoom};
    let mut state = CanvasState {
        device: 2,
        landscape: false,
        zoom: Zoom::Fit,
        available: (300.0, 500.0),
    };
    let (width, height) = state.screen_size();
    assert!(width <= 300.5 && height <= 500.5, "fit must stay inside the area");

    let portrait = state.screen_points();
    state.landscape = true;
    let landscape = state.screen_points();
    assert_eq!(portrait, (landscape.1, landscape.0));

    state.zoom = Zoom::Fixed(4.0);
    assert!(state.zoom_factor() <= 2.0, "zoom must be clamped");
}

#[test]
fn canvas_zoom_steps() {
    use crate::canvas::{CanvasState, Zoom};
    let mut state = CanvasState {
        device: 2,
        landscape: false,
        zoom: Zoom::Fit,
        available: (400.0, 800.0),
    };
    state.cycle_zoom(true);
    assert!(matches!(state.zoom, Zoom::Fixed(_)));
    let first = state.zoom_factor();
    state.cycle_zoom(true);
    assert!(state.zoom_factor() > first);
    state.cycle_zoom(false);
    assert!((state.zoom_factor() - first).abs() < 0.001);
}

#[test]
fn a_too_large_file_is_cut_and_the_rest_still_runs() {
    use crate::workspace::{preview_project, PREVIEW_LIMIT};
    let dir = std::env::temp_dir().join(format!("swiftstudio-limit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // One file far past the limit, one small file after it.
    let big = "let wert = 1\n".repeat(PREVIEW_LIMIT / 12);
    std::fs::write(dir.join("Big.swift"), &big).unwrap();
    std::fs::write(
        dir.join("ContentView.swift"),
        "import SwiftUI\nstruct ContentView: View {\n    var body: some View {\n        Text(\"Hallo\")\n    }\n}\n",
    )
    .unwrap();

    let project = preview_project(&dir, None, "");
    assert!(project.truncated, "the big file must report the limit");
    assert!(project.missing_lines > 0, "the missing lines are counted");
    assert!(
        project.text.contains("struct ContentView"),
        "files after the large one still reach the preview"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
