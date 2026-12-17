use super::*;

const MUESTRA: &str = "---\ntitle: Apuntes\n---\n\n# Título *con* énfasis\n\nPárrafo simple.\n\n- uno\n- dos\n  - dos.uno\n\n> [!NOTE]\n> Ojo.\n\n```rust\nfn main() {}\n```\n";

#[test]
fn ida_y_vuelta_documento() {
    let doc = sutrela_md::parse(MUESTRA).doc;
    let s = DocStore::from_document(&doc).unwrap();
    assert_eq!(s.to_document().unwrap(), doc);
}

#[test]
fn insertar_texto_y_deshacer() {
    let doc = sutrela_md::parse(MUESTRA).doc;
    let mut s = DocStore::from_document(&doc).unwrap();
    let id = doc.blocks[1].id; // "Párrafo simple."
    s.insert_text(id, 8, "muy ").unwrap();
    assert_eq!(
        s.to_document().unwrap().blocks[1].plain_text(),
        "Párrafo muy simple."
    );
    assert!(s.undo().unwrap());
    assert_eq!(s.to_document().unwrap(), doc);
    assert!(s.redo().unwrap());
    assert_eq!(
        s.to_document().unwrap().blocks[1].plain_text(),
        "Párrafo muy simple."
    );
}

#[test]
fn mover_bloque() {
    let doc = sutrela_md::parse(MUESTRA).doc;
    let mut s = DocStore::from_document(&doc).unwrap();
    let ultimo = doc.blocks.last().unwrap().id;
    s.move_block(ultimo, 0).unwrap();
    assert_eq!(s.to_document().unwrap().blocks[0].id, ultimo);
}

#[test]
fn instantanea() {
    let doc = sutrela_md::parse(MUESTRA).doc;
    let mut s = DocStore::from_document(&doc).unwrap();
    s.insert_text(doc.blocks[1].id, 0, "¡").unwrap();
    let bytes = s.snapshot().unwrap();
    let r = DocStore::from_snapshot(doc.id, &bytes).unwrap();
    assert_eq!(r.to_document().unwrap(), s.to_document().unwrap());
}

#[test]
fn primeras_ediciones_offline_convergen_sin_perder_texto() {
    let original = sutrela_md::parse("Texto: café.\n\n- Lista\n  - Hijos: té.\n").doc;
    let parrafo = original.blocks[0].id;
    let hijo = original.blocks[1].children[0].id;

    let semilla = DocStore::from_document(&original).unwrap();
    // El dueño convierte una vez antes de repartir la base compartida (ADR 0005).
    for &nodo in semilla.nodes.values() {
        let meta = semilla.tree.get_meta(nodo).unwrap();
        semilla.text_of(&meta).unwrap();
    }
    semilla.doc.commit();
    assert_eq!(semilla.to_document().unwrap(), original);
    let base = semilla.snapshot().unwrap();
    let version = semilla.doc.oplog_vv();
    let mut a = DocStore::from_snapshot(original.id, &base).unwrap();
    let mut b = DocStore::from_snapshot(original.id, &base).unwrap();
    a.doc.set_peer_id(1).unwrap();
    b.doc.set_peer_id(2).unwrap();

    // Ambas réplicas editan por primera vez el mismo lugar sin conocer los cambios de la otra.
    let inicio_parrafo = "Texto: ".chars().count();
    let inicio_hijo = "Hijos: ".chars().count();
    a.insert_text(parrafo, inicio_parrafo, "🧪 ").unwrap();
    b.insert_text(parrafo, inicio_parrafo, "日本語 ").unwrap();
    a.insert_text(hijo, inicio_hijo, "alpha ").unwrap();
    b.insert_text(hijo, inicio_hijo, "β ").unwrap();

    let cambios_a = a.doc.export(ExportMode::updates(&version)).unwrap();
    let cambios_b = b.doc.export(ExportMode::updates(&version)).unwrap();

    a.doc.import(&cambios_b).unwrap();
    b.doc.import(&cambios_a).unwrap();
    // Una reconexión puede repetir la entrega, pero no debe repetir el texto.
    a.doc.import(&cambios_b).unwrap();
    b.doc.import(&cambios_a).unwrap();
    let resultado = a.to_document().unwrap();
    assert_eq!(resultado, b.to_document().unwrap());
    let texto = resultado.blocks[0].plain_text();
    let texto_hijo = resultado.blocks[1].children[0].plain_text();
    assert!(
        ["Texto: 🧪 日本語 café.", "Texto: 日本語 🧪 café."].contains(&texto.as_str()),
        "las dos ediciones y el texto original deben aparecer una vez: {texto:?}"
    );
    assert!(
        ["Hijos: alpha β té.", "Hijos: β alpha té."].contains(&texto_hijo.as_str()),
        "también conserva las dos ediciones de un bloque anidado: {texto_hijo:?}"
    );

    // Un equipo que vuelve a la base puede recibir los cambios en cualquier orden.
    for orden in [[&cambios_a, &cambios_b], [&cambios_b, &cambios_a]] {
        let c = DocStore::from_snapshot(original.id, &base).unwrap();
        for cambio in orden {
            c.doc.import(cambio).unwrap();
        }
        assert_eq!(resultado, c.to_document().unwrap());
    }
}
