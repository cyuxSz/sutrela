# Corpus sintético de fidelidad Markdown

`edicion-portable.md` es una nota inventada. No contiene documentos de usuarios ni necesita que
exista el SVG citado: la prueba solo verifica que su referencia se conserva.

La regresión de `sutrela-md` prueba el mismo archivo con LF y CRLF. Edita por separado el título, un
párrafo con Unicode y el último párrafo, sin sustituir sus identificadores, tipos ni posiciones.
Comprueba la salida exacta, incluidas las líneas en blanco, la definición de enlace, la tabla GFM,
las tareas y el bloque HTML sin interpretar. También comprueba la estructura al volver a leer la
salida.

```sh
cargo test --offline -p sutrela-md
```

Este corte no comprueba todos los ejemplos GFM, la presencia física de adjuntos, el portapapeles ni
el editor de escritorio. No fija los saltos que se generan dentro de un bloque nuevo o modificado:
el compromiso de esta prueba es preservar los bytes **fuera** del bloque cuando se mantienen su
tipo y orden. Inserciones, movimientos y conversiones de tipo pueden requerir nuevos separadores.
