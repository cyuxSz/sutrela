use super::*;
use sutrela_model::{BlockKind, CalloutKind, Inline, Mark};

/// Documento sin ids (para comparar estructura).
fn shape(doc: &Document) -> serde_json::Value {
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                m.remove("id");
                m.values_mut().for_each(strip);
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(doc).unwrap();
    strip(&mut v);
    v
}

fn spec() -> Vec<(u64, String, String)> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/commonmark/spec-0.31.2.json"
    );
    let data: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    data.as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["example"].as_u64().unwrap(),
                e["section"].as_str().unwrap().to_string(),
                e["markdown"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

const MUESTRA: &str = "---
title: Apuntes
tags: [rust, gpui]
---

# Título *con* énfasis

Párrafo con **negrita**, *cursiva*, ~~tachado~~, `código`, $x^2$, [[Otra nota|alias]] y
[un enlace](https://example.com \"t\").

- uno
- dos
  - dos.uno
- [x] hecho
- [ ] pendiente

3. tres
4. cuatro

> [!NOTE]
> Ojo con esto.

> Cita
> en dos líneas.

```rust
fn main() {}
```

$$
\\int_0^1 x\\,dx
$$

| a | b |
|:--|--:|
| 1 | 2 |

---

![figura](img/f.png \"Figura\")

![](diagramas/flujo.sdraw)

<div>html crudo</div>
";

#[test]
fn ida_y_vuelta_sin_cambios_da_los_mismos_bytes() {
    let p = parse(MUESTRA);
    assert_eq!(p.write(&p.doc), MUESTRA);
}

#[test]
fn spec_commonmark_sin_perdidas() {
    let mut fallos = Vec::new();
    for (n, _, md) in spec() {
        let p = parse(&md);
        if p.write(&p.doc) != md {
            fallos.push(n);
        }
    }
    assert!(
        fallos.is_empty(),
        "ejemplos que no conservan los bytes: {fallos:?}"
    );
}

/// Ida y vuelta semántica: Markdown generado desde cero vuelve a dar el mismo documento.
/// Umbral exigente sobre los 652 ejemplos de la especificación; los casos raros (HTML, enlaces
/// de referencia...) se guardan como `Raw` y también deben coincidir.
#[test]
fn spec_commonmark_regenerado_equivale() {
    let ejemplos = spec();
    let mut fallos = Vec::new();
    for (n, sec, md) in &ejemplos {
        let a = parse(md);
        let regen = to_markdown(&a.doc);
        let b = parse(&regen);
        if shape(&a.doc) != shape(&b.doc) {
            fallos.push(format!("{n} ({sec})"));
        }
    }
    let ok = ejemplos.len() - fallos.len();
    let pct = ok as f64 * 100.0 / ejemplos.len() as f64;
    eprintln!(
        "regenerado equivalente: {ok}/{} ({pct:.1} %)",
        ejemplos.len()
    );
    if std::env::var("SUTRELA_MD_FALLOS").is_ok() {
        eprintln!("fallos: {fallos:#?}");
    }
    assert!(
        pct >= 98.5,
        "solo {pct:.1} % equivalente; fallos: {fallos:?}"
    );
}

#[test]
fn modelo_de_la_muestra() {
    let p = parse(MUESTRA);
    let d = &p.doc;
    assert_eq!(
        d.properties["title"],
        sutrela_model::Value::Text("Apuntes".into())
    );
    let kinds: Vec<_> = d.blocks.iter().map(|b| &b.kind).collect();
    assert!(matches!(kinds[0], BlockKind::Heading { level: 1 }));
    assert!(matches!(kinds[2], BlockKind::BulletItem));
    assert_eq!(d.blocks[3].children.len(), 1, "sublista como hijos");
    assert!(matches!(kinds[4], BlockKind::TaskItem { checked: true }));
    assert!(matches!(kinds[5], BlockKind::TaskItem { checked: false }));
    assert!(matches!(
        kinds[6],
        BlockKind::OrderedItem { start: Some(3) }
    ));
    assert!(matches!(kinds[7], BlockKind::OrderedItem { start: None }));
    assert!(matches!(
        kinds[8],
        BlockKind::Callout {
            callout: CalloutKind::Note
        }
    ));
    assert!(matches!(kinds[9], BlockKind::Quote));
    assert!(matches!(kinds[10], BlockKind::Code { .. }));
    assert!(matches!(kinds[11], BlockKind::Math { .. }));
    assert!(matches!(kinds[12], BlockKind::Table { .. }));
    assert!(matches!(kinds[13], BlockKind::Divider));
    assert!(matches!(kinds[14], BlockKind::Image { .. }));
    assert!(matches!(kinds[15], BlockKind::Diagram { .. }));
    assert!(matches!(kinds[16], BlockKind::Raw { .. }));
    let p1 = &d.blocks[1].content;
    assert!(
        p1.iter()
            .any(|i| matches!(i, Inline::Text { marks, .. } if marks == &[Mark::Bold]))
    );
    assert!(
        p1.iter()
            .any(|i| matches!(i, Inline::Math { tex } if tex == "x^2"))
    );
    assert!(p1.iter().any(|i| matches!(i, Inline::WikiLink { target, alias: Some(a) } if target == "Otra nota" && a == "alias")));
}

#[test]
fn editar_un_bloque_solo_reescribe_ese_bloque() {
    let p = parse(MUESTRA);
    let mut doc = p.doc.clone();
    // Cambiar el título.
    doc.blocks[0].content = vec![Inline::text("Nuevo título")];
    let out = p.write(&doc);
    assert_eq!(
        out,
        MUESTRA.replace("# Título *con* énfasis", "# Nuevo título")
    );
}

#[test]
fn insertar_y_borrar_bloques() {
    let src = "# A\n\nuno\n\ndos\n";
    let p = parse(src);
    let mut doc = p.doc.clone();
    doc.blocks.remove(1);
    assert_eq!(p.write(&doc), "# A\n\ndos\n");
    let mut doc = p.doc.clone();
    doc.blocks
        .insert(2, Block::new(BlockKind::Paragraph, "medio"));
    assert_eq!(p.write(&doc), "# A\n\nuno\n\nmedio\n\ndos\n");
}

#[test]
fn cambiar_propiedades_regenera_frontmatter() {
    let p = parse(MUESTRA);
    let mut doc = p.doc.clone();
    doc.properties.insert(
        "estado".into(),
        sutrela_model::Value::Text("borrador".into()),
    );
    let out = p.write(&doc);
    let again = parse(&out);
    assert_eq!(
        again.doc.properties["estado"],
        sutrela_model::Value::Text("borrador".into())
    );
    assert!(
        out.contains("# Título *con* énfasis"),
        "el resto se conserva"
    );
}

#[test]
fn texto_con_simbolos_se_escapa() {
    let mut doc = Document::new();
    doc.blocks.push(Block::new(
        BlockKind::Paragraph,
        "# no es título, *ni* [enlace] ni `código` 1. ni lista",
    ));
    let md = to_markdown(&doc);
    let back = parse(&md);
    assert_eq!(back.doc.blocks.len(), 1);
    assert_eq!(
        back.doc.blocks[0].plain_text(),
        doc.blocks[0].plain_text(),
        "md: {md}"
    );
}

#[test]
fn documento_vacio() {
    let p = parse("");
    assert!(p.doc.blocks.is_empty());
    assert_eq!(p.write(&p.doc), "");
    assert_eq!(to_markdown(&Document::new()), "");
}

/// Depuración: `SUTRELA_MD_EJEMPLO=39,40 cargo test -p sutrela-md depurar -- --nocapture`
#[test]
fn depurar() {
    let Ok(lista) = std::env::var("SUTRELA_MD_EJEMPLO") else {
        return;
    };
    for n in lista
        .split(',')
        .filter_map(|s| s.trim().parse::<u64>().ok())
    {
        let (_, _, md) = spec().into_iter().find(|e| e.0 == n).unwrap();
        let a = parse(&md);
        let regen = to_markdown(&a.doc);
        let b = parse(&regen);
        eprintln!(
            "=== {n}\n--- md\n{md:?}\n--- regenerado\n{regen:?}\n--- a\n{}\n--- b\n{}",
            shape(&a.doc),
            shape(&b.doc)
        );
        if n == 207 {
            eprintln!("--- write\n{:?}", a.write(&a.doc));
        }
    }
}

#[test]
fn notas_al_pie_conservan_su_posicion() {
    let src = "Texto[^a].\n\n[^a]: La nota.\n\n## Después\n\nMás texto.\n";
    let p = parse(src);
    assert_eq!(p.write(&p.doc), src);
    assert!(
        matches!(p.doc.blocks[1].kind, BlockKind::Raw { .. }),
        "la definición queda en su sitio"
    );
    assert!(matches!(
        p.doc.blocks[2].kind,
        BlockKind::Heading { level: 2 }
    ));
}

#[test]
fn corpus_portable_conserva_bytes_fuera_del_bloque_editado() {
    let muestra = include_str!("../../../corpus/sintetico/edicion-portable.md");
    let ediciones = [
        ("# Título método", "# Título revisado", "Título revisado"),
        (
            "Tramo editable con café, café, 日本語 y 🧪.",
            "Prosa revisada con caña, ñ, 新しい y 🧪.",
            "Prosa revisada con caña, ñ, 新しい y 🧪.",
        ),
        ("Epílogo útil.", "Epílogo revisado.", "Epílogo revisado."),
    ];
    for eol in ["\n", "\r\n"] {
        let original = format!("{muestra}\n \t\n\n").replace('\n', eol);
        let p = parse(&original);
        assert_eq!(p.write(&p.doc).as_bytes(), original.as_bytes());
        assert!(
            p.doc
                .blocks
                .iter()
                .any(|b| matches!(b.kind, BlockKind::Table { .. }))
        );
        assert!(
            p.doc
                .blocks
                .iter()
                .any(|b| matches!(b.kind, BlockKind::Raw { .. }))
        );

        for (antes, despues, nuevo_texto) in ediciones {
            let mut doc = p.doc.clone();
            let texto = antes.trim_start_matches("# ");
            let coincidencias: Vec<_> = doc
                .blocks
                .iter_mut()
                .filter(|b| b.content == vec![Inline::text(texto)])
                .collect();
            assert_eq!(coincidencias.len(), 1, "{antes} debe ser un bloque real");
            let bloque = coincidencias.into_iter().next().unwrap();
            bloque.content = vec![Inline::text(nuevo_texto)];
            let esperado = original.replacen(antes, despues, 1);
            let guardado = p.write(&doc);
            assert_eq!(guardado, esperado, "editando {antes} con {eol:?}");
            assert_eq!(shape(&parse(&guardado).doc), shape(&doc));
        }
    }
}

#[test]
fn cambiar_de_tipo_usa_un_separador_estructural_seguro() {
    let p = parse("- A\n- B\n");
    let mut doc = p.doc.clone();
    doc.blocks[1].kind = BlockKind::Paragraph;
    let guardado = p.write(&doc);
    assert_eq!(guardado, "- A\n\nB\n");
    assert_eq!(shape(&parse(&guardado).doc), shape(&doc));
}

#[test]
fn cambiar_payload_no_borra_la_definicion_entre_bloques() {
    let antes = "Lee [la guía][g].\n\n[g]: ./guia.md\n\n";
    for (bloque, esperado) in [
        ("~~~rust\nlet x = 1;\n~~~\n", "let x = 2;"),
        ("## Capítulo\n", "### Capítulo"),
    ] {
        for eol in ["\n", "\r\n"] {
            let fuente = format!("{antes}{bloque}").replace('\n', eol);
            let p = parse(&fuente);
            let mut doc = p.doc.clone();
            assert_eq!(doc.blocks.len(), 2);
            match &mut doc.blocks[1].kind {
                BlockKind::Code { code, .. } => *code = code.replace("= 1;", "= 2;"),
                BlockKind::Heading { level } => *level = 3,
                tipo => panic!("se esperaba código o título, no {tipo:?}"),
            }
            let guardado = p.write(&doc);
            assert!(
                guardado.starts_with(&antes.replace('\n', eol)),
                "{guardado:?}"
            );
            assert!(guardado.contains(esperado), "{guardado:?}");
            assert_eq!(shape(&parse(&guardado).doc), shape(&doc));
        }
    }
}

#[test]
fn cambiar_estado_de_tarea_mantiene_lista_y_separador() {
    let fuente = "- [ ] Leer\r\n- [x] Escribir\r\n";
    let p = parse(fuente);
    let mut doc = p.doc.clone();
    let BlockKind::TaskItem { checked } = &mut doc.blocks[0].kind else {
        panic!("se esperaba un bloque de tarea");
    };
    *checked = true;
    let guardado = p.write(&doc);
    assert_eq!(guardado, "- [x] Leer\r\n- [x] Escribir\r\n");
    assert_eq!(shape(&parse(&guardado).doc), shape(&doc));
}

#[test]
fn editar_cita_no_absorbe_el_parrafo_siguiente() {
    for eol in ["\n", "\r\n"] {
        for (fuente, esperado) in [
            (
                "> Nota original.\n>\nPárrafo aparte.\n",
                "> Editada.\n\nPárrafo aparte.\n",
            ),
            (
                "> Nota original.\n \t\nPárrafo aparte.\n",
                "> Editada.\n \t\nPárrafo aparte.\n",
            ),
        ] {
            let fuente = fuente.replace('\n', eol);
            let p = parse(&fuente);
            assert_eq!(p.write(&p.doc), fuente);
            let mut doc = p.doc.clone();
            assert_eq!(doc.blocks.len(), 2);
            assert!(matches!(doc.blocks[0].kind, BlockKind::Quote));
            assert!(matches!(doc.blocks[1].kind, BlockKind::Paragraph));
            doc.blocks[0].content = vec![Inline::text("Editada.")];
            let guardado = p.write(&doc);
            assert_eq!(guardado, esperado.replace('\n', eol));
            assert_eq!(shape(&parse(&guardado).doc), shape(&doc));
        }
    }
}

#[test]
fn editar_cita_no_absorbe_imagenes_diagramas_ni_codigo_sangrado() {
    for eol in ["\n", "\r\n"] {
        for siguiente in [
            "![alt](pic.png)\n",
            "![](flujo.sdraw)\n",
            "    let a = 1;\n",
        ] {
            let fuente = format!("> Nota.\n>\n{siguiente}").replace('\n', eol);
            let p = parse(&fuente);
            assert_eq!(p.write(&p.doc), fuente);
            let mut doc = p.doc.clone();
            assert_eq!(doc.blocks.len(), 2, "{siguiente}");
            assert!(!matches!(doc.blocks[1].kind, BlockKind::Paragraph));
            doc.blocks[0].content = vec![Inline::text("Editada.")];
            let guardado = p.write(&doc);
            assert_eq!(
                guardado,
                format!("> Editada.\n\n{siguiente}").replace('\n', eol)
            );
            assert_eq!(shape(&parse(&guardado).doc), shape(&doc));
        }
    }
}

#[test]
fn editar_alerta_conserva_referencias_y_parrafo_separado() {
    for eol in ["\n", "\r\n"] {
        let fuente = concat!(
            "Leer [la guía][g] y [las notas][n].\n\n",
            "[g]: ./guia.md\n[n]: ./notas.md\n\n",
            "> [!NOTE]\n> Revisar.\n>\nPárrafo independiente.\n",
        )
        .replace('\n', eol);
        let p = parse(&fuente);
        let mut doc = p.doc.clone();
        assert_eq!(doc.blocks.len(), 3);
        let BlockKind::Callout { callout } = &mut doc.blocks[1].kind else {
            panic!("se esperaba una alerta");
        };
        *callout = CalloutKind::Warning;
        let guardado = p.write(&doc);
        assert!(guardado.starts_with(fuente.split('>').next().unwrap()));
        assert!(guardado.ends_with(&format!("{eol}{eol}Párrafo independiente.{eol}")));
        assert!(guardado.contains("[!WARNING]"));
        let reabierto = parse(&guardado);
        assert_eq!(shape(&reabierto.doc), shape(&doc));
        assert_eq!(reabierto.write(&reabierto.doc), guardado);
    }
}
