//! Traits de importación y exportación. Cada formato vive en su propio crate (`crates/fmt/*`).

use crate::document::Document;
use crate::error::Result;
use std::collections::BTreeMap;

/// Archivos producidos por una exportación: ruta relativa → bytes.
/// Una exportación a Markdown, por ejemplo, devuelve el `.md` y sus SVG/imágenes.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Bundle {
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Bundle {
    /// Añade un archivo.
    pub fn add(&mut self, path: impl Into<String>, bytes: impl Into<Vec<u8>>) {
        self.files.insert(path.into(), bytes.into());
    }
}

/// Acceso a recursos referenciados por el documento (imágenes, escenas).
pub trait Assets {
    /// Bytes del recurso en `path` (relativo a la bóveda), si existe.
    fn get(&self, path: &str) -> Option<Vec<u8>>;
}

/// Sin recursos: útil en pruebas.
pub struct NoAssets;

impl Assets for NoAssets {
    fn get(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Exportador a un formato.
pub trait Exporter {
    /// Identificador estable usado por la CLI (`--to md-github`).
    fn id(&self) -> &'static str;
    /// Exporta el documento. `name` es el nombre base de los archivos de salida.
    fn export(&self, doc: &Document, name: &str, assets: &dyn Assets) -> Result<Bundle>;
}

/// Importador desde un formato.
pub trait Importer {
    /// Identificador estable usado por la CLI.
    fn id(&self) -> &'static str;
    /// ¿Parece este contenido de mi formato? (detección por contenido, no por extensión).
    fn sniff(&self, name: &str, bytes: &[u8]) -> bool;
    /// Importa el contenido a un documento.
    fn import(&self, name: &str, bytes: &[u8], assets: &dyn Assets) -> Result<Document>;
}
