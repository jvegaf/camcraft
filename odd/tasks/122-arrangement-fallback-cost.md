# 122 — cuando una unión falla, el arnés aplica 2.214 constructos de a uno

`cam-gerber` compone cada capa por lotes: junta los constructos en un árbol balanceado y lo une. Cuando **una**
de esas uniones devuelve error, `flush_pending_unions` abandona el árbol y aplica **cada constructo uno por uno
sobre la imagen creciente** — que es O(n²) en el tamaño del lote. Medido: `kicad-large-pours/silk-top` pasa de
**3,44 s a ~265 s** por un solo rechazo sobre dos tapas de radio 0,075 con centros a **170 nm**. Doce artefactos
del corpus no terminan por esta causa, y es la misma que convirtió `bottom` de 15 s en 52 s cuando se subió al
piso una guarda numérica. Estado: `accepted` — las unidades entregadas están en el árbol y revisadas; la
única mitad que no se entrega es la tabla por artefacto de S3, cerrada por decisión del owner («Cerrar 122 sin
medir las 11 capas») porque medirla cuesta 226–925 s por capa (L49). El techo por artefacto (S17) no es deuda:
`3ac4e63` aplicó el piso contra el encabezado, el corpus quedó re-migrado y `review-3923be2fc44cf854` lo aprobó.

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
- `scripts/parity/collect.py`
- `scripts/parity/compare.py`
- `scripts/parity/run.sh`
- `scripts/parity/README.md`
- `scripts/tests/parity-carried-entries.sh`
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

- **S3 (el rechazo que dispara el fallback se nombra — mitad nombrada, mitad no medida por decisión del
  owner).** `flush_pending_unions` se tragaba el error del kernel: no había diagnóstico de qué constructo lo
  causó. La spec tiene dos mitades y hay que decir cuál vale y cuál no.
  **(a) Entregada: el constructo y el par se nombran.** El constructo lo nombra el mensaje del apply
  —`command {index}: polarity could not be applied`— (`lib.rs:909`), y el par lo nombra `name_refused_merge`
  (`lib.rs:1008`) desde `4c61927`: enhebra el `RefusedMerge` por `apply_run` y lo escribe como
  `; the batch refused the merge of commands {first} and {second}`. No es prosa suelta: lo pinea
  `a_refused_batch_merge_names_both_constructs_it_refused` (`cam-gerber/tests/fallback_cost.rs:520`), que exige
  en un mismo mensaje las tres piezas —la causa del kernel, el par y el constructo que el apply rechazó—, y se
  midió sobre una capa real (L49).
  **(b) NO entregada, cerrada por decisión del owner: la tabla por artefacto.** La spec pedía el par **para cada
  artefacto afectado**, con el estándar de la 114 L-clasificación (gdb o instrumentación temporal retirada
  antes de reportar). Eso no se hizo. La decisión del owner, verbatim, es **«Cerrar 122 sin medir las 11
  capas»**, y el motivo es el costo medido de llegar a un rechazo: **226–925 s por capa** en las once. La tabla
  queda **no medida**, que no es lo mismo que medida y vacía — ninguna celda se puede leer como «esta capa no
  rechaza». **El método exacto, para producirla sin re-derivar nada**, es el instrumento que ya está en el
  árbol: `BOARDS=<tablero> ROLES=<capa> cargo test -p cam-gerber --release --test fallback_cost measure_corpus
  -- --ignored --nocapture` (`EPS=` fija la tolerancia; sin él, el piso del corpus). Imprime una línea por
  artefacto y, cuando el pase no puede componer lo que la división dejó, el par dentro del mensaje. Corrido
  sobre una capa, verbatim: `substitute-eagle/bottom: refused 2.900 s: line 0: command 15700: polarity could not
  be applied: edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed; the batch
  refused the merge of commands 15700 and 15804` (L49). Esa capa es barata porque el rechazo cae temprano; las
  once que la tabla necesita lo alcanzan después de componer casi todo el lote, y de ahí los 226–925 s.

- **S4 (el tercer defecto, el de un solo `combine`).** `kicad-4l-pours/{bottom,inner1,inner2}` son superlineales
  **dentro de una sola** unión (`apply=0, flush=1`, pila en `points_identified_transitive`←`vertex_index`←
  `assemble`←`combine_with_indexed`, y `winding_number_of_segments`←`enclosed_by`). Es un mecanismo distinto del
  fallback y necesita su propia atribución: qué estructura crece, con qué exponente.

- **S5 (nada se degrada para ganar tiempo).** Prohibido acortar geometría, bajar tolerancias, saltear capas o
  devolver una placa incompleta. La comparación contra el corpus es parte de la medición: ningún artefacto puede
  cambiar de resultado por este trabajo. Los pines no se mueven acá — se mueven una sola vez, cuando la
  [tarea 114](114-gerber-arc-stroke.md) re-pinee el corpus al piso.

- **S6 (el techo de la placa no se sube para tapar esto, y hoy se aprieta).** El principio no cambia: un techo
  **no se re-pinea** mientras una parte medida de la suba sea este defecto, porque un techo que protege un bug
  no protege nada. Lo que cambió es el hecho sobre el que se juzgaba, y las tres piezas que lo vencen: el
  techo de 40,38 s de la [tarea 119](119-board-import-performance.md) **ya no existe en el código** —era
  `MEASURED_BOARD_SECONDS = 32,30 × ALLOWED_BOARD_FACTOR = 1,25`—, el vigente es **17,30 s**
  (`MEASURED_BOARD_SECONDS = 13,84`) re-derivado por `6735032` al cierre de la
  [tarea 114](114-gerber-arc-stroke.md) por `d4be18f` (el índice de un solo `combine`, S4) más el cobre
  recuperado de la 114 —**no** por el fallback—, y el tablero mide hoy **7,36–7,89 s** en tres corridas
  release, así que el 48–49 s que esta spec citaba es historia. Por eso el techo se re-pinea **a la baja**, a
  **9,51 s** (`7,61 × 1,25`, el factor de la S5 de la 119 intacto): 2,2× la medición no protege nada, y el
  principio es justamente lo que autoriza apretar en vez de subir.
  **Hueco de cobertura, cerrado el 2026-12-04 (L43, corregido en L44).** La aserción de reloj vive bajo
  `#[cfg(not(debug_assertions))]` en `cam-import/tests/folder.rs:761`, así que `just check` y el job
  `gate` de CI —que corren `cargo test` en debug— no la ejecutan. El hueco se cubre por dos lados que
  **no se sustituyen**, y conviene decir qué sostiene cada uno y qué no:
  - **El conteo, en el perfil por defecto** (`folder.rs:822`,
    `each_copper_layer_applies_exactly_once_and_not_one_per_construct`): **exactamente una** aplicación
    por capa de cobre —`top` y `bottom`, 1 cada una— con sus **35 / 64** contornos, compuestas con
    `image_applying` al piso de la app. No tiene host, así que corre en `gate` con cada push. Lo que
    **no** ve: la clase de regresión que sólo mueve el reloj. El mismo archivo registra que deshacer el
    índice de near-miss deja `top` en **18,0 s** y `bottom` en **23,2 s** en release con la geometría
    sin cambios (119 L7); eso no agrega aplicaciones, así que el conteo sigue en 1 y pasa.
  - **El reloj, sólo cuando se despacha `perf`.** `scripts/perf-board-compose.sh` corre este test en
    release y falla si falta la línea `board: … against a … ceiling`. `just perf` lo ejecuta, y el job
    `perf` de CI lo ejecuta **sólo a pedido**: `.github/workflows/ci.yml:182` es, verbatim,
    `if: github.event_name == 'workflow_dispatch'`. Un push o un PR normal no lo corre.

  Por eso, en un push normal, `gate` atrapa un fallback que vuelva a aplicar un constructo por vez (el
  conteo deja de ser 1) pero **no** atrapa la suba de reloj de **18,0 / 23,2 s** sin cambio de conteo:
  ésa queda para una corrida despachada de `perf` en un host callado. Un techo de segundos en debug no
  se entrega: el tablero mide **53,73 s** por defecto contra **7,05 s** en release (L43) y el mismo
  archivo registra **16,14 s** en un host cargado sin cambio de código, así que un techo de reloj
  automático rojea una máquina por ser lenta — que es exactamente lo que `ALLOWED_BOARD_FACTOR` ya
  documenta y por lo que el gate de release es de host elegido.

- **S7 (el instrumento mide lo que su documentación dice, y clasifica por polaridad).** De la revisión de L13,
  verbatim: **R2-001** el comando de reproducción documentado usa `SIZES=10345`, pero esa capa tiene **10 250
  constructos** y el test saltea cualquier tamaño mayor, así que seguir la documentación no imprime nada;
  **R2-002** `measure_the_batch_structure` afirma reportar lotes oscuros y constructos claros, pero `RegionEnd` y
  los constructos genéricos **no miran la polaridad**: mete material claro en los lotes oscuros y subcuenta los
  claros. La propiedad que el instrumento tiene que sostener: (a) el comando documentado imprime la medición de
  la capa que nombra, y todo tamaño que el instrumento saltee se ve, porque el número que `SIZES` compara es el
  conteo de constructos **parseados** que la capa imprime en su primera línea —medido en L14: `silk-top` **10 345**
  parseados y **10 250** aplicados tras 95 saltados, así que 10 250 no era el total que el test compara—; (b)
  cada constructo que el reparto cuenta (región cerrada en `G37`, trazo o flash) se clasifica por la polaridad
  vigente, de modo que un lote oscuro contiene sólo material oscuro y el conteo de claros es completo; y (c) la
  suma oscuros+claros reconcilia con el conteo total de la capa, y una discrepancia **falla** (assert, no aviso
  impreso).

- **S8 (el costo en memoria de reutilizar las regiones intermedias se mide, no se estima).** Reutilizar las
  regiones que el árbol ya compone ahorraría la mayor parte de la recuperación (L12), pero se paga en memoria, y
  esa memoria son los vértices que el árbol lleva **en cada nivel**. Hoy no hay medición detrás del «~40-70 MB» de
  L12: sólo la aritmética de los tipos (`Vertex` 24 B, `Contour` 32 B, `Region` 24 B), que da un piso de ~19,6 MB
  para `S·log n`. Propiedad: **toda medición de esa memoria prueba primero que su réplica reproduce la región que
  produce el código** —**1 824** polígonos, **58 333** puntos y área **3 248,033685046193** mm² para
  `kicad-4l-pours/silk-top` en su capa entera—, porque una réplica que no la reproduce mide un árbol que el código
  no construye, y sus totales de vértices serían los de ese otro árbol. La réplica es fiel si además reproduce
  dónde rechaza: `kicad-4l-pours/silk-bottom` rechaza en el command **32670** (L10).

- **S9 (la recuperación continúa el árbol abandonado en vez de rehacerlo desde las hojas).** Cuando un `combine`
  dentro del árbol del lote rechaza, `union_all` devuelve el árbol entero en el `?` y `union_run` divide el run en
  cuatro partes que hoy vuelve a unir **cada una desde sus hojas**; los rechazos cascan y un pase llega a construir
  **20 árboles** en `silk-top` (L16). Las partes son, por construcción, runs contiguos de nodos que el árbol
  abandonado ya compuso: los dos operandos del rechazo son nodos completos del nivel que rechazó, la parte anterior
  es el prefijo de ese nivel **ya unido un nivel más arriba**, y la parte posterior es el resto de los nodos de ese
  nivel. Propiedad: **toda parte que la recuperación construya arranca del nivel más profundo de nodos ya
  calculados que la cubre exactamente, nunca otra vez de las hojas.**
  **La equivalencia es bit a bit y no se negocia.** El árbol del lote tiene que seguir siendo el mismo árbol,
  continuado y no reiniciado: el mismo emparejamiento, el mismo acarreo de la cola impar y la misma soldadura.
  `combine` **no es asociativo** —`assemble` suelda a un punto elegido por el censo, y `drop_doubled_edges` y la
  contracción dependen del orden—, así que reutilizar cruzando niveles o re-emparejando nodos cambia la imagen.
  Se reutiliza al mismo nivel del mismo árbol o no se entrega. El `apply_run` que divide un operando que **la
  imagen** rechaza conserva su halving —la imagen dice qué rechazó, no dónde—: esta spec cubre el rechazo dentro
  del árbol del lote, no el de la aplicación.
  **Las capas que componen no pagan.** Si ninguna unión rechaza, el pase no puede alocar nada nuevo ni cambiar de
  comportamiento: el corpus son 54 artefactos y la mayoría compone.

- **S10 (la partición del rechazo se afirma, no se argumenta).** La garantía que S9 necesita —reutilizar no pierde
  ni duplica un nodo— vivía en el razonamiento y en la prosa de L17, sin una sola aserción: un cambio futuro en
  la aritmética del rechazo podía romper la partición y sólo lo habrían notado las corridas caras de capa
  entera. La propiedad: `position` es par, así que `before` (los nodos de `span*2` que ya se unieron), `first`
  (el nodo en `position`), `second` (el nodo en `position+1`) y `after` (el resto del nivel que rechazó, con su
  cola impar, que nunca es operando de un merge) son rangos contiguos y disjuntos que cubren `[base, end)`
  exactamente; ninguna parte cruza de nivel y ninguna arranca de las hojas. Y se observa por la superficie
  pública: el conteo de árboles de `Gerber::image_trees` queda pineado en los casos base —lote vacío **0/0**, un
  constructo **0/1**, dos constructos **1/1** de árboles/applies— y en un rechazo con run completo **delante y
  detrás** de él —**2** árboles contra los 5 del reparto de cuatro partes, **5** applies, **1** contorno,
  **201,5 mm²**—, con cada vuelo en una parte distinta para que un nodo perdido se vea; y la región de
  `substitute-altium/top` queda pineada **bit a bit** por un FNV-1a sobre `format!("{region:?}")`
  (**16 523 267 919 461 142 572**; el **3 761 889 715 045 267 821** que esta spec citaba no lo produjo ningún
  commit — L47), con **634** contornos y **20 472** puntos, el mismo valor en el commit base
  `3e525af` y en este árbol. El rechazo de cada fixture se afirma además con «the arrangement revisits a piece»,
  para que un fixture no deje de ejercitar el camino en silencio.

- **S11 (una unión no vuelve a derivar lo que es invariante entre sus propias consultas — entregada, medida por conteo).**
  El costo de un merge está en `cut`+`decide` (L12 y L16 lo midieron en el 83 % de 330 ms para 20 000 piezas), y
  `decide` no pregunta una vez: pregunta **cuatro veces por sonda** y hasta **cinco sondas por pieza**, o sea entre
  4 y 20 consultas de pertenencia por pieza, sobre dos índices que no cambian. Todo lo que la unión consulta —los
  dos índices, la lista de piezas, las grillas, los segmentos ordenados— es invariante entre sus propias consultas
  salvo **una** cosa, y ésa se alocaba por consulta: la estructura que marca qué fronteras ya visitó la consulta,
  dimensionada por el conteo de fronteras del operando. La propiedad: **una unión no re-deriva, por consulta ni
  por llamada, trabajo que es invariante entre sus propias consultas**; la reutilización **no puede cambiar el
  resultado** y **no puede dejar estado retenido que sobreviva a la unión**. La propiedad se observa por **conteo**
  y no por reloj: un contador de scratch da **2** buffers por unión —uno por índice de operando— para un par de 8
  segmentos y para uno de 512, mientras las consultas crecen dos órdenes de magnitud (**128 → 2** y **8 192 → 2**),
  con el resultado igual bit a bit (L45). El contador es de la operación y no de la caja: su dueño es el scratch
  que `combine` **crea** y suelta, así que lo que se mide es la ruta de producción y no una réplica. La forma que lo
  hace observable sin global ni `thread_local` y sin tocar la superficie pública es `combine_measured`, privada y
  del mismo módulo, que devuelve `(Combined, UnionScratch)` y cuyo cuerpo **es** `combine` (`combine` es ella con la
  medición descartada): un test en `boolean::query_scratch_tests` la llama y lee el conteo de ese scratch. Hacerlo
  público exigiría un contador global o un campo nuevo en `Combined::Region`, que rompe los `match` de los dieciséis
  crates que dependen del kernel. El experimento de L19 midió al revés, con accesores de diagnóstico sobre un
  `thread_local`, y se fue con su reversión.
  **Estado: implementada y pineada por conteo (L45).** T8 la implementó primero como experimento (L19): el
  conteo de buffers bajó como se esperaba y el reloj **no** se movió por encima del ruido de este host, así que
  aquel cambio se **revirtió** y el árbol quedó en `b55e914`. Esta unidad la vuelve a entregar **sin claim de
  tiempo**: lo que entrega es la propiedad medida **como conteo** —un buffer de marcas por índice de operando,
  **2** por unión, para un par de 8 segmentos y para uno de 512, contra **128** y **8 192** en el árbol de
  partida— y el scratch vive en la unión que lo crea (`combine`), lo enhebra a sus consultas y lo suelta con la
  llamada: sin `static`, sin `thread_local` y sin estado que otra unión pueda heredar. Sigue en pie el hallazgo
  de L19 sobre lo que **no** cubre: se dejó de re-derivar la estructura que _prepara_ una consulta, no la
  consulta; las fronteras que visita cada pregunta —donde L12 midió el 83 % de `cut`+`decide`— quedan intactas.

- **S12 (el conteo de árboles se observa partido por la división que los construyó, y el halving se puede reutilizar
  sólo donde ya es un nodo completo).** `image_trees` da un total y el total no dice qué división lo paga: en
  `kicad-4l-pours/silk-top` son **2 árboles del lote y 16 del halving de `apply_run`**, y el halving es el **70 % de
  los merges** (39,2 s de 55,9 s, medido en L21). La propiedad: (a) el reparto se observa por la superficie pública
  —`Gerber::image_trees_by_side`— con el total de `image_trees` intacto y el mismo reparto en el instrumento de
  niveles, y lo que cae de cada lado está pineado: **0/0** en el lote vacío, **1/0** en dos constructos y **1/0**
  en un rechazo dentro del árbol, **2/16** en `silk-top`; (b) una mitad de un operando que la **imagen** rechaza se
  puede reutilizar sólo si es un **nodo completo** del árbol que unió ese run, y los dos trozos del halving —`n/2`
  y `n/2`— son exactamente los dos hijos de la raíz de ese árbol **si y sólo si** la longitud del run rechazado es
  una potencia de dos, porque en `union_all` los nodos se emparejan por posición desde `base` y dos trozos iguales
  son las posiciones 0 y 1 del nivel con span `n/2` sólo cuando `n/2` es potencia de dos; (c) cuando no lo es, la
  reutilización exige mover el corte de `n/2` al límite del árbol, y eso cambia la secuencia de regiones que se
  aplican a la imagen —el re-emparejamiento que S9 prohíbe— así que no se entrega como ahorro aunque el conteo baje.
  Medido en `silk-top`: los tres sitios alineados (runs de **64, 32 y 16**) son **6** de los 16 árboles y cuestan
  entre **0,001 y 0,009 s** cada uno; los cinco que cargan el costo (**10 122, 5 061, 2 530, 1 265 y 632**) no están
  alineados. El halving conserva su división: lo que S12 prohíbe es reutilizar cruzando un nivel, igual que S9.
  El reparto se pinea además en la única capa del corpus barata que llega al halving, `substitute-altium/top`,
  **3 del lote / 2 del halving** (5 árboles, con su FNV intacto).

- **S13 (el techo del arnés de paridad sube a 90 s y `silk-top` se mide: decisión del owner sobre el ítem 1
  de L24).** `kicad-4l-pours/silk-top` compone en **~66–67 s**, más de los **60 s** que el arnés de paridad concede
  a cada artefacto (`timeout_seconds`, `scripts/parity/collect.py:29`), así que hoy se registra como `timeout` y
  esa capa **no se mide nunca**. El techo sube a **90 s** y `silk-top` se re-pinea **`parsed`**, al costo de ~34 s
  por corrida completa, que se paga. El techo que **no** se toca es el de la placa (S6): son números distintos,
  capas distintas y gates distintos. La medición no puede degradar nada (S5): no se acorta geometría, no se baja
  tolerancia ni se saltea ninguna capa, y `timeout_seconds` es un campo de todos los goldens, no una excepción por
  capa. **La única capa que puede cambiar de estado o de contenido es `silk-top`**: los 37 `parsed` siguen
  `parsed`, los 5 `skipped` y los 12 `not parsed` siguen igual, y el diff de los goldens regenerados es vacío
  fuera del campo `timeout_seconds` y de la entrada de `silk-top` — un golden regenerado no es evidencia de nada
  si nadie mira que el resto no se movió.
- **S14 (`mask-bottom` se resuelve por evidencia, y se dice cuál de los dos lados estaba mal).**
  `bottom_refusal_windows::the_four_healthy_layers_answer_the_same_at_both_tolerances` fija `mask-bottom` en
  **`(169` contornos, `2` constructos salteados, `99.111177423 mm²)`**, re-derivado por `50909d9` del sujeto
  viejo `(163, 14, 85.259667824)` porque ese sujeto estaba envejecido: el cambio de lector `80768c5` barrió
  **12 de los 14** arcos y los **2** que sobreviven son exactamente los dos con
  **`R = 0,025 <= diameter/2 = 0,075`** que `cam-gerber/src/lib.rs:1915` tiene que rechazar; segundo testigo,
  no opinión: `fixtures/corpus/kicad-2l-simple/parity.json:16-21` (`polygons 169`, `points 2196`,
  `contour_area_mm2 99.1111774231097`), re-medido por `cam-geom/tests/parity.rs:389`. La resolución **no se
  demuestra**: o el **sujeto del pin** está mal —el número de L8 quedó viejo, o `mask-bottom` no es una de las
  capas sanas (L8 lista `mask-bottom` y `silk-top` entre las dos que el golden de paridad **no** pinea)— y entonces
  se re-deriva el sujeto con su rojo demostrado y se escribe por qué `(169, 2)` es la respuesta correcta, o la
  **capa** está mal y el pin queda como está. La aserción no se borra ni se afloja a una desigualdad: el sujeto que
  quede sigue afirmando estado, conteo y área exactos, y si `mask-bottom` sale de `HEALTHY_LAYERS` es porque hay un
  test que pinea su estado real, no porque el número moleste. Si la causa es un defecto del arreglo (`cam-geom`),
  la unidad **para en el diagnóstico** con el caso mínimo que lo reproduce y su medición: un defecto de kernel no
  se arregla de paso dentro de un pin.

- **S15 (un golden dice lo que se midió, no lo que se midió antes).** El re-pin de S13 destapó cuatro
  registros `skipped` que ya no corresponden: `kicad-4l-pours/top` rechaza en **4 s**, `kicad-4l-pours/silk-bottom`
  en **27 s**, `substitute-eagle/bottom` en **3 s** y `substitute-eagle/silk-bottom` en **11 s** — todos por debajo
  del techo viejo de 60, así que están en `skipped` porque **nadie los volvió a medir desde T2**, no porque no
  terminen. Decisión del owner: se corrigen en **commit aparte** del techo, y el estado pasa a `refused` con la
  razón que el kernel da. Además, `kicad-large-pours/silk-top` exporta **8662.34850215361** contra el
  **8662.348502156841** pineado (3,7e-13 relativo, dentro de la épsilon): el golden se reescribe con lo que el
  medidor imprime, porque un golden que guarda el número viejo dentro de la épsilon es un número que nadie puede
  volver a medir. La deuda que **no** se cierra acá y se registra: nada impide que un `skipped` vuelva a
  envejecer en silencio, porque `cargo test` no puede ver un golden que guarda un techo en vez de una medición.
- **S16 (todo número en prosa nombra el instrumento que lo produjo — R2-001).** La revisión de T10 encontró que
  la justificación del techo dice «`silk-top` compone en **74 s** medido solo» mientras el log de la tarea dice
  **~66–67 s**, y los dos pueden ser ciertos porque son instrumentos distintos: 74 s es el **medidor de paridad**
  (`scripts/parity/measure`, por `image_folding`), 66–67 s es la **composición de `Gerber::image`** que mide el
  instrumento de la tarea 122. Un número sin su instrumento es un número que el próximo que calcule un margen va
  a tomar por falso. La prosa del techo, en `scripts/parity/README.md` y en el comentario de `collect.py`, nombra
  el instrumento y de dónde sale cada cifra.

- **S17 (el techo es por artefacto, derivado de su propia medición).** Decisión del owner sobre el residual
  que L26 dejó abierto («un host más lento cae pasado de 90 y el golden vuelve a guardar una cota»), verbatim
  de la opción elegida: **«Techo por artefacto»** — «Que cada artefacto lleve su propio timeout en el golden,
  derivado de su medición: silk-top deja de compartir presupuesto con capas de 3 s.» La propiedad que tiene
  que valer: (a) cada entrada de artefacto del golden lleva `timeout_seconds` propio y el arnés lo aplica a
  **ese** artefacto, no a todos; (b) el valor se deriva de la medición de ese artefacto en la corrida que
  escribe el golden — `max(default del encabezado, 30, ceil(segundos medidos × 1,5))` — así que un presupuesto
  por artefacto **nunca puede quedar por debajo del default que reemplaza**, sólo por encima, porque el default
  es el piso que el corpus ya toleraba, y así un host más lento o una capa más pesada no le roban presupuesto
  a las demás ni convierten una medición en cota; (c) el `timeout_seconds` del
  encabezado sigue existiendo como **default** para un artefacto sin valor propio, y sigue siendo obligatorio
  y positivo (lo exigen `parity.rs:186-193` y `compare.py:123-127`); (d) `compare.py` **no** compara el valor
  por artefacto, porque es un presupuesto y no una medición, y compararlo fallaría en cada re-medición; (e)
  `parity.rs` exige que cada entrada lo lleve y que sea un entero positivo.

## Tasks

| ID  | Tarea                                                                                                                                                                                                                                                                                                                                                                                                                                               | Specs  | Ruta   | Commit                      |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ | ------ | --------------------------- |
| T1  | Nombrar el constructo y el par que disparan el fallback en cada artefacto afectado, y atribuir el superlineal de un solo `combine` con su exponente                                                                                                                                                                                                                                                                                                 | S3, S4 | worker | —                           |
| T2  | Arreglar el fallback para que recuperarse de un rechazo cueste del orden de la unión, o hacer que el rechazo no ocurra; sin reordenar como único recurso                                                                                                                                                                                                                                                                                            | S2, S5 | worker | —                           |
| T3  | Cierre: medición de los 18, techo de la placa sin re-pinear, ficha e INDEX, verificador independiente (medición y techo de la placa cerrados, L38; verificador corrido: **seis de seis PASS**, sin commit propio porque no escribió nada)                                                                                                                                                                                                           | S5, S6 | parent | `960a35f` + `986b2b2`       |
| T4  | Arreglar el instrumento: la reproducción documentada mide la capa y el reparto por polaridad es completo, con invariante                                                                                                                                                                                                                                                                                                                            | S7     | worker | aeb1591                     |
| T5  | Medir, nivel por nivel, los vértices que el árbol lleva y el costo en memoria de reutilizar sus regiones, con la réplica de la región de producción como guarda                                                                                                                                                                                                                                                                                     | S8     | worker | `b55e914` (L24)             |
| T6  | Reutilizar los nodos ya compuestos del árbol abandonado: cada parte de la recuperación arranca del nivel más profundo que la cubre, con la imagen bit a bit idéntica y sin costo para las capas que componen                                                                                                                                                                                                                                        | S9     | worker | `b55e914` (L24)             |
| T7  | Pinear la partición del rechazo: el conteo de árboles en los tres casos base y en un rechazo con run completo a ambos lados, y la región recuperada bit a bit por FNV-1a                                                                                                                                                                                                                                                                            | S10    | worker | `b55e914` (L24)             |
| T8  | Reutilizar el scratch de la clasificación —una marca por índice de operando y por unión— en vez de allocarlo por consulta: entregado y pineado por **conteo** (**2** buffers por unión para un par de 8 segmentos y para uno de 512, contra **128** y **8 192** en el árbol de partida), sin claim de tiempo, porque el reloj no se mueve por encima del ruido de este host y el próximo ataque tiene que ser sobre las consultas mismas (L19, L45) | S11    | worker | `9cb3b02` + `3497cc4` (L46) |
| T9  | Medir el conteo de árboles partido por la división que los construyó y establecer si la reutilización del halving es precisa al nivel: lo es sólo en runs de longitud potencia de dos, que son los tres sitios baratos; los cinco que cargan el costo no lo son, así que se entrega la observación y el hallazgo, no un ahorro (L21)                                                                                                                | S12    | worker | `fa1a4d5` (L21)             |
| T10 | Subir el `timeout_seconds` del arnés de paridad a 90 s, re-pinear `kicad-4l-pours/silk-top` como `parsed`, y mostrar que ningún otro artefacto cambió de estado ni de contenido fuera de ese campo                                                                                                                                                                                                                                                  | S13    | worker | ff846a3                     |
| T11 | Resolver `mask-bottom` con evidencia: re-derivar el sujeto del pin o arreglar la capa, sin borrar ni aflojar la aserción; si es un defecto del arreglo, parar en el diagnóstico con el caso mínimo                                                                                                                                                                                                                                                  | S14    | worker | 50909d9                     |
| T12 | Corregir los cuatro `skipped` envejecidos a `refused` con la razón del kernel, y reescribir el área exportada de `kicad-large-pours/silk-top`; el golden dice lo que el medidor imprime (S15)                                                                                                                                                                                                                                                       | S15    | worker | b4dc1b4                     |
| T13 | Nombrar el instrumento de cada cifra en la justificación del techo: 74 s es el medidor de paridad y ~66–67 s es `Gerber::image`, sin mezclarlos (S16, R2-001)                                                                                                                                                                                                                                                                                       | S16    | worker | 2576efc                     |
| T14 | Cerrar la deuda del arnés que el log ya nombra: un `run.sh` plano arrastra un pin `skipped` del golden sin medirlo (`collect.py:262`, `pinned_skips()` en `:404`) y su advertencia no afecta el exit code, y el contador `(0 compared)` nunca incrementa porque `compare_value()` (`compare.py:58`) no devuelve nada                                                                                                                                | S15    | —      | `c68d515` + `5f4803b`       |
| T15 | Las tres anclas de línea del `README` de paridad que apuntan al código equivocado: `collect.py:141-151` cae en `artefacts_of` (el timeout está en `:155-160`, con `timeout=TIMEOUT_SECONDS` en `:160`), `:187` es una línea en blanco (`worker_count()` está en `:197`) y `:261` es el comentario de `--measure-skipped` (`ThreadPoolExecutor` está en `:279`) — anclas arregladas en `5f410a9` (L37)                                               | S16    | —      | `5f410a9`                   |
| T16 | Que `collect.py` mida el reloj de cada artefacto y que el golden gane `timeout_seconds` por entrada, con el encabezado como default; la escritura de `run.sh` deriva `max(30, ceil(medido × 1,5))`                                                                                                                                                                                                                                                  | S17    | worker | `aff399f`                   |
| T17 | Migrar los seis goldens (`fixtures/corpus/*/parity.json`, 54 entradas) con una corrida `--update` completa, y hacer que `parity.rs` exija el campo por entrada y que `compare.py` lo ignore                                                                                                                                                                                                                                                         | S17    | worker | `aff399f`                   |
| T18 | Cierre: `scripts/parity/README.md` con el campo nuevo, y corregir las tres afirmaciones viejas que contradicen los goldens — «36 parsed, 11 refused y 7 skipped» (`README.md:190-196`), el «tope de 30 s» del roadmap (`odd/roadmap/index.md:28`) y `odd/roadmap/waves.md:140-150`                                                                                                                                                                  | S17    | worker | `aff399f`                   |
| T19 | Aplicar el piso contra el encabezado (`max(header_budget, derived_budget)`) al valor que se escribe, pinear esa regla en `scripts/tests/parity-timeouts.sh` con un caso cuyo derivado caiga por debajo del encabezado, re-correr la migración del corpus y verificar que `kicad-4l-pours/silk-bottom` vuelve a `refused` y que `silk-top` conserva su estado                                                                                        | S17    | worker | `1800a13` + `3ac4e63`       |
| T20 | Pinear S17(d), la única propiedad sin check propio: `compare.py` ignora el presupuesto por entrada y sigue comparando el encabezado exacto, en un check bajo `scripts/tests/`                                                                                                                                                                                                                                                                       | S17    | worker | `3ac4e63`                   |
| T21 | Re-derivar los baselines de `board_compose_time` (`TOP_COMPOSE_BASELINE` 4,60 / `BOTTOM_COMPOSE_BASELINE` 4,89) desde una medición como la que justificó el re-pin de la placa —hoy `top` 2,27 s / `bottom` 2,37 s contra techos de 5,75 / 6,11 s, 2,5×— manteniendo el factor 1,25                                                                                                                                                                 | S6     | worker | `7c5f9fb`                   |
| T22 | Cerrar el hueco de cobertura del techo de la placa: el conteo de aplicaciones por capa de cobre en el perfil por defecto (el guard que `gate` sí corre) y el techo de reloj en el gate con nombre `scripts/perf-board-compose.sh`, sin aflojar ni re-pinear ninguna aserción                                                                                                                                                                        | S6     | worker | —                           |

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
- **L5 (T1: el reparto anterior no reproduce, y hay cuatro formas, no una).** Instrumentado el árbol actual, de los
  12 artefactos que no terminan **sólo 5 llegan a un rechazo**; **7 nunca lo alcanzan** en 100 s y están dominados
  por el costo del árbol/combine. Formas distintas dentro de los 12:
  **A (2)** par de tapas casi coincidentes: `kicad-4l-pours/silk-top` comandos 50422+50423 con extremos a
  **142,33 nm** y radios 5 µm; `silk-bottom` 36765+36766, 141,89 nm. Es la clase de L3, y es el primer rechazo.
  **B (3)** operando que **se auto-toca** al combinarse con una región vacía: `substitute-altium/top` (4618+4636,
  «revisits a piece» con el operando solo), `substitute-eagle/bottom` (15700+15804, el índice nombra el subárbol y
  no el culpable) y `eagle/inner1` (5505+5604).
  **C (2)** coincidencia exacta → eslora irresoluble: `eagle/silk-bottom` (17658+17666, distancia **exactamente 0**
  en `(109.850,-112.320)`) y `easyeda/top` (481+679, exactamente 0 en `(115.2398,-126.238)`).
  **D (7)** costo del árbol/combine, sin rechazo en 100 s: `kicad-4l-pours/top`, `kicad-large-pours/bottom`,
  `substitute-altium/{bottom,inner1,inner2}`, `eagle/inner2`, `easyeda/bottom`.
  **El S4, medido con exponente:** región de `kicad-4l-pours/inner1` truncada a 249/499/999/1999/3999/7999
  segmentos → 22,3 ms / 84,2 ms / 389,7 ms / 1,71 s / 9,54 s / 59,76 s. Pendiente en log-log: **2,27**; en
  `inner2`, **2,50**. Crece en los segmentos de la región (no en constructos), dentro de
  `points_identified_transitive`/`vertex_index` (el grafo de snaps y su clausura transitiva) y de
  `winding_number_of_segments`/`enclosed_by` (un barrido de la frontera entera por sonda).
  **Ningún arreglo cubre los dos:** indexar la estructura acelera el reintento dentro de A/B/C pero no hace O(n) el
  fallback ni elimina el rechazo; el fallback barato no ayuda a los 7 que nunca lo alcanzan; y B y C son reglas de
  corrección distintas en la misma familia de funciones.
  **Corrección de L-clasificación (114):** `kicad-large-pours/silk-top` **no** es uno de los 18; al piso compone
  (395 contornos, 8662,348502 mm², 3,484 s). El par de 170 nm de L3 es la misma clase pero no es lo que dispara
  primero en el árbol actual: a 1e-6 dispara en 4119/4121 con 32,0147 µm de separación de extremos y 201,95 nm de
  vertex-to-segment.

- **L6 (el corpus ya los mide: 11 rechazos y 7 cuelgues, contados).** Con el des-parqueo del arnés (`26519c9`),
  de los 30 artefactos que no se medían: **12 parsean**, **11 los rechaza el lector** y **7 siguen colgando**
  (`kicad-4l-pours/{top,silk-top,silk-bottom}`, `substitute-altium/{top,bottom}`,
  `substitute-eagle/{bottom,silk-bottom}`). Los 11 rechazos quedan pineados como `refused` —una **medición**, no
  un bound— y el gate avisará el día que uno empiece a funcionar; los 7 quedan `skipped` y su motivo vive en
  L5, no en el golden.
  **Lo que esto cambia para esta ficha:** el reparto de L5 se confirma desde el lado del corpus. De las cuatro
  formas, la **D** está resuelta (`d4be18f`, exponente 2,27 → 1,24); la **A** (tapas a 142 nm) y la **B**
  (operando auto-tocante) explican los 7 cuelgues; la **C** (coincidencia exacta) y el **costo del fallback**
  siguen abiertos y son los que aparecen primero en los 11 rechazos medidos.
- **L7 (forma A: diagnosticada al picómetro, la decisión del owner medida y revertida).** El par de tapas a 142,328 nm
  no es un problema de near-miss: **no debe soldarse**, no falta ninguna unión. Cada trazo compone solo (1 contorno,
  ~2 ms); juntos rechazan en 8,3 ms. La causa: una curvatura de **1,631°** sobre una tapa de 5 µm deja una cuña cuya
  lasca mide `r·θ/2·sinθ` = **2,026 nm**, contra una banda de identidad de arista de **2,000 nm** — falla por **26
  picómetros**. Y como dos de las cuatro sondas caen dentro de la banda, el desempate resuelve «conservar material»:
  esas dos colas de 71,171 nm quedan como los dos extremos de grado 1 que ninguna caminata puede emparejar.
  **El reintento sí corre** (dos intentos, el segundo con `detect_near_misses`), pero registra **cero snaps**: el par
  está dentro del radio (20 µm, 141× la brecha) y lo rechaza su **cota inferior**, porque `near_miss_fraction` y la
  rama tip-to-tip tratan toda brecha dentro de `epsilon` como ya resuelta — y `epsilon` al piso son 10 µm mientras la
  soldadura es la banda numérica de 1 nm: **(1 nm, 10 µm] no lo maneja nadie**.
  **La decisión del owner (opción A: banda 2 → 3) se midió y se revirtió.** A 3 nm la testigo compone con el área
  analítica exacta (0,001181266 / 0,002377660 mm², 9 vértices) pero el costo es inaceptable: `kicad-2l-simple/top`
  se rechaza en el command 842 y pierde **482,19687196320746 mm²**; `bottom` en el 5100 y pierde
  **901,4134638034379**; una tira de intersección de 3 nm se **borra** en vez de rechazarse
  (`boolean_no_probe_envelope` rojo), y **ninguno de los siete cuelgues se destrabó**. Banda de vuelta en 2 con las
  dos mitades de la medición escritas en la constante; la testigo queda `#[ignore]`ada **con sus aserciones
  intactas**, para que una palanca más angosta esté a un borrado de `#[ignore]` de quedar guardada.
  **La conclusión que reordena esta ficha:** la banda es la **pregunta correcta con el alcance equivocado** — la
  identidad se pregunta por par de piezas y la contesta un número global. Pero además, medido: **arreglar este par no
  destraba ninguna capa**, porque el costo de las siete es el **fallback** y el árbol. La palanca angosta (banda 2
  general, 3 sólo para las dos colas de una curvatura; o darle a una pieza de 71 nm una sonda que pueda usar en vez
  de ensanchar qué cuenta como una arista) queda **detrás de S2**: sin el fallback arreglado, no tiene valor probado.
- **L8 (revisión nativa de `9b0dc17`: aprobada, con cinco hallazgos no bloqueantes).** Linaje
  `review-42054804ddfb48fd`, tier `medium`, lentes `readability` + `reliability`, dos corridas de modelo
  (`pi_host_relay`), autoridad quemada con `gentle-ai.review-acknowledged/v1`. Los cinco son **informativos**: no
  abrieron corrección ni reabren la revisión. Dos importan y quedan como trabajo aparte:
  **R3-001 (reliability, WARNING)** y **R2-002 (readability, WARNING)**, `near_miss_cap_pair.rs:275-279`: la
  aserción de banda fija `2.0 * DEFAULT_RESOLUTION` porque `COINCIDENCE_BAND` es privada, así que **si la banda se
  ensanchara a 3 —el intercambio que este mismo archivo documenta— la testigo seguiría pasando**: la decisión de
  mantenerla en 2 no tiene guardia activa. Arreglarlo exige exponer la constante o un accesor de test.
  **R2-001 / R3-002**, `:139-151`: el rustdoc del helper `bend` dice que su argumento es el segundo trazo, pero la
  implementación lo trata como el primero (`first-1`, `first`, `first+1`); quien siga la documentación mediría otro
  par en silencio. **R2-003**, `:281-296`: `turn_nm` guarda **grados** junto a campos en nanómetros.
- **L9 (pausa del 2026-11-29, pedido del owner: «en cuanto se pueda pausamos»).** S2 **no está empezado en `master`**.
  La unidad que lo arrancaba se canceló al pedir la pausa, y su trabajo a medio hacer quedó preservado en la rama
  **`wip/122-fallback`** (`c669d37`): un helper `combine_into` que arrastra el conteo de pliegues y nombra el
  constructo al que se refería un rechazo, más el instrumento de costo sobre el stream truncado. **No es
  entregable ni está revisado**: la propiedad de S2 —que recuperarse de un rechazo cueste del orden de la unión y
  que la imagen quede bit a bit idéntica— no se alcanzó.
  **Estado de la ficha al pausar:** forma **D** resuelta (`d4be18f`, exponente 2,27 → 1,24); forma **A**
  diagnosticada al picómetro y su ensanche **revertido por medición** (L7); **B**, **C** y **S2** abiertas.
  El corpus mide **36 parsed / 11 refused / 7 skipped** de 54, y los 7 cuelgues son lo que S2 desbloquearía.
- **L10 (los dos cuelgues: no era el árbol, era un barrido «defensivo»; `4d7693c`).** Atribuido con un perfilador
  de niveles temporal (retirado): **todos los niveles del árbol cuestan lo mismo** (2,62 / 2,45 / 2,32 / 2,35 / 2,45
  / 2,39 s los seis primeros, después 1,20 … 0,91 s), o sea _n_·log _n_ — el árbol estaba sano. El término no lineal
  estaba **dentro de un merge**: `assemble` corría un barrido lineal O(vértices) «defensivo» sobre **cada** extremo
  que creaba un vértice — **583.000 barridos y 1.440 millones de comparaciones** en un ensamblado de 19.746 piezas,
  **630 ms de 658**. El mismo barrido estaba en `odd_degree_points`, en el camino del reintento de near-miss de
  cada merge rechazado: **1,19 s por merge reintentado**.
  **Arreglo:** `vertex_census` indexa ambos con la grilla de la propia banda de soldadura, conservando la
  semántica del desempate (menor índice entre vértices cercanos); el barrido defensivo se borra con el argumento
  de completitud de la sonda de nueve celdas, y un test compara el censo indexado con el barrido que reemplazó
  (falla si la ventana se angosta a una celda).
  **Resultado:** `kicad-4l-pours/silk-bottom` **termina** en 34,1 s con rechazo medido en el command 32670, y
  `silk-top` **compone** en 68,4 s: 1 824 contornos, 58 333 puntos, **3 248,033685046192 mm²**, 95 constructos
  saltados. Imagen idéntica: el corpus entero medido artefacto por artefacto contra sus goldens, con **sólo los
  tiempos movidos**; anclas de cobre exactas (482,19687196320746/35 y 901,4134638034379/64).
  **Pin obsoleto corregido:** el conteo de aplicaciones de la recuperación pasa de **4 a 2**, y la causa está
  confirmada: `b8579a6` hizo que ese lote **componga**, así que se une entero en vez de dividirse. Menos
  aplicaciones, no una regresión. **Consecuencia anotada:** ese test ya **no llega a la división**, así que una
  regresión del descenso sólo la cubren los fixtures sintéticos; re-armarlo necesita un par del corpus que siga
  rechazándose.
- **L11 (decisión del owner sobre el techo del arnés: opción B).** Hoy **exactamente un** artefacto supera los 60 s
  de `timeout_seconds`: `kicad-4l-pours/silk-top`, que **compone** en 68,4 s; el siguiente es `silk-bottom` en
  34,1 s. Subir el techo a 90 (o 105) y re-pinear `silk-top` como `parsed` retiraría el punto ciego —hoy no se mide
  nunca, porque está pineado `skipped`— al costo de ~34 s por corrida completa, para siempre. **El owner eligió
  dejarlo en 60 y atacar el costo por merge**, así que `silk-top` queda **compone pero sin golden** hasta que su
  tiempo baje de 60 por sí solo.
- **L12 (lo que queda, medido, para la próxima sesión).** Después de `4d7693c`, un merge de 20.000 piezas cuesta
  **330 ms, 83 % en `cut`+`decide`** (107+167 ms, cuatro consultas de pertenencia por pieza), y la recuperación
  **re-une cada nivel de halving desde cero**: ~24 s de los 46,5 s de aplicaciones de `silk-top`. Reutilizar las
  regiones intermedias del árbol quitaría esos 24 s a cambio de O(S log n) de memoria transitoria (~40-70 MB), que
  es una decisión de diseño y no un defecto. Ese es el camino para bajar `silk-top` de 60 s sin tocar el techo.
- **Estado de la ficha al cerrar esta sesión:** **D** y **S2** resueltos y revisados; **A** diagnosticada y su
  ensanche revertido por medición; el costo del árbol **medido y descartado como culpable**; quedan **B**, **C** y el
  costo por merge / reutilización de regiones intermedias.
- **L13 (revisión nativa del cierre: aprobada, con dos defectos del instrumento).** Linaje
  `review-bf005e780273f7d7`, lente `readability`, una corrida. Aprobada; los dos hallazgos son **informativos** y
  los dos son del **instrumento nuevo** (`cam-gerber/tests/union_tree_cost.rs`), no del código de producción:
  **R2-001** el comando de reproducción documentado usa `SIZES=10345`, pero esa capa tiene **10 250 constructos** y
  el test saltea cualquier tamaño mayor, así que seguir la documentación no imprime nada; **R2-002**
  `measure_the_batch_structure` afirma reportar lotes oscuros y constructos claros, pero `RegionEnd` y los
  constructos genéricos **no miran la polaridad**: mete material claro en los lotes oscuros y subcuenta los claros.
  **Para la próxima sesión:** son dos arreglos chicos en el instrumento, y el instrumento es lo que va a usar quien
  ataque el costo por merge (L12) — conviene arreglarlos antes de confiar en sus tablas.
- **L14 (T4: el instrumento medido; R2-001 no reproducía como estaba escrito y R2-002 sí).** **R2-001:** el
  parser cuenta **10 345** constructos en `kicad-4l-pours/silk-top` (57 405 comandos), no 10 250, y el comando
  documentado (`SIZES=10345 LAYERS=kicad-4l-pours/silk-top cargo test -p cam-gerber --release --test
  union_tree_cost -- --ignored --nocapture`) **sí imprime**: `kicad-4l-pours/silk-top: 10345 constructs, 57405
  commands` y luego `10345 constructs: 81.682 s, polygons=1824, points=58333, area=3248.033685046193, skipped=95`.
  El 10 250 de la tabla es lo que el lote **aplica** —10 345 parseados menos 95 que saltea el lector—; en
  `silk-bottom` son 6 670 parseados, 68 saltados y 6 602 aplicados. El defecto real era de nombres: la tabla
  llamaba «constructs» a los aplicados y nada decía qué cuenta `SIZES`, que es lo que hizo leer el comando
  documentado como muerto.
  **Arreglo:** la tabla dice «applied constructs», el doc dice que `SIZES` cuenta constructos parseados (el número
  de la primera línea) y un tamaño mayor se saltea **con aviso** (`SIZES=10346` → `10346 constructs: skipped, the
  layer has 10345`) en vez de en silencio. El comando documentado no cambia: `SIZES=10345` es la capa entera.
  **R2-002 reproducido** en la única capa con claros, `fixtures/gerber/pour-with-clears.gbr` (ningún artefacto
  del corpus tiene `%LPC%`: 0 de 54), con `LAYERS=../gerber/pour-with-clears cargo test -p cam-gerber --release
  --test union_tree_cost measure_the_batch_structure -- --ignored --nocapture`: antes,
  `../gerber/pour-with-clears: 4 constructs in 2 dark batches, 2 polarity commands, 1 clear constructs; largest [2, 1]`
  —dos regiones claras dentro del lote oscuro y un solo claro contado—, y la testigo nueva fallaba con `left: [1, 2]`
  contra `right: [1]`; después, `4 constructs in 1 dark batches, 2 polarity commands, 3 clear constructs; largest [1]`
  y la testigo pasa. **Arreglo:**
  `construct_structure` clasifica todo constructo (región, trazo o flash) por la polaridad vigente y afirma
  `oscuros + claros == count_constructs`; el caso queda pineado por
  `clear_regions_and_flashes_are_not_dark_batch_material`, que corre en el test normal, mientras el instrumento
  sigue `#[ignore]`ado por costo. Las dos capas del corpus no cambian (todo oscuro) y el invariante queda
  ejercitado: `kicad-4l-pours/silk-top: 10345 constructs in 1 dark batches, 1 polarity commands, 0 clear
  constructs; largest [10345]`; `kicad-4l-pours/silk-bottom: 6670 constructs in 1 dark batches, 1 polarity
  commands, 0 clear constructs; largest [6670]`. **GREEN:** el comando documentado imprime `10345 constructs:
  80.833 s, polygons=1824, points=58333, area=3248.033685046193, skipped=95`;
  `cargo test -p cam-gerber --test union_tree_cost` da `1 passed; 2 ignored`; `cargo build -p cam-gerber` limpio.
- **L15 (revisión nativa del arreglo del instrumento: aprobada en la primera pasada, sin hallazgos).** Linaje
  `review-66083bff16897702`, `target` `sha256:dd52d27d1f6de188a898ba3c9a8c2e3c205a391cc5fae6a694ce079eba5d6097`,
  base `f608a4b`, rango entregado `f608a4b..6f90768`: los dos commits son `aeb1591` (el arreglo de T4 sobre
  `union_tree_cost.rs`) y `6f90768` (la columna de commit de T4 en la tabla). Tier `medium`, **2 archivos**
  cambiados y **162 líneas originales** cambiadas, presupuesto de corrección **81**. Las dos lentes eran
  requeridas y las dos se entregaron: `review-readability` y `review-reliability`. **Veredicto: aprobada**, sin
  un solo hallazgo —ningún bloqueante severo, nada que corregir, sin ronda de refutador—; la autoridad se
  reconoció y se quemó sobre la revisión `sha256:b0623e5a81979a4fbb86036d58a8fbc5cdddbdf5a6ad632a0588a2c189e6b60a`.
  **Costo del revisor**, por si una sesión futura se pregunta qué compró esta pasada: dos corridas de modelo,
  transporte `pi_host_relay`, **26 160 tokens** combinados, ~**0,0218 USD**.
  **Lo que esta revisión NO hace:** es una mirada externa adicional, no una autorización para entregar. Las
  comprobaciones que valen siguen siendo las que ya quedaron anotadas en L14 —la testigo de polaridad
  (`clear_regions_and_flashes_are_not_dark_batch_material`), la corrida PRESERVE contra el corpus, y
  `cargo build -p cam-gerber`.
  **Para la próxima sesión:** el costo por merge de L12 con la reutilización de regiones intermedias sigue siendo
  el camino para bajar `silk-top` de 60 s, y **B** y **C** de esta ficha siguen sin resolver.

- **L16 (T5: los vértices que el árbol lleva, medidos, y la réplica que los hace creíbles).** Instrumento nuevo
  `measure_the_union_tree_by_level` en `src-tauri/crates/cam-gerber/tests/union_tree_cost.rs`: arma el lote de la
  capa constructo por constructo por la entrada pública —`image_reporting` sobre una ventana que lleva el punto de
  dibujo y la apertura, que es todo el estado que el constructor lee fuera del constructo— y reconstruye la unión
  balanceada par por par, la cola impar que sube sin unirse, y, esto es lo que el primer intento no tenía, el
  descenso y las aplicaciones de `union_run`/`apply_run`.
  **La guarda la primera vez, y por qué falló:** con sólo `union_all` replicado,
  `SIZES=10345 LAYERS=kicad-4l-pours/silk-top cargo test -p cam-gerber --release --test union_tree_cost
  measure_the_union_tree_by_level -- --ignored --nocapture` imprimió `refused: level 6 pair 0: edit refused: the
  arrangement revisits a piece, so its pieces cannot be chained closed`, en 11,61 s. **La réplica estaba mal, no la
  expectativa:** la región de una capa entera no sale de un árbol, sale del árbol **más** la recuperación de L12 —
  el rechazo divide el run en las cuatro partes de `union_run`, cada parte se vuelve a unir desde cero y los
  operandos se aplican a la imagen en `apply_run`. Replicado eso, la guarda pasa: `polygons=1824, points=58333,
  contours=1824, area=3248.033685046205`, o sea **1 824 / 58 333 / 3 248,033685046205** contra los pineados
  **1 824 / 58 333 / 3 248,033685046193**. Los últimos decimales del área difieren en **1,2e-11 mm²** (relativo
  **3,7e-15**), dentro de la tolerancia del arnés (`RELATIVE_EPSILON = 1e-9`): la primera aplicación del pase une
  contra la imagen vacía y el kernel devuelve otro orden de vértices, que redondea distinto. **Segunda prueba de
  fidelidad, independiente de las tres cifras:** `SIZES=6670 LAYERS=kicad-4l-pours/silk-bottom` rechaza en el
  **command 32670** —el mismo que midió L10— en 41,48 s (65,50 s en un host cargado), precedido de `6670
  constructs: batch of 6602 regions in 2.223 s`.
  **La tabla de `kicad-4l-pours/silk-top` entera** (`SIZES=10345`; segundos = merges de ese nivel, `bytes` =
  `puntos*24 + contornos*32` acumulados):
  | nivel     | nodos  | puntos  | puntos acum.  | contornos   | s          | s acum. | bytes acum.     |
  | --------- | ------ | ------- | ------------- | ----------- | ---------- | ------- | --------------- |
  | 0         | 40 222 | 487 362 | 487 362       | 41 894      | 0,000      | 0,000   | 13 037 296      |
  | 1         | 20 108 | 405 557 | 892 919       | 25 493      | 6,789      | 6,789   | 23 586 440      |
  | 2         | 10 053 | 363 207 | 1 256 126     | 17 138      | 6,627      | 13,416  | 32 851 824      |
  | 3         | 5 026  | 341 701 | 1 597 827     | 12 896      | 6,560      | 19,976  | 41 465 320      |
  | 4         | 2 513  | 328 569 | 1 926 396     | 10 788      | 6,562      | 26,539  | 49 696 192      |
  | 5         | 1 256  | 319 830 | 2 246 226     | 9 861       | 6,722      | 33,260  | 57 687 664      |
  | 6         | 628    | 312 769 | 2 558 995     | 9 305       | 6,718      | 39,979  | 65 491 880      |
  | 7         | 233    | 238 110 | 2 797 105     | 6 916       | 5,440      | 45,419  | 71 427 832      |
  | 8         | 116    | 225 321 | 3 022 426     | 6 624       | 5,198      | 50,617  | 77 047 504      |
  | 9         | 58     | 224 075 | 3 246 501     | 6 561       | 4,867      | 55,484  | 82 635 256      |
  | 10        | 28     | 206 363 | 3 452 864     | 6 066       | 4,193      | 59,677  | 87 782 080      |
  | 11        | 13     | 184 086 | 3 636 950     | 5 479       | 3,521      | 63,198  | 92 375 472      |
  | 12        | 6      | 156 236 | 3 793 186     | 4 752       | 2,753      | 65,951  | 96 277 200      |
  | 13        | 3      | 114 533 | 3 907 719     | 3 636       | 2,125      | 68,076  | 99 142 344      |
  | 14        | 1      | 58 260  | 3 965 979     | 1 831       | 1,113      | 69,190  | 100 599 176     |
  | **total** | —      | —       | **3 965 979** | **169 240** | **69,190** |         | **100 599 176** |

  Los segundos varían con la carga del host y los conteos no: tres corridas del mismo comando dieron **69,190 s**,
  **72,802 s** y **160,195 s** de merges con los mismos **3 965 979** puntos y **169 240** contornos (la tercera
  con el host cargado). La tabla es la de la corrida de 69,190 s; las dos cifras que deciden —puntos y bytes— no
  dependen de eso.

  **Las dos cifras que deciden:** **3 965 979 puntos** sumados sobre todos los niveles, y **69,190 s** de merges
  para el árbol entero (más 11,055 s de aplicaciones y 0,341 s que el instrumento gasta contando puntos: 80,586 s de
  punta a punta, contra los 80,833 s que el instrumento de truncamiento midió para la misma capa en L14 — los dos
  caminos coinciden dentro del 0,3 %, así que la réplica no está midiendo un pase más barato).
  **La aritmética de bytes, con sus entradas:** `3 965 979 × 24 = 95 183 496` más `169 240 × 32 = 5 415 680` da
  **100 599 176 B ≈ 100,6 MB (95,9 MiB)**. El nivel 0 —el lote, que el pase ya tiene en la mano— pone
  `487 362 × 24 + 41 894 × 32 = 13 037 296 B`; los niveles 1..14, que son la memoria que un reuso agregaría, ponen
  `3 478 617 × 24 + 127 346 × 32 = 87 561 880 B ≈ 87,6 MB (83,5 MiB)`. Un nivel solo no pasa de **10,5 MB**
  (nivel 1: `405 557 × 24 + 25 493 × 32 = 10 549 144 B`): el árbol no carga 88 MB en un instante, los lleva
  **sumados sobre 15 niveles y 20 árboles**, y un nivel lleva del orden de **5 a 8×** la región final (nivel 0:
  487 362 puntos de vértice contra los 58 333 del resultado) porque cada merge corta piezas que el siguiente vuelve
  a unir.
  **Lo que esto corrige de L12:** el «~40-70 MB» no tenía medición detrás y queda por debajo de lo medido; y el
  reparto «22,6 s de árbol / 46,5 s de aplicaciones» **no se reproduce**: medido, los merges son **69,190 s** y las
  aplicaciones **11,055 s**. La tabla de L10 suma 10 250 en su columna de merges —los constructos de **un** árbol—
  mientras que la recuperación construye **20** (el contador lo imprime la corrida); eso, y no un nivel suelto, es
  lo que un reuso de las regiones intermedias ahorraría. **Lo que esta medición NO tiene:** el costo de una
  reutilización real (qué niveles se conservan y hasta cuándo) y la memoria de pico de un diseño concreto; lo
  medido es la suma de vértices de los árboles que el pase construye hoy, que es la entrada de esa decisión.

- **L17 (T6: la recuperación continúa el árbol; el conteo baja de 20 a 18 y el pico es 4,4 MiB).** **RED, medido
  por la superficie pública:** `cargo test -p cam-gerber --release --test fallback_cost
  the_whole_silk_top_recovery_builds_the_trees_it_needs -- --ignored --nocapture`, antes del cambio:
  `kicad-4l-pours/silk-top: 104.314 s, boundaries=1824, area=3248.033685046193, trees=20`. La testigo sintética
  `a_refusal_reuses_the_completed_nodes_instead_of_rebuilding_them` fallaba con `left: 3, right: 1`: tres árboles
  para un lote con un rechazo un nivel arriba, porque el camino viejo reconstruía los dos operandos desde sus
  hojas.
  **El diseño, y por qué es preciso al nivel:** `Node`/`Level` llevan los nodos con `base`, `span` y `end`;
  `Refusal` devuelve cuatro `Level`s: `before` es el prefijo de **este** nivel que ya se unió (está en `span*2`,
  un nivel arriba), `first` y `second` son los dos nodos completos que no se unieron, y `after` es el resto del
  nivel que rechazó. `union_all` arranca de un `Level` y sigue emparejando como lo habría hecho el árbol; el
  worklist de `union_run` guarda `Level`s en vez de slices, y `apply_run` no cambia. Cada parte arranca del nivel
  más profundo que la cubre exactamente y ninguna cruza de nivel, así que el emparejamiento y la soldadura son
  los mismos. Las líneas que lo cargan: `lib.rs:864` (`struct Level`), `lib.rs:900` (`struct Refusal`),
  `lib.rs:926` (`union_all`), `lib.rs:1057` (`union_run`).
  **Lo que el conteo de 20 esconde, medido con trazas temporales (retiradas):** en `silk-top` hay **un solo**
  rechazo dentro del árbol (`base=0, span=64, position=0`, o sea el nivel 6, par 0). `union_run` viejo construía
  cuatro árboles para las cuatro partes (raíz, `first`, `second`, `after`); el nuevo construye dos (raíz y
  `after` desde `span=64`, que compone). **Lo observado es 20 → 18**, o sea dos árboles menos; que los otros
  **16** sean el halving de `apply_run` cuando **la imagen** rechaza un operando (que S9 deja intacto por diseño)
  es **inferencia**: 18 − 2 = 16 se sigue de la resta, no de una traza. El ahorro de merges está en no rehacer
  los niveles bajos del `after` (y en no rehacer `first`/`second`), no en el conteo, que era mayormente del otro
  mecanismo.
  **Bit a bit, comprobado contra el código base:** el `DefaultHasher` de Rust sobre `format!("{region:?}")` de
  `image_reporting(standard())` da el mismo valor antes y después para `substitute-altium/top` (la capa del
  corpus que se recupera de un rechazo): `79e3bc6feeb0af10`, 634 polígonos, 20 472 puntos, área
  `2478.89728050178791818`; y para `kicad-large-pours/silk-top` (compone): `918d2f985410c62c`, 395 polígonos,
  9 656 puntos, `8662.34850215360711445`. El corpus con `scripts/parity/run.sh` da **37 parseados, 5 saltados, 12
  no parseados de 54** y «the corpus matches its goldens» (**0 divergencias**); los **31 `.gbr`** parseados
  reproducen sus conteos exactos y el área a `1e-9` relativo. Ningún pin de `applies` ni de `refused` se movió, y
  los de `applies` no son cuatro constantes: son dos literales —`const APPLIES: usize = 2` y la cota
  `applies <= 8`— y dos expresiones, `1 + 2 * PAIRS` (`PAIRS = 3`, o sea 7) y `1 + 2 * DEEP_PAIRS`
  (`DEEP_PAIRS = 800`, o sea 1601), más el literal 3 que pinea la fixture de T6. El corpus pinea **12**
  artefactos `refused` de 54. El único observable que se movió es el conteo de árboles nuevo, que esta tarea
  pinea.
  **Antes/después, mismo instrumento:** `REUSE=0 SIZES=10345 LAYERS=kicad-4l-pours/silk-top cargo test -p
  cam-gerber --release --test union_tree_cost measure_the_union_tree_by_level -- --ignored --nocapture` →
  **20 árboles** y **3 584 213** puntos sobre todos los niveles; `REUSE=1` con el mismo comando → **18 árboles** y
  **3 143 948** puntos, con el **mismo pico** de **4 591 464 B**. **Lo que se reporta son esos conteos y no los
  segundos:** la misma corrida dio 67,057 s / 58,756 s de merges y 10,572 s / 10,718 s de applies, el verificador
  independiente midió 10,474 s y 10,276 s de applies, y la sesión anterior había medido 12,332 s y 13,400 s —
  tres signos distintos para la misma comparación, así que acá no hay claim sobre el costo de los applies. La
  tabla se pinea en la corrida `REUSE=1` (merges 58,756 s, total 69,725 s).
  **El pico, contra L16:** **4 591 464 B (4,4 MiB)** de geometría fusionada viva a la vez, la misma cifra en los
  dos diseños. **No es un nivel, y no lo fija el nivel 1:** en la corrida `REUSE=1` el nivel 1 solo pone
  `318 379 × 24 + 19 190 × 32 = 8 255 176 B` (7,9 MiB), casi el doble del pico, y los bytes que L16 tabula son
  **totales por nivel sumados sobre todos los árboles** del pase, no un instante. El instrumento recoge el pico en
  `Levels::spend`, merge a merge, y el mayor se alcanza **durante el descenso**; el instrumento no imprime en qué
  merge ni en qué nivel, y esta ficha **no atribuye** por qué la cifra coincide en los dos diseños. Sumando el lote (2 871 808 B) son ~7,1 MiB, y el acumulado de todos los niveles es 79 219 232 B: el
  diseño concreto junta 4,4 MiB, no 79 MB, y sigue muy por debajo de los **40-70 MB** fantasma de L12.
  **Lo que no trajo:** `silk-top` sigue por encima de los 60 s (58,8 s de merges en la corrida pineada, más los
  applies), porque lo que queda son, por inferencia, los 16 árboles del halving de `apply_run`; atacarlos es la
  unidad aparte que L12 dejó anotada y no entra en S9. **Lo que no se pudo medir:**
  `cargo test -p cam-geom --release` falla en
  `bottom_refusal_windows::the_four_healthy_layers_answer_the_same_at_both_tolerances` (`mask-bottom` mide
  `(169, 2)` contra el pin `(163, 14)` a `1e-6`); **se reprodujo con el `lib.rs` del commit base** y el
  verificador independiente lo confirmó sobre ese mismo base: la suite `bottom_refusal_windows` del commit
  `3e525af`, corrida en una copia temporal, da `5 passed; 1 failed` con esa misma aserción, así que es un pin
  previo y ajeno a este cambio, no una regresión de la reutilización. Las dos testigos de determinismo
  (`boolean_properties`, `region`) pasan.

- **L18 (T7: la partición del rechazo queda afirmada, y L17 corregida).** Un verificador independiente leyó el
  diff de S9 en adversarial y lo **aprobó sin hallazgo bloqueante** (imagen bit a bit, pines intactos); lo que
  marcó es que la garantía de conteo de nodos vivía sólo en el razonamiento y en la prosa de L17, y encontró
  errores de hecho en L17. Esta unidad cierra las dos cosas y **no toca producción**: sólo
  `cam-gerber/tests/fallback_cost.rs` y esta ficha.
  **Las tres sondas nuevas**, todas en `fallback_cost.rs`, con el valor que imprimió la corrida:
  `the_tree_count_is_unions_and_not_constructs` — lote vacío **0 árboles / 0 applies**, un constructo **0 / 1**,
  dos constructos **1 / 1**; el conteo es uniones construidas, no constructos llevados.
  `a_refusal_with_completed_runs_on_both_sides_continues_the_tree` — doce constructos, seis pares, rechazo en el
  segundo par del nivel: **2 árboles**, **5 applies**, **1** contorno, **201,5 mm²**, y el cuerpo sin tapa sigue
  rechazando con «the arrangement revisits a piece». Es el caso que ninguna fixture anterior tenía: run completo
  **delante** (`before` = un nodo ya unido de `span*2`) y **detrás** (`after` = dos nodos del nivel que rechazó),
  con los tres vuelos de medio milímetro en tres partes distintas —uno en `before`, el del cuadrado que rechaza en
  `first`, uno en `after`— así que un nodo perdido o duplicado no compone 201,5 mm². Los 5 árboles del reparto
  viejo son aritmética sobre la partición de `3e525af` (raíz más un árbol por parte, y las cuatro partes tenían
  al menos dos constructos), no una medición: ese commit no tiene el contador.
  `the_recovered_layer_is_the_region_the_abandoned_tree_pairs` (`#[ignore]`, el comando va en su doc) —
  `substitute-altium/top`: **634** contornos, **20 472** puntos, FNV-1a **3 761 889 715 045 267 821**
  (`0x3434eac3b577f96d`), **el mismo valor en el commit base `3e525af` y en este árbol** — medido en las dos
  copias, la base en un directorio temporal fuera del repo. **El literal que traía esta unidad**
  (`9 809 271 439 329 381 920`) **no se reproduce**: no es el FNV-1a de esa cadena (da el de arriba) ni el
  `DefaultHasher` de L17 (`79e3bc6feeb0af10`, reproducido en las dos copias), así que se pineó el valor medido y
  el literal quedó reportado como no reproducible en vez de forzado.
  **Correcciones de L17, cada una con lo que la establece:** (a) los `applies` pineados no son cuatro constantes —
  son dos literales (`const APPLIES: usize = 2` y la cota `applies <= 8`) y dos expresiones (`1 + 2 * PAIRS` con
  `PAIRS = 3` = 7, y `1 + 2 * DEEP_PAIRS` con `DEEP_PAIRS = 800` = 1601), más el literal 3 que pinea la fixture
  de T6; (b) el pico de 4 591 464 B **no lo fija el nivel 1**: en la corrida `REUSE=1` el nivel 1 solo pone
  8 255 176 B (8 255 176 = `318 379 × 24 + 19 190 × 32`, y 11 126 984 − 2 871 808 en la columna acumulada),
  casi el doble del pico, y lo que L16 tabula son totales por nivel sumados sobre todos los árboles del pase; el
  pico se alcanza **durante el descenso** y la coincidencia entre los dos diseños no se atribuye;
  (c) el «los applies suben de 12,332 s a 13,400 s» se retira — en esta corrida fueron 10,572 s y 10,718 s y el
  verificador midió 10,474 s y 10,276 s, tres signos distintos para la misma comparación: lo que se reporta son
  los conteos (20 → 18 árboles, 3 584 213 → 3 143 948 puntos, mismo pico), no los segundos;
  (d) el «16 de 18 son el halving de `apply_run`» es **inferencia** — lo observado es 20 − 18 = 2, y 18 − 2 = 16
  se sigue de ahí; (e) el fallo de `bottom_refusal_windows` (`mask-bottom`, `(169, 2)` contra el pin
  `(163, 14)`) quedó confirmado sobre el commit base —`5 passed; 1 failed` en la copia temporal de `3e525af`— y
  por el verificador independiente, así que es previo y ajeno; (f) el hash de L17 es `DefaultHasher`, no un
  FNV-1a, y ahora está dicho; (g) la cabecera de `fallback_cost.rs` decía **11** artefactos `refused` y son
  **12** (`grep` de `"status": "refused"` sobre `fixtures/corpus/*/parity.json`: 12 de 54, con `37 parsed / 5
  skipped`; el que faltaba en la lista es `substitute-altium/bottom`) — el 11 estaba en esa cabecera, no en L17,
  que ya decía 12.
  **Checks:** las tres sondas por separado en verde; `cargo test -p cam-gerber --release --test fallback_cost`
  da `6 passed; 5 ignored`; `cargo test -p cam-gerber --test union_tree_cost` da `1 passed; 3 ignored`;
  `cargo build -p cam-gerber` limpio. **La sonda tiene dientes, comprobado por mutación** en la copia temporal:
  correr el borde `before_end` un `span` hace que el cuerpo desnudo deje de rechazar y la fixture falle en su
  propia aserción de rechazo; tirar el primer nodo de `after` hace fallar el conteo (`left: 1, right: 2`).
  **Riesgos que quedan:** la partición se afirma sobre fixtures sintéticos y sobre una capa del corpus; el único
  caso medido con run completo a **ambos** lados de un rechazo es la fixture sintética —de las capas del corpus
  no hay medición de las dos partes del rechazo a la vez—, y los 16 árboles de `apply_run` siguen sin sonda
  propia: sólo el total de 18 los cubre.

- **L19 (T8: el scratch de la clasificación se midió y no se entrega; el hallazgo durable es otro, y el mapa
  estaba mal en una cosa).** **Lo que se construyó y se midió.** `for_candidate_boundaries` alocaba `vec![false;
  boundaries.len()]` **por consulta** —una asignación de heap dimensionada por las fronteras del operando, con 4 a
  20 consultas de pertenencia por pieza (L12)—, y el experimento la reemplazó por un `BoundaryStamp { marks:
  Vec<u32>, generation: u32 }` creado **una vez por índice de operando** dentro de `combine`, que distingue una
  consulta de la anterior por **generación** en vez de por limpieza (`marks[id] == current` = ya visitada por
  _esta_ consulta; una generación que da la vuelta —u32— limpia el buffer en vez de leer una marca vieja). Sobre un
  par de 512 segmentos el conteo de buffers cayó de **15 872** a **2**. **RED, con el contador de scratch en el
  sitio viejo:** `cargo test -p cam-geom --release --test boolean_properties
  a_combine_allocates_its_scratch_once_per_operand` imprimió «the scratch has to be invariant over the combine's
  own queries, but a pair of 512 segments allocated 15872 buffers and a pair of 8 segments allocated 192»
  (`left: 15872`, `right: 192`). **GREEN:** el mismo comando, `1 passed`, con `boolean_properties` (`8 passed`
  con la testigo nueva, `7` sin ella) y `region` (`16 passed`) en pie.
  **Por qué no entra, con los números delante.** El reloj de `kicad-4l-pours/silk-top` no se movió: merges
  **57,362 s → 56,933 s** y applies **10,410 s → 10,138 s**, medido con `REUSE=1 SIZES=10345
  LAYERS=kicad-4l-pours/silk-top cargo test -p cam-gerber --release --test union_tree_cost
  measure_the_union_tree_by_level -- --ignored --nocapture` sobre el base `b55e914` y sobre el árbol del
  experimento. Es un **0,7 %**, y este mismo host registró para el mismo trabajo idéntico **69,190 / 72,802 /
  160,195 s** de merges en tres corridas (L16): la mejora **no es demostrable**. Y no es gratis: cuesta un scratch
  mutable enhebrado por `combine` → `combine_with_indexed` → `decide_indexed` → `enclosed_by` →
  `for_candidate_boundaries`, más dos accesores de diagnóstico y su `thread_local`. **Se revirtió** por la regla
  permanente del owner: un cambio que no se puede mostrar que ayude es un **hallazgo**, no una entrega. No hay
  ningún claim de tiempo ni de memoria en esta unidad —el pico es el mismo byte a byte, porque los buffers
  reciclados son kilobytes (`10250 × 4 B`) frente a los 4,4 MiB de geometría viva—. Los dos archivos de código
  volvieron a `b55e914` byte a byte.
  **El hallazgo durable, que vale más que el cambio.** Si el 83 % de un merge está en `cut`+`decide` y retirar la
  asignación que se hacía **una vez por consulta** no mueve la aguja, entonces el costo está en las **consultas
  mismas** —las fronteras candidatas que se visitan, `near_boundary`, el test de winding—, **no en preparar una
  consulta**. Cualquier próximo ataque a ese 83 % tiene que reducir **cuántas fronteras visita una pregunta**, no
  cuán barato es montarla; eso descarta de entrada toda la familia de «reutilizar un scratch más».
  **El mapa estaba equivocado en una cosa, y importa.** La premisa que motivó la segunda mitad de esta tarea —que
  `RegionIndex::build` corría **dos veces por `combine`**, y que se podía construir una vez y compartir— **no
  sobrevivió al contacto con el código**: los dos builds de `combine` (`boolean.rs:2923-2924` en el base)
  construyen los índices de **dos operandos distintos**, `a` y `b`, así que no hay build repetido que subir. Venía
  de un mapa leído de sólo lectura. Se dice liso y llano para que ninguna sesión futura lo persiga otra vez: el
  reintento del kernel además **ya comparte** los dos índices (`combine_with_indexed` se llama dos veces con los
  mismos `&ia, &ib`), y «un índice para las dos regiones con filtro de dueño» sería **otra estructura**, no una
  reutilización.
  **La geometría no se movió, y se midió antes de revertir.** Mismos **18** árboles, mismos **3 143 948** puntos
  sumados sobre todos los niveles, mismo pico de **4 591 464 B**, misma área (`polygons=1824, points=58333,
  contours=1824, area=3248.033685046205`) y las mismas 15 filas de nivel en las dos corridas: el experimento no
  cambiaba nada observable. El corpus tampoco: `scripts/parity/run.sh` terminó en `37 parsed, 5 skipped, 12 not
  parsed, of 54 artefacts` con «the corpus matches its goldens» y **cero** goldens modificados. (El `(0
  compared)` de esa línea es cosmético y previo: `compare.py:151` incrementa `checked` con el valor de
  `compare_value`, que devuelve `None` siempre, así que la comparación sí ocurre y una divergencia saldría como
  problema.)
  **Estado tras revertir, comprobado:** `git diff src-tauri/crates/cam-geom/` vacío y `git diff --stat` con este
  documento como único archivo; `cargo test -p cam-geom --release --test boolean_properties --test region` de
  vuelta a los conteos de antes del experimento (**7** y **16** passed; la octava de `boolean_properties` era la
  testigo del experimento y se fue con él), que es lo que prueba que la reversión es limpia;
  `cargo test -p cam-gerber --release --test fallback_cost` (**6 passed; 5 ignored**); `cargo build -p
  cam-geom` y `cargo build -p cam-gerber` limpios. Los dos accesores de diagnóstico
  (`scratch_allocations`/`reset_scratch_allocations`) y la testigo **no existen en el árbol**: se fueron con el
  experimento, y una sesión futura que los busque no los va a encontrar.
- **L20 (T6/S9: R3-001 de la revisión nativa de `review-364f9eb560c76b98` — la frase del rustdoc sobre lo
  que cuesta un rechazo quedó falsa con la reutilización de `2935921`, y ahora dice lo que el código hace).**
  Hallazgo **informativo y no bloqueante** (lente `reliability`, severidad SUGGESTION, disposición
  informacional, `lib.rs:249-251` de `f3e32d1`): el rustdoc público de `Gerber::image_trees` decía «A run that
  composes is one tree; a run the kernel refuses is divided where the refusal is and each part is unioned
  among itself, so it costs more than one» — pero el camino de reutilización aplica los nodos ya compuestos
  tal cual, y la testigo del propio T6 pinea **1** árbol para un rechazo, así que la frase **sobrestimaba** el
  costo de los rechazos cuyas partes ya son nodos completos. **La afirmación se verificó contra el código y
  las testigos, no se aceptó por palabra, y resultó cierta:** `union_all` suma **un árbol por invocación**
  (`lib.rs:939`) y devuelve `Refusal` con las cuatro partes; `union_run` empuja `after`, `second`, `first`,
  `before` y **no vuelve a llamar a `union_all`** para una parte de un solo nodo — la emite como operando
  (`lib.rs:1077`) y `apply_run` la aplica —, de modo que `first` y `second` (siempre un nodo: son los dos
  operandos rechazados) nunca cuestan un árbol y `before`/`after` cuestan uno sólo si les queda más de un
  nodo. **Lo que la frase dice ahora:** una corrida que compone es un árbol, y una corrida que el kernel
  rechaza se cuenta como ese mismo árbol donde se intentó; el rechazo se divide donde está, pero cada parte
  entra en el nivel completado más profundo del árbol abandonado que la cubre —los dos operandos rechazados
  son nodos sueltos del nivel que rechazó y se aplican tal cual, el run anterior a ellos es el nivel de
  arriba, y el run posterior arranca en el nivel que rechazó—, así que la división suma **un árbol por parte
  que todavía tenga más de un nodo y ninguno por parte que ya sea un solo nodo**: un rechazo cuyas partes son
  todas nodos sueltos o vacías cuesta el árbol que la corrida rechazada ya gastó, y uno con un run de dos
  nodos detrás cuesta **dos**. Los conteos que la frase tiene que respetar, leídos en
  `cam-gerber/tests/fallback_cost.rs`, son `a_refusal_reuses_the_completed_nodes_instead_of_rebuilding_them`
  (4 constructos: dos cuadrados y dos púas idénticas, el rechazo es el par del nivel de span 2, `before` y
  `after` vacíos) con `trees == 1` y `applies == 3`, y
  `a_refusal_with_completed_runs_on_both_sides_continues_the_tree` (12 constructos: `before` de un nodo,
  `after` de dos, que hay que unir entre sí) con `trees == 2` y `applies == 5`, frente a los **5** árboles que
  contaba la división en cuatro partes. S9, T6 y las entradas anteriores de este log no se tocaron, ni
  `odd/tasks/INDEX.md`; el cambio es **sólo el comentario**. **Checks:** `git diff
  src-tauri/crates/cam-gerber/src/lib.rs` es únicamente el bloque de rustdoc (ni código ni test ni pin
  movidos); `cargo build -p cam-gerber` limpio y **sin** `missing_docs` (la caja lo declara `warn` en
  `lib.rs:6`); `cargo test -p cam-gerber --release --test fallback_cost` da **6 passed; 5 ignored**. **Riesgo
  que queda:** el rustdoc de `union_run` (`lib.rs:1035` y `:1039`) todavía dice «each part is unioned among
  themselves» y «one tree per part»; es la misma imprecisión una capa más abajo, no estaba en R3-001 y no se
  tocó en esta unidad, así que el próximo cambio en ese archivo puede corregirla o el hallazgo puede abrirse
  aparte.

- **L21 (T9: el reparto del conteo de árboles se observa —2 del lote / 16 del halving— y la reutilización del
  halving no es precisa al nivel donde está el costo; medido, no entregado).** **La atribución que L17 tuvo que
  inferir ahora se observa.** Superficie nueva: `Gerber::image_trees_by_side` (`lib.rs:313`) devuelve el mismo
  conteo partido en `TreeSides { batch, halving }` (`lib.rs:75`), e `image_trees` sigue devolviendo
  `TreeSides::total()`. Lo único que cambió del lado del pase es dónde suma el contador: `apply_run`
  (`lib.rs:1178`) elige el lado una vez por invocación (`lib.rs:1196`) —el lote que el pase recibió, o la mitad
  que una negativa de la **imagen** dividió de él— y `union_all` sigue sumando uno por árbol. `silk-top`, por la
  superficie pública: `kicad-4l-pours/silk-top: 67.395 s, boundaries=1824, area=3248.033685046193, trees=18
  (2 batch / 16 halving)`, o sea el **2/16** que reemplaza al «18 − 2 = 16» de L17. **La premisa de la unidad era
  correcta y ahora es una medición, no una resta.**
  **El reparto del costo, que es lo que decide si vale atacarlo.** El instrumento imprime ahora los merges de cada
  lado: `whole tree (reuse=true): 15 levels over 18 trees (2/16 batch/halving), 3143948 points over all levels,
  merges 55.931 s (16.730 batch / 39.202 halving); applies 10.096 s; total 66.262 s; peak_bytes=4591464 (4.4 MiB)`.
  El halving es **el 70 % de los merges** y el lote el 30 %.
  **Qué re-unen las mitades, con la traza delante** (instrumentación temporal en la réplica, retirada). Ocho
  negativas de la imagen, en orden, con la longitud del run rechazado y los árboles que había en ese momento:
  `run=64` (el `second` del rechazo del lote, un nodo de su nivel 6), `run=32`, `run=16`, `run=10122` (la parte
  `after`), `run=5061`, `run=2530`, `run=1265`, `run=632`. De ahí salen los 16 árboles: **6** de los tres primeros
  sitios y **10** de los cinco últimos. Las mitades **no** son nodos del árbol que unió el run: `apply_run` corta
  por longitud de constructos (`lib.rs:1223`, `let middle = run.len() / 2`) y cada mitad vuelve a entrar en
  `apply_run`, que la une desde sus hojas con un árbol nuevo. Los dos trozos son las posiciones 0 y 1 del nivel con
  span `n/2` del árbol —o sea **los dos hijos de la raíz**— **sólo si `n/2` es potencia de dos**, que es exactamente
  decir que `n` lo es; y `10122 = 2 · 3 · 7 · 241`, `5061`, `2530`, `1265` y `632` no lo son. Los tres sitios que sí
  están alineados (64, 32 y 16) cuestan, medidos árbol por árbol, **0,009 / 0,003 / 0,004 / 0,002 / 0,001 s**
  (cinco de los seis; el primero queda por debajo de 0,01 s), mientras los diez grandes suman **39,78 s** de la
  traza —que incluye el conteo de puntos del instrumento, contra los 39,64 s de merges del lado—. Reutilizar los
  seis ahorraría **~0,02 s de los ~56 s de merges**: 0,04 %, tres órdenes de magnitud por debajo del ruido que L16 registró para
  trabajo idéntico (69,190 / 72,802 / 160,195 s), así que **no se entrega**, por la regla de L19. La otra mitad
  —mover el corte del `n/2` al límite del árbol para que el trozo grande ya sea un nodo— cambiaría qué regiones se
  aplican a la imagen, que es el re-emparejamiento que S9 prohíbe (`combine` no es asociativo: `assemble` suelda por
  censo y `drop_doubled_edges` depende del orden), así que no entra ni aunque el reloj lo pidiera. **Lo que la
  unidad entrega es la atribución, la condición bajo la cual la reutilización es posible y la medición de que no
  alcanza donde está el costo.**
  **Bit a bit, y el corpus.** La imagen de `silk-top` no se movió: `polygons=1824, points=58333,
  area=3248.033685046205` en el mismo comando, las mismas **15** filas de nivel, los mismos **3 143 948** puntos
  sobre todos los niveles y el mismo pico de **4 591 464 B** que la corrida de la base `dbe95da`.
  `the_recovered_layer_is_the_region_the_abandoned_tree_pairs` sigue en **3 761 889 715 045 267 821**
  (`0x3434eac3b577f96d`), **634** contornos y **20 472** puntos, y esa capa es la segunda observación del
  reparto: **5 árboles, 3 del lote y 2 del halving** (el `println` del mismo test), así que el lado del halving
  queda pineado en una capa real y barata además de en `silk-top`. `scripts/parity/run.sh`
  termina en `37 parsed, 5 skipped, 12 not parsed, of 54 artefacts` con «the corpus matches its goldens», cero
  divergencias y **ningún golden modificado**.
  **El conjunto de rechazos, antes y después, texto por texto.** Los 12 `refused` se midieron en las dos copias —la
  base `dbe95da` en un directorio temporal fuera del repo— con `BOARDS=<tablero> ROLES=<roles> cargo test -p
  cam-gerber --release --test fallback_cost measure_corpus -- --ignored --nocapture`: `kicad-4l-pours/{bottom,
  inner1,inner2}` en los commands **15154, 22031, 22034**, `kicad-large-pours/bottom` en **11654**,
  `substitute-altium/{bottom,inner1,inner2}` en **20269, 16662, 18716**, `substitute-eagle/{inner1,inner2,top}` en
  **5505, 10813, 8627** y `substitute-easyeda/{bottom,top}` en **12679** y **837** (éste con «the arrangement is
  finer than the tolerance can resolve»; los otros once con «the arrangement revisits a piece, so its pieces cannot
  be chained closed»). El `diff` de las dos salidas sin la columna de segundos es **vacío**: ningún command index y
  ninguna razón se movió. Es lo que tiene que pasar —esta unidad no toca el camino que decide un rechazo— pero
  queda medido y no argumentado.
  **Antes/después, mismo instrumento y comandos exactos.**
  `REUSE=1 SIZES=10345 LAYERS=kicad-4l-pours/silk-top cargo test -p cam-gerber --release --test union_tree_cost
  measure_the_union_tree_by_level -- --ignored --nocapture` sobre la base `dbe95da`: **18 árboles**, **3 143 948**
  puntos, merges **58,535 s** (sin reparto: el contador era uno solo), applies **10,500 s**, total **69,285 s**,
  pico **4 591 464 B**. Sobre este árbol, con el código final: **18 árboles (2/16)**, **3 143 948** puntos, merges
  **55,931 s (16,730 lote / 39,202 halving)**, applies **10,096 s**, total **66,262 s**, pico **4 591 464 B**. Los
  conteos son idénticos byte a byte; el reloj **no** es evidencia: las seis corridas del mismo trabajo medidas en
  esta sesión dieron **58,535 / 57,234 / 59,104 / 56,311 / 56,711 / 55,931 s** de merges, así que el «antes» cae
  dentro de la dispersión del «después». **No hay claim de tiempo y no hay victoria que haya superado el ruido: no
  hay victoria.** El techo sigue igual —`silk-top` compone en ~66–67 s de punta a punta contra los 60 s del arnés
  (L11)— y lo que queda es el 70 % del halving, que no baja sin re-emparejar la imagen.
  **Checks:** `cargo test -p cam-gerber --release --test fallback_cost` da **7 passed; 5 ignored** (6 + 1: la
  testigo nueva `the_tree_count_separates_the_batch_from_the_halving` pinea que un lote que compone y un rechazo
  dentro del árbol son los dos del lado del lote, **1/0** en ambos casos, para que el reparto no pueda contar un
  tipo de árbol del otro lado); `cargo test -p cam-gerber --release --test union_tree_cost` da **1 passed; 3
  ignored**; `cargo test -p cam-geom --release --test boolean_properties --test region` da **7** y **16** passed;
  `cargo build -p cam-gerber` limpio y `cargo doc -p cam-gerber --no-deps` sin un solo aviso (el enlace a
  `apply_run` desde el rustdoc público de `TreeSides` quedó como texto: un enlace a un item privado es un warning
  de rustdoc y no se deja ninguno).
  **Lo que queda sin hacer, con su razón:** (a) la reutilización de los seis árboles alineados **no se implementa**
  porque no se puede mostrar que ayude (0,02 s de ~56 s; L19); (b) el corte alineado al árbol **no se implementa**
  porque mueve la secuencia de regiones que se aplican a la imagen y S9 no lo permite; (c) **no hay fixture
  sintética del halving**: las dos observaciones del lado del halving son capas del corpus
  (`substitute-altium/top` 3/2 y `silk-top` 2/16) y ninguna fixture sintética lo alcanza, así que el aviso de
  L18 sigue en pie —construirla exige un par que la imagen rechace al aplicarlo y acepte en sus mitades, y eso no
  salió de los fixtures que hay—; (d) la imprecisión de `union_run` (`lib.rs:1086`
  y `:1090`) que L20 nombró sigue sin tocar: no es parte de esta unidad.

- **L22 (T9/S12: R2-001 de la revisión nativa de `review-a7a5342af451914a` — la frase del rustdoc sobre
  cuándo una mitad no cuesta un árbol era falsa, y ahora dice de qué depende).** Hallazgo informativo y no
  bloqueante (lente `readability`, severidad WARNING, disposición informacional, `lib.rs:306-308` de
  `fa1a4d5`): el rustdoc público de `Gerber::image_trees_by_side` decía «the halves `apply_run` divides a run
  into are the two nodes the run's own tree merged last, so a half is already a completed node — and costs no
  tree — exactly when the refused run's length is a power of two, which is what the instrument's split shows
  on `kicad-4l-pours/silk-top`». Son dos afirmaciones falsas en una —una sobre el código y otra sobre su
  propia medición—, y **se verificaron contra el código y contra L21 antes de aceptarlas**. **Lo que el código
  establece** (`apply_run`, `lib.rs:1187`): el único camino que no construye un árbol es el retorno temprano
  de un solo constructo (`lib.rs:1199`); toda mitad con más de un constructo vuelve a entrar en `apply_run` y
  `union_run` la une desde sus hojas con un árbol nuevo, que `union_all` suma al lado del halving
  (`*trees += 1`, `lib.rs:999`). Una negativa de la imagen corta por longitud de constructos
  (`lib.rs:1232`, `let middle = run.len() / 2`) y aplica las dos mitades (`lib.rs:1233`), así que **una mitad
  cuesta un árbol siempre que tenga más de un constructo**: un run rechazado de **2** constructos no suma
  ningún árbol de halving, y las potencias de dos 4, 8 y 16 suman **dos** (mitades de 2, 4 y 8), no cero.
  **Lo que la medición dice:** L21 registra las tres negativas alineadas (64, 32 y 16) como **6 de los 16**
  árboles del lado del halving —0,009 / 0,003 / 0,004 / 0,002 / 0,001 s cada uno, el sexto por debajo de
  0,01 s— y las cinco desalineadas (10122, 5061, 2530, 1265, 632) como los otros **10**, que cargan **39,2 s de
  los 55,9 s** de merges del pase. O sea: las negativas potencia de dos **sí** suman árboles del halving, y son
  justamente las más baratas, no las únicas gratuitas. **Lo que la frase dice ahora:** que `apply_run` corta
  por longitud, que una mitad con más de un constructo vuelve a entrar y se une desde sus hojas como árbol
  propio, así que una mitad cuesta un árbol salvo que sea un solo constructo —un run rechazado de dos no suma
  ninguno, y toda negativa más larga suma uno por mitad que no sea un constructo suelto, o sea los dos para una
  longitud par—; y que **el largo potencia de dos no hace gratis la mitad, hace que la mitad sea una región que
  el árbol del propio run ya había unificado** (porque `n / 2` es entonces potencia de dos y las mitades son
  los dos operandos del último merge de ese árbol), mientras que un largo desalineado corta por nodos que
  ningún nivel del árbol cubre. La recuperación **recomputa** las mitades en vez de reutilizarlas en los dos
  casos, y eso es el costo que el reparto muestra: **6** árboles de 0,001–0,009 s contra **10** que cargan
  39,2 s de 55,9 s. S12, T9 y las entradas anteriores del log no se tocaron, ni `odd/tasks/INDEX.md`; el
  cambio es **sólo el rustdoc** (16 líneas `///` en lugar de 4, ningún otro archivo del código). **Checks:**
  `git diff src-tauri/crates/cam-gerber/src/lib.rs` es únicamente el bloque de rustdoc, sin una línea de
  código; `cargo build -p cam-gerber` limpio y sin `missing_docs`; `cargo test -p cam-gerber --release --test
  fallback_cost` da **7 passed; 5 ignored**; `cargo doc -p cam-gerber --no-deps` sin avisos. **Riesgo que
  queda:** la imprecisión de `union_run` (`lib.rs:1086` y `:1090`) que L20 y L21 nombraron sigue sin tocar, no
  era parte de este hallazgo.
- **L23 (T9/S12: R2-001 de la revisión nativa — la frase del rustdoc sobre lo que cuesta un rechazo dejaba
  los largos impares a la inferencia, y ahora es una regla que se cuenta).** Hallazgo **informativo y no
  bloqueante** (lente `readability`, severidad WARNING, disposición informacional, `lib.rs:310` de
  `a24599b`): el rustdoc público de `Gerber::image_trees_by_side` decía «so a half costs a tree unless it
  is a single construct. A refused run of two constructs therefore adds no halving tree — its halves are
  two applies — and every longer refusal adds a tree per half that is not a single construct, which is both
  halves for an even length». El ejemplo es **incompleto**: para todo largo rechazado **≥ 5**, par o impar,
  `n / 2` y `n - n / 2` son los dos > 1, así que las dos mitades también cuestan árbol, y el lector queda
  invitado a inferir que un largo impar cuesta uno solo, que es falso para 5, 7 y 9. **El hallazgo se
  verificó contra el código antes de aceptarlo y es correcto.**
  **El código que decide cada caso** (`apply_run`; esta unidad no lo toca, así que las líneas son las de
  este árbol): un run vacío vuelve sin construir nada (`lib.rs:1197`); un run de **un** constructo toma el
  retorno temprano y sólo aplica (`lib.rs:1200-1201`), así que una mitad de un constructo **no cuesta
  árbol**; todo run de **dos o más** pasa por `union_run` (`lib.rs:1211`), que une desde las hojas con
  `union_all` (`lib.rs:1160`) y ese `union_all` suma uno al contador (`lib.rs:1000`); la negativa de la
  imagen sólo divide un run de dos o más —`if run.len() < 2 { return Err(error) }`, `lib.rs:1227`— y corta
  en `run.len() / 2` (`lib.rs:1233`), aplicando las dos mitades con `halving = true` (`lib.rs:1234-1235`).
  **La enumeración, run por run, con la línea que hace cada caso libre de árbol o no:**

  | `n` rechazado | mitades (`n / 2`, `n - n / 2`) | árboles del halving | qué lo decide                                                                       |
  | ------------- | ------------------------------ | ------------------- | ----------------------------------------------------------------------------------- |
  | 2             | 1 / 1                          | **0**               | las dos mitades entran por `lib.rs:1200-1201`: dos applies y ningún `union_run`     |
  | 3             | 1 / 2                          | **1**               | la de 1 no construye árbol; la de 2 entra por `lib.rs:1211` y suma en `lib.rs:1000` |
  | 4             | 2 / 2                          | **2**               | las dos ≥ 2: un árbol cada una                                                      |
  | 5             | 2 / 3                          | **2**               | impar, y las dos ≥ 2 igual                                                          |
  | 6             | 3 / 3                          | **2**               | las dos ≥ 2                                                                         |
  | 7             | 3 / 4                          | **2**               | impar, y las dos ≥ 2 igual                                                          |
  | 8             | 4 / 4                          | **2**               | las dos ≥ 2                                                                         |
  | 9             | 4 / 5                          | **2**               | impar, y las dos ≥ 2 igual                                                          |
  | 10            | 5 / 5                          | **2**               | las dos ≥ 2                                                                         |

  La regla que la tabla da, y que cubre todo `n ≥ 2` sin dejar caso a inferir: **0** para un run de 2,
  **1** para un run de 3 y **2** para todo run de **4 o más** —porque `n / 2 ≥ 2` y `n - n / 2 ≥ 2`
  exactamente cuando `n ≥ 4`—; **la paridad no es la línea**. Una mitad de ≥ 2 es a su vez un run que la
  imagen puede volver a rechazar y que se divide igual, que es lo que la traza de L21 muestra
  (64 → 32 → 16).
  **Lo que la frase dice ahora:** «The cut is `run.len() / 2`, so a refused run of `n` constructs halves
  into `n / 2` and `n - n / 2` constructs, and the refusal adds one tree per half that holds more than one:
  **no** halving tree for a run of 2 (halves of 1 and 1, two applies), **one** for a run of 3 (halves of 1
  and 2), and **two** for every run of 4 or more, where `n / 2` and `n - n / 2` are both at least 2.
  Counted, that is runs 4 through 10 at halves of 2/2, 2/3, 3/3, 3/4, 4/4, 4/5 and 5/5. Parity is not the
  line: 5, 7 and 9 add two trees as 4, 6 and 8 do, and 3 is odd and adds one. A half the image refuses in
  turn divides the same way, which is what leaves refusals at 32 and 16 under the refusal of 64 in the
  split below.» El resto del párrafo **no se movió**: la frase de qué hace y qué no hace un largo potencia
  de dos, y las cifras medidas (los tres sitios alineados 64/32/16 son **6** de los 16 árboles del halving a
  0,001–0,009 s; los cinco desalineados cargan los otros **10** y **39,2 s de los 55,9 s**). S12, T9, L21,
  L22 y las entradas anteriores no se tocaron, ni `odd/tasks/INDEX.md`; el cambio es **sólo el rustdoc**.
  **Checks:** `git diff --numstat src-tauri/crates/cam-gerber/src/lib.rs` da **16 líneas agregadas y 11
  quitadas**, y las 27 líneas cambiadas son `///` (cero líneas de código, de test o de pin; el resto del
  párrafo sólo se reajustó para no pasar de ~103 columnas); `cargo build -p cam-gerber` limpio y **sin**
  `missing_docs`; `cargo doc -p cam-gerber --no-deps` sin un solo aviso; `cargo test -p cam-gerber
  --release --test fallback_cost` da **7 passed; 0 failed; 5 ignored**. **Riesgo que queda:** la
  imprecisión de `union_run` (`lib.rs:1105` y `:1123`) que L20, L21 y L22 nombraron sigue sin tocar, no era
  parte de este hallazgo.
- **L24 (estado para la próxima sesión: lo entregado, los dos caminos cerrados, las tres decisiones que quedan y
  en qué estado está el arnés).**
  **Qué quedó entregado y revisado.** La reutilización de las regiones intermedias del árbol abandonado (S9/T6,
  commit `2935921`): el conteo de árboles de `kicad-4l-pours/silk-top` baja de **20 a 18** —y desde T9 se observa
  partido, **2 del lote / 16 del halving**—, los puntos sumados sobre todos los niveles bajan de **3 584 213** a
  **3 143 948**, el pico de geometría fusionada viva queda en **4 591 464 B (4,4 MiB)** —el mismo en los dos
  diseños— y los merges van de **67,057 s a 58,756 s** medidos con el mismo instrumento y `REUSE=0`/`REUSE=1`
  (L17). **No hay claim de tiempo:** seis corridas del mismo trabajo dieron 58,535 / 57,234 / 59,104 / 56,311 /
  56,711 / 55,931 s, así que el «antes» cae dentro del «después» (L21), y lo que se reporta son los conteos.
  **La imagen no se movió:** `substitute-altium/top` da el mismo `DefaultHasher` (`79e3bc6feeb0af10`, 634
  contornos, 20 472 puntos) y el mismo FNV-1a **3 761 889 715 045 267 821**, el mismo valor en el base `3e525af`
  que en este árbol, y `silk-top` da `polygons=1824, points=58333, area=3248.033685046205` contra el pineado
  `3248.033685046193`, dentro de `RELATIVE_EPSILON = 1e-9`. **El corpus:** `scripts/parity/run.sh` termina en
  `37 parsed, 5 skipped, 12 not parsed, of 54 artefacts` con «the corpus matches its goldens», **cero
  divergencias** y ningún golden modificado; y los **12** `refused` conservan su command index y su razón —el
  `diff` de las salidas medidas en el base `dbe95da` y en este árbol, sin la columna de segundos, es **vacío**
  (L21). **Los linajes nativos** sobre estos commits: `review-364f9eb560c76b98` (T6/S9, **aprobada**, con R3-001
  informativo y no bloqueante), `review-a7a5342af451914a` (T9/S12, **aprobada**, con R2-001),
  `review-f2a9f0c7a62376e0` (**aprobada**) y `review-3dc8c401f9676f0b` (**aprobada**, sin hallazgos); y el
  verificador independiente ya había aprobado el diff de S9 sin hallazgo bloqueante antes de todas ellas (L18).
  **Qué se midió y NO se entrega, y por qué: dos caminos cerrados.** (a) El **scratch de la clasificación**
  (S11/T8): `for_candidate_boundaries` alocaba un buffer por consulta y el experimento lo cambió por una marca
  por índice de operando, con el conteo cayendo de **15 872 a 2** buffers sobre un par de 512 segmentos y la
  imagen idéntica; el reloj se movió **0,7 %** (merges 57,362 → 56,933 s, applies 10,410 → 10,138 s) contra
  la dispersión que este mismo host registró para trabajo idéntico —69,190 / 72,802 / 160,195 s en L16—, así
  que **se revirtió** y los dos archivos volvieron a `b55e914` byte a byte (L19). El hallazgo durable, que no se
  revierte con el código: si retirar la asignación que se hacía una vez por consulta no mueve la aguja, el 83 %
  de un merge está en **las consultas mismas** —qué fronteras visita una pregunta—, no en montarlas; y los dos
  `RegionIndex::build` de `combine` son de **dos operandos distintos**, no un build repetido que compartir, así
  que ese mapa tampoco se reabre.
  (b) La **reutilización del halving** de `apply_run` (S12/T9): el reparto medido es **2 árboles del lote y 16
  del halving**, y el halving carga **39,2 s de los 55,9 s** de merges, el 70 %. `apply_run` corta en
  `run.len() / 2`, y esas dos mitades sólo caen sobre nodos del árbol cuando `n / 2` es potencia de dos: los
  tres sitios alineados (64, 32 y 16) son **6** de los 16 árboles y cuestan **0,001–0,009 s** cada uno, mientras
  los cinco desalineados (10122, 5061, 2530, 1265 y 632) son los otros **10** y cargan **39,78 s** de la traza,
  contra los 39,2 s que el lado del halving suma en merges. Reutilizar los seis ahorraría **~0,02 s de ~56 s**
  (0,04 %, por debajo del ruido); y **mover el corte** al límite del árbol re-empareja los operandos y cambia
  la imagen, que es exactamente el re-emparejamiento que S9 prohíbe, así que se rechazó en vez de cambiarse.
  Sigue en pie el aviso de L18: **no hay fixture sintética del halving**, sus dos observaciones son capas del
  corpus (`substitute-altium/top` 3/2 y `silk-top` 2/16).
  **La familia de reutilización está agotada.** De los dos caminos, uno no se puede mostrar que ayude y el otro
  cambia la imagen; cualquier reapertura tiene que traer una medición que supere la dispersión de este host, no
  un argumento.
  **Las tres decisiones que quedan, en este orden.** (1) **El techo de L11.** `silk-top` compone en ~66–67 s de
  punta a punta contra el techo de **60 s** del arnés: subirlo a 90 (o 105) y re-pinearlo retira el punto ciego
  —hoy esa capa no se mide nunca— al costo de **~34 s por corrida completa, para siempre**, y dejarlo en 60 la
  deja compuesta pero **sin golden**. La evidencia ya está completa: la reutilización no cierra la brecha,
  porque lo que queda son los diez árboles desalineados del halving y bajarlos cambia la imagen (L21), así que
  esto es una decisión del owner y no otra unidad de trabajo. (2) **La doc de `union_run`** (`lib.rs:1105` y
  `:1123`): repite la imprecisión que **R3-001** y **R2-001** ya corrigieron una y dos capas arriba —
  `image_trees` en `dbe95da` (L20) e `image_trees_by_side` en `a24599b` y `c0cf690` (L22 y L23)—; tres
  hallazgos de documentación cayeron sobre la misma idea y ésta es la **última copia**. (3) **`mask-bottom`**:
  `bottom_refusal_windows::the_four_healthy_layers_answer_the_same_at_both_tolerances` falla con **`(169, 2)`**
  contra el pin **`(163, 14)`**; es previo y ajeno a la reutilización —reproducido contra el `lib.rs` del base
  `3e525af` dos veces por medios distintos, una copia temporal fuera del repo y el verificador independiente—
  y la decisión es si se arregla el **sujeto del pin** o la **capa**. **Resuelto en `50909d9`: era el sujeto, y
  estaba viejo — ver S14.**
  **Cómo está el arnés.** RDD encendido. El proveedor de revisión nativa estuvo **no disponible** varias veces
  sobre un mismo candidato (`provider-unavailable`, sin linaje creado, `automatic_retry: false`); se retiró un
  `REVIEW-MAINTENANCE.lock` obsoleto con autorización del owner y **no era la causa**; el proveedor volvió solo
  más tarde y **todo lo commiteado después está revisado**.
  **Los commits de la sesión, en orden.** `2935921` la reutilización de las regiones intermedias en `lib.rs`
  (S9/T6, sólo producción); `b55e914` el instrumento de niveles (T5, L16), la medición de T6 (L17) y las tres
  sondas de la partición del rechazo (T7, L18); `f3e32d1` L19, el scratch de la clasificación medido y no
  entregado; `dbe95da` la doc de `image_trees` que R3-001 corrigió (L20); `fa1a4d5` el reparto del conteo por
  lado —`image_trees_by_side`— con su testigo (T9/S12, L21); `a24599b` la doc de `image_trees_by_side` que
  R2-001 corrigió (L22); `c0cf690` la misma doc contando por largo cuántos árboles suma un rechazo en vez de
  ejemplificar (L23).

- **L25 (el ítem 2 del handoff: la última copia de la imprecisión sobre lo que cuesta un rechazo, en
  `union_run`).**
  `lib.rs:1101` decía que el prefijo, los dos operandos rechazados y la cola «are each unioned among
  themselves», y `:1105` que eso «costs one tree per part». Las dos frases son falsas contra el código:
  `Refusal` lleva `first` y `second` como `nodes: vec![a]` y `vec![b]` —un nodo cada uno, del nivel que se
  negó— y `union_run` los empuja como `Operand` **sin pasar por `union_all`**, así que no cuestan árbol; y un
  `Level` vacío se saltea (`nodes.is_empty()`) y tampoco. El párrafo ahora dice lo que hace: el run rechazado
  cuesta el árbol en que se intentó (`union_all` incrementa `trees` antes de dividir) y la división suma un
  árbol por parte que todavía tenga más de un nodo —el prefijo entra como el nivel de arriba (`nodes: next`,
  `span * 2`), la cola como el resto del nivel que se negó— y nada por una parte que ya es un nodo suelto o
  está vacía. Commit `5158288`, comentarios sólo: `cargo fmt --check` y `cargo check -p cam-gerber
  --all-targets` verdes. Revisión nativa `review-8476acef54e70aa1` (lente `readability`): **aprobada y
  quemada**, sin hallazgos. Con esto el handoff queda con **dos** decisiones del owner: el techo de L11 y el
  sujeto de `mask-bottom`.
- **L26 (T10/S13: el techo sube a 90 s y `silk-top` deja de ser una cota).** `kicad-4l-pours/silk-top` queda
  pineado **`parsed`** con **1824 polígonos, 58333 puntos, 3248.0336850461917 mm² y `folded 6`**, medido en
  **74 s** por el medidor de paridad en release, exit 0. **El rojo, medido:** a los 60 s ese mismo comando sale
  **124** a los 60 s con stdout vacío — la capa no se medía; el golden guardaba una **cota**, no una medición, y
  un instrumento así no puede mentir sobre lo que no midió.
  **El diff de los goldens son exactamente diez líneas:** los **seis** encabezados `timeout_seconds` y las
  **cuatro** de la entrada de `silk-top`. Los cuatro `skipped` envejecidos y el área exportada de
  `kicad-large-pours/silk-top` quedaron **byte a byte idénticos** a propósito: son su propia unidad (L28).
  **Lo que cuesta, medido:** el target de paridad en debug, `cargo test -p cam-geom --test parity`, pasa de
  **~231 s a 699 s** (4 passed, exit 0), y desde acá **todo** `cargo test -p cam-geom` lo paga. El margen es
  **1,21×**, **16 s** sobre 90, y el arnés corre **cuatro medidores a la vez**: un host más lento cae pasado de
  90 y el golden vuelve a guardar una cota. Ese es el **residual**, no una pregunta cerrada.
  Revisión nativa `review-2c37812a8c699d85` (readability + reliability, `pi_host_relay`): **aprobada y
  quemada**, con un hallazgo informativo **R2-001** que se cerró en L28.
- **L27 (T11/S14: el sujeto del pin estaba viejo, la capa está sana).** El pin de
  `the_four_healthy_layers_answer_the_same_at_both_tolerances` fijaba `mask-bottom` en **163 / 14 /
  85.259667824** y hoy da **169 / 2 / 99.111177423_11**. Lo que cambió no es la capa: **`80768c5`** («devolver el
  trazo de arco al lector», tarea 114) es un cambio de **lector** —los flujos de comandos son idénticos, **324**
  comandos en `mask-bottom` y **42** en `outline` antes y después— que volvió consumibles los arcos, así que se
  barren **12 de los 14** skips de `mask-bottom` (todos `an arc`) y **los 8** de `outline`.
  **Bisect, no opinión:** en `d92418e` (el padre) el test pasa tal cual; en `80768c5` falla con el mismo mensaje
  que fallaba acá. **Re-derivado, el diferencial exacto:** `mask-bottom` 163/14/85.259667824 →
  **169/2/99.111177423_11**; `outline` 8/8/10.260685835 → **2/0/1_210.594_136_383_19**; `mask-top` y `silk-top`
  **intactos** — el arco movió dos de las cuatro capas y sólo dos. **Segunda testigo, no opinión:**
  `fixtures/corpus/kicad-2l-simple/parity.json` ya registra `mask-bottom` **169 / 99.1111774231097** y `outline`
  **2 / 1210.5941363831857** al mismo piso. `mask-bottom` sigue siendo una capa sana: sus **2** skips restantes
  son arcos de radio **0,025** bajo apertura **0,15**, donde el borde interno se plegaría sobre sí mismo, y se
  **cuentan y se reportan**.
  **La aserción no se borró ni se aflojó:** estado, contornos, skips y área exactos a las dos tolerancias. Se
  probó que las aserciones nuevas todavía pueden fallar —pin 169→168 y el área corrida en el último dígito— y se
  revirtió. `cargo test -p cam-geom --test bottom_refusal_windows`: **6 passed, 0 failed** (**23,96 s**); la
  suite de `cam-geom` completa, verde. El `assess` del rango da **medium** con `reviewDue: false`
  (`under_budget`): sin revisión nativa por decisión del gate.
- **L28 (T12/S15 y T13/S16: los goldens verdaderos y la prosa del instrumento).**
  **T12 — los `skipped` no eran lentos, eran viejos.** El techo destapó cuatro registros que ya rechazan muy por
  debajo de 60: `kicad-4l-pours/top` **4,8 s**, `kicad-4l-pours/silk-bottom` **25,9 s** (el caso de L10,
  `command 32670`), `substitute-eagle/bottom` **3,1 s** y `substitute-eagle/silk-bottom` **9,6 s**, todos con su
  `command` y su razón. Pasan a **`refused`** con los contadores intactos, y `kicad-large-pours/silk-top` toma el
  área que el medidor imprime, **8662.34850215361** contra el **8662.348502156841** pineado. **Cinco líneas en
  tres archivos.** `run.sh` plano: exit 0, «the corpus matches its goldens», **38 parsed / 0 skipped / 16 not
  parsed de 54**, y no queda un `skipped` en el corpus.
  **Dos correcciones al pedido del padre, que estaba mal:** el `numstat` no podía ser `1 1` por archivo —dos
  archivos llevan dos líneas y el total es **5/5**— y **no existe** un quinto rojo por el área, porque
  `compare.py` la compara con épsilon relativo **1e-9** y la diferencia es **3,7e-13** (2 681× adentro). Esa
  línea se apoya en lo que el medidor imprime, no en un rojo.
  **T13 — cierra R2-001.** Las tres cifras son tres caminos, y el orden **74 > 67 > 66** es el que esos caminos
  tienen que producir: **74 s** el medidor de paridad (`scripts/parity/measure/src/main.rs:72-125`: lee, parsea,
  compone por `image_folding`, suma áreas y tesela), **67,395 s** el instrumento de esta ficha, que para el reloj
  alrededor de `Gerber::image_trees_by_side` (`fallback_cost.rs:749-752`), y **66,262 s** la réplica, de los
  cuales **55,931 s** son merges. Se retira además «medido solo»: `collect.py` no guarda reloj por artefacto y
  corre hasta cuatro medidores a la vez, así que **cuántos slots estaban ocupados no está en el registro**. Prosa
  y comentarios solamente (`collect.py` sin una línea no-comentario agregada; `TIMEOUT_SECONDS` sigue 90).
  **La deuda que queda tiene número (T14, no se arregla acá).** (a) Un `run.sh` plano **arrastra** un pin
  `skipped` del golden sin medirlo (`collect.py:262`, `pinned_skips()` en `:404`) y la advertencia que imprime
  **no afecta el exit code**: el gate queda verde mientras el pin envejece, y la única salida es `--update`, que
  es también el comando que reescribe los goldens. (b) El contador **`(0 compared)` está muerto**:
  `compare_value()` (`compare.py:58`) no devuelve nada, así que nunca incrementa, y ese número se imprime al lado
  de «matches its goldens» como si fuera evidencia. Hoy el corpus no tiene ningún `skipped`, así que la ruta de
  supervivencia existe y nadie la usa.

  La ruta cruzada se cerró en su propio commit, y de la misma familia apareció un **tercer** defecto de
  documentación, registrado como **T15**: las anclas del `README` de paridad que apuntan a `collect.py`
  caen en las líneas equivocadas, así que quien las siga lee `artefacts_of`, una línea en blanco y un
  comentario.
- **L29 (T4/S7 y R3-001: el instrumento mide el rechazo en vez de caer en su propio invariante).** El defecto
  que encontró la última revisión de T4: `measure_the_union_tree_by_level` afirmaba `levels.live_bytes == 0`
  **antes** de leer `outcome`, así que la corrida documentada sobre `kicad-4l-pours/silk-bottom` paniqueaba en
  su propio invariante en lugar de imprimir la negativa que documenta.
  **El arreglo, un archivo** (`src-tauri/crates/cam-gerber/tests/union_tree_cost.rs`, **+170 / −82**): el
  cuerpo de cada peldaño pasa a ser la unidad callable más chica, `measure_levels`, que devuelve un
  `Rung { lines, composed }`; el `outcome` se lee primero, un `Err` empuja a las líneas devueltas la línea de
  negativa que ya existía —`"{constructs} constructs: refused: {error}"`— y devuelve `composed: None`; el
  `assert_eq!(levels.live_bytes, 0, ...)` ahora custodia sólo la rama compuesta, sin aflojarse. Las líneas se
  devuelven como valor porque un test de Rust no puede capturar `println!`. Tres párrafos de doc corregidos en
  la misma unidad: `Levels::live_bytes` (un peldaño rechazado legítimamente queda distinto de cero, porque la
  recuperación saca sus operandos ya construidos en el `Refusal`), `measure_levels` y
  `measure_the_union_tree_by_level`.
  **El rojo, verbatim.** `SIZES=4096 LAYERS=kicad-4l-pours/silk-bottom cargo test -p cam-gerber --release
  --test union_tree_cost measure_the_union_tree_by_level -- --ignored --nocapture` paniquea en
  `union_tree_cost.rs:917:7` con `assertion left == right failed: every node and operand the pass builds is
  dropped by the time it ends`, `left: 83104`, `right: 0`, exit 1, 22,58 s. 4.096 es el rango más chico de esa
  capa que alcanza la negativa; 2.048 compone.
  **El verde.** El mismo comando ahora sale 0 e imprime `4096 constructs: refused: command 32670: polarity could
  not be applied: edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed` —
  `command 32670` es exactamente la negativa que S8 documenta para esa capa. 22,93 s.
  **El artefacto test-first.** Test nuevo `the_level_instrument_prints_the_refusal_instead_of_panicking`,
  `#[ignore]` porque cuesta ~22 s en release (cualquier build sin optimizar son minutos), que asserta
  `composed.is_none()`, que la línea empiece con `4096 constructs: refused: command 32670: ` y que lleve la
  razón del kernel. Contra el orden viejo restaurado temporalmente: exit 101, el mismo panic.
  **Preservar.** Las invocaciones de camino exitoso se re-corrieron: `SIZES=1024` y `SIZES=2048` sobre
  `kicad-4l-pours/silk-bottom` dan las mismas cifras que antes (nodos, `cumulated_points` 114678 / 301048,
  `cumulated_bytes`, `polygons=273/661`, `points=8517/22162`, `contours=273/661`,
  `area=861.946309441037` / `1735.038684736219`, `peak_bytes`), y ningún formato de línea cambió. Los segundos
  difieren sólo por ruido del reloj.
  **Spot check del padre.** El test de regresión re-corrido por el padre: `1 passed; 0 failed; 4 filtered out`,
  exit 0, 23,16 s.
  **Estado.** La unidad está sin commitear al momento de escribir esta entrada, en `master`, y es sólo el
  archivo de test.
- **L30 (la revisión de R3-001 y la regresión que el arreglo destapó).** El candidato `c7b13f7` (**2 paths,
  286 líneas, tier `medium`**) se revisó **a pedido explícito del owner**, aunque el assess nativo lo daba
  `reviewDue: false` (`under_budget`). Lineaje **`review-9f8a4399591f0461`**, lentes `review-readability` y
  `review-reliability`, **dos corridas de modelo** sobre `opencode-go/deepseek-v4.1-flash` (**18,9 s** y
  **149,4 s**), **aprobada sin bloqueantes**, autoridad quemada con el `acknowledge-approved` del proveedor.
  Los dos hallazgos quedaron **no bloqueantes / informativos**.
  **R2-001 (readability, SUGGESTION, `union_tree_cost.rs:854-855`) — queda como deuda.** Claim verbatim: «The
  `Rung.composed` payload is an unnamed tuple `Option<(usize, usize, f64)>` whose semantics live only in the
  doc comment (polygons, points, area). Two of the three fields are both `usize`, so their order is silently
  swap-prone; only the silk-top full-rung assertions would catch a swap, leaving other layers and rungs
  unguarded. A small named struct or distinct newtype would make the change safer to maintain.» Lo que
  necesita la próxima sesión: un **struct nombrado o newtypes** en `Rung::composed`, con las aserciones de
  `SILK_TOP` **intactas**.
  **R3-001 (reliability, WARNING, `union_tree_cost.rs:878-881`) — arreglado en esta unidad.** Claim verbatim:
  «The batch line is now buffered into `lines` instead of being printed before `apply_run`; the outer test
  prints that buffer only after `measure_levels` returns. A long successful rung therefore emits no progress
  until the whole tree finishes, and if the new zero-live assertion at 903 panics, the batch line is never
  printed, so the failing construct/layer is no longer identified before the panic. This is an unrequested
  regression in the instrument's progress and failure output.» Era una regresión introducida por la propia
  unidad de **L29**.
  **El arreglo.** `measure_levels` recibe `emit: &mut dyn FnMut(&str)` y un helper `report` (`:852`) que
  formatea cada línea **una sola vez**, se la entrega al sink en el momento en que es cierta y la empuja al
  mismo `Vec` que devuelve `Rung::lines`: emisión y valor no pueden separarse. La línea de lote sale apenas
  termina `batch_of`, la de negativa apenas se lee la negativa, cada línea de nivel y el resumen a medida que
  se calculan. El test externo pasa `&mut |line: &str| println!("{line}")` y ya no imprime el buffer; el test
  de la negativa pasa `&mut |_| {}`. El assert de zero-live queda en la rama compuesta, sin tocar.
  **El rojo, dos formas.** (a) El pin nuevo, con `report` empujando pero **sin emitir**: `cargo test -p
  cam-gerber --test union_tree_cost the_level_instrument_emits_every_line_it_returns` → **exit 101**, panic
  «the sink has to receive the batch line first, before the tree's own lines: []». (b) La marca de tiempo por
  línea sobre el código de HEAD: **todas las líneas caen dentro de 9 ms** —la de lote incluida—, o sea el
  lote aparecía recién cuando el árbol ya había terminado sus **2,4 s**.
  **El verde.** El mismo pipeline sobre el código arreglado: lote en **+0,000** y los niveles entre **+2,434**
  y **+2,441** s. El pin `the_level_instrument_emits_every_line_it_returns` (`:1142`) es **libre de reloj**:
  usa un peldaño de **2 constructos** (el más chico que arma un árbol con merge; 0,02 s en release) y asserta
  que el sink recibe la línea de lote primero y que lo recibido es exactamente `Rung::lines`, en orden.
  **Preservar.** `SIZES=1024`, `SIZES=2048` y `SIZES=4096` sobre `kicad-4l-pours/silk-bottom` dan salida
  **idéntica** a la de HEAD salvo los relojes y el conteo **`4 → 5 filtered out`** (un test nuevo no
  ignorado): `cumulated_points` **114678 / 301048**, `peak_bytes` **327728 / 763848**, `area`
  **861.946309441037 / 1735.038684736219**, `polygons` **273 / 661**, y la negativa **byte a byte**
  (`command 32670`).
  **Un defecto de medición que vale para la próxima vez.** `awk '…systime()…'` sobre un pipe **no** marca por
  línea: gawk bufferea su propia entrada y devuelve **0** para todas (ni `stdbuf -oL` lo arregla, porque gawk
  saltea stdio). Lo que sí marca es un `while IFS= read -r line; do printf '%s %s\n' "$(date +%s.%3N)"
  "$line"; done`. Se gastó tiempo en eso; queda anotado para no repetirlo.
  **Estado.** El arreglo de R3-001 está **sin commitear** al momento de escribir esta entrada y es **sólo el
  archivo de test**.
- **L31 (la segunda revisión de R3-001: cuatro hallazgos, todos cerrados, y el pin que no custodiaba nada).**
  El candidato `507e6f6` (**2 paths, 218 líneas, tier `medium`**), lineaje **`review-eedd19cdfe35f9cb`**,
  lentes `review-readability` y `review-reliability`, **dos corridas** sobre
  `opencode-go/deepseek-v4.1-flash` (**251,3 s** y **212,8 s**), **aprobada sin bloqueantes**, autoridad
  quemada. Los **cuatro** hallazgos quedaron **informativos**, y los cuatro se cerraron en esta misma sesión.
  **R2-001 (readability, WARNING, `:1130`) — la doc prometía más de lo que la salida identifica.** Claim
  verbatim: «The new doc says a panicking rung leaves the construct and layer behind, but measure_levels
  receives no layer and the batch/level lines it emits contain only construct counts and level depths; the
  outer sink prints just the formatted line. A maintainer debugging a panic still cannot identify the layer
  from the emitted output, so the change overstates the restored failure context.»
  **El cierre: se hizo verdadera la afirmación en vez de borrarla.** El test externo imprime
  `{layer}: rung of {constructs} constructs` **antes** de que arranque el peldaño, así que un panic adentro
  del peldaño deja la capa ya identificada en pantalla. La capa **no** entra en el texto emitido a propósito,
  porque el pin asserta que lo que vio el sink es exactamente `Rung::lines`. Las **tres** doc que hacían la
  afirmación exagerada —`measure_levels`, el test externo y el pin— se reescribieron a lo que sí vale: el sink
  muestra cada línea cuando pasa y el llamador nombra la capa antes de arrancar. La línea de cabecera es un
  `println!` **separado del llamador**, no es entrada de ninguna medición: `measure_levels`, `Levels` y el
  código de lote y árbol quedan **iguales**, así que ninguna cifra se mueve.
  **R2-002 (readability, SUGGESTION, `:1099-1105`) y R3-001 (reliability, WARNING, `:1104`) — el test de la
  negativa no observaba la emisión.** Claim verbatim de R2-002: «The refusal test now passes a no-op emitter
  and only checks rung.lines, so it does not observe the new emission path for the refusal line. A future
  regression that buffers or drops the refusal emission would keep this test green, leaving the test name and
  the new emitter contract partly unverified.» Claim verbatim de R3-001: «The refusal test now passes a no-op
  sink, so it only checks Rung::lines and does not assert that the refusal line was emitted through the new
  sink. A regression in the Err branch that keeps the returned refusal line but stops calling report/emit
  would still pass, leaving failure-path emission unproved.»
  **El cierre, compartido.** El test de la negativa ya no tiene sink nulo: pasa un sink que graba y asserta
  que la línea de negativa **está entre** las recibidas, que es la **última** y que lo recibido es exactamente
  `Rung::lines`. Rojo observado con el sink nulo: **exit 101**, `the sink has to receive the refusal line
  itself, not only keep it in the value: []`. Verde: **exit 0**, `1 passed`, **23,02 s**.
  **R3-002 (reliability, SUGGESTION, `:1162-1168`) — el hallazgo que importaba.** Claim verbatim: «The new pin
  only compares the collected sink contents with Rung::lines after measure_levels returns. An implementation
  that buffers every line and emits the whole vector just before returning would satisfy both the first-line
  and equality assertions, so the test does not guard the original timing regression where the batch line
  appeared only after the tree finished.»
  **El pin viejo no distinguía nada, y se demostró.** Con un `measure_levels` **bufferizado a propósito**
  —todas las líneas juntadas y emitidas en un bloque justo antes de volver— las aserciones de contenido y
  orden **pasaban**. O sea el pin no custodiaba la regresión que decía custodiar. El único observable que
  separa «emite mientras corre» de «vacía al final» es el reloj: el pin toma el instante de las **dos
  primeras** líneas que ve el sink y exige que la brecha supere `BATCH_BEFORE_TREE_FLOOR` = **200 µs**, sobre
  un peldaño de **32 constructos** cuya construcción de árbol deja **10,9 ms** en release y **88 ms** sin
  optimizar, mientras la corrida bufferizada deja **164 ns**. Las **dos** direcciones quedaron demostradas:
  con el piso en cero el bufferizado **pasa** (eso _es_ el hallazgo); con el piso real **paniquea** (`the
  batch line has to reach the sink before the tree runs… 164ns … against a floor of 200µs`). Verde: **5**
  corridas en release y **3** en debug. **Consecuencia:** el pin ya no es libre de reloj, cuesta **~0,04 s**
  en release y **~0,3 s** sin optimizar en vez de **~0,02 s**.
  **El costo residual, anotado.** `BATCH_BEFORE_TREE_FLOOR` es una cota de reloj de **un solo lado**: un build
  **~54×** más rápido que el medido haría fallar el pin con la emisión intacta; la doc de la constante dice
  **subir el peldaño**, no borrar la aserción. Hosts más lentos sólo agrandan la brecha.
  **Preservar.** `SIZES=1024`, `SIZES=2048` y `SIZES=4096` sobre `kicad-4l-pours/silk-bottom`: figuras
  **idénticas** a la corrida anterior salvo los relojes y la **línea de cabecera nueva** — `cumulated_points`
  **114678 / 301048**, `peak_bytes` **327728 / 763848**, **273 / 661** polígonos, **8517 / 22162** puntos,
  área **861.946309441037 / 1735.038684736219**, y la negativa **byte a byte** (`command 32670`). El lote del
  4096 pasa de **1,247 s** a **1,264 s**, dentro del ruido.
  **Estado.** Sin commitear al momento de escribir esta entrada; **sólo el archivo de test**. Sigue abierta,
  de la revisión anterior, la deuda **R2-001 de L30** (el payload `composed` como tupla sin nombre).
- **L32 (la tercera revisión de R3-001: un solo hallazgo, cerrado en la misma sesión).** El candidato
  `8969af7` (**2 paths, 160 líneas, tier `medium`**), lineaje **`review-4f9800f5b447cfd4`**, lentes
  `review-readability` y `review-reliability`, **dos corridas** sobre `opencode-go/deepseek-v4.1-flash`
  (**184,4 s** y **126,3 s**), **aprobada**, autoridad quemada. Un solo hallazgo, **no bloqueante**.
  **R3-001 (reliability, WARNING, `:1230-1236`) — el pin pasa a depender del reloj.** Claim verbatim: «The
  new gap assertion makes this non-ignored test wall-clock dependent. The candidate's own note says a build
  about 54x faster than measured would fail it while emission is intact; such a future build or
  timer/scheduler change can fail the test even though the sink still receives each line as produced, so the
  test now carries a non-deterministic failure mode for a property it cannot prove exactly.»
  **El cierre.** El piso absoluto `BATCH_BEFORE_TREE_FLOOR` = **200 µs** pasa a ser una **fracción del tiempo
  del propio peldaño**: `BATCH_BEFORE_TREE_FRACTION` = **0,05**. Un build que acelere todas las etapas mueve
  la brecha y el peldaño juntos, y el bufferizado sigue fallando. Ratios medidos: implementación real
  **0,603–0,632** en release y **0,643–0,644** sin optimizar; implementación bufferizada **8,8e-6** en
  release y **1,7e-6** sin optimizar. El 0,05 queda **12× debajo** del ratio del emisor real y **~5.700× a
  ~29.000× arriba** del bufferizado. Las aserciones de contenido y orden quedaron intactas; el pin **sigue
  sin `#[ignore]`** porque el ratio es estable en los dos perfiles.
  **El rojo.** Con el `measure_levels` bufferizado reinstalado a propósito: **exit 101**, `the first two
  lines are Some(142ns) apart (8.8e-6 of the rung), against a bound of 804.882µs (0.05 of the rung's
  16.097633ms)`; sin optimizar, `Some(239ns) apart (1.7e-6 of the rung), against a bound of 6.865775ms`. Las
  aserciones de contenido y orden **pasaban** en el bufferizado: la del reloj es la única que separa los dos
  diseños.
  **El verde.** Implementación real restaurada: **5/5** corridas en release y **3/3** sin optimizar,
  `1 passed; 0 failed; 5 filtered out`. `cargo test -p cam-gerber --test union_tree_cost`:
  `2 passed; 0 failed; 4 ignored`. El pin de la negativa sigue verde (**22,71 s** y **23,02 s** en dos
  corridas).
  **El residual, otra vez anotado.** La cota sigue siendo una lectura de reloj de **un solo lado**, ahora
  relativa: romperla requiere que una parte grande del tiempo del peldaño se mueva a trabajo **posterior** a
  la última línea de nivel —no un build más rápido—, y con **12×** de margen eso pide un corrimiento de
  **~12×** que ninguna etapa medida muestra.
  **Estado.** Sin commitear al momento de escribir esta entrada; **sólo el archivo de test**. Sigue abierta,
  de la primera revisión, la deuda **R2-001 de L30** (el payload `composed` como tupla sin nombre).
- **L33 (cierran el tercer y cuarto ciclo: dos hallazgos, registrados y no arreglados).** El candidato
  `3d64dc7` (**2 paths, 99 líneas, tier `medium`**), lineaje **`review-56e064d34efda29d`**, lentes
  `review-readability` y `review-reliability`, **dos corridas** sobre `opencode-go/deepseek-v4.1-flash`
  (**128,3 s** y **98,7 s**), **aprobada**, autoridad quemada. Dos hallazgos, los dos **no bloqueantes**.
  **R2-001 (readability, SUGGESTION, `:1177`) — la cifra del doc sobreestima el margen.** Claim verbatim:
  «The new doc comment describes the 0.05 bound as "four orders of magnitude above the buffered one," but
  the cited buffered ratios only give a low-end margin of about 5,700x, which overstates the minimum safety
  margin in the explanation maintainers will use when tuning this pin.»
  **R3-001 (reliability, WARNING, `:1250`) — el piso relativo depende de intervalos que no son la brecha.**
  Claim verbatim: «The new relative bound divides by elapsed, which spans the whole measure_levels call
  including time before the first timestamp and after the second, so scheduler pauses or slow work outside
  the first-to-second interval inflate floor without increasing gap and can fail the test with emission
  intact. The baseline absolute floor did not depend on those intervals.»
  **Cómo se cierra esta serie.** El instrumento quedó revisado **cuatro veces** (L29–L33), las **cuatro**
  aprobadas, con **once** hallazgos no bloqueantes en total y **ninguno** admitido como corrección. Los dos
  de esta entrada quedan **registrados, no arreglados**, por decisión de continuidad: arreglar cualquiera de
  los dos abre un **quinto** ciclo sobre el mismo archivo de test, y la propiedad que importa —que el pin
  falle con una implementación bufferizada— está demostrada con su mensaje de panic.
  **Qué necesita la próxima sesión.** (a) **R2-001**: corregir «four orders of magnitude» a la cifra real
  (~**5.700×**–**29.000×** según el perfil). (b) **R3-001**: si se quiere un piso robusto a pausas del
  scheduler, relacionar la brecha con el intervalo del árbol en vez del total de `measure_levels`, y volver
  a demostrar con el bufferizado que sigue fallando. (c) Sigue abierta, de **L30**, la deuda **R2-001** del
  payload `Rung.composed` como tupla sin nombre.
  **Estado.** Sin commitear al momento de escribir esta entrada; L33 va en el mismo commit, **sólo
  documentación**.
- **L34 (S17: el residual de L11 se cierra por artefacto, no por un techo global más alto).** L26 dejó **una
  sola mitad abierta** de la decisión de L11 y la nombró con esas palabras: «un host más lento cae pasado de
  90 y el golden vuelve a guardar una cota. Ese es el **residual**, no una pregunta cerrada». La evidencia que
  lo establece, verificada: los **90 s** del arnés son **1,21×** los **74 s** medidos para
  `kicad-4l-pours/silk-top` —**16 s** de margen— y el arnés corre **cuatro medidores a la vez**, así que un
  host más lento o más cargado devuelve esa capa de `parsed` a cota sin que nadie toque el código. **La
  decisión del owner, verbatim:** **«Techo por artefacto»** — «Que cada artefacto lleve su propio timeout en
  el golden, derivado de su medición: silk-top deja de compartir presupuesto con capas de 3 s.» Lo que queda
  decidido se escribe en **S17**; esta entrada registra la decisión, no la implementa. **Por qué es un riesgo
  y no una unidad más.** El cambio toca el **formato del golden**, que es un **contrato ya consumido** por
  `crates/cam-geom/tests/parity.rs`, `scripts/parity/compare.py` y `scripts/parity/compare-flatcam.py`, y
  migrarlo reescribe los **seis** `fixtures/corpus/*/parity.json` (**54** entradas de artefacto): se clasifica
  como **Risk: item 3**, y por eso lleva filas propias en la tabla —**T16–T18**— en vez de colgarse de una
  tarea ya cerrada. **El diseño, decidido por el padre.** (a) Campo **por entrada de artefacto**, derivado en
  la corrida que escribe el golden como `max(30, ceil(segundos medidos × 1,5))`; (b) el `timeout_seconds` del
  **encabezado** sobrevive como **default obligatorio** y positivo para una entrada sin valor propio; (c)
  `compare.py` **lo ignora**, porque es un presupuesto y no una medición y compararlo fallaría en cada
  re-medición; (d) `parity.rs` **lo exige** en cada entrada y como entero positivo. **Dos derivas documentales
  que el mapa encontró, y que se pliegan a T18.** `scripts/parity/README.md:190-196` sigue afirmando «36 are
  `parsed`, 11 are `refused` y los otros 7 **`skipped`**» mientras L28 registra el corpus en **38 parsed / 0
  skipped / 16 not parsed** de 54; y el roadmap conserva el **tope único de 30 s** —`odd/roadmap/index.md:28`
  («22 exceed the harness' 30 s bound») y el aplazamiento del tope por artefacto en
  `odd/roadmap/waves.md:143-150`—, que S17 vuelve falso en el mejor sentido: el tope por artefacto deja de
  estar detrás de E6.x. Las dos son prosa, van en T18 junto con el campo nuevo y **no se tocaron acá**.
- **L35 (S17/T16-T18: entregado y verificado, y aun así inválido — el presupuesto derivado quedó más
  ajustado que el techo compartido que reemplazó).** **Lo entregado y lo verificado.** Tres commits locales
  en `master`, sin pushear: `2bf4cca` (S17, T16-T18, L34), `aff399f` (techo por artefacto + migración de los
  54 goldens), `1800a13` (presupuesto de re-pin + check `scripts/tests/parity-timeouts.sh`). Verificación
  independiente completa, con (a)-(e) de S17 en PASS: presupuesto aplicado por artefacto (silk-top cortado
  en 117, silk-bottom en 51, sus pares intactos); fórmula `max(30, ceil(seconds × 1,5))` exacta en todos los
  puntos probados y en las 52 entradas medidas; encabezado obligatorio, positivo y como default;
  `compare.py` ignora el campo por entrada y compara el encabezado exacto; `parity.rs` exige entero positivo
  por entrada. Migración **sólo de campo**: quitando las 54 líneas nuevas, los seis goldens quedan **byte a
  byte idénticos** a `HEAD~2`. `cargo test -p cam-geom --test parity --release`: 4 passed, 0 failed,
  218,92 s, incluido el test lento. `scripts/tests/parity-timeouts.sh`: 16 passed, 0 failed.
  **El defecto que la invalida.** En el host de verificación `kicad-4l-pours/silk-bottom` mide **66,7 s** y
  rechaza; la migración la pineó en **51** (derivado en el host que corrió la migración, donde tardó ~34 s).
  `compare.py` la ve como `timeout` contra el golden `refused`. El collector **anterior** (encabezado único
  de 90) la reproduce bien y sólo corta `silk-top`. Conclusión: **el presupuesto derivado a 1,5× quedó más
  ajustado que el techo compartido que reemplazó**, así que convierte una medición en cota en un host más
  lento — el modo de falla que S17(b) decía evitar. En la misma corrida re-pinearían 32/41/45 las tres capas
  que cruzaron el piso.
  **La corrección identificada, no aplicada.** El valor que se escribe no puede quedar por debajo del default
  del encabezado: `max(header_budget(board), derived_budget(seconds))`. Con eso silk-bottom queda en 90 y
  vuelve a `refused`, silk-top conserva 117, y ninguna capa rápida pierde nada. Requiere enmendar S17 (la
  propiedad (b) tiene que decir «nunca por debajo del encabezado»), cambiar la escritura, y **re-correr la
  migración del corpus** (~200 s).
  **El estado de la autoridad, para que nadie lo confunda con aprobado.** Dos lineajes abiertos y **ninguno
  aprobado**: `review-19c50f3ab66391cc` quedó en `correction_required` y su validador dirigido fue rechazado
  dos veces por el controlador con
  `capture-binding-rejected — collectBinding is missing or stale for current STATUS`; la causa observada es
  que la corrección se aplicó con `git commit --amend` sobre una review `committed-only`, así que el
  `correction_target_identity` registrado (`c53dc1a2…`) ya no coincide con el `target_identity` vigente
  (`43ded626…`) aunque el árbol sea el mismo (`e3d7bbe…`).
  `review-90a0338cf1b3510c` (lineaje nuevo del candidato corregido) quedó en `reviewing`, esperando la
  captura de sus dos revisoras, que **no se corrió a propósito**: no se gastan revisoras en un candidato que
  ya se sabe defectuoso. **Lección:** una corrección de una review `committed-only` se hace con un commit
  nuevo, nunca con `--amend`.
  **El refuter y su hallazgo falso.** Sobre `1800a13`, el refuter del proveedor emitió un BLOCKER
  (`scripts/tests/parity-timeouts.sh:116-119`) afirmando que `header_budget()` aplica el piso de 30 al
  encabezado y que por eso el test no puede pasar. La premisa es falsa —`collect.py:473-486` devuelve
  `math.ceil(header)` sin piso; el piso vive en `derived_budget()`— y el test pasaba 16/16 tres veces. La
  corrección aplicada (7 líneas de diff sobre un plan de 8) hizo explícita la distinción encabezado/piso y la
  ancló con una aserción que sí falla si alguien pisa el encabezado, lo que era la ambigüedad de la que nació
  el falso hallazgo.
  **Lo que necesita la próxima sesión.** (1) Aplicar el piso contra el encabezado y enmendar S17(b). (2)
  Re-correr la migración del corpus y volver a verificar `silk-bottom` como `refused`. (3) S17(d) no tiene
  check propio: existe un probe propuesto para `compare.py` (encabezado comparado, campo por entrada
  ignorado) que no se commiteó. (4) Resolver los dos lineajes con un mantenedor o con autorización explícita
  de abandono. (5) Siguen abiertas las deudas anteriores: R2-001 de L30 (`Rung::composed` como tupla),
  R2-001/R3-001 de L33, y el BLOCKER del refuter queda refutado pero sin cierre formal del proveedor.
  **Estado del árbol.** `master` limpio, tres commits locales sin pushear, nada de este bloque entregado al
  remoto.
- **L36 (S17(b)/T19-T20: el piso contra el encabezado cierra la invalidez de L35, y la review es transacción
  nueva).** El owner retomó por **L35**: un presupuesto por artefacto **nunca puede quedar por debajo del
  default que reemplaza**, sólo por encima, porque el default es el piso que el corpus ya toleraba. S17(b)
  ahora escribe `max(default del encabezado, 30, ceil(medido × 1,5))`. La razón es la medición del host de
  verificación: `kicad-4l-pours/silk-bottom` tarda **66,7 s** contra el pin de **51** que dejó la migración
  desde un host donde tardaba ~34 s, así que el derivado quedó **más ajustado** que el techo compartido que
  reemplazó y convirtió una medición en cota en un host más lento. La corrección queda en **T19** (aplicar el
  piso al valor escrito, pinearlo en `scripts/tests/parity-timeouts.sh` con un derivado por debajo del
  encabezado, re-correr la migración y verificar `silk-bottom` en `refused` con `silk-top` intacta) y el hueco
  de cobertura de S17(d) en **T20**. Los dos lineajes siguen **abiertos y sin aprobar** —
  `review-19c50f3ab66391cc` en `correction_required`, `review-90a0338cf1b3510c` en `reviewing`—, así que la
  review de esta corrección es una **transacción nueva**, no la continuación de aquéllas.
- **L37 (el lote pendiente: cuatro unidades en paralelo, y dos ítems del handoff que eran premisas falsas).**
  El owner dio vía libre a la lista pendiente y corrió como **cuatro unidades en paralelo**.
  **`union_run` no se toca.** El ítem 2 de L25 ya lo había cerrado `5158288`: `lib.rs:1100-1113` lleva el
  texto acordado y `grep` no encuentra ninguna variante de «costs more than one tree», «no tree at a power of
  two» ni «both halves for an even length». El **0/1/2** que pedía la nota **no es la regla de
  `union_run`**: es el halving de `apply_run` por `run.len()/2`, ya documentado en `lib.rs:308-312` bajo
  `Gerber::image_trees_by_side`, y la división de `union_run` continúa niveles en vez de partir por la mitad —
  enumerado `n = 1..12` da 0, 0, 1, 2, 2, … Insertarlo ahí habría afirmado algo que el código no hace.
  **`mask-bottom`: sujeto viejo, capa sana, y ya resuelto.** Tres patas: el bisect (`163` pasa en `d92418e`,
  falla en `80768c5`, cuyo único cambio es que el lector consume arcos), la regla (`lib.rs:1915-1919` rechaza
  `arc.radius() <= diameter/2`, y `mask-bottom.gbr` tiene 14 arcos de los cuales exactamente 2 llevan
  `I25000J0` → `R = 0.025`), y dos instrumentos que coinciden en 169 (`image_reporting` en el test y
  `image_folding` vía `parity.rs`, tras una regeneración completa de los goldens). El golden no tiene campo
  para constructos salteados, así que el segundo testigo cubre 169 y el área pero **no** el 2.
  **T15 cerrado.** De las tres anclas, dos seguían vivas y apuntaban a una línea en blanco y a un comentario;
  ahora nombran `worker_count()` y el ejecutor que dimensiona. La tercera (`collect.py:141-151`) ya la había
  borrado `aff399f` al reescribir esa frase alrededor del presupuesto por artefacto, así que no se
  reintrodujo un número frágil.
  **Los tres residuos del instrumento cerrados** en `5f410a9`: `Rung::composed` pasa a
  `Composed { polygons, points, area }` (un intercambio ahora es error de compilación, las aserciones de
  `SILK_TOP` intactas); el pin de emisión divide por el intervalo entre la línea de lote y la última en vez
  del total de la llamada, con la constante en 0,6 y los márgenes medidos (emisión intacta 0,999; bufferizada
  0,18-0,29); y la doc dejó de decir «cuatro órdenes de magnitud».
  **T14 sigue abierto** y su diagnóstico quedó asentado: el pin `skipped` nunca hace fallar el gate
  (`collect.py:614` devuelve 0 incondicional) y el contador `(0 compared)` está muerto (`compare_value`
  devuelve `None`). La trampa está **dormida** hoy: 54 entradas, 38 `parsed` / 16 `refused`, 0 `skipped` y 0
  `timeout`.
- **L38 (T3/S6: la premisa del techo estaba vencida, y el techo se aprieta en vez de subir).** S6 se juzgó
  sobre un hecho que ya no existe, y lo refutan tres piezas: el 40,38 s era `32,30 × 1,25` y no está en el
  código; el vigente es **17,30 s** (`MEASURED_BOARD_SECONDS = 13,84`), re-derivado por `6735032` al cierre de
  la 114 por `d4be18f` (el índice de un solo `combine`, S4) más el cobre recuperado de la 114, **no** por el
  fallback; y el tablero mide hoy **7,89 / 7,61 / 7,36 s** en tres corridas release del test de carpeta, así
  que el 48–49 s que S6 citaba ya no se reproduce. Desglose por capa de la primera corrida: `bottom` 2,39,
  `top` 2,06, `silk-bottom` 1,68, `mask-bottom` 0,86, `silk-top` 0,53, `mask-top` 0,37, `outline` 0,01,
  `drill` 0,00.
  El techo se re-pinea a **9,51 s** = **7,61 × 1,25**, con el factor de la 119 S5 **intacto**, y **aprieta**
  —1,8× por debajo de los 17,30 s— en vez de subir, porque 2,2× la medición no protege nada y el principio de
  S6 es justamente lo que autoriza apretar. El hueco de cobertura queda escrito en la propia S6: la aserción
  vive bajo `#[cfg(not(debug_assertions))]`, así que `just check` y el job `gate` de CI —que corren en
  debug— no afirman nada sobre el techo, y nada corre ese test automáticamente: `just perf` y el job `perf`
  miden `cam-geom/tests/board_compose_time.rs`, no éste. **T3 queda a la espera del verificador
  independiente**, que corre el padre: la medición de los 18 llegó por L26-L28 (T10-T13) y el techo de la
  placa se cierra en esta unidad.
- **L39 (T3/S6: el verificador independiente da seis de seis PASS, con tres avisos cerrados aquí).** El
  verificador de T3 pasó las seis comprobaciones y dejó tres avisos: el ancla numérica de S6 en
  `cam-import/tests/folder.rs` caía en una línea en blanco, y **las dos miradas** —review y verificador— la
  encontraron por separado, heredada del baseline en vez de re-derivada; el guard es el
  `#[cfg(not(debug_assertions))]` que envuelve la aserción en `cam-import/tests/folder.rs`, y se corrigió
  en S6. La evidencia de carga que sostiene el 1,25 quedó escrita en la doc de `ALLOWED_BOARD_FACTOR`:
  quieto 7,28 / 7,49 / 7,32 s, carga media 8,96 s —5,8 % de margen— y carga alta 16,14 s, que
  **falla por 70 % sin regresión**; el factor es una cota de host callado y quien automatice el test
  tiene que aflojar factor o pin antes. El verificador vio además que el hermano `board_compose_time`
  mantiene techos de 5,75 / 6,11 s sobre 2,27 / 2,37 s de compose (2,5×, el mismo defecto de tragarse un
  doble): pre-existente, fuera de esta unidad y abierto como **T21**.
- **L40 (el pedido del owner: verificar la sincronización ODD/Engram — y no lo estaban).** Dieciséis filas de
  la tabla `## Tasks` seguían con `—` en la columna `Commit`, el `INDEX` de la 122 decía `open` / `—` y la
  cláusula `Estado:` del encabezado ya era falsa: decía que el techo por artefacto (S17) estaba «entregado
  pero inválido: reabrirlo» cuando `3ac4e63` ya lo había cerrado. **Lo corregido acá**, con cada hash
  verificado con `git log --oneline` antes de escribirlo: T14 `c68d515` + `5f4803b`, T15 `5f410a9`, T16
  `aff399f`, T17 `aff399f`, T18 `aff399f`, T19 `1800a13` + `3ac4e63`, T20 `3ac4e63`, T21 `7c5f9fb` y T3
  `960a35f` + `986b2b2`, más el veredicto de **seis de seis PASS** del verificador de T3 en su propia fila
  —sin commit, porque no escribió nada—, la cláusula `Estado:` reescrita a lo que el árbol sostiene y el
  `INDEX` de la 122 con `7c5f9fb`. **Lo que quedó sin hash y por qué:** T5, T6, T7 y T9 quedaron atribuidos
  por el log —`b55e914` y `fa1a4d5`, ningún commit lo declara en su `Spec:`—; T1, T2 y T8 siguen con `—`, los
  dos primeros porque ningún commit de esta sesión se declara suyo —un hash adivinado es peor que un blanco—
  y T8 porque su experimento se revirtió byte a byte y no hay nada que apuntar. El espejo de Engram es el paso
  siguiente, fuera de este documento.
- **L41 (T14: la deuda ya estaba cerrada y el documento la seguía declarando abierta).** `c68d515`
  («fix(parity): fail the gate on an entry nobody measured») y `5f4803b` ya cerraron los dos defectos que
  L28 dejó anotados, y L39 los seguía llamando abiertos. Verificado sobre HEAD (`a984a7a`) por el padre y
  por el writer ejecutando y no leyendo: `compare_value()` (`compare.py:97`) devuelve `bool` y el contador
  incrementa detrás; `collect.py` estampa `measured: false` en la entrada que la corrida arrastró y
  `compare.py` la convierte en divergencia en vez de comparación (`fresh[role].get("measured") is False`),
  con el comentario que nombra la trampa: «a comparison would find `skipped` == `skipped` and report a
  match where nothing was measured». Un pin `skipped` arrastrado hace fallar el gate con **exit 1** y nombra
  las dos salidas: «…: the golden pins `skipped` and the check carried it through without measuring, so
  nothing about it was checked; re-pin it with `scripts/parity/run.sh --update` or measure it with
  `collect.py --measure-skipped`». El fixture que lo cubre ya está en el árbol:
  `scripts/tests/parity-carried-entries.sh`, **17 verdes** re-corridos por el padre, con `(12 compared)` en
  la corrida limpia, el exit 1 del pin arrastrado y `(11 compared)` cuando la entrada arrastrada se excluye.
  **Por qué parecía vivo:** la trampa está dormida —54 entradas, 38 `parsed` / 16 `refused`, **0 `skipped`
  y 0 `timeout`**, contado por el padre sobre `fixtures/corpus/*/parity.json`—, así que ninguna corrida real
  recorre la ruta. **Deuda de autorización, corregida:** `## Surfaces` de esta ficha omitía todos los paths
  que T14 tocó; se agregaron `scripts/parity/collect.py`, `compare.py`, `run.sh`, `README.md` y
  `scripts/tests/parity-carried-entries.sh`. **Hueco residual, registrado y no tocado:** `collect.py
  --measure-skipped` escribe `status: skipped` sin el marcador `measured: false`, de modo que un
  `measured.json` armado a mano y pasado a `compare.py` compararía `skipped` == `skipped` y lo contaría;
  `run.sh` sólo pasa `--measure-skipped` en la rama `--update`, que escribe goldens y sale antes de
  `compare.py`, así que ninguna invocación documentada lo alcanza — no tiene llamador y no se le agrega
  código. T14 no se reabre: queda **cerrado por `c68d515` + `5f4803b`**, que es lo que la fila de tareas ya
  decía.

- **L42 (S2 ya está entregada en el árbol, y la ficha lo seguía negando).** `wip/122-fallback` no existe en
  este clon —ni rama local, ni remota, ni objeto: `c669d37` no resuelve—, así que L9 prometía un respaldo
  ausente. El fallback por constructo no está en HEAD: la cadena es `flush_pending_unions` (`lib.rs:1274`) →
  `apply_run:1197` → `union_run:1134` → `union_all:999` con descenso al rechazar, y el propio código lo
  documenta en `lib.rs:1119` y `:1192` («the one-construct-at-a-time path it replaces was a loop»). El
  invariante es un **conteo** y no un tiempo: `APPLIES = 2` (`fallback_cost.rs:311`). **Medido por el padre**
  en release sobre HEAD: `cargo test -p cam-gerber --release --test fallback_cost` da **7 verdes, 0 rojos, 5
  ignorados**, con `recovering_from_a_refused_union_applies_a_few_runs_and_not_every_construct` y
  `the_tree_count_is_unions_and_not_constructs` entre los verdes, y los dos guards del lote oscuro
  (`a_batched_dark_union_that_cannot_be_merged_is_divided_where_it_refuses`,
  `a_refusal_in_a_dark_batch_names_the_command_it_came_from`) también verdes. El par de 170 nm ya no dispara
  el fallback: compone desde `b8579a6`. **Tercer check que no podía fallar, corregido acá:**
  `the_pair_of_strokes_at_a_shared_cap_composes_at_the_floor` (`cam-geom/tests/near_miss_cap_pair.rs`)
  declaraba «a 2.026 nm sliver against the 2.000 nm edge band; the band at 3 composes it but costs
  `kicad-2l-simple/{top,bottom}`» y **pasaba con la banda vigente en `2.0`**, así que el `#[ignore]` no
  guardaba nada; se levanta y el test entra a la suite. Lo que queda de S2 es el régimen degenerado —cuando
  _todo_ merge rechaza, `union_run` baja a nodos sueltos y vuelve a ser cuadrático—, que ya está fijado por
  los tests de conteo de arriba y no es una ruta que la geometría del corpus ejerza.

- **L43 (S6: el hueco de cobertura del techo se cierra, y se mide antes de elegir cómo).** El hueco,
  confirmado en el perfil por defecto: `cargo test -p cam-import --test folder
  a_corpus_board_imports_through_the_folder_import_at_the_floor -- --nocapture` en debug imprime las ocho
  capas y **ninguna** línea `board: … against a … ceiling` —el bloque que la imprime está bajo
  `#[cfg(not(debug_assertions))]`, `cam-import/tests/folder.rs:761`, con las constantes en `:686` y
  `:720`— y termina verde. Medición de las tres formas antes de decidir: en debug el tablero mide **54,07
  / 53,72 / 53,73 s** de tiempo de capas (tres corridas consecutivas) y en release **7,05 s** en la misma
  máquina y el mismo árbol; el factor debug/release por capa es **7,36** (`top` 2,07 → 15,24) y **7,60**
  (`bottom` 2,07 → 15,74), así que el reloj de debug sigue al producto y no al compilador, pero un techo de
  segundos automático es la misma cota de host callado que el release ya documenta —**16,14 s** con carga,
  sin cambio de código— y el propio archivo dice que automatizarlo exige aflojar factor o pin, que esta
  unidad prohíbe. La forma «fixture más chico» no sobrevive: el techo es de **esta** placa. Se entrega
  entonces lo que cada perfil puede sostener sin un reloj y sin un host:
  **(a) el conteo, en el perfil por defecto.** `folder.rs:822`,
  `the_copper_layers_apply_a_handful_of_runs_and_not_one_per_construct`, pinea **1** aplicación por capa de
  cobre (`top` y `bottom`, medidas: 1 cada una) más sus **35 / 64** contornos, componiendo con
  `image_applying` al piso de la app. Es la forma de placa del `APPLIES = 2` de la 122: el fallback que esta
  tarea removió aplicaba 2 214 veces donde hacían falta tres (L2), y un conteo que sigue al lote no tiene
  host. **Costo medido, dicho como se midió:** el guard nuevo solo cuesta **30,8 s** y **33,0 s** en dos
  corridas de debug (es una composición por capa) y en release compone en paralelo con el test del tablero;
  la suite `folder` completa —15 tests— mide **53,70 s** y **81,75 s** en dos corridas de debug (el tablero
  solo, 54,08 s: el guard cae dentro de la ventana de un `cargo test` con hilos, o la excede cuando compiten
  los dos) y **6,99 s** / **7,30 s** en release; no agrega minutos. Rojo demostrado bajando el pin a 2: `top composes in 1 applies, and it costs 2: one
  apply per construct is the one-at-a-time fallback task 122 S2 removed…` en el perfil por defecto;
  restaurado a 1, verde.
  **(b) el reloj, en un gate con nombre.** `scripts/perf-board-compose.sh` corre ahora también
  `cargo test -p cam-import --release --test folder a_corpus_board_imports_through_the_folder_import_at_the_floor`
  y falla si falta la línea `board: … against a … ceiling`; `just perf` lo corre y el job `perf` de
  `.github/workflows/ci.yml` ya ejecuta ese script (`run: bash scripts/perf-board-compose.sh`), que imprime
  su host. Corrida: `top` 2,26 s / `bottom` 2,37 s contra 2,78 / 2,88 s y el tablero **8,02 s** contra 9,51 s,
  todo verde, en **31 s** de pared con el build caliente. Ninguna aserción existente se tocó: los pines
  release (7,61 × 1,25) y los de `board_compose_time` (2,22 / 2,30 × 1,25) siguen idénticos.

- **L44 (corrige el registro de L43: qué sostiene cada mitad del techo y qué no).** L43 decía que el
  reloj «corre ahora en el gate con nombre `perf`» sin decir que ese job es **sólo a pedido**, y no
  nombraba la clase de regresión que el conteo no puede ver. Lo que vale, con las cifras:
  **(a) el conteo** (`folder.rs:822`, ahora
  `each_copper_layer_applies_exactly_once_and_not_one_per_construct`) pinea **exactamente 1** aplicación
  por capa de cobre —`top` y `bottom`, 1 cada una— con **35 / 64** contornos, y corre en el perfil por
  defecto, así que `gate` lo ejecuta en cada push. **Lo que no ve:** la clase de regresión de
  near-miss-index, cuya firma medida es `top` **18,0 s** / `bottom` **23,2 s** en release con la
  geometría sin cambios (119 L7). Ese cambio **no agrega aplicaciones**, así que el conteo sigue en 1 y
  pasa: el reloj es la única mitad que lo vería.
  **(b) el reloj** corre en `scripts/perf-board-compose.sh`, pero el job `perf` de CI sólo se dispara a
  mano: `.github/workflows/ci.yml:182` es, verbatim,
  `if: github.event_name == 'workflow_dispatch'`. Por eso un push o un PR normal **atrapa** un retorno al
  fallback que aplica un constructo por vez (el conteo deja de ser 1) y **no atrapa** una suba de reloj
  de 18,0/23,2 s sin cambio de conteo; ésa queda para una corrida despachada de `perf` en un host
  callado. La política de CI no se toca: se documenta.
  **R2-001 (nombre que prometía de menos):** el test se llamaba
  `the_copper_layers_apply_a_handful_of_runs_and_not_one_per_construct` pero afirmaba **exactamente
  uno**; renombrado a `each_copper_layer_applies_exactly_once_and_not_one_per_construct` y su doc
  comment dice «exactly one apply». **Ninguna aserción cambió:** siguen 1 aplicación y 35 / 64
  contornos, `MEASURED_BOARD_SECONDS = 7,61`, el factor 1,25 y el gate `#[cfg(not(debug_assertions))]`
  intactos.
  **El gate ahora se prueba fail-closed:** `scripts/tests/perf-board-gate-failclosed.sh` corre el
  `scripts/perf-board-compose.sh` real con `cargo` e instrumentos stub, y exige que falle cuando falta
  la línea de techo del tablero (corrida debug), cuando el filtro no matchea ningún test (test
  renombrado), cuando el instrumento por capa no imprime medición, o cuando `cargo` falla. Un gate
  cuyo único lazo con una medición es una línea impresa no puede pasar midiendo nada.
- **L45 (T8/S11: la propiedad entra medida como conteo, y se dice qué mitad no se entrega).** **Lo medido
  en el árbol de partida.** `RegionIndex::for_candidate_boundaries` (`boolean.rs:2111` en `f36c8f6`) alocaba
  `vec![false; self.boundaries.len()]` **por consulta**, y `enclosed_by` —que corre cuatro veces por sonda y
  hasta cinco sondas por pieza— la llama una vez por consulta. Con el contador puesto en el sitio viejo, dos
  uniones: un par de **8 segmentos** (2 fronteras cada operando) gastó **128 buffers en 128 consultas** y un
  par de **512** (128 fronteras cada uno) **8 192 en 8 192**. El conteo sigue **a las consultas**; lo que sigue
  a las fronteras es el **tamaño** del buffer, no su número.
  **RED.** `cargo test -p cam-geom --lib query_scratch -- --nocapture` imprimió «8 segments: 128 buffers over
  128 queries; 512 segments: 8192 buffers over 8192 queries» y falló con «a pair of 8 segments allocates them
  once per operand index — twice — and it allocated 128 buffers» (`left: 128`, `right: 2`).
  **GREEN.** El mismo comando, `1 passed`, con «8 segments: 2 buffers over 128 queries; 512 segments: 2 buffers
  over 8192 queries». `cargo test -p cam-geom` completo en verde, incluidos `parity` (**4 passed**, los goldens
  del corpus sin mover) y `region_offset` (**18 passed**).
  **El cambio.** Un `BoundaryStamp { marks: Vec<u32>, generation: u32 }` por índice de operando, creado por
  `combine_measured` y enhebrado como `&mut` por `combine_measured` → `combine_with_indexed` → `decide_indexed`
  → `enclosed_by` → `for_candidate_boundaries`. Una consulta se distingue de la anterior por **generación** y no
  por limpieza: limpiar cuesta el mismo recorrido O(fronteras) que costaba alocar, así que una reutilización que
  limpiara ahorraría exactamente lo que gasta. El barrido del buffer ocurre **sólo** al dar la vuelta el `u32`, y
  `marks` se dimensiona una vez porque el conteo de fronteras de un índice no cambia en su vida. Es de la
  operación y no global: lo crea la unión, lo leen sus consultas y se suelta al volver; no hay `static`, ni
  `thread_local`, ni estado que otra unión pueda heredar. `RegionIndex::contains`, que tiene **una sola**
  consulta, sigue creando el suyo — una consulta no tiene entre qué reutilizar.
  **PRESERVE, bit a bit.** `board_compose_time` en release (`--ignored --nocapture`), dos corridas sobre el mismo
  árbol, una antes y una después de extraer `combine_measured` de `combine`: `top` **35** fronteras, **5 104**
  vértices, **482,196871963207457 mm²**, firma **0x032b86df93efed36**; `bottom` **64** fronteras, **5 543**
  vértices, **1** constructo saltado, **901,413463803437935 mm²**, firma **0x7e81120e7350162a** — idénticas
  las dos veces. El reloj sí se movió: `top` **2,10 s → 2,54 s** y `bottom` **2,20 s → 2,64 s** para geometría byte
  a byte igual, que es la misma clase de ruido que L19 documentó con 69–160 s para trabajo idéntico; los dos
  quedan bajo los techos de 2,78 / 2,88 s y las anclas de cobre que L10 dejó escritas
  (**482,19687196320746/35** y **901,4134638034379/64**) siguen intactas.
  `cargo test -p cam-gerber --test fallback_cost` (**8 passed; 5 ignored**) y `cargo test -p cam-import --test
  folder` (**15 passed**).
  **Lo que NO se entrega, y por qué.** (1) **Ningún claim de tiempo.** Sigue en pie el hallazgo de L19: quitar
  esta asignación **no mueve el reloj** por encima del ruido de este host, así que la propiedad se entrega como
  lo que es —un conteo— y no como una mejora. (2) **El conteo por unión no sale de la caja.** `BoundaryStamp`,
  `UnionScratch` y `combine_measured` son privados, así que el test vive en `boolean::query_scratch_tests`; pero el
  scratch que cuenta **no es del test**: lo crea `combine_measured`, la misma función de la que `combine` es un
  `map` que descarta la medición. La primera versión de este test construía su propio `UnionScratch` y se lo pasaba
  a `combine_with_indexed`, y eso era **un guardián decorativo**: una asignación por consulta reintroducida en
  `combine` —la única ruta que `cam-gerber` y quince crates más llaman— seguía pasando, porque el contador
  asertado pertenecía a un scratch que el test había creado. Hacerlo visible desde `tests/` exigiría o un contador
  global o `thread_local` —que la propiedad prohíbe— o un campo nuevo en `Combined::Region`, que rompe los `match`
  de los dieciséis crates que dependen de `cam-geom`.
  **El guardián se probó rompiéndolo, dos veces, sobre la ruta de producción.** (a) `begin_query` vuelto a
  `vec![0_u32; boundaries]` por consulta: `cargo test -p cam-geom --lib query_scratch -- --nocapture` falla con
  «it allocated 128 buffers» (`left: 128`, `right: 2`). (b) el scratch re-localizado por llamada dentro de
  `decide_indexed` —el defecto de la clase que S11 existe para eliminar, en otro sitio—: el mismo comando falla
  con «they asked 0 and 0 questions», porque el scratch de la unión deja de recibir las consultas. Restaurado,
  vuelve a `1 passed` con **2** buffers sobre **128** y **8 192** consultas.
  **Hueco que queda, dicho liso.** El contador mide el scratch **de la unión**; una ruta de consulta paralela que
  no lo reciba —o una asignación dentro del envoltorio de `combine` que no pase por él— no la ve, y ninguna forma
  sin contador global la vería. Lo que sí queda garantizado es que lo medido es la ruta de producción.
  **Límite honesto de la propiedad.** Lo **invariante y ahora reutilizado**: el buffer de marcas de fronteras
  visitadas. Lo que **sigue siendo por consulta**, y debe serlo: el recorrido de las celdas de la grilla, el
  `classify_boundary` de cada candidata, `near_boundary`, el test de winding y el `+1` de generación. Se dejó de
  re-derivar _la estructura que prepara una consulta_, no _la consulta_: cuántas fronteras visita una pregunta
  —donde L12 midió el 83 % de `cut`+`decide`— no lo toca esta unidad.
- **L46 (corrige el registro de L45: el guardián tiene un punto ciego, el contador dice qué cuenta, y la equivalencia queda pineada).**
  **El punto ciego, dicho donde se encuentra.** El contador de L45 —llamado entonces `allocations`— cuenta
  **la dimensión del buffer de marcas del propio stamp**, no las asignaciones de la unión. La consecuencia es
  concreta: agregar `let _per_query = vec![0u32; self.boundaries.len()];` **al lado** del stamp dentro de
  `for_candidate_boundaries` deja el guardián en verde, porque el contador sólo se mueve cuando `begin_query`
  re-dimensiona `marks`. Lo que el guardián **sí** atrapa: que `begin_query` vuelva a `vec![0_u32; boundaries]`
  por consulta, que el scratch se re-localice por llamada dentro de `decide_indexed` (medido en L45: «they asked
  0 and 0 questions»), y cualquier reutilización rota que cambie la respuesta (los cinco tests de equivalencia
  de abajo). Lo que **no** atrapa: una asignación cualquiera introducida en el bucle de consulta al lado del
  stamp, y una ruta de consulta paralela que no reciba el scratch. El campo y el accesor ahora se llaman
  `sizings` / `sizings()`, con el límite escrito junto al contador y junto al test.
  **El mensaje del commit sobrestimó el guardián.** `9cb3b02` dice que «a per-query `vec!` inside `combine`
  fails it at 128 against 2», y eso es cierto **sólo** cuando ese `vec!` _reemplaza_ el dimensionado del stamp;
  una asignación **al lado** del stamp no se ve. Este entry corrige el registro; el mensaje no se reescribe.
  **La equivalencia, medida por el verificador independiente sobre una copia de este commit.** 1908 consultas
  sobre cuatro variantes de `skip`, un buffer redimensionado y el wrap de `u32`: **cero discrepancias** entre
  la marca generacional y el `vec![false; n]` fresco por consulta. 7632 consultas sobre un solo stamp
  reutilizado: **cero asignaciones** en el bucle de consulta. Las dos capas reales de cobre son **byte a byte
  idénticas** a un baseline **re-construido**.
  **La equivalencia ahora vive en tests durables.** Cinco tests en `boolean::query_scratch_tests`, adaptados a
  las convenciones del archivo: (a) la respuesta de una marca reutilizada es igual a la de una fresca, con
  repeticiones, `OnBoundary` y las variantes de `skip`; (b) el **conteo de fronteras visitadas** coincide con el
  de una fresca —el observable más filoso: una marca vieja **saltea** una frontera y la paridad puede ocultarlo—;
  (c) un buffer redimensionado y el wrap de `u32` arrancan consultas frescas; (d) una segunda unión arranca con
  su propio scratch y no hereda marcas; (e) un stamp reutilizado no se re-dimensiona por consulta (10 001
  consultas, **1** dimensionado). Con `begin_query` privado del `+1` de generación, (a) y (b) fallan
  («answered Some(false) where a fresh buffer answered Some(true)» y «visited [] where a fresh buffer visited
  [0, 2, 1, 3]»), así que no son decorativos. El sexto test del verificador —un `#[global_allocator]` que
  contaba asignaciones con una bandera global— **no se entrega**: bajo `cargo test` en paralelo las
  asignaciones de otros tests caen en la cuenta mientras la bandera está encendida, y un mutex no lo arregla
  porque la bandera la leen todos los hilos que asignan. Los cinco tests de equivalencia atrapan el defecto
  silencioso de geometría y no tienen ese problema.
  **Dos contadores `usize` viajan en release e incrementan por consulta.** `sizings` (por stamp) y `queries`
  (por unión) no están detrás de `cfg(test)`: se pagan en producción, un incremento por consulta cada uno. El
  release del corpus no los lee; quedan como el instrumento que el test interno lee, igual que L45 los entregó.
  **Lo que no se re-midió.** La cifra de `silk-top` que L10 dejó escrita **no** se re-midió de forma
  independiente: la suite de paridad de 54 artefactos (852 s) corrió **una sola vez, por el escritor**, y el
  verificador no la repitió. Lo que el verificador sí re-construyó fue el baseline de las dos capas de cobre y
  lo comparó byte a byte, y ese es el resultado que sostiene la equivalencia de esta unidad, no un reloj.
- **L47 (dos deudas de disciplina: el pin del FNV nunca coincidió con ningún commit, y el nombre del test del
  conteo dice qué cuenta).**
  **El pin del FNV, medido en los dos commits que la spec juzga.**
  `the_recovered_layer_is_the_region_the_abandoned_tree_pairs` (`fallback_cost.rs`) llevaba pinneado
  `0x3434eac3b577f96d` (3 761 889 715 045 267 821) y **no pasaba en HEAD**: imprimía
  `0xe54e70a0f416d02c` con los otros dos pines intactos (**634** contornos y **20 472** puntos). La pregunta era
  qué commit movió la región, y la respuesta es **ninguno**. Medido sobre copias en `mktemp -d`
  (`git archive <commit>`), `b55e914` —el commit que **agregó** el test— ya imprime `0xe54e70a0f416d02c`, y el
  commit base `3e525af` (la división de cuatro partes) imprime exactamente lo mismo: `boundaries=634`,
  `points=20472`, `fnv1a=16523267919461142572`, `area=2478.897280501793830` y rendering de 847 545 bytes, los
  dos. Ningún cambio de la línea movió la región — entre `b55e914` y HEAD el único cambio de `cam-gerber/src`
  antes del pin medido (`fb7e57c`) es el reparto del conteo de árboles (`fa1a4d5`), que no toca geometría. El
  registro estaba envejecido desde el minuto uno y el test es `#[ignore]`, así que nadie lo volvió a correr. Lo
  que autoriza re-pinear no es que el número viejo molestara: es que el número **nuevo** lo imprimen los **dos
  extremos** de la propiedad S9/S10, el árbol de cuatro partes y el que continúa los niveles abandonados.
  `DefaultHasher` sobre el mismo rendering da `0xcc90cfad0c9616cf`, no el `79e3bc6feeb0af10` que L17 citó, así
  que el input de L17 no se reconstruye y no se usó como evidencia en ninguna dirección. Re-pin:
  **16 523 267 919 461 142 572**, con el comentario del test diciendo qué se midió, en qué commits y por qué el
  valor viejo era un registro y no una región movida. S10 cita el número corregido.
  **El nombre del test del conteo.** `a_union_allocates_its_query_scratch_once_per_operand_index` pasó a
  `a_union_sizes_its_mark_buffer_once_per_operand_index`: el contador se llama `sizings` desde L46 justamente
  porque cuenta el **dimensionado del buffer de marcas del stamp** y no las asignaciones de la unión (un `vec!`
  al lado del stamp lo deja en 2). **Ninguna aserción cambió** —siguen `2` buffers y
  `large_queries > small_queries * 10`—; se corrigieron el doc de `union_scratch_for` («buffers allocated» →
  «mark buffers sized»), los nombres de las locales y las dos cadenas impresas.
- **L48 (T22: el pin de la capa recuperada entra en un gate con nombre — el noveno guard de su forma).**
  `the_recovered_layer_is_the_region_the_abandoned_tree_pairs` (`fallback_cost.rs`) tenía pin —**634**
  contornos, **20 472** puntos, `3 batch / 2 halving` y el FNV **16 523 267 919 461 142 572**—, tenía el
  comando ejecutable en su doc comment y **ningún gate que lo corriera**: en un push normal no lo ejecutaba
  nada, la misma forma que la S6 cerró para el techo de la placa en L43/L44. **Dónde corre ahora.**
  `scripts/perf-board-compose.sh` gana un tercer paso, con la forma que el script ya usa: `set +e … | tee -a`
  y el estado por `PIPESTATUS`, y después `grep` sobre el log de la línea que el test imprime. El comando,
  exacto, es `cargo test -p cam-gerber --release --test fallback_cost
  the_recovered_layer_is_the_region_the_abandoned_tree_pairs -- --ignored --nocapture`; el paso falla si
  falta `^substitute-altium/top: boundaries=…, points=…, trees=… (… batch / … halving), fnv1a=`, así que un
  caso renombrado —donde `cargo test` sale 0 sin componer nada— no pasa. Ninguna aserción se tocó: los pines
  release de `board_compose_time` (1,96 / 2,05 s contra 2,78 / 2,88 s) y el del tablero (6,53 contra 9,51 s)
  siguen idénticos.
  **Costo, medido y dicho.** El test solo mide **4,00–4,05 s** en release en este host (mi primera corrida
  editada incluyó 8,18 s de recompilación, y no es su costo). Medido back-to-back con el build caliente: los
  dos pasos viejos cuestan **9,37 / 10,82 s** de pared y el paso nuevo **4,75 / 5,12 s** (los 4 s del test más
  el arranque de `cargo`), o sea el gate pasa de ~10 a ~15 s de trabajo: **+45 %**, y la corrida completa con
  los tres pasos midió **12,88 s**. Es aceptable porque es el único lugar donde el pin se pregunta, el gate
  es dispatch-only y el mismo test en debug es **32,42 s**.
  **El `#[ignore]` queda, y ahora es inocuo.** El perfil por defecto paga **32,42 s** por una composición de
  capa entera; el gate lo corre en release con `--ignored`, así que lo que lo hace disparar es el gate y no
  el atributo.
  **Fail-closed probado.** `scripts/tests/perf-board-gate-failclosed.sh` gana tres casos para este paso con
  el `cargo` stub y un fixture nuevo: la línea de medición ausente, el filtro que no matchea ningún test, y
  el `cargo test` ausente/fallando —el stub pasó a devolver el exit por `--test` para que el tercer paso
  pueda fallar sin que falle primero el primero—. Cada `expect_contains` exige el mensaje concreto del gate,
  no sólo un exit distinto de cero. **15 passed, 0 failed** (antes 9), y
  `bash scripts/test-worktree-tooling.sh` sale **0** con el archivo incluido. Los números medidos
  (4,00 s / 32,42 s) reemplazan también el «6 s release, 45 s debug» que el doc comment y el `#[ignore]`
  citaban: nadie los había vuelto a medir.

- **L49 (cierre por decisión del owner: la tabla por artefacto de S3 no se mide, y el método queda listo).**
  **La decisión, verbatim:** «Cerrar 122 sin medir las 11 capas». Es una **decisión y no una omisión**: la mitad
  de S3 que nombra el par está entregada y pineada, pero la tabla de un par por artefacto afectado exige llegar
  a un rechazo en once capas, y el costo medido de llegar a un rechazo es **226–925 s por capa**. Por eso la
  tabla queda **no medida**, que no es lo mismo que medida y vacía: no hay ninguna celda que se pueda leer como
  «esta capa no rechaza», y S3(b) lo dice así en vez de dejar el hueco tapado por un estado `delivered`.
  **Lo que sí está entregado, con sus anclas.** El constructo lo nombra el mensaje del apply
  (`lib.rs:909`, `command {index}: polarity could not be applied`), y el par lo nombra `name_refused_merge`
  (`lib.rs:1008`) desde `4c61927`, que enhebra el `RefusedMerge` por `apply_run` y lo escribe como
  `; the batch refused the merge of commands {first} and {second}`. El formato está pineado por
  `a_refused_batch_merge_names_both_constructs_it_refused` (`cam-gerber/tests/fallback_cost.rs:520`), un test
  que corre en la suite normal y exige las tres piezas en un mismo mensaje.
  **El método, y su testigo medido.** El instrumento ya existía y no hizo falta tocarlo:
  `BOARDS=<tablero> ROLES=<capa> cargo test -p cam-gerber --release --test fallback_cost measure_corpus
  -- --ignored --nocapture` (`EPS=` fija la tolerancia; sin él, el piso del corpus). Corrido sobre una capa en
  este host, con el build release caliente (`Finished ... in 0.10s`), costó **2,900 s de capa / 2,91 s de test**
  e imprimió, verbatim:
  `substitute-eagle/bottom: refused 2.900 s: line 0: command 15700: polarity could not be applied: edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed; the batch refused the merge of commands 15700 and 15804`.
  Ese par coincide con la forma **B** que L5 ya había atribuido a `substitute-eagle/bottom` (15700+15804), así
  que la línea no es un artefacto del comando. Esa capa es **barata porque el rechazo cae temprano**; las once
  que la tabla necesita lo alcanzan después de componer casi todo el lote, y ése es el régimen donde L5 midió
  capas que no llegan a un rechazo ni en 100 s. El testigo, entonces, verifica **el método y el formato**, no el
  costo de las once.
  **Las filas y el `INDEX` alineados con lo que el documento sostiene.** S3 se parte en (a) entregada y (b) no
  medida por decisión; T8 gana su commit —`9cb3b02` + `3497cc4`, nombrados en L45/L46— porque la fila seguía
  con `—` desde que L40 la dejó así por el experimento revertido; **T1 y T2 conservan `—`: ningún entry nombra
  un commit suyo** —`b55e914` es T5/T6/T7, como dice L24, no T2, y un hash adivinado es peor que un blanco—.
  La cláusula `Estado:` y la fila del `INDEX` pasan a `accepted`, con la mitad no medida nombrada.
