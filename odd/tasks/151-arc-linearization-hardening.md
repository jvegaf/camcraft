# 151 — Endurecer la linearización de arcos en cam-post

Estado: `delivered` — T1 y T2 entregadas en `9326a15` y mergeadas en `ef3e27c` (PR #86). Dos hallazgos **no bloqueantes** de la revisión nativa `review-74a1df59b58ea45c` (PR #85, linearización de arcos en `cam-post`): un fallback que oculta una resolución inválida y una expansión que no acota la memoria pico. Documentación únicamente: esta ficha registra el trabajo, no toca código.

## Specs

Los dos hallazgos son **no bloqueantes** y la revisión que los produjo está **aprobada**: el candidato no se reabre, este documento registra el trabajo posterior. Cada claim va **verbatim** en inglés (la lente, la severidad y la ubicación son de la revisión); la consecuencia en español es lectura propia.

- **S1 · `R2-001`** (lens readability, severity WARNING, `src-tauri/crates/cam-post/src/emit.rs:881-884`).
  Claim verbatim:
  > The zero-step fallback in `linearize_arc` silently turns a degenerate or invalid resolution into one straight feed move. The parser rejects `ARC_LINEARIZATION = 0`, but `PostProcessor.arc_linearization` is a public field, so direct construction with `Some(0)` compiles and emits a single feed while reporting success instead of making the invalid state visible.

  Consecuencia: el valor imposible no entra por el parser sino por la construcción directa del `PostProcessor`, y en vez de rechazarse se emite un único movimiento de avance como si la linearización hubiera funcionado; el estado inválido queda invisible y el éxito reportado miente.
- **S2 · `R2-002`** (lens readability, severity WARNING, `src-tauri/crates/cam-post/src/emit.rs:296-303`).
  Claim verbatim:
  > The linearization expansion is materialized for the whole segment before dispatch, so the per-arc maximum of 4096 does not bound peak memory. A segment with many arcs at the accepted maximum produces a Vec proportional to arcs times steps before any output is written, which is a hidden workload cliff for posts that enable this option.

  Consecuencia: el techo de 4096 por arco no acota la memoria pico del segmento; con muchos arcos al máximo se materializa un `Vec` proporcional a arcos × pasos antes de escribir la primera salida, así que habilitar la opción puede disparar el consumo sin un límite efectivo.

**Fuera de alcance.** `R3-001` (lens reliability, severity CRITICAL) fue **refutado** por el refuter: no forma parte de este trabajo y no se le crea tarea.

## Tasks

- **T1 · S1** — Hacer visible la resolución inválida: un `Some(0)` construido directamente no puede terminar en un feed silencioso con éxito reportado (rechazo o normalización explícita), con test que fije el estado inválido. Route: writer (`cam-post`). Commit: `9326a15`.
- **T2 · S2** — Acotar la memoria pico de la expansión: no materializar el segmento entero antes del dispatch, o acotar el total y no sólo el máximo por arco, con test o medición que cubra muchos arcos al máximo aceptado. Route: writer (`cam-post`). Commit: `9326a15`.

## Log

- **L1 (pedido original, verbatim).** «Open one new ODD task document for two non-blocking findings of a native review, and register it in the index.»
- **L2 (origen).** Revisión nativa `review-74a1df59b58ea45c` sobre el rango commiteado `b34c5fffd1b12f0552dee925e57bf60d1e28af72..3df8493a17e096a3c2e8f072097f37a9cb4295cc` (PR #85, arc linearization), **aprobada con hallazgos no bloqueantes**. El alcance de esta ficha son `R2-001` y `R2-002`; `R3-001` quedó refutado y no genera trabajo.
- **L3 (apertura, 2026-12-22).** Ficha 151 creada y fila sumada a `odd/tasks/INDEX.md` con estado `open` y último commit `—`. Sin commit todavía; sólo documentación.
- **L4 (T1 · S1, writer).** Elegido el rechazo explícito: `arc_linearization == Some(0)` ahora devuelve `EmitError::ArcLinearizationZero` desde `emit()` y el fallback de cero pasos se retiró de `linearize_arc`, así el estado inválido construido directamente ya no puede terminar en un único feed con éxito. Es el arreglo más pequeño que hace visible el valor imposible sin tocar resoluciones válidas (`1..=4096`). Test nuevo `a_zero_step_resolution_set_directly_is_refused_instead_of_emitting_one_feed` en `src-tauri/crates/cam-post/tests/arc_linearization.rs`.
  - RED: `cargo test -p cam-post --test arc_linearization a_zero_step_resolution_set_directly_is_refused_instead_of_emitting_one_feed` → falla con `Emitted { text: "( test )\r\nG01X10.0000Y0.0000\r\nM30\r\n", lines: 3, blocks: 3 }` en lugar del error esperado.
  - GREEN: el mismo comando → `test result: ok. 1 passed; 0 failed`.
  - Suite enfocada: `cargo test -p cam-post` → todas las suites verdes (7+7+29+4+6+4+20+1+3+4 tests, 0 fallos).
  - Archivos: `src-tauri/crates/cam-post/src/emit.rs`, `src-tauri/crates/cam-post/tests/arc_linearization.rs`.
- **L5 (T2 · S2, writer).** Elegido el streaming: `LinearizedMoves` expande cada arco a sus cuerdas cuando el dispatch lo alcanza, en un único buffer reutilizado entre arcos, así la memoria pico es la de un arco (≤ `ARC_LINEARIZATION_MAX` movimientos) y no arcos × pasos. Es el arreglo más pequeño que hace real el límite sin cambiar la salida: la secuencia de movimientos es la misma, byte a byte, para toda entrada válida. `linearize_moves` (que materializaba el segmento entero antes del dispatch) desaparece, y `linearize_arc` ahora escribe en un buffer provisto en vez de devolver un `Vec` nuevo. Test nuevo `a_segment_of_many_arcs_at_the_maximum_does_not_materialize_arcs_times_steps` en `src-tauri/crates/cam-post/tests/arc_linearization_memory.rs`: un segmento de 32 círculos completos a 4096 pasos, medido con un allocador global de seguimiento que registra el pico de bytes vivos durante `emit()`. La cota es `2 × texto + 2 × un arco`: un `String` en crecimiento nunca retiene más de ~2× su longitud, y dos arcos son la holgura del buffer de streaming; materializar el segmento necesitaría los 32 arcos a la vez.
  - RED: `cargo test -p cam-post --test arc_linearization_memory` → falla con `peak heap was 8391314 bytes for 32 arcs at 4096 steps (text 1643919 bytes, one arc 196608 bytes)`; la cota final es 3681054.
  - GREEN: el mismo comando → `test result: ok. 1 passed; 0 failed`, con pico 2296466 bytes (1,6× por debajo de la cota).
  - Suite enfocada: `cargo test -p cam-post` → todas las suites verdes (7+7+1+29+4+6+4+20+1+3+4 tests, 0 fallos), incluidos los tests de arcos y linearización sin cambios, que fijan la salida exacta.
  - Archivos: `src-tauri/crates/cam-post/src/emit.rs`, `src-tauri/crates/cam-post/tests/arc_linearization_memory.rs`.
- **L6 (entrega).** Entregada en `9326a15` y mergeada como `ef3e27c` (PR #86). CI verde (changes, frontend, gate, policy, rust-a, rust-b, GitGuardian; bench/parity/perf saltados). Evaluación previa a la entrega del rango commiteado: riesgo medio, `reviewDue` false (por debajo del presupuesto).
  - T1: un `Some(0)` construido directamente ahora se rechaza en vez de emitir un feed silencioso.
  - T2: la expansión de arcos hace streaming con memoria pico acotada por arco, no arcos × pasos.
