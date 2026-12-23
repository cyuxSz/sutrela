//! Exportación a Markdown para GitHub/GitLab.
//!
//! Avisos como `> [!NOTE]`, fórmulas como `$…$`/`$$…$$`, tablas GFM y tareas. Los diagramas
//! (`BlockKind::Diagram`) se convertirán a ` ```mermaid ` o SVG cuando exista el motor de dibujo
//! más adelante; hasta entonces se exportan como enlace de imagen a la escena.
//!
//! Si el proveedor `Assets` los tiene, el paquete incluye archivos locales referenciados por
//! bloques de imagen. Conserva el Markdown incluso si la ruta es remota, ambigua o falta el
//! archivo. Este primer corte admite rutas relativas ASCII con `/`, letras, cifras, espacios
//! (o `%20`), puntos internos, guiones y subrayados (hasta 255 bytes por componente).
//! No resuelve imágenes en línea ni escenas ni fija un límite para la ruta completa.
//! El exportador no lee disco ni red; la CLI todavía usa `NoAssets`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use sutrela_model::format::{Assets, Bundle, Exporter};
use sutrela_model::{BlockKind, Document, Result};

/// Exportador `md-github`.
pub struct MdGithub;

impl Exporter for MdGithub {
    fn id(&self) -> &'static str {
        "md-github"
    }

    fn export(&self, doc: &Document, name: &str, assets: &dyn Assets) -> Result<Bundle> {
        let markdown = format!("{name}.md");
        let mut bundle = Bundle::default();
        // Este corte empaqueta al lado del Markdown; el nombre base debe ser de un archivo.
        if !name.contains(['/', '\\']) {
            let rutas: BTreeSet<_> = doc
                .walk()
                .filter_map(|bloque| match &bloque.kind {
                    BlockKind::Image { src, .. } => ruta_portable(src),
                    _ => None,
                })
                .collect();
            // Una referencia sin archivo no debe impedir que se incluya otra que sí existe.
            let disponibles: BTreeMap<_, _> = rutas
                .into_iter()
                .filter_map(|ruta| assets.get(&ruta).map(|bytes| (ruta, bytes)))
                .collect();
            let reservadas = rutas_en_conflicto(&disponibles.keys().cloned().collect(), &markdown);
            for (ruta, bytes) in disponibles {
                if !reservadas.contains(&ruta.to_uppercase()) {
                    bundle.add(ruta, bytes);
                }
            }
        }
        bundle.add(markdown, sutrela_md::to_markdown(doc));
        Ok(bundle)
    }
}

/// Subconjunto portable: no se resuelven URLs ni rutas contra el sistema de archivos.
/// Se traduce solo el espacio escapado para poder empaquetar referencias comunes de Markdown.
fn ruta_portable(destino: &str) -> Option<String> {
    let ruta = destino.trim_start_matches("./").replace("%20", " ");
    ruta.split('/').all(nombre_portable).then_some(ruta)
}

fn nombre_portable(nombre: &str) -> bool {
    if nombre.is_empty()
        || nombre.len() > 255
        || nombre.starts_with(['.', ' '])
        || nombre.ends_with(['.', ' '])
        || !nombre
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
    {
        return false;
    }
    // Los nombres reservados de Windows siguen reservados con extensión.
    let base = nombre
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !matches!(
            base.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
}

/// Reserva el Markdown y omite ambas rutas si su coexistencia depende de las mayúsculas
/// o si una tendría que ser un archivo y una carpeta a la vez.
fn rutas_en_conflicto(rutas: &BTreeSet<String>, markdown: &str) -> HashSet<String> {
    // Con el separador final, un archivo es prefijo exacto solo de sí mismo y de sus
    // descendientes. En orden léxico todos ellos forman un único grupo contiguo.
    let mut claves: Vec<_> = rutas
        .iter()
        .map(String::as_str)
        .chain([markdown])
        .map(|ruta| {
            let mut clave = ruta.to_uppercase();
            clave.push('/');
            clave
        })
        .collect();
    claves.sort_unstable();

    let mut reservadas = HashSet::new();
    let mut grupo: Option<&str> = None;
    for (i, clave) in claves.iter().enumerate() {
        if !grupo.is_some_and(|raiz| clave.starts_with(raiz)) {
            grupo = claves
                .get(i + 1)
                .filter(|siguiente| siguiente.starts_with(clave.as_str()))
                .map(|_| clave.as_str());
        }
        if grupo.is_some() {
            // Quitar únicamente el separador que añadimos arriba.
            reservadas.insert(clave[..clave.len() - 1].to_owned());
        }
    }
    reservadas
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use sutrela_model::format::NoAssets;

    #[test]
    fn exporta_un_md() {
        let src = "# Hola\n\n> [!TIP]\n> Truco.\n\n- [x] hecho\n";
        let doc = sutrela_md::parse(src).doc;
        let b = MdGithub.export(&doc, "nota", &NoAssets).unwrap();
        let md = String::from_utf8(b.files["nota.md"].clone()).unwrap();
        assert_eq!(md, src);
    }

    #[derive(Default)]
    struct Memoria<'a> {
        archivos: BTreeMap<&'a str, Vec<u8>>,
        consultas: RefCell<Vec<String>>,
    }

    impl Assets for Memoria<'_> {
        fn get(&self, ruta: &str) -> Option<Vec<u8>> {
            self.consultas.borrow_mut().push(ruta.to_string());
            self.archivos.get(ruta).cloned()
        }
    }

    #[test]
    fn incluye_imagenes_de_bloque_sin_reescribir_enlaces() {
        let src = concat!(
            "# Nota\n\n",
            "![diagrama](./img/diagrama%20uno.png \"Una vista\")\n\n",
            "![duplicado](img/diagrama%20uno.png)\n\n",
            "> ![anidada](adjuntos/esquema.jpg)\n\n",
            "![falta](img/falta.png)\n\n",
            "![remota](https://example.test/foto.png)\n\n",
            "Texto ![en línea](img/inline.png).\n\n",
            "![](img/escena.sdraw)\n",
        );
        let doc = sutrela_md::parse(src).doc;
        let memoria = Memoria {
            archivos: BTreeMap::from([
                ("img/diagrama uno.png", vec![1, 2, 3]),
                ("adjuntos/esquema.jpg", vec![4, 5]),
                ("img/inline.png", vec![6]),
                ("img/escena.sdraw", vec![7]),
            ]),
            ..Memoria::default()
        };
        let salida_basica = MdGithub.export(&doc, "nota", &NoAssets).unwrap();
        let salida = MdGithub.export(&doc, "nota", &memoria).unwrap();
        assert_eq!(salida.files["nota.md"], salida_basica.files["nota.md"]);
        assert_eq!(salida.files["img/diagrama uno.png"], [1, 2, 3]);
        assert_eq!(salida.files["adjuntos/esquema.jpg"], [4, 5]);
        assert_eq!(salida.files.len(), 3);
        assert_eq!(
            memoria.consultas.take(),
            [
                "adjuntos/esquema.jpg",
                "img/diagrama uno.png",
                "img/falta.png"
            ]
        );
    }

    #[test]
    fn omite_rutas_no_portables_y_reserva_destinos_en_conflicto() {
        let destinos = [
            "NOTA.md",
            "nota.md/figura.png",
            "img/Dibujo.png",
            "img/dibujo.png",
            "img/sub",
            "img/SUB/otra.png",
            "/fuera.png",
            "../fuera.png",
            r"C:\foto.png",
            "https://example.test/foto.png",
            "img/AUX.jpeg",
            ".sutrela/imagen.png",
            "img/foto.png?tema=claro",
            "img/foto.png#detalle",
            "img/ruta%2Foto.png",
            "img/final.",
            "img/correcta.png",
        ];
        let mut doc = Document::new();
        for src in destinos {
            doc.blocks.push(sutrela_model::Block::new(
                BlockKind::Image {
                    src: src.to_string(),
                    alt: "Una figura".to_string(),
                    title: None,
                },
                "",
            ));
        }
        let memoria = Memoria {
            archivos: destinos.into_iter().map(|ruta| (ruta, vec![9])).collect(),
            ..Memoria::default()
        };
        let salida = MdGithub.export(&doc, "nota", &memoria).unwrap();
        let salida_basica = MdGithub.export(&doc, "nota", &NoAssets).unwrap();
        assert_eq!(salida.files["nota.md"], salida_basica.files["nota.md"]);
        assert_eq!(salida.files["img/correcta.png"], [9]);
        assert_eq!(salida.files.len(), 2);
        assert_eq!(
            memoria.consultas.take(),
            [
                "NOTA.md",
                "img/Dibujo.png",
                "img/SUB/otra.png",
                "img/correcta.png",
                "img/dibujo.png",
                "img/sub",
                "nota.md/figura.png",
            ]
        );
    }

    #[test]
    fn una_referencia_sin_archivo_no_excluye_la_que_existe() {
        let doc = sutrela_md::parse(
            "![falta](img/Dibujo.png)\n\n![está](img/dibujo.png)\n\n![falta](img/dibujo.png/otra.png)\n",
        )
        .doc;
        let memoria = Memoria {
            archivos: BTreeMap::from([("img/dibujo.png", vec![1])]),
            ..Memoria::default()
        };
        let salida = MdGithub.export(&doc, "nota", &memoria).unwrap();
        assert_eq!(salida.files["img/dibujo.png"], [1]);
        assert_eq!(salida.files.len(), 2);
    }

    #[test]
    fn agrupa_duplicados_y_ancestros_sin_confundir_prefijos_de_nombre() {
        let rutas = [
            "img",
            "img-2",
            "IMG/sub",
            "img/sub/Fig.png",
            "img/sub/otro.png",
            "img2/sub/Fig.png",
            "fig.png",
            "FIG.PNG",
            "fig.png2",
            "nota.md/portada.png",
        ]
        .map(String::from)
        .into_iter()
        .collect();
        assert_eq!(
            rutas_en_conflicto(&rutas, "nota.md"),
            [
                "IMG",
                "IMG/SUB",
                "IMG/SUB/FIG.PNG",
                "IMG/SUB/OTRO.PNG",
                "FIG.PNG",
                "NOTA.MD",
                "NOTA.MD/PORTADA.PNG",
            ]
            .map(String::from)
            .into_iter()
            .collect()
        );
    }

    #[test]
    fn limita_cada_componente_a_255_bytes_sin_tocar_el_markdown() {
        let valido = format!("img/{}.png", "a".repeat(251));
        let archivo_largo = format!("img/{}.png", "b".repeat(252));
        let carpeta_larga = format!("{}/foto.png", "c".repeat(256));
        let rutas = [
            valido.as_str(),
            archivo_largo.as_str(),
            carpeta_larga.as_str(),
        ];
        let mut doc = Document::new();
        for src in rutas {
            doc.blocks.push(sutrela_model::Block::new(
                BlockKind::Image {
                    src: src.to_string(),
                    alt: "Figura".to_string(),
                    title: None,
                },
                "",
            ));
        }
        let memoria = Memoria {
            archivos: rutas.into_iter().map(|ruta| (ruta, vec![7])).collect(),
            ..Memoria::default()
        };
        let salida = MdGithub.export(&doc, "nota", &memoria).unwrap();
        let salida_basica = MdGithub.export(&doc, "nota", &NoAssets).unwrap();
        assert_eq!(salida.files["nota.md"], salida_basica.files["nota.md"]);
        assert_eq!(salida.files[&valido], [7]);
        assert_eq!(salida.files.len(), 2);
        assert_eq!(memoria.consultas.take(), [valido]);
    }

    #[test]
    fn respeta_los_limites_de_componente_y_la_politica_unicode() {
        // No normalizamos: ni unimos formas canónicas ni ampliamos los nombres de adjunto.
        for ruta in ["Straße.png", "é.png", "e\u{301}.png"] {
            assert_eq!(ruta_portable(ruta), None);
        }
        let rutas = [
            "STRASSE.MD",
            "strasse.md/fig.png",
            "café",
            "cafe\u{301}/nota.png",
        ]
        .map(String::from)
        .into_iter()
        .collect();
        assert_eq!(
            rutas_en_conflicto(&rutas, "Straße.md"),
            ["STRASSE.MD", "STRASSE.MD/FIG.PNG"]
                .map(String::from)
                .into_iter()
                .collect()
        );

        let prefijo = vec!["nivel"; 64].join("/");
        let hija = format!("{prefijo}/foto.png");
        let parecida = format!("{prefijo}-2/foto.png");
        let rutas = [prefijo.clone(), hija.clone(), parecida]
            .into_iter()
            .collect();
        assert_eq!(
            rutas_en_conflicto(&rutas, "nota.md"),
            [prefijo.to_uppercase(), hija.to_uppercase()]
                .into_iter()
                .collect()
        );
    }

    #[test]
    fn la_agrupacion_coincide_con_la_comparacion_por_pares() {
        // Oráculo deliberadamente sencillo, independiente del orden y del agrupamiento.
        // Dos destinos se pisan si son iguales o si uno es una carpeta del otro.
        let opciones = [
            "img",
            "IMG/icono",
            "img-2",
            "img2",
            "STRASSE.md",
            "strasse.md/i",
            "café",
            "cafe\u{301}/fig",
            "Σ/fig",
            "ς",
            "ß",
            "SS",
            "ss/a",
        ];
        for mascara in 0..(1usize << opciones.len()) {
            let rutas: BTreeSet<String> = opciones
                .iter()
                .enumerate()
                .filter(|(i, _)| mascara & (1 << i) != 0)
                .map(|(_, ruta)| (*ruta).to_owned())
                .collect();
            let claves: Vec<String> = rutas
                .iter()
                .map(String::as_str)
                .chain(["Straße.md"])
                .map(str::to_uppercase)
                .collect();
            let mut esperadas = HashSet::new();
            for (i, a) in claves.iter().enumerate() {
                for b in &claves[i + 1..] {
                    let descendiente =
                        |x: &str, y: &str| x.strip_prefix(y).is_some_and(|s| s.starts_with('/'));
                    if a == b || descendiente(a, b) || descendiente(b, a) {
                        esperadas.extend([a.clone(), b.clone()]);
                    }
                }
            }
            assert_eq!(
                rutas_en_conflicto(&rutas, "Straße.md"),
                esperadas,
                "máscara {mascara}"
            );
        }
    }

    #[test]
    fn el_nombre_unicode_del_documento_reserva_el_adjunto_ascii_equivalente() {
        let doc = sutrela_md::parse("![Gemela](STRASSE.MD)\n\n![Correcta](img/si.png)\n").doc;
        let memoria = Memoria {
            archivos: BTreeMap::from([("STRASSE.MD", vec![1]), ("img/si.png", vec![2])]),
            ..Memoria::default()
        };
        let salida = MdGithub.export(&doc, "Straße", &memoria).unwrap();
        assert_eq!(memoria.consultas.take(), ["STRASSE.MD", "img/si.png"]);
        assert_eq!(salida.files.len(), 2);
        assert_eq!(salida.files["img/si.png"], [2]);
        assert_eq!(
            salida.files["Straße.md"],
            sutrela_md::to_markdown(&doc).as_bytes()
        );
    }
}
