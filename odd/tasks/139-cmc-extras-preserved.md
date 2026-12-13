# 139 — El `.cmc` deja de perder lo que no entiende (O2 · G-DOC-10)

Ola O2 del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.1). Hoy
`DocumentFile` ya transporta sus `extras` y `write_atomically` los reescribe, pero
`load_document` los descarta y `save_document` construye un `DocumentFile` con
`extras: BTreeMap::new()` (`src-tauri/crates/cam-store/src/document.rs:156`). Abrir y guardar un
`.cmc` desde la ventana borra toda entrada del ZIP que este build no interprete: es pérdida de datos
del usuario, y es el único gap del set que no es deuda de paridad.

## Surfaces

- `src-tauri/crates/cam-store/src/document.rs`, `src-tauri/crates/cam-store/tests/document.rs`
- `src-tauri/src/lib.rs` (el estado, los tres sitios que escriben el par y dos tests)
- `src-tauri/src/program.rs` (una línea del helper de test `runtime_with`)
- `docs/features/document-workspace/data.md`
- re-anclaje mecánico de las citas `src-tauri/src/lib.rs:NNN` que el corrimiento movió, en las páginas
  de `docs/`
- `odd/tasks/139-cmc-extras-preserved.md`, `odd/tasks/INDEX.md`

## Specs

- **S1** — Abrir un `.cmc`, añadirle una entrada extra al ZIP, abrirlo y guardarlo desde la ventana
  conserva esa entrada **byte a byte**. Origen: criterio de salida de `G-DOC-10`
  (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.1 O2).
- **S2** — El test parte de un archivo con `assets/logo.png` dentro y compara los bytes después del
  ciclo completo **por los comandos IPC**, no por la API interna. Origen: el mismo criterio de salida.
- **S3** — La garantía de `docs/features/document-workspace/data.md:43`, que hoy promete una
  conservación que el camino de producción no cumple, se corrige en el mismo cambio: el documento no
  puede prometer más de lo que el código hace, ni menos una vez arreglado.
- **S4** — No se pierde ninguna garantía existente: un documento inválido nunca llega al disco (el
  `validate()` previo de `save_document`), la escritura sigue siendo atómica y los extras no se
  reinterpretan ni se reordenan en contenido.

## Tasks

- **T1** — Writer: que el ciclo abrir→guardar transporte los extras, con el test de S2 en el camino
  IPC y la corrección de S3. Surfaces: `src-tauri/crates/cam-store/src/document.rs`,
  `src-tauri/crates/cam-store/tests/document.rs`, `src-tauri/src/lib.rs`,
  `src-tauri/src/program.rs` (sólo el helper de test `runtime_with`, L3),
  `docs/features/document-workspace/data.md`. Route: writer. Commit: sí (unit propio, Risk item 1).

## Log

- **L1** — «haremos todo, elige tu el mejor orden» (2026-12-12), tras pedir el estado de Engram y
  ODD. Autoriza ejecutar las 34 olas del roadmap de la ficha 138 en el orden que el orquestador
  elija; el elegido es Tramo 0 (O2 y O1 en paralelo), luego tramos 1→7.
- **L2** — Por qué O2 primero, en palabras del propio roadmap (§9): es la ola más pequeña del plan, no
  depende de nada, y es la única del set que arregla pérdida de datos del usuario en vez de deuda de
  paridad. S6 no la toca: se paga igual con visor que con autoría.
- **L3** — Ampliación de surfaces (decisión del orquestador, a pedido del writer): se agrega
  `src-tauri/src/program.rs`, donde vive el helper de test `runtime_with` que construye un
  `RuntimeState` literal y tiene que nombrar el campo nuevo. La alternativa era que
  `save_document_impl` releyera los extras del archivo abierto al guardar: eso reinterpreta el disco en
  el momento de escribir, pierde los extras cuando la fuente ya no parsea y los pierde siempre en
  «guardar como» sobre una ruta sin archivo legible — justo la dependencia que esta ola viene a
  eliminar. La otra (mover los extras a `cam_app::AppState`) arrastra el cambio a una crate que no
  tiene nada que ver con el formato del `.cmc`. Se concede la línea de test.
- **L4** — Entrega en curso: el cambio se parte en dos commits por una razón de revisión, no de
  estilo — la review nativa lo rechazó completo con `lens_context_budget_exceeded`, porque el
  re-anclaje mecánico de citas (~700 líneas de dígitos en 32 páginas) no cabe junto al código en el
  presupuesto de contexto del revisor. **Commit A (`63262e3`, 315 líneas)**: el comportamiento, sus
  dos tests y `data.md` — es el candidato que la review nativa juzga. **Commit B (`a9d22b6`)**: el
  barrido de citas, sin prosa tocada (verificable con `--numstat` 1:1 por página y diff sólo-dígitos).
- **L5** — El gate de registros estaba **rojo en `master` antes de esta ficha**: 137 y 138 no tenían
  `## Surfaces`. Se agregó la sección a las dos (y a esta y a la 140), así el gate queda verde en vez
  de sumar dos problemas más a los dos que ya había.
- **L6** — Review nativo **aprobado** (`review-544c435864ab91b3`, autoridad quemada) sobre `63262e3`
  aislado en un worktree propio, con las lentes `risk` y `reliability`. `assess` lo había clasificado
  medium con `reviewDue: false`; **el orquestador escaló el item 1** igual: un cambio que gobierna cómo
  se escribe cada `.cmc` a disco no se entrega con el beneficio de la duda por tamaño. El revisor dejó
  un hallazgo no bloqueante, `R3-001`: el ida y vuelta estaba probado, las transiciones de estado no —
  una regresión que dejara extras rancios copiaría las entradas de un archivo dentro de otro en
  silencio. Cerrado en `89c2603` con cuatro aserciones por el mismo camino IPC (abrir sin extras limpia
  los previos, documento nuevo limpia el par, import prístino limpia el par, guardado rechazado
  conserva las entradas para el siguiente válido). Las cuatro ya se cumplían: son pins, dicho así.
