//! `sutrela`: la CLI del núcleo. Cada función del núcleo se expone aquí para que otros programas
//! y las pruebas verifiquen de extremo a extremo sin interfaz.

use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};
use sutrela_model::format::{Exporter, NoAssets};

#[derive(Parser)]
#[command(name = "sutrela", version, about = "Sutrela: núcleo desde la terminal")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Información del build y del contrato.
    Info,
    /// Lista los comandos registrados (los mismos de la paleta y de la IA).
    Commands,
    /// Comprueba que cada `.md` (archivo o carpeta) se lee y se guarda sin perder un solo byte.
    Check { path: PathBuf },
    /// Muestra el documento por bloques de un `.md` como JSON.
    Blocks { file: PathBuf },
    /// Proyecta la prosa continua y sus IDs de bloque sin modificar el archivo.
    Tramos {
        file: PathBuf,
        /// Lee el documento de intercambio JSON en vez de regenerar IDs desde Markdown.
        #[arg(long)]
        documento_json: bool,
    },
    /// Previsualiza en stdout un cambio de párrafo plano; nunca sobrescribe el archivo.
    EditarTramo {
        file: PathBuf,
        /// Índice del tramo de texto, desde cero.
        #[arg(long, default_value_t = 0)]
        tramo: usize,
        /// Índice del trozo dentro del tramo, desde cero.
        #[arg(long, default_value_t = 0)]
        trozo: usize,
        /// Índice de la línea proyectada dentro del trozo, desde cero.
        #[arg(long)]
        linea: usize,
        /// Texto completo que el editor leyó antes del cambio.
        #[arg(long)]
        esperado: String,
        #[arg(long)]
        nuevo: String,
    },
    /// Exporta un `.md` a otro formato.
    Export {
        file: PathBuf,
        /// Formato de destino: md-github.
        #[arg(long)]
        to: String,
        /// Carpeta de salida.
        #[arg(short, long, default_value = "salida")]
        out: PathBuf,
    },
    /// Mide memoria y tiempos del núcleo con un documento sintético.
    Bench {
        /// Número de bloques.
        #[arg(long, default_value_t = 10_000)]
        blocks: usize,
    },
}

fn md_files(path: &Path, out: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    for e in std::fs::read_dir(path).with_context(|| format!("leyendo {}", path.display()))? {
        let p = e?.path();
        let oculto = p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'));
        if oculto {
            continue;
        }
        if p.is_dir() {
            md_files(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(p);
        }
    }
    Ok(())
}

fn exporter(id: &str) -> anyhow::Result<Box<dyn Exporter>> {
    match id {
        "md-github" => Ok(Box::new(fmt_md_gh::MdGithub)),
        _ => bail!("formato desconocido: {id} (disponibles: md-github)"),
    }
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().cmd {
        Cmd::Info => {
            println!("sutrela {}", env!("CARGO_PKG_VERSION"));
            println!("contrato v{}", sutrela_model::CONTRACT_VERSION);
        }
        Cmd::Commands => {
            let reg = sutrela_app::CommandRegistry::new();
            for c in reg.list() {
                println!("{}\t{}", c.id, c.title);
            }
        }
        Cmd::Check { path } => {
            let mut files = Vec::new();
            md_files(&path, &mut files)?;
            let mut malos = 0;
            for f in &files {
                let src = std::fs::read_to_string(f)
                    .with_context(|| format!("leyendo {}", f.display()))?;
                let p = sutrela_md::parse(&src);
                let escrito = p.write(&p.doc);
                if escrito != src {
                    malos += 1;
                    let i = escrito
                        .bytes()
                        .zip(src.bytes())
                        .take_while(|(a, b)| a == b)
                        .count();
                    let ctx = |t: &str| {
                        t.get(i.saturating_sub(40)..(i + 40).min(t.len()))
                            .unwrap_or("")
                            .to_string()
                    };
                    println!(
                        "CAMBIA  {} (byte {i})
  original: {:?}
  escrito:  {:?}",
                        f.display(),
                        ctx(&src),
                        ctx(&escrito)
                    );
                }
            }
            println!(
                "{} archivos, {} sin pérdidas, {} con cambios",
                files.len(),
                files.len() - malos,
                malos
            );
            if malos > 0 {
                bail!("{malos} archivos no conservan sus bytes");
            }
        }
        Cmd::Blocks { file } => {
            let src = std::fs::read_to_string(&file)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&sutrela_md::parse(&src).doc)?
            );
        }
        Cmd::Tramos {
            file,
            documento_json,
        } => {
            let src = std::fs::read_to_string(&file)
                .with_context(|| format!("leyendo {}", file.display()))?;
            let doc = if documento_json {
                serde_json::from_str(&src).context("documento JSON inválido")?
            } else {
                sutrela_md::parse(&src).doc
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&sutrela_app::tramos::proyectar(&doc))?
            );
        }
        Cmd::EditarTramo {
            file,
            tramo,
            trozo,
            linea,
            esperado,
            nuevo,
        } => {
            use std::io::Write;
            use sutrela_app::tramos::{Region, proyectar};
            let mut p = sutrela_md::parse(&std::fs::read_to_string(&file)?);
            // Los IDs pertenecen a esta lectura. No usar offsets de la proyección en el archivo.
            let mapa = proyectar(&p.doc);
            let id = mapa
                .regiones
                .iter()
                .find_map(|r| match r {
                    Region::Texto {
                        tramo: t,
                        trozo: k,
                        lineas,
                        ..
                    } if (*t, *k) == (tramo, trozo) => lineas.get(linea).map(|l| l.bloque),
                    _ => None,
                })
                .context("no existe la línea de prosa solicitada")?;
            let salida = p
                .editar_parrafo(id, &esperado, &nuevo)
                .map_err(anyhow::Error::msg)?;
            std::io::stdout().lock().write_all(salida.as_bytes())?;
        }
        Cmd::Export { file, to, out } => {
            let src = std::fs::read_to_string(&file)?;
            let doc = sutrela_md::parse(&src).doc;
            let name = file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("documento");
            let bundle = exporter(&to)?.export(&doc, name, &NoAssets)?;
            std::fs::create_dir_all(&out)?;
            for (rel, bytes) in &bundle.files {
                let dest = out.join(rel);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&dest, bytes)?;
                println!("{}", dest.display());
            }
        }
        Cmd::Bench { blocks } => {
            let t = std::time::Instant::now();
            let mut doc = sutrela_model::Document::new();
            for i in 0..blocks {
                doc.blocks.push(sutrela_model::Block::new(
                    sutrela_model::BlockKind::Paragraph,
                    format!("Párrafo {i}: texto de relleno para medir el modelo."),
                ));
            }
            let construir = t.elapsed().as_secs_f64() * 1000.0;
            let t = std::time::Instant::now();
            let md = sutrela_md::to_markdown(&doc);
            let generar = t.elapsed().as_secs_f64() * 1000.0;
            let t = std::time::Instant::now();
            let p = sutrela_md::parse(&md);
            let leer = t.elapsed().as_secs_f64() * 1000.0;
            println!(
                "{{\"bloques\": {blocks}, \"construir_ms\": {construir:.2}, \"generar_md_ms\": {generar:.2}, \"leer_md_ms\": {leer:.2}, \"md_kb\": {}, \"releidos\": {}}}",
                md.len() / 1024,
                p.doc.blocks.len()
            );
        }
    }
    Ok(())
}
