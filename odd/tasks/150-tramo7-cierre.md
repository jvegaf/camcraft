# 150 — Tramo 7: cierre, la ventana ve lo que el motor sabe (O34)

Una ola del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.8), **2 gaps
`G-JOB-16`/`G-DOC-11`**, declarada 500–750 líneas en 2 slices. Es el final de la cadena que `06` §5.11 llama
la más larga del set (`G-DOC-11 ← dominio 04 y G-DOC-02`), y `G-JOB-16` ↔ `G-DOC-11` son las dos mitades del
mismo cable: que la ventana simule el mismo `MoveStream` que emite y publique la malla de la superficie
mecanizada.

## Surfaces

- `src-tauri/src/` — registro IPC, el comando de la malla y `cam_output`
- `src-tauri/crates/cam-app/` — lo que compone la simulación del documento
- `src-tauri/crates/cam-sim/` — el simulador del `MoveStream`
- `src-tauri/crates/cam-view/` — la malla y la escena
- `src-tauri/Cargo.toml` — enlazar `cam-view` y `cam-sim` en el host
- `src/` — la superficie de la ventana que muestra la simulación / vista 3D
- `docs/`, `odd/tasks/150-*.md`, `odd/tasks/INDEX.md`

## Specs

Cada criterio es **verbatim** del roadmap; el origen es la línea citada.

- **S1 · `G-JOB-16`** — «La simulación y `cam_program` parten del mismo `MoveStream`: cambiar un avance en el documento cambia el tiempo simulado y el texto emitido en la misma proporción.» (`07:669-692`)
- **S2 · `G-DOC-11`** — «La ventana Tauri enlaza `cam-view` y `cam-sim` y publica un comando que devuelve la malla de la superficie simulada del documento abierto; con un documento de `fixtures/` la malla tiene más de cero triángulos y `cam_output` deja de responder `NotAvailableInBuild` para simulación.» (`07:669-692`)

## Tasks

- **T1 · O34, S1–S2** — Simulación y vista 3D en el host: la ventana simula el mismo `MoveStream` que
  emite y publica la malla de la superficie simulada del documento abierto. **Riesgo item 5**
  (`G-JOB-16`). Depende de O13, O18 y O20, todas ya en `master`. 2 slices. Route: writer. Commit: sí.
  Desbloquea el cierre de C-DOC-29, C-DOC-34 y C-JOB-26, y la fila `Experimental > 3D Area` de `08` §5.3.

## Log

- **L1** — «vale» (2026-12-17), tras publicar el Tramo 6 (PR #76, `master` `c96fec6`): el humano autorizó
  publicar y arrancar el Tramo 7.
- **L2** — Puerta A ya resuelta (ficha 143): la ventana del producto es el host Tauri, así que O34 se
  programa sin condición y `G-DOC-11` se cierra enlazando `cam-view` y `cam-sim` en el host.
- **L3** — Rama `feat/150-tramo7-cierre` sobre `origin/master` (`c96fec6`); ficha 150 y fila en
  `odd/tasks/INDEX.md`.
