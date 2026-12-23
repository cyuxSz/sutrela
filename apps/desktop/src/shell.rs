//! Shell de escritorio: árbol de la bóveda, pestañas, editor provisional y paleta.
//!
//! Toda acción pasa por el registro de comandos de `sutrela-app` («todo es un comando»); la
//! interfaz solo traduce clics y teclas en comandos y refleja el estado resultante.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use serde_json::{Value, json};
use sutrela_app::{AppCtx, CommandRegistry};
use sutrela_store::Entry;
use ui_kit::gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    command::{Command as Palette, CommandItem, CommandState},
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    list::ListItem,
    resizable::{h_resizable, resizable_panel},
    tab::{Tab, TabBar},
    tree::{TreeItem, TreeState, tree},
    v_flex,
};
use ui_kit::gpui_kit::prelude::FluentBuilder as _;
use ui_kit::gpui_kit::*;

actions!(
    sutrela,
    [OpenPalette, QuickOpen, Save, CloseTab, NextTab, OpenVault]
);

const CONTEXT: &str = "SutrelaShell";

/// Atajos globales del shell.
pub fn init(cx: &mut App) {
    let mac = cx.platform_info().is_mac();
    let k = |m: &'static str, o: &'static str| if mac { m } else { o };
    cx.bind_keys([
        KeyBinding::new(k("cmd-shift-p", "ctrl-shift-p"), OpenPalette, Some(CONTEXT)),
        KeyBinding::new(k("cmd-p", "ctrl-p"), QuickOpen, Some(CONTEXT)),
        KeyBinding::new(k("cmd-s", "ctrl-s"), Save, Some(CONTEXT)),
        KeyBinding::new(k("cmd-w", "ctrl-w"), CloseTab, Some(CONTEXT)),
        KeyBinding::new("ctrl-tab", NextTab, Some(CONTEXT)),
        KeyBinding::new(k("cmd-o", "ctrl-o"), OpenVault, Some(CONTEXT)),
    ]);
}

/// Lo que hace una entrada de la paleta al confirmarse.
#[derive(Clone)]
enum PaletteAction {
    /// Ejecuta un comando del registro sin argumentos.
    Run(String),
    /// Abre el selector de carpeta para `vault.open`.
    PickVault,
    /// Cambia la paleta a la lista de documentos.
    Files,
    /// Abre un documento.
    Open(String),
}

pub struct Shell {
    ctx: AppCtx,
    reg: CommandRegistry,
    tree: Entity<TreeState>,
    editor: Entity<TextareaState>,
    palette: Entity<CommandState>,
    palette_items: Vec<(SharedString, PaletteAction)>,
    /// Evita que `set_value` al cambiar de pestaña se tome como una edición.
    loading: bool,
    proyeccion: Option<SharedString>,
    status: SharedString,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

fn tree_items(entries: &[Entry]) -> Vec<TreeItem> {
    entries
        .iter()
        .map(|e| {
            let item = TreeItem::new(e.path.clone(), e.name.clone());
            if e.is_dir {
                item.children(tree_items(&e.children))
            } else {
                item
            }
        })
        .collect()
}

impl Shell {
    pub fn new(vault: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder("Abre un documento del árbol o con Ctrl+P")
        });
        let subs = vec![
            cx.subscribe_in(&editor, window, |this: &mut Self, input, ev, _, cx| {
                if matches!(ev, InputEvent::Change) && !this.loading {
                    let text = input.read(cx).value().to_string();
                    this.run("doc.set_text", json!({ "text": text }), cx);
                }
            }),
        ];
        let mut this = Self {
            ctx: AppCtx::default(),
            reg: sutrela_app::registry(),
            tree: cx.new(|cx| TreeState::new(cx)),
            editor,
            palette: cx.new(|cx| CommandState::new(window, cx)),
            palette_items: Vec::new(),
            loading: false,
            proyeccion: None,
            status: "Sin bóveda: Ctrl+O para abrir una carpeta".into(),
            focus: cx.focus_handle(),
            _subs: subs,
        };
        if let Some(path) = vault {
            this.open_vault(path, window, cx);
        }
        this
    }

    /// Ejecuta un comando y deja el error, si lo hay, en la barra de estado.
    fn run(&mut self, id: &str, args: Value, cx: &mut Context<Self>) -> Option<Value> {
        match self.reg.run(&mut self.ctx, id, args) {
            Ok(v) => Some(v),
            Err(e) => {
                self.status = e.to_string().into();
                cx.notify();
                None
            }
        }
    }

    fn open_vault(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_editor(cx);
        let t = Instant::now();
        let Some(info) = self.run("vault.open", json!({ "path": path }), cx) else {
            return;
        };
        let entries = self
            .ctx
            .workspace
            .vault
            .as_ref()
            .map(|v| v.scan())
            .unwrap_or_default();
        self.tree
            .update(cx, |s, cx| s.set_items(tree_items(&entries), cx));
        self.status = format!(
            "{} · {} documentos · {} ms",
            info["name"].as_str().unwrap_or(""),
            info["files"],
            t.elapsed().as_millis()
        )
        .into();
        self.show_active(window, cx);
    }

    fn open_doc(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_editor(cx);
        if self.run("doc.open", json!({ "path": path }), cx).is_some() {
            self.show_active(window, cx);
        }
    }

    /// Lleva al documento activo el texto del editor. Se llama antes de guardar o de cambiar de
    /// pestaña, para no depender del orden en que llegan los eventos de cambio.
    fn sync_editor(&mut self, cx: &mut Context<Self>) {
        if self.ctx.workspace.active_tab().is_none() {
            return;
        }
        let text = self.editor.read(cx).value().to_string();
        if self
            .ctx
            .workspace
            .active_tab()
            .is_some_and(|t| t.text != text)
        {
            self.run("doc.set_text", json!({ "text": text }), cx);
        }
    }

    /// Pasa el texto de la pestaña activa al editor.
    fn show_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self
            .ctx
            .workspace
            .active_tab()
            .map(|t| t.text.clone())
            .unwrap_or_default();
        self.loading = true;
        self.editor
            .update(cx, |s, cx| s.set_value(text, window, cx));
        self.loading = false;
        if self.proyeccion.is_some() {
            self.actualizar_proyeccion();
        }
        self.editor.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn actualizar_proyeccion(&mut self) {
        let Some(tab) = self.ctx.workspace.active_tab() else {
            self.proyeccion = None;
            return;
        };
        self.proyeccion = Some(crate::proyeccion::muestra(&tab.text).into());
    }

    fn proyectar_editor(&mut self, cx: &mut Context<Self>) {
        self.sync_editor(cx);
        self.actualizar_proyeccion();
        cx.notify();
    }

    fn save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        self.sync_editor(cx);
        if let Some(saved) = self.run("doc.save", json!({}), cx) {
            let name = self
                .ctx
                .workspace
                .active_tab()
                .map(|t| t.title())
                .unwrap_or_default();
            self.status = if saved == json!(true) {
                format!("Guardado: {name}")
            } else {
                format!("Sin cambios: {name}")
            }
            .into();
            cx.notify();
        }
    }

    fn close_tab(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_editor(cx);
        if self.run("tab.close", json!({}), cx).is_some() {
            self.show_active(window, cx);
        }
    }

    fn next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_editor(cx);
        if self.run("tab.next", json!({}), cx).is_some() {
            self.show_active(window, cx);
        }
    }

    fn pick_vault(&mut self, _: &OpenVault, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Abrir bóveda".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                _ = this.update_in(cx, |this, window, cx| this.open_vault(path, window, cx));
            }
        })
        .detach();
    }

    fn command_entries(&self) -> Vec<(SharedString, PaletteAction)> {
        let mut out = vec![
            ("Abrir bóveda…".into(), PaletteAction::PickVault),
            ("Abrir documento…".into(), PaletteAction::Files),
        ];
        for info in self.reg.list() {
            // Los comandos con argumentos tienen su propia entrada de interfaz (arriba).
            if matches!(
                info.id.as_str(),
                "vault.open" | "doc.open" | "doc.set_text" | "tab.activate"
            ) {
                continue;
            }
            out.push((
                format!("{}  ·  {}", info.title, info.id).into(),
                PaletteAction::Run(info.id.clone()),
            ));
        }
        out
    }

    fn file_entries(&self) -> Vec<(SharedString, PaletteAction)> {
        let files = self
            .ctx
            .workspace
            .vault
            .as_ref()
            .map(|v| v.files())
            .unwrap_or_default();
        files
            .into_iter()
            .map(|f| (f.clone().into(), PaletteAction::Open(f)))
            .collect()
    }

    fn open_palette(&mut self, _: &OpenPalette, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_items = self.command_entries();
        self.show_palette("Escribe un comando…", window, cx);
    }

    fn quick_open(&mut self, _: &QuickOpen, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_items = self.file_entries();
        self.show_palette("Buscar documento…", window, cx);
    }

    fn show_palette(
        &mut self,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette.update(cx, |s, cx| s.set_query("", window, cx));
        let state = self.palette.clone();
        let owner = cx.weak_entity();
        let focus_on_mount = Rc::new(Cell::new(true));
        window.open_dialog(cx, move |dialog, _, _| {
            let state = state.clone();
            let owner = owner.clone();
            let focus_on_mount = focus_on_mount.clone();
            dialog
                .close_button(false)
                .p_0()
                .content(move |content, window, cx| {
                    if focus_on_mount.replace(false) {
                        let state = state.clone();
                        window.defer(cx, move |window, cx| {
                            state.read(cx).focus_handle(cx).focus(window, cx);
                        });
                    }
                    let items = owner
                        .read_with(cx, |s, _| s.palette_items.clone())
                        .unwrap_or_default();
                    let confirm_owner = owner.clone();
                    content.child(
                        Palette::new(&state)
                            .large()
                            .bordered(false)
                            .rounded(cx.theme().radius_lg)
                            .max_h(px(420.))
                            .placeholder(placeholder)
                            .items(
                                items
                                    .into_iter()
                                    .map(|(label, _)| CommandItem::new().label(label)),
                            )
                            .on_confirm(move |ix, window, cx| {
                                window.close_dialog(cx);
                                _ = confirm_owner.update(cx, |this, cx| {
                                    this.on_palette_confirm(ix.row, window, cx);
                                });
                            }),
                    )
                })
        });
    }

    fn on_palette_confirm(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, action)) = self.palette_items.get(row).cloned() else {
            return;
        };
        match action {
            PaletteAction::PickVault => self.pick_vault(&OpenVault, window, cx),
            PaletteAction::Files => {
                let this = cx.weak_entity();
                window.defer(cx, move |window, cx| {
                    _ = this.update(cx, |this, cx| this.quick_open(&QuickOpen, window, cx));
                });
            }
            PaletteAction::Open(path) => self.open_doc(&path, window, cx),
            PaletteAction::Run(id) if id == "doc.save" => self.save(&Save, window, cx),
            PaletteAction::Run(id) => {
                self.sync_editor(cx);
                if let Some(out) = self.run(&id, json!({}), cx) {
                    self.status = format!("{id} → {out}").into();
                    self.show_active(window, cx);
                }
            }
        }
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ws = &self.ctx.workspace;
        TabBar::new("pestanas")
            .selected_index(ws.active.unwrap_or(0))
            .on_click(cx.listener(|this, ix: &usize, window, cx| {
                this.sync_editor(cx);
                if this
                    .run("tab.activate", json!({ "index": ix }), cx)
                    .is_some()
                {
                    this.show_active(window, cx);
                }
            }))
            .children(ws.tabs.iter().map(|t| {
                let label = if t.dirty() {
                    format!("● {}", t.title())
                } else {
                    t.title()
                };
                Tab::new().label(label)
            }))
    }

    fn render_proyeccion(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let etiqueta = if self.proyeccion.is_some() {
            "Actualizar proyección"
        } else {
            "Ver proyección"
        };
        let actualizar = Button::new("actualizar-proyeccion")
            .ghost()
            .xsmall()
            .label(etiqueta)
            .on_click(cx.listener(|this, _, _, cx| this.proyectar_editor(cx)));
        let mut controles = h_flex().gap_2().child(actualizar);
        if self.proyeccion.is_some() {
            controles = controles.child(
                Button::new("ocultar-proyeccion")
                    .ghost()
                    .xsmall()
                    .label("Ocultar")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.proyeccion = None;
                        cx.notify();
                    })),
            );
        }
        let mut panel = v_flex().px_4().pb_2().child(controles);
        if let Some(muestra) = self.proyeccion.clone() {
            panel = panel.child(
                div()
                    .id("proyeccion-documento")
                    .role(Role::Status)
                    .test_support()
                    .aria_label(muestra.clone())
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(muestra),
            );
        }
        panel
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let name = self.ctx.workspace.vault.as_ref().map(|v| v.name());
        v_flex()
            .size_full()
            .bg(cx.theme().sidebar)
            .child(
                h_flex()
                    .px_3()
                    .py_2()
                    .justify_between()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name.clone().unwrap_or_else(|| "Sutrela".into()))
                    .child(
                        Button::new("abrir-boveda")
                            .ghost()
                            .xsmall()
                            .icon(IconName::FolderOpen)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.pick_vault(&OpenVault, window, cx)
                            })),
                    ),
            )
            .child(
                tree(&self.tree, move |ix, entry, _selected, _window, cx| {
                    view.update(cx, |_, cx| {
                        let item = entry.item().clone();
                        let folder = entry.is_folder();
                        let icon = if !folder {
                            IconName::File
                        } else if entry.is_expanded() {
                            IconName::FolderOpen
                        } else {
                            IconName::Folder
                        };
                        let label = item.label.trim_end_matches(".md").to_string();
                        ListItem::new(ix)
                            .w_full()
                            .px_2()
                            .pl(px(14.) * entry.depth() + px(8.))
                            .child(h_flex().gap_2().text_sm().child(icon).child(label))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if !folder {
                                    this.open_doc(&item.id, window, cx);
                                }
                            }))
                    })
                })
                .flex_1()
                .p_1(),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_doc = self.ctx.workspace.active_tab().is_some();
        v_flex()
            .id("shell")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(Self::open_palette))
            .on_action(cx.listener(Self::quick_open))
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(Self::close_tab))
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::pick_vault))
            .child(
                h_resizable("cuerpo")
                    .child(
                        resizable_panel()
                            .size(px(260.))
                            .size_range(px(160.)..px(480.))
                            .child(self.render_sidebar(cx)),
                    )
                    .child(
                        resizable_panel().child(
                            v_flex()
                                .size_full()
                                .child(self.render_tabs(cx))
                                .child(div().flex_1().p_4().when(has_doc, |d| {
                                    d.child(div().id("editor").test_support().size_full().child(
                                        Textarea::new(&self.editor).h_full().bordered(false),
                                    ))
                                }))
                                .when(has_doc, |d| d.child(self.render_proyeccion(cx))),
                        ),
                    ),
            )
            .child(
                h_flex()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .id("estado")
                            .role(Role::Status)
                            .test_support()
                            .aria_label(self.status.clone())
                            .child(self.status.clone()),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Shell, init};
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, TestAppContext, px, size};
    use std::path::PathBuf;

    fn boveda() -> PathBuf {
        use std::time::{SystemTime, UNIX_EPOCH};
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sutrela-shell-{n}"));
        std::fs::create_dir_all(dir.join("clases")).unwrap();
        std::fs::write(
            dir.join("inicio.md"),
            "# Inicio
",
        )
        .unwrap();
        std::fs::write(
            dir.join("clases/fisica.md"),
            "Ondas
",
        )
        .unwrap();
        dir
    }

    #[gpui_kit::test]
    fn no_sobrescribe_una_edicion_externa_y_conserva_el_borrador(cx: &mut TestAppContext) {
        let dir = boveda();
        let archivo = dir.join("inicio.md");
        cx.update(|cx| {
            ui_kit::init(cx);
            init(cx);
        });
        let mut shell = None;
        let handle = cx.open_window(size(px(1000.), px(700.)), |window, cx| {
            let view = cx.new(|cx| Shell::new(Some(dir.clone()), window, cx));
            shell = Some(view.clone());
            Root::new(view, window, cx)
        });
        let shell = shell.unwrap();

        cx.update_window(handle.into(), |_, window, cx| {
            shell.update(cx, |s, cx| s.open_doc("inicio.md", window, cx));
            window.render_frame(cx);
            window.click("editor", cx);
            window.press("ctrl-end", cx);
            window.input("mi borrador", cx);
            let borrador = shell.read(cx).editor.read(cx).value().to_string();
            assert!(borrador.ends_with("mi borrador"));

            std::fs::write(&archivo, "Texto de otro editor").unwrap();
            window.press("ctrl-s", cx);
            assert_eq!(
                std::fs::read_to_string(&archivo).unwrap(),
                "Texto de otro editor"
            );
            let estado = window
                .find("estado")
                .label()
                .unwrap_or_default()
                .to_string();
            assert!(estado.contains("cambió fuera de Sutrela"), "{estado}");
            assert!(estado.contains("borrador sigue abierto"), "{estado}");

            // La ruta de la paleta debe proteger el borrador igual que el atajo.
            std::fs::remove_file(&archivo).unwrap();
            shell.update(cx, |s, cx| {
                s.palette_items = s.command_entries();
                let fila = s
                    .palette_items
                    .iter()
                    .position(|(_, accion)| {
                        matches!(accion, super::PaletteAction::Run(id) if id == "doc.save")
                    })
                    .unwrap();
                s.on_palette_confirm(fila, window, cx);
            });
            window.render_frame(cx);
            let estado = window
                .find("estado")
                .label()
                .unwrap_or_default()
                .to_string();
            assert!(estado.contains("ya no existe en disco"), "{estado}");
            assert!(!archivo.exists());

            window.press("ctrl-w", cx);
            let s = shell.read(cx);
            assert_eq!(s.editor.read(cx).value().to_string(), borrador);
            let tab = s.ctx.workspace.active_tab().unwrap();
            assert_eq!(tab.text, borrador);
            assert!(tab.dirty());
        })
        .unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn proyeccion_lee_borrador_y_sigue_pestana_sin_escribir(cx: &mut TestAppContext) {
        let dir = boveda();
        let original = "Ondas\n\n```txt\ncontenido interno\n```\n\nEpílogo\n";
        std::fs::write(dir.join("clases/fisica.md"), original).unwrap();
        cx.update(|cx| {
            ui_kit::init(cx);
            init(cx);
        });
        let mut shell = None;
        let handle = cx.open_window(size(px(1000.), px(700.)), |window, cx| {
            let view = cx.new(|cx| Shell::new(Some(dir.clone()), window, cx));
            shell = Some(view.clone());
            Root::new(view, window, cx)
        });
        let shell = shell.unwrap();
        cx.update_window(handle.into(), |_, window, cx| {
            shell.update(cx, |s, cx| s.open_doc("clases/fisica.md", window, cx));
            window.render_frame(cx);
            assert!(shell.read(cx).proyeccion.is_none());
            window.click("editor", cx);
            window.press("ctrl-home", cx);
            window.input("Borrador: ", cx);
            shell.update(cx, |s, cx| s.proyectar_editor(cx));
            window.render_frame(cx);
            let lectura = window
                .find("proyeccion-documento")
                .label()
                .unwrap_or_default()
                .to_string();
            assert!(lectura.contains("Borrador: Ondas"), "{lectura}");
            assert!(lectura.contains("Región 1 de 3"), "{lectura}");
            assert!(!lectura.contains("contenido interno") && !lectura.contains("Epílogo"));
            assert_eq!(
                shell.read(cx).editor.read(cx).value().to_string(),
                format!("Borrador: {original}")
            );
            let otro = shell
                .read(cx)
                .ctx
                .workspace
                .vault
                .as_ref()
                .unwrap()
                .files()
                .into_iter()
                .find(|n| n != "clases/fisica.md")
                .unwrap();
            shell.update(cx, |s, cx| s.open_doc(&otro, window, cx));
            assert!(
                !shell
                    .read(cx)
                    .proyeccion
                    .as_ref()
                    .unwrap()
                    .contains("Borrador: Ondas")
            );
            shell.update(cx, |s, cx| s.open_doc("clases/fisica.md", window, cx));
            assert!(
                shell
                    .read(cx)
                    .proyeccion
                    .as_ref()
                    .unwrap()
                    .contains("Borrador: Ondas")
            );
            assert!(shell.read(cx).ctx.workspace.active_tab().unwrap().dirty());
        })
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("clases/fisica.md")).unwrap(),
            original
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn abrir_escribir_guardar_y_cerrar(cx: &mut TestAppContext) {
        let dir = boveda();
        let siguiente = boveda();
        cx.update(|cx| {
            ui_kit::init(cx);
            init(cx);
        });
        let mut shell = None;
        let handle = cx.open_window(size(px(1000.), px(700.)), |window, cx| {
            let view = cx.new(|cx| Shell::new(Some(dir.clone()), window, cx));
            shell = Some(view.clone());
            Root::new(view, window, cx)
        });
        let shell = shell.unwrap();

        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            let estado = window
                .find("estado")
                .label()
                .unwrap_or_default()
                .to_string();
            assert!(estado.contains("2 documentos"), "{estado}");
            shell.update(cx, |s, cx| s.open_doc("clases/fisica.md", window, cx));
            window.render_frame(cx);
            window.click("editor", cx);
            window.press("ctrl-end", cx);
            window.input("y luz", cx);
            window.press("ctrl-w", cx);
            window.render_frame(cx);
            let estado = window
                .find("estado")
                .label()
                .unwrap_or_default()
                .to_string();
            assert!(estado.contains("antes de cerrar"), "{estado}");
            assert!(shell.read(cx).ctx.workspace.active_tab().unwrap().dirty());
            shell.update(cx, |s, cx| s.open_vault(siguiente.clone(), window, cx));
            window.render_frame(cx);
            let estado = window
                .find("estado")
                .label()
                .unwrap_or_default()
                .to_string();
            assert!(estado.contains("antes de cambiar de bóveda"), "{estado}");
            assert!(shell.read(cx).editor.read(cx).value().ends_with("y luz"));
            window.press("ctrl-s", cx);
            let estado = window
                .find("estado")
                .label()
                .unwrap_or_default()
                .to_string();
            assert_eq!(estado, "Guardado: fisica");
        })
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("clases/fisica.md")).unwrap(),
            "Ondas
y luz"
        );

        cx.update_window(handle.into(), |_, window, cx| {
            window.press("ctrl-w", cx);
        })
        .unwrap();
        cx.update(|cx| assert!(shell.read(cx).ctx.workspace.tabs.is_empty()));
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(siguiente).unwrap();
    }
}
