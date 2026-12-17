//! Proyección de solo lectura para el editor combinado (L6).
//!
//! El documento conserva los bloques y sus IDs. La proyección agrupa la prosa en
//! texto continuo y señala dónde el editor debe insertar una superficie rica.
//! Las líneas son las del texto proyectado, no las del Markdown original.

use serde::Serialize;
use sutrela_model::{BlockId, BlockKind, DocId, Document};

/// Máximo de líneas lógicas por trozo para una futura lista virtualizada.
pub const MAX_LINEAS_POR_TROZO: usize = 256;

/// Vista de una instantánea del documento, sin mutar el modelo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapaEditor {
    pub documento: DocId,
    pub regiones: Vec<Region>,
}

/// Un trozo de prosa o un bloque que requiere su propia superficie de edición.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Region {
    Texto {
        /// Índice base cero del tramo continuo.
        tramo: usize,
        /// Índice base cero del trozo dentro del mismo tramo.
        trozo: usize,
        texto: String,
        lineas: Vec<Linea>,
    },
    /// Los hijos de este bloque no forman parte de la prosa exterior.
    Rico { bloque: BlockId, profundidad: usize },
}

/// Origen de una línea en el modelo; los rangos UTF-8 excluyen el salto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Linea {
    pub bloque: BlockId,
    /// Índice base cero dentro del texto plano del bloque.
    pub linea_en_bloque: usize,
    /// Profundidad del bloque en el árbol (la raíz del documento no cuenta).
    pub profundidad: usize,
    /// Desplazamientos en bytes relativos al texto de este trozo.
    pub inicio_byte: usize,
    pub fin_byte: usize,
}

#[derive(Default)]
struct Constructor {
    regiones: Vec<Region>,
    texto: String,
    lineas: Vec<Linea>,
    tramo: usize,
    trozo: usize,
}

impl Constructor {
    fn cerrar_trozo(&mut self) {
        if self.lineas.is_empty() {
            return;
        }
        self.regiones.push(Region::Texto {
            tramo: self.tramo,
            trozo: self.trozo,
            texto: std::mem::take(&mut self.texto),
            lineas: std::mem::take(&mut self.lineas),
        });
        self.trozo += 1;
    }

    fn agregar_linea(&mut self, bloque: BlockId, profundidad: usize, i: usize, texto: &str) {
        if self.lineas.len() == MAX_LINEAS_POR_TROZO {
            self.cerrar_trozo();
        }
        if !self.lineas.is_empty() {
            self.texto.push('\n');
        }
        let inicio_byte = self.texto.len();
        self.texto.push_str(texto);
        self.lineas.push(Linea {
            bloque,
            linea_en_bloque: i,
            profundidad,
            inicio_byte,
            fin_byte: self.texto.len(),
        });
    }

    fn insertar_rico(&mut self, bloque: BlockId, profundidad: usize) {
        self.cerrar_trozo();
        if self.trozo != 0 {
            self.tramo += 1;
            self.trozo = 0;
        }
        self.regiones.push(Region::Rico {
            bloque,
            profundidad,
        });
    }
}

/// Agrupa prosa en preorden. Los contenedores sin texto no añaden una línea
/// artificial; su descendencia conserva su propia profundidad. Cada bloque rico
/// corta el tramo y permanece indivisible, aunque tenga hijos.
pub fn proyectar(doc: &Document) -> MapaEditor {
    let mut resultado = Constructor::default();
    let mut pendientes: Vec<_> = doc.blocks.iter().rev().map(|b| (b, 0)).collect();
    while let Some((b, profundidad)) = pendientes.pop() {
        let prosa = matches!(
            b.kind,
            BlockKind::Paragraph
                | BlockKind::Heading { .. }
                | BlockKind::BulletItem
                | BlockKind::OrderedItem { .. }
                | BlockKind::TaskItem { .. }
                | BlockKind::Quote
        );
        if !prosa {
            resultado.insertar_rico(b.id, profundidad);
            continue;
        }
        pendientes.extend(b.children.iter().rev().map(|h| (h, profundidad + 1)));
        if b.content.is_empty() && !b.children.is_empty() {
            continue;
        }
        let plano = b.plain_text();
        let plano = if plano.contains("\r\n") {
            plano.replace("\r\n", "\n")
        } else {
            plano
        };
        for (i, texto) in plano.split('\n').enumerate() {
            resultado.agregar_linea(b.id, profundidad, i, texto);
        }
    }
    resultado.cerrar_trozo();
    MapaEditor {
        documento: doc.id,
        regiones: resultado.regiones,
    }
}
