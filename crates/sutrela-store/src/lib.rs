//! Bóveda: carpeta de `.md` con sidecar `.sutrela/` (el índice llega más adelante).
//!
//! Este crate solo depende de `sutrela-model` y de crates externos, nunca de gpui (lo comprueba
//! `cargo xtask arch`). Las rutas que expone son relativas a la raíz y usan `/`.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use sutrela_model as _;

/// Carpeta oculta de Sutrela dentro de la bóveda (índice, caché, ajustes).
pub const SIDECAR: &str = ".sutrela";

/// Una entrada del árbol de la bóveda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Ruta relativa a la raíz, con `/`.
    pub path: String,
    /// Nombre visible (último componente).
    pub name: String,
    /// Hijos, si es carpeta (vacío si es archivo).
    pub children: Vec<Entry>,
    /// Si es carpeta.
    pub is_dir: bool,
}

/// Errores de la bóveda.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("ruta fuera de la bóveda: {0}")]
    OutsideVault(String),
    #[error("{path}: {source}")]
    Io { path: String, source: io::Error },
}

/// Resultado de la bóveda.
pub type Result<T> = std::result::Result<T, StoreError>;

/// Resultado al guardar una edición de un documento ya abierto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "el borrador solo se guardó si el resultado es Saved"]
pub enum SaveOutcome {
    /// El contenido coincidía con la versión leída y se guardó el borrador.
    Saved,
    /// Otra versión ocupa la ruta. No se escribió nada.
    Changed,
    /// Ya no existe el documento. No se volvió a crear.
    Deleted,
}

/// Una bóveda abierta.
#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
}

/// Extensiones que la bóveda muestra.
fn visible_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".sdraw")
}

fn hidden(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules" || name == "target"
}

impl Vault {
    /// Abre (sin crear nada) la carpeta `root` como bóveda.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        let meta = fs::metadata(&root).map_err(|source| StoreError::Io {
            path: root.display().to_string(),
            source,
        })?;
        if !meta.is_dir() {
            return Err(StoreError::Io {
                path: root.display().to_string(),
                source: io::Error::new(io::ErrorKind::NotADirectory, "no es una carpeta"),
            });
        }
        Ok(Self { root })
    }

    /// Carpeta raíz.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Nombre de la bóveda (nombre de la carpeta).
    pub fn name(&self) -> String {
        self.root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.root.display().to_string())
    }

    /// Árbol de carpetas y documentos, carpetas primero y orden alfabético sin mayúsculas.
    /// Las carpetas sin documentos no aparecen.
    pub fn scan(&self) -> Vec<Entry> {
        self.scan_dir(&self.root, "")
    }

    fn scan_dir(&self, dir: &Path, prefix: &str) -> Vec<Entry> {
        let Ok(read) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if hidden(&name) {
                continue;
            }
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let children = self.scan_dir(&entry.path(), &path);
                if !children.is_empty() {
                    out.push(Entry {
                        path,
                        name,
                        children,
                        is_dir: true,
                    });
                }
            } else if visible_file(&name) {
                out.push(Entry {
                    path,
                    name,
                    children: Vec::new(),
                    is_dir: false,
                });
            }
        }
        out.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        out
    }

    /// Todos los documentos, en orden de árbol (para el selector rápido).
    pub fn files(&self) -> Vec<String> {
        fn walk(entries: &[Entry], out: &mut Vec<String>) {
            for e in entries {
                if e.is_dir {
                    walk(&e.children, out);
                } else {
                    out.push(e.path.clone());
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.scan(), &mut out);
        out
    }

    /// Ruta absoluta de `rel`, rechazando `..`, rutas absolutas y el sidecar.
    pub fn resolve(&self, rel: &str) -> Result<PathBuf> {
        let p = Path::new(rel);
        let ok = !rel.is_empty()
            && p.components().all(|c| matches!(c, Component::Normal(_)))
            && p.components()
                .next()
                .is_some_and(|c| c.as_os_str() != SIDECAR);
        if !ok {
            return Err(StoreError::OutsideVault(rel.into()));
        }
        Ok(self.root.join(p))
    }

    /// Lee un documento como texto.
    pub fn read(&self, rel: &str) -> Result<String> {
        let path = self.resolve(rel)?;
        fs::read_to_string(&path).map_err(|source| StoreError::Io {
            path: rel.into(),
            source,
        })
    }

    /// Guarda solo si el archivo sigue igual a `original`, el texto al abrirlo (sin normalizar).
    ///
    /// Compara los bytes, no el tamaño ni la fecha. Ante un conflicto el llamador conserva
    /// el borrador y puede ofrecer recargar o guardar otra copia. Los errores de E/S se propagan.
    /// No bloquea otros procesos: no detecta escrituras entre la comparación y el renombrado.
    pub fn write_if_unchanged(
        &self,
        rel: &str,
        original: &str,
        draft: &str,
    ) -> Result<SaveOutcome> {
        let path = self.resolve(rel)?;
        match fs::read(path) {
            Ok(actual) if actual != original.as_bytes() => Ok(SaveOutcome::Changed),
            Ok(_) => {
                self.write(rel, draft)?;
                Ok(SaveOutcome::Saved)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(SaveOutcome::Deleted),
            Err(source) => Err(StoreError::Io {
                path: rel.into(),
                source,
            }),
        }
    }

    /// Escribe un documento de forma atómica (archivo temporal y renombrado).
    pub fn write(&self, rel: &str, text: &str) -> Result<()> {
        let path = self.resolve(rel)?;
        let io_err = |source| StoreError::Io {
            path: rel.into(),
            source,
        };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(io_err)?;
        }
        let tmp = path.with_extension("sutrela-tmp");
        fs::write(&tmp, text).map_err(io_err)?;
        fs::rename(&tmp, &path).map_err(io_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sutrela-store-{}", uuid_like()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn uuid_like() -> String {
        use std::time::{SystemTime, UNIX_EPOCH};
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("{n}-{}", std::process::id())
    }

    #[test]
    fn arbol_ordenado_sin_ocultos_ni_carpetas_vacias() {
        let root = temp();
        fs::create_dir_all(root.join("b-notas/sub")).unwrap();
        fs::create_dir_all(root.join(".sutrela")).unwrap();
        fs::create_dir_all(root.join("vacia")).unwrap();
        fs::write(root.join("Zeta.md"), "z").unwrap();
        fs::write(root.join("alfa.md"), "a").unwrap();
        fs::write(root.join("foto.png"), "x").unwrap();
        fs::write(root.join("b-notas/sub/uno.md"), "1").unwrap();
        fs::write(root.join(".sutrela/indice.md"), "no").unwrap();
        let v = Vault::open(&root).unwrap();
        let names: Vec<_> = v.scan().iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, ["b-notas", "alfa.md", "Zeta.md"]);
        assert_eq!(v.files(), ["b-notas/sub/uno.md", "alfa.md", "Zeta.md"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn leer_escribir_y_rechazar_rutas_fuera() {
        let root = temp();
        let v = Vault::open(&root).unwrap();
        v.write("dir/nota.md", "# Hola\n").unwrap();
        assert_eq!(v.read("dir/nota.md").unwrap(), "# Hola\n");
        assert!(v.read("../fuera.md").is_err());
        assert!(v.write(".sutrela/x.md", "").is_err());
        assert!(v.resolve("").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn guarda_solo_si_la_version_leida_sigue_en_disco() {
        let root = temp();
        let path = root.join("nota.md");
        fs::write(&path, "uno\r\n").unwrap();
        let v = Vault::open(&root).unwrap();
        let base = v.read("nota.md").unwrap();
        assert_eq!(
            v.write_if_unchanged("nota.md", &base, "dos\n").unwrap(),
            SaveOutcome::Saved
        );
        assert_eq!(fs::read(&path).unwrap(), b"dos\n");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn conserva_cambios_externos_aun_si_tienen_el_mismo_largo() {
        let root = temp();
        let path = root.join("nota.md");
        fs::write(&path, "base").unwrap();
        let v = Vault::open(&root).unwrap();
        let base = v.read("nota.md").unwrap();
        for externo in [b"otro".as_slice(), &[0xff, 0, 4, 3]] {
            fs::write(&path, externo).unwrap();
            assert_eq!(
                v.write_if_unchanged("nota.md", &base, "borrador").unwrap(),
                SaveOutcome::Changed
            );
            assert_eq!(fs::read(&path).unwrap(), externo);
        }
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_recrea_lo_que_se_elimino_ni_confunde_errores_con_conflictos() {
        let root = temp();
        let path = root.join("nota.md");
        fs::write(&path, "base").unwrap();
        let v = Vault::open(&root).unwrap();
        let base = v.read("nota.md").unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(
            v.write_if_unchanged("nota.md", &base, "borrador").unwrap(),
            SaveOutcome::Deleted
        );
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        fs::create_dir(&path).unwrap();
        assert!(matches!(
            v.write_if_unchanged("nota.md", &base, "borrador"),
            Err(StoreError::Io { .. })
        ));
        assert!(matches!(
            v.write_if_unchanged("../fuera.md", &base, "borrador"),
            Err(StoreError::OutsideVault(_))
        ));
        fs::remove_dir_all(root).unwrap();
    }
}
