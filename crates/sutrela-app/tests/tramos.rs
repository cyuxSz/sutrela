use sutrela_app::tramos::{MAX_LINEAS_POR_TROZO, Region, proyectar};
use sutrela_model::{Block, BlockKind, CalloutKind, Document, Inline};

#[test]
fn agrupa_prosa_y_encierra_bloques_ricos_sin_recorrer_sus_hijos() {
    let encabezado = Block::new(BlockKind::Heading { level: 2 }, "Título");
    let mut lista = Block::new(BlockKind::BulletItem, "Paso");
    let subpaso = Block::new(BlockKind::TaskItem { checked: false }, "Subpaso");
    lista.children.push(subpaso.clone());
    let mut aviso = Block::new(
        BlockKind::Callout {
            callout: CalloutKind::Note,
        },
        "",
    );
    aviso
        .children
        .push(Block::new(BlockKind::Paragraph, "interior rico"));
    let ultimo = Block::new(BlockKind::Paragraph, "Después");
    let doc = Document {
        blocks: vec![
            encabezado.clone(),
            lista.clone(),
            aviso.clone(),
            ultimo.clone(),
        ],
        ..Document::new()
    };
    let mapa = proyectar(&doc);
    assert_eq!(mapa.documento, doc.id);
    let [
        Region::Texto {
            tramo: 0,
            trozo: 0,
            texto,
            lineas,
        },
        Region::Rico {
            bloque,
            profundidad: 0,
        },
        Region::Texto {
            tramo: 1,
            trozo: 0,
            lineas: ultimas,
            ..
        },
    ] = &mapa.regiones[..]
    else {
        panic!("regiones inesperadas: {:?}", mapa.regiones);
    };
    assert_eq!(texto, "Título\nPaso\nSubpaso");
    assert_eq!(
        lineas
            .iter()
            .map(|l| (l.bloque, l.profundidad))
            .collect::<Vec<_>>(),
        [(encabezado.id, 0), (lista.id, 0), (subpaso.id, 1)]
    );
    assert_eq!(*bloque, aviso.id);
    assert_eq!(ultimas[0].bloque, ultimo.id);
}

#[test]
fn bytes_utf8_y_lineas_logicas_incluyen_la_vacia_final() {
    let mut b = Block::new(BlockKind::Paragraph, "Árbol 🦉\r\nNiño");
    b.content.push(Inline::LineBreak);
    let mut cita = Block::new(BlockKind::Quote, "");
    cita.children.push(b.clone());
    let doc = Document {
        blocks: vec![cita],
        ..Document::new()
    };
    let mapa = proyectar(&doc);
    let [Region::Texto { texto, lineas, .. }] = &mapa.regiones[..] else {
        panic!("se esperaba un tramo")
    };
    assert_eq!(texto, "Árbol 🦉\nNiño\n");
    assert_eq!(lineas.len(), 3);
    for (i, esperado) in ["Árbol 🦉", "Niño", ""].iter().enumerate() {
        let l = &lineas[i];
        assert_eq!((l.bloque, l.linea_en_bloque, l.profundidad), (b.id, i, 1));
        assert_eq!(&texto[l.inicio_byte..l.fin_byte], *esperado);
    }
    assert_eq!(proyectar(&doc), mapa, "volver a proyectar no inventa IDs");
}

#[test]
fn trozos_acotados_conservan_el_bloque_y_reinician_despues_de_una_region_rica() {
    let largo = Block::new(
        BlockKind::Paragraph,
        vec!["línea"; MAX_LINEAS_POR_TROZO + 1].join("\n"),
    );
    let siguiente = Block::new(BlockKind::Paragraph, "último");
    let doc = Document {
        blocks: vec![
            largo.clone(),
            Block::new(BlockKind::Divider, ""),
            siguiente.clone(),
        ],
        ..Document::new()
    };
    let mapa = proyectar(&doc);
    let [
        Region::Texto {
            tramo: 0,
            trozo: 0,
            lineas,
            ..
        },
        Region::Texto {
            tramo: 0,
            trozo: 1,
            lineas: resto,
            ..
        },
        Region::Rico { .. },
        Region::Texto {
            tramo: 1,
            trozo: 0,
            lineas: nuevo,
            ..
        },
    ] = &mapa.regiones[..]
    else {
        panic!("trozos inesperados: {:?}", mapa.regiones.len());
    };
    assert_eq!(lineas.len(), MAX_LINEAS_POR_TROZO);
    assert_eq!(
        (
            resto[0].bloque,
            resto[0].linea_en_bloque,
            resto[0].inicio_byte
        ),
        (largo.id, MAX_LINEAS_POR_TROZO, 0)
    );
    assert_eq!(nuevo[0].bloque, siguiente.id);
    assert!(proyectar(&Document::new()).regiones.is_empty());
}
