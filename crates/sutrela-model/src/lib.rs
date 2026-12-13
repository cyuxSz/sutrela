//! # sutrela-model: el contrato
//!
//! Tipos y traits compartidos por todos los crates de Sutrela. **Cambia poco y con revisión**:
//! cualquier cambio público requiere una nota en `docs/decisiones/` (ver `arquitectura.md`).
//!
//! No contiene lógica pesada ni depende de otros crates del proyecto.

pub mod command;
pub mod document;
pub mod error;
pub mod format;
pub mod id;
pub mod scene;
pub mod value;

pub use document::{Block, BlockKind, CalloutKind, Document, Inline, Mark};
pub use error::{Error, Result};
pub use id::{BlockId, DocId, EdgeId, NodeId};
pub use scene::{DiagramKind, Edge, Node, Scene, Shape};
pub use value::{Property, PropertyType, Schema, Value};

/// Versión del contrato. Se incrementa con cada cambio incompatible.
pub const CONTRACT_VERSION: u32 = 0;
