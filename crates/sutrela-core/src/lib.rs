//! # sutrela-core: el documento vivo sobre Loro
//!
//! Los bloques viven en un árbol Loro (`LoroTree`, con índice fraccional para mover bloques) y
//! el texto de cada bloque en un `LoroText`. Así, deshacer, historial y fusión sin conexión vienen
//! del CRDT, y la colaboración (lote L15) solo tiene que transportar cambios.
//!
//! [`sutrela_model::Document`] es la vista de intercambio: [`DocStore::from_document`] y
//! [`DocStore::to_document`] convierten en ambos sentidos.
//!
//! Esquema por bloque (metadatos del nodo del árbol):
//! - `id`: [`BlockId`] (texto UUID);
//! - `kind`: [`BlockKind`] en JSON;
//! - `text`: texto plano del bloque. Se guarda como **valor** (texto) hasta que el bloque se edita;
//!   en la primera edición pasa a `LoroText` (fusión carácter a carácter). Medido con 10 000
//!   bloques: `LoroText` en todos = ~39 MB; como valor = ~17 MB (decisión 0005);
//! - `content`: JSON del contenido en línea, solo si tiene marcas o elementos que no son texto
//!   (provisional: las marcas pasarán a `LoroText::mark`).

use loro::{
    ExportMode, LoroDoc, LoroMap, LoroText, LoroTree, LoroValue, TreeID, UndoManager,
    ValueOrContainer,
};
use std::collections::HashMap;
use sutrela_model::{Block, BlockId, BlockKind, DocId, Document, Inline};

/// Errores del documento vivo.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("Loro: {0}")]
    Loro(String),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("bloque no encontrado: {0}")]
    NoBlock(BlockId),
    #[error("documento dañado: {0}")]
    Corrupt(String),
}

fn loro<E: std::fmt::Display>(e: E) -> CoreError {
    CoreError::Loro(e.to_string())
}

/// Resultado de `sutrela-core`.
pub type Result<T> = std::result::Result<T, CoreError>;

/// Documento vivo.
pub struct DocStore {
    doc: LoroDoc,
    tree: LoroTree,
    id: DocId,
    nodes: HashMap<BlockId, TreeID>,
    undo: UndoManager,
}

impl DocStore {
    fn empty(id: DocId) -> Self {
        let doc = LoroDoc::new();
        let tree = doc.get_tree("blocks");
        tree.enable_fractional_index(0);
        let undo = UndoManager::new(&doc);
        Self {
            doc,
            tree,
            id,
            nodes: HashMap::new(),
            undo,
        }
    }

    /// Crea el documento vivo a partir de la vista de intercambio.
    pub fn from_document(d: &Document) -> Result<Self> {
        let mut s = Self::empty(d.id);
        let props = s.doc.get_map("properties");
        for (k, v) in &d.properties {
            props.insert(k, serde_json::to_string(v)?).map_err(loro)?;
        }
        for b in &d.blocks {
            s.insert_block(None, b)?;
        }
        s.doc.commit();
        s.compact();
        // La carga inicial no se puede deshacer.
        s.undo = UndoManager::new(&s.doc);
        Ok(s)
    }

    /// Libera las cachés internas de Loro que no hacen falta para editar (se reconstruyen bajo
    /// demanda). Se llama tras cargar y cuando el documento queda inactivo.
    pub fn compact(&self) {
        self.doc.compact_change_store();
        self.doc.free_diff_calculator();
        self.doc.free_history_cache();
    }

    fn insert_block(&mut self, parent: Option<TreeID>, b: &Block) -> Result<TreeID> {
        let node = self.tree.create(parent).map_err(loro)?;
        let meta = self.tree.get_meta(node).map_err(loro)?;
        meta.insert("id", b.id.to_string()).map_err(loro)?;
        meta.insert("kind", serde_json::to_string(&b.kind)?)
            .map_err(loro)?;
        meta.insert("text", b.plain_text()).map_err(loro)?;
        if !is_plain(&b.content) {
            meta.insert("content", serde_json::to_string(&b.content)?)
                .map_err(loro)?;
        }
        self.nodes.insert(b.id, node);
        for c in &b.children {
            self.insert_block(Some(node), c)?;
        }
        Ok(node)
    }

    /// Vista de intercambio del estado actual.
    pub fn to_document(&self) -> Result<Document> {
        let mut d = Document {
            id: self.id,
            ..Document::new()
        };
        let props = self.doc.get_map("properties");
        for k in props.keys() {
            if let Some(ValueOrContainer::Value(LoroValue::String(s))) = props.get(&k) {
                d.properties
                    .insert(k.to_string(), serde_json::from_str(&s)?);
            }
        }
        for n in self.tree.children(None::<TreeID>).unwrap_or_default() {
            d.blocks.push(self.read_block(n)?);
        }
        Ok(d)
    }

    fn read_block(&self, n: TreeID) -> Result<Block> {
        let meta = self.tree.get_meta(n).map_err(loro)?;
        let id = BlockId(
            uuid::Uuid::parse_str(&string(&meta, "id")?)
                .map_err(|e| CoreError::Corrupt(e.to_string()))?,
        );
        let kind: BlockKind = serde_json::from_str(&string(&meta, "kind")?)?;
        let content = match meta.get("content") {
            Some(ValueOrContainer::Value(LoroValue::String(s))) => serde_json::from_str(&s)?,
            _ => {
                let t = text_value(&meta)?;
                if t.is_empty() {
                    Vec::new()
                } else {
                    vec![Inline::text(t)]
                }
            }
        };
        let mut children = Vec::new();
        for c in self.tree.children(n).unwrap_or_default() {
            children.push(self.read_block(c)?);
        }
        Ok(Block {
            id,
            kind,
            content,
            children,
        })
    }

    /// `LoroText` del bloque; si el texto aún es un valor, lo convierte (primera edición).
    fn text_of(&self, meta: &LoroMap) -> Result<LoroText> {
        match meta.get("text") {
            Some(ValueOrContainer::Container(loro::Container::Text(t))) => Ok(t),
            Some(ValueOrContainer::Value(LoroValue::String(s))) => {
                let t = meta
                    .insert_container("text", LoroText::new())
                    .map_err(loro)?;
                if !s.is_empty() {
                    t.insert(0, &s).map_err(loro)?;
                }
                Ok(t)
            }
            _ => Err(CoreError::Corrupt("bloque sin texto".into())),
        }
    }

    /// Inserta texto plano en un bloque, en la posición `pos` (caracteres Unicode).
    ///
    /// Provisional: solo para bloques de texto plano (sin marcas); el editor con marcas usará
    /// `LoroText::mark` en el lote L6.
    pub fn insert_text(&mut self, block: BlockId, pos: usize, s: &str) -> Result<()> {
        let node = *self.nodes.get(&block).ok_or(CoreError::NoBlock(block))?;
        let meta = self.tree.get_meta(node).map_err(loro)?;
        self.text_of(&meta)?.insert(pos, s).map_err(loro)?;
        self.doc.commit();
        Ok(())
    }

    /// Mueve un bloque de primer nivel a la posición `index`.
    pub fn move_block(&mut self, block: BlockId, index: usize) -> Result<()> {
        let node = *self.nodes.get(&block).ok_or(CoreError::NoBlock(block))?;
        self.tree
            .mov_to(node, None::<TreeID>, index)
            .map_err(loro)?;
        self.doc.commit();
        Ok(())
    }

    /// Deshace el último cambio local. Devuelve `false` si no había nada que deshacer.
    pub fn undo(&mut self) -> Result<bool> {
        self.undo.undo().map_err(loro)
    }

    /// Rehace el último cambio deshecho.
    pub fn redo(&mut self) -> Result<bool> {
        self.undo.redo().map_err(loro)
    }

    /// Instantánea binaria completa (para guardar el historial o sincronizar).
    pub fn snapshot(&self) -> Result<Vec<u8>> {
        self.doc.export(ExportMode::Snapshot).map_err(loro)
    }

    /// Restaura un documento desde una instantánea.
    pub fn from_snapshot(id: DocId, bytes: &[u8]) -> Result<Self> {
        let mut s = Self::empty(id);
        s.doc.import(bytes).map_err(loro)?;
        let mut stack: Vec<TreeID> = s.tree.children(None::<TreeID>).unwrap_or_default();
        while let Some(n) = stack.pop() {
            let meta = s.tree.get_meta(n).map_err(loro)?;
            let id = BlockId(
                uuid::Uuid::parse_str(&string(&meta, "id")?)
                    .map_err(|e| CoreError::Corrupt(e.to_string()))?,
            );
            s.nodes.insert(id, n);
            stack.extend(s.tree.children(n).unwrap_or_default());
        }
        s.undo = UndoManager::new(&s.doc);
        Ok(s)
    }
}

/// Texto del bloque, sea valor o `LoroText`.
fn text_value(meta: &LoroMap) -> Result<String> {
    match meta.get("text") {
        Some(ValueOrContainer::Value(LoroValue::String(s))) => Ok(s.to_string()),
        Some(ValueOrContainer::Container(loro::Container::Text(t))) => Ok(t.to_string()),
        _ => Err(CoreError::Corrupt("bloque sin texto".into())),
    }
}

fn string(meta: &LoroMap, key: &str) -> Result<String> {
    match meta.get(key) {
        Some(ValueOrContainer::Value(LoroValue::String(s))) => Ok(s.to_string()),
        _ => Err(CoreError::Corrupt(format!("falta `{key}`"))),
    }
}

/// ¿El contenido es un único texto sin marcas (o vacío)?
fn is_plain(content: &[Inline]) -> bool {
    match content {
        [] => true,
        [Inline::Text { marks, .. }] => marks.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
