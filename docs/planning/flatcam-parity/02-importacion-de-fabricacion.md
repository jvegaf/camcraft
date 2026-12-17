---
page-id: 37
title: "Importación de fabricación: FlatCAM vs Camcraft"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Importación de fabricación: FlatCAM vs Camcraft

Responde una pregunta: qué hace FlatCAM al leer datos de fabricación —Gerber RS-274X, Excellon,
aperturas, polaridad, regiones, macros, roles por archivo y ensamblado de un tablero— y qué hace hoy
Camcraft, verificado contra su código y no contra su documentación. Deliberadamente **no** cubre el
ciclo de vida del documento ni el visor (ficha 01), la autoría de geometría (03), las operaciones y
postprocesadores (04) ni los escritores de exportación y la CLI (05); las capacidades de FlatCAM que
caen en esas fichas aparecen en el registro sólo para marcar su dueño y no se evalúan aquí, salvo las
tres que T11 encontró delegadas a un dueño inexistente (C-IMP-27, C-IMP-43, C-IMP-44): ésas se
clasifican aquí porque ninguna otra ficha del set las tiene.

## 1. Alcance y fuentes

Las citas de FlatCAM van como `flatcam:<ruta>:<línea>`: lo que sigue al prefijo es la ruta relativa a
la raíz de su repositorio, `/home/th3g3ntl3man/Code/flatcam` —`flatcam:docs/glossary.md:23` es
`<raíz>/docs/glossary.md`, línea 23—, con la línea, el rango `N-M` o la lista `N,M` detrás. Se
comprueban a mano abriendo esa ruta en ese checkout, y `scripts/check-citations.sh` no las juzga: sólo
lee rutas de este árbol, y una ruta con esquema no lo es. La tabla siguiente enumera las fuentes con su
ruta absoluta y el alias `F<n>` de cada fila. Las de Camcraft son rutas del árbol y sí las verifica.

| Fuente | Ruta absoluta | Qué se leyó |
|---|---|---|
| F1 | `/home/th3g3ntl3man/Code/flatcam/docs/architecture/c4-containers.md` | El contenedor único y la capa de parsers (`flatcam:docs/architecture/c4-containers.md:103`): un proceso, un objeto por archivo. |
| F2 | `/home/th3g3ntl3man/Code/flatcam/docs/architecture/nfr.md` | Import por lotes (`flatcam:docs/architecture/nfr.md:38`) y el hecho de que no hay límite de escala ni latencia declarado. |
| F3 | `/home/th3g3ntl3man/Code/flatcam/docs/glossary.md` | Vocabulario: apertura (`flatcam:docs/glossary.md:23`), macro (`flatcam:docs/glossary.md:33`), Gerber (`flatcam:docs/glossary.md:158`), Excellon (`flatcam:docs/glossary.md:111`), polaridad (`flatcam:docs/glossary.md:221`), región (`flatcam:docs/glossary.md:251`), ranura (`flatcam:docs/glossary.md:260`). |
| F4 | `/home/th3g3ntl3man/Code/flatcam/docs/features/gerber/README.md` | Casos de uso, componentes, entradas externas y la tabla de preferencias `gerber_*`. |
| F5 | `/home/th3g3ntl3man/Code/flatcam/docs/features/gerber/data.md` | El contrato de datos del objeto Gerber: tabla de aperturas, macros, `is_lpc`, `follow_geometry`. |
| F6 | `/home/th3g3ntl3man/Code/flatcam/docs/features/gerber/flows.md` | Import con sus mensajes de fallo y export. |
| F7 | `/home/th3g3ntl3man/Code/flatcam/docs/features/gerber/states.md` | La máquina de estados del parser y sus hallazgos. |
| F8 | `/home/th3g3ntl3man/Code/flatcam/docs/features/excellon/README.md` | Casos de uso, componentes, codificaciones, preferencias `excellon_*`. |
| F9 | `/home/th3g3ntl3man/Code/flatcam/docs/features/excellon/data.md` | Contrato de datos: herramientas, agujeros, ranuras, formato y ceros. |
| F10 | `/home/th3g3ntl3man/Code/flatcam/docs/features/excellon/flows.md` | Import con sus mensajes de fallo y export. |
| F11 | `/home/th3g3ntl3man/Code/flatcam/docs/features/excellon/states.md` | Máquina de estados cabecera/cuerpo, ruteo y hallazgos. |

De Camcraft se leyó su documentación como declaración de intención —`docs/features/board-import/`
(`README`, `data`, `flows`), `docs/architecture/{c4-context,c4-containers,nfr}.md`— y, como evidencia,
el código: `cam-gerber/src/lib.rs`, `cam-excellon/src/lib.rs`,
`cam-import/src/{lib,folder,document,report,naming}.rs`,
`cam-model/src/lib.rs`, `cam-geom/src/boolean.rs` y `src-tauri/src/lib.rs`. Las cifras medidas salen de
`fixtures/corpus/*/parity.json` (goldens de Camcraft, re-pinados el 2026-12-04), `fixtures/baseline/*.json`
(medición de FlatCAM-Plus 1.3.6, pinada el 2026-11-15) y `odd/reports/flatcam-baseline.md`.

## 2. Capacidades de FlatCAM en este dominio

### 2.1 Gerber

Un archivo es un objeto del proyecto: `GerberObject(FlatCAMObj, Gerber)`
(`flatcam:docs/features/gerber/data.md:17`), con `kind` `gerber`,
abierto desde *File → Open Gerber* por un filtro de extensiones `.gbr .gtl .gbl .pho .art …`
(`flatcam:docs/features/gerber/README.md:105`) y
una llamada `open_gerber` por archivo seleccionado en un hilo de trabajo
(`flatcam:docs/features/gerber/README.md:90`).

El contrato de datos (`flatcam:docs/features/gerber/data.md:17-19`) no tiene esquema ni base de
datos: la tabla de aperturas `tools[id]`
—tipo `C`, `R`, `O`, `P`, `AM` más una `REG` sintética para una región sin apertura—, los
`aperture_macros[name]` acumulados de `%AM`, la polaridad activa `is_lpc`, el `solid_geometry` ya unido y
un `follow_geometry` con la línea central de cada camino
(`flatcam:docs/features/gerber/data.md:83,86,88,95`). Se persiste entero en el
proyecto como volcado de atributos.

El parser es una máquina de estados por archivo: `AwaitingFormat → FormatKnown`, con `PathOpen` para
trazos y `RegionOpen` entre `G36` y `G37`; `%FS`, `%MO`, `%ADD`, `%AM` y `%LP` cambian el significado de lo
que sigue, y `D01/D02/D03` lo dibujan (`flatcam:docs/features/gerber/states.md:60-88`). La polaridad
es ortogonal a esos estados: un flag que
decide si el polígono en curso se guarda como `solid` o como `clear`
(`flatcam:docs/features/gerber/states.md:91`).

Las decisiones de tolerancia están en preferencias, no en el archivo: unidades por defecto `IN` y ceros
`L` cuando el archivo calla (`flatcam:docs/features/gerber/README.md:112-113`),
`gerber_circle_steps` segmentos por círculo (`flatcam:docs/features/gerber/README.md:114`), unión
por `MultiPolygon.buffer` con ida y vuelta de ±1e-8 y simplificación opcional
(`flatcam:docs/features/gerber/README.md:115-118`), y limpieza
de aperturas que no produjeron geometría (`flatcam:docs/features/gerber/README.md:119`).

Los fallos son mensajes de barra de estado, uno por archivo: archivo ausente, error de apertura,
`ParseError`, geometría vacía —no se crea objeto—, apertura `Dnn` nunca definida —el objeto **sí** se crea
y se avisa `The Gerber file is DAMAGED`— (`flatcam:docs/features/gerber/flows.md:63-70`). Dos
constructos del propio documento están
declarados como no implementados: las coordenadas incrementales `%FS` grupo 2 y `G90/G91`, que se
registran en el log y se descartan (`flatcam:docs/features/gerber/states.md:122-125`).

### 2.2 Excellon

Un archivo es un objeto con una tabla de herramientas por número (`tools[id]['tooldia']`), los agujeros
`drills` y las ranuras `slots` de cada herramienta, y una copia por herramienta de las preferencias de
taladrado (`flatcam:docs/features/excellon/data.md:90-93`). La geometría se materializa en
`create_geometry` como polígonos de Shapely con
`excellon_circle_steps` segmentos por círculo (`flatcam:docs/features/excellon/README.md:112`).

La gramática cubre cabecera entre `M48` y `M95`/`%`, modo *headerless* cuando no hay cabecera, cambio de
herramienta `Tn`, agujero `X..Y..`, ranura `G85`, repetición `R<n>` y ranura ruteada `G00`/`G01` con su
propio estado (`flatcam:docs/features/excellon/states.md:64-88`). Unidades y ceros se declaran en el
archivo o se asumen desde preferencias
(`INCH`, `T`, `2:4` en pulgadas, `3:3` en métrico:
`flatcam:docs/features/excellon/README.md:108-111`); el decodificador prueba `cp1252`, `cp850`,
`utf-8` y `utf8` en ese orden (`flatcam:docs/features/excellon/README.md:101`).

Fallos: codificación ilegible, excepción de parseo con línea, `G20`/`G21` (archivo que en realidad es
G-code) que se reporta y luego termina en `No geometry found in file`, ausencia de diámetros resuelta con
diámetros sintéticos y aviso, y `No geometry found in file` cuando ninguna herramienta tiene geometría
(`flatcam:docs/features/excellon/flows.md:57-64`). El parser arrastra además manejo explícito de
Allegro, Altium/Sprint-Layout y PCB Wizard
(`flatcam:docs/features/excellon/README.md:140-142`).

## 3. Estado de Camcraft, verificado contra código

### 3.1 Lo que existe

**Dos lectores, y ninguna entrada documental para cada uno por separado.** `cam-gerber::parse`
produce un `Gerber` con `format`, `units`,
`apertures`, `macros`, `commands` y `attributes` sin interpretar
(`src-tauri/crates/cam-gerber/src/lib.rs:199-219`), y una segunda pasada —`image_reporting`— convierte el
flujo de comandos en una imagen booleana y devuelve **qué constructo se saltó y por qué**
(`cam-gerber/src/lib.rs:358`). `cam-excellon::parse` produce `Excellon { units, tools, features }` con
`Feature::Hole` y `Feature::Slot` (`cam-excellon/src/lib.rs:93-112`, `:114-122`), en milímetros, con el número de
herramienta en cada feature.

**Dos caminos documentales: la carpeta y el archivo suelto.** `import_folder` lee un directorio, sólo su primer nivel,
ordenado por nombre (`cam-import/src/folder.rs:220,241,221-240`); `detect_role` decide rol y lado por nombre
y por contenido (`cam-import/src/folder.rs:353`); `parse_layer` elige el lector por extensión y rol
(`cam-import/src/folder.rs:700-706`); `assemble_document` agrupa por par `(role, side)`
(`cam-import/src/folder.rs:878`) y descarta capas sin entidades (`cam-import/src/folder.rs:917`). Desde
`G-IMP-02` un Gerber o Excellon suelto tiene entrada propia: `import_artifact`
(`cam-import/src/folder.rs:155`) usa el mismo `detect_role`, el mismo `parse_layer` y el mismo
`assemble_document`, así que las dos entradas no pueden discrepar sobre qué es un archivo ni sobre qué
rol tiene; el comando `open_board_sources` recibe una ruta y despacha por lo que nombra
(`src-tauri/src/lib.rs:1005-1025`). `detect` sigue conociendo sólo `dxf` y `svg`
(`cam-import/src/lib.rs:209`), porque un archivo de fabricación suelto entra por su lector y no por esa
detección.

**Roles y lados como tipos del modelo.** `LayerRole` tiene nueve variantes —`CopperTop`, `CopperBottom`,
`CopperInner1`, `CopperInner2`, `Mask`, `Silk`, `Outline`, `Drill`, `Keepout`— (`cam-model/src/lib.rs:230`), `Side` tiene tres
(`cam-model/src/lib.rs:263`) y `Provenance` cuatro campos opcionales (`cam-model/src/lib.rs:275`). La
detección por nombre cubre extensiones por rol (`gts`, `gto`, `gm1`, `drl`, `gtl`, `gbl`, `g1`, `g2`, …) y familias de
nombres (`cam-import/src/folder.rs:366-596`); la de contenido lee `%TF.FileFunction` —`profile`, `copper`,
`soldermask`, `legend`/`silkscreen`, `plated`/`nonplated`/`drill`— y la firma `M48`
(`cam-import/src/folder.rs:597-635`). El cobre interno tiene rol propio desde `G-IMP-05` (T3): `inner1`/`inner2`
por nombre y `Copper,L2,Inr`/`Copper,L3,Inr` por contenido producen `CopperInner1`/`CopperInner2` con
lado `Both`, así que dos archivos internos son dos capas y no se agrupan con el cobre exterior; una
capa interna más allá de la segunda no tiene rol y queda `unrecognized` en vez de pintarse como una
de las dos que existen (`cam-import/src/folder.rs:646-690`).

**Diagnóstico como dato, no como mensaje.** `ImportReport` cuenta contornos, curvas aplanadas,
constructos convertidos y guarda la lista de `Skipped` con su ubicación (`cam-import/src/report.rs:15-43`);
`FolderImport` devuelve además `unrecognized`, `warnings` y un tiempo por capa
(`cam-import/src/folder.rs:61-88`). Lo que no se puede leer no se adivina: un diámetro de agujero nunca baja
de 0,002 mm (`cam-import/src/folder.rs:897`), una ranura de longitud cero se importa como agujero y se avisa
(`cam-import/src/folder.rs:788-801`), y una feature que nombra una herramienta indefinida rechaza la capa
entera con su razón (`cam-import/src/folder.rs:825-831`). Los rechazos de carpeta son dos y nombrados:
`ImportError::Io` y `NothingImported` (`cam-import/src/folder.rs:304`); el host los publica como
`board_sources_import_failed` (`src-tauri/src/lib.rs:1601-1680`).

### 3.2 Números medidos sobre el corpus

`fixtures/corpus/` son 54 artefactos de seis tableros; `parity.json` fija lo que este árbol mide, y
`fixtures/baseline/` lo que midió FlatCAM-Plus 1.3.6.

| Medición | FlatCAM | Camcraft | Fuente |
|---|---|---|---|
| Artefactos importados | 51 de 54 | **48 de 54** | `odd/reports/flatcam-baseline.md:16`; `scripts/parity/README.md:208` |
| Artefactos rechazados | 3 | **6** | ídem |
| `timeout` / `skipped` / `error` | 0 | **0** | `scripts/parity/README.md:208` |
| Archivos de taladro con el mismo número de herramientas y features | 6 de 6 | **6 de 6** | `odd/reports/flatcam-baseline.md:30-31` |
| Capas Gerber que ambos leen y coinciden en área (ε relativo 1e-3) | — | **35 de 39** | `fixtures/corpus/*/parity.json` contra `fixtures/baseline/*.json` |
| Capas que sólo FlatCAM lee | — | **6** | ídem |
| Capas que sólo Camcraft lee | — | **3** | ídem |

Contando los dos conjuntos por artefacto: 45 `parsed` en ambos, 6 que sólo FlatCAM lee —los seis que este
árbol rechaza: `substitute-altium/bottom`, `inner1` e `inner2`, `substitute-eagle/silk-bottom` y
`substitute-easyeda/bottom` y `top`—, 3 que sólo Camcraft lee (`kicad-2l-simple/bottom` y `mask-bottom`,
`substitute-easyeda/silk-bottom`), y **cero rechazos compartidos**. Los seis taladros coinciden exactamente:
3/88, 6/692, 13/251, 10/526, 12/445 y 7/165 herramientas/features. De las 39 capas Gerber que los dos leen,
35 coinciden en el campo de área dentro de 1e-3 relativo y 4 lo exceden (`kicad-2l-simple/silk-bottom`
1,2e-2; `kicad-large-pours/silk-top` 5,8e-3; `kicad-4l-pours/silk-bottom` 3,4e-3 y `substitute-eagle/top`
1,6e-3); el `polygons` de los dos lados no es la misma cantidad —FlatCAM aplana todo arco, este árbol lo
conserva— y por eso `compare-flatcam.py` lo informa sin fallar (`scripts/parity/README.md:121`). En diez
capas el conteo tampoco coincide: `kicad-2l-simple/top` 35 contra 36, `kicad-4l-pours/top` 531 contra 533,
`bottom` 293 contra 341, `inner1` 840 contra 841, `inner2` 838 contra 839, `silk-top` 1824 contra 1893 y
`silk-bottom` 924 contra 1026, y `substitute-eagle/top` 196 contra 194, `bottom` 312 contra 393 e `inner1`
401 contra 406 (L17 de la ficha 141).
Las otras dos divergencias de área que este documento listaba (`kicad-4l-pours/mask-top` 2,2e-2 y
`substitute-eagle/mask-bottom` 1,4e-2) y el conteo 608 contra 620 de esa última se cerraron con
`G-IMP-03`: los 16 y 12 flashes respectivos de sus aperturas `FreePoly` con rotación 180°/270° dejan de
saltarse, y el área queda en 960,5660 contra 960,4933 de FlatCAM (7,6e-5 relativo) y 684,1754 contra
684,1681 (1,1e-5), con 567 y 620 anillos iguales a los suyos.

Los 16 rechazos no eran una sola causa, y el reparto 8/6/2 que traía el roadmap —ocho por macros en el
lector, seis al componer y dos por arcos `G02`/`G75`— **no sobrevivió a la medición**: T0 midió la etapa de
cada rechazo (`cam-app/tests/parity_operations.rs`, `049de11`) y **cero de los dieciséis se caía en
`parse`**, que no evalúa macros (sólo las guarda) y alcanza `macro_region` y `no_rotation` únicamente desde
el constructor de imagen; el reparto medido es **14 en el batch booleano y 2 por la política de
coincidencia** (L15 de `odd/tasks/141-tramo1-importacion.md`). En `kicad-4l-pours/top` la apertura es
`%ADD12FreePoly0,180.000000*%` y la primitiva 4 del macro usa ese `$1` como rotación; desde `G-IMP-03` (T2)
el lector la aplica y lee el enunciado entero —estaba escrito en dos líneas físicas y se truncaba en el
vértice veinte—, de modo que el flash ya no se salta, y lo que quedaba de ese tablero era el rechazo del
kernel: `the arrangement revisits a piece` (`cam-geom/src/boolean.rs:1256`), el mismo que en
`substitute-eagle/top` y `kicad-large-pours/bottom`. Los tres compusieron en la ola O6, que quitó la puerta
de presupuesto del reintento de reparación y con ella el rechazo: `kicad-4l-pours/top` queda a 6,17e-05
relativo del área de FlatCAM y `kicad-large-pours/bottom` a 1,46e-05, con 266 de 266 anillos iguales a los
suyos, y ninguna de las capas que ya parseaban movió un punto (L15). El corpus pasa así de 38 a **48 de 54**
artefactos `parsed`, y los seis que siguen `refused` son negativas medidas y con nombre, no una causa sin
medir (L16): cuatro llevan vértices de grado 3 y el reintento declina por diseño esos grafos —relajarlo no
las desbloquea—, una de ellas tiene además su par de extremos colgantes más cercano a 1,575 mm, y las otras
dos fallan la banda de coincidencia por 43 pm y 0,83 nm. De las dos capas con arcos `G02`/`G75`,
`kicad-4l-pours/silk-bottom` compone hoy y `substitute-eagle/silk-bottom` sigue `refused`: su causa es una
de las dos clases que L16 mide para los seis que quedan —vértices de grado 3 o banda de coincidencia—, no
el arco.

### Divergencias doc↔código

1. **El baseline de FlatCAM está desfasado respecto a sus propios goldens.**
   `odd/reports/flatcam-baseline.md:35` afirma «two refusals are shared: `kicad-2l-simple/bottom` y
   `mask-bottom`» y su tabla `odd/reports/flatcam-baseline.md:86-142` lista esos artefactos como `refused` y otros seis como `timeout`
   (`odd/reports/flatcam-baseline.md:98`). Los goldens vigentes, re-pinados el 2026-12-04, los fijan `parsed` y no dejan ni un rechazo
   compartido ni un timeout (`scripts/parity/README.md:208`). También ha dejado de valer que «the ring count
   is identical» en toda capa que ambos leen (`odd/reports/flatcam-baseline.md:32`): dos capas difieren en
   conteo (§3.2). Manda lo medido: este documento usa `parity.json`, no la columna de Camcraft del informe.
2. **El cobre interno tiene rol propio, y la decisión está escrita.** Hasta la ola O5 el detector de
   contenido devolvía `None` para `copper,...Inr`/`inner`, así que en un tablero de cuatro capas el cobre
   interno se contaba como `unrecognized` y no llegaba al tablero. Desde `G-IMP-05` (T3) `inner1`/`inner2`
   se detectan por nombre y por `%TF.FileFunction` —`Copper,L2,Inr` es `CopperInner1`, `Copper,L3,Inr` es
   `CopperInner2`, y el lado es `Both`— y `docs/features/board-import/README.md:98-100` lo recoge. Lo que
   queda de aquella decisión es su límite, y también está documentado: una capa interna más allá de la
   segunda no tiene rol, y ahí el código devuelve `None` en vez de pintarla como una de las dos que existen
   (`cam-import/src/folder.rs:709`).
3. **La detección de taladro X2 no hace lo que la documentación sugiere.** El README mapea
   `%TF.FileFunction … plated/drill` al rol de taladro (`docs/features/board-import/README.md:86-89`) y el
   código lo cumple (`cam-import/src/folder.rs:597-635`), pero después `parse_layer` decide el lector por
   **rol**, no por formato real: un Gerber detectado como taladro se entrega a `cam_excellon::parse`
   (`cam-import/src/folder.rs:700-706,637`) y termina como «recognized as Drill/Both but produced no
   geometry» o como aviso de parseo, mientras FlatCAM convierte ese archivo en objeto Excellon
   (`flatcam:docs/features/gerber/flows.md:70`). La
   documentación describe el mapeo de rol y no su consecuencia.
4. **El lector se documenta más estrecho de lo que es.** `docs/features/board-import/README.md:67` lo llama
   «dialecto KiCad de RS-274X»; 48 de los 54 artefactos del corpus parsean, incluidos 22 de los 28 de los
   tableros sustitutos (Altium, Eagle, EasyEDA), así que el alcance real es «el subconjunto RS-274X que usan
   los escritores de KiCad, Altium, Eagle y EasyEDA». No es un error de capacidad, es un subconjunto
   declarado de menos.

## 4. Registro de capacidades

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-IMP-01 | Abrir un Gerber suelto como objeto, por extensión del filtro (`.gbr .gtl .gbl .pho .art …`) | `flatcam:docs/features/gerber/README.md:34,105` | `import_artifact` (`cam-import/src/folder.rs:155`) lee el archivo suelto con el mismo `detect_role` y el mismo `parse_layer` que la carpeta, y `open_board_sources` despacha por lo que la ruta nombra (`src-tauri/src/lib.rs:1005-1025`) | sustituido | G-IMP-02 (T1); §5.1: la unidad es la capa de un documento, no un objeto suelto |
| C-IMP-02 | Abrir un Excellon suelto (`.drl .txt .xln .drd .tap .exc .ncd`) | `flatcam:docs/features/excellon/README.md:34,100` | El lector existe (`cam-excellon/src/lib.rs:194`) y un `.drl` suelto entra por `import_artifact` (`cam-import/src/folder.rs:155`), que publica la tabla de herramientas y los recuentos en `DrillTally` (`cam-import/src/folder.rs:108-116`) | sustituido | G-IMP-02 (T1); §5.1 |
| C-IMP-03 | Nombrar la capa desde el archivo y desambiguar colisiones | `flatcam:docs/features/gerber/data.md:76` | `file_stem_name` y `unique_layer_name` (`cam-import/src/naming.rs:8-24`) | paridad | |
| C-IMP-04 | `%FS` con supresión de ceros L, T y D | `flatcam:docs/features/gerber/data.md:82` | `parse_fs` lee la letra (`cam-gerber/src/lib.rs:2965`) y `parse_coordinate_number` aplica las tres: `L` y `D` dejan los dígitos escritos en su sitio y `T` rellena por la derecha antes de poner el punto (`cam-gerber/src/lib.rs:3251`) | paridad | G-IMP-08 (T1) |
| C-IMP-05 | Variantes de formato `%FS`: OrCAD y Allegro `%FS…MO` | `flatcam:docs/features/gerber/states.md:81` | `process_extended_statement` parte un bloque `%…%` en sus comandos —Allegro escribe formato y unidades en uno (`cam-gerber/src/lib.rs:2871`)— y `logical_lines` entrega el bloque que va detrás de G-codes —OrCAD `G75*%FSLAX24Y24*%`— (`cam-gerber/src/lib.rs:2748`) | paridad | G-IMP-08 (T1) |
| C-IMP-06 | Unidades `%MOMM`/`%MOIN` y códigos obsoletos `G70`/`G71` | `flatcam:docs/features/gerber/data.md:81` | `%MO` (`cam-gerber/src/lib.rs:2880`) y `G70`/`G71`, que declaran lo mismo (`cam-gerber/src/lib.rs:2550-2557`) | paridad | G-IMP-08 (T1) |
| C-IMP-07 | Aperturas `C`, `R` y `O` con sus medidas, en flash y en trazo | `flatcam:docs/features/gerber/data.md:88` | `parse_add` (`cam-gerber/src/lib.rs:3043`), plantillas estándar `C`/`O`/`R`/`P` (`cam-gerber/src/lib.rs:3086`) y ambas formas (`cam-gerber/src/lib.rs:661,1835`) | paridad | |
| C-IMP-08 | Apertura de polígono regular `P` | `flatcam:docs/features/gerber/data.md:88` | `P` es plantilla estándar (`cam-gerber/src/lib.rs:3086`) y el flash construye el polígono inscrito en el diámetro declarado, con su rotación (`cam-gerber/src/lib.rs:757-804`) | parcial | G-IMP-01 (T1); un trazo con `P` se rechaza por nombre, no se aproxima |
| C-IMP-09 | Macro `%AM`: cuerpo acumulado y evaluado cuando una apertura la usa | `flatcam:docs/features/gerber/data.md:95` | `parse_am` (`cam-gerber/src/lib.rs:3116,2844`) y `macro_region` (`cam-gerber/src/lib.rs:1647`) | paridad | |
| C-IMP-10 | Primitivas de macro 1 (círculo), 20 (línea), 21 (rectángulo) y 4 (contorno) | `flatcam:docs/features/gerber/README.md:93` | Implementadas en `cam-gerber/src/lib.rs:1737,1758,1767,1774` | paridad | |
| C-IMP-11 | Resto de primitivas de macro (2, 5, 6, 7) | `flatcam:docs/features/gerber/README.md:93` | Rechazadas por nombre (`cam-gerber/src/lib.rs:1820-1825`) | parcial | la fuente no enumera el conjunto de FlatCAM |
| C-IMP-12 | Macro rotada (rotación ≠ 0 en una primitiva) | `flatcam:docs/features/gerber/README.md:93` | Se aplica como un giro sobre el origen del macro, con los arcos conservados (`cam-gerber/src/lib.rs:1704-1735`, usado en `:1738,1759,1768,1791`), y el cuerpo `%AM` se lee por sentencias acabadas en `*` y no por líneas físicas, que es lo que truncaba `FreePoly0` (`cam-gerber/src/lib.rs:3116-3150`) | paridad | G-IMP-03 (T2): el lector ya no salta el flash; el tablero sigue rechazándose al componer, que es G-IMP-04 (T4) |
| C-IMP-13 | Polaridad `%LPD`/`%LPC`: materia y vaciado en orden de archivo | `flatcam:docs/glossary.md:221`, `flatcam:docs/features/gerber/data.md:83` | `Command::Polarity` (`cam-gerber/src/lib.rs:190,2916`) aplicada en la composición (`cam-gerber/src/lib.rs:402`) | paridad | |
| C-IMP-14 | Regiones rellenas `G36`/`G37`, con varias partes | `flatcam:docs/glossary.md:251`, `flatcam:docs/features/gerber/states.md:86` | `RegionBegin`/`RegionEnd` (`cam-gerber/src/lib.rs:2559-2566`) y cierre por contornos (`cam-gerber/src/lib.rs:432`) | paridad | |
| C-IMP-15 | Trazo `D01`, movimiento `D02` y flash `D03` con apertura seleccionada | `flatcam:docs/features/gerber/states.md:83`, `flatcam:docs/glossary.md:130` | `Line`/`Move`/`Flash` (`cam-gerber/src/lib.rs:162-186,661`) | paridad | |
| C-IMP-16 | Arcos `G02`/`G03` multi-cuadrante (`G75`) | `flatcam:docs/features/gerber/README.md:114` | Arco nativo, centro derivado de `I`/`J` (`cam-gerber/src/lib.rs:1438`); `G74` rechazado (`cam-gerber/src/lib.rs:2541`) | paridad | FlatCAM lo aplana; aquí se conserva |
| C-IMP-17 | Relleno por unión con buffer y simplificación configurables | `flatcam:docs/features/gerber/README.md:115-118` | Composición propia por lotes, sin opciones de usuario (`cam-gerber/src/lib.rs:358`, `cam-geom/src/boolean.rs:1256`) | sustituido | §5.4 |
| C-IMP-18 | Exponer la tabla de aperturas y no arrastrar las que no producen geometría | `flatcam:docs/features/gerber/README.md:36`, `flatcam:docs/features/gerber/README.md:119` | `Layer::apertures` guarda `code`, `template` y `parameters` (`cam-model/src/lib.rs:314,357`), y `produced_apertures` expone sólo las que un flash/trazo/arco fuera de región construyó y el lector no saltó (`cam-import/src/folder.rs:832`) | paridad | G-IMP-06 |
| C-IMP-19 | Geometría `solid`/`clear`/`follow` por apertura, con línea central de cada camino | `flatcam:docs/features/gerber/data.md:86,95` | El modelo tiene contorno, agujero y ranura (`cam-model/src/lib.rs:393-415`); no hay línea central | ausente | su consumidor es la operación Follow (04) |
| C-IMP-20 | Apertura `Dnn` indefinida: objeto creado con aviso «DAMAGED» | `flatcam:docs/features/gerber/flows.md:69`, `flatcam:docs/features/gerber/states.md:44` | `UnknownAperture` rechaza el archivo (`cam-gerber/src/lib.rs:2665`); la carpeta lo salta con aviso (`cam-import/src/folder.rs:292`) | divergente | §5.2 |
| C-IMP-21 | Rechazar un archivo que no es Gerber, diciendo en qué línea | `flatcam:docs/features/gerber/flows.md:56` | `GerberError` con línea (`cam-gerber/src/lib.rs:17`) y aviso por archivo (`cam-import/src/folder.rs:292-299`) | paridad | |
| C-IMP-22 | No producir objeto si no hay geometría | `flatcam:docs/features/gerber/flows.md:68` | `Ok(None)` produce aviso y queda fuera del documento (`cam-import/src/folder.rs:283-291`); sin nada → `NothingImported` (`cam-import/src/folder.rs:304`) | paridad | |
| C-IMP-23 | Unidades y ceros por defecto cuando el archivo no los declara | `flatcam:docs/features/gerber/README.md:112-113` | Exige la unidad —`%MO` o `G70`/`G71`— antes de la primera coordenada (`cam-gerber/src/lib.rs:2591-2595`), y `%FS` sólo cuando la coordenada no trae punto decimal: con punto, el número declara su propia escala (`cam-gerber/src/lib.rs:2602-2607`) | ausente | G-IMP-08 (T1) para el lado del `%FS`; la unidad no declarada sigue rechazándose, §5.3 |
| C-IMP-24 | `%TF.FileFunction` de taladro: convertir el Gerber en objeto Excellon | `flatcam:docs/features/gerber/flows.md:70` | Se detecta el rol de taladro (`cam-import/src/folder.rs:597`) y el archivo se entrega al lector Excellon, que no lo lee (`cam-import/src/folder.rs:700-706`) | divergente | G-IMP-07, §3 divergencia 3 |
| C-IMP-25 | Importar SVG y DXF como geometría de una capa | `flatcam:docs/features/gerber/README.md:106-107` | Lectores propios, sin pasar por el lector Gerber (`cam-import/src/lib.rs:152-183`) | sustituido | con rol y lado explícitos o heurística heredada |
| C-IMP-26 | Abrir varios archivos en una operación, con un solo redibujo | `flatcam:docs/architecture/nfr.md:38`, `flatcam:docs/features/gerber/README.md:90` | Un directorio entero por llamada (`cam-import/src/folder.rs:220`) | paridad | granularidad distinta: §5.1 |
| C-IMP-27 | Editor de aperturas, trazos, pads y regiones del objeto Gerber | `flatcam:docs/features/gerber/README.md:98` | El modelo no tiene objeto Gerber: las entidades son contorno, taladro y ranura (`cam-model/src/lib.rs:399-415`); la tabla de aperturas sí llega a la capa (C-IMP-18), pero no hay editor de aperturas, trazos ni pads | ausente | Ningún documento del set tiene editor de objetos importados; T11 lo reclasificó aquí (§7 C-2 de `06`) |
| C-IMP-28 | Exportar el objeto de vuelta a Gerber | `flatcam:docs/features/gerber/flows.md:80` | — | fuera-de-alcance | ficha 05 |
| C-IMP-29 | Tabla de herramientas `TnC<dia>` en cabecera `M48` | `flatcam:docs/features/excellon/data.md:90-91` | `tool_definition` (`cam-excellon/src/lib.rs:489`) | paridad | 6 de 6 taladros idénticos |
| C-IMP-30 | Agujeros `X..Y..` asignados a su herramienta | `flatcam:docs/features/excellon/data.md:92` | `Feature::Hole` (`cam-excellon/src/lib.rs:93-99`) | paridad | 6 de 6, mismas features |
| C-IMP-31 | Ranura `G85` | `flatcam:docs/features/excellon/data.md:93` | Rama `G85` (`cam-excellon/src/lib.rs:338`) | paridad | |
| C-IMP-32 | Ranura ruteada `G00`/`G01` desde el punto de bajada | `flatcam:docs/features/excellon/states.md:86-88` | `rapid_from` y `Command::Feed` (`cam-excellon/src/lib.rs:373-470`) | paridad | |
| C-IMP-33 | Repetición `R<n>` | `flatcam:docs/features/excellon/states.md:86` | El `X`/`Y` de una línea con `R<n>` es un paso desde la posición actual y produce `n` agujeros (`cam-excellon/src/lib.rs:396-420`; el sufijo lo parte `repeat_of`, `:522`) | paridad | G-IMP-09 (T2) |
| C-IMP-34 | Unidades `INCH`/`METRIC` en cabecera y `M71`/`M72` en cuerpo | `flatcam:docs/features/excellon/data.md:80` | `units_declaration` lee la unidad y sus modificadores en cabecera **y** en cuerpo (`cam-excellon/src/lib.rs:500`), y `M71`/`M72` (`:283-289`) | paridad | G-IMP-09 (T2) para el archivo sin cabecera |
| C-IMP-35 | Supresión de ceros `LZ`/`TZ` y dígitos de formato por preferencia | `flatcam:docs/features/excellon/README.md:109-111`, `flatcam:docs/features/excellon/data.md:83-84` | Con formato declarado —`;FILE_FORMAT=` o patrón de ceros— se aplica ése (`cam-excellon/src/lib.rs:531,544`); con sólo la supresión, el reparto sale del ancho estándar de la unidad, 2:4 en pulgadas y 3:3 en métrico, los mismos defaults de FlatCAM (`Zeros::decimals`, `cam-excellon/src/lib.rs:43-83`, aplicado en `:637-654`); sin ni una cosa ni la otra se rechaza (`:643-653`) | paridad | G-IMP-10 (T2), §5.3 |
| C-IMP-36 | Cabecera sin `M48` (*headerless*) con herramientas en el cuerpo | `flatcam:docs/features/excellon/states.md:69,85` | `in_header` sólo se abre con `M48` y se cierra con `%` (`cam-excellon/src/lib.rs:224-232`); fuera de la cabecera una línea `METRIC`/`INCH` declara unidades (`:260-273`) y un `TnC<dia>` define y selecciona la herramienta (`:309-322`) | paridad | G-IMP-09 (T2) |
| C-IMP-37 | Archivo sin diámetros: diámetros sintéticos con aviso | `flatcam:docs/features/excellon/flows.md:62` | Sin diámetro no hay herramienta: la entrada de cabecera se rechaza (`cam-excellon/src/lib.rs:253-257`) | divergente | §5.3 |
| C-IMP-38 | Probar `cp1252`, `cp850`, `utf-8` al decodificar | `flatcam:docs/features/excellon/README.md:101` | `from_utf8_lossy` sobre el archivo entero (`cam-import/src/folder.rs:698`) | sustituido | decodificación tolerante con pérdida, sin lista de codepages |
| C-IMP-39 | Detectar G-code (`G20`/`G21`) y rechazar el archivo | `flatcam:docs/features/excellon/flows.md:61` | `UnknownWord` con línea (`cam-excellon/src/lib.rs:382-386`) | paridad | rechaza limpio; FlatCAM avisa y sigue |
| C-IMP-40 | Rechazar cuando ninguna herramienta tiene geometría | `flatcam:docs/features/excellon/flows.md:64` | Aviso y capa fuera del documento (`cam-import/src/folder.rs:283`); sin nada → `NothingImported` (`cam-import/src/folder.rs:304`) | paridad | |
| C-IMP-41 | Materializar agujeros y ranuras como geometría del tablero | `flatcam:docs/features/excellon/README.md:112` | Entidades nativas con diámetro, mínimo 0,002 mm (`cam-import/src/folder.rs:893-930`) | sustituido | entidad, no polígono |
| C-IMP-42 | Unir dos archivos de taladro en un solo objeto | `flatcam:docs/features/excellon/README.md:124` | Automático: agrupa por `(role, side)`, dos `.drl` → una capa `drill` (`cam-import/src/folder.rs:878`) | paridad | |
| C-IMP-43 | Cargar la base de herramientas por diámetro al importar (`autoload_db`) | `flatcam:docs/features/excellon/README.md:94,104` | El import no consulta `tools.sqlite`: los diámetros salen del archivo (`cam-import/src/folder.rs:829`) y la biblioteca se ata al generar por `tool_id` (`cam-store/src/tools.rs:1116`) | ausente | La biblioteca es de `03` (C-GEO-29, C-GEO-37); la carga al importar es de este documento (T11, §7 C-2 de `06`) |
| C-IMP-44 | Editor Excellon: diámetros, arrays, copias, resize | `flatcam:docs/features/excellon/README.md:36` | Los agujeros son entidades con diámetro (`cam-model/src/lib.rs:399-409`) y ningún `Command` lo edita (`cam-app/src/command.rs:114`) | ausente | No hay editor de objeto Excellon en ninguna de las dos superficies (T11, §7 C-2 de `06`) |
| C-IMP-45 | Exportar el objeto a Excellon | `flatcam:docs/features/excellon/flows.md:72` | — | fuera-de-alcance | ficha 05 |
| C-IMP-46 | Generar el G-code de taladrado del objeto importado | `flatcam:docs/features/excellon/README.md:34` | — | fuera-de-alcance | ficha 04 |

## 5. Divergencias deliberadas

1. **Una carpeta es un tablero, no N objetos.** FlatCAM abre un objeto por archivo y el usuario los
   mantiene a mano (`flatcam:docs/features/gerber/README.md:90`). Camcraft convierte el directorio
   en un `Document` con una capa por par
   `(role, side)` (`cam-import/src/folder.rs:878`), porque su modelo tiene rol y lado como tipos
   (`cam-model/src/lib.rs:230,263`) y no tiene «objetos sueltos» en el proyecto. Dos archivos del mismo par
   se funden en una capa y cada entidad conserva su archivo de origen, porque `Entity.source` copia el
   `Provenance` de la capa de la que vino (`cam-import/src/folder.rs:899-911`). Un archivo suelto es el
   caso de un solo elemento: `import_artifact` produce un documento con una capa, no un objeto suelto
   (`cam-import/src/folder.rs:155`). No es un gap: es la unidad
   de trabajo del producto, y perder la identidad de archivo dentro de un rol es el precio de agrupar por
   rol y lado.
2. **Un archivo dudoso se rechaza; FlatCAM crea el objeto y avisa.** Donde FlatCAM deja un objeto
   «defective» con un aviso (`flatcam:docs/features/gerber/flows.md:69`), este árbol rechaza el
   archivo entero: apertura indefinida
   (`cam-gerber/src/lib.rs:2665`), herramienta indefinida en un taladro
   (`cam-import/src/folder.rs:825-831`), constructo que no puede construir. La razón está escrita en el
   código: una capa de taladro a la que le faltan agujeros llega a la máquina como un tablero con agujeros
   de menos. Un tablero incompleto es peor que un rechazo.
3. **No se inventa la escala.** Sin unidades, o sin formato de dígitos ni supresión de ceros declarada
   para una coordenada sin punto decimal, el lector rechaza en vez de asumir `IN`/`L` o `2:4`
   (`cam-excellon/src/lib.rs:643-653`, `cam-gerber/src/lib.rs:2591-2607`); cuando el archivo sí declara la
   supresión (`INCH,LZ`, `METRIC,TZ`), el reparto de dígitos que falta se deriva de esa declaración y del
   ancho estándar de la unidad —2:4 en pulgadas, 3:3 en métrico, los mismos defaults de FlatCAM—, que es
   lo que `G-IMP-10` (T2) pide (`cam-excellon/src/lib.rs:43-83`); tampoco inventa diámetros cuando el
   archivo no los trae (`cam-excellon/src/lib.rs:253-257`). FlatCAM resuelve los tres casos con preferencias
   (`flatcam:docs/features/gerber/README.md:112-113`,
   `flatcam:docs/features/excellon/README.md:108-111`,
   `flatcam:docs/features/excellon/flows.md:62`). Una escala adivinada pone el agujero a un factor
   de los dígitos
   decimales de su sitio, así que la preferencia se sustituye por la exigencia de una declaración.
4. **El relleno es del kernel, no de Shapely.** FlatCAM une con `buffer`/`unary_union` y simplifica con
   `shapely.simplify` (`flatcam:docs/features/gerber/README.md:115-118`); aquí la imagen se compone
   por lotes de materia oscura con árboles
   equilibrados y recuperación por mitades ante un rechazo, y lo que se ajusta se cuenta (`folds`, `applies`,
   `trees`) en vez de ser una opción (`cam-gerber/src/lib.rs:246-330`). Misma capacidad observable, contrato
   distinto y sin perillas.
5. **Sin preferencias de parseo por formato.** FlatCAM tiene dos tablas de preferencias que cambian lo que
   el archivo significa (`flatcam:docs/features/gerber/README.md:112-119`,
   `flatcam:docs/features/excellon/README.md:108-112`). Camcraft fija la tolerancia —0,01 mm, la del
   núcleo (`cam-import/src/lib.rs:44`)— y no tiene perillas: un mismo archivo importa igual en cualquier
   máquina. La contrapartida es que un archivo que depende de una preferencia se rechaza (§5.3).
6. **El import tiene techo medido; FlatCAM no declara ninguno.** `import_folder` sobre `kicad-2l-simple`
   tiene techo de 9,51 s (1,25× de 7,61 s) medido en release (`docs/architecture/nfr.md:28`); FlatCAM no
   declara latencia, escala ni memoria en ninguna parte (`flatcam:docs/architecture/nfr.md:49-52`).
   No es una capacidad funcional sino una
   diferencia de contrato, y va en la dirección de tener más, no menos.
7. **El diagnóstico es un dato y sobrevive.** Donde FlatCAM escribe un mensaje en la barra de estado
   (`flatcam:docs/features/gerber/flows.md:63-70`), aquí el resultado del import lleva
   `ImportReport` con cada constructo saltado y su
   ubicación (`cam-import/src/report.rs:15-43`) y un tiempo por capa (`cam-import/src/folder.rs:61-88`), y el
   host publica los contadores (`src-tauri/src/lib.rs:1019-1023`). Es la capacidad «nada se pierde en
   silencio» cubierta con otro mecanismo.

## 6. Gaps priorizables

| ID | Qué falta | Criterio de paridad verificable | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|---|
| G-IMP-01 | Aperturas de polígono regular `P`: hoy rechazan el archivo entero | Un archivo que declara `%ADD10P,…*%` y sólo hace flashes con `D10` importa (`parsed`), no aparece en `warnings`, y su `contour_area_mm2` cae dentro de 1e-3 relativo del de FlatCAM para el mismo archivo | — | S | 3 |
| G-IMP-02 | No hay entrada documental para un Gerber o Excellon suelto: sólo la carpeta | Un comando acepta `fixtures/corpus/kicad-2l-simple/drill.drl` suelto y produce una capa `drill` con 3 herramientas y 88 agujeros, y `mask-top.gbr` suelto produce 126 contornos con rol `mask`/`top` | — | cumplido (Tramo 1, O3) | 3 |
| G-IMP-03 | Macros rotadas: la rotación de una primitiva rechaza la capa | `kicad-4l-pours/top` y `kicad-large-pours/bottom` dejan de estar `refused` y su área queda dentro de 1e-3 relativo de la que FlatCAM mide para cada una (533 y 266 anillos de su lado) | — | cumplido (Tramo 1, O6) | 3 |
| G-IMP-04 | 16 capas del corpus que FlatCAM lee y aquí se rechazan al componer la imagen (`the arrangement revisits a piece`) | Los 16 artefactos pasan a `parsed`, y las 25 capas Gerber que ya lo estaban no mueven un solo `points` | núcleo booleano (`cam-geom/src/boolean.rs`) | L | 3 |
| G-IMP-05 | Cobre interno sin rol: un tablero de más de dos capas pierde sus capas internas | `import_folder` sobre `fixtures/corpus/kicad-4l-pours` produce una capa por artefacto con rol propio para `inner1` e `inner2`, y `unrecognized` queda vacío | `LayerRole` (`cam-model/src/lib.rs:230`) | cumplido (Tramo 1, O5 y O6) | 3 |
| G-IMP-06 | La tabla de aperturas no llega al documento importado | El documento importado de `kicad-2l-simple/top` expone sus aperturas con tipo y medidas, sin ninguna que no haya producido geometría, y `Document::validate` lo acepta | `cam-model` | cumplido (Tramo 1, O5) | 3 |
| G-IMP-07 | Un Gerber cuyo `%TF.FileFunction` dice taladro se detecta como taladro y se salta, en vez de convertirse | Un archivo Gerber de taladro importa con el mismo número de agujeros que su equivalente Excellon, o se rechaza nombrando el constructo que no se puede leer (nunca con «reconocido pero sin geometría») | G-IMP-02 | M | 6 |
| G-IMP-08 | Variantes de cabecera Gerber: `FSTAX`, formato OrCAD, Allegro `%FS…MO`, `G70`/`G71`, archivo sin `%FS`/`%MO` | Los cinco dialectos importan sin error de línea y sin `Skipped`; uno de ellos con geometría idéntica a la de FlatCAM (ε 1e-3) | — | cumplido (Tramo 1, O3) | 3 |
| G-IMP-09 | Excellon sin `M48` (*headerless*) y repetición `R<n>` | Un archivo sin cabecera con `T01C0.8` en el cuerpo importa 1 herramienta y sus agujeros, y un `R3` produce los 3 agujeros declarados, en las posiciones del archivo | — | cumplido (Tramo 1, O4) | 6 |
| G-IMP-10 | Supresión de ceros `LZ`/`TZ` sin formato declarado en el archivo | Un archivo `INCH,LZ` con coordenadas enteras importa con la misma caja de taladro (mm, 4 decimales) que FlatCAM para ese archivo, sin mover ningún agujero | `cam-excellon` | cumplido (Tramo 1, O4) | 3 |

Los diez criterios se pueden comprobar sin juicio —siete de ellos ya se cumplieron y su criterio se queda
en la fila, con la ola que lo cerró, para que se lea con qué se midió—: o el artefacto cambia de `status`
en su `parity.json`, o un número medido cae dentro de una tolerancia ya usada por el arnés
(`scripts/parity/README.md:129`), o un conteo coincide con el que `fixtures/baseline/` ya pinó. «Riesgo»
nombra un ítem de riesgo alto por tamaño de tarea: 3 es código compartido con consumidores no pedidos (los
lectores los usan también `cam-ops` y `cam-cli`), 6 es que nada en la suite lo fija hoy.
