//! Galería: muestra cada componente y vista con datos de ejemplo (como el storybook de Zed).
//! Por ahora solo abre la ventana; las capturas comparadas llegan con las primeras vistas.

use ui_kit::gpui_kit::*;

struct Galeria;

impl Render for Galeria {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child("Galería de Sutrela")
    }
}

fn main() {
    ui_kit::gpui_kit::application().run(|cx| {
        ui_kit::init(cx);
        open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Galeria))
            .detach_and_log_err(cx);
    });
}

use sutrela_app as _;
