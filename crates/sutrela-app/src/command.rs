//! Comandos ejecutables y su registro.

use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use sutrela_model::Document;
use sutrela_model::command::CommandInfo;

/// Contexto que reciben los comandos. Crecerá con la bóveda, la selección y los módulos.
#[derive(Debug, Default)]
pub struct AppCtx {
    /// Documento activo (provisional hasta que exista `sutrela-core`).
    pub document: Document,
    /// Bóveda y pestañas.
    pub workspace: crate::Workspace,
}

/// Resultado serializado de un comando.
pub type Outcome = serde_json::Value;

/// Un comando tipado. Se registra en un [`CommandRegistry`] y se invoca con JSON.
pub trait Command: 'static {
    /// Id estable con espacio de nombres (`block.insert`).
    const ID: &'static str;
    /// Título para la paleta.
    const TITLE: &'static str;
    /// Descripción breve (también la ve la IA).
    const DESCRIPTION: &'static str;
    type Args: DeserializeOwned;
    type Out: Serialize;
    fn run(ctx: &mut AppCtx, args: Self::Args) -> anyhow_like::Result<Self::Out>;
}

/// Errores de ejecución de comandos.
pub mod anyhow_like {
    /// Resultado de un comando.
    pub type Result<T> = std::result::Result<T, CommandError>;

    /// Error al ejecutar un comando.
    #[derive(Debug, thiserror::Error)]
    pub enum CommandError {
        #[error("comando desconocido: {0}")]
        Unknown(String),
        #[error("argumentos no válidos para {id}: {source}")]
        Args {
            id: String,
            source: serde_json::Error,
        },
        #[error("{0}")]
        Failed(String),
    }
}

use anyhow_like::CommandError;

type Runner = Box<dyn Fn(&mut AppCtx, serde_json::Value) -> Result<Outcome, CommandError>>;

/// Registro de comandos: la fuente única para paleta, atajos, IA, CLI y pruebas.
#[derive(Default)]
pub struct CommandRegistry {
    info: BTreeMap<&'static str, CommandInfo>,
    runners: BTreeMap<&'static str, Runner>,
}

impl CommandRegistry {
    /// Registro vacío.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra un comando.
    pub fn register<C: Command>(&mut self) {
        self.info.insert(
            C::ID,
            CommandInfo {
                id: C::ID.into(),
                title: C::TITLE.into(),
                description: C::DESCRIPTION.into(),
                args_schema: serde_json::Value::Null,
            },
        );
        self.runners.insert(
            C::ID,
            Box::new(|ctx, args| {
                let args = serde_json::from_value::<C::Args>(args).map_err(|source| {
                    CommandError::Args {
                        id: C::ID.into(),
                        source,
                    }
                })?;
                let out = C::run(ctx, args)?;
                serde_json::to_value(out).map_err(|e| CommandError::Failed(e.to_string()))
            }),
        );
    }

    /// Ejecuta un comando por id con argumentos JSON.
    pub fn run(
        &self,
        ctx: &mut AppCtx,
        id: &str,
        args: serde_json::Value,
    ) -> Result<Outcome, CommandError> {
        let r = self
            .runners
            .get(id)
            .ok_or_else(|| CommandError::Unknown(id.into()))?;
        r(ctx, args)
    }

    /// Descripción de todos los comandos (para la paleta, la IA y `sutrela commands`).
    pub fn list(&self) -> impl Iterator<Item = &CommandInfo> {
        self.info.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use sutrela_model::{Block, BlockKind};

    struct InsertParagraph;
    #[derive(Deserialize)]
    struct Args {
        text: String,
    }
    impl Command for InsertParagraph {
        const ID: &'static str = "block.insert_paragraph";
        const TITLE: &'static str = "Insertar párrafo";
        const DESCRIPTION: &'static str = "Añade un párrafo al final del documento.";
        type Args = Args;
        type Out = usize;
        fn run(ctx: &mut AppCtx, a: Args) -> anyhow_like::Result<usize> {
            ctx.document
                .blocks
                .push(Block::new(BlockKind::Paragraph, a.text));
            Ok(ctx.document.blocks.len())
        }
    }

    #[test]
    fn registrar_y_ejecutar_por_json() {
        let mut reg = CommandRegistry::new();
        reg.register::<InsertParagraph>();
        let mut ctx = AppCtx::default();
        let out = reg
            .run(
                &mut ctx,
                "block.insert_paragraph",
                serde_json::json!({"text": "hola"}),
            )
            .unwrap();
        assert_eq!(out, serde_json::json!(1));
        assert_eq!(ctx.document.blocks[0].plain_text(), "hola");
        assert_eq!(reg.list().count(), 1);
    }

    #[test]
    fn errores_claros() {
        let mut reg = CommandRegistry::new();
        reg.register::<InsertParagraph>();
        let mut ctx = AppCtx::default();
        assert!(matches!(
            reg.run(&mut ctx, "nada", serde_json::json!({})),
            Err(CommandError::Unknown(_))
        ));
        assert!(matches!(
            reg.run(
                &mut ctx,
                "block.insert_paragraph",
                serde_json::json!({"x": 1})
            ),
            Err(CommandError::Args { .. })
        ));
    }
}
