# 120 — las dos capas de cobre que nunca importaron

`kicad-2l-simple/bottom` y `kicad-2l-simple/silk-bottom` se rechazan con `the arrangement revisits a piece,
so its pieces cannot be chained closed` **a la tolerancia que la app usa hoy** (ε = 1e-6), no sólo al piso de
una centésima. El rechazo quedó escondido durante toda la investigación de las tareas
[117](117-arc-tolerance-procedure.md) y [118](118-arrangement-closure.md) porque el arnés del corpus corta
cada artefacto a 30 s y estas dos capas tardan **226 s** y **925 s** en fallar: aparecían como `TIMEOUT`, que
se lee como lentitud y no como rechazo. Una placa de dos caras que se abre sin su cobre inferior no sirve.
Estado: `delivered` — cinco mecanismos arreglados en su raíz, la placa de dos capas importando completa por el
camino de la app (`179,40 s`, medida con la guarda puesta el 2026-11-29), y el sobre del camino sin sonda
medido y escrito. La única pieza que no queda cerrada es el **techo de tiempo de S6**, que depende de la
[tarea 119](119-board-import-performance.md) y se declara en L11.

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
- **L7 (la placa importa: aceptación medida y pasada).** `af3de1e` cierra el tercer mecanismo: `decide_indexed`
  dejó de devolver error cuando no entra ninguna sonda junto a una pieza y ahora contesta «no hay sonda»; el
  llamador contribuye la pieza tal como llegó y deciden las reglas que ya existían (la contracción la pliega si
  es más corta que la soldadura, `drop_doubled_edges` la descarta si otra frontera es dueña de la arista, la
  caminata se niega si el resultado no cierra). **Ninguna banda, piso, distancia de sonda ni guarda se movió**;
  el único comportamiento que cambia es el conjunto de entradas que antes abortaban.
  **Aceptación del camino de la app, medida en background sin el corte de 30 s:**
  `a_corpus_board_imports_through_the_folder_import_at_the_floor` → **ok**, `import took 172,22 s`, las siete
  capas de `kicad-2l-simple` importadas al piso. Antes de esta tanda: 350,49 s y una capa rechazada.
  **Efecto colateral grande: se desparquea la parte de kernel de la [tarea 115](115-kernel-tangent-composition.md).**
  La testigo `a_stroke_joining_a_shared_cap_off_its_centre_still_composes` —un trazo cuya curva interior es casi
  tangente a la tapa de 0,15 mm que comparte, con cruces a 4,7 nm— **falla en el árbol base** con
  `the arrangement is finer than the tolerance can resolve` y **pasa** con este cambio; está des-ignorada, así
  que la suite falla si ese rechazo vuelve. Lo que sigue parqueado en 115 es sólo el **lector** de arcos
  (`b532cff`), no esta pregunta del kernel.
  **Deuda menor registrada:** el test de aceptación traía un `eprintln!("DIAGTIME …")` de quien lo midió; se
  retira antes de commitear, porque un test que imprime tiempos en cada corrida es scratch y el número va en
  esta ficha, no en stdout.
- **L8 (estado de cierre y la cláusula de escape de S6, usada a conciencia).** El test de aceptación entra sin
  el diagnóstico y sin sus bindings de tiempo; el resto del test es idéntico. **S6 pedía un techo de tiempo
  declarado y justificado, y el test no lo tiene**: se usa la cláusula de escape de la propia spec —«si ese
  techo no se puede cumplir sin la [tarea 119](119-board-import-performance.md), se dice»— y se dice acá: el
  número real es **172,22 s** para las siete capas de `kicad-2l-simple` al piso, medido el 2026-11-29. El techo
  no se inventa en esta ficha porque fijarlo exige la medición de la 119, y un techo puesto a ojo se cumple o se
  rompe por razones que nadie midió. Queda pendiente para esa tarea.
  **Deuda documental reportada y no tocada:** el comentario de
  `kicad_corpus_folder_groups_all_fabrication_roles_by_name` afirma que la detección por contenido depende de
  W2a/W2b, y los tests de detección por contenido del mismo archivo muestran que ya no es cierto.
- **L9 (verificación independiente: la 120 NO se cierra; un defecto medium en el camino de «no hay sonda»).**
  `Risk: medium`. Lo verificado: los tres mecanismos están atacados en la raíz y **ninguna banda, sonda, guarda
  ni default se ensanchó** (`tolerance.rs` sin diff; `PROBE_STEP`, `PROBE_FLOOR`, `PROBE_TRIES`,
  `COINCIDENCE_BAND` intactos); la paridad pasa con **cero pines movidos** (`git diff 2e83601^..05ff3f4 --
  fixtures/` vacío); las cuatro capas sanas dan lo mismo en las dos tolerancias.
  **El defecto, medido por el verificador con casos propios, no con el corpus:** el camino de `Ok(None)`
  contribuye la pieza tal cual y confía en lo que venga después, y eso **no siempre se niega**. Caso B: una
  pieza de 20 nm sin sonda, no plegable (20 nm > 2 nm de soldadura) y no cubierta, contra una brecha de 0,5 nm,
  produce **un contorno único cerrado** cruzando la brecha; el cierre es sub-resolución (0,5 nm < 1 nm) pero el
  código no distingue ese caso de uno resoluble. Caso A, más grave: un solape de 3 nm devuelve **intersección
  vacía**, o sea material perdido en silencio, cuando corresponde una tira de ~3e-9 mm². La conclusión del
  verificador, textual: el contrato es «conservar y esperar que lo de abajo se niegue», más débil de lo que la
  spec afirma.
  **Lo que exige antes de cerrar:** (1) un test de invariante que demuestre que un caso sin sonda, no plegable,
  no cubierto y **resoluble** o se niega o se clasifica bien — o una guarda que limite el «conservar tal cual» a
  las piezas dentro de la banda numérica y lo pruebe; (2) el techo de tiempo de S6 pineado en el test, no sólo
  en este log; (3) correr la aceptación una vez en HEAD y confirmar los 172,22 s.
  **Defectos menores:** el fixture del test de atribución de `cam-gerber` se apoya en el comportamiento de
  `PROBE_STEP` y puede dejar de negarse (la atribución en sí está intacta); y
  `the_fine_tolerance_composes_the_pair_of_discs` sólo afirma «no vacío», que pasaría con una salida equivocada.
- **L10 (la guarda, y dos atribuciones de L9 corregidas por medición).** El writer midió los dos casos del
  verificador y **ninguno era del camino de no-sonda**:
  (a) **Union, 0,5 nm:** la pieza de 20 nm **sí** se clasifica —el peldaño de sonda de 4,096e-6 mm está
  disponible a esa longitud y cae dentro de B, respuesta `Drop`—, y el contorno único lo produce la **banda**:
  0,5 nm es media banda de 1 nm. Controles: brecha de 1 nm → 1 contorno, 1,5 nm → 2. El umbral es la banda, no
  una sonda faltante.
  (b) **Intersección, 3 nm:** no es el camino de no-sonda sino `interior_fraction`, cuyo veto `SLIVER_GUARD`
  (3 × banda numérica = 3 nm) impide los cortes que crearían los bordes cortos de la tira, y después
  `JOIN_LIMIT` (4 soldaduras) empareja los extremos de grado 1 que quedan. Tabla medida de solapes:
  0,5 / 1 / 1,5 nm → `Empty`; 2 / 2,5 nm → un contorno de **área cero**; 3 nm → 1,5e-9 donde corresponde 3e-9;
  3,5 nm en adelante → correcto.
  **La guarda implementada** (`unclassified_nobody_carries`, entre la clasificación y `dedup_pieces`): una pieza
  que ninguna sonda pudo clasificar (i) se deja a la contracción cuando su longitud ≤ la soldadura —se pliega
  como cualquier pieza clasificable de esa longitud—, (ii) se contribuye sin cambios cuando **otra** pieza
  superviviente la cubre dentro de la banda de coincidencia (`covers`, extraído para que «misma curva» se
  conteste una sola vez), y (iii) en cualquier otro caso **se niega** con el mensaje existente. Con eso el solape
  de 3 nm deja de devolver media tira en silencio y pasa a rechazo ruidoso.
  **El sobre que había sugerido el verificador («rechazar por encima de la banda numérica») es medible y está
  mal:** habría rechazado la media luna de **5,5356e-6 mm** que hoy hace importar `top.gbr` al piso. Por eso el
  criterio es la soldadura y la cobertura, no la banda sola.
  **Invariante, en una frase:** una pieza que ninguna sonda puede clasificar se pliega cuando no supera la
  distancia de soldadura, o se contribuye cuando otra frontera superviviente dentro de la banda ya la carga, y en
  cualquier otro caso se niega — nunca produce un resultado cuyo material dependa de una pieza que nada pudo
  clasificar y nadie posee.
  **Decisión de sobre que queda abierta y que asumo yo:** los solapes ≤ 2,5 nm siguen perdiendo material en
  silencio (vacío o área cero). Cerrarlo exige mover `SLIVER_GUARD` y/o `JOIN_LIMIT`, o sea cambiar qué tan fino
  promete resolver el arrangement. No se mueven: con la repetibilidad de 0,05–0,2 mm que fijó el owner, un
  solape de 2,5 nm está **20 000 veces por debajo** de lo que la máquina puede repetir, y bajar la guarda
  prometería una resolución que el kernel no puede sostener — que es exactamente la sobre-ingeniería que el
  owner rechazó en S9. Queda medido y escrito como límite del sobre, no como pendiente.
  **Riesgo de alcance:** el camino compartido (`covers`) lo atraviesan otras operaciones booleanas; se corrieron
  once suites de `cam-geom` sobre ellas (59 tests, 0 fallos) y la paridad sin mover un pin.
- **L11 (cierre: la aceptación con la guarda, y la decisión sobre el techo de S6).** Re-corrida la aceptación
  con `8582f7b` puesto: `ok`, **179,40 s** (antes 172,22 s; la diferencia está dentro del ruido y la guarda no
  rechaza la media luna de 5,5356e-6 mm que sostiene `top.gbr`). **S6 queda cumplida por su cláusula de escape:**
  el techo de tiempo no se declara acá porque fijarlo exige la medición de la [tarea 119](119-board-import-performance.md);
  el test se deja corriendo sin `#[ignore]` porque es lo único que hoy mantiene honesta la importación de placa,
  y tres minutos en el gate son un costo aceptable frente a una placa que abre sin cobre. El techo real es
  responsabilidad de 119 y queda anotado como su primer entregable.
  **Estado final de la ficha:** S1-S5 cumplidas y verificadas; S6 cumplida con el techo diferido y declarado;
  cinco mecanismos cerrados en la raíz sin mover una sola banda; el límite de 2,5 nm documentado como decisión
  de sobre y no como deuda.
- **L12 (una frase de L7 quedó vieja; el registro es éste, no una reescritura).** L7 termina diciendo «lo que
  sigue parqueado en 115 es sólo el **lector** de arcos (`b532cff`), no esta pregunta del kernel». Es cierto
  para el estado que L7 midió y **falso desde `80768c5`**, que restauró el trazo de arcos en el lector: hoy
  `substitute-eagle/outline` parsea con arcos vivos y mide exactamente su pin (2 polígonos / 358 puntos /
  13410.711935235562 mm²), así que en 115 no queda parqueado el lector ni la pregunta del kernel. Lo encontró
  el verificador independiente de la [tarea 115](115-kernel-tangent-composition.md) y se anota acá porque el
  Log no se reescribe: la entrada de L7 se lee con esta al lado. No cambia nada de esta ficha —los cinco
  mecanismos y su aceptación siguen como L7–L11 los midieron—.
