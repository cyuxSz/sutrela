//! # sutrela-app: estado de la app sin interfaz
//!
//! Comandos, espacio de trabajo y registro de módulos. No depende de gpui: la interfaz de
//! escritorio (`ui/*`), la CLI, el móvil (FFI) y las pruebas usan exactamente este código.

pub mod command;
pub mod tramos;
pub mod workspace;

pub use command::{AppCtx, Command, CommandRegistry, Outcome};
pub use workspace::{Tab, Workspace};

/// Registro con todos los comandos integrados de la app.
pub fn registry() -> CommandRegistry {
    let mut reg = CommandRegistry::new();
    workspace::register(&mut reg);
    reg
}
