# 0003 · gpui-kit como base de la interfaz

Fecha: 2026-12-12. Estado: aceptada y confirmada por el usuario (S8 dentro de presupuesto).

- Se usa `gpui-kit = "=0.13.0"` (Apache-2.0, Longbridge), que trae `gpui-pre 0.3.16` (instantánea semanal
  de gpui de Zed), `gpui-base` y `gpui-component` (árbol, pestañas, paleta, temas, tablas, editor
  multilínea con ropey e IME).
- Versión **exacta**; las actualizaciones son un lote aparte.
- Toda la interfaz accede a gpui-kit a través de `ui/ui-kit`, para que un cambio de su API solo
  toque ese crate.
- El editor de gpui-kit es de texto lineal o código: sirve dentro de los bloques (párrafo, código,
  celda), pero el editor por bloques tipo Notion es nuestro (L6-L7).
