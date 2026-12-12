# Reglas para agentes (Claude, Antigravity, OpenCode)

1. **Un lote, un carril.** Trabaja solo en los crates de tu carril (ver `docs/arquitectura.md` §9).
2. **El contrato (`crates/tessera-model`) no se cambia sin nota de decisión** en `docs/decisiones/`.
3. **Núcleo sin interfaz:** `crates/*` nunca depende de gpui ni de `ui/*`. Compruébalo con `cargo xtask arch`.
4. **Pruebas primero:** cada lote empieza con pruebas que fallan y termina con `cargo xtask ci` en verde.
5. **Todo lo que hace el núcleo se puede invocar desde la CLI** (`apps/cli`) para verificarlo sin interfaz.
6. **Presupuesto de memoria:** ≤ 90 MB en reposo y ≤ 130 MB con 10 000 bloques (se mide con `tools/medir`).
7. **Licencias:** solo dependencias permisivas (`deny.toml`). Nada de código de proyectos GPL/AGPL
   (por ejemplo, Zenkai). Código MIT de terceros (por ejemplo, quiet.md) solo con su aviso de copyright
   en `THIRD_PARTY.md`.
8. **Sin atribución de IA** en commits, PR, issues ni comentarios.
9. Responde y documenta en español.
