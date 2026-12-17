# Sutrela: planificación por lotes

Fecha: 2026-12-11 (revisado el 2026-12-12 con la ronda 4: gpui-kit, quiet.md, IronCalc y katex-rs; ver `docs/investigacion/ronda-4-conclusion.md`). Stack confirmado:
- **núcleo en Rust**;
- **escritorio en gpui 0.3** (Windows primero, luego Linux y macOS);
- **móvil en Compose Multiplatform** (Android, después iOS), conectado al núcleo con **UniFFI**.

Proyecto a largo plazo: se prioriza la calidad sobre la velocidad.

## 1. Reglas del proyecto

1. **Primero el núcleo.** Toda la lógica vive en crates sin interfaz y con pruebas. Las interfaces de gpui y Compose solo presentan los datos.
2. **Presupuesto de memoria.** En las pruebas de CI de Windows, un lote que lo supere no se cierra:

   | Estado | Memoria privada máxima |
   |---|---|
   | En reposo | ≤ 90 MB |
   | Documento de 10 000 bloques | ≤ 130 MB |
   | Tras cerrar un módulo | Vuelve a ±10 MB del reposo |

   Además, la latencia desde la tecla hasta el pintado debe tener p95 ≤ 16 ms. La herramienta de medición ya existe en `prototipos/medir/`.
3. **Módulos diferidos.** Hoja de cálculo, dibujo, PDF, navegador, IA y terminal se cargan solo al usarse. Si alguna vez se usa una pieza en JS (navegador, Archify o, en el futuro, Mermaid y draw.io), corre en un **proceso aparte** que se cierra al terminar.
4. **Markdown estándar y portable.** El formato es CommonMark + GFM + frontmatter YAML + bloques de código con lenguaje, para que cualquier herramienta abra los archivos. Sutrela no añade nada al `.md`; los ids y metadatos van en `.sutrela/` o en SQLite. El estilo es propio de Sutrela.
5. **Todo se verifica con pruebas.** Hay pruebas unitarias, pruebas por propiedades (proptest) para el modelo y la sincronización, pruebas golden para Markdown y exportación, y medición de memoria y latencia en las piezas de interfaz.
6. **Licencias:** MIT, Apache o BSD. `cargo-deny` las revisa en CI y no se aceptan GPL ni AGPL en la app.

## 2. Estructura del repositorio

```
sutrela/
├─ crates/
│  ├─ sutrela-core      # modelo de documento: árbol de bloques, ids, operaciones, deshacer
│  ├─ sutrela-md        # Markdown ⇄ bloques, sin pérdidas
│  ├─ sutrela-store     # bóveda (carpeta de .md), sidecar .sutrela/, índice SQLite FTS5
│  ├─ sutrela-sync      # Loro: CRDT, sin conexión, colaboración
│  ├─ sutrela-draw      # motor de dibujo: escena, rough/freehand, pulsos animados
│  ├─ sutrela-db        # bases de datos sobre frontmatter: vistas y filtros
│  ├─ sutrela-study     # FSRS, tarjetas, citas
│  ├─ sutrela-export    # HTML, PDF, DOCX, XLSX
│  ├─ sutrela-calc      # hoja de cálculo sobre IronCalc
│  ├─ sutrela-jsproc    # proceso web bajo demanda (navegador; en el futuro, Mermaid y draw.io)
│  └─ sutrela-ffi       # UniFFI para Kotlin y Swift
├─ apps/
│  ├─ desktop/          # gpui: shell, editor y módulos
│  └─ mobile/           # Compose Multiplatform
├─ tools/medir/         # medición de RAM y latencia (desde prototipos/)
└─ corpus/              # documentos de prueba propios (golden)
```

## 3. Lotes

Tamaño relativo de cada lote: **S** pequeño, **M** mediano, **L** grande, **XL** muy grande.

### Fase A: cimientos y riesgos

| # | Lote | Tamaño | Depende de |
|---|---|---|---|
| L0 | Fundación del repo | S | — |
| L1 | Spikes de riesgo | M | L0 |
| L2 | Modelo de documento | M | L0 |
| L3 | Markdown sin pérdidas | M | L2 |
| L4 | Bóveda e índice | M | L3 |

**L0. Fundación**
- Contenido:
  - workspace de Cargo con todos los crates vacíos;
  - CI en Windows, Linux y macOS (build, pruebas, clippy, fmt, cargo-deny);
  - `tools/medir` portado desde los prototipos.
- Acepta cuando: CI en verde en las tres plataformas y medición automática de la app vacía.

**L1. Spikes de riesgo.** Hay que resolverlos antes de comprometer el diseño:
1. **IME en gpui-kit sobre Windows (TSF):** escribir con acentos, teclas muertas y entrada japonesa o china en el Input/Textarea de gpui-kit (ya implementa `EntityInputHandler`).
2. **Navegador embebido en gpui sobre Windows:** `wry` o WebView2 como ventana hija o en una ventana aparte. Medir la RAM al abrirlo y al cerrarlo.
3. ~~Fórmulas matemáticas nativas~~ **Resuelto (2026-12-12):** `katex-rs` 0.4 (MIT), nativo, sin JS.
4. **Compose Multiplatform + UniFFI + Loro en Android:** medir RAM y latencia (requiere el Android SDK).
5. **Leer quiet.md a fondo** (MIT, Rust + GPUI): editor por bloques, pizarra y CLI. Decidir qué módulos se reutilizan con aviso MIT (nunca sus iconos Nucleo ni su marca).
- Acepta cuando: cada spike tiene datos medidos y una decisión escrita en `docs/decisiones/`.

**L2. Modelo de documento (`sutrela-core`)**
- Contenido:
  - árbol de bloques con ids estables;
  - texto con rope (`ropey` o similar) y marcas de formato en línea;
  - operaciones atómicas, transacciones y deshacer/rehacer.
- Acepta cuando: proptest confirma que aplicar y luego deshacer devuelve el estado original, y 10 000 bloques caben en menos de 20 MB.

**L3. Markdown sin pérdidas (`sutrela-md`)**
- Contenido:
  - `comrak` con GFM y frontmatter;
  - bloques de código con lenguaje (` ```diagrama `, ` ```mermaid `, ...) como bloques ricos; un ` ```mermaid ` importado se conserva tal cual mientras no se convierta a diagrama propio;
  - sintaxis desconocida (`:::`, HTML, MDX) guardada literal;
  - al guardar se reescriben solo los bloques modificados.
- Acepta cuando: con un corpus propio de pruebas (y documentos de CommonMark/GFM), leer y escribir sin cambios da **los mismos bytes**.

**L4. Bóveda e índice (`sutrela-store`)**
- Contenido:
  - la carpeta es la bóveda;
  - vigilancia de cambios externos (git, otros editores);
  - sidecar `.sutrela/`;
  - SQLite con búsqueda de texto completo (FTS5), enlaces entrantes y etiquetas.
- Acepta cuando: indexa 10 000 notas en un tiempo razonable, sin bloquear la interfaz, y detecta las ediciones externas.

### Fase B: escritorio usable (alpha)

| # | Lote | Tamaño | Depende de |
|---|---|---|---|
| L5 | Shell gpui (sobre gpui-kit) | S/M | L0 |
| L6 | Editor I: tramos de texto continuo (editor combinado, decisión 0006) | L | L1.1, L2, L5 |
| L7 | Editor II: bloques | L | L6, L3 |
| L8 | Bloques ricos | L | L7, L1.3 |
| L9 | Búsqueda y navegación | M | L4, L5 |

**L5. Shell gpui**
- Contenido:
  - ventana, barra lateral con árbol de la bóveda y pestañas;
  - **paleta de comandos** con registro de comandos;
  - temas mediante tokens de diseño (estilo propio de Sutrela);
  - registro de módulos con carga diferida;
  - accesibilidad (AccessKit).
- Acepta cuando: reposo ≤ 90 MB y arranque < 1 s.

**L6. Editor I: tramos de texto continuo.** Sigue siendo el camino crítico. El editor es **combinado** (decisión 0006): la prosa se escribe de forma continua y solo los elementos ricos son bloques. El input de gpui-kit resuelve cursor, selección, IME, deshacer y accesibilidad dentro de cada tramo.
- Contenido:
  - un input de gpui-kit por tramo (bloques de texto consecutivos, partidos en trozos), en una lista virtualizada;
  - mapeo de líneas del tramo a ids de bloque; Enter y Retroceso parten y unen bloques sin salir del tramo;
  - cursor y selección continuos entre trozos y a través de bloques ricos;
  - deshacer global que combine el de cada bloque con el del documento;
  - portapapeles entre bloques (Markdown y texto plano).
- Acepta cuando:
  - p95 de tecla a pintado ≤ 16 ms con 10 000 bloques y ≤ 130 MB;
  - el IME funciona en español, japonés y chino;
  - las pruebas de interacción (selección y portapapeles) pasan.

**Primer corte L6:** proyección de solo lectura en `sutrela-app::tramos`. Agrupa la prosa,
separa bloques ricos y divide los tramos en trozos de hasta 256 líneas lógicas. Cada línea
conserva su ID de bloque, profundidad y rango en bytes UTF-8 dentro del trozo. Se puede
inspeccionar con `cargo run -p sutrela-cli -- tramos archivo.md`; con `--documento-json`
usa los IDs del documento de intercambio, sin reimportar Markdown. No escribe archivos ni
reemplaza el editor provisional. En escritorio, **Ver proyección** muestra una lectura breve
de la primera región del borrador activo e indica cuántas regiones hay si son varias. Al
cambiar de pestaña se muestra el documento correspondiente; después de escribir se usa
**Actualizar proyección**. Ninguna de estas acciones guarda el archivo. Esta muestra no
edita bloques ni sitúa el cursor: los rangos de la proyección no son offsets del Markdown
original. Siguen pendientes los inputs por tramo, la integración con Loro, la edición
estructural, selección entre trozos, portapapeles, IME y mediciones de aceptación.

**L7. Editor II: bloques ricos dentro del editor combinado**
- Contenido:
  - bloques: títulos, listas, tareas, citas, avisos y separadores;
  - código con resaltado tree-sitter;
  - tablas GFM;
  - formato en línea;
  - atajos Markdown (`#`, `-`, `[]`);
  - **menú `/`**, arrastre de bloques y mover o anidar bloques.
- Acepta cuando: cada bloque pasa la ida y vuelta por Markdown de L3 y las pruebas de edición se cumplen.

**L8. Bloques ricos**
- Contenido:
  - imágenes, enlaces y vistas previas;
  - fórmulas matemáticas con `katex-rs` (nativo);
  - SVG animado tipo SVTVision con el intérprete de keyframes propio.
- Acepta cuando: los diagramas se dibujan correctamente con sus animaciones y la RAM vuelve al reposo al cerrarlos.

**L9. Búsqueda y navegación**
- Contenido: búsqueda global, saltar a nota, enlaces `[[ ]]` y enlaces entrantes, esquema del documento.

**→ Alpha de escritorio (Windows) al terminar L9.**

### Fase C: módulos de trabajo y estudio

| # | Lote | Tamaño | Depende de |
|---|---|---|---|
| L10 | Motor de dibujo | XL | L5, L2 |
| L11 | Bases de datos | L | L4, L7 |
| L12 | Estudio | L | L7 |
| L13 | Exportación | L | L3, L8, L10 |
| L13b | Importación | L | L3, L10 |
| L14 | Hoja de cálculo | L | L5 |

**L10. Motor de dibujo propio (`sutrela-draw`)**

Todo el motor está escrito en Rust y se dibuja con gpui, con formato de escena propio. No usa la librería de Excalidraw ni la de draw.io.

La escena guarda, además del dibujo, su **significado**: nodos, aristas, grupos y el tipo de diagrama (flujo, secuencia, estados...). Ese modelo semántico es lo que permite exportar a Mermaid y draw.io (L13) e importar desde ellos (L13b).

- Contenido:
  - escena, herramientas (formas, flechas con anclaje, texto y trazo libre) y selección;
  - estilo dibujado a mano (roughr, perfect_freehand);
  - **pulsos animados por pasos**;
  - texto mediante un campo superpuesto con IME;
- Acepta cuando: guardar y volver a abrir una escena no pierde nada y el pulso anima a 60 fps.

**L11. Bases de datos**
- Contenido:
  - carpeta de `.md` con frontmatter más un archivo de vistas;
  - vistas de tabla, kanban, calendario y galería;
  - filtros, orden y propiedades tipadas;
  - relaciones entre notas.
- Acepta cuando: 10 000 filas con desplazamiento fluido y edición de propiedades que se refleja en el frontmatter.

**L12. Estudio**
- Contenido:
  - tarjetas desde bloques (pregunta/respuesta y huecos) con **FSRS** (fsrs-rs);
  - sesión de repaso con estadísticas;
  - visor de PDF con resaltados y notas: elegir entre pdfium-render y un visor en Rust puro con un spike corto;
  - citas con hayagriva y BibTeX.

**L13. Exportación (`sutrela-export`)**
- Contenido:
  - **HTML autocontenido** con animaciones e interacción;
  - **PDF** vectorial (evaluar krilla o typst) y animado opcional con JS/OCG;
  - **DOCX** con SVG y PNG de respaldo, o GIF animado;
  - **XLSX** desde tablas, bases de datos y hojas.
  - **Markdown portable** con perfiles de destino, para llevar a un repositorio o a otra herramienta lo escrito en Sutrela:
    - **GitHub / GitLab:** los diagramas se traducen a ` ```mermaid ` cuando su tipo lo permite (flujo, secuencia, estados, clases, Gantt); si no, se guardan como SVG junto al `.md` con un enlace de imagen. Fórmulas como `$…$` / `$$…$$` y avisos como `> [!NOTE]`;
    - **CommonMark puro:** diagramas y fórmulas como SVG/PNG;
    - **Obsidian:** enlaces `[[ ]]` y propiedades en el frontmatter;
    - en todos los casos, carpeta con el `.md` y sus recursos (imágenes, SVG) lista para hacer commit;
  - **draw.io** (`.drawio`) y **Excalidraw** (`.excalidraw`) desde la escena propia.
- Acepta cuando: pruebas golden por formato; el `.md` exportado se ve bien en GitHub (incluidos los Mermaid generados) y los PDF y DOCX se abren sin errores en Word, Acrobat y LibreOffice.

**L13b. Importación**
- Contenido:
  - Markdown de otras herramientas (GitHub, Obsidian, exportaciones de Notion), con sus recursos;
  - ` ```mermaid ` → diagrama propio, para los tipos de L13;
  - `.drawio`, `.excalidraw` y `.svg` → escena propia;
  - DOCX y HTML → bloques (texto, títulos, listas, tablas, imágenes).
- Acepta cuando: exportar e importar de nuevo un documento propio (por ejemplo, Sutrela → Markdown de GitHub → Sutrela) conserva el contenido, y los diagramas siguen siendo editables.

**L14. Hoja de cálculo**
- Contenido: IronCalc (MIT/Apache) más una cuadrícula virtualizada en gpui, fórmulas, formato, importar y exportar XLSX, y tablas incrustadas en documentos. Zenkai (AGPL) solo como referencia de ideas: no se copia su código.

### Fase D: sincronización, móvil y plataformas

| # | Lote | Tamaño | Depende de |
|---|---|---|---|
| L15 | Sincronización y colaboración | L | L2, L4 |
| L16 | FFI y app móvil remota | L | L15, L1.4 |
| L17 | Linux y macOS | M | Fase B |
| L18 | Navegador e incrustaciones web | M | L1.2 |
| L19 | IA y terminal | L | L5, L7 |
| L20 | Empaquetado y actualizaciones | M | L17 |

**L15. Sincronización y colaboración (`sutrela-sync`)**
- Contenido:
  - Loro como fuente de verdad durante la edición, con el `.md` como proyección;
  - sincronización entre dispositivos (relay ligero o carpeta compartida);
  - sin conexión, presencia y cursores remotos.
- Acepta cuando: proptest confirma la convergencia, 2 usuarios editan sin conexión y fusionan sin pérdidas, y el Markdown resultante sigue siendo estándar.

**L16. Móvil: app remota en Compose Multiplatform**
- Contenido:
  - UniFFI para el núcleo;
  - en Android: lista de la bóveda, lectura, notas cortas, **repaso de tarjetas** y sincronización con el escritorio.
- Acepta cuando: RAM y latencia medidas en un dispositivo real. iOS llega después, con el mismo código Compose.

**L17. Linux y macOS:** pulido por plataforma, IME (IBus/Fcitx, macOS), atajos y menús nativos.

**L18. Navegador integrado e incrustaciones web**
- Contenido:
  - módulo de navegador en un proceso aparte;
  - **Archify** y Sigma, interactivos.

**L19. IA y terminal**
- Contenido:
  - IA en todas partes (resumir, reescribir, preguntar a la bóveda) con proveedor configurable;
  - terminal integrada (`alacritty_terminal`);
  - integración opcional con **Aether**.

**L20. Empaquetado**
- Contenido: instaladores (MSI, AppImage/deb, dmg), firma, actualizaciones automáticas e informes de fallos opcionales.

## 4. Orden y paralelismo

> La arquitectura para trabajar en paralelo (capas, contrato, comandos, CLI y 7 carriles) está en `arquitectura.md`. Los carriles de ese documento sustituyen al esquema de abajo cuando se trabaja con varios agentes.

```
L0 ─┬─ L1 (spikes) ──────────────┐
    ├─ L2 ─ L3 ─ L4 ─────────────┤
    └─ L5 ───────────── L6 ─ L7 ─ L8 ─ L9  → ALPHA escritorio
                         │
     después de la alpha: L10, L11, L12, L13, L13b, L14  (en paralelo; L13 y L13b tras L10)
                          L15 → L16 (móvil)
                          L17, L18, L19 → L20
```

Hay dos frentes que pueden avanzar a la vez desde el principio:
- el **núcleo** (L2 → L4);
- la **interfaz** (L5 → L6).

L6 es el camino crítico, porque todo lo visible depende del editor.

## 5. Primeros pasos concretos

1. Crear el repo `sutrela` (privado) y ejecutar **L0**.
2. Montar el `corpus/` de pruebas de L3 con la suite oficial de CommonMark/GFM más documentos propios.
3. Ejecutar **L1** de inmediato. El spike de IME (L1.1) es el más importante, porque si falla cambia el plan del editor.
4. L2 y L5 en paralelo.

## 6. Decisiones abiertas (las cierran los spikes)

| Decisión | Se cierra en |
|---|---|
| ~~Fórmulas matemáticas~~ → `katex-rs` (resuelto) | L1.3 |
| Visor de PDF: pdfium o Rust puro | Spike al inicio de L12 |
| PDF de salida: krilla o typst | Inicio de L13 |
| Sincronización: relay propio o carpeta compartida para el primer móvil | L15 |
| ~~Nombre público~~ → **Sutrela** (decisión 0007; falta registro IMPI/EUIPO y dominios) | Antes de publicar |

## 7. Versiones futuras (fuera del plan actual)

- **Ver y editar Mermaid dentro de Sutrela** (renderizarlo, no solo importarlo y exportarlo). Requiere un motor JS bajo demanda (V8 sin interfaz o WebView2) en un proceso aparte.
- **Editor de draw.io incrustado** en modo embed, para editar archivos `.drawio` con su propia herramienta.
- Más formatos de importación y exportación, según se necesiten.

## 8. Avance

| Fecha | Lote | Estado |
|---|---|---|
| 2026-12-12 | L0 Fundación | ✅ Repositorio privado, CI verde en Windows/Linux/macOS, `cargo xtask arch`, CLI, app gpui-kit mínima |
| 2026-12-12 | L3 Markdown | 🟡 Primera parte: lectura y escritura sin pérdidas (652/652 ejemplos de CommonMark, 8010 `.md` reales); regenerado equivalente al 98,9 %; exportador `md-github`. Falta: suite de GFM y propiedades por fuzzing |
| 2026-12-12 | Decisiones | Usuario: contrato v0 aprobado; colaboración sin pérdidas exigida en L15 (adenda a 0005); editor combinado (0006); quiet.md solo referencia; gpui-kit con gpui-pre 0.3.16 confirmado |
| 2026-12-12 | L2 Modelo | 🟡 Primera parte: `DocStore` sobre Loro (cargar, editar, mover, deshacer/rehacer, instantánea); 19 MB con 10 400 bloques (decisión 0005). Falta: marcas en `LoroText`, operaciones de bloque completas, proptest |
| 2026-12-12 | L1.4 Móvil | 🟢 Spike S9: gpui-kit corre en Android (emulador API 36) con el backend `gpui_android` (Apache-2.0, vía quiet.md) adaptado a gpui-pre 0.3.16; Gboard funciona; 78–80 MB PSS. Candidato a sustituir Compose en móvil; falta medir Compose en Android, un teléfono arm64 e iOS |
| 2026-12-12 | Nombre | El proyecto pasa a llamarse **Sutrela** (decisión 0007): crates, CLI, repositorio y extensión `.sdraw` |
| 2026-12-12 | L5 Shell | 🟡 Primera parte: bóveda (`sutrela-store`), comandos de espacio de trabajo (`vault.*`, `doc.*`, `tab.*`), shell gpui-kit con árbol, pestañas, paleta (Ctrl+Shift+P), selector rápido (Ctrl+P), guardar y cerrar; editor provisional (Textarea) hasta L6. Prueba de interfaz sin ventana. Ventana en 1,6 s y 72 MB privados con `docs/` como bóveda (objetivo: < 1 s y ≤ 90 MB). Falta: temas propios, módulos con carga diferida, AccessKit y arranque < 1 s |
