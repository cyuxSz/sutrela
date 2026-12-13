# 0006 · Editor combinado: texto continuo con bloques solo donde hacen falta

Fecha: 2026-12-12. Estado: aceptada (dirección; el detalle se cierra en L6).

El usuario no quiere un editor solo de bloques tipo Notion. Quiere un **editor combinado**:

- **Prosa continua.** Párrafos, títulos, listas, tareas y citas se escriben como en un editor de
  documentos normal. El cursor y la selección cruzan párrafos sin saltos de bloque, y no hay asas
  ni recuadros alrededor de cada párrafo.
- **Bloques para lo que lo necesita.** Tablas, código, fórmulas, diagramas, imágenes, avisos y
  embebidos son bloques con su propio editor, menú y arrastre.

## Consecuencias

- El **modelo no cambia**: cada párrafo sigue siendo un `Block` con su id (Markdown sin pérdidas,
  Loro, comandos y agentes trabajan igual). Lo que cambia es la **vista**.
- La vista agrupa los bloques de texto consecutivos en **tramos**. Cada tramo es una superficie de
  texto continua, el input de gpui-kit, que mapea sus líneas a ids de bloque. Los bloques ricos
  cortan los tramos.
- Los tramos largos se parten en trozos de unos cientos de párrafos dentro de una lista
  virtualizada, para no repetir el problema medido en S8 (10 000 párrafos en un solo input: 1,8 s).
  El cursor y la selección pasan de un trozo al siguiente de forma transparente.
- Los atajos Markdown (`#`, `-`, `[]`) cambian el tipo del bloque bajo el cursor sin salir del
  tramo. El menú `/` inserta bloques ricos.
- Las operaciones por bloque (mover, anidar, arrastrar) siguen disponibles para la prosa desde el
  margen y la paleta de comandos, sin estorbar al escribir.

L6 pasa a llamarse «Editor I: tramos de texto continuo». L7 se ocupa de los bloques ricos.
