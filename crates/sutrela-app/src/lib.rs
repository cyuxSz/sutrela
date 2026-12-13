//! # sutrela-app: estado de la app sin interfaz
//!
//! Comandos, espacio de trabajo y registro de módulos. No depende de gpui: la interfaz de
//! escritorio (`ui/*`), la CLI, el móvil (FFI) y las pruebas usan exactamente este código.

pub mod command;

pub use command::{AppCtx, Command, CommandRegistry, Outcome};
