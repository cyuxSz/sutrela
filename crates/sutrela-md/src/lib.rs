//! # sutrela-md: Markdown ⇄ documento, sin pérdidas
//!
//! - [`parse`] convierte Markdown (CommonMark + GFM + frontmatter + `$`math`$` + `[[wikilinks]]` +
//!   avisos `> [!NOTE]`) en un [`Document`] por bloques y recuerda el texto original de cada bloque.
//! - [`Parsed::write`] guarda un documento: los bloques **sin cambios** se escriben con su texto
//!   original byte a byte; solo se regeneran los bloques modificados. Así, abrir y guardar no
//!   produce diferencias en git.
//! - [`to_markdown`] genera Markdown limpio desde cero (lo usan los exportadores).
//!
//! Lo que no se modela se conserva literal como [`BlockKind::Raw`] o [`Inline::Raw`].

mod parse;
mod render;

pub use parse::parse;
pub use render::{render_block, render_inlines, to_markdown};

use indexmap::IndexMap;
use std::collections::HashMap;
use sutrela_model::{Block, BlockId, Document, Value};

/// Resultado de [`parse`]: el documento y lo necesario para guardarlo sin pérdidas.
#[derive(Debug, Clone)]
pub struct Parsed {
    /// Documento por bloques.
    pub doc: Document,
    /// Texto original.
    source: String,
    /// Texto original del frontmatter (con delimitadores) y sus propiedades al leerlo.
    frontmatter: Option<(String, IndexMap<String, Value>)>,
    /// Texto antes del primer bloque (tras el frontmatter).
    prefix: String,
    /// Bloques de primer nivel en orden original.
    originals: Vec<Original>,
    /// Posición en `originals` por id de bloque.
    index: HashMap<BlockId, usize>,
    /// Texto tras el último bloque.
    suffix: String,
}

#[derive(Debug, Clone)]
struct Original {
    block: Block,
    /// Texto original del bloque.
    text: String,
    /// Texto entre este bloque y el siguiente (saltos de línea, líneas en blanco).
    gap: String,
}

impl Parsed {
    /// Texto original tal como se leyó.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Guarda `doc` reutilizando el texto original de los bloques sin cambios.
    ///
    /// `doc` normalmente es `self.doc` editado. Bloques nuevos o modificados se regeneran con
    /// [`render_block`]; los separadores entre dos bloques originales consecutivos se conservan.
    pub fn write(&self, doc: &Document) -> String {
        let mut out = String::with_capacity(self.source.len() + 64);
        match &self.frontmatter {
            Some((text, props)) if *props == doc.properties => out.push_str(text),
            _ if !doc.properties.is_empty() => {
                out.push_str(&render::frontmatter(&doc.properties));
                if !doc.blocks.is_empty() {
                    out.push('\n');
                }
            }
            _ => {}
        }
        let mut prev_original: Option<usize> = None;
        let mut prev_block: Option<&Block> = None;
        let mut list = render::ListState::default();
        for (i, block) in doc.blocks.iter().enumerate() {
            let orig = self
                .index
                .get(&block.id)
                .copied()
                .filter(|&k| self.originals[k].block == *block);
            // Separador.
            if i == 0 {
                if orig == Some(0) || (orig.is_some() && self.frontmatter.is_some()) {
                    out.push_str(&self.prefix);
                }
            } else {
                match (prev_original, orig) {
                    (Some(p), Some(k)) if k == p + 1 => out.push_str(&self.originals[p].gap),
                    _ => out.push_str(render::separator(prev_block.unwrap(), block)),
                }
            }
            // Bloque.
            let marker = list.next(prev_block, block);
            match orig {
                Some(k) => out.push_str(&self.originals[k].text),
                None => out.push_str(&render::render_top_at(
                    block,
                    marker,
                    i == 0 && doc.properties.is_empty(),
                )),
            }
            prev_original = orig;
            prev_block = Some(block);
        }
        if doc.blocks.is_empty() && self.originals.is_empty() {
            out.push_str(&self.prefix);
            return out;
        }
        match prev_original {
            Some(p) if p + 1 == self.originals.len() => out.push_str(&self.suffix),
            _ if !doc.blocks.is_empty() => out.push('\n'),
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests;
