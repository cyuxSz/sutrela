# 0002 · Compilación rápida

Fecha: 2026-12-12. Estado: aceptada.

"Rust Forge" (forge.rust-lang.org) es documentación del equipo del compilador, no una herramienta que
sustituya a Cargo. El proyecto `0xtlt/forge` (backend sin LLVM) es experimental y apunta primero a
aarch64-apple-darwin, así que no sirve en Windows. Seguimos con **Cargo** y estas medidas:

- `default-members` sin gpui: `cargo test` no compila la interfaz.
- Perfil dev: `opt-level = 1` propio, `opt-level = 3` en dependencias, `debug = "line-tables-only"`.
- Linker `rust-lld` en Windows (`.cargo/config.toml`); `rust-lld` ya es el predeterminado en Linux.
- `cargo nextest` en CI; `sccache` solo en CI con `CARGO_INCREMENTAL=0`.
- Evaluar más adelante, con toolchain nightly aparte: frontend paralelo (`-Zthreads`) y Cranelift.
