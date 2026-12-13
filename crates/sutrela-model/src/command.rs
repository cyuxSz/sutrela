//! Descriptor de comandos. Toda acción de Sutrela es un comando: lo usan la paleta, los atajos,
//! el menú `/`, la IA (como herramienta), la CLI, el móvil y las pruebas.
//!
//! El trait ejecutable vive en `sutrela-app` (necesita el contexto de la app); aquí solo está
//! la descripción serializable, que es lo que se publica a la IA y a la CLI.

use serde::{Deserialize, Serialize};

/// Descripción pública de un comando.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandInfo {
    /// Id estable con espacio de nombres: `block.insert`, `export.run`, `study.review`...
    pub id: String,
    /// Título para la paleta de comandos.
    pub title: String,
    /// Descripción breve (también la ve la IA).
    pub description: String,
    /// Esquema JSON de los argumentos (para la IA y la validación en la CLI).
    pub args_schema: serde_json::Value,
}
