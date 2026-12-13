//! `cargo xtask <tarea>`
//!
//! - `arch`: comprueba las reglas de dependencia entre capas (ver `arquitectura.md`).
//! - `ci`: fmt + clippy + pruebas + arch, como en CI.

use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

/// Crates que NO pueden depender (ni directa ni transitivamente) de gpui.
fn es_sin_interfaz(nombre: &str) -> bool {
    nombre.starts_with("sutrela-") && nombre != "sutrela-desktop" && nombre != "sutrela-gallery"
        || nombre.starts_with("fmt-")
}

fn arch() -> Result<()> {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--all-features"])
        .output()
        .context("cargo metadata")?;
    if !out.status.success() {
        bail!(
            "cargo metadata falló: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let pkgs = meta["packages"].as_array().context("packages")?;
    let id_nombre: BTreeMap<&str, &str> = pkgs
        .iter()
        .map(|p| (p["id"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();
    let nodos = meta["resolve"]["nodes"].as_array().context("resolve")?;
    let deps: BTreeMap<&str, Vec<&str>> = nodos
        .iter()
        .map(|n| {
            let id = n["id"].as_str().unwrap();
            let ds = n["deps"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d["pkg"].as_str().unwrap())
                .collect();
            (id, ds)
        })
        .collect();
    let miembros: Vec<&str> = meta["workspace_members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap())
        .collect();

    let mut errores = Vec::new();
    for m in &miembros {
        let nombre = id_nombre[m];
        // Regla 1: el contrato no depende de ningún crate del proyecto.
        // Regla 2: núcleo y formatos nunca alcanzan gpui.
        let mut vistos = BTreeSet::new();
        let mut pila = vec![*m];
        while let Some(id) = pila.pop() {
            if !vistos.insert(id) {
                continue;
            }
            let dn = id_nombre[id];
            if id != *m {
                if nombre == "sutrela-model" && miembros.contains(&id) {
                    errores.push(format!(
                        "sutrela-model depende de {dn}: el contrato no puede depender del proyecto"
                    ));
                }
                if es_sin_interfaz(nombre) && (dn.starts_with("gpui") || dn.starts_with("ui-")) {
                    errores.push(format!(
                        "{nombre} alcanza {dn}: el núcleo no puede depender de la interfaz"
                    ));
                    continue;
                }
            }
            pila.extend(deps.get(id).into_iter().flatten());
        }
    }
    if errores.is_empty() {
        println!("arch: OK ({} crates del workspace)", miembros.len());
        Ok(())
    } else {
        errores.sort();
        errores.dedup();
        for e in &errores {
            eprintln!("arch: {e}");
        }
        bail!("{} violaciones de arquitectura", errores.len())
    }
}

fn run(args: &[&str]) -> Result<()> {
    println!("$ cargo {}", args.join(" "));
    let st = Command::new(env!("CARGO")).args(args).status()?;
    if !st.success() {
        bail!("falló: cargo {}", args.join(" "));
    }
    Ok(())
}

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("arch") => arch(),
        Some("ci") => {
            run(&["fmt", "--all", "--check"])?;
            run(&["clippy", "--all-targets", "--", "-D", "warnings"])?;
            run(&["test"])?;
            arch()
        }
        _ => {
            eprintln!("uso: cargo xtask <arch|ci>");
            std::process::exit(2)
        }
    }
}
