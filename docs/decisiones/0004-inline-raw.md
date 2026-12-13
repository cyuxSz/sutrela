# 0004 · `Inline::Raw` en el contrato

Fecha: 2026-12-12. Estado: aceptada (contrato v0, todavía en borrador).

`sutrela-md` necesita conservar sin pérdidas la sintaxis en línea que no modelamos: HTML en línea,
imágenes dentro de un párrafo y referencias a notas al pie. Se añade `Inline::Raw { markdown }`, el
equivalente en línea de `BlockKind::Raw`. Mientras el contrato siga en v0 no se sube `CONTRACT_VERSION`.
