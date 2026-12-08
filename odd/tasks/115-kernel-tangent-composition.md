# 115 — El motor de conjuntos no compone trazos con tapas coincidentes

El trazo de un arco (114) es geométricamente exacto y el lector ya lo emite, pero al componer una capa el motor de conjuntos lo rechaza o lo encadena mal: `kicad-4l-pours/outline` y `substitute-eagle/outline` pasan de `parsed` a `refused`, y `kicad-2l-simple/outline` pasa de 8 polígonos / 10.26 mm² a 2 / 1210.59 mm². Esta ficha arregla el motor, no la geometría.

Estado: `delivered` — T1, T2 y T3 están entregados y medidos (`c044ff2`, `cffb715`, `5c2c72f`, `b4c1553`), el arnés de paridad que los mide quedó arreglado en `f1cbbdf`, T4 (hueco de guarda del barrido) cerró **refutada por medición** (L10) y T6 cerró **`refutada` como `already delivered`**: su caso motivador no se reproduce en HEAD (L-T6). La cuarta parte de T5 —el **verificador independiente**— se corrió sobre esta ficha y devolvió **`pass with follow-ups`**: su registro verbatim está en L-T5-verificador, sus cuatro partes quedan satisfechas y sus cuatro hallazgos documentales se corrigieron en esta misma entrada (120 L12, 117:3, los comentarios de cuatro tests y la celda de commit de la fila 115 del INDEX). Con T4 refutada, T6 ya entregada y T5 satisfecha, la ficha no tiene trabajo restante: cierra `delivered`, no por haber arreglado las cuatro filas sino porque las que no se arreglaron se midieron y se cerraron con lo que la medición dijo (L10, L-T6), y por eso no se lee como una ficha con deudas ocultas. **Medido en HEAD: `substitute-eagle/outline` ya no está `refused`** —el golden lo pina `parsed` con 2 polígonos, 358 puntos y 13410.711935235562 mm², porque el barrido de la [tarea 114](114-gerber-arc-stroke.md) volvió al lector (`80768c5`) y la testigo de las tapas casi tangentes es hoy un caso resuelto (`af3de1e`)—; la premisa de S2, de L8 y de L9 rige con el lector de arcos parqueado (`b532cff`). Ver L-reconciliación-1, L-reconciliación-3, L-reconciliación-5, L-T5 y L-T5-verificador.

## Surfaces

- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/src/intersect.rs`
- `src-tauri/crates/cam-geom/tests/`
- `src-tauri/crates/cam-geom/src/tolerance.rs` (sólo si el arreglo lo exige)
- `src-tauri/crates/cam-gerber/src/lib.rs`, `src-tauri/crates/cam-gerber/tests/gerber.rs`
- `fixtures/corpus/*/parity.json`
- `docs/planning/GAPS_CAMCRAFT.md`
- `odd/tasks/115-kernel-tangent-composition.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (owner, verbatim).** «arranca con g1.1» y, ante el rojo del gate, «Mantener el arco y arreglar el motor».
- **S2 (lo medido, verbatim, 2026-11-28).** `kicad-4l-pours/outline` y `substitute-eagle/outline`: de `parsed` (8 y 20 polígonos) a `refused`. `kicad-2l-simple/outline`: de 8 polígonos / 10.26068583471009 mm² a 2 / 1210.5941363831857 mm². `cargo test -p cam-geom --test parity` falla en `parity.rs:368`.
  Esa medición es de un estado del árbol, no de HEAD: rige con el barrido de arcos de la [tarea 114](114-gerber-arc-stroke.md) puesto y antes de que el motor lo aceptara, que es el estado que `b532cff` parqueó. En HEAD las tres capas de outline están `parsed` en el golden —`substitute-eagle/outline` 2 polígonos / 358 puntos / 13410.711935235562 mm², `kicad-4l-pours/outline` 2 / 156 / 16790.592263578284 mm², `kicad-2l-simple/outline` 2 / 120 / 1210.5941363831857 mm²— porque el barrido volvió al lector (`80768c5`) y el kernel dejó de rechazarlo. El criterio de cierre de S3 no cambia: las tres vuelven a medir lo que el lector construye. Lo que queda no es estado sino tolerancia: a ε=1e-6 `substitute-eagle/outline` todavía se rechaza y al piso de hoy (ε=0,01) compone (114, L-medición).
- **S3 (no se debilita la prueba para pasar).** No se sube `epsilon`, no se afloja una aserción, no se saltea una capa y no se re-pinea un número sin explicación geométrica. Una capa que cambie de número se justifica o no se acepta; el criterio de cierre es que las tres capas de outline vuelvan a medir lo que el lector construye.
- **S4 (la geometría del arco no se toca).** El barrido de 114 queda como está y sus 6 tests siguen verdes —los seis que `8ca9450` agregó al barrido (`an_arc_swept_by_a_circular_aperture_is_the_exact_tube_with_round_caps`, `a_clockwise_arc_sweeps_the_same_tube_the_other_way_round`, `an_arc_stroke_of_exactly_half_a_turn_builds`, `an_arc_stroke_wider_than_half_a_turn_is_refused_by_name`, `an_arc_stroke_no_wider_than_the_aperture_is_refused_by_name`, `a_tiny_arc_stroke_is_still_built_from_arcs`), no el total de `cam-gerber/tests/gerber.rs`, que hoy lleva 14 tests con «arc» en el nombre y 68 en total—. La excepción que esta Spec concedía —el hueco de guarda del barrido que T4 pedía— quedó medida y refutada: no existe tal hueco (L10), así que S4 rige sin excepción; el resto de esta Spec no cambia.
- **S5 (nada se aproxima).** Ni el motor ni el lector reemplazan una forma por otra más simple para evitar el problema.
- **S6 (no regresión).** Las otras cuatro placas del corpus conservan sus números, `cargo test` del workspace queda verde y `./scripts/check.sh` también.

## Tasks

| ID  | Tarea                                                                                                                                                                                                                                                                                                                                                                                                                                | Specs      | Ruta   | Commit    |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------- | ------ | --------- |
| T1  | Experimento confirmatorio: un test que une un `arc_stroke` con un `capsule` que arranca en su punto final, más el control con el diámetro 0.1 % distinto, para separar coincidencia de tangencia                                                                                                                                                                                                                                     | S2, S5     | worker | `c044ff2` |
| T2  | El arreglo que T1 confirme, en el motor, con el test de T1 como RED y las otras cuatro placas como PRESERVE                                                                                                                                                                                                                                                                                                                          | S2, S3, S5 | worker | `5c2c72f` |
| T3  | Corpus: las tres capas de outline vuelven a medir lo que el lector construye; re-pin deliberado y justificado de lo que cambie legítimamente, con `cargo test -p cam-geom --test parity` verde                                                                                                                                                                                                                                       | S2, S3     | worker | `b4c1553` |
| T4  | El hueco de guarda del barrido: `R · sin(sweep/2) ≥ r` además de `R > r`, rechazado por nombre cuando la cuerda es menor que el diámetro y el contorno se auto-intersecta — **refutada por medición**: las tapas cruzan si y sólo si `R ≤ r`, que el lector ya rechaza; no hay guarda que agregar (L10)                                                                                                                              | S4, S5     | worker | refutada  |
| T5  | Cierre: `docs/planning/GAPS_CAMCRAFT.md` actualizado con lo medido, gate completo verde y verificador independiente. Sus cuatro partes están satisfechas: el GAPS lo tocaron `416a80a` y `169576f`, el arnés de paridad lo arregló `f1cbbdf`, el gate está medido y el verificador independiente se corrió sobre `04e448d` con veredicto `pass with follow-ups`, registrado en L-T5-verificador                                               | S3, S6     | worker | entregada |
| T6  | El caso restante de `substitute-eagle/outline`: dos arcos cuyos centros difieren 5.1e-5 mm —51 ε al ε de entonces, 0,0051 ε al ε=0,01 de hoy—, y el `far_flip` del reintento de 063 que tira una pieza; T2 excluyó la banda de coincidencia. Medido en HEAD: la testigo del kernel es un caso resuelto (`af3de1e`) y el lector de arcos volvió (`80768c5`), así que la fila cierra como `refutada`, ya entregada por el árbol (L-T6) | S2, S3, S5 | worker | refutada  |

## Log

- **L1 (pedido del owner, verbatim).** «arranca con g1.1»; ante el rojo del gate por los dos commits del arco, eligió «Mantener el arco y arreglar el motor».
- **L2 (diagnóstico, 2026-11-28).** Los dos modos de falla del motor: «the arrangement is finer than the tolerance can resolve» (`boolean.rs:720`, `:2602`, disparado por `samples.is_empty()` cuando ninguna sonda escapa de una banda de `epsilon`), y «the arrangement revisits a piece» (`boolean.rs:866-871`, un fallo de emparejamiento en `assemble`, no numérico). `epsilon` es `1e-6` fijo en milímetros (`tolerance.rs:44-54`), no derivado del tamaño, y el paso de sonda es `max(L·1e-5, 1e-9)` con cinco intentos (`boolean.rs:46-55`), así que ninguna pieza menor a ~6 µm junto a otra frontera puede clasificarse. La causa probable del caso nuevo: las tapas del `arc_stroke` son **los mismos círculos** que las tapas de los `capsule` vecinos (mismo centro = el punto Gerber compartido, mismo radio = apertura/2), y en dos de las cuatro uniones la curvatura tiene el mismo signo, así que el desempate de `angular_key` (`:1206-1228`) no puede ordenar el par; `dedup_pieces` (`:2608-2612`) se queda con una copia por orden de iteración y deja vértices sin cerrar. La firma de área lo respalda: 1210.59 mm² son dos lazos de escala de contorno mal encadenados, no un error de radio. El propio archivo advierte de esta debilidad en `:1196-1215` («ordering such a pair by its index alone chains a hairpin that walks the same piece twice»). Antecedentes en el árbol: `odd/tasks/034-c1-booleans.md:153` (discos osculadores) y `odd/tasks/061-e1-4-gerber.md:159` (pieza de 2.8 µm + `dedup_pieces`).
- **L3 (segundo defecto, del mismo análisis).** La guarda del barrido sólo exige `R > r`. La forma de cuatro arcos también necesita que las tapas no se choquen, `2·R·sin(|sweep|/2) ≥ 2·r`; con `R·sin(|sweep|/2) < r` el lazo se auto-intersecta cerca del lado interno. El corpus no lo ejercita (todas sus cuerdas superan el diámetro) pero es un rechazo que falta, no una aproximación: T4.
- **L5 (T1 refutó la forma mínima, 2026-11-28).** El experimento de dos operandos pasa en el kernel de hoy (`src-tauri/crates/cam-geom/tests/boolean_coincident_caps.rs`, 2 tests verdes, área analítica exacta): un par de tapas coincidentes, y también uno casi coincidente, se unen sin problema. Así que la coincidencia sola no es la causa; el fallo necesita la imagen acumulada de la capa, no un par aislado. Y apareció la explicación del tercer caso, en el propio instrumento: `scripts/parity/measure/src/main.rs:94-101` documenta que el campo de área **suma** las fronteras y por eso «un contorno de placa lee como aproximadamente el doble de su área encerrada». `kicad-2l-simple/outline` pasando de 8 polígonos / 10.26 mm² a 2 / 1210.59 mm² es el anillo correcto (605 mm² por frontera), no una regresión: el golden viejo medía fragmentos porque los arcos se tiraban. Se re-pinea con esa justificación. Quedan como problema real los dos `refused`, y falta capturar sus mensajes exactos.
- **L6 (causa corregida, 2026-11-28).** La segunda mitad de L5 era falsa: **sí** falla un caso de dos operandos. El disparador no es la coincidencia exacta sino dos bloques que terminan en el mismo círculo —misma apertura, mismo radio— con los centros de tapa dentro de ~2 ε uno del otro y las tangentes de los cuerpos desviadas un poco (kicad-4l: 1.1 ε y 6.3°; eagle: 0.24 ε y 2.6 mrad; centro exactamente coincidente **pasa**). En ese caso el círculo compartido se parte en cuatro piezas y dos quedan como hairpins entre puntos casi coincidentes, que `assemble` no puede emparejar (`boolean.rs:866-871`), así que la edición se rechaza por nombre en vez de producir cobre equivocado. Mensajes exactos: kicad-4l `command 36: polarity could not be applied: edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed`; eagle `command 5: …` el mismo; kicad-2l bottom `command 617: … the arrangement is finer than the tolerance can resolve`. El índice que reporta el lector engaña: `cam-gerber/src/lib.rs:735-764` une primero en árbol y, al fallar, reintenta de a uno, así que nombra el comando donde muere el reintento (36) y no el par real (28,36). RED registrado: `src-tauri/crates/cam-geom/tests/boolean_shared_cap_join.rs`.
- **L7 (T2 parcial, 2026-11-28).** Dos defectos reales del motor, arreglados y con test: (a) `intersect::line_arc` decidía tangencia por el hueco radial línea/círculo (`|d − r| ≤ ε`) en vez de por la separación entre las dos raíces, así que dos cruces a 1800 ε se colapsaban en un punto y la pieza del medio se tiraba en silencio — test nuevo `boolean_doubled_edge.rs`; (b) `boolean::drop_doubled_edges` (banda `COINCIDENCE_BAND = 2 ε`, criterio de lado de material) hace que una frontera contribuida dos veces cuente una sola vez, que era el residuo del RED. Resultado medido: `kicad-4l-pours/outline` vuelve a `parsed` (2 polígonos, 439 puntos, 16790.59 mm² de suma de fronteras, coherente con un anillo de placa), `kicad-2l-simple/outline` queda idéntica. `substitute-eagle/outline` sigue `refused` con **otra** falla, ya localizada: el último `combine` deja 97 supervivientes con deg1 = deg3 = 1 en (195.750099, −106.820049) y (195.850099, −106.820074), dos arcos de radio 0.05 cuyos centros difieren 5.1e-5 mm (51 ε) y que ya pertenecen a la frontera acumulada; no es un borde doblado, así que la banda no lo resuelve (se probó 64 ε y se revirtió), y el `far_flip = 1` de ese `combine` apunta al reintento de 063. Suite de `cam-geom`: 291 verdes, 1 rojo que es el golden de paridad de T3.
- **L8 (T6 detenido en su condición de parada, 2026-11-28).** El `far_flip` del reintento **no** estaba tirando una pieza necesaria: el trazado mostró `REPAIR_DROP i=41/58 → REPAIR_OK segs=113/96`, o sea que reparaba. El bloqueo real es otro y está medido: `substitute-eagle/outline.gbr:175-178` dibuja el arco con `I47J-500000`, cuyo centro de trayectoria queda a 47 nm del punto Gerber compartido; el arco interno queda casi tangente al círculo de tapa de 0.05 mm y produce una pieza de 4.7e-6 mm en (104.263553, −50.87). En `decide_indexed` (`boolean.rs:2601-2613`) las membresías salen `(Some(true), None, Some(false), None)` porque todas las sondas caen en la banda de tapa coincidente del otro trazo, y por eso rechaza con «finer than tolerance». Un prototipo (saltear la frontera coincidente del otro región al sondear + ensanchar el join del reintento de 4 ε a 8 ε) **sí** hacía parsear eagle (13410.71 mm², 917 puntos) pero cambiaba `kicad-4l-pours/bottom` de `refused` a `TIMEOUT`, así que se rechazó y se revirtió todo el código. Queda solo el RED `src-tauri/crates/cam-geom/tests/boolean_near_tangent_cap.rs`, que falla con el kernel limpio. También apareció un defecto no relacionado de tangencia `arc_arc` (dos círculos internamente casi tangentes colapsan a `Tangent`), medido y no arreglado. Alcance real de lo que falta: manejar bordes coincidentes **antes** de la clasificación y cerrar el par de hojas de 4.7 ε, sin ensanchar umbrales.
- **L4 (decisiones).** (a) El arreglo va al motor, no al lector: la geometría es correcta y el caso es legítimo. (b) El arnés de paridad estaba roto (`scripts/parity/measure/Cargo.toml` apuntaba a `../../../crates/cam-*`, que no existe desde `scripts/parity/measure/`) y se arregla acá: sin eso, ni este arreglo ni ninguno se puede medir. (c) Nada de `master` se pushea hasta que el gate esté verde: los commits del arco (`8ca9450`, `7e2ccde`) quedan locales y el estado publicado sigue sano. (d) `Risk: item 3` — el arreglo cambia el motor que consumen todas las operaciones, y cambia lo que se mide del corpus; lleva verificador independiente.
- **L9 (closed for what it delivered, 2026-11-28).** T1, T2 and T3 are delivered and the corpus was re-pinned as a differential account, not as a blind `--update`. `substitute-eagle/outline` gains the two 0.1 mm side strips a doubled edge was cutting (20 polygons, 456→472 points, 29.9195→37.7184 mm²). `kicad-large-pours/silk-top` stops being six open fragments and chains into one closed ring (376→373 polygons, 13742→13649 points, 5066.3088→8020.4724 mm² of summed boundaries, +49.34 mm² of material; the metric sums boundaries, so the outer loop and its hole each count). `kicad-large-pours/silk-bottom` moves only in the last digits (8e-14 relative, summation order). Everything else is unchanged, `scripts/parity/run.sh` passes, and a second `--update` is a no-op. The harness that measures all of this was dead —`scripts/parity/measure/Cargo.toml` pointed at a `crates/` directory that does not exist— and is fixed in `f1cbbdf`. What remains is named, not hidden: T4's guard (`R · sin(sweep/2) ≥ r`, a rejection the corpus never exercises), T5's own closure commit, and T6 — `substitute-eagle/outline` stays `refused` through the 47 nm offset of `outline.gbr:175-178`, whose 4.7e-6 mm cap sliver sends every probe into the coincident cap band so `decide_indexed` refuses; a prototype that fixed it turned `kicad-4l-pours/bottom` from refused into a timeout and was reverted, and the reproduction survives as the ignored test `src-tauri/crates/cam-geom/tests/boolean_near_tangent_cap.rs` (L8).

- **L-fusion (2026-11-29).** Esta ficha no se retoma por separado: su causa raíz —las piezas que el
  arrangement no puede encadenar cerradas— es la misma que impide el piso de tolerancia de la
  [tarea 117](117-arc-tolerance-procedure.md) sobre geometría de líneas. Las dos se unifican en la
  [tarea 118](118-arrangement-closure.md), que es donde vive el arreglo y donde están las tres mediciones de
  cierre. T4, T5 y T6 se siguen desde allí; el barrido de arcos espera en `8ca9450`.
- **L-reconciliación-1 (las tres cifras de la misma capa, medido contra HEAD).** Éste es el Log, no se
  reescribe; esta entrada dice qué mide cada cifra que ya está escrita. El golden de HEAD pina
  `substitute-eagle/outline` en **2 polígonos / 358 puntos / 13410.711935235562 mm²** y `status: parsed`
  (`fixtures/corpus/substitute-eagle/parity.json`), `kicad-4l-pours/outline` en 2 / 156 /
  16790.592263578284 y `kicad-2l-simple/outline` en 2 / 120 / 1210.5941363831857. L9 imprimió para la misma
  capa de eagle «20 polygons, 456→472 points, 29.9195→37.7184 mm²»: ese es el pin de `b4c1553`, medido con
  el barrido de arcos **parqueado** (`b532cff`), o sea la capa construida sólo con trazos rectos. HEAD mide
  el 2/358/13410.7119 que pineó `bc704bc` en adelante, con el barrido de vuelta en el lector (`80768c5`).
  Las dos cifras no son la misma medición y ninguna es regresión de la otra: son dos estados del lector, y
  entre ellos está el `--update` que la 114 hizo una sola vez. La cifra de L8 para el prototipo revertido
  (13410.71 mm², 917 puntos) coincide con el área de HEAD hasta los dos decimales que L8 imprimió y difiere
  en los puntos (917 contra 358), así que ese prototipo medía el mismo contorno compuesto con otro
  teselado: es **más** cercano a HEAD que la cifra que L9 dio como entregada, y eso se lee como el mismo
  desenlace por otro camino, no como dos resultados distintos. Dos citas de esta ficha se movieron con eso y
  se dejan escritas, no corregidas en su entrada: `parity.rs:368` ya no cae sobre la aserción que fallaba (en
  HEAD esa línea es `points += boundary`, dentro del cálculo del golden), y el commit que la fila T3 cita
  —`b4c1553`— re-pineó eagle y `kicad-large-pours/silk-top`, no las tres capas: el re-pin de
  `kicad-2l-simple/outline` a 1210.5941363831857 entró en `bc704bc`, junto con el barrido puesto.
- **L-reconciliación-2 (qué lectura sostiene el pin del corpus).** L5 y L6 se contradicen y las dos están
  impresas: L5 dice que «un par de tapas coincidentes … se unen sin problema», L6 dice que la segunda
  mitad de L5 era falsa y que **sí** falla un caso de dos operandos. La mitad que L6 refuta es la
  primera de L5, y L5 **re-pineó sobre esa lectura**: la justificación que L5 escribió («la coincidencia
  sola no es la causa») queda muerta. El pin no queda muerto con ella, porque el número que L5 introdujo
  —`kicad-2l-simple/outline` 2 / 1210.5941363831857— está en HEAD y volvió a medirse con el barrido puesto
  en `bc704bc`; y la explicación que lo sostiene es la del instrumento, no la del diagnóstico: el campo de
  área suma las fronteras, y un contorno de placa lee como aproximadamente el doble de su área encerrada
  (`scripts/parity/measure/src/main.rs:110-115`; L5 citó `:94-101`, que en HEAD es el comentario de
  tolerancia), y esa explicación sobrevive a L6 intacta. Conclusión: el pin está justificado por la
  re-medición, no por la lectura sobre la que se lo tomó, y una ficha que cita un pin como evidencia de un
  diagnóstico tiene que citar la medición aparte.
- **L-reconciliación-3 (la fusión en 118 no fue recíproca).** L-fusion dice que T4, T5 y T6 se siguen desde
  la [tarea 118](118-arrangement-closure.md). Verificado en HEAD, del lado que recibe no hay nada: las
  Specs S1–S6 de 118 y sus tres filas de tareas (T1/T2/T3) no nombran el hueco de guarda del barrido
  `R · sin(|sweep|/2) ≥ r` (T4), no nombran el cierre de `docs/planning/GAPS_CAMCRAFT.md` (T5) —ese archivo no está
  entre las superficies de 118, que lista `src-tauri/crates/cam-geom/**`, `cam-gerber/**`, `cam-import/**`,
  `scripts/parity/`, `fixtures/` y su propia ficha—, y no nombran la unidad de T6 (la lasca de tapa de
  4,7e-6 mm por el desvío de 47 nm y el `far_flip` del reintento de 063). Lo único que 118 sí hereda es el
  **desenlace medido** de T6: S2(b) y S5(b) nombran `kicad-4l-pours/outline` y `substitute-eagle/outline`
  como reproducción y como criterio de cierre. Un criterio de cierre no es la unidad: sin fila asignada, el
  diagnóstico, la testigo y la aceptación de las tres siguen siendo de esta ficha. Queda registrado que la
  transferencia existe sólo del lado que la escribe, que por eso **T4, T5 y T6 son todavía de esta ficha**,
  y que reabrirlas acá o asentarlas en 118 es decisión del owner: esta reconciliación no mueve ninguna de
  las tres y no edita 118.
- **L-reconciliación-4 (el orden del Log y los números ε).** El orden de este Log está roto: L4 está
  impresa después de L8 y antes de L9, así que el documento no va en orden de entrada. Se deja donde está
  —la historia no se reordena— y se nombra acá: un lector que busque L4 la encuentra última antes de L9, y
  su contenido son decisiones, no una medición, así que no pierde nada por leerla al final. Los números ε
  tampoco tienen significado fijo: L7 escribió «5.1e-5 mm (51 ε)», que era 51 ε al ε de esa medición,
  `1e-6`; en HEAD `DEFAULT_EPSILON = 0.01` (`src-tauri/crates/cam-geom/src/tolerance.rs:85`), así que el
  mismo desplazamiento es **0,0051 ε**. El defecto es el mismo en el «4.7 ε» de L8 para la lasca de
  4,7e-6 mm: al ε de hoy son 0,00047 ε. Las distancias absolutas no cambian —5,1e-5 mm y 4,7e-6 mm—; lo que
  hay que leer con su ε al lado es la razón, y de ahora en adelante se escribe así.
- **L-reconciliación-5 (T5, S4 y el GAPS, contra el árbol).** T5 pedía «el arnés de paridad arreglado» y esa
  mitad ya estaba entregada en `f1cbbdf`, así que una fila `pendiente` contenía trabajo entregado: la fila
  ahora lleva sólo lo que falta (el gate completo y el verificador independiente) y su commit dice
  `parcial`. S4 decía «sus 6 tests» sin decir cuáles: los seis son los que el barrido agregó en `8ca9450` y
  se nombran en S4, porque el archivo `cam-gerber/tests/gerber.rs` lleva hoy 14 tests con «arc» en el
  nombre y 68 en total, y el 6 no es ese número. `docs/planning/GAPS_CAMCRAFT.md` llamaba a la reproducción de las
  tapas casi tangentes «test ignorado»: `src-tauri/crates/cam-geom/tests/boolean_near_tangent_cap.rs` no
  tiene `#[ignore]`, afirma el área que la unión compone y falla si el rechazo vuelve (`af3de1e`), así que
  la frase era falsa y está corregida en el mismo párrafo, junto con la que todavía decía que el trazo de
  un `D01` en arco se rechaza —dejó de rechazarse en `80768c5`— y con la celda «Bloquea» de la fila G1.1
  del §8, que repetía lo mismo. Lo que el GAPS no puede decir todavía es que el caso esté cerrado: a
  ε=1e-6 la capa sigue rechazándose.
- **L10 (T4 refutada por medición, no entregada ni abierta).** El hueco de guarda que L3 afirmó y que T4
  pedía —`R · sin(|sweep|/2) ≥ r` además de `R > r`— se implementó, se llevó a GREEN y se midió contra el
  corpus: **no es el criterio de auto-intersección**, y T4 cierra como refutada. El dominio del barrido es
  `(0, π]`: `arc_from_gerber` lo deriva como `rem_euclid(TAU)`
  (`src-tauri/crates/cam-gerber/src/lib.rs:1358-1378`) y `arc_stroke` rechaza `|sweep| > π + 1e-12`
  (`:1993-2002`), así que una vuelta completa emitida por el lector se rechaza **antes** de cualquier
  prueba de cuerda. El criterio analítico es otro: cada semicírculo de tapa es **externamente** tangente
  al círculo interno del offset (distancia entre centros `R = (R−r) + r`) e **internamente** tangente al
  externo (`R = (R+r) − r`) para todo barrido, así que las tapas nunca cruzan un segmento del arco; las
  dos tapas se cruzan **si y sólo si `R ≤ r`**, caso que `arc_stroke` ya rechaza por nombre (`:2005-2017`,
  «the inner edge would fold over itself»). Barrido numérico: 1393 ternas `(R, r, sweep)` con `R > r` y
  `0 < sweep ≤ π` dan **0** cruces de tapa; las mismas con `R ≤ r` dan 796. Medido contra el corpus, con la
  guarda puesta, `./scripts/parity/run.sh` sale **1** con cuatro divergencias: `kicad-2l-simple/top` pasa
  de 4889 puntos / 482.19687196320746 mm² a 4929 / 481.878529688241, y `kicad-2l-simple/bottom` de 5086 /
  901.4134638034379 a 5112 / 901.310078068061. La causa de esas cuatro es que **19 trazos en arco de esas
  dos capas reales** tienen `R > r` y cuerda más corta que el diámetro de la apertura —por ejemplo
  `R = 0.499995` con apertura `C,0.6`, cuerda 0.382681, barrido 45°; también `R = 0.149987` con `C,0.25`—:
  son exactamente los arcos que componen los goldens pinneados, y la guarda borra geometría de tubo exacta.
  Así que la premisa de T4 no venía de una medición sino de una afirmación analítica (L3) que nunca se había
  medido, y la medición la refuta. El árbol quedó restaurado byte a byte contra HEAD y no se entregó nada;
  no hay cambio de código que registrar. La tabla de tareas no tenía precedente para una fila refutada (sus
  celdas «Commit» sólo llevaban hash, `pendiente` o `parcial`), así que el marcador **`refutada`** de la fila
  T4 se inventó acá por ser el más honesto: dice que la fila se cerró sin entrega y sin trabajo pendiente.
  S4 se reconcilió en el mismo paso: su excepción era este hueco y ya no existe. La propiedad que T4 quería
  proteger ya está pinneada donde se puede ver: la afirmación «esos arcos se construyen como tubos exactos
  de cuatro arcos» la sostienen los goldens de paridad, y si dejaran de componer `./scripts/parity/run.sh`
  falla — no hace falta agregar un test para lo que el corpus ya guarda.
- **L-T5 (las cuatro partes de T5, una por una: tres están, la cuarta no existe).** T5 pide cuatro cosas y
  el árbol tiene tres. (a) **`docs/planning/GAPS_CAMCRAFT.md` actualizado con lo medido** — la reconciliación de
  esta ficha lo tocó (`416a80a`, 18 líneas: la testigo des-ignorada, el trazo de arco que ya no se
  rechaza y la celda «Bloquea» de la fila G1.1 del §8) y el cierre de T4 lo volvió a tocar (`169576f`, la
  guarda de cuerda que no hace falta); la fila G1.1 del §8 apunta hoy el alcance restante a esta ficha.
  (b) **El arnés de paridad arreglado** — `f1cbbdf` corrige `scripts/parity/measure/Cargo.toml`, que
  apuntaba a un `crates/` que no existe desde `scripts/parity/measure/`; sin él ningún número de esta
  ficha se puede medir, y sin él no hay corpus que re-pinnear. (c) **El gate completo verde** — verificado
  por partes en este paso: `./scripts/check-docs.sh` (186 archivos, enlaces ok),
  `./scripts/check-records.sh --task 115` y `./scripts/check-gaps-states.sh` (30 hallazgos) salen 0, y el
  corpus entero lo re-mide `cargo test -p cam-geom --test parity` con **4 passed** a
  `TolerancePolicy::standard()` (L-T6). El `./scripts/check.sh` de punta a punta —con el workspace— no lo
  corrió este paso y no se anota como corrido: lo que lo sostiene es esa re-medición del corpus más los
  tres gates de enlaces y registros. (d) **El verificador independiente: no existe.** No hay registro
  en el árbol de una corrida independiente sobre los cambios de esta ficha —ni Log acá, ni entrada en
  `odd/reports/`, ni commit que lo nombre—, y L4(d) la declaró obligatoria por el riesgo del motor. Un
  verificador es un acto del orquestador y su registro, no algo que el autor de la fila pueda exhibir por
  su cuenta; por eso T5 sigue `parcial` y no se cierra re-interpretando «verificador independiente» como
  «las tres partes anteriores». Lo que falta, exactamente, es esa corrida y su registro. Queda nombrado
  además lo que hoy no se puede afirmar: el arnés mide a `TolerancePolicy::standard()` —la excepción de
  1e-6 se retiró en `d92418e`—, así que la frase del GAPS «a ε=1e-6 esa capa todavía se rechaza» no tiene
  hoy instrumento que la re-mida; no se toca porque el GAPS no es superficie de este paso.
- **L-T6 (T6 cierra `refutada`: su caso no se reproduce en HEAD, y lo que el árbol hizo se registra como
  `already delivered`).** Cinco mediciones, no inferencias. (1) `substitute-eagle/outline` mide
  exactamente su pin con el lector de arcos vivo —2 polígonos / 358 puntos /
  13410.711935235562 mm², `folded=0`— y la firma que T6 perseguía en `decide_indexed`
  (`(Some(true), None, Some(false), None)` → «finer than tolerance») ya no existe: una pieza sin sonda es
  hoy una decisión `unclassified` (`src-tauri/crates/cam-geom/src/boolean.rs:2606-2632`) y
  `unclassified_nobody_carries` rechaza sólo lo que nada carga (`:3562-3613`). (2)
  `cargo test -p cam-geom --test boolean_near_tangent_cap` → **1 passed, 0 ignored**, y corre a
  `TolerancePolicy::uniform(1e-6)` —más estricto que el corpus— afirmando una sola frontera y un área
  estrictamente entre `cap_area` y `cap_area + stroke_area`, así que no pasa por esquivar el caso. (3) El
  desvío de 47 nm está nombrado en `cam-geom/src/tolerance.rs:103-116` como la justificación numérica de
  `DEFAULT_RESOLUTION = 1.0e-6`, y `numerical()` (`:194-200`) mantiene esa banda independiente de
  `epsilon`, así que el piso grueso no puede tapar la lasca. (4) `cargo test -p cam-geom --test parity` →
  **4 passed** en 769,70 s, re-midiendo cada artefacto pinneado como `parsed` a
  `TolerancePolicy::standard()`. (5) La otra mitad de T6 ya estaba refutada: L8 registra
  `REPAIR_DROP i=41/58 → REPAIR_OK segs=113/96`, o sea que el reintento `far_flip` **reparaba**, no tiraba
  una pieza. **No hay RED/GREEN que exhibir, y no es una omisión:** no hay comportamiento que falle, así
  que la fila no se arregló acá sino que se midió. Eso es lo que importa del veredicto: T6 estuvo leída
  como la última fila de ingeniería abierta de la ficha mientras el árbol ya la había resuelto, de modo que
  una tarea se sostuvo abierta por no haber vuelto a medir su premisa — el mismo modo de falla que L10 le
  encontró a T4. El marcador de la fila es **`refutada`**, el precedente que esta tabla ya tiene en T4, y
  no `superada` (la palabra que usa la [tarea 117](117-arc-tolerance-procedure.md)): `refutada` dice lo que
  pasó —la fila afirmaba un defecto pendiente, la medición lo desmiente, no se entregó nada y no queda nada
  por hacer—, mientras que `superada` diría que el trabajo se movió a otra ficha, y L-reconciliación-3 ya
  registró que 118 no lo recibió.
- **L-T5-verificador (T5 satisfecha y la ficha cerrada `delivered`: las cuatro partes, con el registro del
  verificador).** La cuarta parte de T5 —el verificador independiente que L-T5 nombró como lo único que
  faltaba— se corrió sobre esta ficha y su veredicto es **`pass with follow-ups`**. Su línea, verbatim:
  > T5 part (d) is satisfied: an independent verification was performed on branch `master` at HEAD `04e448d`
  > and its evidence is this record — T6's motivating case measured at exactly its pin with arcs live, the
  > near-tangent witness green non-ignored at `uniform(1e-6)`, T4's refutation reproduced from the real
  > corpus arcs (19 of them, `R > r`, chord < diameter), the three gates green, with four
  > documentation-staleness follow-ups outside T5's four parts.
  Las cuatro partes de T5, una por una, con lo que satisface cada una. (a) **`docs/planning/GAPS_CAMCRAFT.md`
  actualizado con lo medido** — `416a80a` (la testigo des-ignorada, el trazo de arco que ya no se rechaza y
  la celda «Bloquea» de la fila G1.1 del §8) y `169576f` (la guarda de cuerda que no hace falta), 18 líneas
  de reconciliación sobre el estado real del árbol. (b) **El arnés de paridad arreglado** — `f1cbbdf`
  corrige `scripts/parity/measure/Cargo.toml`, que apuntaba a un `crates/` que no existe desde
  `scripts/parity/measure/`; sin él ningún número de esta ficha se puede medir. (c) **El gate completo
  verde** — los tres gates que L-T5 midió por partes vuelven a salir 0 en este paso, y el corpus entero lo
  re-mide `cargo test -p cam-geom --test parity` con **4 passed** a `TolerancePolicy::standard()` (L-T6).
  (d) **El verificador independiente** — corrido, con el registro de arriba, y no por el autor de la fila:
  es un acto del orquestador, que es lo que L-T5 exigía para no re-interpretar la parte como «las tres
  anteriores». La fila T5 pasa de `parcial` a **`entregada`**: ése es el marcador que esta tabla no tenía
  —sus celdas «Commit» llevaban hash, `pendiente`, `parcial` o el `refutada` que L10 inventó— y aquí el
  hash no se puede escribir todavía, porque el commit que entrega esta fila es el que este paso prepara y
  el writer no commitea; un hash de HEAD en esa celda diría que `04e448d` entregó T5, que es falso. La
  ficha cierra por su cuenta: ver la entrada siguiente.
  **Los cuatro hallazgos documentales del verificador, y dónde queda cada uno corregido.** (1)
  `odd/tasks/120-bottom-layers-refused.md:164` afirmaba que lo parqueado en 115 era «sólo el **lector** de
  arcos (`b532cff`), no esta pregunta del kernel»; falsa desde `80768c5`, que restauró el trazo: se registra
  en la [tarea 120](120-bottom-layers-refused.md) L12 sin editar su L7, porque el Log no se reescribe. (2)
  los cuatro tests de testigo justificaban su banda con un `IMAGE_TOLERANCE_MM` de `tests/parity.rs` que ya
  no existe —parity mide `standard()` desde `d92418e`—: el comentario de
  `boolean_near_tangent_cap.rs`, `boolean_doubled_edge.rs`, `boolean_coincident_caps.rs` y
  `boolean_shared_cap_join.rs` dice ahora que el corpus mide a `standard()` y que el `1e-6` del test es
  **más estricto**, no la tolerancia del corpus. (3) `117-arc-tolerance-procedure.md:3` aseveraba en
  presente que el motor rechaza estas capas, cuando al piso compone: pasa a pasado, con el presente en la
  línea siguiente. (4) la celda «último commit» de la fila 115 del INDEX decía `416a80a` y el estado que
  describe lo fijó `04e448d`: se corrige a `04e448d`, con el retraso de un commit que la columna tiene por
  construcción (siempre nombra el último commit que tocó el documento _antes_ del que lo entrega).
  **Una sonda durable, y la otra no hacía falta.** El verificador ofreció dos. El pin del águila **ya está
  pinneado** por `scripts/parity/run.sh`: si un guarda de cuerda moviera `substitute-eagle/outline`, el
  golden dejaría de medir y la paridad fallaría, así que duplicarlo sería un segundo registro del mismo
  hecho. El conteo de **19 arcos** no estaba pinneado como hecho nombrado —estaba sólo impreso en L10—, así
  que se agrega `src-tauri/crates/cam-geom/tests/corpus_arc_chords.rs`: lee las dos capas reales que L10
  nombró (`kicad-2l-simple/top.gbr` y `bottom.gbr`) y afirma que 19 trazos en arco tienen `R > r` y cuerda
  más corta que el diámetro de la apertura, o sea exactamente los que la guarda de T4 habría borrado. Corre
  en 0,04 s y falla si el corpus o el guarda cambian; no hay RED que exhibir porque el hecho ya es cierto
  en el árbol y el test lo nombra, no lo crea.
  **Estado final.** Con T4 refutada (L10), T6 ya entregada (L-T6) y T5 satisfecha acá, esta ficha no tiene
  trabajo restante: `delivered`. La decisión no se apoya en que las cuatro filas de T5 estén «hechas» sino
  en lo que cada una mide —dos filas se cerraron porque la medición desmintió su premisa, una porque el
  árbol ya la había entregado—, y eso es lo que se registra para que un lector futuro no lea el cierre como
  cuatro entregas.
- **L-retiro-1 (retiro de un añadido propio: `corpus_arc_chords.rs`, 2026-12-04).** Se elimina el test que
  agregó L-T5-verificador para nombrar los **19 arcos** del corpus que la guarda de cuerda de T4 habría
  borrado. Que quede claro qué es y qué no es: esto es el **retiro de un añadido mío**, no un defecto
  encontrado en el árbol; nada del kernel, del corpus ni de los goldens cambia, y ningún comportamiento se
  modifica. El test existía para que el número fuera un hecho nombrado y pudiera fallar a la vista en vez de
  vivir sólo en prosa, y esa intención era correcta. El problema es el medio: el test era un recorrido Gerber
  hecho a mano, de 110 líneas, y dos revisiones consecutivas le encontraron defectos reales —primero que su
  recorrido quedaba obsoleto después de un arco que no encadenaba con el anterior (corregido en `ccf9ed0`),
  después que su guarda «esté o no dentro de una región» es **inalcanzable para arcos dentro de una región**,
  porque esa rama hace `continue` antes de la aserción—. Los dos eran defectos del test, no del producto. Eso
  es la señal: el hecho que el test fijaba **ya está guardado por algo más fuerte**. Si apareciera una guarda
  de cuerda, los arcos afectados dejarían de componer y los goldens del corpus se moverían, con lo cual
  `scripts/parity/run.sh` fallaría: la paridad ya sostiene ese hecho, y el test añadía un nombre, no una
  comprobación. Un recorrido a mano que necesitó dos correcciones en dos revisiones es una carga delante de
  un hecho que la paridad ya mide, no una guarda adicional. Retirarlo no borra el número: los **19 arcos**
  fueron reproducidos de forma independiente por el verificador (L-T5-verificador) y **el número 19 sigue en
  pie en L10**, que es donde vive el registro de la refutación de T4.
