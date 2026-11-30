# 122 — cuando una unión falla, el arnés aplica 2.214 constructos de a uno

`cam-gerber` compone cada capa por lotes: junta los constructos en un árbol balanceado y lo une. Cuando **una**
de esas uniones devuelve error, `flush_pending_unions` abandona el árbol y aplica **cada constructo uno por uno
sobre la imagen creciente** — que es O(n²) en el tamaño del lote. Medido: `kicad-large-pours/silk-top` pasa de
**3,44 s a ~265 s** por un solo rechazo sobre dos tapas de radio 0,075 con centros a **170 nm**. Doce artefactos
del corpus no terminan por esta causa, y es la misma que convirtió `bottom` de 15 s en 52 s cuando se subió al
piso una guarda numérica. Estado: `open`.

- `src-tauri/crates/cam-gerber/src/lib.rs`
- `src-tauri/crates/cam-gerber/tests/`
- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/tests/`
- `odd/tasks/122-arrangement-fallback-cost.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src-tauri/crates/cam-gerber/src/lib.rs`
- `src-tauri/crates/cam-gerber/tests/`
- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/tests/`
- `odd/tasks/122-arrangement-fallback-cost.md`
- `odd/tasks/INDEX.md`

## Specs

- **S1 (el mandato, verbatim).** Sale de la [tarea 114](114-gerber-arc-stroke.md) L-clasificación: **«ninguno de
  los 18 es lento»** — 15 siguen corriendo a 110 s y los 3 que terminan lo hacen rechazados. Doce son el fallback
  y tres son un defecto distinto dentro de un solo `combine`. El owner ordenó medir el corpus a la tolerancia
  real («a»), y esta ficha es lo que hay que arreglar para que esa medición no grabe un bug como baseline.

- **S2 (el fallback deja de ser O(n²)).** Cuando una unión del lote falla, el trabajo restante no puede aplicarse
  uno por uno sobre la imagen creciente. La propiedad que tiene que valer: **el costo de recuperarse de un rechazo
  es del orden del costo de haber hecho la unión**, no del cuadrado del lote. Medido: hoy son ~265 s contra 3,44 s;
  el objetivo se fija con la medición, no con un deseo. Un rechazo que se mueve con el orden —comprobado: un
  fallback por bisección aplica el lote en 5,47 s y después rechaza igual en otro comando— **no se arregla
  reordenando**, se arregla haciendo que el rechazo no ocurra o que su costo no dependa del orden.

- **S3 (el rechazo que dispara el fallback se nombra).** Hoy `flush_pending_unions` se traga el error del kernel:
  no hay diagnóstico de qué constructo lo causó. La primera unidad entrega **el nombre del constructo y del par
  que no compone**, para cada artefacto afectado, con el mismo estándar que la 114 L-clasificación usó (gdb o
  instrumentación temporal retirada antes de reportar).

- **S4 (el tercer defecto, el de un solo `combine`).** `kicad-4l-pours/{bottom,inner1,inner2}` son superlineales
  **dentro de una sola** unión (`apply=0, flush=1`, pila en `points_identified_transitive`←`vertex_index`←
  `assemble`←`combine_with_indexed`, y `winding_number_of_segments`←`enclosed_by`). Es un mecanismo distinto del
  fallback y necesita su propia atribución: qué estructura crece, con qué exponente.

- **S5 (nada se degrada para ganar tiempo).** Prohibido acortar geometría, bajar tolerancias, saltear capas o
  devolver una placa incompleta. La comparación contra el corpus es parte de la medición: ningún artefacto puede
  cambiar de resultado por este trabajo. Los pines no se mueven acá — se mueven una sola vez, cuando la
  [tarea 114](114-gerber-arc-stroke.md) re-pinee el corpus al piso.

- **S6 (el techo de la placa no se sube para tapar esto).** El techo de 40,38 s de la
  [tarea 119](119-board-import-performance.md) falla hoy con el barrido de arcos puesto (48–49 s). Ese número
  **no se re-pinea** mientras una parte medida de la suba sea este defecto: un techo que protege un bug no
  protege nada. Se re-pinea cuando el fallback deje de costar, y entonces el delta que quede será geometría
  recuperada y se explicará como tal.

## Tasks

| ID  | Tarea                                                                                                                                                    | Specs  | Ruta   | Commit |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ | ------ | ------ |
| T1  | Nombrar el constructo y el par que disparan el fallback en cada artefacto afectado, y atribuir el superlineal de un solo `combine` con su exponente      | S3, S4 | worker | —      |
| T2  | Arreglar el fallback para que recuperarse de un rechazo cueste del orden de la unión, o hacer que el rechazo no ocurra; sin reordenar como único recurso | S2, S5 | worker | —      |
| T3  | Cierre: medición de los 18, techo de la placa sin re-pinear, ficha e INDEX, verificador independiente                                                    | S5, S6 | parent | —      |

## Log

- **L1 (origen, verbatim de la 114 L-clasificación).** «Ninguno de los 18 es lento»: 15 siguen corriendo a los
  110 s, los 3 que terminan lo hacen rechazados. Doce son el fallback abandonado y tres un superlineal dentro de
  un solo `combine`. El owner ordenó medir el corpus a la tolerancia real («a»), y esta ficha es la condición
  para que ese re-pin no grabe un bug.
- **L2 (el mecanismo del fallback, medido).** `kicad-large-pours/silk-top`, 4.341 comandos, 35 `G02/G03`: el árbol
  balanceado cuesta **2,60 s** y falla en el par de profundidad 0; a partir de ahí `flush_pending_unions` aplica
  **2.214 constructos** uno por uno — 1300 a los 91,4 s, extrapolado **~265 s**, con el costo por aplicación
  proporcional a los contornos ya en la imagen (O(n²)). El reintento del kernel cuesta 0,00 s y también rechaza.
  Al piso los cuatro rechazos del árbol los repara el reintento: esa capa compone en 3,51 s. Por eso el fallback
  se paga **sólo** donde el reintento no puede reparar, y por eso ocultarlo con un techo más alto sería tapar el
  síntoma en el único lugar donde ya sabíamos mirar.
- **L3 (el rechazo que dispara todo, nombrado).** KiCad redondea el extremo del `D01`: el arco termina en
  `(157.5,-75.92517)` y la línea en `(157.5,-75.925)` — **170 nm** de diferencia, con las dos tapas de radio
  0,075 mm. Se rechaza a 1e-7/1e-6/1e-5 y compone a 1e-4/1e-3/1e-2. Es la misma clase que el par de 47 nm de la
  [tarea 115](115-kernel-tangent-composition.md) y que el par de 60 nm de `substitute-eagle/outline`, y **el
  reintento de near-miss no lo repara a 1e-6** aunque sí al piso.
- **L4 (lo que NO es el arreglo, medido).** Un fallback por bisección aplicado como prototipo: 5,47 s y después
  **rechaza igual**, en el comando siguiente. El rechazo se mueve con el orden, así que reordenar puede ponerlo
  sobre una aplicación individual. Sirve como defensa en profundidad, no como arreglo.
