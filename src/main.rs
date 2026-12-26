// Swift Studio - phase B smoke test: does GPUI open a window on this machine?
use gpui::*;

struct Root;

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(0xdddddd))
            .p(px(24.0))
            .child(div().text_2xl().child("Swift Studio"))
            .child(div().mt_2().text_sm().child("GPUI window smoke test"))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let t0 = std::time::Instant::now();
        let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Swift Studio".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Root),
        );
        opened.detach();
        eprintln!("[smoke] window opened after {:?}", t0.elapsed());
        cx.activate(true);
    });
}
