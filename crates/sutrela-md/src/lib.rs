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

mod edicion;
mod parse;
mod render;

pub use parse::parse;
pub use render::{render_block, render_inlines, to_markdown};

use indexmap::IndexMap;
use std::{collections::HashMap, mem::discriminant};
use sutrela_model::{Block, BlockId, BlockKind, Document, Value};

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
    /// [`render_block`]. Los separadores originales se conservan entre bloques que mantienen tipo
    /// y posición relativa, aunque cambie su contenido. Si regenerar una cita elimina su
    /// última línea de cita vacía, se añade la separación necesaria para no absorber el párrafo siguiente.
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
            // Los separadores no son solo blancos: también contienen definiciones de
            // referencias sin nodo propio. No confundir un bloque editado con uno nuevo.
            let same_variant = self.index.get(&block.id).copied().filter(|&k| {
                discriminant(&self.originals[k].block.kind) == discriminant(&block.kind)
            });
            // Separador.
            if i == 0 {
                if same_variant == Some(0) || (same_variant.is_some() && self.frontmatter.is_some())
                {
                    out.push_str(&self.prefix);
                }
            } else {
                let previous = prev_block.unwrap();
                match (prev_original, same_variant) {
                    (Some(p), Some(k)) if k == p + 1 => {
                        let original = &self.originals[p];
                        // El renderizador puede quitar el > vacío final de una cita. Sin una
                        // línea en blanco, el párrafo siguiente sería continuación de la cita.
                        if matches!(previous.kind, BlockKind::Quote | BlockKind::Callout { .. })
                            && matches!(block.kind, BlockKind::Paragraph)
                            && original.block != *previous
                            && !begins_with_blank_line(&original.gap)
                        {
                            out.push_str(if original.gap.starts_with("\r\n") {
                                "\r\n"
                            } else {
                                "\n"
                            });
                        }
                        out.push_str(&original.gap);
                    }
                    _ => out.push_str(render::separator(previous, block)),
                }
            }
            // Bloque.
            let marker = list.next(prev_block, block);
            match same_variant.filter(|&k| self.originals[k].block == *block) {
                Some(k) => out.push_str(&self.originals[k].text),
                None => out.push_str(&render::render_top_at(
                    block,
                    marker,
                    i == 0 && doc.properties.is_empty(),
                )),
            }
            prev_original = same_variant;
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

/// La primera línea del hueco empieza al final del bloque anterior. La segunda debe terminar
/// antes de que empiece el siguiente bloque y contener solo blancos para separarlos.
fn begins_with_blank_line(gap: &str) -> bool {
    gap.split_terminator('\n')
        .nth(1)
        .is_some_and(|line| line.trim_matches([' ', '\t', '\r']).is_empty())
}

#[cfg(test)]
mod tests;
