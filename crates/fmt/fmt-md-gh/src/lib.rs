//! Exportación a Markdown para GitHub/GitLab.
//!
//! Avisos como `> [!NOTE]`, fórmulas como `$…$`/`$$…$$`, tablas GFM y tareas. Los diagramas
//! (`BlockKind::Diagram`) se convertirán a ` ```mermaid ` o SVG cuando exista el motor de dibujo
//! más adelante; hasta entonces se exportan como enlace de imagen a la escena.

use sutrela_model::format::{Assets, Bundle, Exporter};
use sutrela_model::{Document, Result};

/// Exportador `md-github`.
pub struct MdGithub;

impl Exporter for MdGithub {
    fn id(&self) -> &'static str {
        "md-github"
    }

    fn export(&self, doc: &Document, name: &str, _assets: &dyn Assets) -> Result<Bundle> {
        let mut b = Bundle::default();
        b.add(format!("{name}.md"), sutrela_md::to_markdown(doc));
        Ok(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sutrela_model::format::NoAssets;

    #[test]
    fn exporta_un_md() {
        let src = "# Hola\n\n> [!TIP]\n> Truco.\n\n- [x] hecho\n";
        let doc = sutrela_md::parse(src).doc;
        let b = MdGithub.export(&doc, "nota", &NoAssets).unwrap();
        let md = String::from_utf8(b.files["nota.md"].clone()).unwrap();
        assert_eq!(md, src);
    }
}
