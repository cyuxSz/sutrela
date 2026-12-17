//! Sutrela de escritorio: shell gpui-kit (L5). Uso: `sutrela-desktop [carpeta-de-boveda]`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod proyeccion;
mod shell;

use ui_kit::gpui_kit::*;

fn main() {
    let vault = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("SUTRELA_BOVEDA").map(Into::into));
    ui_kit::gpui_kit::application().run(move |cx| {
        ui_kit::init(cx);
        shell::init(cx);
        let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
        open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Sutrela".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            cx,
            move |window, cx| cx.new(|cx| shell::Shell::new(vault, window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
