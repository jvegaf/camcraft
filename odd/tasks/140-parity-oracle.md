# 140 — El oráculo de operaciones contra el baseline (O1 · G-JOB-18)

Ola O1 del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.1). Los seis
goldens de `fixtures/baseline/*.json` ya traen, por board, `operations.{isolation,drill}` con
`moves`, `cut_moves`, `travel_moves` y `path_mm`, y los `operation_parameters` con los que se
midieron. Hoy esa comparación corre **fuera** de `scripts/check.sh` (§7.1), así que una regresión de
operación no tiene nombre hasta que alguien corre el arnés a mano. Esta ola mete la mitad barata
dentro de la suite: es el único gap cuya ausencia debilita a todos los demás (`06` §5.10).

## Surfaces

- `src-tauri/crates/cam-app/tests/parity_operations.rs` (nuevo)
- `src-tauri/crates/cam-app/Cargo.toml` (una línea de `[dev-dependencies]`), `Cargo.lock`
- `odd/tasks/140-parity-oracle.md`, `odd/tasks/INDEX.md`

## Specs

- **S1** — Los seis boards del corpus comparan `moves`, `cut_moves`, `travel_moves` y `path_mm` de
  aislamiento y taladrado contra `fixtures/baseline/*.json`, y una divergencia **nombra board,
  operación y métrica**. Origen: criterio de salida de `G-JOB-18`.
- **S2** — Corre en la suite y sin entorno FlatCAM: los goldens están commiteados
  (`fixtures/baseline/kicad-2l-simple.json:1`). Origen: la ola declara «no necesita el entorno de
  FlatCAM para correr».
- **S3** — No se toca ninguna operación ni ningún golden para poner el test en verde: el oráculo
  informa, no corrige. Si la medición de hoy no coincide con el golden, se registra como divergencia
  nombrada por board, operación y métrica; lo que no se hace es cambiar el número medido ni el
  esperado para que cierre.
- **S4** — La prueba es sensible a su regresión: cambiar `moves`, `cut_moves`, `travel_moves` o
  `path_mm` de cualquiera de las dos operaciones de cualquiera de los seis boards hace fallar el test
  nombrando ese board, esa operación y esa métrica. Se observa en RED antes de escribir el verde.

## Tasks

- **T1** — Writer: el test de paridad de operaciones contra los goldens, con el arnés que reusa los
  parámetros registrados en el propio golden, y la evidencia RED/GREEN de S4. Surfaces:
  `src-tauri/crates/cam-app/tests/` (archivo nuevo `parity_operations.rs`),
  `src-tauri/crates/cam-app/Cargo.toml` (una línea de `[dev-dependencies]`: `cam-import.workspace`,
  aprobada en L3). Route: writer. Commit: sí.

## Log

- **L1** — «haremos todo, elige tu el mejor orden» (2026-12-12), tras pedir el estado de Engram y
  ODD. Autoriza ejecutar las 34 olas del roadmap de la ficha 138 en el orden que el orquestador
  elija; el elegido es Tramo 0 (O2 y O1 en paralelo), luego tramos 1→7.
- **L2** — Decisión del orquestador sobre la **Puerta B** (§6.2): se toma el valor por defecto del
  roadmap — no se mete la medición del corpus (`scripts/parity/run.sh`) ni la de FlatCAM
  (`scripts/baseline/run.sh`) dentro de `scripts/check.sh`, porque cuesta minutos y CI no tiene
  entorno FlatCAM. O1 paga la mitad barata dentro de la suite; el riesgo declarado (§7.1) queda
  aceptado y no se reabre sin que el humano lo pida.
- **L3** — Dos hechos que la implementación estableció antes de escribir y que cambian el plan:
  (a) **los goldens son de FlatCAM**, no nuestros (`environment.flatcam 1.3.6` / `python 3.14.4` /
  `shapely 2.2.0` en los seis, escritos por `scripts/baseline/` y comparados sólo por
  `compare.py`, fuera del gate). Por eso la regla de S3 es la de columnas pinneadas: se pinnea la
  medición de Camcraft de hoy **y** la columna de FlatCAM que el archivo ya trae, se falla cuando
  cualquiera de las dos se mueve y se imprime siempre el delta por board/operación/métrica.
  (b) **`cam-app` no puede parsear el corpus**: sus tests sólo ven sus propias dependencias
  (`cam-gerber` ausente del grafo, `cam-excellon` sólo transitiva), y no hay `Document` commiteado
  para el corpus. Decisión del orquestador: se agrega **una** línea de `[dev-dependencies]`
  `cam-import.workspace = true` y el test mide por `cam_app::generate`, que es el camino del producto;
  se descartó medir por `cam-gerber`+`cam-excellon` directo (duplica la receta privada de
  `cam-import`), mover el test a `cam-cli`, y reducirlo a comparar constantes contra constantes (eso
  no puede fallar ante una regresión de operación: satisface la letra de S4 y traiciona S1).
- **L4** — Hallazgo de L3 que el roadmap no tenía: dos parámetros del golden **no son expresables por
  la API pública** — `isolation.z_move` (2.0 en el golden; `cam_app::generate` fija
  `DEFAULT_SAFE_Z_MM = 5.0` y `cam_model::Board` no tiene safe-Z, `cam-app/src/generate.rs:391`) y
  `drill.toolchange_z` (30.0; no existe altura de cambio de herramienta en `cam_model`/`cam-move`).
  Ninguno afecta las cuatro métricas comparadas (son alturas de rápido y de cambio, no conteos ni
  longitud XY), así que no se inventó sustituto; queda anotado como divergencia de documento para el
  Tramo 3, que es donde el programa emitido se toca.
- **L5** — Lo que el oráculo encontró el día que nació, que es su razón de existir: **el aislamiento no
  tiene número en ninguno de los seis boards.** Tres se caen en el lector (`kicad-4l-pours`,
  `substitute-eagle`, `substitute-easyeda`: el lector rechaza `top.gbr`, que es `G-IMP-*` del Tramo 1) y
  tres en la operación (`kicad-2l-simple`: el arreglo es más fino que la tolerancia y queda pinneado a
  19 movimientos, la negativa sub-piso que registraron 118/121; `kicad-large-pours`: el corte barrido
  anti-gouge se niega; `substitute-altium`: arco degenerado con vértices consecutivos coincidentes). El
  taladrado se mide en dos boards y en los otros cuatro falta el slot (`C-JOB-29` / `G-JOB-13`). Donde
  las dos columnas tienen número, **el conteo de corte coincide exacto con FlatCAM**
  (`kicad-large-pours` 251/251, `substitute-easyeda` 165/165) y lo que difiere es estructural: 2 rápidos
  por agujero y `path_mm` al 27–30 % del de FlatCAM (su `path_mm` suma también el rápido). Conclusión de
  producto, no de arnés: el Tramo 1 no puede cerrar sus criterios de importación y el Tramo 3 no puede
  comparar el programa mientras el aislamiento no mida en un solo board del corpus.
- **L6** — Coste y decisión: el target `cargo test -p cam-app --test parity_operations` cuesta
  **156–159 s** de test (una sola medición compartida por los dos tests, vía `OnceLock`; tres corridas
  dieron números idénticos, así que es determinista). Se acepta en la suite: el repositorio ya convive
  con `cargo test -p cam-geom --test parity` en 262–281 s (ficha 127), y un oráculo que no corre no
  cumple S1. Si el humano encuentra el gate demasiado lento, la salida no es borrarlo sino moverlo a un
  paso explícito de `scripts/check.sh` con `#[ignore]`, y eso se decide con el número a la vista.
- **L7** — Las filas «veredicto» pinnean el mensaje de error **verbatim**: cambiar el fraseo de
  `GenerateError` hace fallar el test. Es deliberado — un cambio de estado tiene que ser un diff
  revisado — y está dicho para que nadie lo lea como fragilidad.
- **L8** — Entrega: `d35907c`, **1.056 líneas autoradas en un test nuevo** (965 el arnés, más la línea
  de `dev-dependencies` y su `Cargo.lock`), muy por encima del slice de ~400 y por encima de las
  150–300 que el roadmap estimó. La causa no es adorno: S4 exige probar los 48 casos
  board×operación×métrica, y la tabla de dos columnas pide 12 filas con nombre. Partirlo significaría
  duplicar la medición del corpus (156 s) o dejar la sensibilidad probada sólo a mano, que es
  exactamente lo que esta ola viene a eliminar. Se entrega como una unidad y se dice en la review.
