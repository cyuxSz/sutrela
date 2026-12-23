use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use sutrela_model::{Block, BlockKind, Document};

struct Archivo(PathBuf);
impl Drop for Archivo {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn escribir(texto: &str, ext: &str) -> Archivo {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let ruta =
        std::env::temp_dir().join(format!("sutrela-tramos-{}-{ts}.{ext}", std::process::id()));
    std::fs::write(&ruta, texto).unwrap();
    Archivo(ruta)
}
fn tramos(path: &Path, json: bool) -> Value {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sutrela"));
    cmd.arg("tramos").arg(path);
    if json {
        cmd.arg("--documento-json");
    }
    let salida = cmd.output().unwrap();
    assert!(
        salida.status.success(),
        "{}",
        String::from_utf8_lossy(&salida.stderr)
    );
    serde_json::from_slice(&salida.stdout).unwrap()
}

#[test]
fn cli_proyecta_markdown_real_sin_reescribirlo() {
    let md = "# Título\r\n\r\n**Prosa**\r\n\r\n```txt\r\nbloco\r\n```\r\n\r\nOtro\r\n";
    let archivo = escribir(md, "md");
    let valor = tramos(&archivo.0, false);
    let regiones = valor["regiones"].as_array().unwrap();
    assert_eq!(regiones.len(), 3);
    assert_eq!(regiones[0]["texto"], "Título\nProsa");
    assert_eq!(regiones[1]["tipo"], "rico");
    assert_eq!(regiones[2]["texto"], "Otro");
    assert_eq!(std::fs::read(&archivo.0).unwrap(), md.as_bytes());
}

#[test]
fn cli_conserva_los_ids_al_proyectar_un_documento_json() {
    let bloque = Block::new(BlockKind::Paragraph, "Unicode: á🦉");
    let doc = Document {
        blocks: vec![bloque.clone()],
        ..Document::new()
    };
    let entrada = serde_json::to_string(&doc).unwrap();
    let archivo = escribir(&entrada, "json");
    let primera = tramos(&archivo.0, true);
    assert_eq!(primera["documento"], serde_json::to_value(doc.id).unwrap());
    assert_eq!(
        primera["regiones"][0]["lineas"][0]["bloque"],
        serde_json::to_value(bloque.id).unwrap()
    );
    assert_eq!(primera, tramos(&archivo.0, true));
}

#[test]
fn cli_previsualiza_la_edicion_de_un_tramo_del_corpus_sin_sobrescribirlo() {
    let md = include_str!("../../../corpus/sintetico/edicion-portable.md");
    let archivo = escribir(md, "md");
    let antes = "Tramo editable con café, café, 日本語 y 🧪.";
    let despues = "Segundo tramo con 🛶 y café.";
    let out = Command::new(env!("CARGO_BIN_EXE_sutrela"))
        .arg("editar-tramo")
        .arg(&archivo.0)
        .args(["--linea", "1", "--esperado", antes, "--nuevo", despues])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, md.replace(antes, despues).as_bytes());
    let invalida = Command::new(env!("CARGO_BIN_EXE_sutrela"))
        .arg("editar-tramo")
        .arg(&archivo.0)
        .args(["--linea", "999", "--esperado", antes, "--nuevo", despues])
        .output()
        .unwrap();
    assert!(!invalida.status.success());
    assert!(invalida.stdout.is_empty());
    assert_eq!(std::fs::read(&archivo.0).unwrap(), md.as_bytes());
}

#[test]
fn cli_conserva_cita_referencia_y_proyeccion_tras_editar_unicode() {
    let antes = "Párrafo editable: cafe\u{301} 🧪.";
    let despues = "Párrafo corregido: café 👩🏽‍🔬 y 日本語.";
    for salto in ["\n", "\r\n"] {
        let md = format!(
            "# Título\n\nLee [la guía][ref].\n\n[ref]: ./guia.md\n\n> Cita con té.\n\n{antes}\n\n~~~txt\ncódigo\n~~~\n",
        )
        .replace('\n', salto);
        let archivo = escribir(&md, "md");
        let mapa = tramos(&archivo.0, false);
        let reg = &mapa["regiones"][0];
        let texto = reg["texto"].as_str().unwrap();
        let linea = texto.lines().position(|l| l == antes).unwrap();
        assert_eq!(
            texto.lines().collect::<Vec<_>>(),
            ["Título", "Lee la guía.", "Cita con té.", antes]
        );
        let origen = &reg["lineas"][linea];
        let (inicio, fin) = (
            origen["inicio_byte"].as_u64().unwrap() as usize,
            origen["fin_byte"].as_u64().unwrap() as usize,
        );
        assert_eq!(&texto[inicio..fin], antes);
        assert_eq!(mapa["regiones"][1]["tipo"], "rico");

        let salida = Command::new(env!("CARGO_BIN_EXE_sutrela"))
            .arg("editar-tramo")
            .arg(&archivo.0)
            .args([
                "--linea",
                &linea.to_string(),
                "--esperado",
                antes,
                "--nuevo",
                despues,
            ])
            .output()
            .unwrap();
        assert!(
            salida.status.success(),
            "{}",
            String::from_utf8_lossy(&salida.stderr)
        );
        assert_eq!(salida.stdout, md.replace(antes, despues).as_bytes());
        assert_eq!(std::fs::read(&archivo.0).unwrap(), md.as_bytes());
        let propuesta = escribir(std::str::from_utf8(&salida.stdout).unwrap(), "md");
        let reproyectado = tramos(&propuesta.0, false);
        assert_eq!(
            reproyectado["regiones"][0]["texto"],
            texto.replace(antes, despues)
        );
        assert_eq!(reproyectado["regiones"][1]["tipo"], "rico");
    }
}

#[test]
fn cli_omite_contenedor_sin_texto_proyectado_y_conserva_lineas_editables() {
    use sutrela_model::Inline;

    let hijo = Block::new(BlockKind::Paragraph, "Niño 🦉");
    let mut cita = Block::new(BlockKind::Quote, "");
    // Un inline vacío es válido al cargar un documento JSON.
    cita.content = vec![Inline::text(""), Inline::Code { code: "".into() }];
    cita.children.push(hijo.clone());
    let hoja_vacia = Block::new(BlockKind::Paragraph, "");
    let mut padre_con_espacio = Block::new(BlockKind::BulletItem, " ");
    padre_con_espacio.children.push(hoja_vacia.clone());
    let doc = Document {
        blocks: vec![cita, padre_con_espacio.clone()],
        ..Document::new()
    };
    let entrada = serde_json::to_string(&doc).unwrap();
    let archivo = escribir(&entrada, "json");
    let valor = tramos(&archivo.0, true);
    let region = &valor["regiones"][0];
    assert_eq!(region["texto"], "Niño 🦉\n \n");
    let lineas = region["lineas"].as_array().unwrap();
    assert_eq!(lineas.len(), 3);
    for (l, (id, nivel)) in
        lineas
            .iter()
            .zip([(hijo.id, 1), (padre_con_espacio.id, 0), (hoja_vacia.id, 1)])
    {
        assert_eq!(l["bloque"], serde_json::to_value(id).unwrap());
        assert_eq!(l["profundidad"], nivel);
    }
    assert_eq!(std::fs::read(&archivo.0).unwrap(), entrada.as_bytes());
}
