# Sutrela

Suite de escritorio para trabajo y estudio: documentos por bloques, hoja de cálculo, dibujo propio con
animaciones, bases de datos, estudio (repetición espaciada) y exportación a Markdown, HTML, PDF, DOCX y
XLSX. Escribe en un formato general y exporta a donde haga falta.

- **Núcleo:** Rust, sin interfaz (`crates/`).
- **Escritorio:** gpui con gpui-kit (`ui/`, `apps/desktop`). Windows primero, luego Linux y macOS.
- **Móvil:** Compose Multiplatform + UniFFI (`apps/mobile`, más adelante).

## Uso rápido

```sh
cargo test                 # núcleo, formatos, CLI (sin gpui: segundos)
cargo xtask arch           # reglas de dependencia entre capas
cargo xtask ci             # lo mismo que la CI
cargo run -p sutrela-cli -- info
cargo run -p sutrela-desktop   # app de escritorio (compila gpui: minutos la primera vez)
```

## Documentos

- [`docs/arquitectura.md`](docs/arquitectura.md): capas, contrato, comandos, CLI y carriles de trabajo.
- [`docs/planning.md`](docs/planning.md): lotes L0–L20 con criterios de aceptación.
- [`docs/decisiones/`](docs/decisiones/): notas de decisión. Los cambios del contrato pasan por aquí.
- [`AGENTS.md`](AGENTS.md): reglas para agentes que trabajan en el repo.

Proyecto privado. Todos los derechos reservados.
