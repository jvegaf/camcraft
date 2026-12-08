# El barrido de arcos: procedimiento y tolerancias de flatcam-plus frente a los nuestros

Este informe responde al pedido de [117](../tasks/117-arc-tolerance-procedure.md): cómo barre un arco la
referencia, qué tolera de verdad, qué hacemos nosotros, y en qué acierta la sospecha del owner —«sobre
ingeniería o tolerancias demasiado estrictas»— y en qué no. Mide; no elige. La decisión es de S5.

## 1. Qué se midió y dónde

| lado                     | qué se leyó                                                                                                    |
| ------------------------ | -------------------------------------------------------------------------------------------------------------- |
| camcraft                 | `/home/th3g3ntl3man/Code/camcraft` en `4b0f7ab`, árbol de trabajo con este informe sin commitear               |
| flatcam-plus (L2)        | `/home/th3g3ntl3man/Code/FlatCAM-Plus` en `fd75f8a`, leído por el padre, no por este informe (ver abajo)       |
| versión de la referencia | 1.3.6, según `scripts/baseline/README.md:22`, `odd/roadmap/index.md:30` y `odd/reports/flatcam-baseline.md:10` |

**Procedencia, sin ambigüedad.** Los subagentes de este proyecto están enjaulados al repositorio
`camcraft` y **no pueden leer** `/home/th3g3ntl3man/Code/FlatCAM-Plus`. Todo lo que este documento afirma
sobre flatcam-plus viene de la lectura que el padre registró en **L2 de
`odd/tasks/117-arc-tolerance-procedure.md`** sobre el checkout `fd75f8a`, y se cita con las referencias
`archivo:línea` que L2 registra, no con líneas que este informe haya visto. Cuando L2 no alcanza para una
afirmación, la afirmación no se escribe: va a §7. El lado camcraft sí está leído y verificado acá, con
`path:line` del árbol en `4b0f7ab`.

Dos correcciones de cita, verificadas en este árbol:

- **La versión etiquetada no está donde la cita S2 del pedido.** `docs/planning/GAPS_CAMCRAFT.md:488` es una línea
  sobre la regresión de NCC y el bench de `cam-ops`, no sobre FlatCAM; `grep -n "1\.3\.6" docs/` no
  devuelve nada en todo `docs/`. La versión 1.3.6 consta en los tres lugares de la tabla de arriba, y el
  pareo entre esa versión y el commit `fd75f8a` no está registrado (§7.5).
- **Las líneas de nuestras propias fichas derivaron.** 115 L2 cita `tolerance.rs:44-54` para el épsilon y
  `boolean.rs:720`, `:2602` para los dos rechazos; hoy el épsilon está en `tolerance.rs:55-56` y los
  rechazos en `boolean.rs:731-733` y `:2619`, por los commits que siguieron. Acá se citan las líneas de
  `4b0f7ab`, no las del log.

## 2. El procedimiento de flatcam-plus, paso a paso

**Paso 1 — el arco entra como polilínea, no como arco.** `camlib.py:8014`
`def arc(center, radius, start, stop, direction, steps_per_circ)`, `camlib.py:8054`
`def arc2(p1, p2, center, direction, steps_per_circ)` y `camlib.py:8061` `def arc_angle(...)`. La
resolución angular es un **parámetro del arco**: no hay una curva en el modelo, hay puntos que se
recalculan con `steps_per_circ`. Todo lo que sigue opera sobre esa lista de puntos.

**Paso 2 — el trazo de un `D01` es un buffer de shapely.** En siete puntos del parser:
`ParseGerber.py:537, 829, 870, 1264, 1335, 1502, 1657` construyen
`LineString(path).buffer(width / 1.999, int(self.steps_per_circle))`. El barrido de una apertura a lo
largo de un camino es, literalmente, el conjunto de puntos a distancia `r` del camino, y shapely lo
calcula sobre la polilínea. No hay una forma «barrida» en el modelo: hay un polígono.

**Paso 3 — el divisor `1.999`, y lo que implica geométricamente.** El radio del buffer es
`r = w / 1.999 = 0.5002501·w`, un **0,050025 % mayor** que `w/2`, o sea `Δr = 2.5006e-4·w` (para una
apertura de 0,1 mm: 25 nm por lado). La aritmética es de este informe a partir de la expresión que L2
registra; la frase de L2 que dice «encogido un 0,05 %» describe el **divisor** (`1.999 < 2`), no el radio,
que crece — y es coherente con el efecto que L2 sí atribuye al factor: **dos trazos contiguos se solapan
en vez de tocarse**. Geométricamente eso cambia la clase del problema: dos trazos que comparten un punto
Gerber comparten ahora una región de área positiva, así que la unión ve un solape interior y **nunca** una
frontera coincidente que haya que decidir. El precio es que el cobre deja de ser exactamente el del
archivo: la silueta es 25 nm más ancha por lado de lo que dice la apertura.

**Paso 4 — el booleano es de polígonos, sin disposición planar.** `from shapely.ops import unary_union,
linemerge` (`ParseGerber.py:12`); `.union(unary_union(poly_buffer))` y
`.difference(unary_union(poly_buffer))` (`ParseGerber.py:567, 570`). Es una operación de conjuntos sobre
polígonos: no hay una disposición que ordenar, ni una pieza que clasificar, ni por lo tanto un sitio donde
el motor pueda negarse. Lo que se pierde es la curva; lo que se gana es que la coincidencia exacta no
existe como caso.

**Paso 5 — lo inválido se repara y se avisa, no se rechaza.**
`if not geo_s.is_valid: log.warning("Found invalid Gerber geometry at line: %s. Fixing...")` y después
`buffer(0.0000001, steps)` (`ParseGerber.py:871-876`), más el idioma `buffer(0.000001)` /
`buffer(-0.000001)` (`ParseGerber.py:1716-1717, 2722-2723`, `appObjects/GerberObject.py:448-449`). El modo
de falla de la referencia es «morphéalo 0,1 nm y sigue»; el registro (L2) no incluye ningún rechazo de
capa por geometría en el import de Gerber.

El procedimiento completo contiene **una sola** conversión de geometría a tolerancia: el radio del buffer,
que a propósito no es el de la apertura. Todo lo demás es unión de polígonos con reparación.

## 3. Sus tolerancias, en tabla

| qué                                       | valor                                                  | unidad       | `archivo:línea` de L2                                                                    | ¿escala con el objeto?                                                                 |
| ----------------------------------------- | ------------------------------------------------------ | ------------ | ---------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| pasos por círculo (`gerber_circle_steps`) | 64 (default)                                           | pasos        | `defaults.py:199`; aplicado en `ParseGerber.py:537, 829, 870, 1264, 1335, 1502, 1657`    | **absoluta**: es un número de pasos, así que el error de cuerda **crece** con el radio |
| divisor del radio del buffer              | `1.999` (o sea `r = w/1.999`, +0,050025 % sobre `w/2`) | adimensional | `ParseGerber.py:537, 829, 870, 1264, 1335, 1502, 1657`                                   | **relativa**: proporcional al ancho de apertura `w`                                    |
| resolución del buffer (segundo argumento) | `int(steps_per_circle)`                                | pasos        | `ParseGerber.py:537` y las otras seis                                                    | absoluta, y de semántica ambigua (§7.1)                                                |
| épsilon de reparación                     | `0.0000001` = `1e-7`                                   | mm           | `ParseGerber.py:871-876`                                                                 | **absoluta** (no depende del tamaño de la capa ni de la pieza)                         |
| épsilon del idioma de limpieza            | `0.000001` = `1e-6` (positivo y negativo)              | mm           | `ParseGerber.py:1716-1717, 2722-2723`, `appObjects/GerberObject.py:448-449`              | absoluta                                                                               |
| tolerancia de simplificación              | valor no registrado en L2                              | mm           | default de la bandera en `defaults.py:252`; conversión en `ParseGerber.py:468, 608, 630` | absoluta en pulgadas, dividida por `25,4` cuando la unidad es pulgada                  |
| bandera de simplificación                 | `False` (default: apagada)                             | —            | `defaults.py:252`                                                                        | —                                                                                      |

Los dos épsilons que la referencia declara —`1e-7` mm y `1e-6` mm— son **del mismo orden o más chicos**
que el nuestro de `1e-6` mm (§4.3). Ese es el dato que L2 registra en (f), y es el que decide la primera
mitad de §5.

**La tolerancia que de verdad gobierna la referencia no es un épsilon: es el paso de la polilínea.** Con
`gerber_circle_steps: 64` y un radio de apertura de 0,05 mm, la flecha (sagitta) de la cuerda es
`r·(1 − cos(π/64)) ≈ 6,0e-5` mm ≈ **60 nm**; a 0,25 mm de radio, ≈ 0,3 µm. Es aritmética de este informe
sobre el valor que L2 registra, y es 60× el épsilon de `1e-6` mm y ~600× el de `1e-7` mm de la misma
implementación: la resolución geométrica está en el aplanado, no en los épsilons.

## 4. Nuestro lado, con la misma precisión

### 4.1 El barrido de 114

`arc_stroke` se construyó en `8ca9450` y **hoy no está en el árbol**: `b532cff` lo revirtió (144 líneas de
`src-tauri/crates/cam-gerber/src/lib.rs`, 364 de `tests/gerber.rs`) y en `4b0f7ab` el lector vuelve a
rechazar el `D01` en arco por nombre (`cam-gerber/src/lib.rs:410-421`, mensaje
`command {index}: a stroke along an arc is not supported` en `:417`; test
`cam-gerber/tests/gerber.rs:1407`). Lo que sigue describe lo entregado en `8ca9450` —las líneas son de ese
commit— porque es la geometría que 115 midió y la que hay que decidir si vuelve.

- Para un arco de radio `R` y una apertura de radio `r`, la frontera es exacta y cerrada en **cuatro
  arcos**: el arco a `R + r`, la tapa redonda alrededor del punto final, el mismo arco de vuelta a `R − r`
  y la tapa alrededor del punto inicial (`8ca9450:src-tauri/crates/cam-gerber/src/lib.rs:1343`, la
  construcción en `:1387`). Cada uno es un `Segment::Arc` (`:1380`, `Arc::new`): **no hay cuerdas**. Una
  polilínea no sería una versión más barata de la misma forma, sería otra forma.
- Guardas, ambas por nombre y no por aproximación: barrido mayor que media vuelta
  (`|sweep| > π + 1e-12`, `:1347`) y arco que no es más ancho que la apertura (`R ≤ r`, `:1356`).
- Las tapas son **exactamente los mismos discos** que llevan los trazos vecinos: mismo centro (el punto
  Gerber compartido), mismo radio (apertura/2). Esa coincidencia es la que después el motor tiene que
  decidir, y no es un accidente de la implementación: es la consecuencia de no aplanar.
- La guarda que falta: `R > r` no alcanza, hace falta `R·sin(|sweep|/2) ≥ r` para que las tapas no se
  choquen y el lazo no se auto-intersecte ([115](../tasks/115-kernel-tangent-composition.md) L3, T4
  pendiente). Es un rechazo que falta, no una aproximación.
- Lo que sobrevive en el árbol son dos reimplementaciones a mano del mismo barrido dentro de tests de
  `cam-geom`: `tests/boolean_coincident_caps.rs:42` y `tests/boolean_near_tangent_cap.rs:86`. El test de
  reproducción de 115 está marcado `#[ignore]` (`tests/boolean_near_tangent_cap.rs:122`).

### 4.2 Cómo decide el motor (115)

Dos capas de decisión, y las dos pueden negarse:

1. **El lector compone por lotes y reintenta de a uno.** `union_all` (`cam-gerber/src/lib.rs:649`) une en
   árbol, par por par; `flush_pending_unions` (`:691`) reintenta comando por comando si el lote falla. Por
   eso el índice que reporta el lector nombra el comando donde muere el reintento y no el par real que
   falla (115 L6).
2. **El kernel ordena una disposición.** Corta las fronteras en las intersecciones
   (`intersect.rs:75` `line_line`, `:164` `line_arc`, `:226` `arc_arc`), clasifica cada pieza por número de
   vueltas (`winding::classify`, `winding.rs:120` `arc_contribution`) y encadena las supervivientes en
   contornos cerrados (`boolean.rs:803` `assemble`).

Dónde rechaza, y con qué texto:

| rechazo                                                                    | sitio                                          | cuándo                                                                           |
| -------------------------------------------------------------------------- | ---------------------------------------------- | -------------------------------------------------------------------------------- |
| `the arrangement is finer than the tolerance can resolve`                  | `boolean.rs:731-733` (`material_side`, `:577`) | ninguna sonda lateral escapa de una banda de coincidencia                        |
| `the arrangement is finer than the tolerance can resolve`                  | `boolean.rs:2619` (`decide_indexed`, `:2318`)  | las membresías de las sondas no son concluyentes (`samples.is_empty()`, `:2417`) |
| `the arrangement revisits a piece, so its pieces cannot be chained closed` | `boolean.rs:882` (`assemble`)                  | el encadenado vuelve a una pieza ya usada                                        |

Un rechazo es un error (`GeomError::EditRefused`, `cam-geom/src/lib.rs:86`), no una reparación con aviso:
la diferencia de comportamiento con la referencia es exactamente esa, y es la que 115 mide en el corpus.

La resolución de esas decisiones no es un solo número:

| constante          | valor     | unidad                  | `path:line`     | escala              |
| ------------------ | --------- | ----------------------- | --------------- | ------------------- |
| `FRACTION_EPSILON` | `1.0e-9`  | fracción de pieza       | `boolean.rs:38` | relativa a la pieza |
| `ANGLE_TIE_BREAK`  | `1.0e-12` | rad                     | `boolean.rs:43` | absoluta            |
| `PROBE_STEP`       | `1.0e-5`  | fracción de la longitud | `boolean.rs:46` | relativa a la pieza |
| `PROBE_FLOOR`      | `1.0e-9`  | mm                      | `boolean.rs:49` | absoluta            |
| `PROBE_GROWTH`     | `16.0`    | factor                  | `boolean.rs:52` | —                   |
| `PROBE_TRIES`      | `5`       | intentos                | `boolean.rs:55` | —                   |
| `COINCIDENCE_BAND` | `2.0 · ε` | múltiplos de ε          | `boolean.rs:64` | relativa a ε        |

De ahí sale el piso práctico que 115 L2 midió: paso de sonda `max(L·1e-5, 1e-9)` con cinco intentos, así
que ninguna pieza de pocos micrómetros junto a otra frontera se puede clasificar. Y como `ε = 1e-6` mm,
«n ε» se lee como **n nanómetros**: la pieza de `4.7e-6` mm del caso de eagle mide 4,7 ε de espesor y sus
centros de tapa distan `5.1e-5` mm = 51 ε (115 L7, L8).

La decisión de tangencia tampoco es una sola regla: `line_arc` ya decide por la separación entre las dos
raíces y no por el hueco radial (`intersect.rs:184-193`, arreglado en 115 T2), mientras que `arc_arc`
todavía decide tangencia interna/externa por `|d − (r1 ± r2)| ≤ ε` (`intersect.rs:241-249`), que es el
defecto medido y no arreglado de 115 L8 (dos círculos internamente casi tangentes colapsan a `Tangent`).

Estado medido de ese motor, para no leer esta sección como teoría: `kicad-4l-pours/outline` volvió a
`parsed` en 115 T2; `substitute-eagle/outline` sigue `refused` por el desplazamiento de 47 nm de
`outline.gbr:175-178`; un prototipo que lo arreglaba puso `kicad-4l-pours/bottom` de `refused` a `TIMEOUT`
y se revirtió (115 L8).

### 4.3 La política de tolerancias, con sus valores reales

`tolerance.rs` es la respuesta del kernel a «la tolerancia es un parámetro, nunca un literal y nunca un
ambiente» (`cam-geom/src/tolerance.rs:1-6`): un `TolerancePolicy` con `chord`, `epsilon`, `arc` y
`simplify` (`:44-53`), y constructores que no inventan valores (`:61-128`).

| constante / campo        | valor               | unidad | `path:line`                    | escala con el objeto |
| ------------------------ | ------------------- | ------ | ------------------------------ | -------------------- |
| `DEFAULT_EPSILON`        | `1.0e-6`            | mm     | `cam-geom/src/tolerance.rs:56` | **absoluta**         |
| `DEFAULT_CHORD`          | `0.001`             | mm     | `cam-geom/src/tolerance.rs:59` | **absoluta**         |
| `DEFAULT_TOLERANCE`      | `= DEFAULT_EPSILON` | mm     | `cam-geom/src/lib.rs:50`       | absoluta             |
| `MAX_TESSELLATION_STEPS` | `4096`              | pasos  | `cam-geom/src/lib.rs:55`       | tope absoluto        |
| `ArcPolicy` por defecto  | `Preserve`          | —      | `cam-geom/src/tolerance.rs:68` | —                    |
| `Simplify` por defecto   | `Off`               | —      | `cam-geom/src/tolerance.rs:69` | —                    |

**Defecto registrado en L4, verificado acá.** `cam-geom/src/tolerance.rs:55` documenta
`DEFAULT_EPSILON = 1.0e-6` como «in millimetres (one micrometre)», y `:56` lo declara. `1.0e-6` mm es **un
nanómetro**; un micrómetro en milímetros es `1.0e-3`. El comentario está mil veces equivocado o el valor.
El mismo defecto está repetido en un segundo sitio: `cam-geom/src/lib.rs:47-50` documenta
`DEFAULT_TOLERANCE = DEFAULT_EPSILON` como «One micrometre». Y hay un tercer síntoma de la misma confusión
en `tolerance.rs:62-63`, donde `standard()` describe «one-micrometre-of-a-millimetre chord error»: el valor
de `chord` sí es un micrómetro (`0.001` mm) y el de `epsilon` no — los dos comentarios describen el valor
del otro. No se corrige en este slice (L4).

Qué política corre de verdad, que no es una sola:

| camino                        | política                                     | `chord` / `epsilon` | `path:line`                                                |
| ----------------------------- | -------------------------------------------- | ------------------- | ---------------------------------------------------------- |
| medición de paridad y goldens | `uniform(1e-6)`                              | 1 nm / 1 nm         | `scripts/parity/measure/src/main.rs:24, 87`                |
| tests del motor               | `uniform(1e-6)` (el «de la medición»)        | 1 nm / 1 nm         | `cam-geom/tests/boolean_coincident_caps.rs:25`             |
| import de carpeta (app/CLI)   | `uniform(options.tolerance)`, default `0.01` | 10 µm / 10 µm       | `cam-import/src/folder.rs:584`, `cam-import/src/lib.rs:36` |
| campo de tolerancia de la UI  | arranca en `cam_import::DEFAULT_TOLERANCE`   | 10 µm               | `cam-ui/src/shell/mod.rs:507`                              |
| aplanado del contorno medido  | `with_default_epsilon(1e-3)`                 | 1 µm de cuerda      | `scripts/parity/measure/src/main.rs:32, 106`               |

Es decir: **el camino que corre en la aplicación compone el cobre con `ε = 10 µm`, y el que describen los
goldens de paridad con `1e-6` mm** — un factor 10 000 entre los dos. Nuestro número más estricto no es el
que el producto usa.

El aplanado, cuando se pide, no usa pasos fijos sino error de cuerda: `step_count` deriva el número de
pasos de `tolerance.chord` (`cam-geom/src/arc.rs:295-313`) y lo topa en `4096` (`lib.rs:55`). Para
`r = 0,05` mm y `chord = 1e-3` da 16 pasos por círculo (flecha ≈ 0,96 µm); con `chord = 1e-6`, 497 pasos
(flecha ≈ 1,0 nm); con el `chord` de la app, `1e-2`, son 5 pasos y ≈ 9,5 µm de flecha. Aritmética de este
informe sobre el código citado.

## 5. El contraste contra la hipótesis del owner

La hipótesis textual, en S1: «Creo que estamos haciendo sobre ingeniería o estamos poniendo unas
tolerancias demasiado estrictas». Son dos afirmaciones y se responden por separado.

### 5.1 ¿Son nuestras tolerancias más estrictas que las de la referencia?

**No, con los números de las dos tablas.** En los valores que existen en ambos lados, los nuestros son
iguales o más flojos:

| magnitud                                  | flatcam-plus (`fd75f8a`, L2)                                             | camcraft, default                                                                           | camcraft, camino de la app                                                       |
| ----------------------------------------- | ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| épsilon de comparación / reparación       | `1e-7` mm y `1e-6` mm (`ParseGerber.py:871-876`, `:1716-1717`)           | `1e-6` mm (`tolerance.rs:56`)                                                               | `1e-2` mm (`cam-import/src/lib.rs:36`)                                           |
| resolución geométrica de la curva         | flecha ≈ 60 nm a `r = 0,05` mm, 64 pasos/círculo (`defaults.py:199`)     | cuerda `1e-3` mm ⇒ 16 pasos/círculo, flecha ≈ 0,96 µm (`tolerance.rs:59`, `arc.rs:295-313`) | cuerda `1e-2` mm ⇒ 5 pasos/círculo, flecha ≈ 9,5 µm (`cam-import/src/lib.rs:36`) |
| garantía de solape entre trazos contiguos | **sí, por construcción**: `r = w/1.999` (+0,05 %) (`ParseGerber.py:537`) | ninguna: coincidencia exacta + ε                                                            | igual                                                                            |
| simplificación                            | apagada por default (`defaults.py:252`)                                  | `Simplify::Off` (`tolerance.rs:69`)                                                         | igual                                                                            |

Nuestro `1e-6` mm es igual al épsilon grande de la referencia y **10× más flojo** que su `1e-7`; nuestro
error de cuerda es **~16× más grueso** que el de su aplanado. En el camino de la app (`1e-2` mm) somos
10 000× más flojos que su épsilon grande y 100 000× que el chico. La mitad «tolerancias demasiado
estrictas» de la hipótesis **no se sostiene con la medición**.

Lo que sí es distinto, y es la parte que la sospecha acierta por otro camino: **la referencia no hace la
pregunta**. El `1.999` borra la coincidencia exacta y el aplanado borra la curva, así que la única
decisión de tolerancia que le queda es «¿es válido este polígono?», que se contesta con un `if` y una
reparación. Nosotros preguntamos si una frontera de 4,7 ε de espesor es material o no, y eso no lo
contesta ningún épsilon del orden de los que cualquiera de las dos implementaciones usa: la propia 115
probó la banda a `64 ε` y la revirtió (L7). Llevar ε hasta cubrir los 51 ε de desplazamiento de centros
(`5,1e-5` mm) sería 51× el épsilon de los goldens, y habría que volver a medir todo lo que hoy se decide
por debajo de ese tamaño. Así que **el defecto no es el tamaño de la tolerancia: es la clase de
pregunta**, y esa distinción no está en la hipótesis.

### 5.2 ¿Estamos haciendo sobre-ingeniería?

Hay que separar dos cosas que la frase del owner junta: los arcos de primera clase y el booleano exacto
sobre arcos. La primera está pagada por consumidores que existen; la segunda es una elección cuyo
beneficio medido en cobre es de 25 nm.

**Lo que no es sobre-ingeniería, con consumidor en el árbol.** El arco no es un lujo del lector: el flujo
de movimientos tiene `Move::Arc` y los post-procesadores emiten bloques de arco
(`cam-post/src/emit.rs:227-244`, `supports_arcs` en `:300-310`), el offset conserva los arcos en los
anillos y no en las pasadas de rastreo (`cam-ops/tests/rings.rs:638`), y área y caja del arco son exactas
y no teseladas, con test que lo fija (`cam-geom/tests/geometry.rs:151, 322`). Aplanar en el lector, como
la referencia, no es «usar el arco en el modelo»: es quitarlo antes de que el exportador lo vea.

**Lo que sí es costoso, medido.** El booleano exacto sobre fronteras curvas es una disposición con sondas y
clasificación (`boolean.rs` son 2894 líneas, `intersect.rs` 426) cuyo modo de falla es **rechazar la capa**
—`kicad-4l-pours/outline` y `substitute-eagle/outline` pasaron de `parsed` a `refused` (115 S2)—, y su
costo se paga con el precio de un prototipo medido: arreglar el caso de eagle convirtió
`kicad-4l-pours/bottom` de `refused` en `TIMEOUT` y hubo que revertirlo (115 L8). El beneficio de mantener
la curva durante el booleano, medido donde importa (el cobre), es el que la referencia compra por 25 nm por
lado con el `1.999`: por debajo de la resolución de cualquier router y por debajo de los dos épsilons
involucrados.

Entonces: la sospecha **acierta** en que la parte cara es la composición exacta de curvas y en que nuestro
motor se niega donde la referencia degrada y avisa; y **no acierta** en el diagnóstico de tolerancias ni en
que el arco de primera clase sea el gasto. El gasto no está en guardar la curva, está en decidir
intersecciones entre curvas casi tangentes. Este documento no convierte eso en una recomendación: son las
dos mitades de la medición, y la elección es de S5.

## 6. Opciones de implementación, con su costo

Ninguna se elige acá. El orden no implica preferencia; los costos son los medidos o los que se pueden
contar en el árbol.

### (a) Mantener el barrido exacto y arreglar la composición del motor (115 T4/T6)

- **Qué se gana.** No se aproxima nada: el cobre y el arco exportado siguen siendo los del archivo. El
  defecto que se arregla es del motor y no del lector, así que sirve a cualquier geometría casi tangente, no
  sólo a arcos — hay dos precedentes en el árbol de la misma clase
  (`odd/tasks/034-c1-booleans.md:153`, discos osculadores; `odd/tasks/061-e1-4-gerber.md:159`, pieza de
  2,8 µm con `dedup_pieces`).
- **Qué se pierde.** Hay que manejar los bordes coincidentes **antes** de clasificar y cerrar el par de
  hojas de 4,7 nm sin ensanchar umbrales (115 L8). El costo medido de ese camino ya existe: un prototipo
  que lo hacía puso `kicad-4l-pours/bottom` en `TIMEOUT`, así que el precio incluye un riesgo de
  rendimiento abierto y un número de rondas desconocido. Además hay que reponer el barrido (revertido en
  `b532cff`) y agregar la guarda que falta (`R·sin(|sweep|/2) ≥ r`).
- **Qué toca del repo.** `cam-geom/src/boolean.rs` (`decide_indexed` `:2318`, `:2417`; `assemble` `:803`,
  `:882`; `COINCIDENCE_BAND` `:64`), `cam-geom/src/intersect.rs` (`arc_arc` `:241-249`),
  `cam-gerber/src/lib.rs` (el barrido de `8ca9450` y su cableado en `:410-421`), y los goldens de paridad
  que 115 T3 ya re-pineó.

### (b) Garantizar el solape por construcción, como decisión de la política de tolerancias

El análogo del `width/1.999`: construir el barrido un 0,05 % más ancho que la apertura —o declarar en
`tolerance.rs` un sesgo de solape que el lector aplique— para que dos trazos contiguos se solapen en vez de
tocarse.

- **Qué se gana.** La coincidencia exacta deja de llegar al motor para el caso de tapas vecinas, y eso
  deja de depender de que el motor sepa desempatarla. Queda como decisión declarada y auditable en la
  política, no como un literal escondido en el lector. El costo geométrico es de 25 nm por lado para una
  apertura de 0,1 mm (`Δr = 2.5006e-4·w`), el mismo que la referencia paga.
- **Qué se pierde.** El cobre deja de ser el del archivo, y eso choca de frente con 114 S3 y 115 S5 («nada
  se aproxima»): el owner tendría que renegociar esas dos specs, no leerlas como vigentes. No elimina el
  caso de eagle **por sí sola**: el sliver de 4,7 nm viene de un centro de trayectoria desplazado 47 nm
  (`outline.gbr:175-178`), no de dos tapas iguales, así que el efecto hay que medirlo, no suponerlo. Y no
  es implementable mientras el barrido esté revertido.
- **Qué toca del repo.** `cam-geom/src/tolerance.rs` (un campo o un constructor nuevo en
  `TolerancePolicy`), `cam-gerber/src/lib.rs` (aplicarlo al construir el barrido), y todos los goldens de
  área y de puntos del corpus.

### (c) Aplanar los arcos en la entrada, como la referencia

- **Qué se gana.** Desaparece la clase entera de decisiones casi tangentes: el motor no ve curvas al
  componer, y el comportamiento se parece al de la implementación contra la que se mide el baseline.
- **Qué se pierde.** Deshace 114 S3 (arco exacto) y 115 S4/S5, cambia todos los goldens de área y de
  puntos, y saca `Move::Arc` del camino de toolpath para esas capas
  (`cam-post/src/emit.rs:227-244`): se deja de emitir G2/G3 donde hoy se emite. El aplanado pasa a ser una
  decisión del lector y no del consumidor, que es justo lo que `ArcPolicy` existe para evitar
  (`tolerance.rs:8-18`: quien opera elige si aplana y con qué cuerda).
- **Qué toca del repo.** `cam-gerber/src/lib.rs` (el `D01` en arco y el barrido), `fixtures/corpus/*/parity.json`,
  `cam-geom/tests/parity.rs`, `docs/planning/GAPS_CAMCRAFT.md`.

### (d) Variante de (c): conservar el arco en el modelo y aplanar sólo dentro de `boolean::combine`

- **Qué se gana.** La API, el offset y el exportador conservan el arco; el motor sólo decide sobre cuerdas,
  que es donde hoy se atasca.
- **Qué se pierde.** El resultado de un `combine` es poligonal, así que la frontera que se exporta deja de
  ser exacta justo después de la primera operación booleana — el ahorro de (c) sin la coherencia de (c). El
  aplanado hay que pagarlo igual y los goldens cambian igual. Hay que decidir con qué cuerda se aplana
  dentro del motor y dejarlo escrito en la política.
- **Qué toca del repo.** `cam-geom/src/boolean.rs` (frontera de entrada y de salida), `cam-geom/src/region.rs`
  (si la conversión vive ahí), y los goldens de paridad.

## 7. Preguntas abiertas

Lo que L2 no permite afirmar. Cada punto dice qué falta y qué lo respondería.

1. **La semántica del segundo argumento de `buffer`.** L2 registra `buffer(width / 1.999,
   int(self.steps_per_circle))` y el default `64` (`defaults.py:199`), pero no si ese argumento cuenta
   pasos por círculo o por cuadrante. Si cuenta por cuadrante, un círculo lleva 4× los pasos y la flecha de
   §3 baja 16× (de ≈ 60 nm a ≈ 3,8 nm), lo que cambia la fila «resolución geométrica» de §5.1. Se responde
   leyendo la firma de shapely en el entorno de la referencia.
2. **El `1.999` como decisión declarada.** L2 da la expresión y la intención (solape), no una línea de
   comentario que la declare deliberada. La aritmética del paso 3 de §2 dice radio **mayor**, no menor. Se
   responde con la línea del comentario, si existe.
3. **Qué pasa con los arcos después del booleano.** `camlib.py` tiene constructores de arco y el barrido ya
   es polígono: no está registrado si la referencia reconstruye arcos al exportar ni si conserva la curva
   para el G-code. Por eso §5 no compara el camino de salida.
4. **Si la referencia tiene algún rechazo por geometría en el import de Gerber.** L2 registra el aviso y la
   reparación (`ParseGerber.py:871-876`), no la ausencia de un rechazo en otro sitio. La afirmación «degrada
   en silencio donde nosotros rechazamos» es de L3, lectura del padre todavía sin verificador.
5. **El pareo entre `fd75f8a` y la versión 1.3.6.** L2 fija el commit; la versión consta en
   `scripts/baseline/README.md:22`, `odd/roadmap/index.md:30` y `odd/reports/flatcam-baseline.md:10`; la
   cita de S2 (`docs/planning/GAPS_CAMCRAFT.md:488`) no la contiene. Que `fd75f8a` sea exactamente el tag 1.3.6 no
   está registrado.
6. **El valor por defecto de `gerber_simp_tolerance`.** L2 registra la bandera apagada (`defaults.py:252`)
   y la conversión por pulgadas (`ParseGerber.py:468, 608, 630`), no el número.
7. **Qué hace cada `buffer(0.000001)` / `buffer(-0.000001)`.** L2 registra el idioma y sus líneas
   (`ParseGerber.py:1716-1717, 2722-2723`, `appObjects/GerberObject.py:448-449`), no en qué paso se aplica
   ni si crece o encoge la geometría.

Aparte de estas siete, el lado camcraft tiene su propio hueco ya registrado y no ampliado acá: el defecto
de documentación de `DEFAULT_EPSILON` (L4, §4.3) y la guarda que falta en el barrido (115 T4), ninguno de
los dos arreglado en este slice.
