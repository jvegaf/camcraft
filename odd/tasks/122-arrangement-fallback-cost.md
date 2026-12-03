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

## Tasks

| ID  | Tarea                                                                                                                                                    | Specs  | Ruta   | Commit |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ | ------ | ------ |
| T1  | Nombrar el constructo y el par que disparan el fallback en cada artefacto afectado, y atribuir el superlineal de un solo `combine` con su exponente      | S3, S4 | worker | —      |
| T2  | Arreglar el fallback para que recuperarse de un rechazo cueste del orden de la unión, o hacer que el rechazo no ocurra; sin reordenar como único recurso | S2, S5 | worker | —      |
| T3  | Cierre: medición de los 18, techo de la placa sin re-pinear, ficha e INDEX, verificador independiente                                                    | S5, S6 | parent | —      |
| T4  | Arreglar el instrumento: la reproducción documentada mide la capa y el reparto por polaridad es completo, con invariante                                 | S7     | worker | aeb1591 |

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
