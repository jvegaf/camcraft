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

- **L4 — Cierre de O34 (`e96908d`), S1–S2. ROADMAP COMPLETO EN CÓDIGO: 34 olas.**
  S1: `assembled_stream` es el recorrido de generación existente extraído, así el emisor del programa y la
  simulación comparten **un** `MoveStream`; un test cambia un avance en el documento y prueba que el tiempo
  publicado del programa y el de la simulación se mueven en la misma proporción. S2: el crate de escritorio
  enlaza `cam-sim` y `cam-view`, barre ese stream sobre el stock del documento abierto, lo proyecta a malla y
  la publica por IPC como DTO serializable (vértices con posición de pantalla y profundidad, triángulos,
  conteos); `cam_output` deja de responder `NotAvailableInBuild` para simulación (`NotRunYet` sin documento,
  `Ran` con el resumen de la malla) y su pin se actualizó deliberadamente. La ventana lo muestra: `3D Area`
  en la pestaña View abre la ventana de simulación que invoca el comando, muestra conteos y tiempo y pinta
  los triángulos proyectados, con rechazo, refresco y cierre. Con `fixtures/corpus/kicad-2l-simple`
  importado, la malla tiene más de cero triángulos, **aserción** y no impresión.
  **La revisión nativa encontró dos críticos, ambos reales y corregidos**: (1) la simulación sostenía el
  mutex global durante generación, barrido, mallado y proyección (ahora clona el documento bajo el lock, lo
  suelta, y trabaja fuera; test con `try_lock()`); (2) la ventana no secuenciaba peticiones y una respuesta
  vieja podía pisar una nueva (ahora guardia de generación; test con respuestas fuera de orden).
  `cargo test --workspace` verde (234 en el host), `pnpm vitest` 669, lint y check limpios.
  **El linaje `review-5681981ad69cdeea` queda en `correction_required`**: el validador dirigido se reofrece
  por STATUS pero el binding que envío se rechaza por desajuste de hash, y tras varios intentos el padre
  deja de adivinar el byte en vez de forzar un veredicto. Código y corrección commiteados; autoridad pendiente
  del mantenedor, como O17.
- **L5 — Cierre documental del Tramo 7.** 89 citas de símbolo re-ancladas (sólo los números; el gate estricto
  vuelve a 0 misses con 371 matched). Documentados `cam_simulation` y su DTO, los estados nuevos de
  `cam_output` en `docs/api/tauri-ipc.md`, la superficie real de simulación en las páginas de simulation-preview
  (se quitaron las afirmaciones de que la ventana no simulaba), las dependencias nuevas del host en la página
  de contenedores, y la fila `Experimental > 3D Area` como `parcial` (cámara fija, sin órbita). Gates: citas
  strict 0 misses, docs 262 archivos, deuda 11 filas. **Tramo 7 completo en código y documentado; sin publicar.**
