# 118 — el arrangement no cierra sus piezas, y eso bloquea tres cosas a la vez

`edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed`. El mismo rechazo
aparece por dos caminos distintos: al componer una capa con trazos de arco (tarea [115](115-kernel-tangent-composition.md))
y al componer geometría de **líneas** con la tolerancia de comparación en una centésima (tarea
[117](117-arc-tolerance-procedure.md)). Es una sola causa —la regla de cierre del grafo— y por eso esta ficha
es una: arreglarla desbloquea los arcos, el piso de tolerancia y el cobre que hoy se pierde.

Estado: `open`.

- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/src/intersect.rs`
- `src-tauri/crates/cam-geom/src/tolerance.rs`
- `src-tauri/crates/cam-geom/tests/`
- `src-tauri/crates/cam-gerber/src/lib.rs`
- `src-tauri/crates/cam-gerber/tests/`
- `src-tauri/crates/cam-import/src/lib.rs`
- `src-tauri/crates/cam-import/src/folder.rs`
- `scripts/parity/`
- `fixtures/`
- `odd/tasks/118-arrangement-closure.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/src/intersect.rs`
- `src-tauri/crates/cam-geom/src/tolerance.rs`
- `src-tauri/crates/cam-geom/src/offset.rs`
- `src-tauri/crates/cam-geom/tests/`
- `src-tauri/crates/cam-gerber/src/lib.rs`
- `src-tauri/crates/cam-gerber/tests/`
- `src-tauri/crates/cam-import/src/lib.rs`
- `src-tauri/crates/cam-import/src/folder.rs`
- `scripts/parity/`
- `fixtures/`
- `odd/tasks/118-arrangement-closure.md`
- `odd/tasks/INDEX.md`

## Specs

- **S1 (decisión del owner, verbatim).** Ante la pregunta de cómo seguir, el owner eligió
  **«Arreglar el cierre del arrangement»**, descrita así:

  ```text
  Unificar 115 + el piso en una sola ficha cuyo objetivo es el cierre de piezas del arrangement. Desbloquea los arcos, el piso de una centésima y el cobre perdido de una vez. Es el trabajo difícil.
  ```

  Esta ficha es esa unificación. 115 y el piso de 117 no se arreglan por separado porque no son dos
  defectos.

- **S2 (el rechazo se reproduce antes de creerlo).** El mismo mensaje llega por dos caminos y los dos tienen
  que quedar reproducidos en un test que corre rápido, sin el corpus entero:
  (a) **por tolerancia**, geometría de líneas con `TolerancePolicy::uniform(0.01)`: en `kicad-2l-simple` se
  rechazan cuatro de seis capas (`bottom`, `silk-bottom`, `silk-top`, `top`) con
  `the arrangement revisits a piece, so its pieces cannot be chained closed`;
  (b) **por arcos**, con el barrido de `8ca9450` re-aplicado y ε fino: `kicad-4l-pours/outline` y
  `substitute-eagle/outline` se rechazan. Ninguno de los dos se da por sabido: se reproduce.

- **S3 (el diagnóstico nombra la decisión, no el síntoma).** El entregable de la primera unidad de trabajo es
  **nombrar qué decisión de clasificación deja las piezas sin cerrar** —qué pieza se conserva de más o de
  menos— con un caso mínimo que lo muestre y la instrumentación temporal retirada antes de reportar. Es lo
  que la [tarea 047](047-arrangement-odd-degree-graph.md) T1 hizo bien y el patrón que se repite acá. Un
  diagnóstico que sólo diga «falla con ε grueso» no sirve y no se acepta como cierre de la unidad.

- **S4 (se arregla la causa; el síntoma no se tapa).** Queda prohibido: subir la tolerancia, atrapar el error
  y devolver geometría degradada, aplanar arcos para esquivar el caso, o special-casear un valor concreto.
  Si el arreglo cambia qué se conserva en la clasificación, tiene que explicar por qué lo anterior estaba mal,
  no sólo hacer pasar el caso.

- **S5 (medición de cierre, con las tres cosas a la vez).** Con el arreglo puesto, medido con el instrumento
  del repo sobre los 54 artefactos y sobre las placas reales:
  (a) las cuatro capas de `kicad-2l-simple` cierran a ε = 0,01 mm, y `cam-import` importa la placa por el
  camino de la app —hoy falla— con un test que lo pruebe;
  (b) `kicad-4l-pours/outline` y `substitute-eagle/outline` cierran con el barrido de arcos puesto;
  (c) ningún artefacto pierde material más allá de la tolerancia, y los pliegues se cuentan y se reportan;
  (d) `cargo test --workspace --exclude cam-ui --exclude cam-desktop`, `cargo test --manifest-path
  src-tauri/Cargo.toml` y `./scripts/parity/run.sh` en verde, con los pines re-pineados **una sola vez** al
  final, número viejo y nuevo al lado.

- **S6 (la unidad es acotada y el diagnóstico es un punto de parada válido).** Si la primera unidad entrega
  S2 y S3 completos y el arreglo no entra en el mismo corte, se entrega el diagnóstico con su caso mínimo y
  se abre la unidad de arreglo con esa evidencia: no se deja el árbol en un estado donde una capa verde se
  rechaza. Un cuelgue o una corrida de dos minutos por placa también es un defecto a reportar: la importación
  de una placa no puede tardar eso.

## Tasks

| ID  | Tarea                                                                                                                                                                             | Specs      | Ruta   | Commit |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- | ------ | ------ |
| T1  | Reproducir el rechazo por los dos caminos en tests rápidos, y nombrar la decisión de clasificación que deja las piezas sin cerrar, con caso mínimo y sin instrumentación temporal | S2, S3, S6 | worker | —      |
| T2  | Arreglar la causa en la clasificación/cierre del arrangement, con el caso de T1 como RED y las tres mediciones de S5 como PRESERVE                                                | S4, S5     | worker | —      |
| T3  | Cierre: corpus y piso medidos, pines re-pineados una vez, ficha e INDEX, verificador independiente                                                                                | S5         | parent | —      |

## Log

- **L1 (decisión del owner, verbatim).** «Unificar 115 + el piso en una sola ficha cuyo objetivo es el cierre
  de piezas del arrangement. Desbloquea los arcos, el piso de una centésima y el cobre perdido de una vez. Es
  el trabajo difícil.».
- **L2 (el rechazo, medido por el padre, por los dos caminos).** (a) Con `TolerancePolicy::uniform(0.01)`,
  `cam-import` rechaza cuatro de seis capas de `kicad-2l-simple` —
  `bottom` (command 350), `silk-bottom` (252), `silk-top` (199), `top` (714), todas con
  `polarity could not be applied: edit refused: the arrangement revisits a piece, so its pieces cannot be
  chained closed`— y el test tarda **119 s** en fallar: el tiempo también es un defecto.
  (b) Con el barrido de arcos de `8ca9450` y ε fino, `kicad-4l-pours/outline` y `substitute-eagle/outline` se
  rechazan (115 S2, L2 de esa ficha). A ε = 1e-6 y con el barrido apagado, esas cuatro capas se parsean bien:
  el rechazo no es del lector ni de los arcos, es del cierre del arrangement.
- **L3 (por qué es una sola ficha).** La [tarea 115](115-kernel-tangent-composition.md) quedó parqueada con
  T4/T5/T6 abiertas y la [117](117-arc-tolerance-procedure.md) parqueada con el piso medido e inalcanzable:
  las dos esperan lo mismo. Los números que lo sostienen: con las bandas en ε, ε = 0,01 cuesta 15 capas netas
  (18 parsed / 30 refused / 2 panics); con las bandas desacopladas a la resolución los estados quedan bien
  (39/0/15, 6 capas ganadas, ninguna perdida) pero se pierde material hasta un 61 % de una capa porque el
  multiplicador `*3` de la guarda de corte (`boolean.rs:537`) escala un tamaño mínimo de pieza desde una
  resolución de 1 µm. El trabajo parcial de ese intento está preservado en `wip/117-floor` (`8f4e7bb`), rojo
  a propósito, con `tests/floor.rs` y el test de `cam-import` que reproducen el rechazo.
- **L4 (lo que se hereda como restricción y no como sugerencia).** `boolean.rs:1031` ya tiene guarda contra
  el camino vacío (`4463324`). `TolerancePolicy::resolution` existe como número aparte de `epsilon`, con la
  invariante de que el número del llamador no se filtra a la resolución. `intersect.rs` `arc_arc` decide
  intersección por resolución e identidad por ε. Y el instrumento de paridad reporta el motivo del rechazo y
  el conteo de pliegues, sin que `folded` participe de la clasificación.
