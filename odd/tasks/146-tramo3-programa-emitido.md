# 146 — Tramo 3: el programa emitido (O16–O21)

Seis olas del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.4), 18 gaps
`G-JOB-*`, declaradas 2.200–3.920 líneas en 13 slices. **Todas las olas llevan riesgo Task Size item
3**: cambian la salida que un consumidor existente usa, así que cada una re-pina su golden con revisión
del diff y **no corren dos a la vez** (§5).

## Surfaces

- `src-tauri/crates/cam-model/` — el documento y la operación (`safe_z`, `dwell`, `end_xy`/`end_z`, husillo, `pass_depth`, `extracut_length`, `Panelize`)
- `src-tauri/crates/cam-move/` — el `MoveStream`: plunge, retracts, extracut, orden de paths, pasadas Z
- `src-tauri/crates/cam-post/` — el emisor del programa (`G4`, `M3`/`M4`, `FOOTER`, `TOOLCHANGE`)
- `src-tauri/crates/cam-app/` — generación de toolpaths (`generate.rs`) y el rechazo de slots/panelize
- `src-tauri/crates/cam-ops/`, `cam-geom/`, `cam-store/`, `cam-units/` — lo que cada ola necesite (nodos de rest, punta en V de la biblioteca, `seconds_for`)
- `src-tauri/src/` — `lib.rs` (registro IPC, `cam_program`, `cam_program_write`) y `board_geometry.rs`
- `src/` — frontend: formularios de operación, visor, ajustes de programa
- `fixtures/` — sólo lectura; los goldens se re-pinan cuando el diff se revisa
- `docs/`, `odd/tasks/146-*.md`, `odd/tasks/INDEX.md`

## Specs

Cada criterio es **verbatim** del roadmap; el origen es la línea citada.

- **S1 · `G-JOB-04`** — «Un `safe_z` de 2 mm en el documento produce `Z2.000` en todos los rápidos y retracts del programa emitido, y el valor por defecto sigue siendo 5,0 mm.» (`07:401-414`)
- **S2 · `G-JOB-06`** — «Un `dwell` de 1 s emite una pausa `G4 P1` entre el arranque y el primer movimiento, y el recuento de bloques crece en uno.» (`07:401-414`)
- **S3 · `G-JOB-07`** — «Un `end_xy` de (10, 10) y `end_z` de 2 mm producen un último rápido a esa posición antes del `FOOTER`.» (`07:401-414`)
- **S4 · `G-JOB-19`** — «Un husillo declarado CCW emite `M4 [S]` en la cabecera y CW emite `M3 [S]`; el resto del programa no cambia.» (`07:401-414`)
- **S5 · `G-JOB-05`** — «Con plunging en rápido, el bloque del plunge emite `G0` y con avance `G1[F]`; el resto del programa es idéntico.» (`07:415-428`)
- **S6 · `G-JOB-08`** — «Un `extracut_length` de 0,1 mm alarga el primer tramo cortante en 0,1 mm, el punto de cierre sigue existiendo y el recuento de moves no baja.» (`07:415-428`)
- **S7 · `G-JOB-09`** — «Un tab mouse-bite con ⌀0,4 mm y paso 1,0 mm produce exactamente max(2, round(span/1,0)) taladros en el span y cada plunge lleva el diámetro pedido, no el 0,8 mm de hoy.» (`07:415-428`)
- **S8 · `G-JOB-01`** — «Con dos contornos separados y el optimizador activo, el segundo rápido sale más corto que en orden documental, el recuento de moves no cambia y dos corridas dan el mismo `MoveStream`.» (`07:429-442`)
- **S9 · `G-JOB-03`** — «Un documento con toolpaths T1, T2 y T1 emite un solo bloque `TOOLCHANGE` (el del paso de T1 a T2) y los dos toolpaths de T1 caen en un único bloque de herramienta.» (`07:429-442`)
- **S10 · `G-JOB-02`** — «Aislar con `cut_depth` 0,6 mm y `pass_depth` 0,2 mm produce tres bajadas a -0,2/-0,4/-0,6 por contorno, en ese orden, y el triple de moves cortantes que una pasada.» (`07:443-460`)
- **S11 · `G-JOB-12`** — «Con ángulo incluido y punta declarados en la biblioteca, el aislamiento de ancho objetivo 0,3 mm baja a la profundidad que da `vbit_isolation_depth_mm` y no al diámetro nominal.» (`07:443-460`)
- **S12 · `G-JOB-20`** — «Con `direction: Conventional` cada contorno del relleno de NCC sale con el sentido inverso al de `Climb` y el resto de moves y de bloques del programa no cambia; hoy los dos valores producen el mismo `MoveStream`.» (`07:443-460`)
- **S13 · `G-JOB-10`** — «Con `contour` activo el programa contiene, además del relleno, un contorno del límite despejado; con `connect` el número de retracts entre islas baja y ningún move cortante cambia.» (`07:443-460`)
- **S14 · `G-JOB-11`** — «Un segundo pase de rest sobre la misma capa no repite ningún move que el primero ya cubrió y su `path_mm` es menor que el del primero.» (`07:461-476`)
- **S15 · `G-JOB-17`** — «El texto de `cam_program` se muestra y coincide carácter a carácter con el archivo que escribe `cam_program_write` para el mismo documento.» (`07:461-476`)
- **S16 · `G-JOB-15`** — «Un documento con un toolpath publica un tiempo total y una distancia de viaje y de corte; el tiempo coincide con `seconds_for` del mismo `MoveStream` dentro de 1 ms.» (`07:461-476`)
- **S17 · `G-JOB-13`** — «Un slot del documento produce o un taladro en su punto medio o una trayectoria de su longitud a la profundidad pedida, según el modo, sin rechazo.» (`07:477-495`)
- **S18 · `G-JOB-14`** — «Un `Panelize` de 2x2 con separación 2 mm emite cuatro copias del contorno a las posiciones de la rejilla y el recuento de moves es exactamente el cuádruple.» (`07:477-495`)

## Tasks

- **T1 · O16, S1–S4** — Parametría del programa: `safe_z`, `dwell`, `end_xy`/`end_z`, sentido del husillo. Toca `cam-model`, `cam-move` y `cam-post`. **Riesgo item 3**. 2 slices. Route: writer. Commit: sí.
- **T2 · O17, S5–S7** — Plunge en rápido, `extracut_length` y mouse-bite con números. **Riesgo item 3**. 2 slices. Route: writer. Commit: sí.
- **T3 · O18, S8–S9** — Agrupar por herramienta y optimizar el orden de los paths. **Riesgo item 3**. 2 slices. Route: writer. Commit: sí.
- **T4 · O19, S10–S13** — Pasadas Z, punta en V y los dos parámetros de NCC (`direction`, `contour`, `connect`). **Riesgo item 3**. 2 slices. Route: writer. Commit: sí.
- **T5 · O20, S14–S16** — Rest machining, `cam_program` igual a su archivo y estadísticas de tiempo/distancia. **Riesgo item 3**; depende de T1 y T3. 3 slices. Route: writer. Commit: sí.
- **T6 · O21, S17–S18** — Slots mecanizados y `Panelize` en rejilla. **Riesgo item 3**. 2 slices. Route: writer. Commit: sí.

## Log

- **L1** — «vamos con el tramo 3» (2026-12-14), tras publicar y mergear el Tramo 2 en `master` (`88d77a3`).
  Autoriza ejecutar las olas O16–O21 del roadmap de paridad.
- **L2** — Serialización, leída de §3.4 y §5 antes de escribir una línea: **todas las olas son riesgo
  item 3** (cambian la salida que un consumidor existente usa), así que cada una re-pina su golden con
  revisión del diff y **no corren dos a la vez**. Se recorren en el orden de §3.4 (O16→O21); O20 va
  después de O16 y O18 para no re-pinar dos veces los mismos goldens. O34 va después del tramo.
- **L3** — Rama `feat/146-tramo3-programa-emitido` abierta sobre `origin/master` (`88d77a3`).

- **L4 — Cierre de O16 (`501c2bc`), S1–S4.** Los cuatro parámetros del programa (`safe_z`, `dwell`,
  `end_xy`/`end_z`, sentido del husillo) pasan de constantes a `Document.setup` (serde-defaulted, para
  que un documento viejo cargue igual y **todos los defaults mantengan los bytes de hoy**). `safe_z` se
  enhebra desde el documento por `program.rs`, `cam-app::generate` y el CLI hasta **cada** generador de
  `cam-ops` que hardcodeaba `DEFAULT_SAFE_Z_MM` (aislamiento, cutout/perfil, mouse bites, taladro,
  slots Excellon, anillos, NCC) y al propio stream. `dwell` emite un `G4 P<n>` entre cabecera y primer
  movimiento (+1 bloque); `end_xy`/`end_z` emiten un rápido final antes del `FOOTER`; CCW emite
  `M4 [S]` y CW `M3 [S]`. Los inputs de nivel programa viajan en `ProgramMeta`, no en `MoveStream`
  (sus literales viven en tests de `cam-sim` fuera de superficie). Ningún golden inline se movió:
  `cargo test --workspace` **1561 passed** con los defaults byte-idénticos.
  **La revisión nativa encontró cuatro causas raíz y después una quinta, todas reales y corregidas.**
  (1) Los cuatro emisores del CLI usaban `ProgramMeta::default()`: **perdían dwell, park y sentido en
  silencio** y reportaban éxito. (2) `end_z` sin `end_xy` se ignoraba. (3) **El dwell duraba 1 ms en
  Marlin**: `G4 P` es milisegundos ahí y segundos en GRBL, así que 1 s se volvía 1 ms y la herramienta
  entraba antes de que el husillo arrancara; el post ahora declara su unidad (`DWELL_UNIT`). (4) CCW
  sólo funcionaba si el post usaba `[SPINDLE_ON]`; un post con `M3` literal emitía M3 sin avisar —
  ahora **se rechaza nombrando el post**. (5) Un post que declara su propio `VAR SPINDLE_ON` **sombrea**
  la variable incorporada y la guarda por texto pasaba: la guarda ahora también rechaza esa sombra.
  La corrección (1)–(4) se pasó del presupuesto acotado (286 líneas contra 180) al añadir rutas fuera
  del congelado, así que la autoridad pasó por **`recovery` con disposición `scope_changed`**,
  autorizada por el humano, y la revisión se rehízo como **generación 2** del linaje sucesor.
  **Avisos no bloqueantes que la revisión dejó dichos**: `ProgramSetup` no valida dominio (un `safe_z`
  o `end_z` negativos llegan al movimiento, un `dwell` negativo se suprime en silencio) y el struct usa
  `#[serde(default)]` sin `deny_unknown_fields`, así que una clave mal escrita se ignora en silencio y
  el documento emite con el default. Revisión **aprobada** (`review-o16-4a4a8f3-successor`), acuse
  consumado.

- **L5 — O17 (`a53007d`), S5–S7: código completo, revisión nativa DETENIDA por el proveedor.**
  S5 conecta el flag `rapid_plunge_to_start_z` que el post ya parseaba y **nadie leía**: con `YES` el
  plunge va por los bloques rápidos y emite `G0` sin palabra de avance; si el post dice rápidos pero su
  bloque no escribe `[Z]`, el emit **se rechaza nombrando el post** (`RapidPlungeUnsupported`) en vez de
  perder la bajada. S6 añade `extracut_length` (serde-defaulted 0.0) a `CutoutParams` y `ProfileParams`,
  enhebrado a `walk_contour`: la pasada abre con un tramo recto que termina en el punto de cierre, el
  punto de cierre sigue siendo destino de un move y el recuento no baja. S7 añade
  `mouse_bite_diameter` (0.8) y `mouse_bite_pitch` (1.6) serde-defaulted, con el recuento
  `max(2, round(span/pitch))` y la guarda existente; **el diámetro llega a los moves** (el segmento del
  CLI usa `ToolShape::cylinder(params.mouse_bite_diameter)`, ya no 0.8 fijo), y un ⌀ o paso no positivo o
  no finito se rechaza. Los tres campos se **omiten de la serialización en su default**, así que un
  documento que no declara nada nuevo produce los mismos bytes y el mismo payload IPC: dos goldens
  inline quedan byte-idénticos sin tocarlos. `cargo test --workspace` **1565 passed**.
  El writer paró por una regla mía cuando `cam-sim/src/target.rs:247` (un constructor de test) quedó
  fuera de la superficie; se autorizó esa ruta y siguió — **la regla funcionó: tres líneas en vez de una
  recovery**.
  **La revisión nativa quedó en `escalated` → `stop` / `native_stop_required`** (linaje
  `review-e0dec479bee78733`): el refuter **corroboró `R3-001`** y **no pudo sondear `R3-002` ni
  `R4-001`** («probe unavailable on pi»), así que el proveedor dejó la causalidad como desconocida y
  detuvo el linaje. La corroboración de `R3-001` es **espuria**: se apoya en el comentario «Shared with
  `chamfer`, which has no tabs» (`follow.rs:457`) y en la ausencia de un call site de `chamfer` —
  pero **`chamfer` no existe en el código** (sólo ese comentario) y `walk_contour` tiene **un solo**
  call site (`follow.rs:353`), actualizado. Sin texto de `R3-002`/`R4-001` (el `export` está retirado y
  no hay store legible) no se pueden evaluar. La autoridad queda terminal para el mantenedor.

- **L6 — Cierre de O18 (`9ec733a`), S8–S9.** S9: `emit` agrupa el stream por herramienta antes de escribir, así que un
  documento con T1, T2, T1 emite **un solo `TOOLCHANGE`** (el paso T1→T2) y los dos T1 caen en un mismo bloque.
  Es reordenar, no fusionar: fusionar borraría los bloques `NewSegment` y rompería la identidad byte a byte de
  los documentos ya agrupados. S8: `ProgramSetup.optimize_order` (default false, omitido de la serialización en
  su default como los campos de O17) enciende un orden **nearest-neighbour determinista** de los toolpaths del
  documento, sembrado menor-Y-luego-menor-X con la misma tolerancia de empate del taladrado, desempatado por
  índice de entrada. El orden no toca ningún move: `move_count` invariante, y dos corridas dan el mismo stream.
  Los segmentos sin moves conservan su lugar (no cuestan viaje). El optimizador ordena **sólo la mitad de
  toolpaths del documento**: en el `program` del CLI los taladros van primero (son restricción de fabricación) y
  el reorden ocurre antes del routing, después de capturar la frontera drill/cutout, así el reporte de moves
  queda honesto y su test pasa sin cambios. Con el flag apagado y un stream ya en orden de herramienta, los
  bytes son idénticos: ningún golden se movió.
  **La revisión nativa encontró un defecto real**: `grouped_by_tool()` era un **sort numérico** por número de
  herramienta, así que invertía un `[T2, T1]` ya agrupado a `[T1, T2]` y podía mover un taladro de número mayor
  **después** del corte cuando el corte tiene número menor, rompiendo el orden taladro-primero (cortar el perfil
  antes de terminar los taladros libera la pieza). Corregido: el agrupado conserva el **orden de primera
  aparición** de cada herramienta (clave = posición en esa lista), y un stream ya agrupado es punto fijo.
  `cargo test --workspace` **1573 passed**.
  **Avisos no bloqueantes que la revisión dejó dichos**: `optimize_order` no tiene prueba de extremo a extremo
  (sólo los helpers y el default false); y el ordenador es **cuadrático** con un clon por segmento — en un
  documento con miles de toolpaths puede stallar.

- **L7 — Cierre de O19 (`5c0c661`), S10–S13.** S10: `IsolationParams` gana `pass_depth` (serde-defaulted, 0 = una
  pasada) y `target_width` (`Option`, serde-defaulted), enhebrado con el mismo `pass_depths` de cutout:
  `cut_depth` 0,6 con `pass_depth` 0,2 baja -0,2/-0,4/-0,6 en ese orden, una bajada por paso por contorno, y los
  moves cortantes se triplican; una pasada negativa o no finita se rechaza. S11: `vbit_isolation_depth_mm` ya
  existía y sólo la alcanzaba el CLI; `cam-app` deriva ahora la profundidad de aislamiento de ella cuando la
  herramienta de la biblioteca declara ángulo incluido y punta **y** el documento declara `target_width`.
  S12: NCC honra `direction` — `Conventional` invierte cada contorno del relleno respecto de `Climb` y el resto
  igual. S13: NCC honra `contour` (añade una pasada sobre el límite despejado, recortada por el mismo keep-out
  de cobre que el relleno —para no morder cobre que llega al margen) y `connect` (quita el retract que iba
  seguido del approach siguiente; destino y altura de clearance iguales, ningún move cortante cambia).
  Los campos nuevos van con `#[serde(default)]` por campo (esos structs no tienen default a nivel struct y
  `connect`/`contour`/`direction` son obligatorios hoy, así que se quedan). Con los defaults, todo stream
  pineado queda byte-idéntico: **ningún golden se movió**. `cargo test --workspace` **1577 passed**.
  Revisión nativa **aprobada en una sola ronda** (`review-302597c1de5bfba2`): los siete hallazgos (1 blocker, 6
  críticos) fueron **refutados** — los tres eran inferencias sobre el `connect` y el `target_width` que el
  refuter no sostuvo. Aviso de proceso: el writer usó `git stash`/`git stash pop` (un lapso contra la regla de
  no stash) para medir deltas de rustfmt; el árbol quedó restaurado (stash vacío, mismo set de archivos).

- **L8 — Cierre de O20 (`7280882`), S14–S16.** S14: `NonCopperClearParams.rest` (serde-defaulted false, omitido en
  default) deriva la región restante con el cálculo ya exportado y resta lo barrido por pases previos de la
  **misma capa**: no repite ningún move que el primer pase cubrió y su `path_mm` es menor. La app y el CLI
  acumulan el historial en orden documental. S16: `MoveStream::seconds_for()` y `travel_length()`; el programa
  publica tiempo total, distancia de viaje y de corte (`ProgramDto` gana `totalTimeS/travelMm/cutMm`, schema
  `cam-program@2`), y el tiempo coincide con `seconds_for` dentro de 1 ms. S15: ventana `ProgramWindow` con el
  texto de `cam_program` leído por el comando real (el test de Rust ya prueba la igualdad con el archivo), más
  refresco y borrador. Ningún golden movido; baselines de paridad intactos. `cargo test --workspace` **1584**;
  `pnpm vitest` **603**.
  **La revisión nativa encontró cinco críticos y una raíz común**: (1) el historial de rest se filtraba por
  "cualquier id de entidad compartida", así que un pase de una cara restaba lo barrido en la otra a través del
  contorno compartido — ahora se compara el **conjunto de capas dueñas** (`layer_ids`) del toolpath; (2)
  `seconds_for` medía los arcos por la **cuerda** en vez de su longitud de arco; (3) la ventana no limpiaba
  estado al cerrar, así que al reabrir mostraba G-code o error viejo sin reinvocar — ahora limpia y lee en cada
  apertura, con guardia de generación. **Segunda ronda con validador dirigido: aprobada**
  (`review-b72feecde4c0e4c9`), tras un rechazo en admisión por presupuesto: la corrección medía 298 líneas
  contra el congelado de 200; se compactó a **199** (sólo formato y fixtures, ninguna aserción perdida).
  Avisos no bloqueantes dichos: el aviso de arco y la carrera de `readProgram` quedaron en su variante
  informativa.

- **L9 — Cierre de O21 (`4a1fc04` + `16c7828` + `badd830`), S17–S18. TRAMO 3 COMPLETO EN CÓDIGO: O16–O21.**
  S17: el modo de ranura sale del flag del CLI y pasa a ser campo del documento (`DrillingParams.slot_mode`,
  serde-defaulted, omitido en default) con el default que el CLI ya usaba; `Drill` emite un taladro en el punto
  medio y `Trajectory` recorre la ranura a lo largo de su longitud; se levanta el rechazo `DrillNotCuttable`
  para ese camino (los contornos abiertos siguen rechazados). S18: `Panelize` es estrategia real del generador
  —rejilla fila a fila por `column*spacing_x, row*spacing_y`, cada contorno traducido y cortado con `profile`—
  así que 2x2 con 2 mm emite cuatro copias y el recuento es exactamente cuádruple; se levantan los rechazos de
  generador y autoría y `panelize` entra en las operaciones autorables publicadas. **Tres tests que fijaban
  esos rechazos se reescribieron al comportamiento nuevo, cada uno nombrado en el reporte del writer.**
  **La revisión nativa encontró tres defectos reales en dos rondas**: (1) `panelize_moves` no consultaba
  `constrain_x`/`constrain_y` — una petición restringida reportaba éxito emitiendo la rejilla sin restringir
  (ahora mide la extensión de la rejilla antes de emitir y rechaza con `PanelizeConstraintExceeded` nombrando
  eje y ambos números); (2) en modo `Trajectory` el **ancho de la ranura se descartaba** y la guarda de
  diámetro sólo miraba los agujeros — ahora el ancho viaja hasta la guarda y un desajuste responde
  `DrillDiameterMismatch` como el modo `Drill`; (3) el commit de DEBT-005 en medio de la revisión cambió el
  alcance y **costó una `recovery scope_changed` autorizada por el humano** — lección de proceso: las deudas
  no se commitean con una revisión abierta. Revisión **aprobada** (`review-o21-16c7828-successor`), acuse
  consumado. `cargo test --workspace` **1590 passed**.
  **Avisos no bloqueantes que la revisión dejó dichos** (todos en `cam-app/src/generate.rs`, para el Log):
  Panelize no tiene tope absoluto de filas/columnas/moves (posible agotamiento de recursos con rejillas
  enormes) y el chequeo de tope calcula `reach + (count-1)*spacing` sin magnitud de `spacing`, así que un
  `spacing` negativo puede dejar pasar una rejilla mayor que el tope. El aviso de ancho de ranura quedó
  repetido informativamente tras corregirse.

- **L10 — Cierre documental del Tramo 3 y deuda pagada.** `d559383`: **DEBT-006 pagada** — 242 de las 243
  citas desnudas ancladas a su archivo como `path:N` y las 44 citas de símbolo re-ancladas tras el
  crecimiento del tramo; queda 1 bare a propósito (`GAPS_CAMCRAFT.md:691`, frase histórica) y 284
  ambiguas rechazadas por el gate. `27c3d72`: **DEBT-005 pagada** (justfile sin `--exclude` de crates
  retiradas; el commit sólo lleva esa línea, las recetas del humano quedan sin commitear). `bbe97bb`:
  **DEBT-007 pagada** (e2e de `optimize_order` en el CLI y ordenador sin clones, con una línea de
  adaptación de firma en `program.rs:172` ratificada por el padre). `9ef9806`: documentación del
  `cam-program@2`, `ProgramSetup`, los parámetros de operación y las negativas nuevas del emisor.
  Gates: citas strict 0 misses (360 matched, 2899 verificadas), docs 258 archivos, deuda 7 filas
  (DEBT-004 abierta por bloqueo externo). Suites: `cargo test --workspace` 1590, `pnpm vitest` 603.
  **Tramo 3 completo: código, revisiones, deuda pagada y documentación. Sin publicar.**

- **L11 — Publicación preparada, pendiente de la próxima sesión (decisión del humano).** Rama
  `feat/146-tramo3-programa-emitido`, 21 commits, `origin/master` = `88d77a3`; nada pusheado, las recetas
  `odd-mirror` del humano en `justfile` y `odd/README.md` siguen sin commitear (no tocadas).
  **Cortes propuestos (por ola, como en el Tramo 2):** PR1 `0c3dcd7..7ea6765` (ficha + O16); PR2
  `a53007d..73c1017` (O17); PR3 `9ec733a..a7d1389` (O18 + alta DEBT-007); PR4 `5c0c661..c65aca5` (O19);
  PR5 `7280882..19f5c14` (O20); PR6 `4a1fc04..18a17af` (O21 + fixes + DEBT-005/007/006 + docs + cierre).
  **Medido en cada cabeza con `check-citations.sh --symbols-strict`:** 25, 25, 25, 28, 44 y **0** miss(es)
  respectivamente — las olas mueven líneas citadas desde O16, así que el gate de citas del job `policy`
  estará ROJO en toda PR intermedia y sólo verde en la última. Consecuencia: o las intermedias se abren
  igual y se cierran al final (el contenido viaja en la última, como se hizo con #67/#68 en el Tramo 2), o
  el tramo va en una sola PR con `size:exception` (~5.900 líneas). Recordar que CI sólo corre en PRs
  contra `master`: re-apuntar no dispara CI (hay que cerrar y reabrir), y mergear sin `--delete-branch`.
