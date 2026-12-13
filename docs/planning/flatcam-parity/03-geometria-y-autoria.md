---
page-id: 38
title: "Geometría y autoría: FlatCAM vs Camcraft"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Geometría y autoría: FlatCAM vs Camcraft

Qué hace FlatCAM al modelar, dibujar, editar y validar geometría 2D, y qué hace Camcraft hoy, verificado
línea a línea contra el código de `730f398`. No cubre la importación de fabricación (T2), la generación de
operaciones y post-procesadores (T4), el ciclo de documento y el visor (T1) ni la exportación y la
automatización (T5).

## 1. Alcance y fuentes

| Fuente | Qué se leyó |
| --- | --- |
| FlatCAM C4 — geometría | `flatcam:docs/features/geometry/README.md`, `data.md`, `flows.md`, `states.md` completos |
| FlatCAM C4 — herramientas | `flatcam:docs/features/cam-tools/README.md`, `data.md`, `flows.md`, `states.md`; `flatcam:docs/architecture/c4-containers.md`; `flatcam:docs/glossary.md` |
| FlatCAM — código | `flatcam:appDatabase.py` (`ToolsDB2`), `flatcam:appEditors/appGeoEditor.py` (editor y herramientas de dibujo), `flatcam:appEditors/geo_plugins/*.py`, `flatcam:appPlugins/ToolMilling.py` (sólo la ficha de herramienta), `flatcam:appMain.py` (apertura de la ToolsDB) |
| Camcraft — documentos (sólo como intención) | `docs/features/cam-authoring/README.md`, `docs/features/cam-authoring/flows.md`, `docs/features/tool-library/README.md`, `docs/features/tool-library/data.md`, `docs/features/tool-library/flows.md`, `docs/architecture/c4-context.md`, `docs/architecture/c4-containers.md` |
| Camcraft — código | `cam-geom` completo (`primitive`, `contour`, `region`, `boolean`, `offset`, `join`, `trim`, `edit`, `transform`, `validate`, `winding`, `tolerance`), `cam-move`, `cam-model`, `cam-app` (`command.rs`, `authoring.rs`, `generate.rs`), `cam-view` (`pick.rs`), `cam-ui` (`actions/`, `shell/`, `tool_library/`), `cam-store` (`tools.rs`, `tool_edit.rs`, `tool_file.rs`), `cam-cli` (`commands/check.rs`), `src-tauri/src/lib.rs`, `src/lib/**` |
| Camcraft — evidencia | `cam-geom/tests/{boolean_properties,validate,region,trim,join,offset,transform}.rs`, `cam-geom/benches/`, `odd/reports/arc-stroke-procedure.md` |

Dos convenciones de cita de esta ficha:

- Toda afirmación sobre Camcraft cita `path:line` del árbol. Las afirmaciones sobre FlatCAM citan sus
  documentos C4 con el prefijo `flatcam:` (`flatcam:docs/features/geometry/data.md:82`, por ejemplo):
  la ruta es relativa a la raíz de su repositorio, `/home/th3g3ntl3man/Code/flatcam`, con la línea o el
  rango detrás, y se comprueban a mano abriendo esa ruta en ese checkout. El verificador de citas de
  este repositorio no juzga rutas externas (una ruta con esquema no es una ruta de este árbol). Sólo se
  recurre a su código para desambiguar lo que el documento dice de forma gruesa.
- En `cam-tools` este documento toma **la ficha de herramienta y su biblioteca**; la generación de
  operaciones (aislar, pintar, NCC, fresar) pertenece a `04-toolpaths-y-cncjob.md`.

## 2. Capacidades de FlatCAM en este dominio

### 2.1 El objeto Geometry y su modelo de material

Un objeto `Geometry` es un `solid_geometry` de Shapely (polígonos, multipolígonos, líneas) más un
diccionario `tools` y un `obj_options`; no hay base de datos, el objeto es la estructura y se serializa a
JSON dentro del proyecto (`flatcam:docs/features/geometry/data.md:82`). Cada fila de herramienta
lleva su propio `tooldia` y su propio `data` de parámetros
(`flatcam:docs/features/geometry/data.md:100`), y en un objeto
`multigeo` cada herramienta guarda además **su propia geometría**, de modo que un objeto puede ser
varias geometrías agrupadas por herramienta; cuando `multigeo` es falso las filas de la tabla son sólo
portadoras de parámetros y la geometría que se mecaniza es la del objeto
(`flatcam:docs/features/geometry/states.md:152`).

Capacidades observables del objeto, una por línea:

| Capacidad | Dónde está documentada |
| --- | --- |
| Crear un objeto vacío (`new_geometry`, New → Geometry) y dibujar dentro | `flatcam:docs/features/geometry/README.md:116` |
| Transformar el objeto entero: escalar, desplazar, rotar, espejar e **inclinar** | `flatcam:docs/features/geometry/states.md:54` |
| Fusionar dos objetos en uno fundiendo las herramientas de igual diámetro (`geometry_merge_fuse_tools`) | `flatcam:docs/features/geometry/data.md:163` |
| Unidades por objeto (`mm`/`in`) con conversión al vuelo y factor por archivo | `flatcam:docs/features/geometry/data.md:172` |
| Resolución de círculos y arcos por pasos (`geometry_circle_steps`, 32) | `flatcam:docs/features/geometry/data.md:162` |
| Diagnóstico del contorno seleccionado en el panel del editor (`is_valid`, `is_simple`, `is_ring`, `is_ccw`) | **no documentado**; leído del código en `flatcam:appEditors/appGeoEditor.py:442` |

La geometría de FlatCAM no guarda arcos: `geometry_circle_steps` decide cuántos puntos tiene un círculo y
el resto de la cadena opera sobre polilíneas (`flatcam:docs/features/geometry/data.md:162`; el
mecanismo está medido en `odd/reports/arc-stroke-procedure.md`, §2 pasos 1 y 2). Un objeto vacío es un
estado legal y su consumo falla después, en el
generador de CNC (`flatcam:docs/features/geometry/states.md:29`).

### 2.2 El editor de geometría

El editor (`AppGeoEditor`) declara «shape tree, selection, snapping, grid, transforms,
union/intersection/subtract» (`flatcam:docs/features/geometry/README.md:81`). Su superficie real es
más amplia que esa
frase y sólo está en el código: quince herramientas de barra —`select`, `arc`, `circle`, `path`,
`rectangle`, `polygon`, `text`, `buffer`, `simplification`, `paint`, `eraser`, `move`, `transform`,
`copy`, `explode`— conectadas una a una en `flatcam:appEditors/appGeoEditor.py:259`, y diez paneles
de opción en `geo_plugins/` —Paint, Buffer, Copy, Path, Rectangle, Circle, Simplification, Stitch, Text,
Transformation— (`flatcam:docs/features/geometry/README.md:82`).

Precisiones que el documento no da y el código sí:

- **Arco por tres puntos**: `FCArc` tiene tres modos de clic, `c12` (centro, p1, p2), `12C` y `132`
  (p1, p3, p2) (`flatcam:appEditors/appGeoEditor.py:3298`); el tercero es un arco por tres puntos.
- **Snap**: dos clases conmutables por separado —rejilla, y vértice/corner más cercano dentro de
  `global_snap_max` (0,05)— resueltas en una sola función que devuelve el punto ajustado
  (`flatcam:appEditors/appGeoEditor.py:1757`).
- **Rejilla**: paso X e Y independientes, con casilla de enlace que copia X sobre Y
  (`flatcam:appEditors/appGeoEditor.py:308`).
- **Booleanos**: `union()`, `intersection()`, `subtract()` y dos variantes `_2` sobre la selección
  (`flatcam:appEditors/appGeoEditor.py:1992`); la resta usa `difference` sobre la unión de las formas
  herramienta, que es lo que conserva las islas que no toca.
- **Eraser**: el trazo del ratón se convierte en una forma, se une y se resta del `geo` de cada forma
  del editor (`flatcam:appEditors/appGeoEditor.py:5678`).
- **Explode**: parte una forma compuesta en sus piezas (`flatcam:appEditors/appGeoEditor.py:4438`).
- **Sentido de fresado al dibujar**: con `geometry_editor_milling_type` en `cl` el editor invierte la
  dirección del camino antes de guardar la forma, «to allow creation of Gcode for climb milling»
  (`flatcam:docs/features/geometry/data.md:169`).
- **Cerrar la sesión de edición** devuelve la geometría al objeto (`edit_geometry`,
  `flatcam:docs/features/geometry/states.md:53`).

Hallazgo del lado FlatCAM: `GeoStitchPlugin.py` —el «Stitch» que el documento lista— tiene **0 bytes** y
no hay botón que lo instancie (`flatcam:appEditors/geo_plugins/GeoStitchPlugin.py`, ausente de
`connect_geo_toolbar_signals`). La capacidad está declarada y no existe.

### 2.3 La biblioteca de herramientas (ToolsDB)

El único enunciado C4 sobre la biblioteca es de una línea: `appDatabase.py:ToolsDB2` edita la base de
herramientas, un archivo JSON `tools_db_<version>.FlatDB` por instalación
(`flatcam:docs/architecture/c4-containers.md:43`). Todo lo demás se leyó del componente:

| Capacidad | Código |
| --- | --- |
| Alta de herramienta con nombre, diámetro, destino y forma | `flatcam:appDatabase.py:1891` |
| Copia y borrado de filas | `flatcam:appDatabase.py:2043`, `flatcam:appDatabase.py:2076` |
| Exportar e importar la biblioteca completa como archivo | `flatcam:appDatabase.py:2110`, `flatcam:appDatabase.py:2168` |
| Guardar la base (con marca de «editada sin guardar») | `flatcam:appDatabase.py:2198` |
| Siete formas de herramienta: `C1`, `C2`, `C3`, `C4`, `B`, `V`, `L` | `flatcam:appDatabase.py:31` |
| Destino de la herramienta: `Roughing`, `Finishing`, `Isolation`, `Polishing` | `flatcam:appDatabase.py:30` |
| Ventana de diámetro `tol_min`/`tol_max` de la ficha | `flatcam:appDatabase.py:2497` |
| Traer a la tabla de herramientas de una operación una herramienta que ya está en la base | `flatcam:appDatabase.py:2631` |
| Ordenar la base por destino y por diámetro | `flatcam:appDatabase.py:1644`, `flatcam:appDatabase.py:1656` |

La ficha de herramienta es el registro de parámetros de mecanizado de todo el programa: el documento C4
describe el «tool parameter record» y el diccionario por herramienta (`tools[uid]['data']`,
`flatcam:docs/features/cam-tools/data.md:22`) con veinte claves `tools_mill_*` —profundidad de
corte, Z de seguridad,
avances y rapid, husillo y sentido, multidepth y profundidad por pasada, tipo de offset, cambio de
herramienta con Z y XY, start/end Z y XY, extracut y su longitud, dwell y su tiempo, optimización,
exclusión de área— y la resolución de círculos por herramienta
(`flatcam:docs/features/geometry/data.md:109`). La forma de la herramienta no es un adorno: con forma
`V` el editor
recalcula la profundidad de corte a partir del diámetro y el ángulo de punta
(`flatcam:appPlugins/ToolMilling.py:2362`), y el diámetro/ángulo de punta son claves propias
(`flatcam:appDatabase.py:1914`).

La identidad de una herramienta es la fila, no el diámetro: dos herramientas del mismo diámetro son dos
filas distintas (`flatcam:docs/features/geometry/data.md:104`).

## 3. Estado de Camcraft, verificado contra código

### 3.1 El kernel: `cam-geom`

Camcraft tiene un kernel propio, sin Shapely, y sus invariantes están escritos en la cabecera del crate:
coordenadas en milímetros, arcos de primera clase (nada se tesela salvo que el renderizador o el
simulador lo pidan) y una tolerancia explícita en toda comparación
(`src-tauri/crates/cam-geom/src/lib.rs:1-20`).

| Pieza | Qué hay | Código |
| --- | --- | --- |
| Primitivas | `line`, `polyline`, `rectangle`, `circle`, `polygon`, `star`, `arc_through` (arco por tres puntos) y `ellipse` aproximada por arcos con error declarado | `cam-geom/src/primitive.rs:42`, `:52`, `:61`, `:86`, `:141`, `:174`, `:219`, `:276` |
| Contorno | `Contour` = vértices con *bulge* (convención DXF), cerrado o abierto, sin segmento fantasma | `cam-geom/src/contour.rs:39`, `:13` |
| Región | material como lista de fronteras cerradas con pertenencia **par-impar**; un agujero es una frontera más | `cam-geom/src/region.rs:1-20`, `:36`, `:91` |
| Booleanos | `Union`, `Intersection`, `Difference` sobre regiones, con la misma regla que la normalización; respuesta `Empty` explícita | `cam-geom/src/boolean.rs:1710`, `:1732`, `:3045` |
| Normalizar | parte las fronteras en sus cruces y reconstruye; resuelve el contorno que se cruza a sí mismo | `cam-geom/src/boolean.rs:427`, `cam-geom/src/region.rs:185` |
| Offset | por curva, arcos conservados, miter limit y auto-intersección resuelta con aviso | `cam-geom/src/offset.rs:78`, `:55` |
| Unir / recortar | `join` de contornos abiertos y `trim` de un contorno contra otro | `cam-geom/src/join.rs:27`, `cam-geom/src/trim.rs:38` |
| Vértices | mover, insertar y borrar un vértice | `cam-geom/src/edit.rs:24`, `:46`, `:124` |
| Transformar | trasladar, rotar, espejar y escalar (uniforme exacta; no uniforme sobre arcos tesela y lo reporta) | `cam-geom/src/transform.rs:49`, `:65`, `:81`, `:102`, `:23` |
| Validar | abierto con su hueco, auto-intersecciones con punto y par de segmentos, segmentos degenerados | `cam-geom/src/validate.rs:53`, `:20` |
| Pertenencia y relación | número de vueltas, clasificación de un punto y relación entre dos contornos | `cam-geom/src/winding.rs:41`, `:57`, `:245` |
| Tolerancia | política explícita: `epsilon` 0,01 mm (la repetibilidad de la máquina), `chord` 0,01 mm, `resolution` 1 nm; nunca un literal ni una variable de entorno | `cam-geom/src/tolerance.rs:44`, `:85`, `:100`, `:118` |

No hay *skew* en `transform.rs` ni primitiva de texto en `primitive.rs`: el enum de primitivas termina en
`ellipse` (`cam-geom/src/primitive.rs:276`) y el de transformaciones en `Mirror`
(`cam-app/src/command.rs:56`).

### 3.2 El modelo y los comandos

La geometría de un documento son entidades en capas; una entidad es un contorno, un taladro o una ranura
(`cam-model/src/lib.rs:395`), y una capa lleva rol, lado, color, visibilidad, entidades y procedencia
(`cam-model/src/lib.rs:332`). No hay agrupación por herramienta: lo que liga geometría y herramienta es
el `Toolpath`, que guarda `entity_ids`, `tool_id` y `tool_number` (`cam-model/src/lib.rs:632-645`).

`Command` es una variante por edición y ninguna genera ids (`cam-app/src/command.rs:114`). Las que
pertenecen a este dominio:

| Familia | Variantes |
| --- | --- |
| Dibujo | `AddRectangle` (`cam-app/src/command.rs:125`), `AddCircle` (`:138`), `AddLine` (`:149`), `AddPolyline` (`:160`), `AddArc` (`:171`), `AddEllipse` (`:189`), `AddPolygon` (`:204`), `AddStar` (`:219`) |
| Borrado | `DeleteEntity` (`cam-app/src/command.rs:236`), `DeleteEntities` (`:246`) |
| Booleanos | `CombineEntities` (unión, `cam-app/src/command.rs:257`), `SubtractEntities` (diferencia, `:270`) |
| Transformación | `TransformEntities` (`cam-app/src/command.rs:286`), `ArrayCopy` (`:304`), `AlignEntities` (`:324`), `OffsetContour` (`:341`) |
| Cirugía de vectores | `JoinEntities` (`cam-app/src/command.rs:358`), `TrimEntity` (`:373`), `EditVertex` (`:389`) |

Cada comando se aplica a una **copia** del documento, valida y sólo entonces la sustituye y apunta una
instantánea de historial (`cam-app/src/lib.rs:207`). Los booleanos guardan un contorno por entidad: una
unión de dos contornos disjuntos produce dos entidades, y una diferencia que vacía el material se rechaza
en vez de guardarse vacía (`cam-app/src/command.rs:250`, `:265`).

### 3.3 Las superficies de autoría

Hay **dos aplicaciones** en el workspace y sólo una dibuja:

| Superficie | Qué ofrece de este dominio | Código |
| --- | --- | --- |
| `cam-ui` (shell egui, binario `cam-desktop`) | Nueve gestos de lienzo —selección y ocho formas— y un rectángulo mecanografiado, transformar, matriz, alinear, offset, unir, recortar, editar vértice, borrar selección, rejilla y snaps | `cam-ui/src/actions/mod.rs:66`, `:98`, `:100`, `:102`, `:113`, `:115`, `:120`, `:122`, `:129`, `:133`; `cam-ui/src/shell/tool.rs:73` |
| SPA Svelte + host Tauri (`src/lib`, binario `camcraft`) | `toolpath_*` y `tool_library_*`. **Ningún** comando `geometry_*` se invoca desde `src/` | `src/lib/components/workbench/workbench.svelte.ts:813`; registro de comandos en `src-tauri/src/lib.rs:2325` |

El detalle que decide media comparación: `drawing_layer` elige **siempre** `layers.first()` —la primera
capa del documento, no la seleccionada en el navegador— y se niega con «the document has no layer to draw
into» cuando no hay ninguna (`cam-ui/src/actions/handle.rs:527`), y las capas sólo nacen de una
importación (`cam-import/src/folder.rs:1015`): no hay comando que cree una capa vacía.

Selección y snap viven en `cam-view`: `pick` por proximidad, `box_select` por marquesina
(`cam-view/src/pick.rs:25`, `:69`), y cuatro clases de snap —`Endpoint`, `Midpoint`, `Center`, `Grid`—
resueltas por `choose_snap` (`cam-view/src/pick.rs:283`, `:150-158`). El paso de rejilla no se teclea: se
deriva del zoom con `nice_spacing` (`cam-ui/src/shell/paint.rs:19`).

El diagnóstico de contorno existe en el kernel y **sólo** lo publica la CLI: `cam-cli check` recorre las
entidades y reporta hueco de apertura, auto-intersecciones con coordenada y par de segmentos, y segmentos
degenerados (`cam-cli/src/commands/check.rs:14`). Ninguna shell lo muestra.

La unión y la resta existen como comando y **ninguna** de las dos superficies las ofrece: `UiAction` no
tiene variante de unión ni de diferencia (`cam-ui/src/actions/mod.rs:66`, tabla de comandos en
`cam-ui/src/help.rs:158`), y la SPA no invoca `geometry_combine` ni `geometry_subtract` aunque el host los
registre (`src-tauri/src/lib.rs:2343`).

### 3.4 La biblioteca de herramientas

`cam-store` guarda la biblioteca en `tools.sqlite` con migraciones hacia adelante (`ToolLibrary` en
`cam-store/src/tools.rs:378`; `MIGRATIONS` en `:39`). La ficha de geometría tiene catorce columnas —
diámetro, ángulo incluido, plano de punta, filos, longitud de filo, radio de punta, caña, longitud
total— (`cam-store/src/tools.rs:273`) y la de corte guarda avance, plunge, husillo, stepdown, stepover,
clear stepover y número (`cam-store/src/tools.rs:308`).

| Capacidad | Código |
| --- | --- |
| Siete tipos de herramienta, con código almacenado estable | `cam-store/src/tools.rs:148`, `:173` |
| Validación general de la herramienta, con una frase por negativa | `cam-store/src/tool_edit.rs:157` |
| Invariantes por tipo (radio de bola = mitad del diámetro, ángulo en (0°,180°), plano < diámetro…) | `cam-store/src/tool_edit.rs:783` |
| Cambio de tipo que deriva, resiembra y rellena dependientes | `cam-store/src/tool_edit.rs:852` |
| Catálogo de fábrica: 23 herramientas sembradas en una biblioteca nueva | `cam-store/src/tool_edit.rs:454`; siembra en `cam-ui/src/tool_library/library.rs:104` |
| Alta, copia y borrado desde la shell egui | `cam-ui/src/tool_library/shell.rs:67`, `:83`, `:100` |
| Edición de geometría **y de avances** (pasadas y velocidades) desde la shell egui | `cam-ui/src/tool_library/form.rs:46`, `:47-58`; escritura en `cam-ui/src/tool_library/dialog.rs:1123` |
| Importar y reemplazar / añadir desde un archivo JSON | `cam-store/src/tool_file.rs:26`; `cam-ui/src/tool_library/shell.rs:213`, `:258`; IPC en `src-tauri/src/lib.rs:2240` |
| Exportar la biblioteca | `src-tauri/src/lib.rs:2248` |
| Desde la SPA: alta, copia y guardado limitado a nombre, número, filos, tipo y siete claves de geometría | `src-tauri/src/lib.rs:1765`, `:2021`, `:2029`, `:2037` |

Camcraft **no** tiene destino de herramienta, ventana de diámetro ni parámetro alguno de máquina en la
ficha: la profundidad de corte, el peck, el dwell, el solape y el método de relleno son parámetros de la
**operación** (`cam-model/src/lib.rs:570`, `:580`), y el sentido de fresado es `MillingDirection` en el
toolpath (`cam-model/src/lib.rs:453`). La herramienta de un toolpath se ata por identidad de biblioteca
(`tool_id`, autoritativa) o por número, y se resuelve al generar
(`cam-store/src/tools.rs:1006`; `cam-app/src/generate.rs:255`).

### 3.5 La huella de la herramienta en el movimiento

`cam-move` lleva la forma de la herramienta junto a los movimientos para que la simulación barra lo que
el programa de verdad corta, y esa forma tiene **dos** variantes: `Cylinder` y `VBit`
(`cam-move/src/lib.rs:124`, `:126`, `:137`). La derivación desde la ficha mira sólo el ángulo incluido: si
está, es un cono con el plano de punta; si no, un cilindro del diámetro
(`cam-app/src/generate.rs:597`). Consecuencia verificable: una `ball-nose` de 6 mm se barre como un
cilindro de 6 mm, y una `corner-radius` también.

### Divergencias doc↔código

Cada una se comprobó en los dos lados; ninguna es una errata, las cinco nacen de que la documentación de
Camcraft describe **una** de las dos aplicaciones.

| # | La documentación dice | El código tiene | Citas |
| --- | --- | --- | --- |
| D1 | «Los cuatro comandos `geometry_*` no tienen hoy ningún consumidor en la interfaz» | Seis comandos `geometry_*` registrados (`move`, `delete`, `combine`, `subtract`, `join`, `trim`), y dos de ellos no aparecen en el documento | `docs/features/cam-authoring/flows.md:137`; `src-tauri/src/lib.rs:2343` |
| D2 | La autoría se documenta como la SPA de Tauri; la edición de geometría no tiene página | La edición vive en `cam-ui` (egui), que el documento no nombra y que el host Tauri no depende: `cam-ui` es dependencia de `cam-desktop`, no de `src-tauri` | `docs/features/cam-authoring/README.md:12`; `src-tauri/crates/cam-desktop/Cargo.toml` y `src-tauri/Cargo.toml:20` |
| D3 | «El camino de la persona para editar geometría hoy es el dibujo y el borrado por comando interno» | En la SPA no hay dibujo ni borrado invocable; en `cam-ui` hay nueve gestos de dibujo y siete comandos de edición | `docs/features/cam-authoring/flows.md:140`; `cam-ui/src/actions/mod.rs:98` |
| D4 | «Los campos de **Cutting data** son de solo lectura» | El formulario de `cam-ui` edita stepdown, stepover, husillo, avance y plunge (`cam-ui/src/tool_library/form.rs:46`) y los escribe con `save_tool` (`cam-ui/src/tool_library/dialog.rs:1123-1125`) | `docs/features/tool-library/README.md:161` |
| D5 | «Siguen sin existir: **borrar** una herramienta … ningún comando lo expone» | Cierto para el IPC de Tauri; la shell egui llama a `remove_tool` | `docs/features/tool-library/README.md:211`; `cam-store/src/tool_edit.rs:265`, `cam-ui/src/tool_library/shell.rs:100` |

D1–D5 son correcciones de documento, no gaps funcionales: la capacidad existe en las dos D4 y D5, y D2 y
D3 son una omisión de superficie, no una falta de código.

### Evidencia de prueba

Los invariantes que este documento usa como criterio ya están medidos: `boolean_properties.rs` verifica
la identidad algebraica de unión, intersección y diferencia sobre regiones generadas, con la región
curada por `normalize` (`cam-geom/tests/boolean_properties.rs:1-20`); `validate.rs` cubre abierto,
auto-intersección y degenerado sobre un ocho (`cam-geom/tests/validate.rs:1-20`); y el barrido de arcos
de la referencia está medido y comparado con el nuestro en `odd/reports/arc-stroke-procedure.md` §2–§4.

## 4. Registro de capacidades

Una advertencia que vale para toda la tabla: **`fuera-de-alcance` aquí no significa «no pudimos»**. De las
20 filas con ese token, 1 es una delegación —C-GEO-14, que se cuenta en `04` como C-JOB-32— y 19 son la
decisión de producto **S6** (L4 de la ficha): el banco de trabajo es un **visor**, la geometría entra del
CAD y la ribbon no lleva autoría. Por eso dibujar, editar, transformar, unir, restar, fundir, explotar,
simplificar, engrosar con buffer, insertar texto o crear un objeto de geometría vacío están fuera: son
operaciones que sólo existen para producir o alterar geometría **dentro de la app**. El código no se movió
—`cam-geom` sigue sabiendo hacer todo eso y `cam-ui` lo sigue ofreciendo, y la columna `Camcraft` lo
prueba—; lo que cambió es el objetivo del producto. Los gaps de esas filas quedan **retirados (S6)** en
§6, con su id y su criterio a la vista. Todo lo demás —la biblioteca de herramientas, el kernel, el
diagnóstico, la selección y la rejilla— se queda como estaba.

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
| --- | --- | --- | --- | --- | --- |
| C-GEO-01 | Crear un objeto de geometría vacío para dibujar dentro | `flatcam:docs/features/geometry/README.md:116` | No hay comando que cree una capa: `cam-ui/src/actions/handle.rs:527`, `cam-import/src/folder.rs:1015` | fuera-de-alcance | S6: crear geometría dentro de la app es autoría; la capa nace de la importación (`G-GEO-03` retirado) |
| C-GEO-02 | Geometría agrupada por herramienta (`multigeo`) | `flatcam:docs/features/geometry/data.md:100` | Entidad en capa; la herramienta la ata el `Toolpath` (`cam-model/src/lib.rs:632`) | sustituido | §5.1 |
| C-GEO-03 | Unidades por objeto con conversión mm/in | `flatcam:docs/features/geometry/data.md:172` | Milímetros internos; conversión sólo en el borde (`cam-units/src/lib.rs:5`) | sustituido | §5.2 |
| C-GEO-04 | Transformar el objeto entero: mover, rotar, escalar, espejar, **inclinar** | `flatcam:docs/features/geometry/states.md:54` | `Transform` con trasladar, rotar, escalar y espejar (`cam-app/src/command.rs:27`); sin skew | fuera-de-alcance | S6: transformar la geometría es autoría; `Transform` sigue en el motor (`G-GEO-11` retirado) |
| C-GEO-05 | Fusionar dos objetos fundiendo las herramientas iguales | `flatcam:docs/features/geometry/data.md:163` | No hay comando de fusión de capas; `CombineEntities` une dos contornos en una región (`cam-app/src/command.rs:257`) | fuera-de-alcance | S6: fundir dos objetos es unir geometría de autor (`G-GEO-12` retirado) |
| C-GEO-06 | Editar la geometría de un objeto y devolverla al proyecto | `flatcam:docs/features/geometry/states.md:53` | El documento **es** la geometría: cada edición es un comando con un paso de deshacer (`cam-app/src/lib.rs:207`) | sustituido | §5.3 |
| C-GEO-07 | Diagnosticar un contorno: abierto, auto-intersectado, degenerado, sentido | no documentado; `flatcam:appEditors/appGeoEditor.py:442` | `validate::inspect` (`cam-geom/src/validate.rs:53`) sólo alcanzable por `cam-cli check` (`cam-cli/src/commands/check.rs:14`) | parcial | `G-GEO-15` |
| C-GEO-08 | Dibujar una línea y una polilínea | `flatcam:docs/features/geometry/README.md:82` | `line`/`polyline` (`cam-geom/src/primitive.rs:42`, `:52`); `DrawShape::Line`/`Polyline` (`cam-ui/src/shell/tool.rs:83`, `:90`) | fuera-de-alcance | S6: dibujar es autoría; `line`/`polyline` siguen en `cam-geom` y en `cam-ui` |
| C-GEO-09 | Dibujar un rectángulo | `flatcam:docs/features/geometry/README.md:82` | `cam-geom/src/primitive.rs:61`; `cam-ui/src/shell/tool.rs:75` | fuera-de-alcance | S6: dibujar es autoría; la primitiva sigue en `cam-geom/src/primitive.rs:61` |
| C-GEO-10 | Dibujar un círculo | `flatcam:docs/features/geometry/README.md:82` | Dos arcos de medio giro, arco nativo (`cam-geom/src/primitive.rs:86`; `cam-app/src/command.rs:137`) | fuera-de-alcance | S6: dibujar es autoría; el arco nativo sigue en `cam-geom` (§5.4) |
| C-GEO-11 | Dibujar un arco por tres puntos | `flatcam:appEditors/appGeoEditor.py:3298` | `arc_through(a, b, c)` (`cam-geom/src/primitive.rs:219`); `DrawShape::Arc` (`cam-ui/src/shell/tool.rs:98`) | fuera-de-alcance | S6: dibujar es autoría; `arc_through` sigue en `cam-geom` |
| C-GEO-12 | Dibujar un polígono regular | `flatcam:docs/features/geometry/README.md:81` | `primitive::polygon` (`cam-geom/src/primitive.rs:141`) | fuera-de-alcance | S6: dibujar es autoría; `primitive::polygon` sigue en `cam-geom` |
| C-GEO-13 | Insertar texto como geometría | `flatcam:docs/features/geometry/README.md:82` | No hay primitiva de texto (`cam-geom/src/primitive.rs:276` cierra el enum) | fuera-de-alcance | S6: insertar texto es crear geometría; el texto entra como contorno por SVG (T2) (`G-GEO-10` retirado) |
| C-GEO-14 | Rellenar una región con la herramienta (paint de autoría) | `flatcam:docs/features/geometry/README.md:82` | `Operation::Paint` existe y la guarda la rechaza por no haber estrategia (`cam-app/src/authoring.rs:493`) | fuera-de-alcance | Es generación de operación: `04`, C-JOB-32 (T11, §7 C-2 de `06`) |
| C-GEO-15 | Rejilla con paso por eje y enlace entre ejes | `flatcam:appEditors/appGeoEditor.py:308` | Paso derivado del zoom, no configurable (`cam-ui/src/shell/paint.rs:19`) | parcial | `G-GEO-13` |
| C-GEO-16 | Mover la selección | `flatcam:docs/features/geometry/README.md:81` | `TransformEntities` (`cam-app/src/command.rs:286`); `UiAction::Transform` (`cam-ui/src/actions/mod.rs:100`) | fuera-de-alcance | S6: mover la geometría es autoría; `TransformEntities` sigue en el motor |
| C-GEO-17 | Copiar la selección, también en matriz | `flatcam:docs/features/geometry/README.md:82` | `ArrayCopy` filas×columnas (`cam-app/src/command.rs:304`); `UiAction::Array` (`cam-ui/src/actions/mod.rs:102`) | fuera-de-alcance | S6: copiar y la matriz crean geometría; `ArrayCopy` sigue en el motor |
| C-GEO-18 | Buffer/offset de una forma | `flatcam:docs/features/geometry/README.md:82` | `offset_contour`, arcos conservados (`cam-geom/src/offset.rs:78`); comando y acción (`cam-app/src/command.rs:341`, `cam-ui/src/actions/mod.rs:115`) | fuera-de-alcance | S6: el buffer edita geometría; `offset_contour` sigue en el motor (`G-GEO-06` retirado) |
| C-GEO-19 | Borrar el área barrida por un trazo (eraser) | `flatcam:appEditors/appGeoEditor.py:5678` | No existe la herramienta ni el gesto (`cam-ui/src/shell/tool.rs:73` no la tiene) | fuera-de-alcance | S6: el eraser edita geometría (`G-GEO-04` retirado) |
| C-GEO-20 | Explotar una forma compuesta en sus piezas | `flatcam:appEditors/appGeoEditor.py:4438` | No existe; la unión ya reparte fronteras en entidades (`cam-app/src/command.rs:250`) | fuera-de-alcance | S6: explotar es cirugía de geometría (`G-GEO-05` retirado) |
| C-GEO-21 | Unir contornos abiertos en uno | `flatcam:docs/features/geometry/README.md:82` (módulo vacío) | `join` (`cam-geom/src/join.rs:27`); `JoinEntities` (`cam-app/src/command.rs:358`); `UiAction::Join` (`cam-ui/src/actions/mod.rs:120`) | fuera-de-alcance | S6: unir contornos es autoría; `join` sigue en el motor |
| C-GEO-22 | Simplificar una forma con una tolerancia | `flatcam:docs/features/geometry/README.md:82` | La política `Simplify` existe y ningún kernel la consume (`cam-geom/src/tolerance.rs:22`, `:66`); sólo hay suavizado al importar (`cam-ui/src/shell/action.rs:518`) | fuera-de-alcance | S6: simplificar edita geometría (`G-GEO-14` retirado) |
| C-GEO-23 | Unión de las formas seleccionadas | `flatcam:appEditors/appGeoEditor.py:1992` | `combine` (`cam-geom/src/boolean.rs:3045`) y `CombineEntities` (`cam-app/src/command.rs:257`), sin shell que lo ofrezca | fuera-de-alcance | S6: unir formas es autoría (`G-GEO-02` retirado) |
| C-GEO-24 | Intersección de dos regiones | `flatcam:appEditors/appGeoEditor.py:2082` | `BooleanOp::Intersection` existe (`cam-geom/src/boolean.rs:1714`) y ningún `Command` la usa (`cam-app/src/command.rs:114`) | fuera-de-alcance | S6: intersecar formas es autoría (`G-GEO-01` retirado) |
| C-GEO-25 | Restar una región de otra conservando las islas | `flatcam:appEditors/appGeoEditor.py:2145` | `Region::subtract` (`cam-geom/src/region.rs:156`) y `SubtractEntities` (`cam-app/src/command.rs:270`), sin shell que lo ofrezca | fuera-de-alcance | S6: restar es autoría (`G-GEO-02` retirado) |
| C-GEO-26 | Seleccionar por clic y por marquesina | `flatcam:docs/features/geometry/README.md:81` | `pick` (`cam-view/src/pick.rs:25`), `box_select` (`:69`), `SetSelection` (`cam-ui/src/actions/mod.rs:133`) | paridad | |
| C-GEO-27 | Snap a rejilla y a vértices con distancia máxima | `flatcam:appEditors/appGeoEditor.py:1757` | Cuatro clases: `Endpoint`, `Midpoint`, `Center`, `Grid` (`cam-view/src/pick.rs:150`, `:283`) | paridad | Camcraft tiene más clases; la distancia es fija en píxeles |
| C-GEO-28 | Fijar el sentido de fresado al dibujar | `flatcam:docs/features/geometry/data.md:169` | `MillingDirection` en el toolpath (`cam-model/src/lib.rs:453`) | sustituido | §5.5 |
| C-GEO-29 | Biblioteca de herramientas persistente fuera del proyecto | `flatcam:docs/architecture/c4-containers.md:43` | `tools.sqlite` con migraciones (`cam-store/src/tools.rs:378`, `:39`) | paridad | §5.6 para el formato |
| C-GEO-30 | Alta, edición y copia de una herramienta | `flatcam:appDatabase.py:1891`, `flatcam:appDatabase.py:2043` | `cam-ui/src/tool_library/shell.rs:67`, `:83` en `cam-ui`; IPC `create`/`duplicate`/`save` (`src-tauri/src/lib.rs:2029`, `:2037`, `:2021`) | paridad | |
| C-GEO-31 | Borrar una herramienta de la biblioteca | `flatcam:appDatabase.py:2076` | `remove_tool` (`cam-store/src/tool_edit.rs:265`) llamado desde `cam-ui/src/tool_library/shell.rs:100`; sin comando IPC | divergente | D5 |
| C-GEO-32 | Editar avances, pasadas y paso lateral de una herramienta | `flatcam:docs/features/cam-tools/data.md:22` | Formulario de `cam-ui` (`cam-ui/src/tool_library/form.rs:46`) y escritura en `cam-ui/src/tool_library/dialog.rs:1123`; el IPC de Tauri no acepta esas claves (`src-tauri/src/lib.rs:1765`) | divergente | D4 |
| C-GEO-33 | Importar y exportar la biblioteca como archivo | `flatcam:appDatabase.py:2110`, `flatcam:appDatabase.py:2168` | `cam-store/src/tool_file.rs:26`; `cam-ui/src/tool_library/shell.rs:213`, `:258`; IPC `src-tauri/src/lib.rs:2240`, `:2248` | paridad | |
| C-GEO-34 | Siete formas de herramienta, con punta en V de diámetro y ángulo | `flatcam:appDatabase.py:31`, `flatcam:appDatabase.py:1914` | `ToolKind::ALL` con siete (`cam-store/src/tools.rs:173`); campos por tipo (`cam-ui/src/tool_library/family.rs:70`); `included_angle`/`flat_diameter` (`cam-store/src/tools.rs:286-288`) | paridad | Vocabularios distintos: `C1..L` frente a `flat-end-mill…` |
| C-GEO-35 | Destino de la herramienta (para qué operación se propone) | `flatcam:appDatabase.py:30` | `ToolKind` codifica un uso (`cam-store/src/tools.rs:148`); no hay campo de destino | parcial | `G-GEO-09` |
| C-GEO-36 | Ventana de diámetro `tol_min`/`tol_max` de la ficha | `flatcam:appDatabase.py:2497` | Ningún campo equivalente (`cam-store/src/tools.rs:273`) | ausente | `G-GEO-08` |
| C-GEO-37 | Traer a la operación una herramienta que ya existe en la biblioteca | `flatcam:appDatabase.py:2631` | Referencia por `tool_id`/número en vez de copia (`cam-model/src/lib.rs:643-645`, `cam-store/src/tools.rs:1008`) | sustituido | §5.7 |
| C-GEO-38 | Tabla de herramientas por objeto, con parámetros por herramienta | `flatcam:docs/features/geometry/data.md:100` | Datos de corte por herramienta en la biblioteca; la operación lleva los suyos (`cam-model/src/lib.rs:570`) | sustituido | §5.8 |
| C-GEO-39 | Parámetros de mecanizado por herramienta: Z de corte, Z de seguridad, cambio, dwell, husillo | `flatcam:docs/features/geometry/data.md:109` | Son parámetros de la operación (`cam-model/src/lib.rs:570`, `:580`) y `MillingDirection` (`:453`) | sustituido | §5.8; la generación es `04` |
| C-GEO-40 | Huella de la herramienta en el barrido; con punta en V la profundidad depende del ángulo | `flatcam:appPlugins/ToolMilling.py:2362` | `ToolShape` con dos variantes (`cam-move/src/lib.rs:124`) derivadas del ángulo (`cam-app/src/generate.rs:597`) | parcial | `G-GEO-07` |
| C-GEO-41 | Editar la geometría del documento desde la interfaz | `flatcam:docs/features/geometry/README.md:81` | `cam-ui` la edita; la SPA no invoca ningún `geometry_*` (`src-tauri/src/lib.rs:2343`, sin llamadas en `src/`) | divergente | D1–D3 |

## 5. Divergencias deliberadas

**5.1 La geometría no se agrupa por herramienta.** FlatCAM hace que cada fila de herramienta sea dueña
de un trozo de geometría (`flatcam:docs/features/geometry/data.md:100`). Camcraft guarda una entidad
por contorno en una capa (`cam-model/src/lib.rs:395`) y liga herramienta y geometría en el `Toolpath`
(`cam-model/src/lib.rs:633`). Agrupar por herramienta obligaría a que la misma geometría existiera dos
veces —una por
herramienta que la usa— y a elegir cuál es la canónica cuando dos operaciones comparten un contorno. No
es un gap.

**5.2 Milímetros en todo el interior.** FlatCAM lleva `units` por objeto y convierte con un factor
(`flatcam:docs/features/geometry/data.md:172`). Camcraft declara la unidad en el documento y guarda
milímetros, con la conversión en el borde (`cam-units/src/lib.rs:5`). Una unidad por objeto haría que dos
objetos del mismo documento no se pudieran comparar sin convertir, y la comparación es la que decide una
unión.

**5.3 No hay sesión de edición.** FlatCAM entra y sale del editor y al salir escribe `solid_geometry`
(`flatcam:docs/features/geometry/states.md:53`). En Camcraft el documento **es** la geometría: cada
gesto es un comando que se aplica a una copia, valida y deja una instantánea
(`cam-app/src/lib.rs:207`). Un modo de edición con su propio búfer sería un segundo documento que puede
perder lo que el primero ya aceptó.

**5.4 Los arcos son arcos.** FlatCAM no guarda arcos: `geometry_circle_steps` fija la polilínea
(`flatcam:docs/features/geometry/data.md:162`), y el barrido de un `D01` es un `buffer` de Shapely
sobre esa polilínea (`odd/reports/arc-stroke-procedure.md` §2). Camcraft conserva el arco hasta el
post-procesador
(`cam-geom/src/lib.rs:8-11`), y cuando una operación debe teselar lo declara: `ArcPolicy::Flatten` y el
error de cuerda están en la política de tolerancia (`cam-geom/src/tolerance.rs:10`).

**5.5 El sentido de fresado pertenece a la operación, no al dibujo.** FlatCAM invierte el camino al
guardar la forma cuando el editor está en `cl` (`flatcam:docs/features/geometry/data.md:169`).
Camcraft lo pone en el
toolpath (`cam-model/src/lib.rs:453`): la misma geometría dibujada una vez sirve para las dos direcciones,
que es lo que permite comparar dos programas sin volver a dibujar.

**5.6 Una base con esquema en vez de un JSON por instalación.** FlatCAM edita un
`tools_db_<version>.FlatDB`
JSON por instalación (`flatcam:docs/architecture/c4-containers.md:43`). Camcraft usa SQLite con
migraciones hacia adelante y huella por migración (`cam-store/src/tools.rs:39`), y exporta a JSON para
intercambiar (`cam-store/src/tool_file.rs:26`). El JSON es el formato de intercambio, no el de trabajo.

**5.7 La herramienta se referencia, no se copia.** FlatCAM trae una copia de la herramienta de la base a
la tabla de la operación (`flatcam:appDatabase.py:2631`), y desde ahí las dos viven separadas. Camcraft
guarda `tool_id` (`cam-model/src/lib.rs:643`) y resuelve al generar (`cam-store/src/tools.rs:1006`):
editar la herramienta cambia todos los programas que la usan, que es la razón de tener una biblioteca.

**5.8 Los parámetros de máquina no están en la ficha.** FlatCAM mete veinte claves de mecanizado en la
ficha de herramienta (`flatcam:docs/features/geometry/data.md:109`). Camcraft deja en la ficha la
geometría y los datos de corte —avance, plunge, husillo, pasada— y pone profundidad, peck, dwell y
método en la operación
(`cam-model/src/lib.rs:570`). Un mismo cortador se usa a profundidades distintas en dos operaciones sin
duplicar la herramienta.

**5.9 Dos superficies, un motor.** El workspace tiene dos aplicaciones —`cam-ui` (egui) y el host Tauri
con la SPA— y las dos usan `cam-app`/`cam-geom`. La autoría geométrica está en la primera
(`cam-ui/src/actions/mod.rs:66`) y la segunda sólo autoriza toolpaths y biblioteca
(`src-tauri/src/lib.rs:2325`). Es una divergencia organizativa, no funcional: el motor y sus reglas son
los mismos, y por eso la comparación de este documento se hace contra el kernel y contra la mejor
superficie disponible.

## 6. Gaps priorizables

Los gaps de las filas `parcial` y `ausente` funcionales. Las filas `divergente` (C-GEO-31, C-GEO-32,
C-GEO-41) no producen gap: producen las correcciones D1–D5 de §3.5. `Tamaño`: S/M/L. `Riesgo`: el número
del ítem de alto riesgo de Task Size; aquí sólo se usan el 3 —cambia la salida que una ruta existente
produce para una entrada dada, tal como se usa en `odd/tasks/013-raster-far-edge-pass.md:37`— y el 5
—añade una dependencia al binario, `odd/tasks/014-shell-open-document.md:37`—.

**Cinco gaps viven y diez quedan retirados por S6.** Los vivos son los de la ficha de herramienta
(G-GEO-07, G-GEO-08, G-GEO-09), la rejilla (G-GEO-13) y el diagnóstico de validez (G-GEO-15): ninguno
autoriza geometría, y los tres primeros los necesita cualquier toolpath. Los diez retirados son los que
sólo existían para crear o editar geometría de autor. Un gap retirado **no se borra**: conserva su id, su
sitio en la tabla y el criterio que lo hacía verificable, y su columna `Tamaño` dice `retirado (S6)` para
que ni el roadmap ni un lector futuro lo lean como trabajo pendiente ni como una ausencia inexplicada.
Los criterios se conservan porque siguen siendo la definición de la capacidad renunciada; si el humano
revierte S6, el trabajo empieza por ellos.

| ID | Qué falta | Criterio de paridad verificable | Depende de | Tamaño | Riesgo |
| --- | --- | --- | --- | --- | --- |
| G-GEO-01 | **Retirado (S6):** `Intersection` como comando es autoría geométrica: el visor no intersecta formas. El kernel sigue teniendo la operación. | *(criterio original, conservado para la historia)* Existe una variante de comando que intersecta dos contornos; una intersección vacía se informa como `Combined::Empty` y no se guarda; dos contornos que se tocan sólo en un punto se rechazan nombrando el punto y no devuelven una entidad de área cero | — | retirado (S6) | — |
| G-GEO-02 | **Retirado (S6):** la unión y la resta desde una superficie existen para editar geometría de autor; el visor no las lleva. | *(criterio original, conservado para la historia)* Desde la shell, unir dos contornos cerrados produce una entidad y un solo paso de deshacer; restar conserva como entidades separadas las islas que la resta no toca; un contorno citado por un toolpath se rechaza nombrando el toolpath y no se escribe nada | — | retirado (S6) | — |
| G-GEO-03 | **Retirado (S6):** crear una capa vacía y elegir dónde dibujar es autoría; las capas nacen de la importación. | *(criterio original, conservado para la historia)* Existe un comando que crea una capa con id libre, nombre, rol y lado y el documento sigue validando; dibujar con una capa seleccionada en el navegador añade la entidad a **esa** capa y sin capa seleccionada la acción se niega nombrando la capa; la capa nueva y la entidad son deshacibles en un paso cada una | — | retirado (S6) | — |
| G-GEO-04 | **Retirado (S6):** el eraser es una resta de geometría de autor. | *(criterio original, conservado para la historia)* Arrastrar sobre una región le quita exactamente el área barrida y conserva las islas que el trazo no toca; es un solo paso de deshacer; si el trazo vaciaría la entidad, se rechaza nombrándola en vez de dejar una entidad sin área | — | retirado (S6) | — |
| G-GEO-05 | **Retirado (S6):** explotar una forma es cirugía de geometría de autor. | *(criterio original, conservado para la historia)* Explotar una entidad de dos fronteras produce dos entidades y ninguna comparte área con la otra; cada pieza hereda la procedencia del original; es un paso de deshacer | — | retirado (S6) | — |
| G-GEO-06 | **Retirado (S6):** el buffer edita geometría de autor. | *(criterio original, conservado para la historia)* Un contorno abierto se puede engrosar (offset de trazo) y el resultado es una región cerrada; el estilo de unión (miter/redondo) es un parámetro con defecto explícito; un offset que se colapsa se rechaza nombrando la causa, nunca devuelve un contorno auto-intersectado | — | retirado (S6) | — |
| G-GEO-07 | Huella real de cada tipo de herramienta en el barrido | `ToolShape` cubre los siete `ToolKind`, o la generación rechaza nombrándolos los tipos que no puede barrer; simular una `ball-nose` de 6 mm deja una semiesfera de 3 mm de radio de punta y no un cilindro; el rechazo y la huella se verifican en la misma prueba | — | M | 3 |
| G-GEO-08 | Ventana de diámetro de la ficha (`tol_min`/`tol_max`) | La ficha guarda dos longitudes, con `tol_min <= tol_max` y `tol_min >= 0`; una ventana invertida se rechaza con su propia frase; exportar e importar la biblioteca reproduce la ventana | — | S | none |
| G-GEO-09 | Destino de la herramienta | La ficha guarda un destino de un conjunto cerrado; cambiar de destino no toca geometría ni avances; la biblioteca se agrupa u ordena por destino y una herramienta sin destino se informa como tal en vez de caer en un valor por defecto silencioso | — | S | none |
| G-GEO-10 | **Retirado (S6):** insertar texto es crear geometría; el texto entra como contorno del CAD por SVG (T2). | *(criterio original, conservado para la historia)* Un texto con fuente, tamaño y ángulo produce contornos cerrados en milímetros; un texto sin fuente disponible se rechaza nombrándolo; el error de aproximación de las curvas se reporta como el de `AddEllipse` | — | retirado (S6) | — |
| G-GEO-11 | **Retirado (S6):** inclinar es transformar geometría de autor. | *(criterio original, conservado para la historia)* Un factor de inclinación por eje está en `Transform`; aplicarlo a una selección con arcos devuelve el número de arcos perdidos, igual que `Scale`; un factor no finito se rechaza antes de tocar nada | — | retirado (S6) | — |
| G-GEO-12 | **Retirado (S6):** fundir dos objetos es unir geometría de autor; una capa se organiza, no se fusiona. | *(criterio original, conservado para la historia)* Fusionar dos capas conserva la unión de entidades, no duplica ids y deja una sola capa; dos toolpaths que citaban entidades de la capa consumida siguen resolviendo, o la fusión se rechaza nombrándolos | — | retirado (S6) | — |
| G-GEO-13 | Paso de rejilla configurable por eje, con enlace | El paso es un número por eje que el snap respeta; cero desactiva esa clase de snap y el chip lo dice (`Grid —`); con el enlace activo, teclear X copia Y | — | S | none |
| G-GEO-14 | **Retirado (S6):** simplificar edita geometría de autor; el suavizado de importación, que sí queda, ya existe. | *(criterio original, conservado para la historia)* Existe un comando de simplificación con una tolerancia en milímetros, alcanzable desde la shell; una simplificación que cambie el área más que la tolerancia se rechaza; el kernel deja de declarar `Simplify` sin consumidor (`cam-geom/src/tolerance.rs:66`) | — | retirado (S6) | — |
| G-GEO-15 | Diagnóstico de validez en una shell | La shell muestra por entidad seleccionada: cerrado o hueco de apertura en mm, auto-intersecciones con coordenada y par de segmentos, y segmentos degenerados; los números coinciden con los de `cam-cli check` sobre el mismo documento | — | S | none |
