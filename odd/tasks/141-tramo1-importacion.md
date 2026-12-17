# 141 — Tramo 1: la puerta de importación (O3–O6)

Cuatro olas del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.2), 10 gaps
`G-IMP-*`, declaradas 1.340–2.430 líneas en 8 slices. El oráculo de la ficha 140 probó que esta puerta
no es una ola más: **el aislamiento no mide en ninguno de los seis boards del corpus**, y sin lector
arreglado el oráculo compara negativas en vez de operaciones. Antes de escribirla, la exploración
encontró que el roadmap **atribuye mal** tres de esos rechazos (L3), así que los criterios de abajo
llevan el dueño real al lado.

## Surfaces

- `src-tauri/crates/cam-import/src/`, `src-tauri/crates/cam-gerber/src/`, `src-tauri/crates/cam-excellon/src/`
- `src-tauri/crates/cam-geom/src/boolean.rs` (sólo T4), `src-tauri/crates/cam-model/src/lib.rs` (sólo T3)
- `src-tauri/crates/cam-app/tests/parity_operations.rs` (sólo T0)
- `fixtures/corpus/`, `docs/features/`, `docs/planning/flatcam-parity/`, `odd/tasks/141-*.md`, `odd/tasks/INDEX.md`

## Specs

Cada criterio es **verbatim** del roadmap; el origen es la línea citada.

- **S1 · `G-IMP-02`** — «Un comando acepta `fixtures/corpus/kicad-2l-simple/drill.drl` suelto y produce
  una capa `drill` con 3 herramientas y 88 agujeros, y `mask-top.gbr` suelto produce 126 contornos con
  rol `mask`/`top`.» (`07:213-215`)
- **S2 · `G-IMP-08`** — «Los cinco dialectos importan sin error de línea y sin `Skipped`; uno de ellos
  con geometría idéntica a la de FlatCAM (ε 1e-3).» (`07:213-215`)
- **S3 · `G-IMP-01`** — «Un archivo que declara `%ADD10P,…*%` y sólo hace flashes con `D10` importa
  (`parsed`), no aparece en `warnings`, y su `contour_area_mm2` cae dentro de 1e-3 relativo del de
  FlatCAM para el mismo archivo.» (`07:213-215`)
- **S4 · `G-IMP-09`** — «Un archivo sin cabecera con `T01C0.8` en el cuerpo importa 1 herramienta y sus
  agujeros, y un `R3` produce los 3 agujeros declarados, en las posiciones del archivo.» (`07:229-231`)
- **S5 · `G-IMP-10`** — «Un archivo `INCH,LZ` con coordenadas enteras importa con la misma caja de
  taladro (mm, 4 decimales) que FlatCAM para ese archivo, sin mover ningún agujero.» (`07:229-231`)
- **S6 · `G-IMP-03`** — «`kicad-4l-pours/top` y `kicad-large-pours/bottom` dejan de estar `refused` y su
  área queda dentro de 1e-3 relativo de la que FlatCAM mide para cada una (533 y 266 anillos de su
  lado).» (`07:229-231`)
- **S7 · `G-IMP-05`** — «`import_folder` sobre `fixtures/corpus/kicad-4l-pours` produce una capa por
  artefacto con rol propio para `inner1` e `inner2`, y `unrecognized` queda vacío.» (`07:244-245`)
- **S8 · `G-IMP-06`** — «El documento importado de `kicad-2l-simple/top` expone sus aperturas con tipo y
  medidas, sin ninguna que no haya producido geometría, y `Document::validate` lo acepta.» (`07:244-245`)
- **S9 · `G-IMP-04`** — «Los 16 artefactos pasan a `parsed`, y las 25 capas Gerber que ya lo estaban no
  mueven un solo `points`.» (`07:257-258`) — con la corrección de dueño de L3: de esos 16, ocho se caen
  en el **lector** por macros `%AM`, seis al **componer**, y dos por arcos `G02/G75`.
- **S10 · `G-IMP-07`** — «Un archivo Gerber de taladro importa con el mismo número de agujeros que su
  equivalente Excellon, o se rechaza nombrando el constructo que no se puede leer (nunca con
  «reconocido pero sin geometría»).» (`07:257-258`)
- **S11** — El oráculo deja de llamar «rechazo del lector» a lo que rechaza el kernel: `RefusesTop` hoy
  agrupa tres causas distintas y nombra mal dos de ellas (`cam-app/tests/parity_operations.rs`). Origen:
  hallazgo de L3; sin esto el instrumento sigue mintiendo sobre la causa mientras se arreglan las causas.

## Tasks

- **T0 · S11** — El veredicto del oráculo distingue rechazo de `parse` de rechazo al componer, con el
  código de error que lo prueba. Route: writer. Commit: sí.
- **T1 · O3, S1–S3** — `G-IMP-02`, `G-IMP-08`, `G-IMP-01`. Riesgo item 3 (contratos que otros consumen).
  Surfaces: `cam-import/src/{folder.rs,lib.rs}`, `cam-gerber/src/lib.rs`. Route: writer. Commit: sí.
- **T2 · O4, S4–S6** — `G-IMP-09`, `G-IMP-10`, `G-IMP-03`. Riesgo item 3; `G-IMP-09` además item 6.
  Surfaces: `cam-excellon/src/lib.rs`, `cam-gerber/src/lib.rs` (vía `G-IMP-03`). Route: writer. Commit: sí.
- **T3 · O5, S7–S8** — `G-IMP-05`, `G-IMP-06`. Toca `LayerRole` y `cam-model`. Route: writer. Commit: sí.
  Surfaces: `cam-import/src/folder.rs`, `cam-model/src/lib.rs`.
- **T4 · O6, S9–S10** — `G-IMP-04`, `G-IMP-07`. Depende de T1 para `G-IMP-07`; `G-IMP-04` es el núcleo
  booleano. Riesgo item 3; `G-IMP-07` además item 6. Surfaces: `cam-geom/src/boolean.rs`,
  `cam-import/src/folder.rs`. Route: writer. Commit: sí.

## Log

- **L1** — «haremos todo, elige tu el mejor orden» (2026-12-12), tras pedir el estado de Engram y ODD.
  Autoriza ejecutar las 34 olas del roadmap de 138; el orden elegido pone Tramo 1 inmediatamente después
  del Tramo 0.
- **L2** — Por qué este tramo es el cuello de botella: el oráculo de O1 (ficha 140) midió que el
  aislamiento no tiene número en ningún board del corpus. Tres boards se caen por el lector
  (`kicad-4l-pours`, `substitute-eagle`, `substitute-easyeda`) y tres por la operación. Mientras eso
  siga así, `G-IMP-*` no puede cerrarse «como FlatCAM mide» y el Tramo 3 no tiene programa que comparar.
- **L3** — Corrección de atribución antes de escribir una línea (exploración con evidencia
  `path:line`): el roadmap y el oráculo dicen «rechazo del lector» para los tres `top`, y **no es el
  mismo caso**. (a) `kicad-4l-pours/top.gbr`: rechazo real de `parse` — su macro `FreePoly0` cierra con
  `,$1*%`, rotación 180 ≠ 0, y `no_rotation` devuelve `Unsupported` (`cam-gerber/src/lib.rs:1653-1666`,
  llamado `:1719`). Lo cubre `G-IMP-03` (T2), verbatim. (b) `substitute-eagle/top.gbr`: `parse` **pasa**
  (marcos `C`/`R`/`O`, sin `%AM`); se cae al componer la imagen con «revisits a piece». (c)
  `substitute-easyeda/top.gbr`: `parse` también pasa; se cae al componer, pero por **otra** causa —
  `unclassifiable sliver` en el comando 837. (b) y (c) no están nombrados en ninguna línea de O3–O6: sólo
  los cubre `G-IMP-04` en agregado, y el título de ese gap dice «the arrangement revisits a piece», que
  no describe ni a los 16 artefactos (ocho son rechazo de macro en el lector) ni al caso easyeda. La
  ficha no hereda esa atribución: T0 corrige el veredicto del oráculo y S9 lleva el desglose 8/6/2.
- **L4** — Decisiones de orden dentro del tramo: T1, T2 y T3 tocan crates distintas y pueden ir en
  carriles paralelos; T4 espera a T1 (`G-IMP-07` se construye sobre la entrada documental) y es la única
  que toca el núcleo booleano. T0 no depende de nada y entra primero porque corrige la etiqueta con la
  que se van a juzgar los otros cuatro.
- **L5** — Decisión sobre el tercer inciso de S3 (`%ADD10P` con área dentro de 1e-3 del de FlatCAM
  «para el mismo archivo»): **no existe ese archivo en el repositorio** — los 48 Gerbers del corpus usan
  C/R/O o macros, y `fixtures/baseline/*.json` no tiene medición de una apertura `P`. Se elige la
  lectura honesta: el archivo `%ADD10P` debe importar `parsed` sin aviso, con la geometría que construye
  la referencia (vértices en 2πi/n, radio `diam/2`, rotada por los grados declarados, que es lo que hace
  `_add_flash_to_buffers` de FlatCAM) y área igual a la suma analítica; la comparación ε 1e-3 contra un
  número commiteado de FlatCAM se queda sobre el artefacto del corpus que sí lo tiene. Se descartaron
  agregar el fixture y re-medir (este host no tiene FlatCAM-Plus 1.3.6 sobre Python 3.14.4, así que su
  número sería otro baseline, que es lo que el propio README de baselines prohíbe) y diferir el inciso.
  Hallazgo abierto para el dueño del corpus: falta un artefacto `%ADD10P` en `fixtures/corpus/`. **Pagado en la ficha 150 (Tramo 7)** (DEBT-004): el host de referencia sí existe (`/tmp/flatcam-3144/bin/python`), el artefacto vive en `fixtures/gerber/polygon-aperture.gbr` porque el corpus está fijo en seis tableros y cada uno promete ocho roles y procedencia `kicad-cli`, y su medición de FlatCAM (`contour_area_mm2` = 7.794228634059946 mm²) quedó en `fixtures/gerber/polygon-aperture.flatcam.json`; el test del tercer inciso está en `src-tauri/crates/cam-import/tests/artifact.rs`.
- **L6** — Corrección de documentación en la misma unidad, por la misma regla que el código: la página de
  `board-import` describe sólo la entrada por carpeta y las filas C-IMP-04/05/06/08 de `02` subestiman
  el lector después de O3 (`%FSTAX`, `G70`/`G71`, bloque FS/MO combinado, apertura `P`).
- **L7** — Fuera de la unidad, y por eso queda dicho: el gesto de UI para abrir un archivo suelto (el
  diálogo vive en `src/routes/workbench/+page.svelte` con su test; el backend ya no necesita cambios) y
  el comando de `cam-cli` para importar un archivo, que sigue siendo sólo por carpeta.
- **L8 — corrige a L3 y deja en duda el reparto 8/6/2 de S9.** T0 hizo lo que tenía que hacer y midió lo
  que yo había inferido: **ningún board del corpus se cae hoy en `parse`.** Los tres `top` se rechazan al
  **componer la imagen**. `parse` no evalúa macros (`parse_am` sólo las guarda), `macro_region` y
  `no_rotation` sólo se alcanzan desde el constructor de imagen (`cam-gerber/src/lib.rs:767`, `:1831`), y
  el error al construir la forma de un flash se empuja a `skipped` en vez de propagarse (`:795-805`). El
  rechazo real de `kicad-4l-pours/top` es el mismo que el de eagle — encadenar «revisits a piece», en el
  comando 20150 — no la rotación de su macro. Consecuencia para T2: aceptar 180° convierte un `skipped`
  en geometría, o sea que `G-IMP-03` (533 anillos) **no se cierra sólo con eso**: el bloqueo observado es
  el booleano. Lo que queda del reparto 8/6/2 de S9 —que salió de `02:184-189`— hay que medirlo antes de
  usarlo como criterio: al menos su parte de «ocho por macros en el lector» no se sostiene con este
  código. El veredicto por etapa está commiteado en `049de11` y es ahora el instrumento que lo mide.
- **L9** — Decisión de mantenimiento de la matriz: `06-matriz-de-paridad.md` se corrige **una vez por
  tramo**, no por tarea. El lector de O3 la dejó contradiciendo a `02` en seis filas, y corregirla tras
  cada ola significaría reescribir las mismas filas tres veces y revisar tres veces la misma agregación.
  Una pasada al cerrar el tramo, con el estado final en la mano, produce un diff que se revisa de una
  vez. Mientras dure el tramo, `02` es la fuente de verdad del dominio y `06` se lee sabiendo que está
  atrás.
- **L10** — Política de citas, decidida tras pagarla tres veces en este tramo: el re-anclaje de
  `path:line` es **un barrido por tramo**, no trabajo de cada writer. Cada ola mueve decenas de
  anclas —O3 movió 75 en 13 páginas, O4 ya rompió 16 en tres— y cada writer que las persigue quema
  turnos en dígitos que el siguiente cambio vuelve a mover. Consecuencia aceptada y dicha: los
  commits intermedios del tramo pueden tener el gate de citas rojo; el barrido se corre una vez al
  cerrar, con el código quieto, y el tip es el que tiene que estar verde. La matriz `06` (L9) entra
  en esa misma pasada: es la agregación, y se corrige cuando el dominio terminó de moverse.
- **L11** — Tercer rechazo por presupuesto, y ya es estructural: la review nativa de O3 (`d5ff05f`, aislado
  en un worktree) murió en `lens_context_budget_exceeded` igual que el primer intento de O2. Lo que se
  aprende con los tres intentos juntos: el techo del revisor está por debajo de una ola con sus tests
  (O2 pasó con 315 líneas en 4 paths; O3 tiene 26 paths y ~4.100 líneas). Consecuencia de entrega, no de
  código: **la entrega va encadenada** — cada ola se parte en tramos revisables por debajo del techo y
  cada tramo se revisa cuando es HEAD. Ese troceo se hace **una vez, al cerrar el tramo**, junto con el
  barrido de citas (L10) y la matriz (L9): partir la historia ahora sería partirla otra vez cuando
  aterricen O4 y O6 sobre los mismos archivos. Mientras dure el tramo no se insiste con la review: el
  proveedor dice explícitamente que reintentar el mismo candidato no puede funcionar.
- **L12** — Cierre de O4 (`070728a`). S4 y S5 verdes; **S6 medido y no cierra acá**: los dos boards siguen
  `refused` con el texto **byte-idéntico** al build base —«the arrangement revisits a piece», en el batch
  booleano— y el lector ya está completo para ambos (los macros rotados de `top` construyen y su caja
  volteada es la negación de la sin voltear). **`G-IMP-03` se muda a T4**, que es quien toca `cam-geom`.
  Dos re-pins acompañan la medición, ambos justificados: `kicad-4l-pours/mask-top` (938,97 → 960,57 mm²,
  8 pads que antes se *skipeaban*; el gap relativo contra FlatCAM pasa de 2,2e-02 a **7,6e-05**) y
  `substitute-eagle/mask-bottom` (608 → 620 anillos, **620/620 con FlatCAM**). Riesgo declarado: el bound
  de `kicad-4l-pours/silk-top` bajó de 114 a 105 s porque `--update` lo deriva de una corrida de ~70 s; la
  capa tarda 70–80 s, así que ese margen es más fino que antes y hay que re-derivarlo en una pasada quieta
  al cerrar el tramo. Decisión sobre las citas corridas fuera de superficie: **C** — se dejan rojas hasta
  el barrido único del tramo (L10), que ya incluye `06` (14 `symbol-miss` en `threat-model` y `06`).
- **L13** — Riesgo de compatibilidad que quiero en el registro: la escala LZ/TZ se implementó espejando
  `parse_number` de FlatCAM, y esa regla parece tener las dos ramas intercambiadas respecto del significado
  estándar de LZ y TZ. Para un archivo con el campo completo las dos lecturas coinciden (el caso del
  criterio); para uno que escriba menos dígitos, replicamos la década de FlatCAM, no la convencional. Es
  paridad, que es el objetivo de la ficha, y queda dicho en `02` §5.3 — pero si algún día se lee un archivo
  real de un fabricante con supresión parcial, este es el primer lugar donde mirar.
- **L14** — Cierre de O5 (`aed24fc`). S8 se autorizó por la ruta A (agregar el campo al modelo y aceptar los
  literales mecánicos) porque la tabla de aperturas tiene que vivir en el documento: es lo que `G-EXP-14`
  necesita para re-emitir, y dejarla sólo en el resultado del import la bloquearía. El esquema **no subió de
  versión**: una variante nueva de rol y un campo opcional son aditivos bajo la regla documentada, `apertures`
  se omite cuando está vacío, y la carga de un payload anterior está probada en las dos direcciones.
  **S7 no cierra del todo y el commit lo dice:** `inner1`/`inner2` ya tienen rol y dejan de ser
  `unrecognized`, pero el kernel todavía rechaza esas dos capas, así que `import_folder(kicad-4l-pours)` no
  produce capa para ellas hasta que T4 las componga. La cláusula del corpus de S7 **viaja con T4**.
  Desvío aceptado y registrado: el writer tocó `src-tauri/src/lib.rs` (una línea del helper de test `Layer`)
  que mi lista enumerada no incluía; sin ella el workspace no compila, así que se acepta y se deja dicho.
- **L15 — el kernel cambió el mapa del tramo (`cam-geom/src/boolean.rs`, aún sin commitear).** `G-IMP-03`
  **se cumple**: `kicad-4l-pours/top` y `kicad-large-pours/bottom` dejan de estar `refused`, con áreas a
  **6,17e-05** y **1,46e-05** relativas de las de FlatCAM (y `bottom` con 266/266 anillos). `G-IMP-04` va
  **10 de 16**: el corpus pasa de 38 a **48 de 54 artefactos** parseados, y de los 44 que ya parseaban no se
  movió **ni un punto** (`compare.py`: 40 divergencias, todas en los diez que cambiaron de veredicto).
  El arreglo no ensanchó ninguna banda ni borró ninguna negativa: era una **puerta de presupuesto** —el
  reintento de reparación estaba limitado por cantidad de piezas en vez de por extremos colgantes, que es la
  pregunta correcta—. El reparto 8/6/2 del roadmap **no sobrevivió a la medición**: **cero de los 16 se caen
  en `parse`**; el reparto medido es 14 en el batch booleano y 2 por la política de coincidencia.
- **L16 — Las seis negativas que quedan son honestas y cada una tiene su número.** Cuatro llevan vértices de
  grado 3 y el reintento declina por diseño esos grafos (se probó relajarlo y las cuatro siguen negándose,
  así que la guarda no es lo que las bloquea); una de ellas además tiene su par de extremos colgantes más
  cercano a **1,575 mm**, o sea que ahí la pieza se perdió de verdad y emparejarla sería inventar geometría.
  Las otras dos fallan por la banda de coincidencia por **43 pm** y **0,83 nm**, y ensanchar la banda a 3 es
  exactamente lo que la ficha 122 midió y rechazó: le costaba dos capas de cobre al board más chico del
  corpus. Se prefieren negativas con nombre a un pase ensanchado.
- **L17 — Lo que T4 deja dicho y no cierra.** (a) Dos de las diez capas nuevas superan la tolerancia de área
  de 1e-3 contra FlatCAM (`kicad-4l-pours/silk-bottom` **3,40e-03**, `substitute-eagle/top` **1,58e-03**);
  el árbol ya convive con 1,17e-02 y 5,80e-03, así que es divergencia medida y anotada, no regresión.
  (b) Los conteos de anillo difieren de FlatCAM en cinco de las diez, y son mayores que en las capas que ya
  parseaban: tema para la pasada de geometría del tramo, no para este. (c) `RETRY_REPAIR_MAX_DEGREE1 = 4096`
  es una **decisión de política** con su medición al lado (máximo del corpus 1624); si un board futuro supera
  ese número vuelve a la negativa, nunca a una respuesta equivocada. Es el único número de este cambio que un
  revisor debe discutir.
- **L18 — Hallazgo de gate, atribuido con corrida y no con opinión.** `cargo test --workspace` falla en
  `cam-ui --test shell`: `start::a_recent_row_opens_the_path_it_remembers` y
  `start::pressing_new_project_on_the_start_screen_starts_one` reciben `actions: []`. **Es preexistente:**
  los mismos dos tests fallan en `ed02b4e` (7 passed / 2 failed, `cam-ui` filtrado a `start::`). No es de
  este tramo y no lo arreglo acá —`cam-ui` es la interfaz heredada, sin trabajo nuevo por la Puerta A—, pero
  queda dicho y con evidencia. Dos consecuencias de proceso: (a) el paso de Rust de `check.sh` corre
  `cargo test --manifest-path src-tauri/Cargo.toml` **sin `--workspace`**, así que el gate local nunca ejecuta
  los tests de las crates miembro — todo lo verde de este tramo se verificó con `-p` explícito y con una
  corrida `--workspace` mía; (b) mientras esos dos tests sigan rojos, «la suite del workspace está verde» es
  una frase que no se puede decir, y lo correcto es decir **cuál** está roja y por qué es de antes.
- **L19 — Review nativo del kernel: aprobado** (`review-9308cf85663f03c6` sobre `193ee09` aislado, lentes
  `risk` y `reliability`). Entró porque ese commit, solo, sí cabe en el presupuesto del revisor — la lección
  del tramo es que el candidato es **el commit**, no la ola. Tres hallazgos no bloqueantes, cerrados en
  `a457f64`: (R3-003) el techo nuevo de reparación no tenía prueba en su borde, y ahora hay un test que
  compone en `d1 = 4096` y se niega en `4100`, con RED observado contra el kernel anterior — o sea que la
  prueba habría cazado la regresión, no la describe; (R3-001) las dos capas fuera de tolerancia quedan en
  una lista nombrada que el test exige exacta, en vez de una exención vacía o un comentario que se pasa por
  alto; (R3-002) los asserts de reloj fuera: un test que falla en una máquina lenta con geometría correcta
  enseña a ignorar el rojo. Costo del test nuevo: 0,6–0,9 s.
- **L20 — Publicación (decisión del humano, 2026-12-13): PRs encadenados sólo donde hubo riesgo alto.**
  La historia se reordenó una vez para que el kernel quede contiguo y su diff no arrastre documentación;
  el árbol del tip es idéntico al de antes del reorden (`git diff` de árboles vacío). **Resultado final:**
  **#53** `.cmc` (riesgo item 1, revisado) → **#58** oráculo + `R3-001` → **#59** Tramo 1 consolidado
  (O3–O6 + cierre). Los tres mergeados en `master`; ramas borradas.
- **L21 — Dos lecciones de la publicación, pagadas en vivo.** (a) `gh pr merge --delete-branch` **cierra el
  PR hijo**: al borrar la base de #54, GitHub lo cerró y no permite reabrirlo; hubo que recrearlo como #58.
  En una cadena no se borra una rama mientras un hijo la tenga de base. (b) **El gate de citas hace que un
  PR intermedio de una cadena código/documentación deje `master` rojo**: #55 falló con ~30 `symbol-miss`
  porque los anclajes se re-anclan en el PR de cierre. Un PR grande y verde vale más que tres rojos que se
  mergean igual; y el aislamiento que importaba —el de la revisión del kernel— ya había ocurrido donde se
  decide, en su commit. Corolario: re-targetear un PR a otra base **no dispara CI** (`edited` no está en
  los triggers); se dispara a mano con `gh workflow run ci.yml --ref <rama>`.
