//! Documento por bloques (tipo Notion) independiente del almacenamiento.
//!
//! Es la vista de intercambio: la usan importadores, exportadores, la CLI y las pruebas.
//! El almacenamiento en vivo (Loro) vive en `tessera-core` y se convierte a/desde este tipo.

use crate::id::{BlockId, DocId};
use crate::value::Value;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Documento completo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub id: DocId,
    /// Frontmatter YAML, en orden de aparición.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub properties: IndexMap<String, Value>,
    /// Bloques de primer nivel.
    pub blocks: Vec<Block>,
}

impl Document {
    /// Documento vacío con id nuevo.
    pub fn new() -> Self {
        Self {
            id: DocId::new(),
            properties: IndexMap::new(),
            blocks: Vec::new(),
        }
    }

    /// Recorre todos los bloques en profundidad (preorden).
    pub fn walk(&self) -> impl Iterator<Item = &Block> {
        let mut pila: Vec<&Block> = self.blocks.iter().rev().collect();
        std::iter::from_fn(move || {
            let b = pila.pop()?;
            pila.extend(b.children.iter().rev());
            Some(b)
        })
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

/// Un bloque: tipo, contenido en línea e hijos (listas anidadas, citas, avisos...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: BlockId,
    pub kind: BlockKind,
    /// Contenido en línea (vacío en bloques sin texto, como `Divider`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<Inline>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Block>,
}

impl Block {
    /// Bloque nuevo con texto plano.
    pub fn new(kind: BlockKind, text: impl Into<String>) -> Self {
        let t = text.into();
        let content = if t.is_empty() {
            Vec::new()
        } else {
            vec![Inline::text(t)]
        };
        Self {
            id: BlockId::new(),
            kind,
            content,
            children: Vec::new(),
        }
    }

    /// Texto plano del bloque (sin marcas ni hijos).
    pub fn plain_text(&self) -> String {
        self.content.iter().map(Inline::plain_text).collect()
    }
}

/// Tipos de bloque. `Raw` conserva literal la sintaxis que Tessera no entiende.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockKind {
    Paragraph,
    Heading {
        level: u8,
    },
    BulletItem,
    OrderedItem {
        start: Option<u64>,
    },
    TaskItem {
        checked: bool,
    },
    Quote,
    Callout {
        callout: CalloutKind,
    },
    /// Bloque de código; `lang` es la etiqueta del bloque cercado (` ```rust `).
    Code {
        lang: Option<String>,
        code: String,
    },
    /// Fórmula en bloque (LaTeX).
    Math {
        tex: String,
    },
    Divider,
    Image {
        src: String,
        alt: String,
        title: Option<String>,
    },
    /// Tabla GFM: filas de celdas en línea; la primera fila es la cabecera.
    Table {
        align: Vec<Align>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    /// Diagrama del motor propio; `scene` apunta al archivo de escena (relativo a la bóveda).
    Diagram {
        scene: String,
    },
    /// Sintaxis no reconocida, guardada tal cual para no perder nada al guardar.
    Raw {
        markdown: String,
    },
}

/// Alineación de columna de tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

/// Tipos de aviso (equivalen a `> [!NOTE]` y similares de GitHub).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

/// Contenido en línea.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Inline {
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
    },
    Code {
        code: String,
    },
    Math {
        tex: String,
    },
    /// Enlace interno `[[destino|alias]]`.
    WikiLink {
        target: String,
        alias: Option<String>,
    },
    LineBreak,
    /// Sintaxis en línea no modelada (HTML en línea, imagen en línea, referencia a nota al pie...),
    /// guardada tal cual.
    Raw {
        markdown: String,
    },
}

impl Inline {
    /// Texto sin marcas.
    pub fn text(t: impl Into<String>) -> Self {
        Inline::Text {
            text: t.into(),
            marks: Vec::new(),
        }
    }

    /// Texto plano de este fragmento.
    pub fn plain_text(&self) -> String {
        match self {
            Inline::Text { text, .. } => text.clone(),
            Inline::Code { code } => code.clone(),
            Inline::Math { tex } => tex.clone(),
            Inline::WikiLink { target, alias } => alias.clone().unwrap_or_else(|| target.clone()),
            Inline::LineBreak => "\n".into(),
            Inline::Raw { markdown } => markdown.clone(),
        }
    }
}

/// Marcas de formato sobre texto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Mark {
    Bold,
    Italic,
    Strike,
    Link { href: String, title: Option<String> },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_preorden_incluye_hijos() {
        let mut lista = Block::new(BlockKind::BulletItem, "a");
        lista
            .children
            .push(Block::new(BlockKind::BulletItem, "a.1"));
        let doc = Document {
            blocks: vec![Block::new(BlockKind::Heading { level: 1 }, "T"), lista],
            ..Document::new()
        };
        let textos: Vec<_> = doc.walk().map(Block::plain_text).collect();
        assert_eq!(textos, ["T", "a", "a.1"]);
    }

    #[test]
    fn json_ida_y_vuelta() {
        let doc = Document {
            blocks: vec![
                Block::new(
                    BlockKind::Code {
                        lang: Some("rust".into()),
                        code: "fn main() {}".into(),
                    },
                    "",
                ),
                Block::new(
                    BlockKind::Callout {
                        callout: CalloutKind::Note,
                    },
                    "ojo",
                ),
            ],
            ..Document::new()
        };
        let json = serde_json::to_string(&doc).unwrap();
        let back: Document = serde_json::from_str(&json).unwrap();
        assert_eq!(doc, back);
    }
}
