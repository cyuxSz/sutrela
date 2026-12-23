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

## Vista previa de edición por tramo (S-D)

Desde la raíz del repositorio, este ejemplo lee la nota sintética y emite el Markdown propuesto
a la salida estándar. No abre el editor ni guarda nada en disco.

```sh
cargo run --offline -p sutrela-cli -- editar-tramo corpus/sintetico/edicion-portable.md --linea 1 --esperado "Tramo editable con café, café, 日本語 y 🧪." --nuevo "Revisión con 🛶."
```

`--tramo`, `--trozo` y `--linea` cuentan desde cero; los dos primeros valen cero por defecto.
La CLI usa la línea para obtener el ID desde **la misma lectura** y exige que el párrafo
conserve el texto esperado. No usa sus coordenadas para cortar el Markdown. La operación
solo admite un párrafo literal de primer nivel, no vacío y de una línea. Un rechazo no
modifica el documento y la CLI no entrega una salida parcial.

Para conectarlo al escritorio hay que conservar la sesión de lectura, enviar el ID y el
texto original al confirmar la edición, y pasar el resultado al flujo normal de guardado
con detección de conflictos. No es aún edición por tecla, selección entre bloques, IME
ni historial de deshacer del escritorio.
