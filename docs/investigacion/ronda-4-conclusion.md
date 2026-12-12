# Ronda 4: conclusión común (Claude + Antigravity/Gemini)

Fecha: 2026-12-12. Fuentes:
- informe de Antigravity (`gemini-4-neon-medium`), en la carpeta de investigación del hilo como `investigacion-antigravity-4.md`;
- lectura directa de las webs y repositorios;
- crates.io;
- medición propia del spike S8.

## 1. "Forge" no sustituye a Cargo

- `forge.rust-lang.org` es la **documentación de procesos del equipo del compilador de Rust**, no una herramienta. Claude y Gemini coinciden.
- Lo más probable es que la idea de "forge es más rápido que cargo" venga de **`0xtlt/forge`**: un backend sin LLVM con caché compartida, publicado el 2026-11-14, Apache-2.0. Es experimental y apunta **primero a aarch64-apple-darwin**, así que **no sirve en Windows**. También puede venir de **Foundry `forge`**, que es para Solidity y no tiene nada que ver.
- **Decisión:** seguimos con **Cargo**, más estas medidas (ver `docs/decisiones/0002-compilacion-rapida.md`):
  - el workspace no compila gpui al ejecutar `cargo test`;
  - perfil de desarrollo optimizado;
  - linker `rust-lld`;
  - `cargo nextest`;
  - `sccache` solo en CI.

  Más adelante, con un toolchain nightly aparte, se evaluarán el frontend paralelo (activo por defecto en nightly desde 2026-11-14) y Cranelift.

## 2. gpui-kit 0.13: se adopta (medido)

Spike S8: un único `Textarea` de gpui-kit con todo el documento, ajuste de línea, cursor a mitad y 200 inserciones. Es la misma prueba que se hizo con gpui puro y con Compose (dos corridas, Windows 11).

| | gpui puro (s1) | **gpui-kit Textarea (s8)** | Compose Desktop |
|---|---|---|---|
| Reposo (MB privados) | 69–70 | **54–64** | 363–368 |
| 2500 párrafos | 72–73 | 71–81 | 365–367 |
| 10 000 párrafos | 76 | **91–94** | 381–384 |
| Tras cerrar | 71–72 | 67–70 | 383–400 |
| Pintado tras tecla p95 | 5–24 ms | **4,8–5,2 ms** | 6–13 ms |
| Tecla → pintado visto | — | **p95 ≤ 16,4 ms** (1 frame) | — |
| Arranque | 0,3–1,1 s | 0,2–1,1 s | 2,6–7,7 s |

- **Cumple el presupuesto** (≤ 90 MB en reposo, ≤ 130 MB con 10 000 bloques, p95 ≤ 16 ms), y además trae lo más difícil del editor ya resuelto:
  - texto sobre `ropey`;
  - IME (`EntityInputHandler`);
  - selección y deshacer;
  - accesibilidad;
  - pruebas sin ventana (`#[gpui_kit::test]`, `VisualTestContext`, capturas por accesibilidad).
- **Punto débil:** cargar 10 000 párrafos de golpe en **un solo** Textarea tarda ~1,8 s, con un pico transitorio de ~290 MB. Se resuelve con **un editor por bloque y virtualización**, que de todos modos es el diseño de Tessera.
- Coinciden Claude y Gemini: sirve para el **armazón** (árbol, pestañas/dock, paleta de comandos, temas, diálogos, DataTable) y como **editor dentro de cada bloque**. El **editor por bloques** tipo Notion lo construimos nosotros encima.
- **Riesgos:**
  - `gpui-pre` es una instantánea semanal de gpui;
  - hay cambios incompatibles entre versiones 0.x;
  - no se puede mezclar con crates compilados contra el `gpui` oficial.

  Mitigación: versión exacta (`=0.13.0`), todo el acceso a través de `ui/ui-kit` y actualizaciones como lote aparte.
- **Móvil:** gpui-kit no es un framework móvil completo, así que **se mantiene Compose Multiplatform**. Matiz: quiet.md trae backends de **gpui para Android e iOS** (`gpui_android`, Apache-2.0). Queda anotado como alternativa a evaluar más adelante, no como cambio de plan.

## 3. Zenkai (getzenkai.com): solo referencia

- Hoja de cálculo nativa (Rust + GPUI + IronCalc). **AGPL-3.0** ([repo](https://github.com/EmilioGiordano/Zenkai)). No tiene editor Markdown.
- **No se copia ni se adapta su código.** La AGPL obligaría a publicar Tessera bajo AGPL.
- Lo que sí adoptamos es su base: **IronCalc 0.9.1** (MIT OR Apache-2.0) para el núcleo de la hoja de cálculo (L14). De Zenkai tomamos solo ideas: el cálculo fuera del hilo de la interfaz y la cuadrícula virtualizada de 1M filas.

## 4. quiet.md: referencia principal y código reutilizable con aviso

- App de notas local, **Rust + GPUI**, **MIT** ([repo](https://github.com/s1dashu/quiet-md), muy activo, ~3,9k estrellas). Incluye:
  - editor rico por bloques sobre `.md` reales, con menú `/` y atajos Markdown;
  - LaTeX, Mermaid nativo, tablas con celdas combinadas;
  - pizarra tipo Excalidraw;
  - bases de datos (en curso);
  - historial de versiones;
  - CLI para agentes;
  - backends de Android e iOS.
- **Licencia:** MIT. Se puede reutilizar conservando el aviso de copyright (`THIRD_PARTY.md`). **Excepciones que NO se pueden copiar:**
  - los iconos **Nucleo** (`assets/icons/`, parte de `assets/editor-icons/`), que tienen licencia comercial;
  - el nombre "Quiet" y su icono;
  - el logo de Google.
- **Piezas de terceros que usa y que sirven directamente a Tessera:**
  - **`katex-rs` 0.4.1 (MIT):** fórmulas **nativas**, sin JS. **Cierra la decisión L1.3.**
  - **`pele-rs` (MIT/Apache/BSD/0BSD):** renderizador **nativo de Mermaid** (13 tipos de diagrama), port en Rust del de Obsidian. Si algún día queremos ver Mermaid dentro de Tessera, **no hará falta un motor JS**. Sigue en "versiones futuras", pero ahora es barato.
  - **`vello_cpu`** para la pizarra y **`resvg`** para rasterizar SVG.
- **Cómo usarlo:** como **referencia de diseño** del editor por bloques y de la pizarra sobre GPUI, y como fuente de módulos concretos copiados con aviso MIT. **No se hace fork** del proyecto entero: usa su propia instantánea de gpui (no gpui-kit), su modelo de documento orientado a Feishu DocxXML y una arquitectura distinta del contrato de Tessera. Si hiciera falta reconsiderarlo, sería una decisión del usuario.

## 5. Lo que cambia en el plan

| Lote | Cambio |
|---|---|
| L1 | L1.3 (fórmulas) **resuelto**: katex-rs. Se añade **L1.5: leer quiet.md a fondo** (editor por bloques, pizarra, CLI) para decidir qué módulos reutilizar. El IME (L1.1) se prueba ya sobre el Input de gpui-kit. |
| L5 Shell | **M → S/M**: árbol, pestañas/dock, paleta y temas vienen de gpui-kit. |
| L6 Editor I | **XL → L**: texto, IME, selección y deshacer los da el input de gpui-kit. Queda el editor por bloques: un input por bloque, virtualización y movimiento entre bloques. |
| L8 Bloques ricos | Fórmulas con katex-rs. |
| L10 Dibujo | Referencia: la pizarra de quiet.md (vello_cpu + fuentes de Excalidraw con licencia OFL). |
| L14 Hoja de cálculo | IronCalc + cuadrícula virtualizada. Zenkai solo como idea. |

**Estimación revisada (aproximada):** alpha de escritorio en **3–5 meses** (antes 5–7), porque las dos piezas más caras (el armazón y el núcleo del editor de texto) vienen de gpui-kit. La "Alpha 0" mínima para escribir a diario, en unas **4–6 semanas**.
