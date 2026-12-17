use sutrela_md::parse;
use sutrela_model::BlockId;

#[test]
fn cambia_solo_el_id_indicado_y_la_edicion_inversa_restaura_cada_byte() {
    let original = "# Encabezado\r\n\r\nIgual.\r\n\r\n~~~txt\r\nIgual.\r\n~~~\r\n\r\nIgual.\r\n\r\n[ref]: /mantener\r\n";
    let mut p = parse(original);
    let id = p.doc.blocks[3].id;
    let nuevo = "Prueba 👩🏽‍🔬, cafe\u{301} y 日本語.";
    let salida = p.editar_parrafo(id, "Igual.", nuevo).unwrap();
    assert_eq!(
        salida,
        original.replace("Igual.\r\n\r\n[ref]", &format!("{nuevo}\r\n\r\n[ref]"))
    );
    assert_eq!(p.doc.blocks[3].id, id);
    assert_eq!(p.editar_parrafo(id, nuevo, "Igual.").unwrap(), original);
}

#[test]
fn un_rechazo_no_modifica_ni_el_modelo_ni_el_markdown() {
    let src = "Hola.\n\n**Con marcas**\n\n> Cita\n\n~~~txt\ncódigo\n~~~\n\nA &amp; B\n";
    let mut p = parse(src);
    let ids: Vec<_> = p.doc.blocks.iter().map(|b| b.id).collect();
    for (id, esperado, nuevo) in [
        (BlockId::new(), "Hola.", "Otro"),
        (ids[0], "Texto obsoleto", "Otro"),
        (ids[1], "Con marcas", "Aplanado"),
        (ids[2], "Cita", "Otro"),
        (ids[3], "", "Otro"),
        (ids[4], "A & B", "Entidad modificada"),
        (ids[0], "Hola.", ""),
        (ids[0], "Hola.", "dos\r\npárrafos"),
        (ids[0], "Hola.", "    código indentado"),
    ] {
        let antes = p.doc.clone();
        assert!(
            p.editar_parrafo(id, esperado, nuevo).is_err(),
            "{esperado:?} → {nuevo:?}"
        );
        assert_eq!(p.doc, antes);
        assert_eq!(p.write(&p.doc), src);
    }
}

#[test]
fn no_acepta_una_sesion_vieja_ni_el_texto_previo_tras_confirmar_una_edicion() {
    let src = "Primera versión.\n";
    let mut p = parse(src);
    let id = p.doc.blocks[0].id;
    let fresco = parse(src).doc.blocks[0].id;
    let nuevo = "Literal con *asteriscos*.";
    let salida = p.editar_parrafo(id, "Primera versión.", nuevo).unwrap();
    assert_eq!(parse(&salida).doc.blocks[0].plain_text(), nuevo);
    assert!(p.editar_parrafo(fresco, nuevo, "Otra.").is_err());
    assert!(p.editar_parrafo(id, "Primera versión.", "Otra.").is_err());
    assert_eq!(p.write(&p.doc), salida);
}
