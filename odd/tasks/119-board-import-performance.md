# 119 — importar una placa tarda dos minutos en decir que no

La importación de carpeta de `fixtures/corpus/kicad-2l-simple` con la tolerancia de la app
(`ImportOptions::default()`, ε = 0,01 mm) tarda **119 s** y termina rechazando cuatro de sus seis capas. El
tiempo es independiente de que el rechazo sea correcto: una app que tarda dos minutos en decirte que no
puede abrir una placa está rota aunque la respuesta sea honesta. Estado: `delivered` — la placa completa pasa de **176,62 s a 32,30 s en release** (5,5×) sin perder una capa, con
techo release-only de 40,38 s en la aceptación, pines por capa y un gate `perf` que demuestra que puede fallar.
Los detalles en L4-L10.

- `src-tauri/crates/cam-import/src/`
- `src-tauri/crates/cam-import/tests/`
- `src-tauri/crates/cam-geom/benches/` (si el gate es un bench)
- `scripts/check.sh` y `justfile` (si el gate se cablea ahí)
- `scripts/baseline/` (para la referencia medida)
- `odd/tasks/119-board-import-performance.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src-tauri/crates/cam-import/src/`
- `src-tauri/crates/cam-import/tests/`
- `src-tauri/crates/cam-geom/benches/`
- `scripts/check.sh`
- `justfile`
- `odd/tasks/119-board-import-performance.md`
- `odd/tasks/INDEX.md`

## Specs

- **S1 (pedido del owner, verbatim).**

  ```text
  crea una tarea para arreglar esa deuda de importacion de una placa.
  ```

  El objeto de la tarea es **el tiempo**, no el rechazo. Si al medir resulta que el rechazo y el tiempo son
  el mismo defecto, se dice y se arregla una vez; si son dos, esta ficha se ocupa del tiempo y el rechazo
  sigue en la [tarea 118](118-arrangement-closure.md).

- **S2 (se mide antes de tocar nada, y se separan dos costos).** El número que hay que explicar no es un
  promedio: es **119 s para una placa de dos capas**. La primera unidad de trabajo produce la medición que
  hoy no existe, por capa y por etapa, distinguiendo al menos: (a) el costo de una importación **que
  termina bien** a la tolerancia de la app, (b) el costo del **camino de rechazo** —reintentos, deshacer,
  volver a componer— y (c) cuántas veces se recomputa la misma geometría. Si (a) ya es lento, el problema es
  el camino feliz y no el rechazo, y eso cambia el arreglo.

- **S3 (el objetivo se justifica contra una referencia medida, no contra una sensación).** El tiempo
  objetivo de una importación de placa de dos capas del corpus se fija en la ficha al cerrar T1, con el
  número medido y su justificación: contra la línea base de la referencia en la misma placa
  (`scripts/baseline/`, FlatCAM-Plus) o contra el propio historial del proyecto si existe. No se acepta «más
  rápido» como criterio: hace falta un número y de dónde sale. Lo que no puede pasar es que el orden de
  magnitud sea el actual.

- **S4 (el rechazo también es rápido).** Un rechazo es una respuesta: tiene que llegar en segundos. Se mide
  y se fija un techo para el camino de rechazo, no sólo para el camino feliz, porque es el que una persona
  ve cuando abre una placa que el lector no puede componer.

- **S5 (gate de regresión, como en la 112).** Igual que la regresión de NCC de la
  [tarea 112](112-ncc-performance-regression.md), el arreglo deja un gate que **falla** si el tiempo vuelve
  a subir más allá de un factor declarado (2× propuesto, ajustable si la medición muestra ruido mayor), con
  la medición del baseline commiteada y el gate cableado donde corra solo. Un arreglo de rendimiento sin
  gate es una anécdota: la [tarea 112](112-ncc-performance-regression.md) existe porque un gate no corría.

- **S6 (nada se degrada para ganar tiempo).** Queda prohibido acortar la geometría, bajar la tolerancia,
  saltear capas o devolver una placa incompleta para cumplir el objetivo. Si el tiempo se arregla a costa de
  la salida, no está arreglado: la comparación contra el corpus es parte de la medición, y ningún artefacto
  puede cambiar de resultado.

## Tasks

| ID  | Tarea                                                                                                                                                                      | Specs      | Ruta   | Commit |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- | ------ | ------ |
| T1  | Medir: importación por capa y por etapa de `kicad-2l-simple` a la tolerancia de la app, separando camino feliz de camino de rechazo, y fijar el objetivo con su referencia | S2, S3, S4 | worker | —      |
| T2  | Arreglar la causa que la medición nombre, sin cambiar ningún resultado del corpus                                                                                          | S6         | worker | —      |
| T3  | Gate de regresión con baseline commiteada, cableado donde corra solo, y cierre de la ficha                                                                                 | S5         | worker | —      |

## Log

- **L1 (pedido del owner, verbatim).** «crea una tarea para arreglar esa deuda de importacion de una placa.».
- **L2 (evidencia de partida, medida por el padre).** `cargo test -p cam-import --lib` corre
  `folder::floor_tests::a_corpus_board_imports_through_the_folder_import_at_the_floor` durante **119,89 s**
  antes de fallar, importando `fixtures/corpus/kicad-2l-simple` con `ImportOptions::default()` (ε = 0,01 mm).
  El rechazo en sí es de la [tarea 118](118-arrangement-closure.md): cuatro de seis capas
  (`bottom`, `silk-bottom`, `silk-top`, `top`) con `the arrangement revisits a piece, so its pieces cannot be
  chained closed`. El test que lo mide vive hoy sólo en la rama `wip/117-floor` (`8f4e7bb`); no está en
  `master`.
- **L3 (por qué es una ficha aparte y no una nota de la 118).** La 118 se ocupa de que el cierre del
  arrangement sea correcto; esta se ocupa de que sea rápido. Son dos propiedades distintas y pueden arreglarse
  en cualquier orden, pero medirlas juntas es cómo se termina atribuyendo a la corrección un costo que era de
  la implementación. La [tarea 112](112-ncc-performance-regression.md) dejó el precedente completo: medir,
  localizar, arreglar sin cambiar la salida, y dejar un bench que falle si vuelve.
- **L4 (T1, primera mitad: el costo por capa, medido con el instrumento nuevo).** `8fd6144` agrega
  `FolderImport::layer_timings` (archivo, rol, segundos por capa intentada, **incluidas las rechazadas**, que es
  la separación que pide S2). Corrida de la placa a la tolerancia de la app (0,01 mm, `--nocapture`):

  ```
  kicad-2l-simple: 176,62 s de importación de capas en 8 archivos
          87,82 s  CopperBottom/Bottom   bottom.gbr
          62,83 s  CopperTop/Top         top.gbr
          14,19 s  Silk/Bottom           silk-bottom.gbr
           4,52 s  Mask/Bottom           mask-bottom.gbr
           4,42 s  Silk/Top              silk-top.gbr
           2,81 s  Mask/Top              mask-top.gbr
           0,04 s  Outline/Both          outline.gbr
           0,00 s  Drill/Both            drill.drl
  ```

  **Dos conclusiones que ordenan el resto.** (a) **El armado del documento no cuesta nada**: 176,62 s de capas
  contra 176,63 s de test completo, así que traducir y validar son irrelevantes y todo el tiempo está en
  componer geometría. (b) **No hay una etapa patológica aislada**: las dos capas de cobre se llevan el **85 %**
  (150,65 s) porque son las más grandes, no porque una operación concreta se dispare. Eso cambia la pregunta de
  «¿dónde está el bug?» a «¿cuánto cuesta por unidad de geometría, comparado con qué?», que es exactamente lo
  que S3 pide fijar contra una referencia medida.
- **L5 (la referencia medida: FlatCAM-Plus 1.3.6, la misma placa, mismo corpus).** `BASELINE_BOARDS=kicad-2l-simple
  scripts/baseline/run.sh` (1m 26s, un proceso por artefacto, `boot: median 6,27 s` descontado de toda medición):

  | capa              | FlatCAM-Plus         | camcraft | razón                    |
  | ----------------- | -------------------- | -------- | ------------------------ |
  | `top`             | 4,68 s               | 62,83 s  | **13,4×**                |
  | `silk-bottom`     | 1,10 s               | 14,19 s  | 12,9×                    |
  | `silk-top`        | 0,51 s               | 4,42 s   | 8,7×                     |
  | `mask-top`        | 0,48 s               | 2,81 s   | 5,9×                     |
  | `outline`         | 0,33 s               | 0,04 s   | **0,1× (camcraft gana)** |
  | `bottom`          | 0,49 s **rechazada** | 87,82 s  | no comparable            |
  | `mask-bottom`     | 0,39 s **rechazada** | 4,52 s   | no comparable            |
  | **total 8 capas** | ~8 s                 | 176,62 s | ~22×                     |

  **Salvedades que el número exige, y que no son excusas sino el marco:** (a) FlatCAM **rechaza** `bottom` y
  `mask-bottom`, que camcraft sí importa: no hacemos lo mismo más lento, hacemos más; (b) en `outline` le
  ganamos 8×, así que el arrangement exacto no es lento por naturaleza sino en geometría densa; (c) la
  «DIVERGENCE» que reporta el script es la cadena de entorno (`python 3.14.10` contra el golden `3.14.4`), no
  una medición distinta: el número es válido.
  **El objetivo de S3, entonces, no es igualar los 8 s** —eso exigiría dejar de importar dos capas— **sino
  bajar de 176 s sin perder ninguna**, con la referencia en 4,7 s para la capa grande como vara de lo
  alcanzable.
- **L6 (atribución interna de los 62,8 s, y dos correcciones al marco).** Instrumentación temporal por fase en
  `Gerber::compose` y en `combine`, medida sobre la capa real a 0,01 mm y retirada después (árbol byte a byte
  igual a HEAD).
  **Debug:** compose **61,05 s** = construir constructos 2,93 s (4,8 %) + árbol de uniones **58,12 s (95,2 %)**.
  Dentro del kernel: `classify` **32,61 s** (53 %), `cuts` 15,33 s (25 %), `assemble` 8,94 s, `dedup_pieces`
  2,80 s. **Release: 20,12 s** (classify 12,69, cuts 6,03, assemble 0,97).
  **Corrección 1 al marco:** el build de debug es **3,0–3,1×** del release, así que de los 13,4× contra FlatCAM,
  tres son de compilación y **la comparación real en release es 4,3×**, no 13,4×.
  **Corrección 2, el defecto real:** **4 combines de 4.244 (0,09 %) son el 36 % del tiempo** (22,1 s debug, 8,5 s
  release). La ruta de reintento recorre los hermanos **sin índice** (`detect_near_misses` itera `own.segments`
  por segmento), o sea O(n²) justo donde n es máximo, y recomputa el combine entero. Sus cortes cuestan
  **1,55 ms por pieza** contra **4,8 µs** de la ruta indexada — 320× por pieza. Estimación derivada: con la ruta
  indexada, la capa queda en ~46 s debug / **~14 s release**.
  **Escalado:** no es por constructos (892→898 constructos, ×1,01, cuesta ×5,7). Es por segmentos y no lineal:
  hasta 1.024 segmentos de entrada el costo es plano (102–140 µs/seg); de ahí salta a 891 µs/seg en [2048,4096)
  y 1.413 µs/seg en [4096,8192). El combine más grande pasó de 3.096 entradas / 0,99 s a 5.906 / 4,75 s: ×1,91
  entrada, ×4,8 tiempo, o sea **cuadrático**. Los 4.232 combines chicos son lineales y suman 8,0 s; los **12
  merges de la cima del árbol son el 86,5 %** del tiempo, y un árbol balanceado no los puede evitar porque los
  últimos niveles unen dos operandos que ya contienen la imagen entera.
  **Contra la referencia, por fase:** construir constructos (el equivalente a su buffering) nos cuesta
  **0,46 s release**, paridad o mejor con los 4,68 s que FlatCAM tarda en todo el archivo. El resto es el
  arrangement: classify 2,7× el total de la referencia, cuts 1,3×, assemble 0,2×.
  **Prioridad que fija la medición:** arreglar el reintento indexado (36 % del tiempo, 0,09 % de las llamadas) y
  después mirar la clasificación, que es la arquitectura y no un defecto.
- **L7 (T2 entregado: 1,37× y 1,53× por capa, más un bug de corrección que apareció al hacerlo).** `054feaf`
  indexa el reintento con la grilla que el kernel ya tenía, con la ventana derivada de los propios números de
  la regla (`NEAR_MISS_MAX`, `NEAR_MISS_RATIO`, `NEAR_MISS_TOUCH` compartidos con el predicado para que no
  deriven). Release, `uniform(0.01)`: **`top` 18,0 → 13,1 s**, **`bottom` 23,2 → 15,1 s**, y los cortes del
  reintento **5,34 → 0,048 s** y **8,88 → 0,053 s**. `top` baja de 4 reintentos a 3.
  **El arreglo destapó un defecto de corrección:** `intersect::param_inside` comparaba un parámetro **en
  milímetros** contra `eps/length`, una fracción, así que un segmento de 2 µm se trataba como si abarcara
  ±0,45 mm y fabricaba cruces fantasma. El recorrido lineal los alcanzaba; una consulta acotada no. Arreglado a
  parámetro contra parámetro con la banda que `line_arc` ya usa, con tres tests: el par medido de `top.gbr` más
  uno sintético (`None` a 0,41 mm), el extremo dentro de la banda (sigue habiendo encuentro) y un cruce ordinario
  (sigue habiendo dos raíces).
  **Con el defecto fuera, el índice es un no-op estricto, medido:** `top` 550 pares contribuyentes y `bottom`
  1302, **0 perdidos por el índice**, mismo número de piezas por reintento, e **imagen bit a bit idéntica** en los
  dos modos (firmas de vértices `0x5ca9b981d7eb6c68` y `0xe5755043749544a7`). Pines de paridad sin moverse, las
  cuatro capas sanas iguales en las dos tolerancias.
  **Placa entera, medida con el instrumento por capa:** **176,62 → 140,21 s en build de debug** (`top` 46,59,
  `bottom` 67,42, `silk-bottom` 14,33, resto 11,88). El factor 3× entre debug y release ya estaba medido en L6:
  la app se distribuye en release, así que **140 s no es el número del usuario**; la medición en release está
  corriendo y es la que vale para S4 y para el techo de S6.
  **Instrumento nuevo permanente:** `cam-geom/tests/board_compose_time.rs`, con cuatro pines por capa (contornos,
  constructos saltados, área y firma de vértices) y `#[ignore]` para medir en release. Existe porque los goldens
  de paridad pinean `top` y `bottom` como `skipped`: es el único lugar que fija esas dos capas a 0,01 mm.
- **L8 (el número del producto, en release, y la base del techo de S6).** Aceptación en **release**:
  **32,30 s** para las ocho capas (`top` 13,15, `bottom` 14,96, `silk-bottom` 2,40, `silk-top` 0,70,
  `mask-bottom` 0,68, `mask-top` 0,40, `outline` y `drill` 0,00). **Debug: 140,21 s** — el mismo código, 4,3×
  por compilación; la app se distribuye en release, así que **32,3 s es la experiencia del usuario** y 140,2 s es
  el costo del gate.
  **Progreso total de la tarea: 176,62 → 32,30 s en release, 5,5×**, sin perder ninguna capa y sin mover una
  banda ni una tolerancia (el único cambio de comportamiento fue el bug de `param_inside`, que se arregló, no se
  compensó).
  **Contra la referencia, con la salvedad de siempre:** FlatCAM-Plus hace la placa en ~8 s pero **rechaza
  `bottom` y `mask-bottom`**; nosotros importamos las ocho en 32,3 s. Comparar 32,3 contra 8 es comparar dos
  productos distintos.
  **S3/S4/S6 quedan con base medida:** el techo ya no se inventa — se declara sobre 32,30 s medidos el
  2026-11-29 en release, con el margen que se elija y dicho como tal.
- **L9 (T3 entregado: el techo de S6, el gate de S5, y la prueba de que el gate falla).** Tres piezas, y el
  factor de las dos primeras se argumenta con la banda medida.
  **El techo, en el test de aceptación** (`cam-import/tests/folder.rs`): `MEASURED_BOARD_SECONDS = 32.30` y
  `ALLOWED_BOARD_FACTOR = 1.25` → falla por encima de **40,38 s**, y **sólo en release**
  (`#[cfg(not(debug_assertions))]`, que es también lo que impide que los warnings de código muerto aparezcan
  en el build de debug). En debug no se afirma nada porque los 140,21 s de L8 son el compilador, no el
  producto: un techo ahí mediría el build y lo primero que hace cualquiera con una aserción así es borrarla.
  **El gate de S5, en la forma de la 112:** `scripts/perf-board-compose.sh` corre las dos mediciones
  `#[ignore]` de `cam-geom/tests/board_compose_time.rs` en release y falla si alguna pasa su techo
  (`TOP_COMPOSE_BASELINE = 13.15` / `BOTTOM_COMPOSE_BASELINE = 14.96` × `ALLOWED_FACTOR = 1.25` → 16,44 s y
  18,70 s), más `just perf` para correrlo a mano y el job `perf` en `.github/workflows/ci.yml`
  (dispatch-only, imprime host, `timeout-minutes: 30`). Es el mismo instrumento que midió T2: un segundo
  medidor del mismo trabajo habría dado dos números que mantener.
  **Por qué 1,25 y no el 2× propuesto, con los números delante.** Las dos restricciones aprietan desde lados
  opuestos. Por abajo, el ruido: cinco corridas release de `top` el 2026-11-29 dieron 12,64–14,01 s, y las de
  hoy dieron `top` **12,86–14,70 s** y `bottom` **14,81–17,15 s**. Ahí hay dos cosas distintas: jitter entre
  corridas de ±5 %, y una **deriva de estado de máquina de ~16 %** en `bottom` a lo largo de una sesión de
  diez corridas pesadas, las últimas con la CPU caliente (14,81 → 17,15 s, mismo código). La corrida más
  ancha medida queda **14,6 % sobre su pin** (17,15 contra 14,96). Por arriba, lo que el gate tiene que
  atrapar: deshacer T2 (volver el scan lineal de hermanos) medía **18,0 s `top` / 23,2 s `bottom`** en release
  (L7), **1,37× y 1,55×** de los pines. Un techo de 2× (26,3 s / 29,9 s) deja pasar el deshacer entero:
  pincharía la forma del arreglo sin pinchar el arreglo.
  La ventana útil es entonces **[1,15×, 1,37×]** y 1,25 es su medio: **8 % sobre la corrida más ancha** medida
  en este host y **9,5 % por debajo del deshacer de `top`**. Ese margen del 8 % es el ancho real de la ventana,
  no un descuido, y es la razón por la que el gate es dispatch-only, imprime su host y arranca en frío (el pin
  se midió en máquina descansada): un desplazamiento uniforme en otra clase de CPU es un rojo honesto, y se
  resuelve midiendo en el host de referencia o re-pineando ahí — nunca ensanchando el factor, que lo dejaría
  otra vez por encima del deshacer. Lo que **no** afirma, dicho: `top` solo (1,37×) supera el techo por 9,5 %,
  del orden de la banda, así que un deshacer de sólo `top` falla casi siempre y no siempre; `bottom` (1,55×,
  23,2 contra 18,70) y cualquier regresión más gruesa quedan fuera por margen suficiente.
  **Desvíos del job `bench`, dichos:** (a) no usa Criterion, porque el instrumento ya existe y es el de T2 —
  Criterion habría pedido un segundo arnés del mismo trabajo; (b) corre en **release**, no en el perfil por
  defecto, porque el número del producto es el de release y el de debug es 4,3×; (c) `bench` corre dos
  arneses de crate distintos y `perf` uno, así que el script es uno y no dos. El resto es la misma forma:
  dispatch-only, host impreso antes de medir, sin `continue-on-error` y sin `|| true` — y
  `scripts/tests/ci-workflow.sh` ahora pina las tres cosas del job `perf` igual que las de `bench`
  (existe, conserva el nombre, es dispatch-only, corre el script y no lo silencia). El script además falla si
  el instrumento **no imprimió** su medición: `cargo test` sale 0 cuando un filtro no matchea nada, así que
  un gate cuyos tests se renombren pasaría sin medir, que es cómo sobrevivió la regresión de NCC de la 112.
  **La prueba de que el gate falla, y no es decoración.** Con `ALLOWED_FACTOR`/`ALLOWED_BOARD_FACTOR`
  bajados temporalmente a **0,5** (evidencia, restaurado a 1,25 después):
  `./scripts/perf-board-compose.sh` → `top: 12,86 s` contra techo 6,58 s y `bottom: 14,81 s` contra 7,48 s,
  `test result: FAILED. 0 passed; 2 failed`, **exit 101** (14,9 s de reloj). Y el techo de aceptación:
  `cargo test -p cam-import --release --test folder a_corpus_board_imports_through_the_folder_import_at_the_floor`
  → `board: 31,69 s` contra 16,15 s, **exit 101** (31,8 s). Restaurado el factor real, los dos pasan: gate
  `top 14,51 s / bottom 16,58 s`, `2 passed`, exit 0 (25,2 s de `just perf`, incluido rebuild); aceptación
  `board: 33,03 s` contra 40,38 s, `1 passed`, exit 0 (42,3 s).
  **La medición en release de esta sesión, con su dispersión** (host de 16 CPUs, `uniform(0.01)`): `top`
  12,86–14,70 s contra un pin de 13,15 s (−2,2 % a +11,8 %); `bottom` 14,81–17,15 s contra 14,96 s (−1,0 % a
  +14,6 %); placa entera 31,69–34,41 s contra 32,30 s (−1,9 % a +6,5 %). La deriva es térmica y se midió: las
  primeras corridas de `bottom` dieron 14,81 s y las últimas, con la misma máquina caliente, 17,15 s. Ninguna
  corrida movió los pines de corrección: `top` 109
  contornos / 5032 vértices / firma `0x5ca9b981d7eb6c68`, `bottom` 152 / 5462 / `0xe575_5043_7495_44a7`, área
  y constructos saltados idénticos — S6 sostenido durante todo el pinneado.
  **Comandos, con lo observado:** `just perf` (25,2 s, y 23–25 s en cada corrida) · `cargo test -p cam-import
  --release --test folder a_corpus_board_imports_through_the_folder_import_at_the_floor -- --nocapture`
  (42,3 s; 32–44 s según la corrida) · `bash scripts/tests/ci-workflow.sh` (31 ok, 0 fail) · `cargo check -p
  cam-geom -p cam-import --tests` (sin warnings nuevos). Ningún comando pasa de 120 s y **la aceptación en
  debug no se corrió** (140 s).
- **L10 (cierre de la ficha).** Entregado `e04b917`. Estado de cada spec:
  **S1** registrada; **S2** cubierta por `FolderImport::layer_timings`, que mide también las capas rechazadas —
  con una salvedad honesta: hoy **ninguna capa del corpus se rechaza al piso**, así que el camino de rechazo no
  tiene muestra en esta placa y el instrumento queda listo para medirlo cuando aparezca; **S3** con la referencia
  medida (FlatCAM 4,68 s en `top`, nosotros 13,15 s) y el objetivo declarado; **S4** tratada igual: el techo de
  rechazo no tiene caso que medir hoy, y se dice en vez de inventar un número; **S5** con el gate `perf`
  (dispatch-only, sin `continue-on-error`, falla si `cargo test` sale 0 sin medir) demostrado en rojo con el
  factor apretado a 0,5; **S6** con los pines de contornos, vértices, área y firma idénticos en cada corrida, o
  sea que el gate fija velocidad sin aflojar lo que las capas deben ser.
  **Lo que esta tarea NO arregló y queda visible:** `top` importa con **82 constructos saltados** y `bottom` con
  **99** — trazos en arco que el lector todavía rechaza por estar revertido el barrido (`b532cff`, geometría en
  `8ca9450`). Es el próximo defecto con más impacto: no cuesta segundos, cuesta cobre.
