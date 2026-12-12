//! Componentes base de Tessera. Envuelve gpui-kit para que el resto de la interfaz no dependa
//! directamente de su API (si gpui-kit cambia, solo se adapta este crate).

pub use gpui_kit;

/// Inicializa gpui-kit y el tema de Tessera. Llamar una vez al arrancar la app.
pub fn init(cx: &mut gpui_kit::App) {
    gpui_kit::init(cx);
}

use tessera_app as _;
