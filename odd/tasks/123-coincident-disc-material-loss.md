# 123 — dos discos a 142 nm pierden el 99,6 % de su cobre, y nadie se niega

Al piso (`TolerancePolicy::standard()`, 0,01 mm), dos discos de **0,100 mm** flasheados con centros a **142 nm**
componen **dos lascas** de `1,42e-5` mm² cada una en vez de un área de `0,007854` mm²: **se pierde el 99,6 % del
material** y **no hay rechazo**. A `uniform(1e-9)` y a `uniform(1e-6)` los mismos dos discos componen
correctamente. Estado: `open`.

- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/src/intersect.rs`
- `src-tauri/crates/cam-geom/tests/`
- `odd/tasks/123-coincident-disc-material-loss.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/src/intersect.rs`
- `src-tauri/crates/cam-geom/tests/`
- `odd/tasks/123-coincident-disc-material-loss.md`
- `odd/tasks/INDEX.md`

## Specs

- **S1 (el hallazgo, medido por un tercero y a confirmar antes de creerlo).** Dos discos de radio 0,050 mm con
  centros a 142 nm, unidos a la política del piso, dan dos lascas de `1,42e-5` mm² en vez de `0,007854` mm²; a
  `uniform(1e-9)` y `uniform(1e-6)` dan lo correcto. Antes de diseñar nada: **reproducirlo** y confirmar el
  número, incluidas las áreas y si hay o no rechazo.
- **S2 (es el mismo agujero que la [tarea 122](122-arrangement-fallback-cost.md) L7 nombró).** El reintento de
  near-miss trata toda brecha dentro de `epsilon` como ya resuelta, y la soldadura es la banda numérica: el
  intervalo **(1 nm, 10 µm] no lo maneja nadie** al piso. Esta ficha decide qué debe pasar en ese intervalo para
  una coincidencia de esta forma, y lo hace con la medición delante.
- **S3 (perder material en silencio es el peor resultado posible).** Un contorno mal cerrado sin mensaje es peor
  que un rechazo: la placa se abre, el cobre no está y nada lo dice. La propiedad que tiene que valer al cerrar
  esta ficha: **o el área es la correcta o hay un rechazo con nombre**. Nada intermedio silencioso.
- **S4 (la forma no se arregla ensanchando a ciegas).** La [tarea 122](122-arrangement-fallback-cost.md) L7 midió
  que ensanchar la banda de identidad a 3 nm cuesta `kicad-2l-simple/{top,bottom}` (1 383 mm² de cobre) y no
  destraba ningún cuelgue. Cualquier cambio de banda acá tiene que pasar por el corpus entero —53 artefactos,
  37 pineados como `parsed`— y demostrar que no pierde material en ningún lado.
- **S5 (el corpus no lo ve).** Ningún artefacto pineado contiene el caso; el hallazgo salió de una prueba
  sintética mientras se revisaba la [tarea 122](122-arrangement-fallback-cost.md). El cierre pide un test que lo
  fije, porque un caso que sólo aparece una vez no vuelve a aparecer hasta que vuelve a romperse.

## Tasks

| ID  | Tarea                                                                                                                       | Specs  | Ruta   | Commit |
| --- | --------------------------------------------------------------------------------------------------------------------------- | ------ | ------ | ------ |
| T1  | Reproducir el caso sintético, medir áreas y ausencia de rechazo, y decir en qué intervalo de tolerancia cambia el resultado | S1, S2 | worker | —      |
| T2  | Decidir y arreglar: o área correcta o rechazo con nombre, sin ensanchar una banda sin corpus                                | S3, S4 | worker | —      |
| T3  | Cierre: corpus entero medido, test que fija el caso, ficha e INDEX, verificador independiente                               | S5     | parent | —      |

## Log

- **L1 (hallazgo, medido durante el trabajo de la 122 S2 y declarado fuera de alcance).** Dos discos de radio
  0,050 mm con centros a **142 nm** unidos a `TolerancePolicy::standard()` dan `1,42e-5 + 1,42e-5` mm² (dos
  lascas) en vez de `0,007854` mm², **sin rechazo**; a `uniform(1e-9)` y `uniform(1e-6)` dan el área correcta.
  El mismo 142 nm aparece en la forma A de la [tarea 122](122-arrangement-fallback-cost.md) (dos tapas de 5 µm
  a 142,328 nm), pero ahí el resultado era un **rechazo**; acá es **material perdido en silencio**, que es el
  resultado que esta sesión trató de eliminar en todas las demás fichas.
- **L2 (por qué es una ficha y no una nota).** La [tarea 122](122-arrangement-fallback-cost.md) ya está cargada
  con el costo del fallback, las cuatro formas y el re-pin del corpus; meter un defecto de corrección que pierde
  99,6 % de material en su log sería esconderlo. Además, S3 pide una propiedad distinta de todo lo anterior: no
  «más rápido», no «compone», sino **nunca un resultado silencioso que dependa de una tolerancia que nadie usa**.
- **L3 (contexto de la sesión, para el que llegue después).** El piso de 0,01 mm se eligió contra la repetibilidad
  de una enrutadora de escritorio (0,05–0,2 mm). Una coincidencia de 142 nm está **350 veces por debajo** de lo
  que esa máquina puede repetir, así que el área correcta y el rechazo son las dos respuestas aceptables, y cuál
  se elija es una decisión de producto — pero **las dos lascas silenciosas no lo son**.
