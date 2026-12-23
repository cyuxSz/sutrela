//! Espacio de trabajo: bóveda abierta, pestañas y sus comandos.

use serde::{Deserialize, Serialize};
use sutrela_store::{SaveOutcome, Vault};

use crate::command::anyhow_like::{CommandError, Result};
use crate::{AppCtx, Command, CommandRegistry};

/// Un documento abierto en una pestaña.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tab {
    /// Ruta relativa en la bóveda.
    pub path: String,
    /// Texto actual (Markdown).
    pub text: String,
    /// Texto guardado por última vez, para saber si hay cambios.
    #[serde(skip)]
    pub saved: String,
}

impl Tab {
    /// Si tiene cambios sin guardar.
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }

    /// Título visible: nombre del archivo sin `.md`.
    pub fn title(&self) -> String {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        name.strip_suffix(".md").unwrap_or(name).to_string()
    }
}

/// Estado del espacio de trabajo.
#[derive(Debug, Default)]
pub struct Workspace {
    /// Bóveda abierta.
    pub vault: Option<Vault>,
    /// Pestañas abiertas.
    pub tabs: Vec<Tab>,
    /// Pestaña activa.
    pub active: Option<usize>,
}

impl Workspace {
    fn vault(&self) -> Result<&Vault> {
        self.vault
            .as_ref()
            .ok_or_else(|| CommandError::Failed("no hay ninguna bóveda abierta".into()))
    }

    /// Pestaña activa.
    pub fn active_tab(&self) -> Option<&Tab> {
        self.active.and_then(|i| self.tabs.get(i))
    }

    fn active_index(&self) -> Result<usize> {
        self.active
            .filter(|&i| i < self.tabs.len())
            .ok_or_else(|| CommandError::Failed("no hay ningún documento abierto".into()))
    }
}

fn io(e: sutrela_store::StoreError) -> CommandError {
    CommandError::Failed(e.to_string())
}

/// Sin argumentos.
#[derive(Debug, Default, Deserialize)]
pub struct NoArgs {}

/// Argumento de ruta.
#[derive(Debug, Deserialize)]
pub struct PathArg {
    pub path: String,
}

/// Argumento de índice opcional (por defecto, la pestaña activa).
#[derive(Debug, Default, Deserialize)]
pub struct IndexArg {
    #[serde(default)]
    pub index: Option<usize>,
}

/// Argumento de texto.
#[derive(Debug, Deserialize)]
pub struct TextArg {
    pub text: String,
}

/// Resumen de una bóveda abierta.
#[derive(Debug, Serialize)]
pub struct VaultInfo {
    pub name: String,
    pub files: usize,
}

/// `vault.open`: abre una carpeta como bóveda si no hay cambios pendientes.
pub struct VaultOpen;
impl Command for VaultOpen {
    const ID: &'static str = "vault.open";
    const TITLE: &'static str = "Abrir bóveda";
    const DESCRIPTION: &'static str =
        "Abre una carpeta como bóveda cuando no quedan cambios sin guardar.";
    type Args = PathArg;
    type Out = VaultInfo;
    fn run(ctx: &mut AppCtx, a: PathArg) -> Result<VaultInfo> {
        if let Some(tab) = ctx.workspace.tabs.iter().find(|tab| tab.dirty()) {
            return Err(CommandError::Failed(format!(
                "Guarda «{}» antes de cambiar de bóveda.",
                tab.path
            )));
        }
        let vault = Vault::open(&a.path).map_err(io)?;
        let info = VaultInfo {
            name: vault.name(),
            files: vault.files().len(),
        };
        ctx.workspace = Workspace {
            vault: Some(vault),
            ..Workspace::default()
        };
        Ok(info)
    }
}

/// `vault.files`: lista los documentos de la bóveda.
pub struct VaultFiles;
impl Command for VaultFiles {
    const ID: &'static str = "vault.files";
    const TITLE: &'static str = "Listar documentos";
    const DESCRIPTION: &'static str = "Lista las rutas de todos los documentos de la bóveda.";
    type Args = NoArgs;
    type Out = Vec<String>;
    fn run(ctx: &mut AppCtx, _: NoArgs) -> Result<Vec<String>> {
        Ok(ctx.workspace.vault()?.files())
    }
}

/// `doc.open`: abre un documento en una pestaña (o activa la que ya lo tiene).
pub struct DocOpen;
impl Command for DocOpen {
    const ID: &'static str = "doc.open";
    const TITLE: &'static str = "Abrir documento";
    const DESCRIPTION: &'static str = "Abre un documento de la bóveda en una pestaña y la activa.";
    type Args = PathArg;
    type Out = usize;
    fn run(ctx: &mut AppCtx, a: PathArg) -> Result<usize> {
        let ws = &mut ctx.workspace;
        if let Some(i) = ws.tabs.iter().position(|t| t.path == a.path) {
            ws.active = Some(i);
            return Ok(i);
        }
        let text = ws.vault()?.read(&a.path).map_err(io)?;
        ws.tabs.push(Tab {
            path: a.path,
            saved: text.clone(),
            text,
        });
        let i = ws.tabs.len() - 1;
        ws.active = Some(i);
        Ok(i)
    }
}

/// `doc.set_text`: reemplaza el texto del documento activo (lo usa el editor).
pub struct DocSetText;
impl Command for DocSetText {
    const ID: &'static str = "doc.set_text";
    const TITLE: &'static str = "Reemplazar texto";
    const DESCRIPTION: &'static str = "Reemplaza el texto Markdown del documento activo.";
    type Args = TextArg;
    type Out = bool;
    fn run(ctx: &mut AppCtx, a: TextArg) -> Result<bool> {
        let ws = &mut ctx.workspace;
        let i = ws.active_index()?;
        ws.tabs[i].text = a.text;
        Ok(ws.tabs[i].dirty())
    }
}

/// `doc.save`: guarda el documento activo si tiene cambios.
pub struct DocSave;
impl Command for DocSave {
    const ID: &'static str = "doc.save";
    const TITLE: &'static str = "Guardar";
    const DESCRIPTION: &'static str = "Guarda el documento activo en la bóveda.";
    type Args = NoArgs;
    type Out = bool;
    fn run(ctx: &mut AppCtx, _: NoArgs) -> Result<bool> {
        let ws = &mut ctx.workspace;
        let i = ws.active_index()?;
        if !ws.tabs[i].dirty() {
            return Ok(false);
        }
        let tab = &ws.tabs[i];
        let resultado = ws
            .vault()?
            .write_if_unchanged(&tab.path, &tab.saved, &tab.text)
            .map_err(io)?;
        let motivo = match resultado {
            SaveOutcome::Saved => {
                ws.tabs[i].saved = ws.tabs[i].text.clone();
                return Ok(true);
            }
            SaveOutcome::Changed => "cambió fuera de Sutrela",
            SaveOutcome::Deleted => "ya no existe en disco",
        };
        Err(CommandError::Failed(format!(
            "No se guardó «{}»: {motivo}. Tu borrador sigue abierto; puedes copiar el texto.",
            tab.path
        )))
    }
}

/// `tab.activate`: activa una pestaña por índice.
pub struct TabActivate;
impl Command for TabActivate {
    const ID: &'static str = "tab.activate";
    const TITLE: &'static str = "Ir a pestaña";
    const DESCRIPTION: &'static str = "Activa la pestaña con el índice dado.";
    type Args = IndexArg;
    type Out = usize;
    fn run(ctx: &mut AppCtx, a: IndexArg) -> Result<usize> {
        let ws = &mut ctx.workspace;
        let i = a.index.unwrap_or(ws.active_index()?);
        if i >= ws.tabs.len() {
            return Err(CommandError::Failed(format!("no existe la pestaña {i}")));
        }
        ws.active = Some(i);
        Ok(i)
    }
}

/// `tab.close`: cierra una pestaña (por defecto, la activa) si no tiene cambios pendientes.
pub struct TabClose;
impl Command for TabClose {
    const ID: &'static str = "tab.close";
    const TITLE: &'static str = "Cerrar pestaña";
    const DESCRIPTION: &'static str =
        "Cierra la pestaña activa o la indicada si no tiene cambios sin guardar.";
    type Args = IndexArg;
    type Out = Option<usize>;
    fn run(ctx: &mut AppCtx, a: IndexArg) -> Result<Option<usize>> {
        let ws = &mut ctx.workspace;
        let i = a.index.unwrap_or(ws.active_index()?);
        if i >= ws.tabs.len() {
            return Err(CommandError::Failed(format!("no existe la pestaña {i}")));
        }
        if ws.tabs[i].dirty() {
            return Err(CommandError::Failed(format!(
                "Guarda «{}» antes de cerrar su pestaña.",
                ws.tabs[i].path
            )));
        }
        ws.tabs.remove(i);
        ws.active = match ws.active {
            _ if ws.tabs.is_empty() => None,
            Some(a) if a > i => Some(a - 1),
            Some(a) => Some(a.min(ws.tabs.len() - 1)),
            None => None,
        };
        Ok(ws.active)
    }
}

/// `tab.next`: activa la pestaña siguiente (circular).
pub struct TabNext;
impl Command for TabNext {
    const ID: &'static str = "tab.next";
    const TITLE: &'static str = "Pestaña siguiente";
    const DESCRIPTION: &'static str = "Activa la pestaña siguiente.";
    type Args = NoArgs;
    type Out = usize;
    fn run(ctx: &mut AppCtx, _: NoArgs) -> Result<usize> {
        let ws = &mut ctx.workspace;
        let i = (ws.active_index()? + 1) % ws.tabs.len();
        ws.active = Some(i);
        Ok(i)
    }
}

/// Registra los comandos del espacio de trabajo.
pub fn register(reg: &mut CommandRegistry) {
    reg.register::<VaultOpen>();
    reg.register::<VaultFiles>();
    reg.register::<DocOpen>();
    reg.register::<DocSetText>();
    reg.register::<DocSave>();
    reg.register::<TabActivate>();
    reg.register::<TabClose>();
    reg.register::<TabNext>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn vault_temporal() -> std::path::PathBuf {
        use std::time::{SystemTime, UNIX_EPOCH};
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sutrela-ws-{n}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("notas")).unwrap();
        std::fs::write(dir.join("a.md"), "# A\n").unwrap();
        std::fs::write(dir.join("notas/b.md"), "B\n").unwrap();
        dir
    }

    #[test]
    fn flujo_abrir_editar_guardar_cerrar() {
        let dir = vault_temporal();
        let reg = crate::registry();
        let mut ctx = AppCtx::default();
        let run = |ctx: &mut AppCtx, id: &str, a: serde_json::Value| reg.run(ctx, id, a).unwrap();

        let info = run(
            &mut ctx,
            "vault.open",
            json!({"path": dir.to_string_lossy()}),
        );
        assert_eq!(info["files"], 2);
        assert_eq!(run(&mut ctx, "doc.open", json!({"path": "a.md"})), 0);
        assert_eq!(run(&mut ctx, "doc.open", json!({"path": "notas/b.md"})), 1);
        assert_eq!(
            run(&mut ctx, "doc.open", json!({"path": "a.md"})),
            0,
            "reutiliza la pestaña"
        );
        assert_eq!(
            run(&mut ctx, "doc.set_text", json!({"text": "# A\n\nnuevo\n"})),
            true
        );
        assert_eq!(run(&mut ctx, "doc.save", json!({})), true);
        assert_eq!(
            run(&mut ctx, "doc.save", json!({})),
            false,
            "sin cambios no escribe"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("a.md")).unwrap(),
            "# A\n\nnuevo\n"
        );
        assert_eq!(run(&mut ctx, "tab.next", json!({})), 1);
        assert_eq!(run(&mut ctx, "tab.close", json!({})), 0);
        assert_eq!(
            run(&mut ctx, "tab.close", json!({})),
            serde_json::Value::Null
        );
        assert!(reg.run(&mut ctx, "doc.save", json!({})).is_err());
        assert!(
            reg.run(&mut ctx, "doc.open", json!({"path": "../x.md"}))
                .is_err()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cambiar_boveda_y_cerrar_no_descartan_texto_sin_guardar() {
        let dir = vault_temporal();
        let siguiente = vault_temporal();
        let reg = crate::registry();
        let mut ctx = AppCtx::default();
        let abrir = |dir: &std::path::Path| json!({"path": dir.to_string_lossy()});

        reg.run(&mut ctx, "vault.open", abrir(&dir)).unwrap();
        reg.run(&mut ctx, "doc.open", json!({"path": "a.md"}))
            .unwrap();
        reg.run(&mut ctx, "doc.set_text", json!({"text": "borrador\n"}))
            .unwrap();
        assert!(reg.run(&mut ctx, "tab.close", json!({})).is_err());
        reg.run(&mut ctx, "doc.open", json!({"path": "notas/b.md"}))
            .unwrap();
        assert!(reg.run(&mut ctx, "tab.close", json!({"index": 0})).is_err());
        assert!(reg.run(&mut ctx, "vault.open", abrir(&siguiente)).is_err());
        assert_eq!(ctx.workspace.tabs.len(), 2);
        assert_eq!(ctx.workspace.active_tab().unwrap().path, "notas/b.md");
        assert_eq!(ctx.workspace.tabs[0].text, "borrador\n");
        assert!(ctx.workspace.tabs[0].dirty());
        assert_eq!(std::fs::read_to_string(dir.join("a.md")).unwrap(), "# A\n");
        assert_eq!(
            std::fs::read_to_string(siguiente.join("a.md")).unwrap(),
            "# A\n"
        );

        reg.run(&mut ctx, "tab.activate", json!({"index": 0}))
            .unwrap();
        assert_eq!(reg.run(&mut ctx, "doc.save", json!({})).unwrap(), true);
        reg.run(&mut ctx, "tab.close", json!({})).unwrap();
        reg.run(&mut ctx, "vault.open", abrir(&siguiente)).unwrap();
        assert!(ctx.workspace.tabs.is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.join("a.md")).unwrap(),
            "borrador\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(siguiente).unwrap();
    }

    #[test]
    fn titulo_de_pestana() {
        let t = Tab {
            path: "notas/clase 1.md".into(),
            text: String::new(),
            saved: String::new(),
        };
        assert_eq!(t.title(), "clase 1");
    }
}
