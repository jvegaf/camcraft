# 123 — dos discos a 142 nm pierden el 99,6 % de su cobre, y nadie se niega

Al piso (`TolerancePolicy::standard()`, 0,01 mm), dos discos de **0,100 mm** flasheados con centros a **142 nm**
componen **dos lascas** de `1,42e-5` mm² cada una en vez de un área de `0,007854` mm²: **se pierde el 99,6 % del
material** y **no hay rechazo**. A `uniform(1e-9)` y a `uniform(1e-6)` los mismos dos discos componen
correctamente. Estado: `delivered` — el caso medido (142 nm) compone con el **área correcta** en vez de dos lascas, y la banda
residual de 2,0–2,6 nm queda **documentada como límite medido** por decisión del owner (opción A). Los detalles en
L4-L6.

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
- **L4 (el mecanismo, y no era el que suponíamos).** Reproducido: dos discos de radio 0,05 mm a 142 nm componen
  **dos lascas de 1,419999523e-5 mm² cada una** (total 2,84e-5) donde la unión es **7,868181629e-3** — 99,64 % del
  material perdido, `Ok`, sin rechazo. La intersección da las mismas dos medias lunas; la diferencia ya era
  correcta.
  **No es el reintento de near-miss, pasa en el primer intento.** `decide_indexed` sondea a
  `max(len·1e-5, 1 nm)` = 0,786 nm y crece ×16 (`PROBE_STEP`, `PROBE_FLOOR`, `PROBE_GROWTH`, `PROBE_TRIES`):
  0,786 nm, 12,6 nm, **201 nm, 3,2 µm**. Con los discos a 100–142 nm, las dos sondas grandes **saltan por encima**
  de la frontera del otro disco y responden por su lado lejano: el cuarto de arco que está **dentro** del otro
  disco lee `(0,0)` → `Keep` en vez de `Drop`. Dos muestras dicen Drop y dos Keep, el desempate
  `Decision::Keep => 2` conserva, y las 8 piezas sobreviven. `drop_doubled_edges` no lo puede deshacer: su banda
  es `COINCIDENCE_BAND × numerical_band` = **2 nm en toda política**, y 142 nm son 71 bandas. `assemble` empareja
  por ángulo tangente y mezcla las dos copias en la diferencia simétrica. Nada compara el resultado con las
  entradas, así que no hay rechazo.
  **L7 de la 122, confirmado con un refinamiento:** el agujero (1 nm, 10 µm] existe, pero esta pérdida **no necesita
  el reintento**: ocurre en el primer intento, por el salto de la sonda, y el arrangement cierra, así que nunca se
  llega a reintentar.
- **L5 (el arreglo, y el rechazo que se midió y se descartó).** Una sonda lateral cuyo camino **cruza una frontera**
  no es una respuesta sobre la pieza: `RegionIndex::crossed_between` más una adjudicación en `decide_indexed` que
  descarta una muestra sólo cuando **discrepa** con la más cercana. Las muestras que coinciden y las piezas sin
  sonda clara conservan la respuesta vieja, que es lo que mantiene el costo del corpus en 0–11 %.
  **El rechazo se implementó primero y se rechazó por medición:** mandar las piezas sin sonda clara al sobre de
  no clasificadas cuesta `kicad-large-pours/silk-top` **toda su medición** — `parsed` → `refused` en el command
  3693, 395 contornos y 8 662,348502 mm² perdidos.
  **Corpus:** 30 de 31 artefactos de geometría **byte a byte idénticos**; `silk-top` se mueve
  −3,230525e-09 mm² (relativo 3,7e-13), dentro de la banda del propio golden: **no hay re-pin**.
  **Ventana medida:** `d ≤ 1,6e-6` un disco; `2,5e-6 ≤ d ≤ 2,5e-4` las dos medias lunas en **toda** política;
  `d ≥ 4,0e-4` la unión exacta. Después del arreglo, unión exacta de 3,98e-6 a 2,5e-4 en todas las políticas.
- **L6 (el límite residual, decidido por el owner: opción A).** Queda una banda de **2,0e-6 < d < 2,6e-6** donde el
  par ya no es una arista a la banda de 2 nm y todavía no admite una sonda clara: la respuesta vieja sobrevive. En
  `d = 2,51e-6`: unión = dos lascas de 2,51e-7 (total 5,02e-7) contra una verdad de 7,854232823e-3 — 99,99 %
  perdido en silencio.
  Ante las dos salidas medidas —seguir componiendo con una pérdida confinada a ~1 nm de ancho, o negarse y costar
  `kicad-large-pours/silk-top` entera— el owner eligió **documentar el límite**. El argumento, con el número al
  lado: 2,5 nm está **4 000 veces por debajo** de la repetibilidad de una enrutadora de escritorio (0,05 mm) y
  **38 000 veces** por debajo del piso de 0,01 mm; y a esa distancia el área verdadera es la de **un solo disco**
  (7,853981634e-3, 0,03 % de diferencia). Queda escrito acá, con su número, en vez de descubrirse midiendo otra
  cosa en seis meses.
  **Lo que no se acepta y sigue siendo S3:** cualquier pérdida silenciosa **por encima** de esa banda. El caso de
  142 nm —el que el corpus podría contener— está cerrado.
