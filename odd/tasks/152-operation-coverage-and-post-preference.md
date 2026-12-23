# 152 — Cobertura de operaciones y preferencia de post

Estado: `delivered` — T1–T3 y la corrección R2-1 entregadas y fusionadas en `baa65fb` (PR #88). Documentación únicamente: esta ficha registra el trabajo, no toca código.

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
- **L8 (revisión nativa del candidato de la rama, `review-1d105e6084ce080c`).** Revisión del candidato de rama, tier alto: aprobada. El linaje anterior (`review-ea189dc2e01298f3`) había levantado R2-1, corregido en `0443cad`, y sigue pendiente por un binding rechazado del validador dirigido (el mismo callejón sin salida que O17, con decisión del mantenedor abierta). Fusionada como `baa65fb` (PR #88), CI verde.
- **L9 (pendientes R2-002 y R3-001 corregidos, `b6688ee` y `2c69d1d`).** Los dos hallazgos no bloqueantes de `## Pendiente` quedan corregidos. R2-002 en `b6688ee`: la rama `Some(row)` de `every_operation_resolves_to_the_matrix_row_its_own_serde_tag_names` afirma que la fila resuelta está en `OPERATION_REQUIREMENTS`; `cargo test -p cam-app --test toolpath_authoring` → 38 passed. R3-001 en `2c69d1d`: ante un post guardado rechazado el rechazo sigue visible, se abre el selector, la elección se persiste y la escritura se reintenta una vez; cancelar conserva el error y un segundo fallo se propaga (sin bucle); `pnpm vitest run src/routes/workbench/page.test.ts` → 47 passed. Documentación únicamente: esta ficha registra los commits, no los repite.

## Hallazgos de la revisión

Hallazgos no bloqueantes de la revisión. Citas verbatim; el estado de cada uno se anota bajo su cita.

- **R2-002 (legibilidad, `src-tauri/crates/cam-app/tests/toolpath_authoring.rs:1065-1074`):**
  > The new row-wiring test computes `named_by_the_matrix` but only uses it in the `None` branch; for `Some(row)` it never asserts that the resolved row appears in `OPERATION_REQUIREMENTS`. A future operation wired in src-tauri/crates/cam-app/src/authoring.rs:586-592 with a row constant omitted from the published matrix would still pass this test, despite the macro comment claiming the guard and published matrix cannot disagree.

  **Resuelto en `b6688ee`** («test(app): assert the resolved row is held by the published matrix»): la rama `Some(row)` ahora afirma que la fila resuelta está en `OPERATION_REQUIREMENTS`. Evidencia: `cargo test -p cam-app --test toolpath_authoring` → 38 passed.
- **R3-001 (fiabilidad, `src/routes/workbench/+page.svelte:415-424`):**
  > With a stale or unusable stored post path, the handler provides no in-flow way to select a replacement: it reuses the stored value and suppresses the .pp picker, so a backend rejection of that path cannot be recovered from Export G-code.

  **Resuelto en `2c69d1d`** («fix(workbench): recover from a rejected stored post on export»): ante un post guardado rechazado, el rechazo sigue visible, se abre el selector, la elección se persiste y la escritura se reintenta una vez; cancelar conserva el error y un segundo fallo se propaga (sin bucle). Evidencia: `pnpm vitest run src/routes/workbench/page.test.ts` → 47 passed.

R2-001 (el estado de la ficha y del índice) queda resuelto con esta actualización.

## Linajes nativos pendientes

Dos linajes de revisión nativa no pueden avanzar. Quedan pendientes, documentados igual que O17.

- **`review-ea189dc2e01298f3`** (tier alto, 323 líneas originales): levantó el hallazgo CRITICAL de corrección **R2-1**, corregido en `0443cad`. Está atascado en `correction_required` porque el único paso ofrecido es un validador dirigido cuyo slot de entrada (`provider_targeted_validator`, `artifact_path_or_stdin`) necesita el resultado crudo del validador, que la ruta del host Pi no puede producir; el binding enviado a la fachada fue rechazado por un hash que no coincide.
- **`review-20a5715c1a507af5`** (tier alto, 240 líneas originales): levantó dos hallazgos CRITICAL sobre la lógica de post-recuperación, corregidos en `c09190f`; atascado de la misma forma.

Un reclaim (`reset`) del primero fue autorizado por el mantenedor e intentado; devolvió `native-operation-failed` con `mutation_outcome: unknown`, y un status posterior mostró la autoridad todavía presente e intacta, así que no se repitió.

Un preflight de `repair` informó `repaired: false`, `compact_authority: immutable-untouched` y una evaluación de reparación `unsupported`: no hay autoridad dañada que reparar.

Estado: ambos linajes siguen pendientes. Terminarlos requiere el modo `--execute` del validador expuesto por la fachada.
