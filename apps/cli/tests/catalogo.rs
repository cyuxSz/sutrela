use std::process::Command;

fn sutrela(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sutrela"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn commands_muestra_el_catalogo_de_la_app() {
    let registro = sutrela_app::registry();
    let esperado: Vec<_> = registro
        .list()
        .map(|cmd| format!("{}\t{}", cmd.id, cmd.title))
        .collect();
    assert!(esperado.iter().any(|linea| linea.starts_with("doc.open\t")));
    assert!(esperado.iter().any(|linea| linea.starts_with("doc.save\t")));
    assert_eq!(sutrela(&["commands"]).lines().collect::<Vec<_>>(), esperado);
}

#[test]
fn bench_anuncia_tiempos_y_tamano_no_memoria() {
    let ayuda = sutrela(&["bench", "--help"]);
    assert!(ayuda.contains("tiempos") && ayuda.contains("Markdown"));
    assert!(!ayuda.contains("memoria"));
    let salida: serde_json::Value =
        serde_json::from_str(&sutrela(&["bench", "--blocks", "2"])).unwrap();
    for metrica in ["construir_ms", "generar_md_ms", "leer_md_ms", "md_kb"] {
        assert!(salida[metrica].is_number(), "{metrica} debe ser numérica");
    }
    assert_eq!(salida["releidos"], 2);
}
