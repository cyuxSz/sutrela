use super::*;

const MUESTRA: &str = "---\ntitle: Apuntes\n---\n\n# Título *con* énfasis\n\nPárrafo simple.\n\n- uno\n- dos\n  - dos.uno\n\n> [!NOTE]\n> Ojo.\n\n```rust\nfn main() {}\n```\n";

#[test]
fn ida_y_vuelta_documento() {
    let doc = tessera_md::parse(MUESTRA).doc;
    let s = DocStore::from_document(&doc).unwrap();
    assert_eq!(s.to_document().unwrap(), doc);
}

#[test]
fn insertar_texto_y_deshacer() {
    let doc = tessera_md::parse(MUESTRA).doc;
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
    let doc = tessera_md::parse(MUESTRA).doc;
    let mut s = DocStore::from_document(&doc).unwrap();
    let ultimo = doc.blocks.last().unwrap().id;
    s.move_block(ultimo, 0).unwrap();
    assert_eq!(s.to_document().unwrap().blocks[0].id, ultimo);
}

#[test]
fn instantanea() {
    let doc = tessera_md::parse(MUESTRA).doc;
    let mut s = DocStore::from_document(&doc).unwrap();
    s.insert_text(doc.blocks[1].id, 0, "¡").unwrap();
    let bytes = s.snapshot().unwrap();
    let r = DocStore::from_snapshot(doc.id, &bytes).unwrap();
    assert_eq!(r.to_document().unwrap(), s.to_document().unwrap());
}
