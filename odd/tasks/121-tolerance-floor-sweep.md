# 121 — el piso de una centésima vale para el default, no para todo literal

La [tarea 118](118-arrangement-closure.md) entregó el piso: `DEFAULT_EPSILON` y `DEFAULT_CHORD` en 0,01 mm, y
los caminos de importación, UI, CLI y ops lo usan. Pero la spec [S11](117-arc-tolerance-procedure.md) dice algo
más fuerte —«ningún literal geométrico por debajo de una centésima, sin excepción»— y eso no está barrido: el
verificador independiente del piso inventarió las construcciones de política del workspace y encontró sitios
por debajo, algunos claramente geométricos. Estado: `delivered` — 68 filas inventariadas y clasificadas, las 8 que violaban el piso subidas con su test, tres
correcciones al inventario hechas por medición, una regresión de 3,5× introducida y atrapada por el techo de la
tarea 119, y las dos decisiones riesgosas verificadas por un tercero con sondas que quedaron como tests del repo.
Los detalles en L5-L9.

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
- **L5 (T1 entregado: inventario clasificado y ordenado por riesgo; esto es el insumo de T2).** Re-medido sobre
  `6ce63f4`. L2 se hizo sobre `ce16098` y sus números de línea ya no apuntan a lo que decía, así que **nada de
  L2 se tomó como cierto**: lo que sobrevivió a la re-medición está abajo con su línea actual, lo que se cayó
  está en «Tres correcciones a L2». L2 queda como historia de lo que se creyó primero; esto lo reemplaza como
  material de trabajo.

  **Cómo se buscó (reproducible).** Sólo `grep`, sin muestreo, acotado a los directorios de fuente. Rutas
  relativas a `src-tauri/crates/` y, salvo que diga otra cosa, dentro de `cam-geom/src/`:
  - `grep -rnE '[0-9](\.[0-9])?e[-+]?[0-9]+' --include=*.rs .` → **75** líneas (código + comentarios). <!-- docs-check: ignore: el patrón de grep parece un enlace -->
  - la misma, filtrada con `| grep -vE '^[^:]+:[0-9]+: *//'` → **50** líneas de código, de las cuales **48** son
    de producción y 2 son fixtures en `#[cfg(test)]` (`boolean.rs:3254-3255`). Es la lista completa de
    literales en notación científica del kernel.
  - `grep -rnE '^\s*(pub )?const [A-Z_0-9]+' --include=*.rs .` → **36** constantes; **29** entran al inventario
    (descontadas las 4 de `point.rs`, las 2 que sólo existen en `#[cfg(test)]` —`boolean.rs:2190-2191`— y
    `UNRESOLVABLE: &str`); de esas 29, cuatro quedan fuera de alcance por no ser tolerancias (A20-A23).
  - `grep -rn "numerical_band\|fn numerical\|eps_of\|\.epsilon\|\.resolution\|\.chord\|is_near(" --include=*.rs .`
    → **107** usos de banda; de ahí salieron las bandas derivadas de la tercera tabla.
  - `grep -rnE '[^A-Za-z0-9_.]0\.(01|02|05|001|0001)\b' --include=*.rs .` → **2** fuera de tests, y las dos son
    0,01 (el piso). **No hay ningún literal por debajo del piso escrito en forma decimal**: fuera de
    `tolerance.rs` los `0.01`/`0.02`/`0.05` del kernel son fixtures de test.
  - `grep -rn "TolerancePolicy::" cam-import/src/svg.rs cam-ops/src/isolation.rs cam-cli/src/commands/ cam-ui/src/shell/`
    → **19** construcciones en las cuatro superficies nombradas.
  - `grep -rn "TolerancePolicy::standard()\|TolerancePolicy::uniform(" --include=*.rs .` → 8 líneas, **5**
    construcciones reales (las otras 3 son comentario o test): `offset.rs:49`, `offset.rs:157`,
    `boolean.rs:1481`, `boolean.rs:1859`, `region_offset.rs:341`.

  Total inventariado: 50 literales en notación científica + 29 constantes + los adimensionales (`0.9998`, las
  razones `10.0` de `push_fractions`, los clamps de celda) + 5 construcciones de política en el kernel + 19 en las
  cuatro superficies nombradas + 3 sitios más que el verificador no nombró (`cam-post`, `cam-ui/chrome/overlays.rs`,
  `cam-ops/benches`). **Nada se muestreó; lo único que quedó afuera está en «Exclusiones» con su razón.**

  **La prueba operativa para clasificar** (para que cada fila se pueda re-derivar): un literal es **(a)** si
  reemplazarlo por 0,01 mm cambiaría _qué vértices, aristas o piezas recibe el llamador_, y el valor actual
  sólo se puede justificar con «la máquina no distingue por debajo de esto»; es **(b)** si reemplazarlo por
  0,01 mm **rompe la aritmética** (divide por ~0, deja una celda de rejilla degenerada, borra un desempate, o
  lleva una fracción a ≥ 1); y es **(c)** si ninguna de las dos se puede afirmar sin medir. La simetría de S2
  cae de acá y tiene un par que la demuestra: `offset.rs:158` y `arc.rs:297` son casi la misma línea
  —`chord.max(…)`— y son clases opuestas, porque la primera _sustituye un valor geométrico_ que después se
  usa para decidir y la segunda sólo evita dividir por cero.

  **Tabla A — `cam-geom/src`: constantes declaradas.**

  | #   | Sitio                         | Valor / banda en el piso                                  | Clase | Qué decide                                                       | ¿Llega a la pieza?                                    | T2  |
  | --- | ----------------------------- | --------------------------------------------------------- | ----- | ---------------------------------------------------------------- | ----------------------------------------------------- | --- |
  | A1  | `tolerance.rs:85`             | `DEFAULT_EPSILON` 0,01 mm                                 | piso  | la tolerancia de comparación                                     | sí, por diseño                                        | —   |
  | A2  | `tolerance.rs:100`            | `DEFAULT_CHORD` 0,01 mm                                   | piso  | el error de cuerda al aplanar                                    | sí, por diseño                                        | —   |
  | A3  | `tolerance.rs:118`            | `DEFAULT_RESOLUTION` 1 nm                                 | (b)   | la granularidad con que se distinguen dos piezas                 | no — S13                                              | —   |
  | A4  | `lib.rs:56`                   | `DEFAULT_TOLERANCE` = ε                                   | (a✓)  | encadenar y unir                                                 | sí                                                    | —   |
  | A5  | `edit.rs:18` + `:148`         | 1e-9 **sin unidad** (fracción en recta, radianes en arco) | (a)   | si el punto insertado coincide con un extremo                    | sí: crea o rechaza un vértice                         | ↑   |
  | A6  | `trim.rs:21`                  | 1e-9 (fracción de segmento)                               | (a)   | si el corte cae en el vértice / si dos cortes son el mismo punto | sí: produce piezas de 1e-8 mm                         | ↑   |
  | A7  | `boolean.rs:38`               | 1e-9 (fracción)                                           | (b)   | pre-filtro «esto cae en el propio extremo»                       | no: los tests en mm que siguen son los que deciden    | —   |
  | A8  | `boolean.rs:43`               | 1e-12 rad                                                 | (b)   | desempata dos tangentes que coinciden en dirección               | no                                                    | —   |
  | A9  | `boolean.rs:49`               | 1e-5 × longitud                                           | (b)   | cuánto se aleja la sonda lateral                                 | no                                                    | —   |
  | A10 | `boolean.rs:60`               | 1e-9 mm                                                   | (b)   | piso aritmético de la sonda                                      | no                                                    | —   |
  | A11 | `boolean.rs:75`               | `COINCIDENCE_BAND` 2 × 1 nm                               | (b)   | dos fronteras son la misma arista del arreglo                    | sí, y es S13: la resolución declarada                 | —   |
  | A12 | `boolean.rs:84`               | `SLIVER_GUARD` 3 × 1 nm                                   | (b)   | si un corte deja una pieza representable                         | sí (rechaza el corte)                                 | —   |
  | A13 | `boolean.rs:91`               | `JOIN_LIMIT` 4 × 1 nm                                     | (b)   | multiplicador del piso de reparación                             | no por sí solo                                        | —   |
  | A14 | `boolean.rs:107`              | `NEAR_MISS_MAX` 1e4 × ε = **100 mm**                      | (b)   | techo de la ventana de casi-encuentro                            | no: **inerte**; el alcance real es `near_miss_radius` | —   |
  | A15 | `boolean.rs:117`              | `NEAR_MISS_RATIO` 1e-3 × longitud                         | (b)   | el alcance real de la ventana                                    | indirecto: 0,2 mm en una arista de 400 mm             | —   |
  | A16 | `boolean.rs:125`              | `NEAR_MISS_TOUCH` 2 × ε = 0,02 mm                         | (a✓)  | dos puntas son la misma unión                                    | sí: suelda a 20 µm                                    | pin |
  | A17 | `distance.rs:55`              | `ANGLE_EPSILON` 1e-12 rad                                 | (b)   | si un candidato entra al conjunto                                | no: sólo agrega candidatos                            | —   |
  | A18 | `region_offset.rs:64`         | `DISTANCE_SLACK_FACTOR` 2 × cuerda = 0,02 mm              | (a✓)  | cuánto puede quedarse corta una pieza frente a su distancia      | sí: 20 µm de holgura en la prueba de distancia        | pin |
  | A19 | `lib.rs:61`                   | `MAX_TESSELLATION_STEPS` 4096                             | (b)   | techo de trabajo del aplanado                                    | sí si se activa                                       | —   |
  | A20 | `region_offset.rs:70`         | `RASTER_REACH` 10 mm                                      | (—)   | margen de recorte de la fila                                     | no es una tolerancia                                  | —   |
  | A21 | `join.rs:14`                  | `AMBIGUOUS_ENDS` 3                                        | (—)   | cuenta, no longitud                                              | —                                                     | —   |
  | A22 | `primitive.rs:21/199/205/211` | 1,0 / 2048 / 16 / 4                                       | (—)   | forma y cuentas                                                  | —                                                     | —   |
  | A23 | `boolean.rs:66/94/2190/2191`  | 5 / `[0,¼,½,¾,1]` / 6000 / 256                            | (—)   | cuentas y reintentos                                             | —                                                     | —   |

  **Tabla B — `cam-geom/src`: literales en línea.**

  | #   | Sitio                                          | Valor / banda en el piso              | Clase | Qué decide                                                          | ¿Llega a la pieza?                              | T2  |
  | --- | ---------------------------------------------- | ------------------------------------- | ----- | ------------------------------------------------------------------- | ----------------------------------------------- | --- |
  | B1  | `offset.rs:158`                                | `chord.max(1.0e-6)`                   | (a)   | qué cuerda usa el guardia de sobre-encogimiento                     | sí: **permite** una cuerda de 1 nm              | ↑   |
  | B2  | `offset.rs:362,380,390,401,426,429,437`        | 1e-12                                 | (b)   | división por cero, colinealidad, altura nula, barrido nulo          | no                                              | —   |
  | B3  | `offset.rs:520`                                | 1e-15                                 | (b)   | denominador del cruce de segmentos                                  | no                                              | —   |
  | B4  | `offset.rs:432`                                | `TAU - 1.0e-6` rad                    | (b)   | si un arco se recortaría a vuelta completa                          | no (rechazo ruidoso)                            | —   |
  | B5  | `arc.rs:28,53,60,76`                           | 1e-12                                 | (b)   | arco degenerado: barrido nulo, bulge mínimo, tres puntos colineales | no                                              | —   |
  | B6  | `arc.rs:292`                                   | +1e-12 rad                            | (b)   | si un ángulo cae dentro del barrido                                 | no                                              | —   |
  | B7  | `arc.rs:297`                                   | `chord.max(f64::MIN_POSITIVE)`        | (b)   | **guardia de división**, no hace cumplir nada                       | no                                              | —   |
  | B8  | `winding.rs:133,140,145`                       | 1e-12 (fracción)                      | (b)   | cortes del arco para el número de vueltas                           | no                                              | —   |
  | B9  | `winding.rs:176`, `boolean.rs:1966`            | 1e-9 × \|v\|                          | (b)   | si el punto está sobre la línea del corte (elige rama)              | no                                              | —   |
  | B10 | `boolean.rs:1008,2899`                         | 1e-12                                 | (b)   | celda de rejilla / tolerancia de solapamiento                       | no                                              | —   |
  | B11 | `boolean.rs:1923,1930,1935`                    | 1e-12 (fracción)                      | (b)   | cortes del arco para winding                                        | no                                              | —   |
  | B12 | `boolean.rs:1599,1694`                         | celda ≥ 1e-6                          | (b)   | tamaño de celda de las dos rejillas                                 | no                                              | —   |
  | B13 | `boolean.rs:1687`                              | `margin = ε.max(1e-9)` = 0,01 mm      | (b)   | cuánto se expanden las cajas al insertar en la rejilla              | no: sólo amplía candidatos                      | —   |
  | B14 | `boolean.rs:1719-1794`                         | `extra = ceil(ε/celda)`               | (b)   | cuántas celdas vecinas consulta la membresía                        | no                                              | —   |
  | B15 | `boolean.rs:2317`                              | `ε.max(4·res) + 1e-12` = **0,01 mm**  | (c)   | a qué distancia se emparejan dos extremos grado-1                   | **sí: mueve geometría hasta 5 µm**              | med |
  | B16 | `boolean.rs:879`, `:2778`                      | `(2·PROBE_FLOOR).max(ε)` = 0,01 mm    | (a)   | piso de la sonda fina de astilla                                    | debería                                         | ↑   |
  | B17 | `intersect.rs:344,346,448,450`                 | `ε/radio + 1e-12` rad                 | (b)   | conversión correcta mm→rad                                          | no                                              | —   |
  | B18 | `intersect.rs:264`                             | `16·f64::EPSILON·coord`               | (b)   | que la comparación no pierda contra su propio redondeo              | no                                              | —   |
  | B19 | `distance.rs:192,247,285`                      | relativo 1e-12                        | (b)   | tolerancia de «se tocan»                                            | no                                              | —   |
  | B20 | `region_offset.rs:324`                         | \|distancia\|·1e-9                    | (b)   | holgura relativa de la prueba de distancia                          | no                                              | —   |
  | B21 | `boolean.rs:530`                               | `cos > 0.9998` (0,02 rad)             | (c)   | si dos direcciones son paralelas                                    | sí, dentro de `push_fractions`                  | med |
  | B22 | `boolean.rs:502,504,507,512`                   | razón 10,0                            | (b)   | compuertas del casi-encuentro                                       | indirecto                                       | —   |
  | B23 | `boolean.rs:1481,1859`, `region_offset.rs:341` | `uniform(0.0)` = **identidad exacta** | (b)   | «es el mismo punto / la distancia exacta», sin banda                | sí, y a propósito: es la ausencia de tolerancia | —   |

  **Tabla C — bandas derivadas** (no son literales, pero son lo que el piso movió; el verificador las llamó
  «construcciones de política»). `numerical()` = `resolution.min(epsilon)` = **1 nm** en el piso.

  | #   | Sitio de la derivación                                                                            | Valor en el piso | Clase | Qué decide                                              | T2  |
  | --- | ------------------------------------------------------------------------------------------------- | ---------------- | ----- | ------------------------------------------------------- | --- |
  | C1  | `tolerance.rs:199` `numerical()` / `boolean.rs:171` `numerical_band` / `intersect.rs:68` `eps_of` | 1 nm             | (b)   | la banda de **todas** las preguntas numéricas           | —   |
  | C2  | `contour.rs:186,191,271` `dedup_near(ε)`                                                          | 0,01 mm          | (a✓)  | qué muestras de la teselación son la misma              | pin |
  | C3  | `point.rs:30` `is_near`                                                                           | 0,01 mm          | (a✓)  | identidad de puntos                                     | pin |
  | C4  | `winding.rs:83` `classify` → `OnBoundary`                                                         | 0,01 mm          | (a✓)  | dentro / fuera / sobre la frontera                      | pin |
  | C5  | `winding.rs:246`, `:411`                                                                          | 0,01 mm          | (a✓)  | proximidad entre contornos; punto interior a una arista | pin |
  | C6  | `distance.rs:81` `segment_to_segment`                                                             | 0,01 mm          | (a✓)  | toda distancia bajo el piso se informa como 0           | pin |
  | C7  | `validate.rs:69`, `:118`                                                                          | 0,01 mm          | (a✓)  | segmento degenerado; cajas que pueden tocarse           | pin |
  | C8  | `join.rs:54,58,88,112` + `chain.rs:46,59,63,74`                                                   | 0,01 mm          | (a✓)  | si dos extremos se unen: **la cadena de corte**         | pin |
  | C9  | `offset.rs:142,147` (`ε²`=1e-4 mm²), `:271`                                                       | 0,01 mm          | (a✓)  | si el offset invierte o colapsa                         | pin |
  | C10 | `offset.rs:528-530` (`ε/longitud`)                                                                | fracción         | (b)   | convierte la banda mm a parámetro, unidades correctas   | —   |
  | C11 | `boolean.rs:500,502,504,520,535,567`                                                              | 0,01–0,02 mm     | (a✓)  | casi-encuentro punta-punta; distancia mínima            | pin |
  | C12 | `transform.rs:140` `chord/stretch`                                                                | 0,01/stretch mm  | (b)   | cuerda en el espacio de entrada                         | —   |
  | C13 | `region_offset.rs:237` `dedup` por ε                                                              | 0,01 mm          | (c)   | dos cruces de la misma fila son el mismo cruce          | med |

  **Tabla D — fuera del kernel.**

  | #   | Sitio                                                                                                                                                                                                        | Valor                          | Clase | Qué decide                                            | ¿Llega a la pieza?                        | T2  |
  | --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------ | ----- | ----------------------------------------------------- | ----------------------------------------- | --- |
  | D1  | `cam-import/src/svg.rs:67` (+ usos `:1036,:1108,:1374,:1660`)                                                                                                                                                | `POINT_EPSILON` 1e-9           | (a)   | qué puntos importados son el mismo punto              | **sí: la lista de vértices de toda capa** | ↑   |
  | D2  | `cam-ops/src/isolation.rs:547,566`                                                                                                                                                                           | `uniform(1e-9)`                | (a)   | si un vértice está dentro de un pour                  | **sí: qué se aísla**                      | ↑   |
  | D3  | `cam-cli/src/commands/isolate.rs:183`, `ncc.rs:166`                                                                                                                                                          | `uniform(1e-6)`                | (a)   | **toda** comparación del pipeline de mecanizado       | **sí: el programa**                       | ↑   |
  | D4  | `cam-post/src/emit.rs:634`                                                                                                                                                                                   | `uniform(1e-9)`                | (a)   | si un movimiento que baja es un plunge                | **sí: el archivo**                        | ↑   |
  | D5  | `cam-ui/src/chrome/overlays.rs:51` (+ `shell/action.rs:199,:486`)                                                                                                                                            | rango `0.001..=10.0`           | (a)   | el mínimo de cuerda que la UI acepta, y el ε del join | sí                                        | ↑   |
  | D6  | `cam-ui/src/shell/canvas.rs:188`                                                                                                                                                                             | `uniform(1e-6)`                | (b)   | si la cámara se movió                                 | no: estado de vista                       | —   |
  | D7  | `cam-view/src/pick.rs:106,112,277`                                                                                                                                                                           | `0.05`, `uniform(0.0)`, `1e-9` | (b)   | selección y snap del viewport                         | no                                        | —   |
  | D8  | `cam-ops/benches/toolpaths.rs:160,181,238`                                                                                                                                                                   | `uniform(1e-6)`                | (b)   | el banco mide a una banda que ya no es la política    | no                                        | —   |
  | D9  | `svg.rs:1023`, `dxf.rs:697,818`, `folder.rs:618`, `cam-ui/lib.rs:95,103`, `paint.rs:148,226`, `view3d/scene.rs:350,405`, `action.rs:486`, `ncc.rs:159`, `isolate.rs:166`, `cutout.rs:243,340`, `check.rs:14` | en el piso, o `chord/stretch`  | (a✓)  | construcciones de política                            | según el llamador                         | pin |

  **Conteos por clase** (68 filas en total: 23 + 23 + 13 + 9). **(a) 22 filas**, y dentro de ellas:
  **8 violan el piso** y son las que T2 sube (A5, A6, B1, D1, D2, D3, D4, D5); **13 son geométricas ya en el
  piso** y sólo piden un test de preservación (A4, A16, A18, C2, C3, C4, C5, C6, C7, C8, C9, C11, D9); y **1 es
  una guardia muerta** (B16). **(b) 37 filas**, se quedan y se documentan. **(c) 3 filas** (B15, B21, C13),
  ninguna cerrada todavía. **Piso / referencia 2** (A1, A2). **Fuera de alcance 4** (A20-A23).
  Las 8 que violan el piso cambian geometría de salida si se suben —unas en authoring, otras en el archivo—, así
  que por S6 ninguna se da por buena sin medirla en T4. Las 13 (a✓) **no cambian nada**: ya están en 0,01 mm por
  construcción y lo único que les falta es el test que demuestre que ese 0,01 es el valor que hoy produce el
  artefacto que el corpus ya acepta.

  **Las tres (c): qué medición las cierra, y qué ya medí.**
  - **B15, `boolean.rs:2317`, ventana de reparación de grado-1.** Valor en el piso: `ε.max(4·res) + 1e-12` =
    **0,01 mm**; antes del piso era `1e-6.max(4e-9)` = **1 nm**. O sea que la ventana se ensanchó **10.000×**: la
    reparación empareja extremos grado-1 hasta 10 µm y mueve los dos al punto medio, es decir mueve geometría
    hasta **5 µm en silencio**. Y el comentario (`:2310-2317`) no describe el código: dice «cuatro micrometros»
    donde 4 × 1 nm son **4 nm**, y «cuarenta micrometros en el piso» donde el código da **10 µm** (40 µm sería
    `ε·JOIN_LIMIT`). **Medición que la cierra:** instrumentar el camino de reparación (sólo corre con `d3 == 0 &&
    d4p == 0 && 2..=256` grado-1) para reportar la distancia de cada par que cierra, sobre el corpus entero, con
    la ventana vieja (1 nm) y la nueva (10 µm); todo artefacto donde cierre un par > 1 nm es geometría movida sin
    reportar. Lo barato ya está: la asimetría del comentario y el factor 10.000. Lo caro es la instrumentación de
    corpus, y es de T4, no de T2.
  - **B21, `boolean.rs:530`, `cos > 0.9998`.** 0,02 rad de umbral de paralelismo sobre `other_dir`, que es la
    arista adyacente del extremo (`own_len`), no la pieza corta. El desplazamiento lateral que ese ángulo
    representa es `0,02 · own_len`, que **iguala el piso exactamente en `own_len` = 0,49999 mm** (medido). Para
    aristas adyacentes más cortas, el test es **más fino que el piso**: rechaza menos de lo que el piso exige y
    deja pasar soldaduras de casi-encuentro que un test consistente con el piso rechazaría. **Medición que la
    cierra:** la distribución de `own_len` para los pares que llegan a esa compuerta, y si algún artefacto cambia
    cuando el umbral se expresa como fracción de `own_len` (`0,02 · own_len ≤ ε` ⇔ `own_len ≤ 0,5 mm`) en lugar
    de como ángulo fijo. Lo barato ya está: el cruce, medido.
  - **C13, `region_offset.rs:237`, dedup de cruces por `ε`.** El mismo cruce de una fila puede llegar dos veces;
    la doctrina del propio kernel (`boolean::dedup`) contesta esa pregunta en `numerical()`, no en `ε`. A 0,01 mm
    la deduplicación fusiona cruces separados 10 µm, el conteo queda impar y la fila devuelve `None` (el llamador
    reintenta). **Medición que la cierra:** `Region::raster_spans` sobre capas del corpus con `ε` y con
    `numerical()`, contando filas que devuelven `None`. Lo barato ya está, y **es un hallazgo**: toda la suite
    `tests/region_offset.rs` corre con `TOLERANCE = uniform(1e-9)` (`tests/region_offset.rs:30`, deliberado), así
    que **nada de esa suite puede observar el piso**. Por ejemplo `a_row_tangent_to_the_island_is_ambiguous`
    afirma que una fila 1 µm bajo la tangencia da dos tramos, y esos dos cruces están a **8,94 µm**
    (`2·√(2·10·1e-6)`, medido) — un par que el piso llamaría un solo cruce. Pasa sólo porque elige una política
    por debajo del piso: T2 tiene que re-correr esa suite con `standard()`.

  **Orden en que T2 debe tocarlas: por riesgo, no por cuenta.** Un (a) en un camino que corre en cada capa pesa
  más que cuarenta (b) en un bucle caliente, porque el (b) no llega a la pieza y el (a) sí:
  1. **D3 `cam-cli isolate/ncc uniform(1.0e-6)`.** Una palabra (`default()`/`standard()`) y es la única política
     bajo el piso que llega al programa producido: todo lo que corre aguas abajo (`is_near`, `dedup_near`,
     `validate`, `contains`, el snap-a-cero de `segment_to_segment`) lo hace a 1e-6. Los mismos dos comandos ya
     usan `default()` dos líneas más arriba para el ruteo: la asimetría está en el mismo archivo.
  2. **B1 `offset.rs:158`.** Compone con D3: el CLI pasa `chord = 1e-6` y este es el único clamp del kernel que
     lo deja pasar, así que el guardia de sobre-encogimiento tesela **toda la frontera original** a 1 nm dentro
     del bucle caliente, en cada capa. Medido: a 1 nm de cuerda un arco de 10 mm de radio necesita 7025 pasos y
     `MAX_TESSELLATION_STEPS` corta en 4096, así que el guardia además corre con una cuerda que violó en
     silencio. Por S3: hace cumplir el piso (`max(DEFAULT_CHORD)`) o desaparece. El guardia **sólo rechaza**, así
     que engrosarlo sólo puede dejar de rechazar: se mide, no se supone.
  3. **D1 `cam-import/src/svg.rs:67` `POINT_EPSILON`.** Primera etapa: decide la lista de vértices importados a
     1 nm, y todo lo de aguas abajo (booleano, offset, toolpath) la hereda. Un duplicado a 5 µm sobrevive como
     micro-arista que después el arreglo tiene que soldar o rechazar. Cuatro usos, una constante.
  4. **D2 `cam-ops/src/isolation.rs:547,566`.** Es el argumento de L3 y es la pregunta geométrica más fuerte que
     hay —`contains`— contestada a 1 nm; alcance: cada pasada de aislamiento.
  5. **D4 `cam-post/src/emit.rs:634` `is_plunge`.** Decide una rama del dialecto a 1e-9, **seis décadas más fino
     que la precisión decimal que el post realmente escribe** (`VarSpec::decimals`). Barato y autocontenido.
  6. **D5 rango `0.001..=10.0` de la UI** (+ `set_import_tolerance` sin piso + `uniform(settings.tolerance)` en
     el join): hoy el piso es configurable por el usuario hacia abajo.
  7. **A5 `edit.rs` y A6 `trim.rs`.** Sólo authoring, ninguna capa, pero son las dos que necesitan un cambio de
     **forma** (re-expresar en mm contra `ε`), no de valor.
  8. **B16** la guardia muerta.
  9. **B15, B21, C13** después de medir (T4).
  10. Todas las (b) en una sola pasada de documentación, sin cambiar código.

  **Para las 9 filas (a) que cambian algo —las 8 que violan el piso más la guardia muerta B16—: a qué valor
  suben y qué test prueba que el cambio es seguro.**

  | #   | Sitio                          | Valor al que sube                                                                                                                                                                                              | Test que lo prueba                                                                                                                                                                                                                                                                                                                                                          |
  | --- | ------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | A5  | `edit.rs:18`+`:148`            | `ε` **en milímetros**: `point.distance_to(extremo) <= ε` y `travelled * radio <= ε`. Requiere pasar la política a `insert_vertex`/`split_arc`, que hoy no la reciben — es el único cambio de firma del barrido | `cam-geom/tests/edit.rs:143 inserting_at_an_endpoint_is_refused` ya existe pero **sólo prueba el extremo exacto** (distancia 0) y pasa con cualquier banda, así que no pincha nada. El test que falta es RED: «insertar a 5 µm de un extremo de una recta de 10 mm se rechaza, a 11 µm se acepta», más el equivalente en arco sobre `half_circle()` (r=5, 0,05 mm de arco). |
  | A6  | `trim.rs:21`                   | misma re-expresión: comparar `fraction * segment.length()` contra `ε` (la política **ya está** en el ámbito, `trim.rs:56,159`)                                                                                 | `cam-geom/tests/trim.rs`: «un corte a 5 µm de un vértice se rechaza», más los 8 tests existentes de ese archivo como PRESERVE                                                                                                                                                                                                                                               |
  | B1  | `offset.rs:158`                | `options.tolerance.chord.max(DEFAULT_CHORD)` — o el clamp desaparece si el llamador ya está en el piso (S3)                                                                                                    | `cam-geom/tests/offset.rs` completo + `tests/arrangement_closure.rs`; y agregar `chord.max(1.0e-6)` a la lista `suspicious` de `tests/tolerance_policy.rs:154`, que hoy no lo ve                                                                                                                                                                                            |
  | B16 | `boolean.rs:879,2778`          | el bucle arranca (`2,56e-7 mm`) por debajo de su propio `min_probe`: o empieza en `min_probe`, o la guardia se borra                                                                                           | inalcanzable hoy, así que **ningún test la cubre**: el test es «una astilla adyacente a un near-miss se detecta con `standard()`»; si no aparece el caso, se borra (mismo comportamiento, menos código)                                                                                                                                                                     |
  | D1  | `svg.rs:67`                    | `DEFAULT_EPSILON` (0,01) en los cuatro usos                                                                                                                                                                    | `cam-import/tests/svg.rs`; los `points` importados pueden cambiar, y eso lo mide T4                                                                                                                                                                                                                                                                                         |
  | D2  | `isolation.rs:547,566`         | `TolerancePolicy::default()`                                                                                                                                                                                   | `cam-ops/tests/isolation.rs`                                                                                                                                                                                                                                                                                                                                                |
  | D3  | `isolate.rs:183`, `ncc.rs:166` | `TolerancePolicy::default()` (lo que los mismos comandos ya usan dos líneas arriba)                                                                                                                            | `cam-cli/tests/isolate.rs` + paridad de corpus (T4)                                                                                                                                                                                                                                                                                                                         |
  | D4  | `emit.rs:634`                  | `uniform(DEFAULT_EPSILON)` — y T2 debe discutir si la banda correcta no es más bien la precisión decimal que el post escribe (`VarSpec::decimals`)                                                             | `cam-post/tests/emit.rs` + `grbl.rs`/`marlin.rs`; el test RED: un movimiento que baja con ΔXY de 1e-7 mm sigue siendo un plunge                                                                                                                                                                                                                                             |
  | D5  | `overlays.rs:51`               | rango `0.01..=10.0`, y `set_import_tolerance` rechaza `< DEFAULT_CHORD`                                                                                                                                        | `cam-ui/tests/shell.rs` / `ui_review.rs`                                                                                                                                                                                                                                                                                                                                    |

  **Los tres casos más peligrosos, y por qué.** (1) **D3 + B1 juntos**: es el único camino donde una política bajo
  el piso llega al archivo, y la única línea del kernel que la deja pasar; ninguno de los dos se ve mirando el
  default, que está bien. (2) **D1**: es la primera etapa y define los vértices de los que dependen todas las
  demás decisiones, así que un error de 1 nm se propaga a la disposición entera en lugar de quedarse local. (3)
  **D4**: decide una rama del G-code a 1e-9 sobre coordenadas que se emiten con 3-4 decimales, y no lo nombró el
  verificador; una diferencia de redondeo convierte un plunge en un G1 diagonal en el archivo. Cuarto, casi
  empatado: **D2**, porque L3 ya lo dijo y sigue igual — un `uniform(1e-9)` que decide si un punto está dentro de
  un contorno.

  **Exclusiones explícitas** (lo que está por debajo del piso y **no** es una tolerancia, para que el próximo
  lector no lo re-litigue):
  - **`f64::EPSILON` y `f64::MIN_POSITIVE`** (`contour.rs:94,151,258`, `arc.rs:205,232,297`, `offset.rs:526,527`,
    `intersect.rs:264`): comparaciones contra el valor representable —«esto es exactamente cero» o «no dividas
    por cero»—. No hay milímetro que subir y cualquier cambio rompe la aritmética; es el lado (b) de la simetría
    de S2 en su forma más pura.
  - **Validación de entrada** (`is_finite()`, `> 0.0`: `arc.rs:23`, `transform.rs:113,117`,
    `region_offset.rs:128,133,209`, `primitive.rs:24`): valida lo que pasó el llamador, no decide identidad.
  - **Cuentas y techos**: `MAX_ELLIPSE_ARCS`, `MIN_ELLIPSE_ARCS`, `ELLIPSE_SAMPLES`, `HALF_TURN_BULGE`,
    `MAX_SUBDIVISION_DEPTH`, `RETRY_REPAIR_MAX_*`, `AMBIGUOUS_ENDS`, `REQUIRED_CUTS`, `PROBE_TRIES`. Su dimensión no
    es longitud: acotan trabajo, no identidad. La excepción es `MAX_TESSELLATION_STEPS`, que sí entra al inventario
    (A19) porque puede violar la cuerda en silencio; **en el piso es inerte** (medido: 71 pasos para un radio de
    10 mm con cuerda 0,01; con cuerda 1e-6 el mismo arco pide 7025 y el techo sí ata — por eso el piso es una
    mejora y no un riesgo).
  - **Clamps de celda** `.clamp(0.5, 50.0)` / `.clamp(0.5, 100.0)`: están en milímetros, pero los dos extremos son
    ≥ el piso y sólo deciden en qué bucket se archiva un segmento.
  - **Fixtures de test con valores bajo el piso** (`boolean.rs:3254-3255`, `:3366-3399`, `region_offset` de la
    suite): no son literales de producción. Ojo: `tests/region_offset.rs:30` es un **hallazgo**, no una
    exclusión — esa suite está clavada en una política bajo el piso y por eso no puede observar el piso.
  - **El instrumento de paridad** (`IMAGE_TOLERANCE_MM = 1e-6`, `FLATTEN_TOLERANCE_MM = 0.001`): es la excepción
    declarada de S5 y es de T3, no de T1; no se clasifica acá a propósito.
  - **Nada de `cam-gerber` ni de `cam-ops/{ncc,pocket}.rs`**: reciben la política y nunca construyen una (sólo
    aparecen como tipo de parámetro), así que no tienen literal que clasificar — corren a la banda del llamador,
    que es lo que hace que D3 y D2 importen. Fuera de las superficies nombradas leí además `cam-post`, `cam-view`
    y `cam-ops/benches` porque el primer grep de todo el workspace apuntó ahí; lo que encontré está en la tabla D
    y no barrí el resto del workspace.

  **Estado de T1:** entregado. Lo que este inventario **no** cierra: ninguna de las tres (c), y ninguna de las 8
  violaciones (S6 exige medición antes/después). T2 puede arrancar por el orden de arriba sin esperar a las (c),
  porque las (c) no cambian qué se sube — sólo si B15/B21/C13 se re-expresan además del piso.

  **Tres correcciones a L2, medidas, no creídas.** (i) Los números de línea de L2 no son los de `6ce63f4`:
  su `:554` es hoy `boolean.rs:567`, su `:1543/:1638` son hoy `:1599/:1694`, su `:1631` es hoy `:1687`. (ii) Sus
  tres «discutibles» se disuelven al leer: `:567` es ε usado correctamente para su propia pregunta (clase
  (a✓), no (c)); `:1599/:1694` y `:1687` son tamaño/expansión de celda de rejilla, que **sólo amplían el
  conjunto de candidatos** y no pueden cambiar qué pares aceptan los predicados exactos (clase (b)). Las (c)
  reales están en otros tres sitios (B15, B21, C13). (iii) `edit.rs:18` **no es una tolerancia geométrica de
  1 nm**: es adimensional —el mismo número se compara contra una fracción de segmento (`:74`) y contra
  radianes de barrido (`:148`)—, así que «subirlo a 0,01 mm» no significa nada. Medido: 1e-9 × 10 mm = 1e-8 mm
  de holgura en una arista de 10 mm, y `0.01` radianes sobre un radio de 5 mm son **0,05 mm de arco**, 5× el
  piso: subir el número _como está escrito_ rechazaría inserciones a 50 µm del extremo. La corrección es
  **re-expresarlo en longitud** contra `ε` (y `:148` tiene además las unidades invertidas: `1e-12 * radio` es
  una longitud comparada contra radianes; debería ser `ε/radio`).
- **L6 (el barrido destapó una regresión de 3,5×, y el techo de la 119 la atrapó en su primera corrida real).** La
  aceptación en release falló a **69,90 s** contra el techo de 40,38 s, con `bottom` en **52,22 s** (era 14,96).
  Bisección con el instrumento: **la guarda de eslora de `boolean.rs`** (fila B16). Al piso su primer sondeo
  quedaba en `epsilon` = 0,01 mm, o sea la sonda **más gruesa** posible en vez de una cercana; en `bottom` eso
  clasificó como eslora una feature angosta válida, el reintento de near-miss falló, y `cam-gerber` abandonó la
  unión por lotes balanceada para aplicar **constructo por constructo** sobre la imagen creciente: +33 s y rechazo
  final en el command 1289. O sea que el barrido no hizo `bottom` lento: lo hizo **imposible**, y el síntoma
  visible fue el tiempo porque el fallback es carísimo.
  **Arreglo (`7997b71`):** el inicio de sonda vuelve a `2,56e-7` mm —constante **numérica**, clase (b)— mientras
  `min_probe` sigue en `max(2·PROBE_FLOOR, epsilon)`. La guarda queda **inerte al piso**, como antes del barrido, y
  viva para políticas sub-piso; borrarla no es equivalente (`micro_edge_one_micron_combine_preserves_area_identity`
  la necesita). `bottom` 15,60 s, `top` 13,61 s, placa **33,12 s**, firmas idénticas, paridad sin mover un pin.
  **Corrección de la corrección:** la resolución de B16 en L5 («al piso la guarda se vuelve alcanzable») era
  falsa. Al piso la guarda sólo puede preguntar su pregunta **sondeando al piso**, y eso **cambia** decisiones en
  vez de revelarlas. La conclusión correcta es la opuesta: al piso tiene que quedar inerte.
- **L7 (T3: el arnés de paridad decía cosas falsas sobre sí mismo, y no lo compila ningún gate).** Corregido en
  `scripts/parity/README.md`, `measure/src/main.rs` y `tests/parity.rs`: `points` depende de **dos** números y el
  golden registra **uno** (la cuerda; la banda de dedup es `DEFAULT_EPSILON` por `dedup_near`), así que un re-pin
  que necesite el número faltante tiene que **agregarlo al fixture primero**, no colarlo en un pin; y la excepción
  de S5 queda declarada en el código (el instrumento corre por debajo del piso a propósito, atado a los goldens).
  De paso aparecieron afirmaciones que ya no eran ciertas: conteos del corpus (17/15/22 contra los 24/30/0
  commiteados desde `957692c`), «esa mitad es rápida (0,1 s)» cuando mide **71,84 s**, «seis capas no terminan»
  cuando el pin registra 22, y que el medidor «lo compila `just check`» cuando ese paso se fue con el gate raíz
  (`63bf811`). **El hallazgo de fondo: el job `parity` de CI es un placeholder que hace eco**, así que el arnés
  que sostiene todo el corpus depende de que alguien lo corra a mano. Queda registrado como deuda, no arreglado.
- **L8 (verificado por el padre: el arnés de paridad no corre en CI, y es peor que un placeholder).** `.github/workflows/ci.yml`
  declara el job `parity` con `if: github.event_name == 'workflow_dispatch'` y su único paso se llama
  «Parity gate (migration placeholder)». O sea: no corre por push ni por PR, **sólo si alguien lo dispara a mano**,
  y aunque lo dispare no compara nada. Todo lo que este proyecto afirma sobre el corpus —24 artefactos pineados
  como `parsed`, 30 `skipped`, los cuatro valores de `points` que el piso movió, las firmas de vértices por
  capa— descansa en que un humano se acuerde de correr `cargo test -p cam-geom --test parity`. El techo de la
  [tarea 119](119-board-import-performance.md) sí corre en su job, y por eso atrapó la regresión de `bottom` en
  minutos; la paridad no tiene ese respaldo. Queda como deuda registrada, no arreglada: cablearla exige decidir
  qué corre en cada PR y cuánto dura (medido: 71,84 s la comparación, más el build del medidor).
- **L9 (cierre).** Entregado. Las sondas del verificador quedaron como tests: `cam-post/tests/emit_precision.rs` (tres
  tests de cadena exacta más 114 repeticiones de la propiedad de precisión) y
  `the_pour_band_ends_at_the_floor_on_both_sides` en `cam-ops`. **Los cuatro tests de cadena exacta y el de la banda
  fallan contra el código anterior**, o sea son guardias de regresión y no documentación; la propiedad de precisión
  de emisión **pasa en el árbol base también**, y se dice: guarda el plomería de decimales, no la banda de plunge.
  Su sensibilidad se probó con dos mutaciones en scratch (ensanchar `is_plunge` al piso, y pedir cinco decimales a
  un post de tres) en vez de afirmarla.
  **Balance de la ficha:** el inventario se equivocó en tres filas, el arreglo de una de ellas rompió `bottom`, y
  quien lo detectó no fue el autor ni el verificador: fue el techo de tiempo puesto dos horas antes. Ese es el
  argumento para que cada cambio de geometría tenga un número que pueda fallar.
  **Deudas que quedan con nombre:** (a) el job `parity` de CI no corre —dispatch-only, paso placeholder— así que
  el arnés del corpus depende de que alguien lo corra (L8); (b) `[F]`/`[FP]` se rastrean como claves separadas en
  `cam-post`, previo a esta tarea, y puede dejar un corte de avance a velocidad de plunge (verificador, Q1);
  (c) `region_offset` y el barrido de literales fuera de `cam-geom/src` no se corrieron por el techo de 120 s.
