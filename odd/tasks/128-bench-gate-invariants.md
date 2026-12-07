# 128 — el test que impide que el gate de benchmarks vuelva a dormirse

Task 127 le dio a `cam-geom` un bench alimentado por corpus por encima de 1 ms. Hoy nada barato impide que una edición futura vuelva a dejar el gate dormido — un harness que *parece* medir y no mide — sin que nadie corra benchmarks. Esta tarea cierra esa clase de defecto con una prueba estática de los invariantes del harness, verificable en segundos.

Estado: `delivered`.

## Surfaces

- `scripts/tests/bench-gate-invariants.sh` (nuevo test de script; `scripts/tests/` es la superficie de script tests del repositorio).
- `src-tauri/crates/cam-geom/benches/kernel.rs`
- `src-tauri/crates/cam-geom/benches/check_regression.sh`
- `src-tauri/crates/cam-geom/benches/README.md`
- `.github/workflows/ci.yml` (el job que ya ejecuta los script tests; ahí se cablea el nuevo test).

## Specs

- **S1.** Cada `bench_function` declarado en `kernel.rs` tiene un `estimates.json` comprometido en `benches/baselines/criterion/<id del bench con / reemplazado por _>/committed/`. Hoy una línea base faltante solo aparece después de compilar y benchear; el test debe fallar en segundos.
- **S2.** El bench que decide el gate sigue midiendo en o por encima de 1 ms: la media comprometida de `geom_offset_contours_kicad_large_pours_top` es `>= 1.0` ms, de modo que la regla de escala puede clasificarlo como bloqueante. Una optimización que lo baje de 1 ms debe poner este test en rojo.
- **S3.** La regla de escala sigue derivándose del `time:` medido y nunca de una lista de nombres: `check_regression.sh` conserva `INFORMATIVE_MAX_MS=1` y `THRESHOLD_PCT=10`, y no contiene ningún caso especial por bench (ningún id de bench aparece en el script).
- **S4.** La receta de re-pin multi-run documentada en `benches/README.md` sigue funcionando para un bench cuyo directorio `committed/` todavía no existe, porque lo crea — exactamente el caso que mordió en la tarea 127. El test lo verifica de forma estática (la receta/documentación incluye la creación del directorio); si la receta se reduce a un `cp` desnudo sin creación previa, falla.
- **S5.** El test es barato y vive con los script tests, no en el job de benchmarks: corre en segundos, no necesita `cargo bench`, y está cableado donde el proyecto ya ejecuta esos tests (el job de script tests en `.github/workflows/ci.yml`). Se verifica confirmando que el workflow invoca `scripts/tests/bench-gate-invariants.sh`. Si la verificación de cableado no puede hacerse de forma estática y confiable, el test debe al menos existir en `scripts/tests/` y declararse en la convención que ese job ejecuta.

## Tasks

| ID | Tarea | Specs | Ruta | Commit |
|----|-------|-------|------|--------|
| T1 | Escribir el script test que afirma S1, S2 y S3 sobre los artefactos comprometidos. | S1, S2, S3 | `worker` | `a45f664` |
| T2 | Cubrir la receta de re-pin (S4) y cablear el test en el job de script tests del CI (S5). | S4, S5 | `worker` | `3095b60` |
| T3 | Probar que el test puede fallar: romper un invariante a propósito y mostrarlo en rojo, luego volver a verde. | S1-S5 | `worker` | `a45f664` |

## Log

- **L1 (2026-12-06).** Origen: cierre de la tarea 127, entrada `L5`. El verificador independiente propuso un test estático de los invariantes del harness; el padre registró que agregar código después de que la review de ese candidato quedó aprobada y quemada requeriría su propio candidato y review. Se abre como tarea propia en vez de colarlo en 127.
- **L2 (2026-12-06, follow-up del advisory `R2-001`).** La review nativa de esta tarea la aprobó con un
  advisory: `S2` validaba una identidad de bench y un directorio de baseline **hardcodeados** y nunca
  comprobaba que esa identidad estuviera entre los ids derivados de `kernel.rs`, así que tras un renombrado
  del bench de corpus `S2` podía seguir verde contra un baseline viejo mientras **ningún bench vivo quedaba
  cubierto** por el chequeo de escala. Corregido: `CORPUS_MAPPED` se deriva del id en vez de ser un segundo
  nombre hardcodeado, y `S2` falla cerrado si el id ya no está declarado. Evidencia: con
  `CORPUS_ID="geom/does_not_exist"` el test da `9 passed, 1 failed` y exit 1; en el árbol real
  `10 passed, 0 failed` y exit 0. El bloque `S2` anterior no podía detectarlo porque no leía `ids` en
  absoluto, sólo la constante.
- **L3 (2026-12-06, cierre).** Entregado. Se agregó `scripts/tests/bench-gate-invariants.sh` con los cinco
  invariantes (S1–S5): cada `bench_function` de `kernel.rs` con su `estimates.json` comprometido, la media de
  `geom_offset_contours_kicad_large_pours_top` por encima de 1 ms, la regla de escala derivada solo del
  `time:` medido (sin ids de bench en `check_regression.sh`), la receta de re-pin creando `committed/` cuando
  falta, y el cableado en el job `policy`. Se probó la capacidad de fallar (T3): al mover un directorio
  `committed/` a un lado el test dio `8 passed, 2 failed` y exit 1; luego volvió a verde. Sus propias reviews
  produjeron tres follow-ups ya en `master`: `0d8e712` (corregir S3 para exigir los valores activos exactos,
  no subcadenas), `6efe6f3` (S2 falla cerrado si el bench de corpus deja de estar declarado) y `b145592`
  (guardia del bucle de ids de S2 ante una lista derivada vacía). Las tres reviews quedaron aprobadas:
  `review-d2ee543fc40fd83e` (PR #29, donde salió la crítica R3-001 que corrigió `0d8e712`),
  `review-a19c24b3673dde57` (PR #30, advisory R2-001 ya atendido por ese PR) y `review-145afe91ae3d9ebd`
  (PR #31). Nota honesta: la tarea se implementó y se fusionó antes de cerrar su documento; es un retraso de
  registro, no trabajo faltante.
