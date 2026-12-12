# Tessera: arquitectura pensada para avanzar rápido

Fecha: 2026-12-12. Complementa a `planning.md`.

El objetivo es que **varios agentes (Claude, Antigravity, OpenCode) trabajen a la vez sin pisarse** y que cada uno pueda **comprobar su trabajo solo**, sin abrir la app ni esperar a que tú pruebes. La velocidad depende de cuatro decisiones:

1. **Contratos primero:** un crate de tipos compartidos que cambia poco y del que dependen todos los demás.
2. **Todo sin interfaz salvo el pintado:** la lógica, los comandos y el estado de la app viven en crates sin gpui. Compilan en segundos y se prueban sin abrir ventanas.
3. **Una CLI desde el día 1:** cada función del núcleo se puede ejecutar desde la terminal. Los agentes verifican de extremo a extremo con un comando.
4. **Un crate por pieza intercambiable:** cada formato, módulo o vista es un crate aparte, así que un agente es dueño de un crate y no choca con otro.

## 1. Capas

```
┌──────────────────────────────────────────────────────────────────────┐
│ apps/  desktop (gpui)   mobile (Compose MP)   cli (tessera)          │  ← solo arranque y cableado
├──────────────────────────────────────────────────────────────────────┤
│ ui/    ui-kit  ui-editor  ui-draw  ui-sheet  ui-db  ui-study  ...    │  ← solo gpui: pintar y capturar entrada
├──────────────────────────────────────────────────────────────────────┤
│ tessera-app   comandos · espacio de trabajo · registro de módulos    │  ← estado de la app, SIN interfaz
│               eventos · selección · deshacer global · ajustes        │
├──────────────────────────────────────────────────────────────────────┤
│ núcleo  core  md  store  sync  draw  db  study  calc  search         │  ← lógica pura, sin interfaz
│ formatos  fmt-md-gh  fmt-html  fmt-pdf  fmt-docx  fmt-xlsx           │
│           fmt-mermaid  fmt-drawio  fmt-excalidraw  ...               │
├──────────────────────────────────────────────────────────────────────┤
│ tessera-model   tipos, ids, esquemas, traits (CONTRATO)              │  ← cambia poco y con revisión
└──────────────────────────────────────────────────────────────────────┘
```

Reglas de dependencia, que `cargo-deny` y una prueba de arquitectura hacen cumplir:
- `tessera-model` no depende de nada del proyecto.
- El núcleo y los formatos solo dependen de `tessera-model` y de crates externos. **Nunca de gpui.**
- `tessera-app` depende del núcleo, pero no de gpui.
- Los crates `ui-*` dependen de `tessera-app` y de gpui. Ningún crate de las capas inferiores depende de ellos.
- `tessera-ffi`, para el móvil, expone `tessera-app` mediante UniFFI. El móvil reutiliza toda la lógica y solo dibuja.

**Por qué acelera:** gpui es pesado de compilar. Con esta separación, más o menos el 80 % del trabajo (núcleo, formatos y app) compila y se prueba en segundos, en cualquier máquina y en CI, sin ventana.

## 2. El contrato: `tessera-model`

Contiene solo tipos y traits, sin lógica pesada:
- `DocId`, `BlockId`, `Block` (tipo, atributos, hijos) y `Inline` (texto con marcas);
- `Scene`, `Node`, `Edge` y `DiagramKind`, el modelo semántico del dibujo;
- `Value`, `Property` y `Schema`, para bases de datos y frontmatter;
- traits de formato:
  ```rust
  pub trait Exporter { fn id(&self) -> &'static str; fn export(&self, doc: &Document, assets: &dyn Assets, opts: &Opts) -> Result<Bundle>; }
  pub trait Importer { fn id(&self) -> &'static str; fn sniff(&self, input: &[u8]) -> bool; fn import(&self, input: Input) -> Result<Document>; }
  ```
- el trait `Command` (sección 3).

**Regla para trabajar en paralelo:** cambiar `tessera-model` exige una nota de decisión breve en `docs/decisiones/` y revisión. Sin esa regla, los agentes rompen el trabajo de otros.

## 3. Todo es un comando

Cada acción (insertar bloque, aplicar formato, exportar, repasar tarjeta, mover un nodo...) es un **comando** con id, argumentos serializables (serde) y resultado:

```rust
pub trait Command { const ID: &'static str; type Args: Serialize + DeserializeOwned; type Out: Serialize;
    fn run(&self, ctx: &mut AppCtx, args: Self::Args) -> Result<Self::Out>; }
```

El mismo comando lo usan:
- la **paleta de comandos**, los **atajos** y el **menú `/`**;
- la **IA**: los comandos se publican como herramientas, así que la IA en toda la app sale casi gratis;
- la **CLI**: `tessera run block.insert --doc x.md --args '{...}'`;
- el **móvil**, vía FFI;
- las **pruebas**: guiones de comandos que comparan el estado final con uno esperado (golden).

**Por qué acelera:** se escribe una vez y se usa en cinco sitios. Además, los agentes prueban funciones completas sin interfaz.

## 4. Documento sobre Loro desde el principio

`tessera-core` guarda el documento **directamente en Loro**: un árbol de bloques (LoroTree) más el texto de cada bloque (LoroText). El `.md` en disco es una proyección que se lee y se escribe con `tessera-md`.

- Ya tenemos deshacer y rehacer, historial y fusión sin conexión. La colaboración (L15) se reduce a **transportar** cambios, sin migrar el modelo. Esto evita una reescritura grande a mitad del proyecto.
- Lo que queda por verificar en L2 es la **RAM con 10 000 bloques**, frente al presupuesto de ≤ 20 MB del modelo. Si Loro no cabe, el plan B es un modelo propio, con Loro solo para sincronizar.

## 5. CLI `tessera`, la herramienta de los agentes

```
tessera import  notas.docx  -o vault/
tessera export  vault/doc.md --to md-github  -o out/
tessera export  vault/doc.md --to pdf -o out/doc.pdf
tessera render  vault/diagrama.tdraw --png out/d.png     # dibujo sin interfaz
tessera run     <comando> --args ...
tessera check   vault/                                     # valida, ida y vuelta de Markdown
tessera bench   --doc 10k                                  # memoria y tiempos del núcleo
```

Con ella, un agente que trabaja en la exportación DOCX o en el motor de dibujo **no necesita el editor terminado** para avanzar y probar.

## 6. Interfaz: rápida de iterar y de probar

- **`ui-kit`:** componentes base (botón, lista virtual, menú, paleta, panel, tema). Se hacen una vez y los usan todos los módulos.
- **Galería (`apps/gallery`):** app gpui pequeña que muestra cada componente y vista con datos de ejemplo, como el "storybook" de Zed. Sirve para iterar la interfaz sin pasar por toda la app.
- **Pruebas sin ventana:** el `TestAppContext` y `#[gpui::test]` de gpui simulan la entrada y comprueban el estado. *Hay que verificar en L0 que vienen en gpui 0.3 con la feature `test-support`.*
- **Capturas comparadas:** la galería renderiza cada vista a PNG y se compara con una referencia, tolerando pequeñas diferencias. Es lo que permite a los agentes detectar cambios visuales.
- **Módulos diferidos:** cada `ui-*` se registra en `tessera-app` con una fábrica. No ocupa memoria hasta que se abre y libera todo al cerrarse. El código sí va compilado dentro del ejecutable: lo diferido es la memoria. Lo pesado y externo (navegador y piezas web) va en procesos aparte.

## 7. Pruebas como motor de velocidad

| Tipo | Herramienta | Dónde |
|---|---|---|
| Unitarias | `cargo nextest` | Todos los crates |
| Por propiedades | `proptest` | core (aplicar y deshacer), sync (convergencia), md (ida y vuelta) |
| Golden | `insta` | md, formatos de exportación e importación, comandos |
| Conformidad | Suite oficial de CommonMark y GFM | md |
| Interfaz sin ventana | `gpui::test` | ui-* |
| Visual | Capturas de la galería comparadas | ui-* |
| Memoria y latencia | `tools/medir` + `tessera bench` | CI de Windows, por lote |
| Arquitectura | Prueba que revisa el grafo de dependencias | Workspace |

Cada lote empieza con **pruebas que fallan** (como hace `factory-spec`). El agente itera hasta que pasan, sin depender de ti.

## 8. Compilación rápida

- Workspace dividido para que solo recompile lo que cambió. Los crates sin gpui no esperan a gpui.
- Perfil de desarrollo: `opt-level = 1` para el código propio y `opt-level = 3` para las dependencias (`[profile.dev.package."*"]`). Así se depura rápido sin una app lenta.
- **Linker rápido:** `rust-lld` en Windows y `mold` en Linux. **Caché de compilación:** `sccache` local y en CI.
- `cargo nextest` para ejecutar las pruebas en paralelo.
- Versión fija de gpui (`=0.3.x`) y actualizaciones de gpui como lote aparte, no mezcladas con otras funciones.

## 9. Carriles de trabajo en paralelo

Cada carril es dueño de sus crates. Los agentes de carriles distintos no editan los mismos archivos.

| Carril | Crates | Arranca | Agente sugerido |
|---|---|---|---|
| **1. Contrato y núcleo** | model, core, md, store, search | Día 1 | Claude Opus para model y core; Sonnet para el resto |
| **2. Editor (camino crítico)** | ui-kit, ui-editor, apps/desktop, apps/gallery | Día 1, con un modelo de ejemplo en memoria mientras llega el núcleo | Claude Opus |
| **3. Formatos** | fmt-* (md-gh, html, docx, pdf, xlsx, mermaid, drawio, excalidraw) | Cuando `tessera-model` sea estable (unas 2 semanas) | Antigravity/Gemini y OpenCode: trabajo bien delimitado y con pruebas golden |
| **4. Dibujo** | draw (escena, layout, render a SVG/PNG sin interfaz), luego ui-draw | Cuando el modelo sea estable | Antigravity o Sonnet para el núcleo; Opus para ui-draw |
| **5. Datos y estudio** | db (consultas y vistas), study (FSRS), calc (IronCalc) | Cuando el modelo sea estable | Sonnet o Gemini |
| **6. Plataforma** | tessera-app, tessera-ffi, CLI, tools/medir, CI | Día 1 | Sonnet |
| **7. Móvil** | apps/mobile | Tras el spike L1.4 | Más adelante |

El carril 2 marca el ritmo. Los demás avanzan **a la vez**, de modo que cuando el editor esté listo, la exportación, el dibujo y los datos ya están hechos y probados por CLI. Solo falta conectarles la interfaz.

**Cómo cambia la estimación**, que sigue siendo aproximada: la alpha queda en **unos 5–7 meses** (antes 6–9), porque al terminar el editor ya existen exportación, importación y dibujo sin interfaz. El plan completo, **en torno a 1–1,5 años** (antes 1,5–2,5). El editor sigue siendo el límite.

## 10. Cómo aprovechar las cuotas

- **Tareas pequeñas y cerradas:** 1 tarea = 1 crate + sus pruebas que fallan + su criterio de aceptación. Encaja con una sesión de cuota y con tu factory.
- **Cola por carril:** cuando un proveedor se queda sin cuota, otro toma la siguiente tarea de **otro carril**, sin bloquear.
- **Revisión cruzada:** quien no escribió el código lo revisa, por ejemplo Gemini revisa lo de Claude y al revés, como en tu factory.
- **Contexto barato:** cada crate tiene su `README.md` con el contrato y sus pruebas. Un agente nuevo empieza a trabajar sin leer todo el repositorio.
- **Tu tiempo, solo donde hace falta:** probar a mano el editor (IME, selección, sensación al escribir) y aprobar los cambios del contrato.

## 11. Estructura del repositorio

```
tessera/
├─ crates/
│  ├─ tessera-model/        # CONTRATO
│  ├─ tessera-core/         # documento sobre Loro, operaciones, deshacer
│  ├─ tessera-md/           # Markdown ⇄ documento, sin pérdidas
│  ├─ tessera-store/        # bóveda, sidecar, SQLite
│  ├─ tessera-search/       # FTS5, enlaces entrantes
│  ├─ tessera-sync/         # transporte de cambios Loro
│  ├─ tessera-draw/         # escena, layout, render sin interfaz
│  ├─ tessera-db/           # vistas y consultas sobre frontmatter
│  ├─ tessera-study/        # FSRS, tarjetas, citas
│  ├─ tessera-calc/         # IronCalc
│  ├─ tessera-app/          # comandos, espacio de trabajo, módulos (sin interfaz)
│  ├─ tessera-ffi/          # UniFFI
│  └─ fmt/                  # un crate por formato: md-gh, md-plain, html, pdf, docx, xlsx, mermaid, drawio, excalidraw
├─ ui/                      # ui-kit, ui-editor, ui-draw, ui-sheet, ui-db, ui-study (gpui)
├─ apps/
│  ├─ desktop/              # ejecutable gpui
│  ├─ gallery/              # galería de componentes y capturas comparadas
│  ├─ cli/                  # tessera
│  └─ mobile/               # Compose Multiplatform
├─ tools/medir/             # memoria y latencia
├─ corpus/                  # documentos de prueba (golden)
└─ docs/decisiones/         # notas de decisión (los cambios de contrato pasan por aquí)
```

## 12. Primer lote ajustado (L0)

1. Workspace con todos los crates vacíos, las reglas de dependencia y la prueba de arquitectura.
2. CI con nextest, clippy, fmt, cargo-deny y sccache en Windows, Linux y macOS.
3. Versión inicial de `tessera-model`: los tipos de la sección 2, revisados contigo.
4. CLI `tessera` con `check` y `bench` vacíos que ya se ejecutan.
5. Galería gpui que abre una ventana y genera una captura PNG. Aquí se verifica que gpui 0.3 permite probar sin ventana.
6. `tools/medir` integrado en CI.

Al terminar L0 arrancan a la vez los carriles 1, 2 y 6, y en unas 2 semanas, cuando el contrato sea estable, los carriles 3, 4 y 5.
