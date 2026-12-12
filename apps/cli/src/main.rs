//! `tessera`: la CLI del núcleo. Cada función del núcleo se expone aquí para que los agentes
//! y las pruebas verifiquen de extremo a extremo sin interfaz.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "tessera", version, about = "Tessera: núcleo desde la terminal")]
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
    /// Valida una bóveda o un archivo (L3: ida y vuelta de Markdown).
    Check { path: PathBuf },
    /// Mide memoria y tiempos del núcleo con un documento sintético.
    Bench {
        /// Número de bloques.
        #[arg(long, default_value_t = 10_000)]
        blocks: usize,
    },
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().cmd {
        Cmd::Info => {
            println!("tessera {}", env!("CARGO_PKG_VERSION"));
            println!("contrato v{}", tessera_model::CONTRACT_VERSION);
        }
        Cmd::Commands => {
            let reg = tessera_app::CommandRegistry::new();
            for c in reg.list() {
                println!("{}\t{}", c.id, c.title);
            }
        }
        Cmd::Check { path } => {
            anyhow::ensure!(path.exists(), "no existe: {}", path.display());
            println!(
                "check: pendiente (lote L3). Ruta válida: {}",
                path.display()
            );
        }
        Cmd::Bench { blocks } => {
            let t = std::time::Instant::now();
            let mut doc = tessera_model::Document::new();
            for i in 0..blocks {
                doc.blocks.push(tessera_model::Block::new(
                    tessera_model::BlockKind::Paragraph,
                    format!("Párrafo {i}: texto de relleno para medir el modelo."),
                ));
            }
            let json = serde_json::to_vec(&doc)?;
            println!(
                "{{\"bloques\": {blocks}, \"construir_ms\": {:.2}, \"json_kb\": {}}}",
                t.elapsed().as_secs_f64() * 1000.0,
                json.len() / 1024
            );
        }
    }
    Ok(())
}
