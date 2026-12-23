# 152 — Cobertura de operaciones y preferencia de post

Estado: `open` — tres ítems declarados pendientes en la ficha 129 (`## Pendiente`) y todavía vivos en el árbol: la cobertura del test de propiedad de `Operation`, las filas de `Consumes` compartidas y la preferencia de post-procesador. Documentación únicamente: esta ficha registra el trabajo, no toca código.

## Specs

Los tres ítems salen del `## Pendiente` de [`129-pcb-workflow-spine.md`](129-pcb-workflow-spine.md). Las citas van **verbatim**; los requisitos no se resumen ni se amplían.

- **S1 · cobertura de `Operation` derivada.** Cita verbatim de 129:
  > `every_operation()` (`tests/toolpath_authoring.rs`) está escrito a mano: una variante nueva del modelo deja de estar cubierta por el test de propiedad sin que nada avise. El compilador sí la ve en `consumes`.

  Evidencia: `src-tauri/crates/cam-app/tests/toolpath_authoring.rs:1020`. Requisito: agregar una variante a `Operation` debe fallar al compilar o fallar un test sin que nadie se acuerde de editar una lista.
- **S2 · filas compartidas.** Cita verbatim de 129:
  > Mal-conectar una variante nueva a una fila que hoy comparte `Consumes::Contour` (isolation/non_copper_clear/cutout) es invisible para el compilador y para el test de acuerdo hasta que esas filas diverjan.

  Evidencia: `src-tauri/crates/cam-app/src/authoring.rs:545-588` (ISOLATION, NON_COPPER_CLEAR, CUTOUT y PANELIZE consumen `Consumes::Contour`). Requisito: mal-conectar una variante a una fila compartida queda atrapado por el compilador o por un test.
- **S3 · preferencia de post.** Cita verbatim de 129:
  > El post-procesador se vuelve a pedir en cada exportación: no hay preferencia guardada. Funcionalidad nueva, no defecto.

  Requisito: el post elegido se recuerda y la siguiente exportación o sesión lo reutiliza sin volver a preguntar; una elección explícita sigue ganando.

## Tasks

- **T1 · S1** — Derivar la cobertura de `Operation` del modelo: una variante nueva falla al compilar o rompe un test sin editar una lista a mano. Route: writer. Commit: `1b712b5`.
- **T2 · S2** — Hacer que mal-conectar una variante a una fila compartida de `Consumes` lo atrape el compilador o un test. Route: writer. Commit: `163714f`.
- **T3 · S3** — Guardar el post-procesador elegido y reutilizarlo en la exportación siguiente, con la elección explícita prevaleciendo. Route: writer. Commit: `630e52c`.

## Log

- **L1 (pedido original, verbatim).** «ahora vamos con la de la 129»
- **L2 (decisión de alcance, verbatim).** «Los tres, incluida la preferencia de post»
- **L3 (origen).** Los tres ítems vienen del `## Pendiente` de [`129-pcb-workflow-spine.md`](129-pcb-workflow-spine.md) y siguen vivos en el árbol. Ficha 152 creada y fila sumada a `odd/tasks/INDEX.md` con estado `open` y último commit `—`. Sin commit todavía; sólo documentación.
- **L4 (T1 · S1, `1b712b5`).** `every_operation()` pasa a ser una sola lista macro que además genera un `match` exhaustivo sobre `Operation` sin comodín: quitar una variante de la lista es ahora un error de compilación (E0004), sin editar nada a mano. Evidencia: `cargo test -p cam-app --test toolpath_authoring` → 37 passed. Archivo: `src-tauri/crates/cam-app/tests/toolpath_authoring.rs`.
- **L5 (T2 · S2, `163714f`).** `operation_rows!` genera `consumes` junto con un testigo `const` que compara la fila de cada brazo con la de la propia variante: cablear Cutout a ISOLATION ya no compila (E0080, «Cutout is wired to a matrix row that is not its own»). Comportamiento sin cambios. Evidencia: `cargo test -p cam-app` verde. Archivo: `src-tauri/crates/cam-app/src/authoring.rs`.
- **L6 (T3 · S3, `630e52c`).** `handleExportGcode` escribe con el `postProcessorPath` guardado y sólo abre el selector cuando no hay ninguno; el post elegido en la exportación se persiste y una elección explícita en el selector sigue ganando. Evidencia: `pnpm vitest run src/routes/workbench/page.test.ts` → 44 passed. Archivos: `src/routes/workbench/+page.svelte`, `src/routes/workbench/page.test.ts`, `docs/api/tauri-ipc.md`.
- **L7 (revisión nativa del candidato, `review-ea189dc2e01298f3`).** Revisión de la rama candidata, tier alto, 323 líneas. Un hallazgo de corrección **R2-1** (legibilidad, CRITICAL): el testigo `const` solo comparaba la fila con una etiqueta literal escrita a mano, así que una mentira consistente compilaba y pasaba el test de acuerdo. Corregido en `0443cad` (63 inserciones, 52 borrados): `operation_row()` y un test que compara la fila de cada variante con su etiqueta serde; `cargo test -p cam-app --test toolpath_authoring` → 38 passed. Hallazgos no bloqueantes anotados: **R2-2**, **R2-3** y **R3-001**. El slot del validador dirigido sigue bloqueado por un hash de binding rechazado (el mismo callejón sin salida que O17), pendiente de una decisión del mantenedor.
