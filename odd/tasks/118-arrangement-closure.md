# 118 — el arrangement no cierra sus piezas, y eso bloquea tres cosas a la vez

`edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed`. El mismo rechazo
aparece por dos caminos distintos: al componer una capa con trazos de arco (tarea [115](115-kernel-tangent-composition.md))
y al componer geometría de **líneas** con la tolerancia de comparación en una centésima (tarea
[117](117-arc-tolerance-procedure.md)). Es una sola causa —la regla de cierre del grafo— y por eso esta ficha
es una: arreglarla desbloquea los arcos, el piso de tolerancia y el cobre que hoy se pierde.

Estado: `open`.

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
  argumento de máquina, registrada en L20. Lo que esta spec prohíbe es subir la tolerancia *para hacer pasar
  un caso*; fijarla contra la capacidad de la máquina que va a mecanizar la pieza es lo contrario: no hay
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
  esperaba, la [tarea 115](115-kernel-tangent-composition.md), está `parked (merged into 118)` y no es un
  tercero que pueda desbloquearlo—;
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
| T2  | Arreglar la causa en la clasificación/cierre del arrangement, con el caso de T1 como RED y las tres mediciones de S5 como PRESERVE                                                | S4, S5     | worker | `d0d6c2e` |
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
