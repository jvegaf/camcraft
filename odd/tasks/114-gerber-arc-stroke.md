# 114 — G1.1: el trazo de un `D01` a lo largo de un arco

Cerrar la parte medida del hallazgo G1.1 de `docs/GAPS_CAMCRAFT.md`: el lector Gerber rechaza por nombre el trazo de un `D01` a lo largo de un arco (`cam-gerber/src/lib.rs:410-421`), que es cómo KiCad dibuja pistas y contornos curvos. Este cambio lo construye como geometría exacta y des-pinea las dos capas del corpus que hoy están `skipped` para que la paridad mida lo construido.

Estado: `parked` — el barrido exacto está entregado (`8ca9450`, `7e2ccde`) y el lector volvió a rechazar el arco (`b532cff`), porque componerlo en una capa llega a un rechazo de clasificación del motor de conjuntos; ese alcance restante vive en la T6 y la L8 de [115](115-kernel-tangent-composition.md). T3 y T4 quedan `pendiente`: no se des-pinneó nada y G1.1 sigue abierto.

## Surfaces

- `src-tauri/crates/cam-gerber/src/lib.rs`
- `src-tauri/crates/cam-gerber/tests/gerber.rs`
- `fixtures/corpus/*/parity.json`
- `src-tauri/crates/cam-geom/tests/parity.rs`
- `scripts/parity/`
- `docs/GAPS_CAMCRAFT.md`
- `odd/tasks/114-gerber-arc-stroke.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (owner, verbatim).** «arranca con g1.1»; y el alcance elegido: «R1 completo + des-pinear el corpus».
- **S2 (hallazgo que se cierra, verbatim de `docs/GAPS_CAMCRAFT.md`).** «Lector Gerber: lector e imagen de capa cerrados, quedan formas que se rechazan por nombre»; «Las placas con un `D01` en arco o una apertura `RoundRect`: se rechazan, no se aproximan».
- **S3 (exactitud, no aproximación).** El invariante del hallazgo se mantiene: ninguna forma se aproxima a otra. El arco se construye exacto —arco de barrido con tapas redondas— y lo que no se sepa construir se sigue rechazando **por nombre**, con su `Skipped`, nunca con un sustituto aproximado ni un aplanado silencioso.
- **S4 (medido, no ciego).** Una capa pineada `"status": "skipped"` es un «no se mide ahora», y `scripts/parity/compare.py` no la mide. Las dos capas que ejercitan arcos —`fixtures/corpus/kicad-2l-simple/bottom.gbr` y `fixtures/corpus/substitute-altium/silk-top.gbr`— dejan de estar pineadas en el mismo cambio, con `scripts/parity/run.sh --update` como único camino para mover los goldens, y los números nuevos tienen que ser los que el lector realmente construye.
- **S5 (alcance de aperturas).** Se construye el barrido para las plantillas que el corpus y el dialecto medido usan en arcos; cualquier otra sigue rechazándose por nombre. Se decide con la evidencia del corpus, no por ambición.
- **S6 (documentación).** El cierre corrige `docs/GAPS_CAMCRAFT.md` en las tres cosas que el mapa mostró viejas: la mitad «`RoundRect` no tiene constructor» ya es falsa (KiCad emite `%AMRoundRect` y el lector lo expande, `cam-gerber/tests/gerber.rs:19-30`); la cita `:264-270` ya no es el `D02` dentro de `G36`/`G37`; y el estado del hallazgo, su fila de §8 y los conteos de §8/§9 tienen que quedar coherentes. La ficha 036 (`odd/tasks/036-gerber-geometry.md`, delivered, `fc90dda`) se referencia como lo ya cerrado.
- **S7 (no regresión).** Los 58 tests del lector siguen verdes, las capas no afectadas del corpus mantienen sus números, `cam-cli` no cambia su salida para lo que no tiene arcos, y `./scripts/check.sh` queda verde.

## Tasks

| ID  | Tarea                                                                                                                                                                                                   | Specs      | Ruta   | Commit    |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- | ------ | --------- |
| T1  | Barrido de un arco por una apertura circular, exacto y con tapas redondas, junto a `capsule`/`swept_rectangle`, con sus tests de geometría incluidos los degenerados                                    | S3, S5     | worker | `8ca9450` |
| T2  | El lector deja de rechazar el `D01` en arco: construye el barrido para la plantilla soportada y sigue rechazando por nombre las demás; el test de skip se invierte y sobrevive uno para lo no soportado | S2, S3, S5 | worker | `7e2ccde` |
| T3  | Paridad medida: des-pinear las dos capas con arcos, `scripts/parity/run.sh --update`, y verificar que los números nuevos son los que el lector construye                                                | S4, S7     | worker | pendiente |
| T4  | Cierre documental: GAPS §3/§8/conteos con las tres correcciones de S6, INDEX, y el gate completo verde                                                                                                  | S6, S7     | worker | pendiente |

## Log

- **L1 (pedido del owner, verbatim).** «arranca con g1.1», ante la pregunta de alcance eligió «R1 completo + des-pinear el corpus».
- **L2 (mapa de partida, 2026-11-28).** Rechazos del lector, por costo real: **R1** trazo de un `D01` en arco fuera de región (`cam-gerber/src/lib.rs:410-421`), tira el trazo del arco y avanza el punto, el resto de la capa importa; **R2/R3** trazo o flash con plantilla que no sea `C`/`R`/`O`/macro definida (`:1147-1154`, `:537-544`); **R4/R5** primitiva de macro que no sea 1/4/20/21 y primitiva rotada (`:1069-1073`, `:987-991`); **R6** trazo con apertura de macro con bordes curvos o agujeros (`:1394-1424`). El texto del GAPS está viejo en dos puntos: el `RoundRect` ya se expande como macro (solo falla sin macro definida) y la cita `:264-270` ya no corresponde al `D02` dentro de región. La ficha 036 está `delivered` (`fc90dda`) y nunca especificó el arco: G1.1 es trabajo nuevo salvo S6.
- **L3 (la trampa del corpus).** Las dos capas que ejercitan arcos están pineadas `"status": "skipped"` (`fixtures/corpus/kicad-2l-simple/parity.json:7` y la de altium), y `scripts/parity/compare.py:6-11` no mide una capa pineada como skipped. Arreglar el arco sin des-pinear habría dejado la paridad verde sin haber probado nada; el owner eligió el cierre medido.
- **L4 (decisiones).** (a) El barrido vive en `cam-gerber` junto a `capsule` (`lib.rs:1278`) y `swept_rectangle` (`:1229`), que es donde el lector ya construye formas barridas: el lector es el único consumidor y no se inventa un módulo nuevo. (b) `Risk: item 3` — el trazo en arco cambia lo que `cam-import`/`cam-cli import` y el preview reciben, y re-pinea dos capas del corpus que estaban declaradas «no medidas»; la ficha lleva verificador independiente. (c) La ficha 036 no se reabre: su trabajo está entregado y lo que queda es de esta.
- **L5 (parked, 2026-11-28).** The exact swept arc was built and tested (`8ca9450`, `7e2ccde`), and then the reader half was reverted in `b532cff`. The reason is not the geometry: composing the stroke into a layer hits a classification failure in the set kernel. `substitute-eagle/outline.gbr:175-178` draws an arc whose trajectory centre sits 47 nm from the shared Gerber point, the near-tangent cap leaves a 4.7e-6 mm sliver in (104.263553, −50.87) whose probes all fall inside the coincident cap band of the other stroke, and `decide_indexed` refuses with «finer than the tolerance can resolve». A prototype that skips the coincident boundary while probing and widens the retry join fixed eagle but turned `kicad-4l-pours/bottom` from refused into a timeout, so it was reverted and nothing of it survives but the reproduction. That reproduction is the ignored test `src-tauri/crates/cam-geom/tests/boolean_near_tangent_cap.rs`, and the remaining scope is written down in 115's T6 and L8. T3 and T4 stay `pendiente`: no corpus layer was un-pinned, so G1.1 stays open and this document is parked, not delivered.
- **L-reapertura (2026-11-29, mandato del owner).** Parqueda cuando el kernel rechazaba el barrido; el owner
  ordena retomarla («1»), y el bloqueo cambió de lado: la parte de kernel de la
  [tarea 115](115-kernel-tangent-composition.md) quedó resuelta por la [120](120-bottom-layers-refused.md) —la
  testigo de las tapas compartidas a 4,7 nm pasa y está des-ignorada— y la
  [121](121-tolerance-floor-sweep.md) dejó el piso barrido. La geometría exacta del barrido sigue en `8ca9450`
  y el revert en `b532cff`.
  **Lo que se gana, medido y no supuesto:** hoy `top` importa con **82 constructos saltados** y `bottom` con
  **99** — trazos en arco que el lector rechaza. Son cobre real que falta en la placa.
  **Qué tiene que probar esta reapertura:** que las capas siguen componiendo **con el barrido puesto** (es la
  razón por la que se revirtió), cuánta geometría aparece por capa, qué le pasa al tiempo y a los pines de
  paridad —que se mueven por construcción, y se re-pinean una sola vez con número viejo y nuevo—, y qué dicen
  las firmas de vértices de `board_compose_time`. Si una capa vuelve a rechazarse, se para y se reporta: no se
  entrega un árbol donde una capa verde se rompe.
- **L-medición (el barrido re-aplicado: recupera el cobre y frena en dos bloqueos).** Re-aplicado desde
  `8ca9450`/`7e2ccde` (geometría byte a byte igual; el lector sólo agrega los dos `&mut folds` que aterrizaron
  después de `b532cff`): **494 inserciones, 15 borrados** en los dos archivos de `cam-gerber`, y `cargo test -p
  cam-gerber` en **68 passed**. Medición en release, al piso de la app:

  | capa                                            | saltados | contornos | vértices | área mm²                   | tiempo s |
  | ----------------------------------------------- | -------- | --------- | -------- | -------------------------- | -------- |
  | `kicad-2l-simple/top` antes                     | 82       | 109       | 5032     | 477,738490824570420        | 14,54    |
  | `kicad-2l-simple/top` con barrido               | **0**    | 35        | 5104     | **482,196871963207457**    | 18,30    |
  | `kicad-2l-simple/bottom` antes                  | 99       | 152       | 5462     | 896,192640179231603        | 16,30    |
  | `kicad-2l-simple/bottom` con barrido            | **1**    | 64        | 5543     | **901,413463803437935**    | 23,59    |
  | `kicad-4l-pours/outline` antes                  | 12       | 8         | 40       | 35,353549552912028         | 0,00     |
  | `kicad-4l-pours/outline` con barrido            | **0**    | 2         | 53       | **16 790,592263578284474** | 0,01     |
  | `substitute-eagle/outline` antes                | 20       | 20        | 156      | 37,718399121736233         | 0,02     |
  | `substitute-eagle/outline` con barrido, al piso | **0**    | 2         | 161      | **13 410,711935235562123** | 0,04     |

  El residuo de `bottom` está identificado y **no es un arco**: `command 879: a draw with aperture 35 … revisits
  a piece`, pre-existente por aritmética (el archivo tiene exactamente 98 `G02/G03`; antes 98 arcos + éste, ahora
  0 arcos + éste).
  **Dos bloqueos, y por eso no se movió ningún pin:**
  (a) **`substitute-eagle/outline` se rechaza a ε=1e-6** —la tolerancia declarada del corpus— con
  `command 109 … revisits a piece`, que es el arco de 47 nm de la testigo de la
  [tarea 115](115-kernel-tangent-composition.md). **La testigo pasa aislada y la capa que contiene el mismo
  comando se rechaza**: la imagen acumulada cambia la decisión. A 1e-5, 1e-4, 1e-3 y al piso compone idéntico
  (2 contornos, 161 vértices, 0 saltados). Pinearlo como `refused` sería hacerle perder todo el material.
  (b) **`kicad-large-pours/silk-top` (35 arcos) pasa de `parsed` a timeout**: >30 s a 1e-6 y >110 s al piso,
  contra su golden `parsed`.
  **Tiempo:** `top`+`bottom` solos = 41,89 s, ya por encima del techo de placa de 40,38 s antes de las otras
  seis capas; por capa, `top` 18,30 contra 16,44 y `bottom` 23,59 contra 18,70.
  **Ganancias medidas en el resto del corpus:** `kicad-2l-simple/outline` 10,26 → 1210,59 mm² y
  `substitute-easyeda/silk-top` 1322,34 → 1760,23. Paridad con el barrido: 24 → 22 parseados, 17 divergencias;
  de vuelta en HEAD, «the corpus matches its goldens», que es lo que prueba que todas las divergencias eran el
  barrido.
  **No medido y con riesgo alto:** las ocho capas con arcos cuyos goldens están `skipped`
  (`kicad-4l-pours/silk-top` 79 arcos, `substitute-eagle/silk-bottom` 357, `substitute-eagle/top` 22,
  `substitute-eagle/bottom` 16, `substitute-altium/silk-top` 18, `kicad-2l-simple/mask-bottom` 14,
  `kicad-4l-pours/silk-bottom` 12, `kicad-2l-simple/silk-bottom` 4).
- **L-diagnóstico (los dos bloqueos son de la tolerancia del arnés, no de la app).** Atribuido el timeout y
  corregido un dato de L-medición:
  **(b) el timeout es el fallback, disparado por un solo rechazo.** `kicad-large-pours/silk-top` tiene tres
  arcos de los 35 que terminan a **170 nm** del extremo del trazo anterior (KiCad redondea el extremo del `D01`:
  el arco 4111 termina en `(157.5,-75.92517)` y la línea 4109 en `(157.5,-75.925)`). Unir dos tapas de radio
  0,075 con centros a 170 nm se rechaza a 1e-7/1e-6/1e-5 y **compone** a 1e-4/1e-3/1e-2. Ese rechazo hace que
  `flush_pending_unions` descarte el árbol balanceado y aplique **2.214 constructos uno por uno**: 1300 de 2214 a
  los 91,4 s, extrapolado ~265 s, contra **3,44 s** con el barrido apagado. El árbol cuesta 2,66 s en los dos
  casos: la geometría extra cuesta **+0,06 s**; el resto es el fallback.
  **(b′) Reordenar el fallback no es el arreglo, medido:** un fallback por bisección aplica el lote en 5,47 s y
  después **rechaza igual**, en el command 4111. El rechazo se mueve con el orden.
  **(corrección de L-medición)** al piso, `uniform(0.01)`, la capa **compone con el barrido en 3,51 s**
  (395 contornos, 7340 vértices, 8662,348502 mm², 2 saltados) y sus cuatro rechazos de árbol los repara el
  reintento en 0,00 s cada uno. El «>110 s al piso» no reproduce: el timeout es **sólo** la fila de 1e-6.
  **(a) el rechazo de `substitute-eagle/outline` a 1e-6** y éste son la misma clase: par de tapas de igual radio
  casi coincidentes, que en la imagen acumulada no encadenan, y que el reintento de near-miss no repara a 1e-6
  aunque sí a 0,01.
  **Conclusión que decide la ficha:** los dos bloqueos existen **únicamente a ε=1e-6**, la tolerancia que el
  arnés de paridad usa por excepción declarada (121 S5), no la que la app usa. Al piso, el barrido compone.
  La decisión de mover el corpus a la tolerancia real del producto —con su re-pin completo— es del owner, no
  de esta ficha.
- **L-decisión (mandato del owner, verbatim).** Ante la elección entre mover el corpus a la tolerancia real y
  arreglar el kernel a 1e-6, el owner eligió **«a»**: medir el corpus a **0,01 mm** —lo que la app usa— y
  re-pinear **una sola vez**. Consecuencias que la ficha asume y no descubre después:
  el instrumento de paridad deja de correr por excepción a 1e-6 y pasa al piso (su `IMAGE_TOLERANCE_MM` y la
  construcción gemela de `tests/parity.rs` se mueven juntos, o las dos mitades dejan de comparar lo mismo);
  los goldens del corpus se reescriben enteros, artefacto por artefacto, con número viejo y nuevo al lado;
  y como el barrido de arcos **agrega cobre real** (+641,876 mm² en `kicad-large-pours/silk-top`, +4,46 en
  `kicad-2l-simple/top`, +5,22 en `bottom`), el tiempo sube y los pines de `board_compose_time` y el techo de
  placa tienen que re-pinearse **explicando que el delta es geometría recuperada**, no una regresión.
  El defecto del kernel a 1e-6 (tapas de igual radio a 170 nm y a 47 nm que no encadenan en imagen acumulada)
  queda como **deuda de corrección**: hoy ningún usuario lo ve porque al piso el reintento lo repara.
