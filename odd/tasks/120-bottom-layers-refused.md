# 120 — las dos capas de cobre que nunca importaron

`kicad-2l-simple/bottom` y `kicad-2l-simple/silk-bottom` se rechazan con `the arrangement revisits a piece,
so its pieces cannot be chained closed` **a la tolerancia que la app usa hoy** (ε = 1e-6), no sólo al piso de
una centésima. El rechazo quedó escondido durante toda la investigación de las tareas
[117](117-arc-tolerance-procedure.md) y [118](118-arrangement-closure.md) porque el arnés del corpus corta
cada artefacto a 30 s y estas dos capas tardan **226 s** y **925 s** en fallar: aparecían como `TIMEOUT`, que
se lee como lentitud y no como rechazo. Una placa de dos caras que se abre sin su cobre inferior no sirve.
Estado: `open`.

- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/src/intersect.rs`
- `src-tauri/crates/cam-geom/src/offset.rs`
- `src-tauri/crates/cam-geom/tests/`
- `src-tauri/crates/cam-import/src/folder.rs`
- `src-tauri/crates/cam-import/tests/`
- `odd/tasks/120-bottom-layers-refused.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/src/intersect.rs`
- `src-tauri/crates/cam-geom/src/offset.rs`
- `src-tauri/crates/cam-geom/tests/`
- `src-tauri/crates/cam-import/src/folder.rs`
- `src-tauri/crates/cam-import/tests/`
- `odd/tasks/120-bottom-layers-refused.md`
- `odd/tasks/INDEX.md`

## Specs

- **S1 (decisión del owner, verbatim).** Reportado que estas dos capas no importan ni con la tolerancia de
  hoy, y propuesto abrir ficha propia en vez de forzarlas dentro de la [tarea 118](118-arrangement-closure.md),
  el owner respondió:

  ```text
  me parece genial
  ```

- **S2 (el rechazo se reproduce en segundos, desde la tolerancia de hoy).** Ventanas de `bottom` y
  `silk-bottom` que reproduzcan el rechazo a `uniform(1e-6)`, con su gemela verde, en segundos. La capa
  completa tarda 226 s y 925 s: no entra en ninguna unidad de trabajo y no se intenta. La ventana tiene que
  ser una subsecuencia fiel del flujo de comandos de la capa, como la que ya usa
  `tests/arrangement_closure.rs`.

- **S3 (el mecanismo se nombra, no se describe el síntoma).** Qué decisión de clasificación conserva o
  descarta qué pieza, en qué línea, con las distancias que deciden, y por qué el caso sobrevive a la familia de
  desacoples que [118](118-arrangement-closure.md) ya hizo (`d0d6c2e`). Si es la misma familia con otro sitio,
  decir cuál; si es otra cosa, describirla. Un diagnóstico que diga «falla a 1e-6» no sirve.

- **S4 (se arregla sin romper lo sano).** Las cuatro capas de `kicad-2l-simple` que hoy dan resultado idéntico
  en las dos tolerancias (`mask-top`, `mask-bottom`, `silk-top`, `outline`) conservan estado, contornos, área y
  tiempo. Las ventanas y los tests de [118](118-arrangement-closure.md) siguen verdes. Nada se degrada para
  ganar: no se acorta geometría, no se baja la tolerancia, no se saltea la capa.

- **S5 (el tiempo es parte del entregable, pero no se mezcla con la corrección).** Que una capa tarde 925 s en
  rechazarse es un defecto de rendimiento y vive en la [tarea 119](119-board-import-performance.md). Acá se
  exige que el arreglo **no empeore** el tiempo medido y que reporte el número; mejorarlo es bienvenido, pero
  no es el criterio de cierre de esta ficha.

- **S6 (las dos capas importan por el camino de la app).** Un test que importe la carpeta con
  `ImportOptions::default()` y compruebe que las capas de cobre inferior y de serigrafía inferior llegan al
  documento con su geometría, con un techo de tiempo declarado y justificado. Si ese techo no se puede cumplir
  sin la [tarea 119](119-board-import-performance.md), se dice y el test queda pineado con el número real en
  lugar de esconderse.

## Tasks

| ID  | Tarea                                                                                                                           | Specs  | Ruta   | Commit |
| --- | ------------------------------------------------------------------------------------------------------------------------------- | ------ | ------ | ------ |
| T1  | Reproducir el rechazo de las dos capas a ε=1e-6 en ventanas de segundos y nombrar el mecanismo con sus distancias               | S2, S3 | worker | —      |
| T2  | Arreglar la causa sin mover las cuatro capas sanas ni las testigos de 118, reportando el tiempo antes y después                 | S4, S5 | worker | —      |
| T3  | Cierre: importación de la placa por el camino de la app con techo de tiempo declarado, ficha e INDEX, verificador independiente | S6     | parent | —      |

## Log

- **L1 (decisión del owner, verbatim).** «me parece genial», ante la propuesta de abrir ficha propia para
  `bottom` y `silk-bottom` en lugar de forzarlas dentro de la [tarea 118](118-arrangement-closure.md).
- **L2 (evidencia de partida, medida por el padre).** Sonda sobre las siete capas de `kicad-2l-simple` × dos
  tolerancias (2965 s, log `/tmp/118-measure.log`): `bottom` se rechaza a ε=1e-6 en `command 1936` tras
  **226,6 s**; `silk-bottom` se rechaza a ε=1e-6 en `command 4158` tras **925 s**. Ambas capas tienen el mismo
  mensaje que motivó 115/118: `the arrangement revisits a piece, so its pieces cannot be chained closed`. Las
  otras cinco capas de la placa, a la misma tolerancia, componen.
- **L3 (por qué no estaba en la 118).** La [tarea 118](118-arrangement-closure.md) arregló la familia de
  decisiones que contestaban «¿son lo mismo?» con la tolerancia de comparación, y con eso cuatro capas pasan a
  dar resultado idéntico en las dos tolerancias. Estas dos siguen rechazándose **incluso con ε fino**, así que
  no son el mismo defecto: si lo fueran, `d0d6c2e` las habría movido. Y su costo —hasta 15 minutos por
  capa— hace que no quepan en una unidad de trabajo acotada sin partir el problema primero.
- **L4 (deuda de medición que esta ficha corrige).** El arnés del corpus corta cada artefacto a 30 s, y por eso
  estas dos capas figuraban como `TIMEOUT` desde la [tarea 110](110-gaps-resurvey.md) en adelante: un rechazo
  de geometría se leía como un problema de velocidad. El primer paso hacia cualquier arreglo es que ese corte
  deje de esconder un rechazo, cosa que se resuelve reportando el motivo además del estado —lo que el
  instrumento ya hace desde `4463324`— y midiendo sin el techo cuando la pregunta es de corrección.
- **L5 (dependencia de orden).** Esta ficha toca `boolean.rs`, que la unidad en curso de la
  [tarea 118](118-arrangement-closure.md) está modificando para `top`. Arranca cuando esa unidad cierre, no en
  paralelo: dos writers en el mismo archivo es cómo se pierde trabajo.
