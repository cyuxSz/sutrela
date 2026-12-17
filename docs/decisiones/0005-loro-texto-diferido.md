# 0005 · Texto de bloque como valor hasta la primera edición

Fecha: 2026-12-12. Estado: aceptada provisionalmente (revisar en L15, colaboración).

Medido con 10 000 párrafos (asignador contador, `cargo run --release -p sutrela-core --example variantes`):

| Esquema Loro | MB |
|---|---|
| A. Árbol + mapa + `LoroText` por bloque | 38,7 |
| B. Árbol + mapa, texto como valor | 17,3 |
| C. Lista movible de mapas + `LoroText` | 35,5 |
| D. Lista movible de `LoroText` | 30,5 |
| E. Un solo `LoroText` + longitudes de bloque | 10,5 |
| F. Solo el árbol (estructura) | 9,0 |

El presupuesto del modelo es ≤ 20 MB con 10 000 bloques. Se elige **B con conversión diferida**: el
texto de cada bloque es un valor y pasa a `LoroText` en su primera edición. Un documento grande
abierto para leer o editar unas pocas partes queda en ~17–20 MB. Se conservan los movimientos de
bloques en el árbol y la fusión carácter a carácter en los bloques editados.

**Limitación conocida:** si dos personas editan **a la vez y por primera vez** el mismo bloque
todavía no convertido, Loro crea dos `LoroText` y gana uno (se pierde la otra edición de ese
bloque). Opciones para L15: convertir al recibir presencia de otro usuario en el bloque, o pasar
al esquema E (texto único estilo Peritext) si la colaboración intensiva lo exige.

El pico transitorio al cargar (~150 MB con el esquema A) también hay que medirlo de nuevo con B.

**Resultado con B diferido** (`--example memoria`, 10 400 bloques):
- Loro: 19,0 MB al cargar y 21,7 MB tras editar 1000 bloques distintos.
- Pico de carga: 88 MB (con el esquema A eran 153 MB).
- Primera edición de un bloque: ~17 µs; las siguientes, ~5 µs.
- Instantánea: 1,1 MB.

**Revisión del 2026-12-12 (con el usuario):** aceptada para avanzar, con un requisito para L15: la
pérdida por primera edición concurrente **no debe poder ocurrir**. Plan: cuando un documento pasa a
compartido (o se abre en una sesión con otros), el dueño convierte en un solo cambio todos los
bloques que aún son valor a `LoroText` antes de sincronizar. A partir de ahí todas las ediciones son
sobre `LoroText` y Loro las fusiona. Los documentos solo locales siguen con el esquema diferido.
Se cubrirá con pruebas de concurrencia (dos réplicas que editan el mismo bloque).

### Prueba local de la preparación (S-G)

La prueba de `sutrela-core` usa una instantánea común, dos réplicas y cambios binarios en memoria.
Comprueba las primeras inserciones simultáneas sobre un párrafo y un bloque anidado: deben conservar
ambos textos, converger en cualquier orden de entrega y no duplicar una actualización repetida.

```sh
cargo test --offline -p sutrela-core primeras_ediciones_offline_convergen_sin_perder_texto
```

La preparación previa existe solo dentro de la prueba: convierte los bloques antes de distribuir la
instantánea. La aplicación sigue usando la conversión diferida. Antes de habilitar colaboración,
falta integrar y guardar esa preparación en la sesión del dueño, definir el transporte y comprobar
reconexiones, permisos y recuperación reales.
