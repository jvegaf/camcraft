# 118 — el arrangement no cierra sus piezas, y eso bloquea tres cosas a la vez

`edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed`. El mismo rechazo
aparece por dos caminos distintos: al componer una capa con trazos de arco (tarea [115](115-kernel-tangent-composition.md))
y al componer geometría de **líneas** con la tolerancia de comparación en una centésima (tarea
[117](117-arc-tolerance-procedure.md)). Es una sola causa —la regla de cierre del grafo— y por eso esta ficha
es una: arreglarla desbloquea los arcos, el piso de tolerancia y el cobre que hoy se pierde.

Estado: `delivered` — S1–S6 cumplidos o medidos como muertos (S2 **superseded**, S6 **moot**), T1–T3 cerrados y
verificación independiente `pass with follow-ups` sobre `5b6c557` (L25), sin bloqueante técnico. Los dos
rechazos sub-piso quedan registrados como hechos y **sin unidad reclamada**: esta ficha no los debe, y si
alguien decide lo contrario, la fila a revertir es ésta y los hechos están en L9 y L24.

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

  **Ancla del diagnóstico, contra HEAD:** la decisión que hoy veta el cruce ya no es la guarda `3ε` que L5
  nombró. La guarda es `SLIVER_GUARD` (`boolean.rs:119`) aplicada sobre la banda **numérica** y no sobre ε
  (`interior_fraction`, `:712-731`), y `coincidence_band` es `numerical_band * 2` (`:180-181`); el
  `let tolerance = tolerance;` que L5 citaba no existe en el árbol. Nombrar de nuevo la decisión que deja las
  piezas sin cerrar se hace contra esas anclas y no contra las de L5.

- **S4 (se arregla la causa; el síntoma no se tapa).** Queda prohibido: subir la tolerancia **para que un
  caso concreto pase** —tapar el síntoma con un número—, atrapar el error y devolver geometría degradada,
  aplanar arcos para esquivar el caso, o special-casear un valor concreto. Si el arreglo cambia qué se
  conserva en la clasificación, tiene que explicar por qué lo anterior estaba mal, no sólo hacer pasar el
  caso.
  **La excepción, y por qué no es lo prohibido:** el piso de comparación de `0,01` mm (`DEFAULT_EPSILON` y
  `DEFAULT_CHORD`) **no** es la tolerancia subida para tapar un caso; es una decisión del owner con su
  argumento de máquina, registrada en L20. Lo que esta spec prohíbe es subir la tolerancia _para hacer pasar
  un caso_; fijarla contra la capacidad de la máquina que va a mecanizar la pieza es lo contrario: no hay
  ningún caso que la necesite, y el número es más fino, no más flojo, de lo que la máquina puede repetir.
  La excepción cubre exactamente ese piso y nada más: no autoriza a moverlo por caso, ni a relajarlo cuando
  un test se ponga rojo.

- **S5 (medición de cierre, con las tres cosas a la vez).** Con el arreglo puesto, medido con el instrumento
  del repo sobre los 54 artefactos y sobre las placas reales:
  (a) las cuatro capas de `kicad-2l-simple` cierran a ε = 0,01 mm, y `cam-import` importa la placa por el
  camino de la app con un test que lo pruebe —medido: las siete capas figuran `parsed` en
  `fixtures/corpus/kicad-2l-simple/parity.json` y el test
  `a_corpus_board_imports_through_the_folder_import_at_the_floor`
  (`src-tauri/crates/cam-import/tests/folder.rs:724`) corre en verde desde la
  [tarea 120](120-bottom-layers-refused.md) (`delivered`, `8582f7b`, 172,22 s según 120 L7)—;
  (b) `kicad-4l-pours/outline` y `substitute-eagle/outline` cierran con el barrido de arcos puesto —medido:
  los dos figuran `parsed` (2 polígonos / 156 puntos y 2 / 358) en sus `parity.json`; el bloqueo que S5(b)
  esperaba, la [tarea 115](115-kernel-tangent-composition.md), **no** está `parked (merged into 118)` como decía
  esta cláusula: está `delivered (T5 verified; T4 refuted, T6 already delivered)` en el INDEX, porque esta
  ficha nunca recibió sus tres unidades y T4/T6 cerraron en la 115, y el barrido de arcos que S5(b) necesitaba
  llegó por la entrega de arcos de esa tarea (`80768c5`, L23) y no por acá; aun así la 115 nunca fue un tercero
  que esta ficha pudiera desbloquear, que es lo único que la cláusula quería decir (corrección registrada en
  L25)—;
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

| ID  | Tarea                                                                                                                                                                             | Specs      | Ruta   | Commit    |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- | ------ | --------- |
| T1  | Reproducir el rechazo por los dos caminos en tests rápidos, y nombrar la decisión de clasificación que deja las piezas sin cerrar, con caso mínimo y sin instrumentación temporal | S2, S3, S6 | worker | —         |
| T2  | Arreglar la causa en la clasificación/cierre del arrangement, con el caso de T1 como RED y las tres mediciones de S5 como PRESERVE                                                | S4, S5     | worker | `d0d6c2e` |
| T3  | Cierre: corpus y piso medidos, pines re-pineados una vez, ficha e INDEX, verificador independiente                                                                                | S5         | parent | —         |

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
- **L5 (T1: diagnóstico con nombre y apellido, medido por el writer y verificado por el padre).**
  **Reproducción**: el corte `top.gbr` comandos `[0,314)` compone a ε=1e-6 (191 contornos, 0 saltados, 2,96 s
  según el padre) y se rechaza a ε=0,01 con `command 313 … revisits a piece` en 3,91 s. El padre verificó las
  dos corridas. La rebanada cuesta 28× menos que el camino de la app (119 s) y reproduce el mismo mensaje,
  mismo comando.
  **La decisión que falla no es el cierre: es la guarda de eslora de `interior_fraction`**
  (`boolean.rs:537-539`, `at.distance_to(segment.{start,end}_point()) <= tolerance.epsilon * 3.0`). A ε=0,01
  son 30 µm, y la guarda **veta convertir un cruce en vértice**. Caso mínimo medido sobre geometría real: el
  trazo de 0,25 mm `(148,-106.25)→(147.24,-106.25)` recibe un cruce del flash circular de 0,5 mm centrado en
  `(147.03,-106.04)` en `(147.265106…,-106.125)`, a **25,106 µm** del extremo de la pieza; la misma curva
  cruza el arco de la tapa a **24,351 µm** de su inicio. Con 3·ε = 30 µm los dos cruces se descartan: la
  pieza A **se conserva 25,106 µm más larga de lo que es**, el cuarto de arco que continuaría el contorno se
  clasifica interior y se descarta, y quedan dos vértices de **grado 1**. En `assemble` un vértice de grado 1
  pone `clockwise_next[end] = end` (`boolean.rs:944-949`) y la caminata vuelve a leer la pieza que acaba de
  usar: **el mensaje es síntoma del grado impar; el grado impar es el corte vetado.** El umbral medido de la
  falla es `ε > 25,106/3 = 8,369e-3` mm.
  **La familia entera, un solo defecto:** siete sitios contestan «¿estas dos descripciones son lo mismo?» con
  ε mientras la caminata lo contesta en la resolución — `coincidence_band` (`:96-98`, usado por
  `drop_doubled_edges:2831` y la contracción), la guarda `3ε` de `interior_fraction` (`:524-539`), `dedup`
  (`:552`), la banda de sonda en `enclosed_by` (`:853`, `:1640`) y la soldadura en `assemble` (`:889`).
  Envenenando una regla por vez al valor del piso con ε fino, cada una reproduce el rechazo por su cuenta.
  **Corrección incómoda y necesaria:** `4463324` agregó los marcadores de `:524`, `:552` y `:853` con
  comentarios que afirman «answered at the computational resolution, never at the comparison tolerance»
  —los comentarios entraron, el desacople no: uno de ellos es literalmente `let tolerance = tolerance;`—.
  El desacople que esa entrega documentaba no estaba implementado, y T2 tiene que hacerlo verdadero o borrar
  la afirmación.
  **Lo que queda después de desacoplar:** las distancias de la propia reparación por reintento —censó de
  grado `:2145`, guardas de reescritura `:2198` y `:2234`, y `join_limit` (`epsilon*4` = 40 µm) en `:2177`—.
  Con las siete y estas últimas movidas a la resolución, `silk-top` comandos `[0,342)` compone a ε=0,01 con
  21 contornos, 0 saltados y 1,26 s, **idéntico a su resultado a 1e-6**.
  **No establecido:** la combinación completa se verificó sólo en `silk-top 342`; `top`/`bottom` no se
  re-midieron y `join_limit` queda sin tocar. Y un dato para la [tarea 119](119-board-import-performance.md):
  `top` a ε=1e-6 tarda **91,8 s** con 83 constructos saltados, así que también el camino que «funciona» es
  lento.
- **L6 (T2 medido: las testigos verde NO alcanzan, y aparece una regresión).** Se corrió la sonda del writer
  sobre las siete capas de `kicad-2l-simple` × dos tolerancias en background (2965 s, log
  `/tmp/118-measure.log`):

  | capa          | ε=1e-6                                   | ε=0,01              |
  | ------------- | ---------------------------------------- | ------------------- |
  | `top`         | ok, 107 contornos, 83 saltados, **81 s** | **rechazada** @4133 |
  | `bottom`      | **RECHAZADA** @1936, **226,6 s**         | no alcanzada        |
  | `mask-top`    | ok, 126 contornos, 2,7 s                 | ok, idéntico, 2,8 s |
  | `mask-bottom` | ok, 163, 14 saltados, 4,4 s              | ok, idéntico        |
  | `silk-top`    | ok, 152, 4,3 s                           | ok, idéntico        |
  | `silk-bottom` | **RECHAZADA** @4158, **925 s**           | no alcanzada        |
  | `outline`     | ok, 8, 8 saltados, 45 ms                 | ok, idéntico        |

  Dos conclusiones opuestas y las dos necesarias:
  (a) **Regresión**: `bottom` se rechaza a ε=1e-6 con el arreglo puesto, y a ese valor la capa parseaba en
  `51be2d9`. El arreglo destrabó las dos rebanadas testigo y rompió una capa sana: es el modo de falla que
  S5 prohíbe y el motivo por el que la medición no la podía hacer el propio writer. El arreglo **no se
  entrega** en este estado.
  (b) **Lo que sí es sano**: `mask-top`, `mask-bottom`, `silk-top` y `outline` dan resultado **idéntico** en
  las dos tolerancias. El desacople no es destructivo por naturaleza; hay un sitio puntual que sí lo es.
  Además: `silk-bottom` tarda **925 s** y `bottom` 226 s para rechazarse, y `top` tarda 81 s en componer.
  Los 119 s de la [tarea 119](119-board-import-performance.md) son el síntoma de esto, y quedan medidos por
  capa. El trabajo de T2 está respaldado en `/tmp/118-t2-fix.patch` (884 líneas) fuera del árbol.
- **L7 (corrección de L6 y el arreglo que sí entra, `d0d6c2e`).** La premisa de L6 era **falsa**: a ε=1e-6
  toda banda desacoplada vale `min(resolution, epsilon)` = 1e-6, o sea numéricamente idéntica a HEAD, así que
  los dos árboles no pueden diferir ahí. Medido de dos formas: la primera mitad de `bottom` (1900 comandos) da
  imagen idéntica en los dos árboles (194 contornos, 102 saltados, área 162,314147479) y la traza por unión da
  lo mismo para las primeras 4264 llamadas del arrangement. **`bottom` ya se rechazaba a ε=1e-6 antes de este
  trabajo**: en el corpus aparecía como `TIMEOUT` porque el arnés corta a 30 s y la capa tarda 226 s. No hubo
  regresión; hubo un dato mío mal leído.
  Lo que sí apareció, y entra: la guarda de reescritura de la reparación por reintento preguntaba si el
  extremo ya estaba en el objetivo **a la banda de soldadura**, de modo que toda brecha en `(weld, 2·weld]`
  era irreparable mientras el censo reportaba exactamente ese intervalo como dos extremos. El punto medio de
  una brecha de 1,414 µm está a 0,707 µm de cada extremo y la banda de soldadura es 1 µm: la reparación
  vetaba el par que acababa de encontrar. Ahora compara **identidad**, que es lo que la pregunta realmente
  pregunta. Bisección completa: de once bandas envenenadas una por vez, sólo el censo pone verde la ventana;
  revertir la guarda sola restaura el rechazo, y con ella arreglada `bottom` comandos `[0,120)+[1830,1937)` a
  ε=1e-6 compone 86 contornos, 0 saltados, área 34,319468149, en 2,93 s.
- **L8 (estado real del piso, después de todo esto).** Cuatro de las siete capas de `kicad-2l-simple` dan
  resultado **idéntico** a las dos tolerancias (`mask-top` 126/140,736904126; `mask-bottom` 163/85,259667824;
  `silk-top` 152/36,961021767; `outline` 8/10,260685835), con los mismos tiempos y sin regresión contra la
  medición previa. `top` compone a 1e-6 (en 81 s) y **sigue rechazándose al piso**. `bottom` y `silk-bottom`
  se rechazan **ya a 1e-6**: es deuda previa, medida por primera vez, sin arreglar. `cargo test -p cam-geom`
  completo no termina porque `region_offset::no_surviving_piece_*` (proptests) se cuelga más de 55 s también
  con las cuatro fuentes de HEAD restauradas: previo, no causado por esto. El piso **no** está entregado y la
  afirmación de L6 sobre `bottom` queda corregida acá.
- **L9 (corrección de L8: `top` compone en el piso, y el que pierde cobre es ε=1e-6).** La fila de `top` en
  L8 estaba copiada de L6, medida **antes** de `d0d6c2e`. Medido en HEAD, `top.gbr` completa al piso:
  **109 contornos, 82 saltados, 477,738490825 mm², 19 s en release** (tres procesos, cifras idénticas; 64 s en
  debug). A ε=1e-6 da 107 contornos, 83 saltados, 477,738190125 mm² — y el rechazo que L8 atribuía al piso es
  exactamente el defecto de la guarda de reescritura que `d0d6c2e` arregló: envenenarla de vuelta a la banda de
  soldadura reproduce el fallo (>115 s sin resultado; L8 había medido 513 s).
  **El hallazgo que invierte la intuición de partida:** la diferencia de material va en la dirección contraria
  a la esperada. A ε=1e-6 el lector **pierde** un trazo (`command 704`, apertura 28: «a stroke could not be
  assembled… revisits a piece») y al piso ese mismo trazo compone: +3,0e-4 mm², 6e-7 relativo. La tolerancia
  estricta es la que está borrando cobre, no la floja. Es pérdida en el camino de lectura/ensamblado de
  `cam-gerber`, previa a este trabajo, y necesita unidad propia.
- **L10 (mecanismo distinto hallado y no tocado).** Una pieza junto a la cual no se puede colocar ninguna sonda
  no se puede clasificar nunca: las sondas laterales están topadas a `length / 2` y la banda de respuesta es la
  numérica (1 µm), así que toda pieza ≤ 2 µm —el mismo conjunto que la contracción pliega— es irresoluble y
  `decide_indexed` se niega antes de que la contracción corra. Medido con un micro-borde nativo de `top.gbr`
  (3,162 nm, línea 3883): `combine` se niega en 0,04 s **en las dos tolerancias** con «the arrangement is
  finer than the tolerance can resolve». No lo arregla ningún valor de banda: es un desenlace faltante para
  una eslora legítima, no la familia ε-vs-resolución. No está evidenciado que haga falta para el piso, así que
  queda registrado y no tocado.
- **L11 (el piso se entrega: default en 0,01 mm, y el re-pin explicado).** `DEFAULT_EPSILON` y
  `DEFAULT_CHORD` pasan a **0,01 mm**; `DEFAULT_RESOLUTION` sigue en `1e-6` porque es resolución de cálculo
  y no tolerancia geométrica (117 S13). `cam-import::DEFAULT_TOLERANCE` deja de ser un `0.01` literal que
  coincidía por casualidad y pasa a ser `cam_geom::DEFAULT_CHORD`, con test que lo fija. Los comentarios se
  reescribieron para justificar cada número contra la repetibilidad de 0,05–0,2 mm y para decir qué **no** es
  cada uno.
  **El movimiento del corpus no era un artefacto sino cuatro** (el test aborta en el primer desajuste, que es
  por qué el padre había visto uno): `kicad-large-pours/silk-top` 13649→13639, `substitute-eagle/mask-top`
  2094→2092, `substitute-eagle/outline` 472→468 y `substitute-easyeda/silk-top` 22603→22601. **Sólo `points`**:
  `polygons`, `contour_area_mm2`, `tools`, `features`, `status`, listas de roles y procedencia quedan bit a bit
  idénticos; ningún área se mueve.
  **Mecanismo, explicado y no sólo pineado:** `Contour::tessellate` aplana con la cuerda registrada
  (`0.001` mm) y después descarta toda muestra que quede a menos de `tolerance.epsilon` de la anterior que se
  conservó (`dedup_near`, `contour.rs:269-278`); la política de aplanado del instrumento lleva
  `DEFAULT_EPSILON` como esa banda. Con `1e-6` sólo morían coincidentes; con `0,01` muere toda muestra a menos
  de 10 µm de su predecesora. El peor recorte medido es un paso de 7,47 µm sobre un flash de 0,3552 mm de
  radio (flecha ~2e-4 mm, todavía dentro de la cuerda de 0,001 mm).
  **Bandera para el verificador:** en `substitute-eagle/mask-top` se pierden las dos muestras de una arista de
  10 µm, una exactamente sobre la banda inclusiva. Área y polígonos no cambian, así que no se movió material,
  pero es la única baja que quita detalle a escala de feature y no un casi-duplicado; queda bajo el ojo de
  S11 («más grueso dejaría que una feature real se vuelva una decisión de redondeo»).
  **Deuda documental detectada:** `scripts/parity/README.md` afirma que `points` depende sólo de la tolerancia
  que el golden registra; ahora también depende de `DEFAULT_EPSILON` por la banda de dedup, que ningún golden
  guarda. Las dos mitades siguen coincidiendo porque construyen la política igual, pero el README quedó viejo.
- **L12 (verificación independiente del piso: pasa, con dos deudas).** `Risk: medium`, sin bloqueantes. Lo
  verificado por el verificador, no por el padre: el piso es el default y `TolerancePolicy::standard()` lo
  lleva; `cam-import::DEFAULT_TOLERANCE` es alias real y no una coincidencia; el re-pin cambia **sólo** cuatro
  valores de `points` y ningún área ni contorno; el mecanismo de `dedup_near` (`contour.rs:269-278`, banda
  inclusiva sobre la muestra conservada anterior) explica una baja y no un aumento, y ningún artefacto lo
  contradice; la pérdida de dos muestras de una arista de 10 µm en `substitute-eagle/mask-top` es un caso de
  borde **aceptable** bajo S11 tal como está escrita (un detalle exactamente en el piso no es precisión por
  debajo del piso), y el área decide que no se movió material.
  **Deuda 1, la grande: S11 no está barrido.** El verificador inventarió las construcciones de política del
  workspace y clasificó los literales por debajo de 0,01 mm en `cam-geom`: un candidato geométrico claro
  (`edit.rs:18`, `ENDPOINT_EPSILON = 1.0e-9`, tolerancia de snap de extremos), un clamp que no hace cumplir el
  piso (`offset.rs:158`, `chord.max(1.0e-6)`), tres discutibles y ~40 que son ruido numérico legítimo
  (`PROBE_STEP`, `PROBE_FLOOR`, `FRACTION_EPSILON`, guardas `1e-12`). Fuera del kernel hay sitios reales por
  debajo del piso: `cam-import/src/svg.rs` (`POINT_EPSILON = 1e-9`), `cam-ops/src/isolation.rs:547,566`,
  `cam-cli isolate/ncc` (`uniform(1e-6)`), `cam-ui` comparaciones de centro de vista. El piso **no** es
  decorativo: los caminos de importación, UI, CLI y ops lo usan; pero «todo literal geométrico del kernel está
  en o por encima del piso» todavía es falso.
  **Deuda 2:** `scripts/parity/README.md` sigue afirmando que `points` depende sólo de la tolerancia que el
  golden registra, cuando ahora también depende de `DEFAULT_EPSILON` por la banda de dedup.
  **Estado de esta ficha:** el piso de una centésima está entregado; S5(a) —la importación de la placa por el
  camino de la app— **no** puede cumplirse hasta que la [tarea 120](120-bottom-layers-refused.md) arregle
  `bottom` y `silk-bottom`, y S5(b) —las capas con arcos— sigue esperando a la [115](115-kernel-tangent-composition.md).
- **L13 (reconciliación de superficies: una sola lista, y `offset.rs` se queda).** La ficha tenía dos listas de
  superficies que no coincidían: una sin rótulo después de `Estado:` y `## Surfaces`, y la única diferencia era
  `src-tauri/crates/cam-geom/src/offset.rs`, presente sólo en la segunda. Se borró la lista sin rótulo (12 líneas)
  y `## Surfaces` queda como la única lista, con `offset.rs` adentro: el clamp de `offset.rs` es un sitio del piso
  que L12 inventarió y que la [tarea 121](121-tolerance-floor-sweep.md) barrió, así que la unión es la lista
  correcta y no un agregado. El rótulo se queda en `## Surfaces` y no pasa a `## Allowed edit surfaces` porque
  `scripts/check-records.sh` exige el nombre exacto `## Surfaces`.
- **L14 (las `S#` que citan L11 y L12 son de la 117, no de esta ficha).** Esta ficha define S1–S6 y no define
  S11 ni S13. L11 cita «117 S13» y L12 cita «S11»; las dos son specs de la
  [tarea 117](117-arc-tolerance-procedure.md): 117 S11 es el mandato del owner que fija el piso en 0,01 mm
  («vamos a adoptar como toleracia mas estrica debe ser 1 centesima, asi que si hay que cambiar lo que sea, se
  cambia») y 117 S13 separa la tolerancia de comparación de la resolución de cálculo. Lo que esta ficha toma de
  ellas es exactamente eso: el piso es de comparación y `DEFAULT_RESOLUTION` no se mueve. No se renumera nada acá
  y no se inventa un S7–S11 propio.
- **L15 (contradicción registrada y no resuelta: el piso está en el árbol y S4 lo prohíbe).** S4 prohíbe «subir la
  tolerancia»; `DEFAULT_EPSILON` es hoy `0.01` (`src-tauri/crates/cam-geom/src/tolerance.rs:85`, y `:83` lo
  atribuye a «task 118 T2»), o sea que el árbol hace exactamente lo que la spec prohíbe y ninguna entrada de esta
  ficha lo reconcilia. Lo único que el owner dijo **acá** sobre el piso es S1/L1, verbatim: «Desbloquea los
  arcos, el piso de una centésima y el cobre perdido de una vez» — nombra el piso como objetivo, no decide que S4
  ceda. El mandato que sí autoriza cambiar lo que haga falta está en 117 S11, que esta ficha no cita (L14).
  **No se inventa una decisión:** queda escrito que el piso está en el árbol sin decisión registrada en esta ficha
  que lo autorice, y si S4 lleva una excepción para el piso es decisión del owner, no del writer ni del padre.
- **L16 (re-cita: qué ancla de código se pudo re-establecer y qué no).** Todas las citas por número de línea de
  L3, L4, L5 y L12 quedaron viejas contra HEAD. Re-leídas una por una, éstas son las anclas que hoy sostienen lo
  mismo:
  - L3, el multiplicador `*3` de la guarda de corte (`boolean.rs:537`) → `SLIVER_GUARD` en `boolean.rs:119`,
    aplicado en `interior_fraction` (`:727-731`).
  - L4, la guarda contra el camino vacío (`boolean.rs:1031`, `4463324`) → `filter_valid_snaps` (`:1397`) y su
    `let Some(drop_idx) = … else { return current; }` (`:1434-1436`).
  - L5, la guarda de `interior_fraction` (`:524-539`, `:537-539`) → `:712-731`; `coincidence_band` (`:96-98`) →
    `:180-181`; `dedup` (`:552`) → `:742-754`; la banda de sonda en `enclosed_by` (`:853`, `:1640`) → `:1056` y
    `:2167`; la soldadura en `assemble` (`:889`) → `:1195-1197`; `clockwise_next[end] = end` (`:944-949`) →
    `:1235-1243`; el censo de grado del reintento (`:2145`) → `vertex_census` (`:302`) usado en `:2768`; las
    guardas de reescritura (`:2198`, `:2234`) → `:2828-2832` y `:2868`, que L7 ya había pasado a identidad
    exacta; `join_limit` (`:2177`) → `:2807`; `drop_doubled_edges` (`:2831`) → `:3642-3646`.
  - L12, `contour.rs:269-278` sigue siendo el sitio correcto; `edit.rs:18` ya no es una cita válida (no hay
    `ENDPOINT_EPSILON` en `cam-geom/src/`); el clamp de `offset.rs:158` → `:164-167`
    (`chord.max(DEFAULT_CHORD)`); `svg.rs` `POINT_EPSILON` → `:74`, alias de `cam_geom::DEFAULT_EPSILON`;
    `isolation.rs:547,566` → `:556,575` (`TolerancePolicy::default()`).

  Las anclas de arriba se ubicaron **por contenido**, no por línea: ningún número viejo se pudo reubicar por sí
  mismo, y por eso queda el número nuevo al lado de cada una en vez de reemplazar al anterior en su entrada. Lo
  que no se pudo re-establecer queda dicho donde corresponde y no se completa por parecido.
- **L17 (los dos bloqueos de S5 se movieron, y los dos miden hoy a favor).** S5(a) esperaba a la
  [tarea 120](120-bottom-layers-refused.md), que está `delivered` (`8582f7b`): las siete capas de `kicad-2l-simple`
  figuran `parsed` en `fixtures/corpus/kicad-2l-simple/parity.json` (`bottom` 64 polígonos, `silk-bottom` 347,
  `top` 35) y el camino de la app tiene su test,
  `a_corpus_board_imports_through_the_folder_import_at_the_floor`
  (`src-tauri/crates/cam-import/tests/folder.rs:724`), medido en verde por 120 L7 (172,22 s). S5(b) esperaba a la
  [tarea 115](115-kernel-tangent-composition.md), que está `parked (merged into 118)`: no es un tercero que pueda
  desbloquear nada, y el instrumento ya contesta que los dos sobres se componen
  (`kicad-4l-pours/outline` 2 polígonos / 156 puntos y `substitute-eagle/outline` 2 / 358, los dos `parsed` en sus
  `parity.json`). S5 se reescribe con esto; no se re-mide nada nuevo acá.
  **Contradicción en otra ficha, no tocada desde acá:** la cabecera de la 115 todavía dice que
  `substitute-eagle/outline` «sigue `refused`», contra los `parity.json` de HEAD que lo dan `parsed`.
- **L18 (la fila de T2 tiene commit; las otras dos `—` a propósito).** L7 atribuye a T2 «el arreglo que sí entra,
  `d0d6c2e`», y esa fila pasa a llevar `d0d6c2e` (verificado: existe y es ancestro de HEAD). T1 y T3 quedan en
  `—` porque ninguna entrada les atribuye un commit: L5 mide T1 sin nombrar uno y el re-pin de L11 tampoco. El
  `—` de esas dos filas es deliberado y no un olvido.
- **L19 (dos residuales dejan de serlo, y una deuda más que también cerró).** (a) El «no hay sonda» de L10 está
  resuelto por la [tarea 120](120-bottom-layers-refused.md) (`delivered`, `8582f7b`): L9/L10 de esa ficha registran
  la decisión (`unclassified_nobody_carries`) y `src-tauri/crates/cam-geom/tests/boolean_near_tangent_cap.rs` ya no
  lleva `#[ignore]` — su cabecera lo dice: «This was an ignored witness and it is a solved case now».
  (b) La «deuda 2» de L12 está resuelta: `scripts/parity/README.md` documenta hoy los **dos** números de los que
  depende `points` (la cuerda registrada y la banda de dedup, que es `DEFAULT_EPSILON`), con el re-pin de T3
  nombrado. (c) No listado y también cerrado: la «deuda 1» de L12 —S11 sin barrer— la entregó la
  [tarea 121](121-tolerance-floor-sweep.md) (`delivered`, `7997b71`, 68 filas inventariadas y las 8 que violaban el
  piso subidas), y los sitios que L12 nombraba ya no son lo que L12 dice: `edit.rs:18` no es una tolerancia
  geométrica (121 L5) y no hay `ENDPOINT_EPSILON` en el árbol, el clamp de `offset.rs` sube a `DEFAULT_CHORD`
  (`:164-167`), `svg.rs` `POINT_EPSILON` es alias de `DEFAULT_EPSILON` (`:74`), `isolation.rs` usa
  `TolerancePolicy::default()` (`:556,575`) y `cam-cli` también, después de haber estado en `uniform(1.0e-6)`
  (`isolate.rs:186`, `ncc.rs:169`).
- **L20 (decisión del owner, verbatim, y con ella S4 deja de contradecir el árbol).** L15 dejó registrada la
  contradicción y explícitamente sin resolver: el piso está en el árbol y S4 prohibía «subir la tolerancia».
  El owner dio ahora el argumento que lo autoriza, en sus palabras:

  > ese valor de resolucion maxima lo decidi yo porque las maquinas que van a mecanizar las pcbs no tienen una precision mayor de 0,05 mm

  **Lo que esa frase resuelve.** El piso es una decisión del owner y su argumento es la **capacidad de la
  máquina**: una fresadora de PCB de escritorio no sostiene mejor que `0,05` mm, así que una tolerancia de
  comparación de `0,01` mm es **5× más fina que la máquina** y no puede descartar exactitud que la máquina
  hubiera podido mantener. Eso no es «subir la tolerancia para tapar un caso» —el modo de falla que S4
  prohíbe—: es fijar el número contra lo que la máquina puede repetir, y el número es **más fino**, no más
  flojo, que la máquina. La prohibición y la decisión no se oponen porque apuntan a cosas distintas: una
  prohíbe mover la tolerancia **para que un caso concreto pase**, la otra fija la tolerancia **para que el
  kernel no persiga precisión que la pieza no puede tener**.
  **Qué cambia en la ficha y qué no.** Se reescribe sólo S4, que ahora lleva la excepción explícita con su
  referencia a esta entrada, y conserva sus otras prohibiciones (atrapar el error y devolver geometría
  degradada, aplanar arcos para esquivar el caso, special-casear un valor concreto) y su exigencia de explicar
  todo cambio en lo que se conserva. Ninguna otra `S#` se toca y **no se mueve ningún valor**: el piso sigue
  siendo `DEFAULT_EPSILON = DEFAULT_CHORD = 0,01` en `src-tauri/crates/cam-geom/src/tolerance.rs` y
  `DEFAULT_RESOLUTION` sigue en `1.0e-6` (117 S13). Lo único que se corrige en ese archivo es documentación:
  el comentario de `DEFAULT_RESOLUTION` decía «one micrometre» para `1.0e-6` mm, que es un **nanómetro** —el
  mismo error de mil que el comentario de `DEFAULT_EPSILON` ya corregía en `:83-84`—, y el mismo error en la
  descripción de `numerical()`, que llamaba «micrometre» a la resolución del kernel; la justificación que
  rodea a los dos sigue siendo cierta con nanómetro (tres décadas sobre el ruido de `1.0e-9` mm, y `47×` más
  fino que la característica de 47 nm) y no lo sería con micrómetro. La decisión autorizante de 117 S11 queda
  citada desde la [tarea 117](117-arc-tolerance-procedure.md) L30, que no se reabre.
- **L21 (Step 0: lo que esta ficha todavía debe, medido contra `f425407` antes de planear nada).** Cinco
  unidades de este árbol ya se habían caído al medirlas (T14, S2 de la 115, T4, T5(d), T6), así que esta vez
  se mide primero y no se escribe código. Árbol limpio, `HEAD f425407`; las únicas escrituras son entradas de
  log. Comandos corridos enteros, en el orden en que aparecen abajo.

  | fila                 | veredicto                                            | qué lo decide                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
  | -------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | **S1**               | **met**                                              | La decisión del owner está verbatim en S1 y en L1, y la unificación ocurrió: la 115 está `parked (merged into 118)` en el INDEX y el piso se entregó acá (`ce16098`).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
  | **S2(a)** tolerancia | **superseded** (entregable cumplido, premisa muerta) | El rechazo **ya no se reproduce** en HEAD: `cargo test -p cam-geom --test arrangement_closure --test floor` da **6 verdes en 5,86 s + 0,12 s**, y `cargo test -p cam-import --test folder a_corpus_board_imports_through_the_folder_import_at_the_floor` da **1 verde, 8 archivos, 55,89 s de import, ninguna capa salteada** — o sea las cuatro capas de L2 ya no se rechazan. Las rebanadas existen y son la reproducción (RED de T2 en `51be2d9`, hoy PRESERVE).                                                                                                                                                                                                                                                                                                                         |
  | **S2(b)** arcos      | **superseded**                                       | Tampoco se reproduce: los dos sobres están `parsed` en sus `parity.json` y `./scripts/parity/run.sh` cierra en verde. No hay en el árbol un test rápido que reproduzca _el rechazo_ por arcos porque no hay rechazo que reproducir; la clase quedó cubierta por los testigos de la 115 (`boolean_near_tangent_cap.rs` sin `#[ignore]`, L19) y no por un test de esta ficha.                                                                                                                                                                                                                                                                                                                                                                                                                 |
  | **S3**               | **met** (con ancla histórica)                        | El nombre y el caso mínimo están: L5 nombró la decisión, y el caso sobrevive como `floor.rs::a_crossing_twenty_five_microns_from_a_piece_end_is_still_a_cut`, verde en 0,12 s. El objeto del diagnóstico **cambió de forma** y S3 lo dice: `interior_fraction` ya no lleva la guarda `3ε` sino `sliver = numerical.epsilon * SLIVER_GUARD` (`boolean.rs:727`, con `numerical` en `:711` y las preguntas numéricas en `:715-721`), `SLIVER_GUARD` sigue en `:119` y `coincidence_band` en `:180-181`; `grep -rn "let tolerance = tolerance" src-tauri/crates/cam-geom/src/` no devuelve nada. El desacople lo hizo `7997b71` (121), posterior a L5.                                                                                                                                          |
  | **S4**               | **met**                                              | L20 existe y lleva la decisión del owner verbatim; S4 lleva escrita la excepción con su referencia a L20. En el árbol `DEFAULT_EPSILON` (`tolerance.rs:85`) y `DEFAULT_CHORD` (`:100`) valen `0.01`, `DEFAULT_RESOLUTION` (`:118`) sigue en `1.0e-6`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
  | **S5(a)**            | **met**                                              | Medido, no citado: el test de la app corre verde en HEAD (arriba: 8 archivos, 55,89 s, sin `skipped`) y las siete capas figuran `parsed` en `fixtures/corpus/kicad-2l-simple/parity.json`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
  | **S5(b)**            | **met**                                              | `kicad-4l-pours/outline` 2 polígonos / 156 puntos / 16790,592263578284 mm² y `substitute-eagle/outline` 2 / 358 / 13410,711935235562, los dos `parsed` en HEAD y los dos dentro de la corrida verde de paridad.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
  | **S5(c)**            | **met, con un límite dicho**                         | El diferencial que la sostiene es de una sola vez y está en L11/L12: el re-pin (`ce16098`) movió **sólo cuatro valores de `points`** (13649→13639, 2094→2092, 472→468, 22603→22601) y ningún área ni polígono, sobre los 54 artefactos. Los pliegues **se cuentan y se reportan**: el instrumento imprime `folded` (`scripts/parity/measure/src/main.rs`) y esta corrida midió tres artefactos con pliegues — `kicad-2l-simple/bottom` 87, `kicad-2l-simple/top` 79, `kicad-4l-pours/silk-top` 6 — sin pinearlo, por diseño. **Límite:** no hay instrumento permanente que compare el piso contra otra tolerancia sobre el corpus entero (el medidor construye `standard()` y sólo éso); lo que hay es el diferencial de una vez más el test por rebanada, que exige área igual a 1e-9 mm². |
  | **S5(d)**            | **NOT MET**                                          | `cargo test --workspace --exclude cam-ui --exclude cam-desktop` en HEAD: **rojo**, 18 m 04 s, dos fallas en `cam-model`: `a_cost_record_exactly_on_the_tolerance_still_loads` (`document.rs:2035`) y `a_cost_record_exactly_on_the_tolerance_against_the_derivation_still_loads` (`:2296`), «the record sits on the tolerance, not past it: 0.26». Causa exacta: el fixture hace `0.25 + DEFAULT_TOLERANCE` y afirma `                                                                                                                                                                                                                                                                                                                                                                      | x − 0.25 | ≤ DEFAULT_TOLERANCE`; con `1e-6`la suma era exacta, con`0.01`da`0.010000000000000009`, así que falla la **precondición del test**, no la regla del producto (`NESTING_COST_FRACTION_TOLERANCE = cam_geom::DEFAULT_TOLERANCE`, `cam-model/src/lib.rs:1797`, comparación inclusiva en `:1856`, promesa en `:1786-1795`, todo intacto). `./scripts/parity/run.sh`: **verde**, 54 artefactos comparados (38 `parsed`, 0 `skipped`, 16 no parseados), «the corpus matches its goldens», 1 m 37 s. El tercer comando, `cargo test --manifest-path src-tauri/Cargo.toml`, **no se corrió entero** porque incluye `cam-ui`y`cam-desktop`como miembros y arrastra las mismas dos fallas de`cam-model`; el re-pin sí fue **una sola vez** y con viejo y nuevo al lado (`ce16098`: las cuatro filas de arriba, ningún área movida). |
  | **S6**               | **moot**                                             | La condición de parada que S6 protege —entregar el diagnóstico y abrir el arreglo aparte— nunca hizo falta: diagnóstico y arreglo entraron en el mismo corte y el árbol no quedó con una capa verde rechazada. Medido: ninguna capa de `kicad-2l-simple` se saltea y la placa entera importa en 55,89 s, muy por debajo de los dos minutos que S6 llama defecto.                                                                                                                                                                                                                                                                                                                                                                                                                            |
  | **T1**               | **entregado** (commit `—`, por L18)                  | S2 y S3 en sustancia: L5 nombra la decisión con su caso mínimo y las rebanadas están en `arrangement_closure.rs` (fueron sus witnesses `#[ignore]`, hoy verdes).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
  | **T2**               | **met**                                              | `d0d6c2e` verificado como ancestro de HEAD; el cierre lo completan `8582f7b` (120) y `7997b71` (121), y el resultado se mide arriba: seis verdes rápidos, placa importada, paridad verde.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
  | **T3**               | **NOT MET**                                          | De sus cuatro partes, dos: el corpus y el piso están medidos y el re-pin fue uno solo con viejo/nuevo al lado (**hecho**), pero (a) S5(d) no está verde por las dos fallas de `cam-model` y (b) la ficha sigue `Estado: open` con la fila del INDEX en `416a80a` cuando el documento cambió por última vez en `f0e6a4c`, y no hay verificación independiente del estado final —L12 verificó el piso, no la ficha—.                                                                                                                                                                                                                                                                                                                                                                          |

  **Lo que esta ficha todavía debe.** Una sola unidad, y no es ésta: las dos pruebas de `cam-model` que la
  mudanza del piso rompió. El resto de S1–S6 está cumplido o medido como muerto. La unidad es acotada y
  tiene una pregunta que no es de estilo: `src-tauri/crates/cam-model/tests/document.rs:2035` y `:2296`
  afirman que una fracción **exactamente** a una tolerancia de la derivada carga, y con `0.01` esa suma deja
  de ser exacta en binario (`0.25 + 0.01 − 0.25 = 0.010000000000000009`), así que lo que falla es la
  aritmética del fixture y no el chequeo. Quien la tome decide una de dos, y la decisión decide qué se
  corrige: si la inclusividad en el borde **debe** sobrevivir al piso —el comentario del módulo
  (`cam-model/src/lib.rs:1786-1795`) la promete y el chequeo (`:1856`) la implementa tal cual—, el chequeo
  necesita un margen de redondeo y los dos tests quedan como están; si no debe sobrevivir, lo que está mal
  son los dos tests **y** esa promesa. Ninguna de las dos es una decisión del writer ni del padre, y
  `cam-model` no está en `## Surfaces`, así que la unidad se abre aparte y no se cuela por esta ficha.
  Aparte de eso, la ficha no debe nada más: `Estado:` y la fila del INDEX quedan como están porque el cierre
  lo secuencia el padre, y la verificación independiente se pide sobre el árbol que salga de esa unidad.
- **L22 (la unidad de `cam-model`: el veredicto es (i), el producto tiene razón y el test no).** Medido primero,
  como L21 pide, contra `f425407`: `cargo test -p cam-model --test document exactly_on_the_tolerance` da
  **0 verdes / 2 rojos** y las dos precondiciones revientan —`the utilisation sits exactly on the tolerance:
  0.26` en `document.rs:2035` y `the record sits on the tolerance, not past it: 0.26` en `:2296`—, que es
  exactamente L21/S5(d).
  **La promesa del producto, verbatim** (`cam-model/src/lib.rs:1786-1795`): «Utilisation and waste are
  dimensionless fractions, so this is an absolute tolerance, and the comparison is inclusive: a fraction
  exactly the tolerance away from the one the document derives still loads.», implementada tal cual como
  `(recorded - derived).abs() > NESTING_COST_FRACTION_TOLERANCE` (`:1856`).
  **Por qué (i) y no (ii).** El borde **sí** es alcanzable exactamente en `f64`, así que la inclusividad no es
  vacía: en un documento que no colocó nada la derivación es `0.0` y un `0.01` registrado queda **exactamente**
  `DEFAULT_TOLERANCE` de distancia (`0.01 - 0.0 == DEFAULT_TOLERANCE`, afirmado como igualdad en el test).
  Lo que es cierto es lo otro: en una derivación de `0,25` el borde **no es representable** —`0.25 + 0.01`
  redondea a `0.26000000000000000888178419700125`, distancia `0.010000000000000009`, un paso de redondeo
  **más allá** de la tolerancia—, o sea que el test pedía una igualdad que ningún `f64` de esa vecindad puede
  dar. Descartada también (iii): `:1856` hace lo que la promesa dice, no lo contrario.
  **El arreglo, sólo en el test** (`cam-model/src/lib.rs` queda con **diff cero**, ningún comentario cambió
  porque nada de lo que dice es falso): el test 1 construye el borde sobre la derivación que sí lo aguanta
  —nada colocado ⇒ `0.0` derivado—, afirma la igualdad exacta `utilisation - 0.0 == tolerance` y exige el
  rechazo del **siguiente** `f64` por encima (helper `next_above`, con `f64::from_bits(bits + 1)` porque
  `f64::next_up` es posterior al MSRV del workspace, `1.80`); el test 2 mide la otra fracción contra una
  medición real: la placa exactamente cubierta (hoja de `500 × 100`) deriva utilización `1.0` y desperdicio
  `0.0`, así que un desperdicio registrado igual a la tolerancia está exactamente en el borde y su siguiente
  `f64` se rechaza. Los dos comentarios dicen por qué una derivación de un cuarto no puede llevar el borde,
  en vez de comparar con un margen sin decirlo.
  **Prueba de que sigue mordiendo.** Mutado localmente `>` → `>=` en `lib.rs:1856` (una sola ocurrencia) y
  restaurado después: los dos tests fallan —
  `NestingCostFractionMismatch { field: "utilisation", recorded: 0.01, derived: 0.0, tolerance: 0.01 }` y su
  gemelo con `field: "waste"`—, o sea que quitar la inclusividad no pasa inadvertido.
  **Medición.** `cargo test -p cam-model`: **verde**, 76 + 4 tests, 0 rojos. `cargo test --workspace
  --exclude cam-ui --exclude cam-desktop`: **rojo**, pero ya **no** por `cam-model` y **no** en verde: el
  único rojo es `cam-ops --test ncc envelope_covers_non_copper_area_on_corpus_layers` (`ncc.rs:212`,
  «expected to verify E4.1 envelope coverage on at least one corpus board boundary», o sea `checked == 0`),
  determinista también aislado (`cargo test -p cam-ops --test ncc
  envelope_covers_non_copper_area_on_corpus_layers`: 1 rojo en 0,47 s). **Es previo y estaba tapado:** la
  corrida de HEAD de L21 aborta en `cam-model`, que se compila y corre **antes** que `cam-ops`, así que nunca
  llegó a ese binario; corrida entera con `--no-fail-fast`, los totales son **1222 verdes / 1 rojo / 17
  ignorados sobre 129 binarios en 17 m 44 s**, y el único rojo es ése. Ninguna fuente que ese test compile
  difiere de HEAD (`git diff` toca sólo `cam-model/tests/document.rs` y esta ficha), y `cam-ops` no está en
  las superficies de esta unidad. **S5(d) queda así:** los dos bloqueos de `cam-model` están resueltos y el
  rojo que queda es uno previo de `cam-ops` que la corrida de L21 no llegó a ejecutar.
- **L23 (el rojo de `cam-ops` que quedó en L22: el veredicto es (c) — el test era vacuo, y su premisa nunca fue
  una placa).** Medido primero, como L21 pide. `cargo test -p cam-ops --test ncc
  envelope_covers_non_copper_area_on_corpus_layers` en HEAD: **0 verdes / 1 rojo**, 0,56 s, `ncc.rs:212`,
  `checked == 0`. Instrumentado el selector, lo que hace hoy es esto: `kicad-2l-simple/outline.gbr` compone
  **2 contornos** y una región de **11,219 mm²** (610,907 y −599,688 mm²); `substitute-altium` **2** y
  **189,646** (14 494,924 y −14 305,278); `kicad-4l-pours` **2** y **37,513** (8 414,052 y −8 376,540);
  `kicad-large-pours` **2** y **51,814**; `substitute-easyeda` **2** y **73,433**; `substitute-eagle`
  **no compone** («the arrangement revisits a piece, so its pieces cannot be chained closed»). La causa no es
  el sobre: el `outline` del corpus es un **trazo de perfil**, no una placa rellena —el borde se dibuja con
  apertura circular de `0,1` mm (KiCad) o `0,2032`–`0,381` mm (sustitutos), así que la imagen compuesta es la
  **banda** que barrió esa apertura: un anillo de `perímetro × apertura`— y el test colocaba el cobre en la
  **media de los vértices** de un contorno, punto que en un anillo cae en el agujero, nunca en el material. De
  ahí `checked == 0`: no es que el producto dejara de producir el borde, es que el test nunca comprobó una
  placa.
  **Cuándo se fue a cero, con evidencia.** El test no cambió desde `8d0ad9d` (2026-11-21, `git blame` de las
  215 líneas del cuerpo: todas de ese commit, salvo el `join` de `59b55dc`) y el corpus tampoco
  (`git log -- fixtures/corpus/*/outline.gbr` → sólo `1e7cb07`). Corrido el **mismo test** en copias del
  árbol viejo: en `8d0ad9d` **verde**, y el instrumentado muestra cómo pasaba — `kicad-2l-simple` componía
  **8 contornos** con **10,261 mm²** y `substitute-eagle` **20** con **37,718 mm²**: con los arcos `G75`
  todavía sin devolver, el perfil se leía como una serie de **dashes desconectados**, y el cobre caía dentro de
  **un dash** (`mean (141.75, -94.25) contains=true`) cuya área era la de una franja de 10 mm², no la de una
  placa. Bisectado: en `d92418e` (2026-11-30, padre de `80768c5`) **sigue verde con los mismos 8 / 20
  contornos**; en `80768c5` —_feat(cam-gerber): return the arc stroke to the reader_, 2026-12-01, la entrega
  de arcos de la 115— **rojo**, porque los 20 arcos `G75` del perfil cierran el `outline` en una banda continua
  (2 contornos) y ya no queda dash donde meter el cobre. O sea: el rojo lo destapó el arco, pero el test
  pasaba **por accidente desde que se escribió**; su `checked >= 1` nunca verificó una placa. Es (c), con el
  mecanismo de (a): cambió la _interpretación_ del corpus, no el corpus.
  **El arreglo, sólo en el test** (`cam-ops/src` queda con **diff cero**, y también `cam-geom` y `cam-gerber`):
  nuevo `board_region_from_outline` deriva la placa del **contorno exterior** de la banda —el de mayor
  |área firmada|— y documenta por qué (la banda es material sólo en el borde: ningún punto interior de la placa
  está en ella, así que un cobre colocado ahí jamás solapa). El cobre sigue siendo sintético (`0,4 × 0,4` mm en
  el centro de la caja de la placa) para que el test siga siendo barato —**0,18 s** el test solo, **4,11 s** el
  binario entero—, y la aserción no cambia: `|área(envelope) − (área(placa) − área(placa ∩ cobre))| ≤ 1e-5 ·
  escala + 1e-3`. La lista de placas pasa de `[kicad-2l-simple, substitute-eagle, substitute-altium]` (donde
  sólo la primera «pasaba» y ninguna comprobaba nada) a las **cinco** que hoy componen un borde:
  `kicad-2l-simple`, `kicad-4l-pours`, `kicad-large-pours`, `substitute-altium`, `substitute-easyeda`. Ninguna
  puede faltar: cada paso que antes hacía `continue` ahora **rompe con el nombre de la placa y el motivo**, y el
  cierre son dos guardas —`!boards.is_empty()` y `checked == boards.len()`— más `checked >= 1`, así que
  `checked == 0` ya no puede pasar y una placa que deje de componer tampoco. `substitute-eagle` queda fuera con
  el motivo medido en el comentario: su banda de perfil se rechaza hoy —el defecto de esta misma ficha, visto
  por primera vez sobre geometría del corpus— y ésa es una unidad aparte, no algo que este test tape.
  **Prueba de que sigue mordiendo, con tres mutaciones locales y revertidas.** (i) Añadido
  `substitute-eagle` a la lista: rojo —
  `a corpus board boundary: "substitute-eagle: line 0: command 109: polarity could not be applied: edit
  refused: the arrangement revisits a piece, so its pieces cannot be chained closed; the batch refused the
  merge of commands 67 and 99"`. (ii) Lista vacía: rojo —
  `this check must name at least one corpus board: a guard that verifies nothing cannot fail`. (iii) En
  `cam-ops/src/ncc.rs`, `subtract_region` devolviendo el minuendo (el cobre unido deja de restarse): rojo —
  `kicad-2l-simple: envelope 610.9065039886189 expected 610.746503988619 (board 610.9065039886189 copper
  0.15999999999985448)`.
  **Medición.** `cargo test -p cam-ops`: **verde**, 142 verdes / 0 rojos / 4 ignorados sobre 12 binarios.
  `cargo test --workspace --exclude cam-ui --exclude cam-desktop --no-fail-fast`: **verde**, **1223 verdes / 0
  rojos / 17 ignorados sobre 129 binarios**, exit 0 —los 1222 + 1 de L22, ahora que este rojo cerró—;
  `rustfmt --check` limpio. **S5(d) queda VERDE:** ya no hay rojo previo que tape nada.
  **Risk:** el `outline` de `substitute-eagle` sigue rechazado por la composición («the arrangement revisits a
  piece»), o sea que el defecto que da nombre a esta ficha es todavía reproducible sobre geometría del corpus y
  ninguna otra placa lo ejercita; y la placa se deriva del contorno exterior de una banda de perfil, `0,05`–
  `0,19` mm más grande que la línea central del borde, así que este test verifica la identidad de área del
  sobre contra esa placa y no la semántica del borde del `outline`. Las dos cosas necesitan unidad propia.
- **L24 (la contradicción de L23: el que mentía era el helper, no el golden, y se corrige acá).** Step 0 otra
  vez: medir antes de escribir. Árbol `211f5c5`, el mismo árbol que el `0d6667b` del handoff (`9f0ad84` en los
  dos). Las únicas escrituras de esta entrada son el helper del test y este log.

  **Las dos cadenas, con línea.**
  - Paridad: `scripts/parity/run.sh:79` ejecuta `$TARGET/release/parity-measure`
    (`scripts/parity/measure/src/main.rs:25` `main`) → `:36` `measure_gerber(path)` → `:78`
    `cam_gerber::parse` → **`:100` `gerber.image_folding(cam_geom::TolerancePolicy::standard())`**; `points`
    sale de `:125` `tessellate(standard())`.
  - ncc: `src-tauri/crates/cam-ops/tests/ncc.rs:162` `envelope_covers_non_copper_area_on_corpus_layers` →
    `:193` `board_region_from_outline(board, tol)` → `:140` el helper → `:144` `cam_gerber::parse` →
    **`:145` `gerber.image(tol)`**, con `tol` en `:176`. En `0d6667b`/`211f5c5` ese `:176` era
    `TolerancePolicy::uniform(1.0e-6)`.

  **Dónde divergen: ni el lector ni el ensamblado.** `image` (`src-tauri/crates/cam-gerber/src/lib.rs:231`) y
  `image_folding` (`:246`) son los dos `self.compose(tolerance)`, y su doc (`:224-229`) dice que las tres
  devuelven la misma geometría para el mismo archivo; no hay pliegues de por medio (`folded = 0` en todas las
  corridas). La divergencia es **una sola: la política de tolerancia.** `standard()` lleva
  `epsilon = chord = 0,01` y `resolution = 1e-6` (`tolerance.rs:128-138`); `uniform(1e-6)` lleva
  `epsilon = chord = 1e-6` con el mismo `resolution` (`:144-154`) — o sea `epsilon` cuatro décadas **por
  debajo del piso de 0,01** que fijan 117 S11 y 118 S4.

  **Medición, el mismo archivo `fixtures/corpus/substitute-eagle/outline.gbr`** (instrumento desechable en
  `/tmp/w118-FtwTm5`, path-deps a `cam-geom` y `cam-gerber`, fuera del árbol; binario en
  `/tmp/w118-target/release/w118`):

  | política                        | `image` / `image_folding`                                      |
  | ------------------------------- | -------------------------------------------------------------- |
  | `standard()` (ε = 0,01)         | **OK** 2 contornos, 13410,711935235562 mm², 358 puntos, 0,04 s |
  | `uniform(0,01)`                 | idéntico al anterior (2 / 13410,711935235562 / 358)            |
  | `uniform(1e-6)`                 | **RECHAZADA**, `command 109 … revisits a piece`                |
  | `standard().with_epsilon(1e-6)` | **RECHAZADA**, el mismo mensaje                                |
  | `standard().with_chord(1e-6)`   | **OK** 2 / 13410,711935235562 / **6043** puntos, sin rechazo   |

  Las tres filas que rechazan traen el mensaje completo: `line 0: command 109: polarity could not be applied:
  edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed; the batch refused
  the merge of commands 67 and 99`. Eso separa las tres cosas: **el eje que decide es `epsilon`**, el lector no
  interviene (`image` y `image_folding` coinciden hasta en el rechazo) y la cuerda sólo mueve `points` (358
  contra 6043) sin rechazar nunca. El golden tiene razón: a la política que el producto construye el archivo
  compone, y su número pineado (2 / 13410,711935235562 / 358) es exactamente lo medido.

  **El umbral del rechazo, barrido con la misma política (`standard().with_epsilon`) y el mismo archivo:**
  rechaza a `1e-6`, `1,5e-6`, `2e-6`, `3e-6`, `3,5e-6`, `3,9e-6`, `4e-6`, `4,1e-6`, `4,5e-6`, `4,51e-6`,
  `4,55e-6`, `4,6e-6`, `4,64e-6`, `4,65e-6`, `4,655e-6`, `4,66e-6`, `4,665e-6`, `4,669e-6` y `4,67e-6`, y
  compone desde `4,7e-6` hasta `0,01` inclusive: un acantilado en ε ≈ `4,68e-6` mm, cuatro órdenes por debajo
  del piso, no una propiedad del sobre.

  **Veredicto: el helper estaba mal y el golden no.** (a) La política que el test construía no es la que
  ningún camino del producto construye: `cam-gerber`, `cam-import`, `cam-ops`, `cam-cli` y el medidor de
  paridad llevan `standard()`/`default()`, y `uniform(1e-6)` es el literal sub-piso que la
  [tarea 121](121-tolerance-floor-sweep.md) sacó de `cam-cli` (L19) y que quedó en este test. (b) 117 S11 fija
  que nada en el kernel compare más fino que `0,01`, así que el rechazo a ε ≤ `4,67e-6` es la respuesta a una
  entrada que el kernel no está obligado a soportar: el mensaje es real, lo falso es que hable del corpus.
  (c) Lo que L23 excluyó con ese rechazo no era el defecto de esta ficha: a la política con la que la ficha se
  cerró (`ce16098`, `d0d6c2e`, L21) el sobre compone, así que «el defecto que da nombre a esta ficha es
  todavía reproducible sobre geometría del corpus» queda **falso medido**, y la última oración de L23 se
  corrige acá. De L23 sobrevive su `Risk` segunda mitad (la placa es el contorno exterior de una banda de
  perfil), que este cambio no toca.

  **La corrección, sólo en el test** (`cam-ops/src`, `cam-geom/src` y `cam-gerber/src` con **diff cero**;
  ningún golden ni fixture tocado, ningún re-pin): `ncc.rs:176` pasa de `uniform(1.0e-6)` a
  `TolerancePolicy::standard()` —la política que construye el medidor de paridad y la que lleva la app, no un
  literal del test— con el porqué medido en el comentario, y `substitute-eagle` entra en la lista de seis
  placas; el comentario de la ausencia («that refusal is task 118's own defect measured on corpus geometry
  (L23)») se reemplaza por la medición de arriba. El resto del test no cambia: la aserción de área, el cobre
  sintético y las guardas siguen como L23 las dejó.

  **Prueba de que sigue mordiendo, mutación local y revertida:** `ncc.rs:176` de vuelta a `uniform(1.0e-6)`,
  con `substitute-eagle` en la lista, da **rojo** con el mensaje exacto — `a corpus board boundary:
  "substitute-eagle: line 0: command 109: polarity could not be applied: edit refused: the arrangement
  revisits a piece, so its pieces cannot be chained closed; the batch refused the merge of commands 67 and
  99"`—, o sea que una placa nombrada que deje de componer sigue rompiendo en vez de saltearse.

  **Medición.** `cargo test -p cam-ops --test ncc`: **verde**, 14 verdes / 0 rojos / 4 ignorados, 4,24 s (el
  test solo, 0,41 s). `./scripts/parity/run.sh`: **verde**, «the corpus matches its goldens», 54 artefactos
  comparados (38 `parsed`, 0 `skipped`, 16 no parseados), con `substitute-eagle/outline` medido
  2 / 13410,711935235562 / 358, `folded` 0, 0,039 s. `rustfmt --check
  src-tauri/crates/cam-ops/tests/ncc.rs`: limpio.

  **La unidad que queda, si alguien la quiere abrir, y por qué no es ésta.** El rechazo sub-piso es
  reproducible y acotado: `fixtures/corpus/substitute-eagle/outline.gbr`, comando **109** (aplicación de
  polaridad de un lote), con el lote negándose a unir los comandos **67 y 99**, bajo
  `standard().with_epsilon(ε)` con ε ≤ `4,67e-6` mm. Es la misma familia que L9 —el camino de lectura y
  ensamblado de `cam-gerber` con la tolerancia estricta perdiendo cobre—, no el cierre del arrangement que da
  nombre a esta ficha, y ningún artefacto del corpus lo necesita: los goldens viven en el piso. No se arregla
  acá.

  **Risk:** el test ahora depende de que las seis placas compongan a `standard()` y no bajo una política
  propia, así que medir de nuevo por debajo del piso mostrará un rechazo que el producto no tiene; y el
  rechazo sub-piso de `substitute-eagle/outline` (comando 109, par 67/99, ε ≤ 4,67e-6) queda registrado sin
  unidad abierta, igual que el de L9.
- **L25 (cierre de T3: el verificador independiente devuelve `pass with follow-ups` sobre `5b6c557`, y esta
  entrada hace las tres correcciones documentales que pidió).** Árbol `5b6c557`, limpio, verificado por un
  verificador que no es el padre. Ninguna de las tres observaciones es un bloqueante técnico: son
  documentales, y las tres se corrigen acá o en la spec afectada, sin reescribir ninguna entrada anterior.

  **El registro del verificador, verbatim:**

  > S5(d) verde — `cargo test --workspace --exclude cam-ui --exclude cam-desktop --no-fail-fast`, exit 0,
  > 1223 verdes / 0 rojos / 17 ignorados sobre 129 binarios en 17 m 33 s — y `./scripts/parity/run.sh` verde
  > con 54 artefactos (38 `parsed`, 0 `skipped`, 16 no parseados); los dos rojos de `cam-model` y el de
  > `cam-ops` siguen mordiendo (mutados `>`→`>=` en `cam-model/src/lib.rs:1856` y la lista de placas vacía,
  > los tres rojos); el re-pin del piso es uno solo y con viejo/nuevo al lado (`ce16098`: 13649→13639,
  > 2094→2092, 472→468, 22603→22601); la placa importa por el camino de la app en 51,63 s sin capas salteadas
  > y los dos `outline` con arcos componen en vivo (2/156/16790,592263578284 y 2/358/13410,711935235562).
  > Veredicto: `pass with follow-ups` (tres correcciones documentales, ninguna bloqueante).

  **Veredicto por `S#`, confirmado por el verificador:**

  | fila      | veredicto                                                                                                                                                                                                                                                |
  | --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | **S1**    | **met**: la decisión del owner está verbatim en S1 y en L1, y la unificación ocurrió (la 115 cerró en sí misma, ver corrección 1).                                                                                                                       |
  | **S2**    | **met** como `superseded`: el entregable (la reproducción) existe y la premisa murió — las cuatro capas y los dos sobres ya no se rechazan.                                                                                                              |
  | **S3**    | **met**, con el ancla: `SLIVER_GUARD` (`boolean.rs:119`) sobre la banda numérica (`interior_fraction`, `:712-731`), `coincidence_band` (`:180-181`), y el caso mínimo sobrevive en `floor.rs`.                                                           |
  | **S4**    | **met**: L20 lleva la decisión del owner verbatim y S4 su excepción acotada; el piso está en el árbol y nada se movió por caso.                                                                                                                          |
  | **S5(a)** | **met**: la placa importa por el camino de la app en 51,63 s, sin capas salteadas, y las siete capas figuran `parsed`.                                                                                                                                   |
  | **S5(b)** | **met**: los dos `outline` con arcos componen en vivo, 2 / 156 / 16790,592263578284 y 2 / 358 / 13410,711935235562.                                                                                                                                      |
  | **S5(c)** | **met**: el re-pin es uno solo y con viejo/nuevo al lado, sólo cuatro valores de `points`, ningún área movida.                                                                                                                                           |
  | **S5(d)** | **met**: el workspace en verde (1223 / 0 / 17, 17 m 33 s) y la paridad en verde (54 artefactos, 38 `parsed`, 0 `skipped`).                                                                                                                               |
  | **S6**    | **moot**: la parada que protegía nunca hizo falta; el árbol no quedó con una capa verde rechazada.                                                                                                                                                       |
  | **T1**    | **delivered**, sin commit propio (L18): el diagnóstico y las rebanadas están en el árbol y verdes.                                                                                                                                                       |
  | **T2**    | **met**: `d0d6c2e`, completado por `8582f7b` y `7997b71`.                                                                                                                                                                                                |
  | **T3**    | **met**, y esta fila reemplaza el `NOT MET` que L21 dejó en `:392`: de sus cuatro partes las cuatro están — corpus y piso medidos, re-pin único con viejo/nuevo al lado, ficha e INDEX cerrados acá, y verificación independiente hecha sobre `5b6c557`. |

  **Corrección 1 — la 115 no está parqueada, y esta ficha nunca recibió sus unidades.** Tres lugares decían
  `parked (merged into 118)`: la cláusula de S5(b) en `:82`, L17 en `:324` y la fila de S1 del cuadro de L21 en
  `:380`. El árbol dice otra cosa: `odd/tasks/INDEX.md:115` es `delivered (T5 verified; T4 refuted, T6 already
  delivered)`, porque esta ficha no recibió sus tres unidades (T4, T5, T6) y T4/T6 cerraron en la 115. Lo que
  la spec necesitaba de la 115 —el barrido de arcos— llegó por la entrega de arcos de esa tarea (`80768c5`,
  nombrada en L23), no por este trabajo. La cláusula de S5(b) se reescribe en la spec; **L17 y la fila de L21
  no se tocan** y quedan cualificadas por esta entrada. Lo único que la cláusula de S5(b) quería decir sigue
  en pie: la 115 nunca fue un tercero que esta ficha pudiera desbloquear.

  **Corrección 2 — el commit que lleva el cambio de L24, y el árbol medido.** L24 dice «Árbol `211f5c5`», y
  `211f5c5` es el **padre**: el commit que lleva su cambio (el helper `board_region_from_outline` y
  `ncc.rs:176` con `TolerancePolicy::standard()`) es **`5b6c557`** —`git show --stat 5b6c557` nombra
  `src-tauri/crates/cam-ops/tests/ncc.rs` y este documento—, y es el mismo árbol sobre el que el verificador
  corrió y midió todo lo citado arriba.

  **Corrección 3 — por qué L21 no corrió `cargo test --manifest-path src-tauri/Cargo.toml`, y por qué su
  motivo escrito es falso.** L21 (`:386`) dice que ese comando «incluye `cam-ui` y `cam-desktop` como miembros
  y arrastra las mismas dos fallas de `cam-model`». El mecanismo no es ése. Medido acá:
  `cargo metadata --no-deps --format-version 1 --manifest-path src-tauri/Cargo.toml` devuelve
  `workspace_default_members` con **un solo** paquete, `camcraft`, de los 18 miembros del workspace; sin
  `--manifest-path`, desde la raíz, el mismo campo lista los 18. O sea que esa invocación **selecciona sólo el
  paquete `camcraft`** y no incluye los tests de `cam-ui` ni de `cam-desktop` (ni los de `cam-model`), y las
  pruebas de ese paquete corrieron en verde dentro de la corrida del workspace. El `no se corrió entero` de
  L21 sigue siendo cierto como hecho; lo que no es cierto es el motivo que escribió. L21 no se reescribe.

  **Lo que queda registrado y no se cierra ni se reclama.** Los dos hechos sub-piso siguen donde están, como
  hechos medidos y **sin unidad abierta**: la pérdida de un trazo con la tolerancia estricta (L9, `command 704`
  de `top.gbr` a ε = 1e-6) y el rechazo sub-piso de `substitute-eagle/outline` (L24, comando 109, par 67/99,
  ε ≲ 4,68e-6 mm). Los dos viven por debajo del piso de 0,01 mm que fijan 117 S11 y S4, ningún artefacto del
  corpus los necesita y ninguna `S#` de esta ficha los pide, así que no se cierran acá y esta ficha no los
  reclama. También sigue en pie la segunda mitad del `Risk` de L23 (la placa del test es el contorno exterior
  de una banda de perfil, `0,05`–`0,19` mm más grande que la línea central del borde): otro hecho registrado,
  tampoco una deuda de esta ficha.

  **Cierre.** T3 queda **met** y la ficha queda `delivered` en su `Estado:` y en la fila del INDEX, con
  `5b6c557` como último commit. El motivo, escrito para poder revertirlo: todas las `S#` están met,
  met-as-superseded o moot, T1–T3 están cerradas y el verificador independiente devolvió `pass with
  follow-ups` sin bloqueante, así que nada queda debido; lo que queda registrado es de otras unidades o vive
  por debajo del piso, y los dos hechos sub-piso nombrados arriba son la razón por la que alguien podría
  querer volver atrás esta fila. La fila de T3 en `## Tasks` se queda con `—` por la regla de L18: ningún
  commit lleva un cambio atribuido a T3, porque el commit de cierre es el de este documento y lo hace el padre
  después de esta entrada.

- **L26 (la fila de L25 queda revertida: los dos hechos sub-piso ahora se deben, se reproducen en tests rápidos, y cerrarlos es una decisión sobre el corpus).** Árbol `9c5b141`. Las únicas escrituras de esta entrada son el test nuevo, `src-tauri/crates/cam-geom/tests/fine_tolerance_composition.rs`, y este documento: `boolean.rs`, `cam-gerber/src/lib.rs` y todo golden y fixture quedan con **diff cero** y ningún re-pin. Las mediciones que se citan abajo se hicieron mutando `SLIVER_GUARD` y `COINCIDENCE_BAND` en el árbol, midiendo, y **revirtiendo la mutación**; el árbol no las conserva.

  **La decisión del owner, verbatim:** «arregla substitute-eagle/outline se rechaza a ε ≲ 4,68e-6, y un trazo se pierde a tolerancia estricta». Con ella los dos hechos que L25 dejó «registrados y no reclamados» dejan de ser de nadie: `substitute-eagle/outline` a ε ≲ 4,68e-6 (L24) y el trazo perdido de `kicad-2l-simple/top` a tolerancia estricta (L9) son ahora deudas reclamadas, y esta unidad las trabaja.

  **Reproducción 1 — `kicad-2l-simple/top.gbr`, rebanada de los primeros 705 comandos.** Comando 704, apertura 28, con `TolerancePolicy::standard().with_epsilon(1e-6)`: **137 contornos, 1 constructo saltado** —
  `a draw with aperture 28 at command 704: command 704: a stroke could not be assembled: edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed`
  — en 0,46 s. Con `standard()` los mismos comandos dan **138 contornos, 0 saltados**, mismo tiempo. Es el hecho de L9 (misma capa, mismo comando, mismo mensaje) llevado de 80 s a medio segundo con la técnica de rebanada de L5; la rebanada es prefijo de la capa y conserva aperturas y macros.
  **Reproducción 2 — `substitute-eagle/outline.gbr`, archivo entero (118 comandos).** Con `standard().with_epsilon(1e-6)`: **rechazado** —
  `line 0: command 109: polarity could not be applied: edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed; the batch refused the merge of commands 67 and 99`
  — en 0,06 s; a partir de ε = `4,7e-6` compone, que es el acantilado que L24 midió en ≈ `4,68e-6`. Con `standard()`: **2 contornos, `13410,711935235562` mm²**, 0,03 s. Es el hecho de L24, entero y en el mismo test.

  Las dos viven en `fine_tolerance_composition.rs` como las dos únicas `#[ignore]` del archivo (`the_strict_tolerance_loses_the_stroke_at_command_704`, `the_strict_tolerance_composes_substitute_eagles_outline`), con el mensaje exacto medido en su doc, y un tercer test verde al lado (`the_floor_composes_both_artefacts`) que fija la mitad que no debe moverse: al piso los dos artefactos siguen componiendo. Corridas con `--ignored`: **2 rojos**, los dos por la razón de arriba.

  **La decisión que tira la pieza, dos veces la misma y con línea.** `boolean.rs:727` — `let sliver = numerical.epsilon * SLIVER_GUARD;`, con `SLIVER_GUARD = 3.0` en `boolean.rs:119` — veta todo corte que dejaría una pieza de tres resoluciones o menos. (1) En `top` comando 704 el corte que partiría el borde superior del trazo en los vértices de la esquina de la imagen acumulada deja `2,827560e-6` mm, por debajo de los `3,0e-6` mm de la guarda: el corte no se hace, el `Coincident` de `push_fractions` no parte la arista (`:531-540`), la copia _más larga_ de esa arista se clasifica `Drop` como interior, se borran `2,83e-6` mm de cobre en cada esquina superior y las dos piezas laterales quedan a esa distancia de su unión — grado 1 y grado 3, y el rechazo. Con la guarda a una resolución aparecen los dos cortes (`(146.992149,-90.112124)->(146.992151828,-90.112124)` y `(147.192149,-90.112124)->(147.192146172,-90.112124)`, ambos `Reverse`), el grado 1 cae a cero y queda el **segundo** problema del mismo caso, abajo. (2) En `outline` es el mismo veto en otro corte: con `SLIVER_GUARD = 1.0` y nada más, el archivo entero **compone a ε = 1e-6** (2 contornos, el área del piso al `1e-9` mm²) en 30 ms. Con la guarda en 3 la disposición queda con exactamente dos extremos de grado 1, `4,700000e-6` mm aparte, en `(104.263553,-50.77)` y `(104.263548300,-50.77)`, y la ventana de la reparación por reintento (`boolean.rs:2807`, `max(epsilon, 4 * numerical)` = `4,0e-6` mm a ε = `1e-6`) los deja fuera por `0,7e-6` mm: **el acantilado de L24 no es un defecto de la ventana, es un corte vetado que la ventana sólo hace visible cuando ε baja del hueco que habría cerrado.**
  **Debajo de la reproducción 1 hay una tercera decisión, y es la que hace que el piso parezca limpio:** `cam-gerber/src/lib.rs:1956` — `if length > tolerance.epsilon` en `capsule` — no construye el cuerpo de ningún trazo más corto que la tolerancia de comparación. El trazo del comando 704 mide `7,520e-4` mm contra un piso de `0,01`, así que al piso se unen los dos casquetes y **nunca el cuerpo**; forzando el cuerpo (`length > 0.0`) el piso **rechaza el comando 704 con el mismo mensaje** que `1e-6`. O sea que el verde del piso en ese comando no es que la geometría cierre: es que se está borrando el cuerpo del trazo. Es un defecto del lector, no de ε fino, y la dirección de L9 (+3,0e-4 mm² al piso) no cambia: las dos tolerancias pierden cobre, cada una por su lado.

  **Unidad que hay que corregir de paso, porque es la que hace que estos hechos parezcan irrelevantes:** `1e-6` mm es **un nanómetro**, no un micrómetro. La resolución es 1 nm, `SLIVER_GUARD` son 3 nm, `COINCIDENCE_BAND` (`boolean.rs:110`) son 2 nm y los dos huecos medidos son **2,83 nm** y **4,7 nm**. Los comentarios de `boolean.rs` llaman «micrómetros» a `1e-6` mm (el mismo error de tres décadas que `tolerance.rs:84` ya registra para el viejo `DEFAULT_EPSILON`), y por eso `JOIN_LIMIT` se lee como si una ventana de 4 µm no pudiera unir nada real: la ventana son 4 nm y la característica más fina que el kernel tiene que separar son 47 nm (`4,7e-5` mm, tarea 115). No se reescriben esas entradas ni esos comentarios acá.

  **El arreglo, medido, y por qué no entra en esta unidad.** Las dos piezas se cierran moviendo dos constantes, y las dos mueven el corpus:
  - **`SLIVER_GUARD` 3 → 1** (lo que `outline` necesita; `top` sigue rojo): `./scripts/parity/run.sh --assume-known-timeouts` da **5 divergencias** — `kicad-2l-simple/silk-bottom` mueve su área `4,95e-7` mm² (`70,4373078688868` → `70,4373073739116`, `folded` 1) y `kicad-4l-pours/silk-bottom` pasa de `refused` a **`parsed`** (924 polígonos, 33 547 puntos, `2077,526885997215` mm²). Ningún artefacto pierde material, pero hay que re-pinear, y las reglas de esta unidad lo prohíben.
  - **`SLIVER_GUARD` 1 + `COINCIDENCE_BAND` 2 → 3** (lo que `top` necesita además, porque a 1 resolución la arista de la imagen y la del trazo siguen siendo dos aristas a `2,83e-6` mm): los dos testigos **pasan** (138 contornos, 0 saltados a las dos tolerancias; `outline` 2 contornos), y el corpus da **15 divergencias**: `kicad-2l-simple/bottom` pasa de `parsed` a **`refused` en el comando 5100** con `a surviving piece begins and ends at the same point` y pierde **`901,4134638034379` mm²**; `kicad-4l-pours/silk-bottom` y `substitute-easyeda/top` ganan `2077,5383796213055` y `556,5461158028471` mm²; `kicad-4l-pours/silk-top` mueve `6,93e-3` mm² y un punto. El precio es una capa de cobre entera de la placa más chica del corpus.
    S4 prohíbe mover la tolerancia para que un caso pase, las reglas de esta unidad prohíben re-pinear y prohíben mover un golden, y las dos cosas de arriba son exactamente eso. **Parada y reporte:** los dos hechos quedan reproducidos, nombrados y medidos, y su cierre es una decisión de re-pin y de bandas por encima de esta unidad. No se entrega un arreglo a medias: dejar `SLIVER_GUARD` en 1 sin re-pin deja el gate de paridad rojo, y el árbol no se deja así.

  **La fila que la decisión del owner revierte, y la reapertura que implica.** La fila a revertir era ésta, como avisaba el `Estado:`, y la decisión la revierte: el último párrafo de L25 («Lo que queda registrado y no se cierra ni se reclama») y la palabra `delivered` del `Estado:` ya no describen la ficha. Lo que corresponde: abrir una unidad de arreglo que (a) mueva `SLIVER_GUARD` y re-pinee lo que gana — `kicad-4l-pours/silk-bottom` deja de rechazarse, un artefacto que hoy no se mide—, (b) decida por separado si `COINCIDENCE_BAND` puede ir a tres a cambio de `kicad-2l-simple/bottom` (hoy no: pierde 901 mm²), y (c) corrija el cuerpo del trazo en `cam-gerber/src/lib.rs:1956`, que no necesita ninguna de las dos. Mientras esa unidad no exista, los dos testigos quedan `#[ignore]`d en `fine_tolerance_composition.rs` con la medición en su doc, y el verde del piso al lado impide que un arreglo entre haciendo que el piso rechace.

  **Medición.** `cargo test -p cam-geom --test fine_tolerance_composition --release`: **verde**, 1 verde / 0 rojos / 2 ignorados, 0,50 s; con `--ignored`: **2 rojos**, los dos con el mensaje exacto citado arriba. `rustfmt --check` sobre el test: limpio. `git diff --stat` sobre el árbol: sólo este documento y el test nuevo.

- **L27 (la caza de tolerancia queda parqueada por decisión del owner; los dos hechos sub-piso siguen abiertos y sin deber, y el objetivo cambia de clase).** Árbol `c677c9d`, limpio. Las dos reproducciones de L26 se autorizaron para arreglar, se midieron, y el owner las **parquea**. Esta entrada no arregla nada, no mueve el `Estado:` (`delivered` sigue igual) y no reclama ninguna `S#`: sólo registra la decisión, lo medido y lo que queda.

  **La decisión del owner, verbatim:**

  > pero vamos que estamos intentando lograr tolerancias excesivas. creo que cuando termine la sesion deberiamos de aparcarlo e intentar lograr que el usuario hiciera un ciclo completo.

  **La lectura, escrita para que se pueda discutir:** lo que se estaba persiguiendo son números que ninguna máquina puede sostener. Los dos hechos de L26 viven a ε ≈ `1e-6` mm, **cuatro décadas por debajo** de los `0,05` mm que una fresadora de PCB de escritorio repite y cinco por debajo del piso de `0,01` mm. Ningún camino del producto usa esas tolerancias: el corpus, el import de la app y el gate de paridad viven al piso. Perseguir el nanómetro no mejora ningún artefacto que alguien fabrique; el objetivo que sí importa —un usuario real yendo de una placa a G-code ejecutable y de vuelta— no se estaba tocando.

  **Lo medido y ahora parqueado** (todo reproducible desde el parche nombrado abajo; las dos constantes se mutaron en el árbol, se midió y se revirtió, y el árbol no las conserva):
  - **`SLIVER_GUARD` 3 → 1** cierra el testigo de `outline`; mueve **2 de 54** artefactos del corpus (el peor, `kicad-2l-simple/silk-bottom`, `−4,95e-7` mm², `7,0e-9` relativo) y no rompe nada más. `top` sigue rojo.
  - **`COINCIDENCE_BAND` 2 → 3** (además de la guarda a 1) cierra también el testigo de `top`, pero **devuelve vacío donde la banda 2 rechazaba**: una tira resoluble de **3 nm** (`3e-9` mm²) se pierde en silencio y falla `boolean_no_probe_envelope` en dos tests. Además hace que **`kicad-2l-simple/bottom`** —la capa de cobre inferior de la placa más chica— **rechace al piso**, en el comando **5100**, perdiendo sus **`901,4134638034379` mm²** enteros, lo que enrojece el import de placa por el camino de la app y la guarda de conteo de S6.
  - La capa que la banda ancha recupera, **`kicad-4l-pours/silk-bottom`**, queda en `2077,5384` contra un oráculo de FlatCAM de `2070,4602`: **+0,341 %**, por encima del gate de `1e-3`.
  - **Costo en el corpus:** la ruta completa mueve **7 de 54** artefactos; la guarda sola, **2**.

  **El árbol se restauró, y el intento vive fuera del repositorio.** La mutación aplicada y revertida se conserva en **`/tmp/118-route-ab-parked.patch`** (877 líneas), y el árbol quedó de vuelta en `c677c9d`: las constantes otra vez en `2.0` y `3.0`, y el corpus coincidiendo con sus goldens. Nada de ese intento entra al repositorio mientras esté parqueado.

  **Qué queda abierto y qué no se debe.** Ninguno de los dos hechos se cierra, y **ninguno es deuda de esta ficha mientras esté parqueada**: la pérdida del trazo con la tolerancia estricta (L9, comando 704 de `top.gbr` a ε = `1e-6`) y el rechazo sub-piso de `substitute-eagle/outline` (L24, comando 109, par 67/99, ε ≲ `4,68e-6` mm) **siguen registrados** como hechos medidos, con su reproducción y su mensaje exacto en `fine_tolerance_composition.rs` y en L26. No se reclaman, no se arreglan acá y no se declaran resueltos. **La fila que hay que reabrir para retomarlos es esta entrada (L27)**: quien decida volver a la caza de tolerancia, empieza leyendo acá, toma el parche de `/tmp/118-route-ab-parked.patch` y L26, y sabe de antemano lo que cuesta cada constante.

  **El objetivo siguiente es de otra clase, no otra tolerancia.** Lo que se persigue ahora es **un ciclo completo de usuario**: una persona real que entra con una placa, llega a G-code ejecutable y vuelve, de punta a punta, por el camino del producto. Eso se mide en que el ciclo funcione, no en nanómetros de composición. La caza de tolerancia queda aparcada hasta que ese ciclo exista y alguien tenga una razón de fabricación —no de kernel— para volver a ella.
