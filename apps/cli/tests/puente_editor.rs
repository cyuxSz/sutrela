//! Puente de contratos bajo el editor; no monta GPUI ni simula persistencia.
use serde_json::json;
use std::path::PathBuf;
use sutrela_app::tramos::{Region, proyectar};
use sutrela_app::{AppCtx, registry};
use sutrela_md::parse;
use sutrela_model::{Block, BlockKind, Document, Inline};

#[test]
fn el_markdown_del_editor_no_crea_el_contenedor_con_inline_vacio_del_modelo() {
    // Casos del Textarea: cita sin texto propio, listas anidadas y comentario Markdown.
    for (fuente, primera) in [
        (">\n> Niño 🦉\n", "Niño 🦉"),
        ("> > Niño 🦉\n", "Niño 🦉"),
        ("- Padre\n  - Niño 🦉\n", "Padre"),
        ("<!-- nota -->\n\n> Niño 🦉\n", "Niño 🦉"),
    ] {
        let doc = parse(fuente).doc;
        let mapa = proyectar(&doc);
        let primera_prosa = mapa.regiones.iter().find_map(|region| match region {
            Region::Texto { texto, .. } => texto.lines().next(),
            Region::Rico { .. } => None,
        });
        assert_eq!(primera_prosa, Some(primera), "{fuente:?}");
        assert!(
            doc.walk().all(|b| b.children.is_empty()
                || b.content.is_empty()
                || !b.plain_text().is_empty()),
            "{fuente:?}"
        );
    }
}

#[test]
fn un_contenedor_externo_no_desplaza_el_origen_del_primer_hijo() {
    let mut padre = Block::new(BlockKind::Quote, "");
    padre.content.push(Inline::text(""));
    let hijo = Block::new(BlockKind::Paragraph, "Niño 🦉");
    padre.children.push(hijo.clone());
    let doc = Document {
        blocks: vec![padre],
        ..Document::new()
    };
    let mapa = proyectar(&doc);
    let [Region::Texto { texto, lineas, .. }] = &mapa.regiones[..] else {
        panic!("se esperaba una región de texto");
    };
    assert_eq!(texto.lines().next(), Some("Niño 🦉"));
    assert_eq!(lineas.len(), 1);
    let primera = &lineas[0];
    assert_eq!((primera.bloque, primera.profundidad), (hijo.id, 1));
    assert_eq!(&texto[primera.inicio_byte..primera.fin_byte], "Niño 🦉");
}

struct Boveda(PathBuf);
impl Boveda {
    fn nueva() -> Self {
        let momento = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let raiz =
            std::env::temp_dir().join(format!("sutrela-puente-{}-{momento}", std::process::id()));
        std::fs::create_dir(&raiz).unwrap();
        Self(raiz)
    }
}
impl Drop for Boveda {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn proyectar_y_previsualizar_relee_la_pestana_activa_sin_escribir_la_boveda() {
    let boveda = Boveda::nueva();
    let archivo_a = boveda.0.join("a.md");
    let archivo_b = boveda.0.join("b.md");
    let inicial = "# Título\r\n\r\nLee [la guía][ref].\r\n\r\n[ref]: ./guia.md\r\n\r\n> Cita anterior.\r\n\r\nPárrafo con cafe\u{301}.\r\n";
    let b = "Párrafo con cafe\u{301}.\r\n";
    std::fs::write(&archivo_a, inicial).unwrap();
    std::fs::write(&archivo_b, b).unwrap();
    let reg = registry();
    let mut ctx = AppCtx::default();
    let run = |ctx: &mut AppCtx, id, datos| reg.run(ctx, id, datos).unwrap();
    run(&mut ctx, "vault.open", json!({"path": boveda.0}));
    run(&mut ctx, "doc.open", json!({"path": "a.md"}));
    let borrador = inicial.replace("Cita anterior.", "Cita del borrador 🧭.");
    assert_eq!(
        run(&mut ctx, "doc.set_text", json!({"text": &borrador})),
        true
    );
    // Este es el mismo origen que usa el shell: texto de la pestaña activa.
    let mut instantanea = parse(&ctx.workspace.active_tab().unwrap().text);
    let mapa = proyectar(&instantanea.doc);
    let [Region::Texto { texto, lineas, .. }] = &mapa.regiones[..] else {
        panic!("se esperaba una región de texto");
    };
    assert_eq!(
        texto,
        "Título\nLee la guía.\nCita del borrador 🧭.\nPárrafo con cafe\u{301}."
    );
    let linea = lineas.last().unwrap();
    let esperado = &texto[linea.inicio_byte..linea.fin_byte];
    let id = linea.bloque;
    let nuevo = "Párrafo con café, 日本語 y 👩🏽‍🔬.";
    let propuesta = instantanea.editar_parrafo(id, esperado, nuevo).unwrap();
    assert_eq!(propuesta, borrador.replace(esperado, nuevo));
    assert!(propuesta.contains("> Cita del borrador 🧭.\r\n\r\n"));
    assert!(propuesta.contains("[ref]: ./guia.md\r\n"));

    // Cambiar de pestaña invalida el ID de la lectura previa aun con el mismo texto visible.
    run(&mut ctx, "doc.open", json!({"path": "b.md"}));
    let actual = ctx.workspace.active_tab().unwrap();
    assert_eq!(actual.path, "b.md");
    let mut ajena = parse(&actual.text);
    assert!(ajena.editar_parrafo(id, esperado, nuevo).is_err());
    assert_eq!(ajena.write(&ajena.doc), b);
    assert_eq!(
        ctx.workspace
            .tabs
            .iter()
            .find(|t| t.path == "a.md")
            .unwrap()
            .text,
        borrador
    );
    assert_eq!(std::fs::read(archivo_a).unwrap(), inicial.as_bytes());
    assert_eq!(std::fs::read(archivo_b).unwrap(), b.as_bytes());
}
