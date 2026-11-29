# 121 — el piso de una centésima vale para el default, no para todo literal

La [tarea 118](118-arrangement-closure.md) entregó el piso: `DEFAULT_EPSILON` y `DEFAULT_CHORD` en 0,01 mm, y
los caminos de importación, UI, CLI y ops lo usan. Pero la spec [S11](117-arc-tolerance-procedure.md) dice algo
más fuerte —«ningún literal geométrico por debajo de una centésima, sin excepción»— y eso no está barrido: el
verificador independiente del piso inventarió las construcciones de política del workspace y encontró sitios
por debajo, algunos claramente geométricos. Estado: `open`.

- `src-tauri/crates/cam-geom/src/`
- `src-tauri/crates/cam-import/src/svg.rs`
- `src-tauri/crates/cam-ops/src/isolation.rs`
- `src-tauri/crates/cam-cli/src/commands/`
- `src-tauri/crates/cam-ui/src/shell/`
- `scripts/parity/README.md`
- `odd/tasks/121-tolerance-floor-sweep.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src-tauri/crates/cam-geom/src/`
- `src-tauri/crates/cam-import/src/svg.rs`
- `src-tauri/crates/cam-ops/src/isolation.rs`
- `src-tauri/crates/cam-cli/src/commands/`
- `src-tauri/crates/cam-ui/src/shell/`
- `scripts/parity/README.md`
- `odd/tasks/121-tolerance-floor-sweep.md`
- `odd/tasks/INDEX.md`

## Specs

- **S1 (mandato heredado, verbatim).** Viene de [S11](117-arc-tolerance-procedure.md), fijado por el owner:

  ```text
  vamos a adoptar como toleracia mas estrica debe ser 1 centesima, asi que si hay que cambiar lo que sea, se cambia
  ```

  «Sin excepción» es parte del pedido. Esta ficha cierra la distancia entre el default y la regla.

- **S2 (cada literal se clasifica, no se sube a ciegas).** Cada valor por debajo de 0,01 mm recibe una de tres
  etiquetas, con su razón: **(a) tolerancia geométrica** —decide si dos cosas de la pieza son la misma— que
  viola S11 y se sube al piso; **(b) resolución de cálculo o ruido numérico** —decide si el algoritmo puede
  distinguir algo, no llega a la pieza— que se queda y se documenta como tal; **(c) discutible**, que se
  resuelve con una medición y se registra. Subir un literal numérico al piso es tan incorrecto como dejar una
  tolerancia geométrica por debajo: el primero rompe el cálculo, el segundo rompe la regla.

- **S3 (los dos casos claros que el verificador ya nombró).** `cam-geom/src/edit.rs:18`
  `ENDPOINT_EPSILON = 1.0e-9` es una tolerancia de snap de extremos sobre geometría de la pieza y tiene que
  llegar al piso o justificar por qué no. `cam-geom/src/offset.rs:158` hace `chord.max(1.0e-6)`, un clamp que
  **permite** un valor por debajo del piso en lugar de impedirlo: el clamp tiene que hacer cumplir el piso o
  desaparecer.

- **S4 (fuera del kernel también, porque ahí es donde termina en el archivo).** Los sitios que el verificador
  midió fuera de `cam-geom` —`cam-import/src/svg.rs` (`POINT_EPSILON = 1.0e-9`), `cam-ops/src/isolation.rs`
  (`uniform(1e-9)` en las pruebas de contención de pour), `cam-cli` (`isolate`, `ncc` con `uniform(1e-6)`),
  `cam-ui` (comparaciones de centro de vista y `uniform(1e-6)`)— se clasifican con la misma regla. Un
  `uniform(1e-9)` que decide si un punto está dentro de un contorno está tomando una decisión geométrica con
  una tolerancia de ruido: o se justifica como numérico o se sube.

- **S5 (el instrumento de paridad es una excepción declarada, no un olvido).** `scripts/parity/measure` corre
  con `IMAGE_TOLERANCE_MM = 1e-6` y `FLATTEN_TOLERANCE_MM = 0.001` porque compara contra goldens medidos con
  esos valores; cambiarlos invalidaría la comparación histórica. Se documenta como excepción explícita en el
  código, y de paso se corrige `scripts/parity/README.md`, que sigue afirmando que `points` depende sólo de la
  tolerancia que el golden registra cuando ahora también depende de `DEFAULT_EPSILON` por la banda de
  deduplicación.

- **S6 (ningún resultado cambia sin decirlo).** El barrido no puede mover geometría de salida en silencio: el
  corpus se mide antes y después con el instrumento del repo, y todo artefacto que cambie se reporta con número
  viejo y nuevo. Si subir un literal al piso rompe capas, se para y se reporta el mecanismo en lugar de bajar el
  literal.

## Tasks

| ID  | Tarea                                                                                                                                                                    | Specs  | Ruta   | Commit |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------ | ------ | ------ |
| T1  | Inventario clasificado de todo literal por debajo de 0,01 mm en `cam-geom` y en los sitios de fuera que el verificador nombró, con etiqueta (a)/(b)/(c) y razón por caso | S2     | worker | —      |
| T2  | Subir las tolerancias geométricas al piso y arreglar el clamp de `offset.rs`, dejando documentados los numéricos que se quedan                                           | S3, S4 | worker | —      |
| T3  | Instrumento: excepción declarada en el código y `scripts/parity/README.md` corregido                                                                                     | S5     | worker | —      |
| T4  | Medición antes/después y cierre: corpus con número viejo y nuevo, ficha e INDEX, verificador independiente                                                               | S6     | parent | —      |

## Log

- **L1 (mandato heredado, verbatim).** De [S11](117-arc-tolerance-procedure.md): «vamos a adoptar como
  toleracia mas estrica debe ser 1 centesima, asi que si hay que cambiar lo que sea, se cambia», con
  «ningún literal geométrico por debajo de una centésima, sin excepción» como forma operativa.
- **L2 (inventario del verificador independiente, 2026-11-29).** Sobre el commit `ce16098`, el verificador del
  piso clasificó las construcciones de `TolerancePolicy` del workspace y los literales por debajo de 0,01 mm en
  `cam-geom`: **(a) geométricos** uno claro (`edit.rs:18 ENDPOINT_EPSILON = 1.0e-9`) más un clamp que no hace
  cumplir el piso (`offset.rs:158`, `chord.max(1.0e-6)`); **(b) numéricos legítimos** ~40 (`DEFAULT_RESOLUTION`,
  `PROBE_STEP = 1.0e-5`, `PROBE_FLOOR = 1.0e-9`, `FRACTION_EPSILON = 1.0e-9`, guardas `1e-12`/`1e-15`, escalados
  `1e-9 * length`); **(c) discutibles** tres (`boolean.rs:554`, `:1543/:1638`, `:1631`). Fuera del kernel, sitios
  reales: `cam-import/src/svg.rs:67 POINT_EPSILON = 1e-9`, `cam-ops/src/isolation.rs:547,566 uniform(1e-9)`,
  `cam-cli` `isolate`/`ncc` `uniform(1e-6)`, `cam-ui/src/shell/canvas.rs:188 uniform(1e-6)` y el rango de
  tolerancia de la UI (`0.001..=10.0`).
- **L3 (por qué no es cosmético).** Un `uniform(1e-9)` que decide si un punto está dentro de un contorno
  (`isolation.rs:547`) es una decisión geométrica tomada con una tolerancia de ruido: a 1 nm, dos bordes que la
  máquina no puede distinguir se tratan como distintos, y eso es la misma familia de defecto que mantuvo
  parqueadas a la 114, la 115 y el piso durante esta sesión — sólo que en la dirección opuesta.
- **L4 (orden).** Toca archivos que la [tarea 120](120-bottom-layers-refused.md) necesita (`cam-geom/src/`), así
  que no arranca en paralelo con ella: primero 120 —que desbloquea la importación de placa, lo más visible— y
  después este barrido.
