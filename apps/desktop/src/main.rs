//! Sutrela de escritorio. Por ahora, la ventana mínima con gpui-kit (L0); el shell llega en L5.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ui_kit::gpui_kit::*;

struct Shell;

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child("Sutrela")
    }
}

fn main() {
    ui_kit::gpui_kit::application().run(|cx| {
        ui_kit::init(cx);
        let bounds = Bounds::centered(None, size(px(1100.), px(760.)), cx);
        open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|_| Shell),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

use sutrela_app as _;
