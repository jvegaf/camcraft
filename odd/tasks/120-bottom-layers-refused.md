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
- **L5 (T1: dos mecanismos distintos, y una corrección de L2).** Reproducidas las dos en segundos, con ventanas
  que son subsecuencias fieles del flujo de comandos y sus gemelas verdes:
  `bottom` comandos `[623,641)` al piso → rechazo en **0,05 s** («command 16»); la misma ventana a 1e-6 compone
  5 contornos; `[623,633)` al piso compone 3. `silk-bottom` comandos `[4145,4152)+[4575,4582)` a 1e-6 → rechazo
  en **0,00 s** («command 13»); `[4145,4152)` compone 1 contorno en las dos tolerancias.
  **Corrección:** `bottom` **no se rechaza a ε=1e-6** en HEAD: compone la capa entera en 86,35 s (152
  contornos, 102 constructos saltados), y el árbol de unión de la propia capa lo confirma (81 s). Los 226,6 s y
  el command 1936 de L2 son una medición **previa a `d0d6c2e`**, el mismo arrastre que L9 encontró para `top`.
  Lo que sí se rechaza es `bottom` **al piso**, que es lo que la app entrega.
  **Mecanismo 1 — `silk-bottom`, dos tapas colineales duplicadas.** La decisión es `drop_doubled_edges`
  (`boolean.rs:2914`), con test de descarte `covered(...) && on_material_side(...)` (`:2955-2958`); el lado se
  decide con `(end - start).cross(point - start) > 0.0` (`:2975`). Dos copias de un paralelogramo de
  0,70×0,15 mm, la segunda desplazada `(1e-6, -1e-6)` mm: `|v| = 1,414213558802549e-6`, y `v` es **paralelo**
  a las aristas cortas, así que `cross = 0.0` **exacto** en los dos sentidos y `> 0.0` es falso para ambas:
  las dos tapas sobreviven. Los extremos que quedan están a **0,149999615 mm** — 150 000 bandas de soldadura,
  3,7e7 ventanas de reparación: ninguna banda los empareja y `assemble` se niega en `:1018`.
  **Mecanismo 2 — `bottom` al piso, dos discos coincidentes cortados distinto.** El trazo del command 639 mide
  **1 nm**, así que su contorno es la misma tapa de inicio dibujada otra vez, con centros a **0,5 nm**. Los dos
  círculos son la misma arista según la banda (2 nm) pero están **cortados distinto**: el primero por los otros
  trazos de su red (arcos de 45°/135° más un arco de 325 nm), el segundo en arcos de 90°. `covered` compara
  **piezas enteras** (`:2937-2942`), así que no puede reconciliar los dos conjuntos de cortes: descarta un arco
  de 325 nm de la primera copia y conserva el de 90° de la segunda. Queda un grado 1 a **325 nm** y un grado 3
  a **0,5 nm** (dos puntos soldados por la banda de 1 nm); la reparación cerraría los 325 nm sin esfuerzo, pero
  `:2239` la condiciona a `d3 == 0 && d4p == 0` y el grado 3 la apaga.
  **Por qué sobreviven a `d0d6c2e`:** no son de la familia ε-vs-resolución. A `1e-6` ε _es_ la resolución, así
  que re-escalar cualquiera de los siete sitios de L5 no cambia la respuesta; al piso las bandas ya están
  desacopladas (2 nm, sondas 1 nm). `d0d6c2e` arregló una guarda que vetaba una reparación; acá la reparación
  es imposible por distancia (mecanismo 1) o no se pide nunca (mecanismo 2).
  **Defecto adicional detectado y no corregido:** el comentario de `boolean.rs:110-113` afirma que la banda es
  2 µm en la resolución y 20 µm en el piso; `2 * 1e-6` mm son **2 nm** en los dos casos. Otra afirmación sin su
  código, y va en T2.
- **L6 (T2 entregado y la importación de placa medida: seis de siete, y un tercer mecanismo).** `ed4eb84` arregla
  los dos mecanismos de L5 en su raíz: la decisión de arista doble pasa a ser identidad (misma curva en la banda
  - mismo sentido de recorrido + quién contribuyó primero) en vez de un signo que en el empate vale cero, y el
    test de un solo círculo de `arc_arc` lleva el holgura propia de la aritmética (16 ULP de la magnitud de la
    coordenada) para que un par a 0,5 nm con banda de 1 nm no se lea como dos círculos que se cruzan por 1,2e-14
    mm de redondeo. Medido y **rechazado** el atajo de ensanchar la condición `d3 == 0` de la reparación: cierra
    los 325 nm y deja el grado 3 rompiendo la caminata.
    **Importación de placa por el camino de la app, medida sin el corte de 30 s (350,49 s, la primera vez que se
  corre hasta el final):** falla **una sola capa**, `top.gbr`, `command 1529`, y con un mensaje distinto:
    `the arrangement is finer than the tolerance can resolve`. Cero ocurrencias de `revisits a piece` en toda la
    importación: los dos mecanismos de L5 están cerrados también por el camino de la app, y `bottom` y
    `silk-bottom` **sí** importan.
    **El tercer mecanismo es el de 118 L10**, el que se había registrado como «no evidenciado como necesario para
    el piso»: una pieza junto a la cual no se puede colocar ninguna sonda no se puede clasificar nunca, porque
    las sondas laterales están topadas a `length / 2` y la banda de respuesta es la numérica (1 µm); toda pieza
    ≤ 2 µm es irresoluble y `decide_indexed` se niega antes de que la contracción corra. Ahora **sí** está
    evidenciado como el último bloqueo del camino de la app.
    **Y el tiempo, medido por primera vez con este instrumento:** 350,49 s para una placa de dos capas que
    termina en rechazo. Es el dato de partida real de la [tarea 119](119-board-import-performance.md).
