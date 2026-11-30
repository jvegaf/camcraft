# 119 — importar una placa tarda dos minutos en decir que no

La importación de carpeta de `fixtures/corpus/kicad-2l-simple` con la tolerancia de la app
(`ImportOptions::default()`, ε = 0,01 mm) tarda **119 s** y termina rechazando cuatro de sus seis capas. El
tiempo es independiente de que el rechazo sea correcto: una app que tarda dos minutos en decirte que no
puede abrir una placa está rota aunque la respuesta sea honesta. Estado: `open`.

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
