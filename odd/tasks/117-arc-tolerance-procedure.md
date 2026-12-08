# 117 — el barrido de arcos frente a flatcam-plus: qué tolera y qué procedimiento usa

El motor rechazaba capas cuyo barrido de arco producía tapas tangentes o coincidentes: las rechazó
mientras la composición no cerraba (tarea 115, parqueada entonces) y hoy las compone al piso de
tolerancia, con la testigo de las tapas casi tangentes verde incluso a `uniform(1e-6)` (115, L-T5-verificador).
El owner sospecha sobre-ingeniería o tolerancias demasiado estrictas y pidió medir la referencia antes de
decidir: analizar cómo lo hace flatcam-plus, documentar sus tolerancias y su procedimiento, y recién
después implementar. Estado: `delivered` — S1–S4 entregados (el informe, L5); el piso (S11) está en el
árbol, acreditado a la [tarea 118](118-arrangement-closure.md) T2 (L24); y T5 cerró **superada** (L31), no
pendiente: la ruta (d) ya está entregada donde importa y prohibida donde no. No queda trabajo que esta ficha
deba.

- `odd/reports/arc-stroke-procedure.md`
- `odd/tasks/117-arc-tolerance-procedure.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `odd/reports/arc-stroke-procedure.md`
- `odd/tasks/117-arc-tolerance-procedure.md`
- `odd/tasks/INDEX.md`

## Specs

- **S1 (pedido del owner, verbatim).**

  ```text
  vamos a completar el tema de los arcos. Creo que estamos haciendo sobre ingeniería o estamos poniendo unas tolerancias demasiado estrictas, asi que para solucionarlo, lo primero es analiza como lo hace flatcam-plus, el repo lo tenemos en ~/Code. Una vez lo tengamos clara tanto las tolerancias que tienen como el procedimiento, lo documentamos, y lo implementamos.
  ```

  El orden es parte del pedido: **analizar, documentar, implementar**. Nada de código en este slice.

- **S2 (el documento mide, no opina).** El informe tiene que afirmar cada cosa del procedimiento de
  flatcam-plus con `archivo:línea` sobre el checkout analizado, y decir cuál es ese checkout
  (`fd75f8a` en `/home/th3g3ntl3man/Code/FlatCAM-Plus`). La etiqueta de versión de la referencia es
  1.3.6, registrada en `scripts/baseline/README.md:22`, `odd/roadmap/index.md:30` y
  `odd/reports/flatcam-baseline.md:10`; el pareo entre esa etiqueta y el commit `fd75f8a` no está
  registrado y el informe lo declara abierto en vez de afirmarlo.
  Donde el código no conteste, el informe lo dice; no se rellena con lo que la línea flatcam «suele hacer».

- **S3 (el contraste es honesto en los dos sentidos).** El informe tiene que enfrentar la hipótesis del
  owner contra la medición y decir en qué parte acierta y en qué parte no. En particular: si los épsilons
  de la referencia resultan del mismo orden o más chicos que los nuestros, eso se dice con la cita, en vez
  de confirmar la sospecha por cortesía.

- **S4 (el documento describe nuestro lado con la misma precisión).** El contraste no vale si sólo describe
  al otro: tiene que nombrar qué hace nuestro barrido (`arc_stroke` de la [tarea 114](114-gerber-arc-stroke.md)),
  cómo decide el motor ([tarea 115](115-kernel-tangent-composition.md)) y qué tolerancias usa de verdad
  (`src-tauri/crates/cam-geom/src/tolerance.rs`), incluidas las que estén mal documentadas.

- **S5 (la implementación la elige el owner, con opciones concretas).** El informe cierra con las
  alternativas de implementación y su costo medido, no con una recomendación sola: mantener el barrido
  exacto y arreglar la composición, adoptar el solape deliberado como camino de datos, o aplanar como la
  referencia. La implementación no empieza hasta que el owner elija.

- **S6 (decisión del owner, verbatim).** Ante las cuatro opciones del informe, el owner eligió
  **«(b) como sonda y después (d)»**, descrita así:

  ```text
  Probar (b) primero como sonda corta y, si no alcanza, ir a (d). Dos fichas, la primera acotada y con criterio de abandono.
  ```

  La sonda es **acotada y con criterio de abandono**, no un compromiso con (b). Y el punto de partida no es
  el árbol de hoy: el barrido `arc_stroke` está revertido en `b532cff`, así que la sonda incluye
  re-aplicarlo (su contenido está en `8ca9450`) antes de medir nada. **Actualización (L31):** la segunda
  mitad de esta decisión —la ruta (d)— quedó **superada**, porque lo que pide ya está entregado donde importa
  y aplanar dentro de `boolean::combine` lo prohíbe la [tarea 118](118-arrangement-closure.md) S4; la primera
  mitad —la sonda (b)— se abandonó por el criterio de S8 en L9.

- **S7 (retirada: no hay factor de solape que declarar en la política).** S7 pedía que el **efecto** de la
  referencia —dos barridos contiguos se solapan en vez de tocarse— viviera como decisión declarada en
  `TolerancePolicy`, con **qué número** se usa, **de dónde sale** y **qué cambia geométricamente**. Esa
  exigencia quedó sin objeto: L10 la midió y la retiró. Su decisión, citada verbatim: «A ε=1e-6 el solape del
  0,05 % convierte dos capas pineadas-parsed en TIMEOUT y no destraba ninguna; a ε=0,01 las variantes (i) y
  (ii) difieren en **0 de 54** artefactos.» y «Se retira según S12, y queda dicho que se midió antes de
  retirarlo.» El efecto que S7 quería hacer explícito se midió nulo contra el piso de S11
  (`16790,592263578335 → 16790,592282121666` mm² en `kicad-4l-pours/outline`, L10) y el solape ya no se
  persigue; lo que queda de S7 es la parte que sí vale, que un literal escondido en el lector no es una
  decisión.

- **S8 (criterio de abandono, medido, no opinado).** La sonda se abandona si, en un solo corte de trabajo
  acotado, se cumple **cualquiera** de estas tres: (a) alguna placa del corpus que hoy está en verde pasa a
  `refused` o a `TIMEOUT` —el modo de falla que ya se midió al prototipar en 115 L8—; (b) las capas de
  outline (`kicad-4l-pours/outline`, `substitute-eagle/outline`) siguen rechazadas **con el solape ya
  aplicado**, o sea que la tangencia no era la causa; (c) `cargo test --workspace` o el arnés de paridad no
  queda verde. La sonda **no** se abandona por lenta ni por incómoda: sólo por una de esas tres, con la
  medición delante. Si se abandona, se registra qué se midió y se pasa a (d) en ficha nueva.

- **S9 (mandato de producto del owner, verbatim).** Con el informe delante y la sonda (b) en marcha, el
  owner fijó el objetivo:

  ```text
  lo que quiero es que seamos mas agiles, asi que si flatcam lo hace mas simple, pues nosotros no necesitamos ultra mega precision. date cuenta que el objetivo de la aplicacion es a partir de los gerber de entrada, generar gcode para enrutadoras cnc de escritorio. Una maquina de escritorio tipica tiene una repetibilidad entre 0.05 y 0.2 mm , asi que no necesitamos nanometros
  ```

  Eso convierte la tolerancia en una decisión **derivada de la máquina**, no del gusto del kernel: el
  objetivo es G-code para enrutadoras de escritorio con repetibilidad de 0,05–0,2 mm. Una tolerancia
  geométrica de 1 µm es 50× más fina que el mejor caso de esa máquina; 10 µm lo es 5×. El «beneficio de
  25 nm» del booleano exacto sobre curvas queda 2000× por debajo de lo que la máquina puede repetir, así
  que no es un objetivo del producto. Simplificar es ahora el criterio, y la precisión se justifica contra
  la máquina o no se justifica.

- **S10 (la tolerancia se declara contra la repetibilidad y el comentario dice la verdad).** La política de
  tolerancias del kernel tiene que ser defendible con la repetibilidad del S9 escrita al lado: cada valor
  con su justificación en múltiplos de la repetibilidad, no en órdenes de magnitud elegidos por costumbre.
  Y el comentario que hoy miente (`DEFAULT_EPSILON = 1.0e-6` mm descrito como «one micrometre», cuando un
  micrómetro son `1.0e-3` mm) se corrige: o el valor pasa a `1.0e-3` mm —que es lo que el comentario ya
  afirmaba, 50× más fino que la máquina— o el comentario pasa a decir nanómetro y el valor se justifica
  contra S9, que no lo va a justificar. Cambiar ese valor mueve todo lo que el kernel decide por debajo de
  él, así que se mide con el corpus y no se declara inocuo.

- **S11 (mandato del owner, verbatim, y es el piso de todo el kernel).** Con S9-S10 ya escritos, el owner
  fijó el número:

  ```text
  vamos a adoptar como toleracia mas estrica debe ser 1 centesima, asi que si hay que cambiar lo que sea, se cambia
  ```

  Una centésima de milímetro: **0,01 mm = 10 µm**, y es el valor **más estricto** que el kernel puede usar:
  ningún literal geométrico por debajo de él sobrevive, y no hay excepción «porque ese caso necesita más».
  Contra la repetibilidad de S9 (0,05–0,2 mm) queda 5–20× más fino que el mejor caso de la máquina, que es
  exactamente el margen que un CAM quiere: nunca ser el cuello de botella, nunca pagar por precisión que la
  máquina no puede repetir. El owner autorizó explícitamente cambiar lo que haga falta para que se cumpla.

- **S12 (la consecuencia que hay que medir, no suponer).** Con ε = 0,01 mm, los dos casos que tienen
  parqueada a la [tarea 115](115-kernel-tangent-composition.md) caen dentro de la tolerancia: el
  desplazamiento de centros del caso restante es de `5,1e-5` mm, o sea **0,005 ε**, y el solape deliberado
  de S7 —0,05 % de un radio típico de 0,1 mm = 0,05 µm— queda **200× por debajo del piso**, así que deja de
  ser necesario: lo que en la referencia era un hack geométrico, acá lo absorbe ε. Eso hay que **medirlo**:
  re-aplicar el barrido, poner ε en el piso y correr el corpus, con y sin solape, y reportar cuál de las dos
  variantes destraba las capas. Si el solape resulta redundante, se retira en vez de quedarse por inercia.

  **Medido (L9, L10), y esto es lo que S12 establece.** El «0 de 54» mide el efecto del solape sobre el
  corpus, **no** que alguna variante destrabe capas: `substitute-eagle/outline` se rechaza en **todas** las
  variantes (S8(b)), así que la respuesta a «cuál de las dos destraba las capas» es «ninguna». Lo que S12
  deja firme es la primera mitad de su propio pedido —el solape es redundante y se retira por medido, no por
  inercia— y también que la capa bloqueada no depende del solape: su causa es el desplazamiento de 47 nm de
  `outline.gbr:175-178`, que sobrevive a las dos variantes. La segunda mitad sigue abierta y por eso el
  trabajo pasó a la [tarea 118](118-arrangement-closure.md) (L20).

- **S13 (interpretación declarada de S11: comparación contra resolución).** S11 fija el piso de la
  **tolerancia de comparación**: 0,01 mm decide cuándo dos representaciones de una frontera son la misma y
  por lo tanto qué se suelda y qué cuenta como una sola arista. No fija, ni puede fijar, la **resolución
  interna de cálculo**: el motor tiene que seguir _distinguiendo_ geometría que difiere en `4,7e-5` mm —el
  caso que bloquea la [tarea 115](115-kernel-tangent-composition.md)— o no puede decidir que son dos piezas
  y las fusiona mal. Esa resolución no llega a la pieza: no es precisión de salida, es capacidad de calcular,
  y se justifica numéricamente (qué tan fino hay que resolver para no confundir dos cosas distintas), no
  contra la repetibilidad de la máquina. Lo que S11 prohíbe es perseguir precisión de **resultado** que la
  máquina no puede repetir, y esta distinción se declara acá en vez de quedar implícita en el código.

## Tasks

| ID  | Tarea                                                                                                                                                                                                                                                                                                                                                                                                             | Specs      | Ruta   | Commit          |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- | ------ | --------------- |
| T1  | Escribir `odd/reports/arc-stroke-procedure.md`: procedimiento y tolerancias de flatcam-plus con `archivo:línea`, el barrido y las tolerancias de camcraft, el contraste contra la hipótesis del owner, y las opciones de implementación con su costo                                                                                                                                                              | S2, S3, S4 | worker | — (L5)          |
| T2  | Registro: fila del `INDEX.md`, estado de la ficha y memoria de Engram                                                                                                                                                                                                                                                                                                                                             | S1, S5     | parent | —               |
| T3  | Sonda (b): re-aplicar el barrido `arc_stroke` de `8ca9450`, declarar el factor de solape en la política de tolerancias y medir el corpus contra el criterio de abandono de S8                                                                                                                                                                                                                                     | S6, S7, S8 | worker | — (L9)          |
| T4  | Registro de la sonda: qué se midió, si se cumple o se abandona, y la ficha de (d) si corresponde                                                                                                                                                                                                                                                                                                                  | S8         | parent | — (L9)          |
| T5  | (d) Arco en el modelo, aplanado sólo dentro de `boolean::combine`, **si la sonda se abandona** — **superada (L31)**: la mitad útil ya está en el árbol (arco exacto en el lector, offset que lo preserva, disposición que lo intersecta) y aplanar dentro de `combine` lo prohíbe la [tarea 118](118-arrangement-closure.md) S4; su caso motivador está `parsed` y el rechazo residual era de líneas, no de arcos | S6         | worker | superada        |
| T6  | Barrer el piso de tolerancia de S11: `DEFAULT_EPSILON` y `DEFAULT_CHORD` en 0,01 mm, ningún literal geométrico del kernel por debajo de una centésima sin excepción, comentarios que digan la verdad, y el corpus completo medido antes y después con los pines que se muevan re-pineados y explicados                                                                                                            | S11, S12   | worker | `4463324` (L20) |

Commit `—` es deliberado en cinco filas. El único commit que este Log atribuye a la ficha es `4463324`, la
mitad estructural de T6 (L16, L20): el piso de 0,01 mm no lo entregó esta ficha sino la
[tarea 118](118-arrangement-closure.md) T2 —el comentario de `cam-geom/src/tolerance.rs:83-84` y `:98-100` lo
dice— y el barrido de literales lo cerró la [tarea 121](121-tolerance-floor-sweep.md). T1 quedó entregada
(L5) y T3/T4 medidos (L9, L10) sin commit nombrado, y T2 es del padre: el índice le asigna `9c05307`, que
este documento no puede confirmar (L21). T5 nunca se hizo —L13 la deja pendiente y L20 mueve el trabajo a
la 118—. El `8f4e7bb` de `wip/117-floor` que nombra L20 no existe en este repositorio (`git cat-file -t
8f4e7bb` devuelve «Not a valid object name»), así que no se cita como entrega recuperable (L28).

## Log

- **L1 (pedido del owner, verbatim).** «vamos a completar el tema de los arcos. Creo que estamos haciendo
  sobre ingeniería o estamos poniendo unas tolerancias demasiado estrictas, asi que para solucionarlo, lo
  primero es analiza como lo hace flatcam-plus, el repo lo tenemos en ~/Code. Una vez lo tengamos clara
  tanto las tolerancias que tienen como el procedimiento, lo documentamos, y lo implementamos.».
- **L2 (evidencia de la referencia, medida por el padre en `fd75f8a`).** El padre leyó el checkout porque
  los subagentes están enjaulados a `camcraft` y no pueden leer fuera de él. Lo medido:
  (a) **los arcos son polilíneas**: `camlib.py:8014` `def arc(center, radius, start, stop, direction, steps_per_circ)`, `camlib.py:8054` `def arc2(p1, p2, center, direction, steps_per_circ)`, `camlib.py:8061` `def arc_angle(...)`;
  (b) **el barrido de un `D01` es un buffer de shapely**: `LineString(path).buffer(width / 1.999, int(self.steps_per_circle))` en `appParsers/ParseGerber.py:537, 829, 870, 1264, 1335, 1502, 1657`;
  (c) **el radio es `width/1.999`, no `width/2`**: **agrandado** un 0,05 % a propósito
  (`0,50025·w` frente a `0,5·w`; el primer informe lo describió al revés, ver L5), así dos trazos contiguos
  se solapan en vez de tocarse exactamente;
  (d) **kernel poligonal**: `from shapely.ops import unary_union, linemerge` (`ParseGerber.py:12`), `.union(unary_union(poly_buffer))` y `.difference(unary_union(poly_buffer))` (`ParseGerber.py:567, 570`), sin disposición planar ni decisión que pueda negarse;
  (e) **lo inválido se repara**: `if not geo_s.is_valid: log.warning("Found invalid Gerber geometry at line: %s. Fixing...")` y después `buffer(0.0000001, steps)` (`ParseGerber.py:871-876`), más el idioma `buffer(0.000001)` / `buffer(-0.000001)` (`ParseGerber.py:1716-1717, 2722-2723`, `appObjects/GerberObject.py:448-449`);
  (f) **sus épsilons**: `1e-7` mm y `1e-6` mm — del mismo orden o más chicos que los nuestros, no más laxos;
  (g) **defaults**: `gerber_circle_steps: 64` (`defaults.py:199`), `gerber_simplification: False` (`defaults.py:252`), tolerancia de simplificación `gerber_simp_tolerance` dividida por 25,4 cuando la unidad es pulgada (`ParseGerber.py:468, 608, 630`).
- **L3 (lectura del padre, todavía sin confirmar por un verificador).** La diferencia no está en el tamaño
  de los números sino en la arquitectura: la referencia aplana los arcos y **garantiza el solape**, de modo
  que la coincidencia exacta que nuestro motor tiene que decidir nunca se le presenta; cuando de todos modos
  aparece geometría inválida, la repara y avisa por log. Nuestro lado mantiene arcos de primera clase y una
  disposición que decide por barridos, y por eso puede **rechazar** donde la referencia degrada en silencio.
- **L4 (defecto propio hallado de paso, no arreglado en este slice).**
  `src-tauri/crates/cam-geom/src/tolerance.rs` declara `DEFAULT_EPSILON = 1.0e-6` «in millimetres (one
  micrometre)»: `1.0e-6` mm es un nanómetro, un micrómetro en milímetros es `1.0e-3`. O el comentario está
  mil veces equivocado o el valor. Queda registrado como hallazgo aparte para no ensuciar este slice.
- **L5 (T1 entregado, y dos errores del padre corregidos).** `odd/reports/arc-stroke-procedure.md` escrito.
  El writer corrigió dos cosas de este documento: (a) la cita de versión de S2 estaba corrida —
  `docs/planning/GAPS_CAMCRAFT.md:488` no dice 1.3.6, la etiqueta vive en `scripts/baseline/README.md:22`,
  `odd/roadmap/index.md:30` y `odd/reports/flatcam-baseline.md:10`, y el pareo con `fd75f8a` queda abierto;
  (b) el divisor `1.999` **agranda** el radio un 0,05 %, no lo encoge: `w/1.999 = 0,50025·w`. El efecto que
  L3 describe —solape en vez de contacto— es el correcto; la dirección, no. Además, el barrido `arc_stroke`
  **no está en el árbol** a `4b0f7ab`: el revert `b532cff` se llevó el barrido del lector y conservó el
  kernel, así que las líneas del barrido se citan del commit `8ca9450` y no de `master`. Sobre el contraste,
  el informe mide que la mitad «tolerancias demasiado estrictas» de la hipótesis no se sostiene (nuestro
  `1e-6` mm es igual al épsilon grande de la referencia, 10× más flojo que su `1e-7`, y el error de cuerda
  es ~16× más grueso; el camino real de la app usa `1e-2` mm), y que lo que sí acierta es la clase de
  pregunta: la referencia borra la coincidencia exacta por construcción y nosotros tenemos que decidirla.
- **L6 (mandato de producto, verbatim).** «lo que quiero es que seamos mas agiles, asi que si flatcam lo
  hace mas simple, pues nosotros no necesitamos ultra mega precision. date cuenta que el objetivo de la
  aplicacion es a partir de los gerber de entrada, generar gcode para enrutadoras cnc de escritorio. Una
  maquina de escritorio tipica tiene una repetibilidad entre 0.05 y 0.2 mm , asi que no necesitamos
  nanometros». Se convierte en S9 (la tolerancia se deriva de la máquina) y S10 (cada valor justificado en
  múltiplos de la repetibilidad, y el comentario que miente corregido), más T6.
- **L7 (lectura del padre sobre qué simplifica de verdad).** La simplicidad de la referencia no viene del
  divisor `1.999` sino del aplanado: el solape sólo borra la decisión de tangencia, mientras que un kernel
  poligonal no tiene ninguna decisión que tomar entre curvas. Bajo S9 el arco de primera clase deja de ser
  un objetivo del kernel; sigue siéndolo del modelo y del exportador, que lo consumen
  (`cam-post/src/emit.rs:227-244`, `supports_arcs` en `:300-310`). Esa distinción es la que decide (d)
  frente a (a): se aplana en el booleano, no en la entrada.
- **L8 (mandato del piso de tolerancia, verbatim).** «vamos a adoptar como toleracia mas estrica debe ser 1
  centesima, asi que si hay que cambiar lo que sea, se cambia». Se convierte en S11 (0,01 mm = 10 µm es el
  piso: ningún literal geométrico por debajo sobrevive, sin excepciones) y S12 (la consecuencia a medir: el
  caso de 51 ε de 115 cae a 0,005 ε y el solape de S7 queda 200× por debajo del piso, así que puede ser
  innecesario y en ese caso se retira). Cambia T6: el reescalado no es «elegir un número mejor», es barrer
  el repositorio hasta que ningún literal geométrico quede por debajo de una centésima, con el corpus medido
  antes y después.
- **L9 (sonda (b) abandonada con las tres condiciones de S8 cumplidas, y el hallazgo que importa).** Se
  re-aplicó el barrido de `8ca9450` y se midió el corpus completo con un solo instrumento
  (`scripts/parity/measure` + `collect.py`, 54 artefactos, los 30 pineados `skipped` medidos sobre una copia
  sin los pines). Seis variantes:

  | variante                     | parsed | refused | timeout | error     |
  | ---------------------------- | ------ | ------- | ------- | --------- |
  | A — base, ε=1e-6             | 33     | 1       | 20      | 0         |
  | B — +barrido, ε=1e-6         | 31     | 4       | 19      | 0         |
  | B′ — +barrido+solape, ε=1e-6 | 29     | 2       | 23      | 0         |
  | A′ — sin barrido, ε=0,01     | 18     | 30      | 4       | 2 (panic) |

  S8(a) cumplida: `substitute-eagle/outline` pasa de parsed a refused en B, y `kicad-large-pours/silk-top`
  más `substitute-easyeda/silk-top` pasan a TIMEOUT en B′. S8(b) cumplida: `substitute-eagle/outline` se
  rechaza en **todas** las variantes, con y sin solape, así que la tangencia no era la causa. S8(c)
  cumplida: `cargo test --workspace` rojo y la paridad divergiendo por construcción. La sonda se abandona y
  el barrido queda revertido: no se entrega un árbol donde una capa verde se rechaza.
- **L10 (el solape de la referencia queda refutado, no «por si acaso»).** A ε=1e-6 el solape del 0,05 %
  convierte dos capas pineadas-parsed en TIMEOUT y no destraba ninguna; a ε=0,01 las variantes (i) y (ii)
  difieren en **0 de 54** artefactos. El efecto del divisor `1.999` sobre el área, medido en
  `kicad-4l-pours/outline`, es `16790,592263578335 → 16790,592282121666` mm², o sea 200× por debajo del
  ε viejo y 2000× por debajo del nuevo piso. Se retira según S12, y queda dicho que se midió antes de
  retirarlo.
- **L11 (el piso de una centésima no es alcanzable con el `boolean.rs` de hoy, y ese es el trabajo real).**
  Techo medido del arrangement con las reglas actuales: `1e-6`, `1e-5`, `1e-4` dejan evaluar todas las capas
  pineadas-parsed; `1e-3` ya rechaza `kicad-2l-simple/mask-top` («the arrangement is finer than the tolerance
  can resolve»); `0,01` cuesta 15 capas netas y produce **dos panics** (`index out of bounds: the len is 0 but
  the index is 0` en `boolean.rs:1031`, un camino vacío llegando a `path[0]` en `identifying_path`). La causa
  no es el número: son tres reglas que hacen de ε una **resolución**. `segment.length() <= tolerance.epsilon
  - 2.0` (`boolean.rs:1939`) borra todo trozo menor a 20 µm porque ε es grueso, `PROBE_FLOOR`/`PROBE_STEP`
  (`:46-49`) arrancan pegados a ε y `COINCIDENCE_BAND = 2,0·ε` (`:64`) le impide resolver detalle más fino.
    Una tolerancia de comparación no puede ser, a la vez, el tamaño mínimo de pieza y el límite de resolución.
- **L12 (un defecto del producto que ya está en el árbol, sin el barrido).** `cam-import/src/lib.rs:36`
  define `DEFAULT_TOLERANCE = 0.01` y `folder.rs:584` lo pasa a `TolerancePolicy::uniform(...)`: la
  importación de carpetas de la app **ya** compone cobre con la política que rechaza 20 de 33 capas del
  corpus y panickea en dos. No lo introdujo la sonda; la sonda lo destapó. Entra en el alcance de la
  siguiente unidad, que también tiene que corregir el comentario «One micrometre» de
  `cam-geom/src/lib.rs:45-47`.
- **L13 (el barrido no estaba perdiendo cobre: lo estaba perdiendo el lector de hoy).** Medido en B, todas
  pineadas-parsed y sin rechazos: `kicad-2l-simple/outline` 10,26 → 1210,59 mm², `kicad-large-pours/silk-top`
  8020,47 → 8662,35, `substitute-easyeda/silk-top` 1322,34 → 1760,23, `substitute-eagle/silk-top` 253,93 →
  353,20, `kicad-2l-simple/mask-bottom` 85,26 → 99,11. Eso mide cuánto cobre real el lector descarta hoy, y es
  el argumento a favor de la ruta (d) para los arcos, que sigue pendiente como T5.
- **L14 (alcance ampliado por autorización del owner).** Ante la pregunta del writer —el piso no se puede
  entregar sin tocar el arrangement— se aplicó la autorización de S11 («si hay que cambiar lo que sea, se
  cambia») y se le ampliaron las superficies a `boolean.rs`, `intersect.rs`, `cam-geom/src/lib.rs`,
  `cam-import` y `scripts/parity/`: el objetivo es que el piso de una centésima se sostenga **desacoplando**
  la tolerancia de comparación de la resolución y del tamaño mínimo de pieza, con el corpus medido antes y
  después, sin pérdida neta de capas y sin panics. Lo único que se entregó de la sonda es
  `scripts/parity/measure/Cargo.lock` (dos entradas obsoletas de `cam-units` sin las cuales el arnés no mide).
- **L15 (superficies ampliadas y el desacople como diseño aprobado).** El writer se negó —correctamente— a
  ampliar sus superficies desde la prosa del mensaje: la sección `## Allowed edit surfaces` es la que
  autoriza. Se le entrega la sección completa (once superficies) junto con la decisión sobre la banda de
  coincidencia: **se queda expresada en ε**, porque en el piso dos trazos unidos a menos de 20 µm son
  genuinamente una sola arista, y ese es justamente el punto del piso. Lo que se desacopla de ε es la
  **resolución**: la celda de soldadura, el umbral de contracción (`boolean.rs:1939`), `PROBE_STEP`,
  `PROBE_FLOOR` y los multiplicadores pasan a la resolución; la banda se queda en ε. Además: una pieza que
  la banda se traga se **pliega** (la operación de contracción y arista doble que ya existe) en vez de
  rechazar la capa entera, un camino vacío en `identifying_path` deja de panickear (`boolean.rs:1031`), y
  `arc_arc` de `intersect.rs` decide lo numérico por resolución y la identidad por ε. Medido antes y
  después sobre los 54 artefactos, sin pérdida neta contra la base A y sin panics, con los pines que se
  muevan re-pineados con número viejo y nuevo al lado.
- **L16 (corte entregable: la mitad del piso que un kernel puede dar sin mentir).** Se entrega el desacople
  en su parte estructural: `TolerancePolicy::resolution` como número aparte (con la doc de S13 diciendo qué
  **no** es), la garantía de que el número del llamador no se filtra a la resolución, `Combined::Region
  { folded }` para que los pliegues se puedan **contar**, la guarda obligatoria del panic de
  `boolean.rs:1031`, los dos comentarios que mentían (`cam-geom/src/lib.rs`, `cam-import/src/lib.rs`), y
  diagnóstico en el instrumento (el motivo de rechazo del lector ya no se descarta; cada artefacto publica
  `folded`). `DEFAULT_EPSILON` **no** se mueve y el corpus mide byte a byte igual: ningún pin se movió.
- **L17 (el piso de 0,01 mm medido: no se sostiene, y el motivo no es el número).** Con las bandas todavía
  en ε, ε=0,01 cuesta 15 capas netas (18 parsed, 30 refused, 2 panics). Con las bandas **desacopladas a la
  resolución** los estados quedan bien (39 parsed, 0 refused, 0 error, 6 capas ganadas y ninguna perdida)
  pero **se pierde material**: `kicad-2l-simple/top` 477,738 → 187,541 mm² (−60,7 %),
  `kicad-large-pours/silk-top` 8020,472 → 5088,012 (−36,6 %), y 65 165 pliegues en el corpus, 33 650 en una
  sola capa. La causa es el multiplicador `*3` de la guarda de corte (`boolean.rs:537`): escalado desde una
  resolución de 1 µm prohíbe todo corte a menos de 3 µm del extremo de una pieza, y sobre cobre de 12–150 µm
  eso es una regla de tamaño mínimo de pieza, no una guarda numérica. Es el mismo defecto una capa más
  abajo.
- **L18 (corrección de L15 por medición: la banda NO se queda en ε).** La decisión que registré en L15 la
  refutó el writer con números: con `COINCIDENCE_BAND = 2·ε` el piso pierde 15 capas; con la banda en la
  resolución no pierde ninguna. A 20 µm sobre cobre de 5–50 µm la banda no representa «dos trazos unidos
  son una arista», representa un **tamaño mínimo de pieza**. La banda también va a la resolución.
- **L19 (lo que falta para entregar el piso, medido y nombrado).** Cuatro piezas, en un solo corte:
  (1) bandas y sondas desde `resolution` (+6 capas, 0 perdidas, ya medido); (2) `cam-geom/src/offset.rs:199`
  deja de pedir un _arrangement_ grueso subiendo la tolerancia de comparación
  (`with_epsilon(options.tolerance.chord)`) — es lo que hace que
  `an_arrangement_refusal_falls_back_to_the_sampled_cleanup` fije un rechazo que el desacople elimina, y el
  fallback necesita otra cobertura que la de ese fixture; (3) `*3` (`boolean.rs:537`) y `*4` (límite de
  unión) se quedan en la banda **aritmética**, o el arrangement borra hasta el 61 % del cobre de una capa;
  (4) los ~30 artefactos pineados `skipped` hay que des-pinearlos para poder fijar el piso. Además, un bug
  medido y no arreglado: el grafo de snaps compara puntos con `==` y el extremo guardado difiere del que
  nombra en ~3e-14 mm, así que la identificación no dispara nunca; comparar en la banda numérica lo arregla
  y es lo que permite encadenar `substitute-eagle/outline` en el piso. El writer recomienda **no** entregar
  el piso hasta que las cuatro piezas estén juntas, y medir una sola vez: los estados intermedios son los
  que mienten.

- **L20 (parked, fusionada en la 118).** El piso de una centésima choca contra el mismo rechazo que la
  [tarea 115](115-kernel-tangent-composition.md): `the arrangement revisits a piece, so its pieces cannot be
  chained closed`, y sobre **líneas**, no sobre arcos. Por decisión del owner («Arreglar el cierre del
  arrangement») el trabajo pasa a la [tarea 118](118-arrangement-closure.md): allí vive el arreglo y la
  medición de cierre. Lo entregado por esta ficha queda como está (`4463324`: resolución separada de ε,
  pliegues contables, guarda del panic, comentarios ciertos, instrumento con diagnóstico) y el intento
  parcial del piso está preservado en `wip/117-floor` (`8f4e7bb`).
- **L21 (el encabezado decía `open` y era falso desde L20).** `Estado:` leía `open` mientras
  `odd/tasks/INDEX.md:117` lee `parked (floor blocked on 118)` y L20 —la última entrada de esta ficha— cierra
  con «parked, fusionada en la 118 … el trabajo pasa a la 118». Manda L20: el encabezado pasa a `parked` y
  nombra el bloqueo. El índice le atribuye el commit `9c05307`, que no está nombrado en ninguna entrada de
  este documento; esta ficha no afirma qué contiene.
- **L22 (la autorización que citan L14 y L15 no está en este archivo).** L14 dice que se ampliaron las
  superficies a `boolean.rs`, `intersect.rs`, `cam-geom/src/lib.rs`, `cam-import` y `scripts/parity/`, y L15
  dice que se le entregó al writer «la sección completa (once superficies)» mediante la sección
  `## Allowed edit surfaces`. Esa sección no existe en este documento: la única es `## Surfaces` (`:13`), con
  tres entradas y ninguna de código. Las rutas de código se autorizaron en la
  [tarea 118](118-arrangement-closure.md), cuya lista de superficies incluye
  `src-tauri/crates/cam-geom/src/boolean.rs`, `src-tauri/crates/cam-geom/src/intersect.rs`,
  `src-tauri/crates/cam-import/src/lib.rs`, `src-tauri/crates/cam-import/src/folder.rs` y `scripts/parity/`;
  `cam-geom/src/lib.rs` no figura ahí, la cubre el directorio `src-tauri/crates/cam-geom/src/` de la
  [tarea 121](121-tolerance-floor-sweep.md). No se agrega acá una sección que nunca existió: la autorización
  vive donde se otorgó.
- **L23 (S7 reescrita: el solape no se declara en la política porque se retiró).** S7 pedía que el factor de
  solape viviera en `TolerancePolicy` con su número, su origen y su efecto geométrico. L10 lo midió y lo
  retiró —«a ε=0,01 las variantes (i) y (ii) difieren en **0 de 54** artefactos», «Se retira según S12, y
  queda dicho que se midió antes de retirarlo.»— sobre un efecto de
  `16790,592263578335 → 16790,592282121666` mm² en `kicad-4l-pours/outline`. Una spec que exige declarar en
  la política algo que la medición retiró no puede seguir pendiente; se reescribe sólo S7, con la decisión
  de L10 citada.
- **L24 (el piso de T6 está en el árbol, y no lo entregó esta ficha).** En HEAD
  `cam-geom/src/tolerance.rs:85` declara `DEFAULT_EPSILON = 0.01` y `:100` `DEFAULT_CHORD = 0.01`, y los dos
  comentarios lo atribuyen a «task 118 T2» (`:83-84`, `:98-100`); la
  [tarea 121](121-tolerance-floor-sweep.md) cierra además el barrido de literales de S11. L11 («el piso de
  una centésima no es alcanzable con el `boolean.rs` de hoy») era cierta para el kernel que describía; el
  que hoy sostiene el piso es el de la 118 T2, con el desacople que diseñan L15-L19. La fila de T6 se llena
  con lo que sí entregó esta ficha (`4463324`) y no se acredita el piso ajeno.
- **L25 (el barrido está de vuelta en el árbol: «revertido» era cierto cuando se escribió).** L9 cierra con
  «el barrido queda revertido» y L20 lo repite al describir el intento preservado. En HEAD `arc_stroke`
  existe (`cam-gerber/src/lib.rs:1991`) y está en el camino de parseo (`:600`, vía `arc_stroke_of` en
  `:2062`). Se re-aplicó después de la última entrada de este documento: ninguna lo nombra, pero
  `git log -S'pub fn arc_stroke' -- src-tauri/crates/cam-gerber/src/lib.rs` da
  `80768c5 feat(cam-gerber): return the arc stroke to the reader` como re-aplicación y `b532cff` como revert.
  Que el commit lo diga el historial y no esta ficha es el hueco que se registra.
- **L26 (el defecto de L12 en el camino de la app está resuelto en HEAD).** L12 registra
  `cam-import/src/lib.rs:36` con `DEFAULT_TOLERANCE = 0.01` literal, que `folder.rs:584` pasa a
  `TolerancePolicy::uniform(...)`. Hoy es `cam-import/src/lib.rs:44`
  `pub const DEFAULT_TOLERANCE: f64 = cam_geom::DEFAULT_CHORD;`, con el test que fija la igualdad contra el
  kernel y contra la centésima (`:303-306`), así que el camino de la app ya no transporta un literal suelto.
  Los números de L12 —20 de 33 capas rechazadas, dos panics— son de la política vieja y no se re-midieron
  acá.
- **L27 (S12: qué establece el «0 de 54», y qué no).** S12 leía como pendiente «reportar cuál de las dos
  variantes destraba las capas» y L10 responde «difieren en 0 de 54»; leídas juntas parecían contradecirse
  con L9, donde `substitute-eagle/outline` se rechaza en **todas** las variantes. No se contradicen: el «0 de
  54» mide el **efecto del solape**, no que una variante destrabe nada. Lo que S12 establece entonces es que
  el solape es redundante al piso —y por eso se retira— y que la capa bloqueada no depende de él: la causa es
  el desplazamiento de 47 nm de `outline.gbr:175-178`, que sobrevive a las dos variantes (S8(b)). S12 se
  reescribe con esa lectura; no se declara cumplido lo que no se midió.
- **L28 (las filas de `## Tasks`: sólo una tiene commit que el Log nombre).** El commit `4463324` de T6 es lo
  único que este Log atribuye a la ficha. T1 quedó entregada (L5) y T3/T4 medidos (L9, L10) sin commit
  nombrado, así que su celda dice `— (L5)` y `— (L9)` en vez de inventar un hash; T2 es del padre y el índice
  le asigna `9c05307`, que este documento no puede confirmar (L21); T5 nunca se hizo —L13 la deja pendiente y
  L20 mueve el trabajo a la 118—. El `8f4e7bb` de `wip/117-floor` que nombra L20 no existe en este
  repositorio (`git cat-file -t 8f4e7bb`: «Not a valid object name»), así que no se cita como entrega
  recuperable desde acá.
- **L29 (el informe quedó pineado en `4b0f7ab` y varias de sus afirmaciones ya no valen para HEAD).** No se
  edita —es una medición con su commit declarado—, pero se registra qué envejeció: §1 fija camcraft en
  `4b0f7ab`; §4.1 afirma que `arc_stroke` «hoy no está en el árbol» (L25); §4.3 tabula
  `DEFAULT_EPSILON = 1.0e-6` (`tolerance.rs:56`) y `DEFAULT_CHORD = 0.001` (`:59`) como valores reales, y hoy
  son `0.01` en `:85` y `:100` con los comentarios corregidos —el defecto de L4 que el informe verificaba y
  que su §7 deja como no arreglado ya no existe—; §6(b) dice que el solape «no es implementable mientras el
  barrido esté revertido», y el barrido está de vuelta. §7.5 —el pareo entre `fd75f8a` y la versión
  1.3.6— sigue abierto igual.
- **L30 (el mandato de S11 ya tiene su decisión autorizante por escrito, y no reabre esta ficha).** S11 fija el
  piso en una centésima con la autorización del owner para cambiar lo que haga falta, pero la spec no decía
  **por qué** ese número —el argumento estaba en S9, la repetibilidad de la máquina, y la
  [tarea 118](118-arrangement-closure.md) L15 registró la consecuencia: su S4 prohibía «subir la tolerancia» y
  el piso estaba en el árbol sin decisión que lo cubriera—. El owner dio el argumento que faltaba, en sus
  palabras:

  > ese valor de resolucion maxima lo decidi yo porque las maquinas que van a mecanizar las pcbs no tienen una precision mayor de 0,05 mm

  Es el mismo argumento de máquina de S9, ahora dicho como **decisión sobre el piso**: `0,01` mm es 5× más fino
  que el `0,05` mm que una fresadora de PCB de escritorio puede sostener, así que no descarta exactitud que la
  máquina pudiera haber mantenido. **Dónde vive la excepción:** en la [tarea 118](118-arrangement-closure.md)
  S4, que es la spec que prohibía subir la tolerancia; su S4 reescrita lleva la exención y su L20 guarda la
  frase y el razonamiento. Acá no se reescribe S11 ni se toca ninguna otra spec: esta entrada es una referencia
  cruzada, no trabajo nuevo, y **la ficha sigue `parked`** —lo que resta sigue siendo la ruta (d) de T5 (L20,
  L28)—. No se mueve ningún valor: el piso sigue en `0,01` mm y `DEFAULT_RESOLUTION` en `1.0e-6` mm (S13).
- **L31 (T5 cerrada como `superada`: la ruta (d) ya está entregada donde importa y prohibida donde no).**
  El veredicto es **superseded**, no `pendiente`. (d) pedía «conservar el arco en el modelo y aplanar sólo
  dentro de `boolean::combine`» (`odd/reports/arc-stroke-procedure.md:333`), y eso se parte en una mitad que
  el árbol ya hace y otra que una decisión registrada prohíbe:
  (a) **lo que pide ya está entregado donde importa.** El lector construye el trazo como `Segment::Arc`
  exacto (`src-tauri/crates/cam-gerber/src/lib.rs:1991`, llamado en `:600`; su propia doc dice que «a
  flattened polyline would be a different shape, not a cheaper one», `:1985-1986`), el offset preserva arcos
  (`cam-geom/src/offset.rs:276`, `:179-185`, con `ArcPolicy::Preserve` por defecto en `tolerance.rs:133`), y
  la disposición intersecta arcos nativamente (`intersect.rs:80-85`, `line_arc` en `:178`, `arc_arc` en
  `:240`). El único aplanado dentro de la disposición es el fallback del round-trip de bulge, y se **reporta**
  en vez de ser silencioso (`boolean.rs:1666`, `:1697`, expuesto como `Normalized.flattened` en
  `region.rs:41-49`), pinneado por `a_union_of_discs_keeps_its_arcs` (`boolean_operations.rs:190`) y
  `boolean_corpus.rs:434-436`;
  (b) **aplanar dentro de `boolean::combine` es lo que la [tarea 118](118-arrangement-closure.md) S4
  prohíbe**: «Queda prohibido: … aplanar arcos para esquivar el caso» (`118-arrangement-closure.md:61`). La
  decisión que reemplazó a (d) está en L20, que movió este trabajo a la 118;
  (c) **su caso motivador está entregado.** Las dos capas de outline que L9/L10/S8(b) midieron rechazadas en
  todas las variantes hoy están `parsed` con el arco adentro y el piso en 0,01:
  `fixtures/corpus/substitute-eagle/parity.json` (2 polígonos / 358 puntos / 13410.711935235562 mm²) y
  `fixtures/corpus/kicad-4l-pours/parity.json` (2 / 156 / 16790.592263578284);
  (d) **el rechazo residual nunca fue por los arcos.** L20 y 118 L2 lo rastrean a un cierre alcanzable sobre
  **líneas**, y S12/L27 al desplazamiento de 47 nm de `outline.gbr:175-178`: aplanar arcos en `combine` no lo
  habría tocado; y
  (e) por eso (d) hoy sería una **degradación neta** —no compra nada y cuesta la exactitud de la frontera
  exportada después del primer booleano, más mover los goldens—.

  **No hay RED/GREEN que aplicar:** no existe comportamiento que falle y haya que hacer pasar —la conducta que
  (d) pedía ya está en el árbol, y la que le faltaba es justamente la que S4 prohíbe—, así que la única
  verificación posible es documental. Implementar (d) contravendría 118 S4. **Por qué importa registrarlo:**
  T5 estuvo en la tabla como trabajo pendiente mientras el árbol ya hacía la mitad útil y una decisión
  registrada prohibía la otra; una fila `pendiente` sobre trabajo ya resuelto o ya prohibido es la misma
  mentira que una entrega sin registro. **El marcador `superada` de la fila T5 se inventa acá**, por el mismo
  motivo que 115 L10 inventó `refutada`: la tabla no tenía precedente para una fila que se cierra sin entrega
  y sin trabajo pendiente, y `superada` es el más honesto —la fila no se entregó, la reemplazó otra decisión
  y otra ficha—. **Estado:** con S6(d) superada y el piso acreditado a la 118 T2, no queda nada que esta
  ficha deba. El encabezado pasa de `parked` a `delivered` —no `accepted`, porque no hay residuo que
  aceptar, y no `parked`, porque no hay trabajo pendiente propio— y la celda de estado del `INDEX.md` lo
  acompaña; el `desde` y el commit de esa fila no se tocan. Esta entrada supersede la cláusula final de L30
  («la ficha sigue `parked`») y la frase «T5 nunca se hizo» del pie de la tabla de tareas. S6 queda intacta
  salvo una oración de actualización al final; ninguna otra Spec se toca.
