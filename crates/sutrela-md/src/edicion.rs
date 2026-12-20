//! Primera edición de prosa por ID, sin convertir posiciones proyectadas en posiciones de fuente.

use crate::{Parsed, parse};
use sutrela_model::{BlockId, BlockKind, Document, Inline};

impl Parsed {
    /// Reemplaza un párrafo de una sola línea de esta sesión y devuelve el Markdown propuesto.
    /// No escribe archivos. Un rechazo deja el documento intacto. Los IDs de otra lectura
    /// no son válidos. La comprobación completa es para confirmar la edición, no para cada tecla.
    pub fn editar_parrafo(
        &mut self,
        id: BlockId,
        esperado: &str,
        nuevo: &str,
    ) -> Result<String, &'static str> {
        let i = *self.index.get(&id).ok_or("bloque ajeno a esta lectura")?;
        let b = self
            .doc
            .blocks
            .get(i)
            .filter(|b| b.id == id)
            .ok_or("el bloque cambió de posición o ya no existe")?;
        let [Inline::Text { text, marks }] = &b.content[..] else {
            return Err("el bloque no es prosa literal");
        };
        if b.kind != BlockKind::Paragraph
            || !b.children.is_empty()
            || !marks.is_empty()
            || text.contains(['\n', '\r'])
        {
            return Err("solo se edita un párrafo plano de una línea");
        }
        // Incluso un párrafo plano puede contener sintaxis invisible, como una entidad o
        // una definición de referencia. No perder esos bytes al regenerar su primera versión.
        let original = &self.originals[i];
        if original.text != original.block.plain_text() {
            return Err("el párrafo contiene sintaxis de origen no editable");
        }
        if text != esperado {
            return Err("el texto del bloque ya cambió");
        }
        if nuevo.trim().is_empty() || nuevo.contains(['\n', '\r']) {
            return Err("dividir o eliminar párrafos todavía no está habilitado");
        }

        // Los separadores y bloques intactos se reconstruyen con la procedencia de S-B.
        // Confirmamos el significado del resultado ANTES de aceptar cambios en la sesión.
        let mut candidata = self.doc.clone();
        candidata.blocks[i].content = vec![Inline::text(nuevo)];
        let salida = self.write(&candidata);
        if !mismo_contenido(&candidata, &parse(&salida).doc) {
            return Err("el cambio alteraría la estructura o el contenido de Markdown");
        }
        self.doc = candidata;
        Ok(salida)
    }
}

// El lector asigna IDs nuevos; comparar todo lo demás, incluido el árbol en preorden.
fn mismo_contenido(a: &Document, b: &Document) -> bool {
    fn forma(d: &Document) -> impl Iterator<Item = (&BlockKind, &[Inline], usize)> {
        d.walk()
            .map(|b| (&b.kind, b.content.as_slice(), b.children.len()))
    }
    a.properties == b.properties && forma(a).eq(forma(b))
}
