---
page-id: 43
title: "Superficie de comandos: FlatCAM vs Camcraft"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Superficie de comandos: FlatCAM vs Camcraft

Inventaría **qué comandos puede invocar un usuario de FlatCAM** (una fila por entrada de menú o botón de
barra) y **cuáles de ésos puede invocar hoy un usuario de Camcraft**, verificado contra el código de este
repositorio. No juzga la apariencia ni la disposición de los widgets —eso queda fuera de S5— y no decide
qué comandos entran en nuestra ribbon. `Propuesta` ya no es sólo una propuesta: el humano decidió (L4
de `odd/tasks/138-flatcam-parity.md`, que entra en la ficha como **S6**) que el banco de trabajo es un
**visor**, que el origen de trabajo sale siempre del tablero, que la doble cara se alinea en el taller y
que la calculadora de V-bit, «Informar de un fallo» y «Acerca de» se construyen. Donde S6 habla, la
columna es la decisión y las filas afectadas lo dicen en su nota; lo que S6 no toca sigue siendo
propuesta del redactor (§8). La planificación es de T7 (`07-roadmap-paridad.md`).

## 1. Alcance y fuentes

**Lado FlatCAM.** El inventario sale del **código**, no de su documentación C4: los cuatro documentos de
`docs/features/app-shell/` (`README.md`, `data.md`, `flows.md`, `states.md`) **no nombran un solo menú ni
una sola barra** —la búsqueda de `menu|toolbar` sobre los cuatro no devuelve coincidencias—, así que un
inventario hecho sólo con ellos tendría cero filas. Tampoco está en `defaults.py`: ese archivo guarda
preferencias y banderas, no la estructura de la interfaz. La fuente autoritativa es `appGUI/MainGUI.py`,
que en un solo `__init__` construye la barra de menú (líneas 115–830), las barras de herramienta (líneas
991–1059) y las acciones de cada barra (líneas 1064–1371); `appMain.py` conecta cada acción con su
ranura (líneas 2092–2350). Los nombres Tcl salen de `tclCommands/*.py`, que declara `aliases` por comando.

Rutas FlatCAM de esta página: relativas a `/home/th3g3ntl3man/Code/flatcam`. Van en prosa —«MainGUI.py,
línea 1171»— y no como cita de código, porque no son rutas de este repositorio y
`scripts/check-citations.sh` sólo resuelve rutas del árbol. Las rutas de Camcraft sí van como cita
`path:line` y están verificadas una por una (§9).

**Lado Camcraft.** Sólo código de `HEAD` (`730f398`). La documentación propia se cita únicamente para
señalar intención, nunca como prueba de que algo exista.

**Qué no cubre.** No cuenta atajos de teclado como comandos propios (van en la fila de su comando), no
cuenta widgets (campos, casillas, selectores: el `S5` enmendado los excluye) y no cuenta los comandos que
sólo existen en Tcl sin ninguna entrada de interfaz: ésos van en §3.10 como lista, porque el nombre Tcl es
justamente lo que aquí sirve de identificador estable y conviene tener el conjunto completo a la vista.

## 2. Cómo se lee el inventario

**Un comando es una entrada invocable**: una acción de menú o un botón de barra que ejecuta algo. Una
entrada que aparece en dos sitios (p. ej. `Select All` en `Edit` y en `Objects`, o `Zoom Fit` en el menú
`View` y en la barra `View`) es **una fila** y su columna `Dónde vive` enumera los dos sitios. Las
entradas meramente informativas o de enlace externo (Ayuda, Donate, YouTube) sí son filas: son invocables,
aunque su propuesta sea descartarlas.

**Los seis tokens** son los del set, definidos en `01-documento-y-espacio.md` §1
(`docs/planning/flatcam-parity/01-documento-y-espacio.md:49`). Esta página los aplica al **comando
invocable**, que es su sujeto, y por eso precisa una lectura en un punto: `ausente` aquí significa «no hay
comando invocable», aunque la capacidad de fondo exista; en ese caso la columna `Camcraft` dice **dónde
vive la capacidad** y la nota lo nombra. `01` define el token sobre la capacidad, no sobre el comando, y
las dos lecturas coinciden siempre en `paridad` y en `sustituido`.

| Token | Qué afirma aquí |
|---|---|
| `paridad` | El comando existe en Camcraft, se invoca desde una superficie del producto y hace lo mismo |
| `parcial` | Hay un comando invocable, pero hace menos, o hace otra cosa que cubre sólo una parte |
| `ausente` | No hay comando invocable; la columna `Camcraft` dice dónde vive la capacidad si existe |
| `divergente` | Lo que la documentación de Camcraft promete y lo que su código ofrece no coinciden |
| `sustituido` | Camcraft cubre el comando con otro mecanismo (la CLI sin ventana, la edición en el panel) |
| `fuera-de-alcance` | El comando se rechaza a propósito: sólo tiene sentido con el modelo de shell de FlatCAM (D1) o pertenece a la autoría, al origen o a la doble cara que la decisión de producto S6 dejó fuera del visor |

**Por qué el nombre Tcl es el identificador estable.** La etiqueta de la interfaz es ambigua y a veces
miente: `Save` en el menú `File` de FlatCAM abre un submenú con dos comandos; `Tools Database` es el
editor de la biblioteca de herramientas, no un comando sobre la base; `options` en Tcl **no** son las
preferencias, devuelve las opciones de un objeto. El alias Tcl (`isolate`, `ncc`, `export_dxf`, `new`,
`write_gcode`) no cambia con la traducción ni con el rediseño del menú, y es lo que un lector puede buscar
en `tclCommands/`. Por eso la columna `Nombre Tcl` existe aunque el comando se invoque por menú.

**La columna `ID`.** Un `G-UI-NN` es una brecha **nueva de superficie de comando** y lleva criterio de
paridad verificable en §7. Una flecha (`→ G-GEO-03`) es un **puntero**: el comando falta porque falta una
capacidad que otro documento del set ya contó, y aquí no se crea una brecha duplicada. Un guion (`—`)
significa que no hay brecha porque no hay trabajo propuesto: el comando ya existe (`paridad`,
`sustituido`) o se rechaza (`fuera-de-alcance`, o `Propuesta: descartar`), y en ese segundo caso su razón
está en §6.

`divergente` no aparece en el registro: el registro clasifica **comandos** y una divergencia doc↔código es
una afirmación sobre una frase, no sobre un comando. Las que esta página encuentra están en §4.3, con el
token y su cita.

## 3. Inventario de FlatCAM

Agrupado por el menú o la barra donde vive, que es como FlatCAM lo organiza. Aquí hay **una fila por
entrada visible** (159), y por eso una misma acción puede aparecer en dos grupos —`Select All` está en
`Edit` y en `Objects`, `Snap to grid` en el menú `View` y en su barra—. El registro de §5 tiene **una fila
por comando** (154): es el que cuenta, y su columna `Dónde vive` enumera los dos sitios.

### 3.1 Menú `File`

| Comando | Dónde vive | Nombre Tcl | Qué hace |
|---|---|---|---|
| New Project (Ctrl+N) | `File` | `new` | Vacía la memoria y empieza un proyecto en blanco |
| New > Geometry (N) | `File > New` | `new_geometry` | Crea un objeto Geometry vacío para dibujar dentro |
| New > Gerber (B) | `File > New` | `new_gerber` | Crea un objeto Gerber vacío con su tabla de aperturas |
| New > Excellon (L) | `File > New` | `new_excellon` | Crea un objeto Excellon vacío con su tabla de herramientas |
| New > Document (D) | `File > New` | — | Crea un objeto de notas (texto libre) dentro del proyecto |
| Open Project (Ctrl+O) | `File > Open` | `open_project` | Abre un `.FlatPrj` |
| Open Gerber (Ctrl+G) | `File > Open` | `open_gerber` | Abre un archivo Gerber suelto como objeto |
| Open Excellon (Ctrl+E) | `File > Open` | `open_excellon` | Abre un Excellon suelto como objeto |
| Open G-Code | `File > Open` | `open_gcode` | Abre un programa G-code existente como CNCJob |
| Open Config | `File > Open` | — | Carga un archivo de preferencias en la sesión |
| Recent projects | `File` (submenú dinámico) | — | Reabre un proyecto reciente |
| Recent files | `File` (submenú dinámico) | — | Reabre un archivo suelto reciente |
| Save Project (Ctrl+S) | `File > Save` | `save_project` | Guarda el proyecto en su ruta |
| Save Project As (Ctrl+Shift+S) | `File > Save` | — | Guarda el proyecto en una ruta nueva |
| New Script | `File > Scripting`, barra `Shell` | — | Crea un archivo `.Tcl` de automatización |
| Open Script | `File > Scripting`, barra `Shell` | — | Abre un script para editarlo o ejecutarlo |
| Open Example | `File > Scripting` | — | Abre uno de los scripts de ejemplo incluidos |
| Run Script (Shift+S) | `File > Scripting`, barra `Shell` | — | Ejecuta el script abierto contra el documento |
| Import > SVG as Geometry | `File > Import` | `open_svg`, `import_svg` | Importa un SVG como geometría |
| Import > SVG as Gerber | `File > Import` | — | Importa un SVG como objeto Gerber (con aperturas) |
| Import > DXF as Geometry | `File > Import` | `open_dxf` | Importa un DXF como geometría |
| Import > DXF as Gerber | `File > Import` | — | Importa un DXF como objeto Gerber |
| Import > HPGL2 as Geometry | `File > Import` | — | Importa un HPGL2 de plotter como geometría |
| Export > Export SVG | `File > Export` | `export_svg` | Escribe la geometría como SVG |
| Export > Export DXF | `File > Export` | `export_dxf` | Escribe la geometría como DXF |
| Export > Export PNG | `File > Export` | — | Guarda la vista del lienzo como imagen |
| Export > Export Excellon | `File > Export` | `export_excellon` | Escribe un objeto Excellon como archivo de taladro |
| Export > Export Gerber | `File > Export` | `export_gerber` | Escribe un objeto Gerber como archivo Gerber |
| Backup > Import Preferences from file | `File > Backup` | — | Sustituye las preferencias vigentes por las de un archivo |
| Backup > Export Preferences to file | `File > Backup` | — | Copia las preferencias vigentes a un archivo |
| Backup > Save Preferences | `File > Backup` | — | Persiste las preferencias vigentes sin cerrar |
| Print (PDF) (Ctrl+P) | `File` | — | Compone las hojas y abre el diálogo de impresión |
| Exit | `File` | `quit_app` | Cierra la aplicación guardando preferencias y disposición |

Más un comando que no está en ningún menú y sí en el panel del objeto: **Save (Export Code)** en las
propiedades del CNCJob (appGUI/ObjectUI.py, línea 1443), el único camino de la interfaz a un archivo G-code
(`export_gcode`, `write_gcode`).

### 3.2 Menú `Edit`

| Comando | Dónde vive | Nombre Tcl | Qué hace |
|---|---|---|---|
| Edit Object (E) | `Edit`, barra `Edit` | — | Abre el editor modal del objeto seleccionado |
| Exit Editor (Ctrl+S) | `Edit`, barra `Edit` | — | Cierra el editor modal y devuelve el objeto al proyecto |
| Conversion > Convert Single to MultiGeo | `Edit > Conversion` | — | Convierte un objeto de geometría simple a multigeometría |
| Conversion > Convert Multi to SingleGeo | `Edit > Conversion` | — | Convierte una multigeometría en geometría simple |
| Conversion > Convert Any to Geo | `Edit > Conversion` | — | Convierte cualquier objeto en un objeto Geometry |
| Conversion > Convert Any to Gerber | `Edit > Conversion` | — | Convierte cualquier objeto en un objeto Gerber |
| Conversion > Convert Any to Excellon | `Edit > Conversion` | — | Convierte cualquier objeto en un objeto Excellon |
| Join Objects > Join Geo/Gerber/Exc -> Geo | `Edit > Join Objects` | `join_geometry`, `join_geometries` | Funde objetos de tipos distintos en un Geometry combinado |
| Join Objects > Join Excellon(s) -> Excellon | `Edit > Join Objects` | `join_excellon`, `join_excellons` | Funde varios Excellon en uno |
| Join Objects > Join Gerber(s) -> Gerber | `Edit > Join Objects` | — | Funde varios Gerber en uno |
| Copy (Ctrl+C) | `Edit`, barra `Edit`, menú contextual | — | Duplica los objetos seleccionados en el árbol |
| Delete (DEL) | `Edit`, barra `Edit`, menú contextual | `delete`, `del` | Borra los objetos seleccionados |
| Num Move | `Edit`, menú contextual | — | Mueve lo seleccionado una distancia numérica |
| Set Origin (O) | `Edit`, barra `Edit` | `set_origin`, `origin` | Fija el origen de trabajo en un punto elegido |
| Move to Origin (Shift+O) | `Edit` | — | Mueve lo seleccionado al origen |
| Custom Origin | `Edit` | — | Fija una referencia de origen propia del objeto |
| Jump to Location (J) | `Edit`, barra `Edit` | — | Centra la vista en una coordenada tecleada |
| Locate in Object (Shift+J) | `Edit`, barra `Edit` | — | Centra la vista en un punto predefinido del objeto |
| Select All (Ctrl+A) | `Edit`, `Objects` | — | Selecciona todos los objetos del proyecto |
| Preferences (Shift+P) | `Edit` | — | Abre el diálogo de preferencias |

### 3.3 Menú `Options`

| Comando | Dónde vive | Nombre Tcl | Qué hace |
|---|---|---|---|
| Rotate Selection (Shift+R) | `Options` | — | Rota lo seleccionado un ángulo dado |
| Skew on X axis (Shift+X) | `Options` | `skew` | Inclina lo seleccionado sobre el eje X |
| Skew on Y axis (Shift+Y) | `Options` | `skew` | Inclina lo seleccionado sobre el eje Y |
| Flip on X axis (X) | `Options` | `mirror` | Espeja lo seleccionado sobre el eje X |
| Flip on Y axis (Y) | `Options` | `mirror` | Espeja lo seleccionado sobre el eje Y |
| View source (Alt+S) | `Options`, menú contextual | — | Muestra el texto del archivo de origen del objeto |
| Tools Database (Ctrl+D) | `Options` | — | Abre el editor de la biblioteca de herramientas |
| Experimental > 3D Area | `Options > Experimental` | — | Marca en 3D un área del tablero |

### 3.4 Menú `View`

| Comando | Dónde vive | Nombre Tcl | Qué hace |
|---|---|---|---|
| Enable all (Alt+1) | `View` | `plot_all` | Vuelve a dibujar todos los objetos |
| Disable all (Alt+2) | `View`, barra `View` (Clear Plot) | `plot_all` | Retira todos los objetos del lienzo |
| Enable non-selected (Alt+3) | `View` | — | Dibuja sólo los no seleccionados |
| Disable non-selected (Alt+4) | `View` | — | Retira del lienzo los no seleccionados |
| Zoom Fit (V) | `View`, barra `View` | — | Encuadra todo el dibujo |
| Zoom In (=) | `View`, barra `View` | — | Acerca la vista |
| Zoom Out (-) | `View`, barra `View` | — | Aleja la vista |
| Redraw All (F5) | `View`, barra `View` (Replot) | `plot_all` | Redibuja el lienzo completo |
| Toggle Code Editor (Shift+E) | `View` | — | Muestra u oculta el editor del G-code del job |
| Toggle FullScreen (Alt+F10) | `View` | — | Pantalla completa |
| Toggle Plot Area (Ctrl+F10) | `View` | — | Oculta o muestra el área de dibujo |
| Toggle Project/Properties/Tool (`) | `View`, menú contextual | — | Oculta o muestra el panel lateral |
| Toggle Grid Snap (G) | `View`, barra `Grid` (Snap to grid) | — | Activa o desactiva el ajuste a rejilla |
| Toggle Grid Lines (Shift+G) | `View` | — | Muestra u oculta la rejilla |
| Toggle Axis (Shift+A) | `View`, barra `Status` | — | Muestra u oculta los ejes |
| Toggle Workspace (Shift+W) | `View`, barra `Status` | — | Dibuja u oculta el rectángulo de la página (A4 …) |
| Toggle HUD (Shift+H) | `View`, barra `Status` | — | Muestra u oculta el HUD |
| Error Log | `View` | — | Abre el registro de errores de la sesión |

La barra `Grid` lleva además un widget de distancia de ajuste por eje y un conmutador de enlace X→Y, y la
barra `Status` un botón de preferencias: son los mismos comandos ya listados o widgets fuera de alcance.

### 3.5 Menú `Objects`

| Comando | Dónde vive | Nombre Tcl | Qué hace |
|---|---|---|---|
| Select All | `Objects` | — | Selecciona todos los objetos |
| Deselect All | `Objects` | — | Quita la selección |

### 3.6 Menú `Plugins`

| Comando | Dónde vive | Nombre Tcl | Qué hace |
|---|---|---|---|
| Command Line (S) | `Plugins`, barra `Shell` | — | Abre el dock de la consola Tcl |

### 3.7 Menú `Help`

| Comando | Dónde vive | Nombre Tcl | Qué hace |
|---|---|---|---|
| Obsolete Online Help (F1) | `Help` | — | Abre la ayuda en línea (declarada obsoleta por su propia etiqueta) |
| Bookmarks > Bookmarks Manager | `Help > Bookmarks` | — | Gestiona los marcadores de la ayuda |
| Report a bug | `Help` | — | Abre el gestor de incidencias del proyecto |
| Excellon Specification | `Help` | — | Abre la especificación Excellon en PDF |
| Gerber Specification | `Help` | — | Abre la especificación Gerber en PDF |
| Shortcuts List (F3) | `Help` | — | Lista los atajos de teclado |
| YouTube Channel (F4) | `Help` | — | Abre el canal de vídeo del proyecto |
| Donate | `Help` | — | Abre la página de donaciones |
| How To | `Help` | — | Abre el documento de primeros pasos |
| About | `Help` | — | Muestra versión y créditos |

### 3.8 Barras de herramienta: los comandos que no están en ningún menú

La mayoría de los botones repiten una entrada de menú (Open/Save, Copy/Delete, Zoom, Scripting, los tres
menús de editor) y ya están arriba. Éstos sólo existen como botón:

| Comando | Dónde vive | Nombre Tcl | Qué hace |
|---|---|---|---|
| Distance | barra `Edit` | — | Mide la distancia entre dos o más puntos |
| Snap to grid | barra `Grid` | — | Conmuta el ajuste a rejilla (misma acción que `Toggle Grid Snap`) |
| Snap to corner | barra `Grid` (oculto por defecto) | — | Conmuta el ajuste a esquinas |
| Drilling | barra `Plugin` | `drillcncjob` | Abre la herramienta de taladrado: genera el job de los agujeros |
| Milling | barra `Plugin` | `cncjob` | Abre la herramienta de fresado: genera el job de una geometría |
| Levelling | barra `Plugin` (deshabilitado, «work in progress») | — | Nivelaría el tablero por sondeo; no funciona |
| Isolation | barra `Plugin` | `isolate` | Abre la herramienta de aislamiento del cobre |
| Follow | barra `Plugin` | `follow` | Abre la herramienta de seguimiento de contorno |
| NCC | barra `Plugin` | `ncc`, `ncc_clear` | Abre la herramienta de despeje del no-cobre |
| Paint | barra `Plugin` | `paint` | Abre la herramienta de relleno por barrido |
| Cutout | barra `Plugin` | `cutout`, `geocutout` | Abre la herramienta de recorte del contorno del tablero |
| Panel | barra `Plugin` | `panelize`, `pan`, `panel` | Abre la herramienta de panelizado |
| Film | barra `Plugin` | — | Abre la herramienta de película (negativos para insoladora) |
| 2-Sided | barra `Plugin` | — | Abre la herramienta de doble cara (alineado de las dos caras) |
| Align | barra `Plugin` | `aligndrill`, `aligndrillgrid` | Abre la herramienta de alineado de objetos |
| Thieving | barra `Plugin` | — | Abre la herramienta de parches de cobre (*copper thieving*) |
| Markers | barra `Plugin` | — | Abre la herramienta de marcas de registro |
| Punch | barra `Plugin` | — | Abre la herramienta de punzonado de un Gerber |
| Calculators | barra `Plugin` | — | Abre la calculadora (V-bit, unidades, avances) |

### 3.9 Los tres menús de editor (Geo, Excellon, Gerber)

Aparecen en la barra de menú como `>Geo Editor<`, `>Excellon Editor<` y `>Gerber Editor<` y están ocultos y
deshabilitados hasta que se abre el editor modal de un objeto. Cada comando existe también como botón de la
barra de su editor.

**Geo Editor** (22)

| Comando | Nombre Tcl | Qué hace |
|---|---|---|
| Select | — | Herramienta de selección |
| Circle (O) | `add_circle` | Dibuja un círculo |
| Arc (A) | — | Dibuja un arco por tres puntos |
| Rectangle (R) | `add_rect`, `add_rectangle` | Dibuja un rectángulo |
| Path (P) | `add_polyline` | Dibuja una línea o polilínea |
| Polygon (N) | `add_polygon`, `add_poly` | Dibuja un polígono regular |
| Text (T) | — | Inserta texto como geometría |
| Simplification | — | Simplifica la forma con una tolerancia |
| Buffer (B) | `buffer`, `offset` | Engrosa o adelgaza una forma (offset) |
| Paint (I) | `paint` | Rellena una región con la herramienta |
| Eraser | — | Borra el área barrida por un trazo |
| Union (U) | `geo_union` | Une las formas seleccionadas |
| Explode | — | Separa una forma compuesta en sus piezas |
| Intersection (E) | — | Interseca dos formas |
| Subtraction (S) | `subtract_poly`, `subtract_rectangle` | Resta de la primera forma las demás |
| Alt Subtraction | `subtract_poly`, `subtract_rectangle` | Resta conservando también la primera |
| Cut Path (X) | `geoc` | Corta una forma con un trazo |
| Copy (C) | — | Duplica la forma seleccionada |
| Delete (DEL) | — | Borra la forma seleccionada |
| Transform (Alt+R) | `mirror`, `scale`, `skew` | Aplica una transformación a la forma |
| Move (M) | — | Mueve la forma seleccionada |
| Toggle Corner Snap (K) | — | Conmuta el ajuste a esquinas |

**Excellon Editor** (9)

| Comando | Nombre Tcl | Qué hace |
|---|---|---|
| Select | — | Herramienta de selección |
| Drill (D) | `add_drill` | Añade un taladro |
| Drill Array (A) | `add_drill` | Añade una matriz de taladros |
| Slot (W) | `add_slot` | Añade una ranura |
| Slot Array (Q) | `add_slot` | Añade una matriz de ranuras |
| Resize Drill (R) | — | Cambia el diámetro de los taladros seleccionados |
| Copy (C) | — | Duplica la selección |
| Delete (DEL) | — | Borra la selección |
| Move (M) | — | Mueve la selección |

**Gerber Editor** (17)

| Comando | Nombre Tcl | Qué hace |
|---|---|---|
| Select | — | Herramienta de selección |
| Pad (P) | `add_aperture` | Añade un pad (flash) con una apertura |
| Pad Array (A) | `add_aperture` | Añade una matriz de pads |
| Track (T) | — | Dibuja una pista |
| Region (N) | — | Dibuja una región |
| Poligonize (Alt+N) | — | Convierte los trazos en regiones poligonizadas |
| SemiDisc (E) | — | Añade una apertura de semicírculo |
| Disc (D) | — | Añade una apertura de círculo |
| Buffer (B) | `buffer`, `offset` | Engrosa o adelgaza la geometría |
| Simplification | — | Simplifica la geometría |
| Scale (S) | `scale` | Escala la geometría |
| Mark Area (Alt+A) | — | Marca un área del objeto |
| Import | — | Importa geometría dentro del editor |
| Eraser (Ctrl+E) | — | Borra el área barrida por un trazo |
| Copy (C) | — | Duplica la selección |
| Delete (DEL) | — | Borra la selección |
| Transform (Alt+R) | `mirror`, `scale`, `skew` | Aplica una transformación |

### 3.10 Comandos sólo de Tcl (sin entrada de interfaz)

Existen y se invocan, pero sólo desde la consola: `add_aperture`, `add_circle`, `add_drill`,
`add_polygon`, `add_polyline`, `add_rect`, `add_slot`, `aligndrill`, `aligndrillgrid`, `bbox`,
`bounding_box`, `buffer`, `clear`, `cncjob`, `cutout`, `delete`, `drillcncjob`, `exteriors`,
`export_dxf`, `export_exc`, `export_excellon`, `export_gcode`, `export_gerber`, `export_svg`, `follow`,
`geo_union`, `geoc`, `geocutout`, `get_active`, `get_bounds`, `get_names`, `get_path`, `get_sys`, `help`,
`import_svg`, `interiors`, `isolate`, `join_excellon`, `join_geometry`, `list_pp`, `list_sys`,
`milldrills`, `millslots`, `mirror`, `ncc`, `ncc_clear`, `new`, `new_excellon`, `new_geometry`,
`new_gerber`, `non_copper_regions`, `offset`, `open_dxf`, `open_excellon`, `open_folder`, `open_gcode`,
`open_gerber`, `open_project`, `open_svg`, `options`, `paint`, `panelize`, `plot_all`, `plot_objects`,
`quit_app`, `save`, `save_project`, `save_sys`, `scale`, `set_active`, `set_origin`, `set_path`, `set_sys`,
`skew`, `split_geometries`, `subtract_poly`, `subtract_rectangle`, `version`, `write_gcode`.

De toda la lista, sólo `options` (las opciones de un objeto, no las preferencias), `export_gcode` y
`write_gcode` (el programa del job, sin botón de menú) tienen una capacidad que ninguna fila de arriba
nombra. El resto son alias, utilidades de shell o el equivalente Tcl de un comando ya inventariado.

## 4. Estado de Camcraft, verificado contra código

### 4.1 Cómo se invoca hoy un comando

**No hay barra de menú.** La única superficie de comandos de la ventana es la ribbon, y una ribbon de una
sola pestaña: `const tabs = [{ id: 'home', label: 'Home' }]`
(`src/lib/components/organisms/RibbonToolbar.svelte:56`). Cada comando es un `<RibbonCommand>` con un
`onclick` que es una propiedad del componente, o —si el backend no puede— un botón `disabled` con su
`reason` escrita, que es el patrón que el propio componente documenta
(`src/lib/components/atoms/RibbonCommand.svelte:1`). La página del banco de trabajo es la que conecta cada
handler con el IPC (`src/routes/workbench/+page.svelte:137`, `src/routes/workbench/+page.svelte:179`, `src/routes/workbench/+page.svelte:207`, `src/routes/workbench/+page.svelte:225`, `src/routes/workbench/+page.svelte:256`, `src/routes/workbench/+page.svelte:338`, `src/routes/workbench/+page.svelte:361`,
`src/routes/workbench/+page.svelte:433`).

**No hay registro de comandos ni atajos.** El único intento de paleta es `CommandSearch`, que sin
`onquery` se dibuja deshabilitado y dice «Search not available yet»
(`src/lib/components/molecules/CommandSearch.svelte:52`). No hay `keydown` global: los dos que existen son
el cierre por Escape de un diálogo (`src/lib/components/organisms/SettingsDialog.svelte:416`). Es decir:
todo comando de Camcraft tiene que estar en la ribbon o en un panel; no hay segunda vía.

**Los paneles también invocan comandos.** El browser de objetos conmuta visibilidad de capa
(`src/lib/components/workbench/workbench.svelte.ts:560`), el inspector añade, renombra, re-asigna y borra
toolpaths (`src/lib/components/workbench/workbench.svelte.ts:751`, `:769`, `:813`), el panel de
herramientas hace el CRUD de la biblioteca (`src/lib/components/organisms/ToolLibraryPanel.svelte:118`) y
los ajustes escriben preferencias (`src/lib/components/organisms/SettingsDialog.svelte:430`).

**Los comandos IPC registrados son más que los invocables.** `invoke_handler()` registra 56 comandos
(`src-tauri/src/lib.rs:3549-3609`). De ellos, seis de geometría (`geometry_move`, `geometry_delete`,
`geometry_combine`, `geometry_subtract`, `geometry_join`, `geometry_trim`, `src-tauri/src/lib.rs:2184-2234`) y
`cam_program` (`src-tauri/src/lib.rs:2322`) **no tienen una sola invocación en `src/`**: existen, están
probados y la ventana no los llama. La capacidad está en el motor y la superficie no la publica.

**La otra shell.** `cam-ui` (la shell egui anterior) ya no existe en el workspace: sus acciones se
retiraron con la crate (ficha 143).

### 4.2 Los comandos sin ventana

`cam-cli` expone 16 subcomandos (`src-tauri/crates/cam-cli/src/lib.rs:57`): `validate`, `inspect`,
`import`, `export`, `check`, `drill`, `cutout`, `isolate`, `ncc`, `program`, `postp`, `tools`, `parts`,
`cutlist`, `report`, `script`. Ahí viven hoy la importación por archivo suelto, la exportación en los cuatro
formatos, la generación de programa y la ejecución de scripts. Cuando una fila de §5 dice `sustituido`, es
a esta superficie a la que se refiere, y la nota dice cuál.

### 4.3 Divergencias doc↔código de la superficie de comandos

Tres frases de la documentación propia, comprobadas contra el código; sólo la primera es una divergencia de
verdad. La clasificación es `divergente` en el sentido de `06-matriz-de-paridad.md` §2: dice qué lado está
desfasado, no que el código esté mal.

| Afirmación documentada | Lo que dice el código | Qué lado corregir |
|---|---|---|
| El banco de trabajo edita la geometría: «mover, borrar, combinar o restar geometría» (`docs/features/cam-authoring/README.md:19`) | La SPA no invoca **ningún** comando `geometry_*`: `src-tauri/src/lib.rs:2329` los registra y `src/` no los llama; `toolpath_delete` sí se invoca (`src/lib/components/workbench/workbench.svelte.ts:769`) | El documento: la superficie de geometría existe en el IPC y existía en el shell retirado (143), no en la ventana del producto (es la divergencia de C-GEO-41, aquí medida sobre los comandos) |
| El ribbon crea proyectos: «el comando `New` del ribbon pide primero la carpeta» (`docs/features/document-workspace/README.md:37`) | Dice la verdad, y por eso `New` no es un «proyecto nuevo» sino una importación: `src/routes/workbench/+page.svelte:177` llama a `:96` | Ninguno: lo que falta es el comando en blanco (G-DOC-03), no la frase |
| *Tool library* del ribbon abre su ventana (`docs/features/document-workspace/README.md:228`) | Cierto: `src/lib/components/organisms/RibbonToolbar.svelte:339` y `src/routes/workbench/+page.svelte:254` | Ninguno: paridad verificada por la propia cita |

De las tres, sólo la primera es deuda: las otras dos se comprobaron para no confundir «el documento no lo
cuenta» con «el código no lo hace».

### 4.4 Las ventanas del grupo `App`

La ribbon monta un solo diálogo por comando y todos se abren desde el store
(`src/lib/components/workbench/workbench.svelte.ts:411`), no desde una ruta: el layout raíz los
monta una vez (`src/routes/+layout.svelte:33`–`35`) y el comando sólo cambia el estado. Los tres del
tramo 6 (ficha 149):

| Ventana | Qué muestra | De dónde lo lee | Cómo se cierra |
|---|---|---|---|
| `Calculators` (V-bit depth) | La profundidad a la que baja una punta en V para un ancho de corte pedido, desde el diámetro, el ángulo incluido y el diámetro de la punta | `vbit_isolation_depth` (`src/lib/components/organisms/CalculatorsDialog.svelte:50`), la misma ley que aplica `cam-cli isolate` | `Esc`, el botón de cerrar o un clic en el fondo |
| `About` | La versión del manifiesto de Tauri y la del esquema del documento | `app_info` (`src/lib/components/organisms/AboutDialog.svelte:26`) | Ídem |
| `Report a bug` | Un texto listo para copiar con la versión, el sistema y la ruta del log, y un botón que abre la carpeta del log | `bug_report_info` (`src/lib/components/organisms/BugReportDialog.svelte:46`) | Ídem |

La calculadora no re-deriva nada: pide los tres números al comando y enseña la respuesta con cuatro
decimales; un campo vacío o no numérico se rechaza en la ventana sin invocar, y el rechazo del comando
se muestra tal cual. El informe de fallo no inventa la ruta: sin log escrito el texto dice que
todavía no hay log y el botón de abrir la carpeta no aparece; con log, el botón revela el archivo en
su carpeta.

## 5. Registro de comandos

Orden de las filas: el de §3. `Camcraft` es la evidencia más corta que decide el estado; las citas son
`path:line` de este repositorio.

### 5.1 `File`

| ID | Comando FlatCAM | Dónde vive | Camcraft (evidencia) | Estado | Propuesta | Nota |
|---|---|---|---|---|---|---|
| — | New Project | `File` | `New` de la ribbon abre el selector de carpeta y no crea un documento vacío: `src/routes/workbench/+page.svelte:177` → `:96`; `new_document` está registrado y sin consumidor: `src-tauri/src/lib.rs:2313` | parcial | imprescindible | C-DOC-14; el documento vacío es G-DOC-03 |
| — | New > Geometry | `File > New` | No hay comando que cree una capa: `src-tauri/crates/cam-import/src/folder.rs:1015` es el único creador y sólo desde una carpeta | fuera-de-alcance | descartar | S6: crear geometría dentro de la app es autoría; la capa nace de la importación (C-GEO-01, `G-GEO-03` retirado) |
| — | New > Gerber | `File > New` | No hay objeto Gerber: el modelo es capa con rol y entidad (`src-tauri/crates/cam-model/src/lib.rs:177`, `:395`) | fuera-de-alcance | descartar | S6: el objeto Gerber vacío es autoría; el rol del archivo entra con la capa importada |
| — | New > Excellon | `File > New` | Ídem: el rol `drill` existe, la capa vacía no | fuera-de-alcance | descartar | S6: el objeto Excellon vacío es autoría; el rol `drill` entra con la capa importada |
| — | New > Document | `File > New` | No hay objeto de notas en el modelo: `src-tauri/crates/cam-model/src/lib.rs:395` cierra el conjunto de entidades | ausente | descartar | §6 |
| — | Open Project | `File > Open` | `Open` → `open` → `open_document`: `src/routes/workbench/+page.svelte:72`, `src-tauri/src/lib.rs:2314` | paridad | imprescindible | |
| → G-IMP-02 | Open Gerber | `File > Open` | El lector existe (`src-tauri/crates/cam-gerber/src/lib.rs:2431`) y no hay entrada por archivo: la única es la carpeta (`src-tauri/crates/cam-import/src/folder.rs:220`) | ausente | imprescindible | C-IMP-01 |
| → G-IMP-02 | Open Excellon | `File > Open` | El lector existe (`src-tauri/crates/cam-excellon/src/lib.rs:194`) y sólo lo llaman la carpeta y la CLI (`src-tauri/crates/cam-import/src/folder.rs:881`) | ausente | imprescindible | C-IMP-02 |
| G-UI-01 | Open G-Code | `File > Open` | No hay lector de un programa: `src-tauri/crates/cam-post/src/parser.rs:1` lee el dialecto del post-procesador, no un G-code ajeno | ausente | deseable | C-JOB-31 lo difiere a intercambio de archivos y `05` no lo cuenta: por eso esta fila crea brecha |
| → G-EXP-12 | Open Config | `File > Open` | Las preferencias son dos claves versionadas sin importador: `src-tauri/src/lib.rs:101`, `src-tauri/src/lib.rs:1108` | ausente | deseable | C-EXP-29, C-EXP-30 |
| — | Recent projects | `File` | `list_recents` con tope: `src-tauri/src/lib.rs:2317`, `src/lib/components/organisms/BoardEmptyState.svelte:117` | paridad | imprescindible | |
| — | Recent files | `File` | Sólo se abren proyectos: `src/routes/workbench/+page.svelte:72` | fuera-de-alcance | descartar | C-DOC-11 decide que la entrada es la carpeta de fabricación |
| — | Save Project | `File > Save` | `Save` → `save_document`: `src/routes/workbench/+page.svelte:132`, `src-tauri/src/lib.rs:2316` | paridad | imprescindible | Escritura atómica: C-DOC-17 |
| — | Save Project As | `File > Save` | `Save as` → `save_document` con ruta nueva: `src/routes/workbench/+page.svelte:154` | paridad | imprescindible | |
| — | New Script | `File > Scripting` | El script es un archivo que ejecuta `cam-cli script` (`src-tauri/crates/cam-cli/src/script.rs:121`) | sustituido | descartar | C-EXP-21 |
| — | Open Script | `File > Scripting` | Ídem: la ruta la da el usuario, no la app | sustituido | descartar | C-EXP-21 |
| — | Open Example | `File > Scripting` | No hay ejemplos y el lenguaje no es Tcl: `src-tauri/crates/cam-cli/src/script.rs:1` | sustituido | descartar | C-EXP-24 |
| → G-EXP-06 | Run Script | `File > Scripting`, barra `Shell` | `cam-cli script` sí (`src-tauri/crates/cam-cli/src/lib.rs:57`); la ventana del producto no tiene comando (`src-tauri/src/lib.rs:2311`) | parcial | deseable | C-EXP-22 |
| → G-IMP-02 | Import > SVG as Geometry | `File > Import` | Sólo por carpeta, con rol y lado explícitos: `src-tauri/crates/cam-import/src/lib.rs:51`, `src-tauri/crates/cam-import/src/lib.rs:297` | parcial | deseable | C-IMP-25 |
| — | Import > SVG as Gerber | `File > Import` | No hay objeto Gerber: `src-tauri/crates/cam-model/src/lib.rs:369` | ausente | descartar | §6 |
| → G-IMP-02 | Import > DXF as Geometry | `File > Import` | Sólo por carpeta: `src-tauri/crates/cam-import/src/lib.rs:297` | parcial | deseable | C-IMP-25 |
| — | Import > DXF as Gerber | `File > Import` | Ídem | ausente | descartar | §6 |
| — | Import > HPGL2 as Geometry | `File > Import` | Las extensiones soportadas son dxf y svg: `src-tauri/crates/cam-import/src/lib.rs:51` | ausente | descartar | Un formato de plotter de pluma, no de fabricación |
| → G-EXP-02 | Export > Export SVG | `File > Export` | `cam-export/src/svg.rs` por CLI: `src-tauri/crates/cam-cli/src/lib.rs:57` | sustituido | deseable | C-EXP-11 |
| → G-EXP-02 | Export > Export DXF | `File > Export` | `src-tauri/crates/cam-export/src/dxf.rs:59` por CLI | sustituido | deseable | C-EXP-09 |
| → G-EXP-03 | Export > Export PNG | `File > Export` | No hay escritor de vista: `src-tauri/crates/cam-export/src/lib.rs:113` escribe geometría | ausente | deseable | C-EXP-12 |
| → G-EXP-02 | Export > Export Excellon | `File > Export` | `src-tauri/crates/cam-export/src/excellon.rs:37` por CLI | sustituido | imprescindible | C-EXP-07; el taladro es entregable |
| → G-EXP-02 | Export > Export Gerber | `File > Export` | `src-tauri/crates/cam-export/src/gerber.rs:12` por CLI, sin aperturas ni flashes | sustituido | deseable | C-EXP-05, G-EXP-14 |
| → G-EXP-12 | Backup > Import Preferences from file | `File > Backup` | No existe importador: `src-tauri/src/lib.rs:1108` sólo escribe su archivo | ausente | deseable | C-EXP-30 |
| → G-EXP-12 | Backup > Export Preferences to file | `File > Backup` | Ídem | ausente | deseable | C-EXP-30 |
| — | Backup > Save Preferences | `File > Backup` | Escribir es aplicar: `src-tauri/src/lib.rs:1108` | sustituido | descartar | No hay nada que guardar aparte |
| → G-EXP-04 | Print (PDF) | `File` | Ningún escritor de PDF: `src-tauri/Cargo.toml` no enlaza uno y `cam-export` no lo tiene (`src-tauri/crates/cam-export/src/lib.rs:113`) | ausente | deseable | C-EXP-13 |
| — | Exit | `File` | Cerrar la ventana es del host: `src-tauri/src/lib.rs:2266` | parcial | imprescindible | Sin gancho de salida: C-DOC-23 |
| — | Save (Export Code) del CNCJob | panel del objeto | `Export G-code` de la ribbon escribe el programa: `src/routes/workbench/+page.svelte:237` | paridad | imprescindible | C-EXP-16 |

### 5.2 `Edit`

| ID | Comando FlatCAM | Dónde vive | Camcraft (evidencia) | Estado | Propuesta | Nota |
|---|---|---|---|---|---|---|
| — | Edit Object | `Edit`, barra `Edit` | Se edita en el sitio, sin modal: el inspector escribe cada campo por su comando (`src/lib/components/workbench/workbench.svelte.ts:751`) | sustituido | descartar | El editor modal es el modelo de shell de FlatCAM |
| — | Exit Editor | `Edit`, barra `Edit` | No hay editor del que salir | fuera-de-alcance | descartar | §6 |
| — | Convert Single to MultiGeo | `Edit > Conversion` | No hay subtipo simple/múltiple: la entidad vive en la capa y la herramienta la ata el toolpath (`src-tauri/crates/cam-model/src/lib.rs:643`) | sustituido | descartar | C-GEO-02 |
| — | Convert Multi to SingleGeo | `Edit > Conversion` | Ídem | sustituido | descartar | C-GEO-02 |
| — | Convert Any to Geo | `Edit > Conversion` | Todo lo importado ya es geometría: `src-tauri/crates/cam-import/src/lib.rs:152` | sustituido | descartar | C-IMP-25 |
| — | Convert Any to Gerber | `Edit > Conversion` | No hay objeto Gerber | ausente | descartar | §6 |
| — | Convert Any to Excellon | `Edit > Conversion` | El agujero es un tipo de entidad, no una conversión: `src-tauri/crates/cam-excellon/src/lib.rs:93` | ausente | descartar | §6 |
| — | Join Geo/Gerber/Exc -> Geo | `Edit > Join Objects` | Unir contornos existe (`src-tauri/crates/cam-app/src/command.rs:358`), fundir objetos no: `src-tauri/crates/cam-app/src/command.rs:257` es intra-capa | fuera-de-alcance | descartar | S6: fundir objetos es unir geometría de autor (`G-GEO-12` retirado) |
| — | Join Excellon(s) -> Excellon | `Edit > Join Objects` | Automático al importar: dos `.drl` del mismo rol y lado dan una capa (`src-tauri/crates/cam-import/src/folder.rs:746`) | sustituido | descartar | C-IMP-42 |
| — | Join Gerber(s) -> Gerber | `Edit > Join Objects` | No hay objeto Gerber que unir | sustituido | descartar | C-IMP-42 |
| — | Copy | `Edit`, barra `Edit`, menú contextual | Sólo matriz: `ArrayCopy` (`src-tauri/crates/cam-app/src/command.rs:304`); no hay copia simple en el host | fuera-de-alcance | descartar | S6: duplicar geometría es autoría (`G-UI-02` retirado); `ArrayCopy` sigue en el motor |
| G-UI-03 | Delete | `Edit`, barra `Edit`, menú contextual | `geometry_delete` y `toolpath_delete` existen (`src-tauri/src/lib.rs:2330`); el toolpath sí se borra (`src/lib/components/workbench/workbench.svelte.ts:769`), la geometría y la capa no: cero invocaciones de `geometry_delete` en `src/` | parcial | imprescindible | C-GEO-41: la SPA no invoca ningún `geometry_*` |
| — | Num Move | `Edit`, menú contextual | `Transform::Translate` (`src-tauri/crates/cam-app/src/command.rs:29`); el host no lo publica | fuera-de-alcance | descartar | S6: desplazar la geometría es autoría (`G-UI-04` retirado) |
| — | Set Origin | `Edit`, barra `Edit` | La ribbon lo declara no cableado: `src/lib/components/organisms/RibbonToolbar.svelte:314`; el modelo sólo tiene la esquina de origen de la máquina (`src-tauri/crates/cam-model/src/lib.rs:125`) | fuera-de-alcance | descartar | S6: el origen de trabajo sale siempre del tablero y no se fija en la app (`G-UI-05` retirado) |
| — | Move to Origin | `Edit` | Depende de que exista un origen de trabajo | fuera-de-alcance | descartar | S6: con el origen del tablero, mover al origen no es un comando de la app (`G-UI-06` retirado) |
| — | Custom Origin | `Edit` | Un segundo origen de referencia | fuera-de-alcance | descartar | S6: el origen sale del tablero; ningún origen se escribe en la app |
| G-UI-07 | Jump to Location | `Edit`, barra `Edit` | No hay centrado por coordenada: `src/lib/components/organisms/boardView.ts:80` sólo encuadra límites | ausente | deseable | |
| — | Locate in Object | `Edit`, barra `Edit` | Ídem, sobre un punto predefinido del objeto | ausente | descartar | §6: sin picking ni puntos de referencia por objeto |
| G-UI-08 | Select All | `Edit`, `Objects` | La SPA sólo selecciona con clic en una fila del browser (`src/lib/components/organisms/CamObjectBrowser.svelte:398`) | parcial | deseable | Cubre también Deselect All |
| G-UI-08 | Deselect All | `Objects` | Ídem: limpiar la selección no existe en la SPA | parcial | deseable | Misma brecha que Select All |
| — | Preferences | `Edit` | `Settings` → diálogo → `update_settings`: `src/lib/components/organisms/RibbonToolbar.svelte:345`, `src/lib/components/organisms/SettingsDialog.svelte:430` | paridad | imprescindible | C-EXP-29 |

### 5.3 `Options`

| ID | Comando FlatCAM | Dónde vive | Camcraft (evidencia) | Estado | Propuesta | Nota |
|---|---|---|---|---|---|---|
| — | Rotate Selection | `Options` | `Transform::Rotate` (`src-tauri/crates/cam-app/src/command.rs:34`) sin superficie en el host | fuera-de-alcance | descartar | S6: rotar la geometría es autoría (`G-UI-09` retirado); `Transform::Rotate` sigue en el motor |
| — | Skew on X axis | `Options` | `Transform` no tiene inclinación: `src-tauri/crates/cam-app/src/command.rs:27` | fuera-de-alcance | descartar | S6: inclinar es transformar geometría de autor (`G-GEO-11` retirado) |
| — | Skew on Y axis | `Options` | Ídem | fuera-de-alcance | descartar | S6: inclinar es transformar geometría de autor (`G-GEO-11` retirado) |
| — | Flip on X / Y axis | `Options` | `Transform::Mirror` (`src-tauri/crates/cam-app/src/command.rs:56`) sin superficie en el host | fuera-de-alcance | descartar | S6: espejar la geometría es autoría (`G-UI-10` retirado); `Transform::Mirror` sigue en el motor |
| — | View source | `Options`, menú contextual | El documento guarda nombre, formato, fecha y hash del origen, no el texto: `src-tauri/crates/cam-model/src/lib.rs:277` | ausente | descartar | §6 |
| — | Tools Database | `Options` | `Tool library` → panel → `tools.sqlite`: `src/lib/components/organisms/RibbonToolbar.svelte:339`, `src-tauri/crates/cam-store/src/tools.rs:378` | paridad | imprescindible | C-GEO-29 |
| → G-DOC-11 | Experimental > 3D Area | `Options > Experimental` | La ventana 3D («3D Area» de la pestaña View) pinta la superficie simulada que responde `cam_simulation` (`src/lib/components/organisms/SimulationWindow.svelte:54`); el host enlaza `cam-sim` y `cam-view` (`src-tauri/Cargo.toml:47-48`) | parcial | deseable | C-DOC-34: la cámara es fija, sin órbita |

### 5.4 `View`

| ID | Comando FlatCAM | Dónde vive | Camcraft (evidencia) | Estado | Propuesta | Nota |
|---|---|---|---|---|---|---|
| G-UI-11 | Enable all | `View` | Visibilidad por capa sí: `src/lib/components/workbench/workbench.svelte.ts:560`; «todas a la vez» no | parcial | deseable | Cubre también Disable all |
| G-UI-11 | Disable all | `View`, barra `View` | Ídem | parcial | deseable | Misma brecha |
| — | Enable non-selected | `View` | No hay filtro por selección en el dibujo | ausente | descartar | §6: FlatCAM dibuja objetos, nosotros capas |
| — | Disable non-selected | `View` | Ídem | ausente | descartar | §6 |
| G-UI-12 | Zoom Fit | `View`, barra `View` | `fitToBounds` existe (`src/lib/components/organisms/boardView.ts:80`) y sólo se usa al cargar y al redimensionar; el lienzo no tiene más gesto que paneo y zoom (`src/lib/components/organisms/BoardCanvas.svelte:391`) | parcial | imprescindible | Encuadrar es el primer gesto de un visor |
| G-UI-13 | Zoom In / Zoom Out | `View`, barra `View` | La rueda acerca y aleja (`src/lib/components/organisms/BoardCanvas.svelte:391`); no hay comando con paso fijo | parcial | imprescindible | Una brecha cubre las dos direcciones |
| — | Redraw All | `View`, barra `View` | El lienzo es reactivo: `src/lib/components/organisms/BoardCanvas.svelte:273` relee al cambiar el documento | sustituido | descartar | No hay nada que redibujar a mano |
| → G-JOB-17 | Toggle Code Editor | `View` | `cam_program` devuelve el texto y la SPA no lo muestra: `src-tauri/src/lib.rs:2351` sin invocador en `src/` | ausente | deseable | C-JOB-23 |
| G-UI-14 | Toggle FullScreen | `View` | No hay comando de pantalla completa: `src-tauri/tauri.conf.json` fija la ventana y ningún componente la alterna | ausente | imprescindible |  |
| G-UI-15 | Toggle Plot Area | `View` | La ribbon se pliega (`src/lib/components/organisms/RibbonToolbar.svelte:355`) y el inspector se cierra; el lienzo no se maximiza | parcial | imprescindible | Cubre también Toggle Project/Properties/Tool |
| G-UI-15 | Toggle Project/Properties/Tool | `View`, menú contextual | Ídem: los paneles son fijos (`src/lib/components/organisms/CamObjectBrowser.svelte:337`) | ausente | imprescindible | Misma brecha |
| → G-DOC-08 | Toggle Grid Snap | `View`, barra `Grid` | No hay ajuste en el host: la rejilla se dibuja con el paso que da el zoom (`src/lib/components/organisms/BoardCanvas.svelte:142`) | ausente | deseable | C-DOC-30; el ajuste sí existe en `cam-view` (`src-tauri/crates/cam-view/src/pick.rs:150`) |
| → G-DOC-08 | Toggle Grid Lines | `View` | La rejilla siempre se dibuja: `src/lib/components/organisms/BoardCanvas.svelte:142` | ausente | deseable | C-DOC-30 |
| → G-DOC-08 | Toggle Axis | `View`, barra `Status` | Los ejes se dibujan siempre, distintos de la rejilla: `src/lib/components/organisms/BoardCanvas.svelte:172` | ausente | deseable | C-DOC-30 |
| → G-DOC-08 | Toggle Workspace | `View`, barra `Status` | No hay página de trabajo en el lienzo: `src/lib/components/organisms/boardView.ts:80` encuadra los límites del tablero y nada más | ausente | deseable | C-DOC-30 |
| G-UI-16 | Toggle HUD | `View`, barra `Status` | El HUD está siempre visible: `src/lib/components/organisms/ViewportHud.svelte:50` | ausente | imprescindible | No está en G-DOC-08, que es de rejilla/unidades/página |
| → G-DOC-12 | Error Log | `View` | Hay log del plugin y no hay visor: `src-tauri/src/lib.rs:2293` | ausente | deseable | C-DOC-12 |

### 5.5 `Objects`

Este menú no aporta comandos propios: sus dos entradas son las filas `Select All` y `Deselect All` de §5.2,
que ya nombran este menú en su columna `Dónde vive`. Repetirlas aquí contaría la misma brecha dos veces.


### 5.6 `Plugins`

| ID | Comando FlatCAM | Dónde vive | Camcraft (evidencia) | Estado | Propuesta | Nota |
|---|---|---|---|---|---|---|
| — | Command Line | `Plugins`, barra `Shell` | `cam-cli` sin ventana (`src-tauri/crates/cam-cli/src/main.rs:8`) | sustituido | descartar | D1: la consola Tcl no se replica |

### 5.7 `Help`

| ID | Comando FlatCAM | Dónde vive | Camcraft (evidencia) | Estado | Propuesta | Nota |
|---|---|---|---|---|---|---|
| — | Obsolete Online Help | `Help` | No hay ayuda en línea; la del producto es `docs/` | fuera-de-alcance | descartar | Su propia etiqueta la declara obsoleta |
| — | Bookmarks Manager | `Help > Bookmarks` | Sin navegador embebido | fuera-de-alcance | descartar | §6 |
| G-UI-17 | Report a bug | `Help` | `Report a bug` de la ribbon → diálogo → `bug_report_info`: `src/lib/components/organisms/RibbonToolbar.svelte:747`, `src/lib/components/organisms/BugReportDialog.svelte:46`, `src-tauri/src/lib.rs:2011` | parcial | imprescindible | El diálogo compone el texto con versión, sistema y ruta del log, y abre la carpeta del log sólo cuando existe; no abre un gestor de incidencias |
| — | Excellon Specification | `Help` | Sin enlaces externos en la interfaz | fuera-de-alcance | descartar | §6 |
| — | Gerber Specification | `Help` | Ídem | fuera-de-alcance | descartar | §6 |
| — | Shortcuts List | `Help` | No hay atajos que listar: `src/lib/components/organisms/SettingsDialog.svelte:416` es el único `keydown` del árbol | ausente | descartar | §6: la lista saldría vacía |
| — | YouTube Channel | `Help` | Sin enlaces externos | fuera-de-alcance | descartar | §6 |
| — | Donate | `Help` | Sin enlaces externos | fuera-de-alcance | descartar | §6 |
| — | How To | `Help` | La documentación es el repositorio | sustituido | descartar | `docs/` |
| G-UI-18 | About | `Help` | `About` de la ribbon → diálogo → `app_info`: `src/lib/components/organisms/RibbonToolbar.svelte:744`, `src/lib/components/organisms/AboutDialog.svelte:26`, `src-tauri/src/lib.rs:2006` | paridad | imprescindible | Versión del manifiesto de Tauri y esquema del documento, los dos del backend |

### 5.8 Las barras de herramienta: los comandos que no están en un menú

| ID | Comando FlatCAM | Dónde vive | Camcraft (evidencia) | Estado | Propuesta | Nota |
|---|---|---|---|---|---|---|
| G-UI-19 | Distance | barra `Edit` | No hay herramienta de medida en el árbol | ausente | deseable | El HUD da coordenadas y no distancias |
| → G-DOC-08 | Snap to corner | barra `Grid` | El ajuste por clases existe en `cam-view` (`src-tauri/crates/cam-view/src/pick.rs:150`) y el host no lo enciende | ausente | deseable | El ajuste por clases existe en `cam-view` (`src-tauri/crates/cam-view/src/pick.rs:150`) y el host no lo enciende; el gap es el de la rejilla (C-GEO-27) |
| → G-DOC-08 | Snap to grid | barra `Grid` | Ver §5.4 | ausente | deseable | Misma brecha que Toggle Grid Snap |
| — | Drilling | barra `Plugin` | `cam-cli drill` (`src-tauri/crates/cam-cli/src/lib.rs:57`); en la ventana, la generación está deshabilitada: `src/lib/components/organisms/RibbonToolbar.svelte:322` | sustituido | imprescindible | C-JOB-16 y C-JOB-29: la operación existe en la CLI y no en la ribbon |
| — | Milling | barra `Plugin` | `cam-cli cutout` (`src-tauri/crates/cam-cli/src/commands/cutout.rs:1`) y el generador del documento (`src-tauri/crates/cam-app/src/generate.rs:309`) | sustituido | imprescindible | El job del contorno: C-JOB-08 |
| — | Levelling | barra `Plugin` | No existe sondeo de altura; el campo de alturas de la simulación no tiene superficie en la ventana | ausente | descartar | §6: FlatCAM también lo entrega deshabilitado, y el sondeo es de la máquina |
| — | Isolation | barra `Plugin` | `cam-cli isolate` (`src-tauri/crates/cam-cli/src/commands/isolate.rs:219`) y la ley de pasadas (`src-tauri/crates/cam-ops/src/isolation.rs:582`) | sustituido | imprescindible | C-JOB-01…04 |
| — | Follow | barra `Plugin` | `crates/cam-ops` calcula el contorno (`src-tauri/crates/cam-ops/src/follow.rs:50`) y `cam-cli cutout` lo emite | sustituido | imprescindible | C-JOB-08 |
| — | NCC | barra `Plugin` | `cam-cli ncc` (`src-tauri/crates/cam-cli/src/commands/ncc.rs:1`), `src-tauri/crates/cam-ops/src/ncc.rs:115` | sustituido | deseable | C-JOB-06, C-JOB-07 |
| — | Paint | barra `Plugin` | `Operation::Paint` existe y la guarda la rechaza: `src-tauri/crates/cam-app/src/authoring.rs:493` | sustituido | deseable | C-GEO-14 |
| — | Cutout | barra `Plugin` | `cam-cli cutout` con pestañas (`src-tauri/crates/cam-cli/src/commands/cutout.rs:1`) | sustituido | imprescindible | C-JOB-08 |
| → G-JOB-14 | Panel | barra `Plugin` | El parámetro de panelizado existe y el generador lo rechaza: `src-tauri/crates/cam-app/src/generate.rs:427` | ausente | deseable | C-JOB-27 |
| — | Film | barra `Plugin` | No hay concepto de película ni de negativo | fuera-de-alcance | descartar | §6: es un artefacto de insoladora, no de fresado |
| — | Align | barra `Plugin` | `AlignEntities` existe (`src-tauri/crates/cam-app/src/command.rs:324`); el host no lo publica | fuera-de-alcance | descartar | S6: alinear la geometría es autoría (`G-UI-20` retirado); `AlignEntities` sigue en el motor |
| — | 2-Sided | barra `Plugin` | El modelo tiene lado por capa (`src-tauri/crates/cam-model/src/lib.rs:177`) y no hay asistente de alineado entre caras | fuera-de-alcance | descartar | S6: la alineación de dos caras es procedimiento de taller, no de la app (`G-UI-21` retirado) |
| — | Thieving | barra `Plugin` | No existe | ausente | descartar | §6: parches de cobre para baños; nicho de fabricación química |
| — | Markers | barra `Plugin` | No existe | ausente | descartar | §6 |
| — | Punch | barra `Plugin` | No existe | ausente | descartar | §6: punzonar un Gerber es un artefacto de FlatCAM |
| G-UI-22 | Calculators | barra `Plugin` | `Calculators` de la ribbon → diálogo → `vbit_isolation_depth`: `src/lib/components/organisms/RibbonToolbar.svelte:739`, `src/lib/components/organisms/CalculatorsDialog.svelte:50`, `src-tauri/src/lib.rs:3617` | parcial | imprescindible | Cubre la profundidad de la punta en V con la misma ley de `cam-cli isolate` (`vbit_isolation_depth_mm`); no hay conversión de unidades ni de avances |

### 5.9 Los tres menús de editor

Estos tres menús son el **editor modal** de FlatCAM, y con S6 toda su autoría queda fuera del producto:
dibujar, editar, transformar, unir, restar, buffer, texto, explotar, teclear taladros o ranuras. Por eso
sus filas pasan a `fuera-de-alcance` con `descartar` y **no** llevan gap propio: el trabajo que
declaraban ya está retirado en `03-geometria-y-autoria.md` (§6 de ese documento) y en §7 de aquí.
Dos excepciones se quedan vivas porque no son autoría: **Select** —el picking del lienzo, que es
G-DOC-05— y **Toggle Corner Snap**, que es el ajuste de G-GEO-13. La columna `Camcraft` no se tocó:
sigue diciendo qué hay en el motor, que es lo que un roadmap necesita saber si S6 se revierte.

| ID | Comando FlatCAM | Dónde vive | Camcraft (evidencia) | Estado | Propuesta | Nota |
|---|---|---|---|---|---|---|
| → G-DOC-05 | Select | Geo editor | La SPA no tiene picking en el lienzo: `src/lib/components/organisms/BoardCanvas.svelte:391`; `cam-view` sí lo tiene (`src-tauri/crates/cam-view/src/pick.rs:25`), sin consumidor | ausente | deseable | C-DOC-26 |
| — | Circle | Geo editor | `primitive::circle` (`src-tauri/crates/cam-geom/src/primitive.rs:86`) | fuera-de-alcance | descartar | S6: dibujar es autoría; la primitiva sigue en `cam-geom` (gap retirado) |
| — | Arc | Geo editor | `arc_through` (`src-tauri/crates/cam-geom/src/primitive.rs:219`) | fuera-de-alcance | descartar | S6: dibujar es autoría; `arc_through` sigue en `cam-geom` (gap retirado) |
| — | Rectangle | Geo editor | `src-tauri/crates/cam-geom/src/primitive.rs:61` | fuera-de-alcance | descartar | S6: dibujar es autoría; la primitiva sigue en `cam-geom` (gap retirado) |
| — | Path (line/polyline) | Geo editor | `src-tauri/crates/cam-geom/src/primitive.rs:42` | fuera-de-alcance | descartar | S6: dibujar es autoría; la primitiva sigue en `cam-geom` (gap retirado) |
| — | Polygon | Geo editor | `src-tauri/crates/cam-geom/src/primitive.rs:141` | fuera-de-alcance | descartar | S6: dibujar es autoría; la primitiva sigue en `cam-geom` (gap retirado) |
| — | Text | Geo editor | No hay función de texto entre las primitivas: la última es `ellipse` (`src-tauri/crates/cam-geom/src/primitive.rs:276`) | fuera-de-alcance | descartar | S6: insertar texto es crear geometría; el texto entra del CAD como contorno por SVG |
| — | Simplification | Geo editor | La política existe y ningún kernel la consume: `src-tauri/crates/cam-geom/src/tolerance.rs:22` | fuera-de-alcance | descartar | S6: simplificar edita geometría de autor (gap retirado) |
| — | Buffer | Geo editor | `offset_contour` (`src-tauri/crates/cam-geom/src/offset.rs:78`) | fuera-de-alcance | descartar | S6: el buffer edita geometría de autor (gap retirado) |
| — | Paint | Geo editor | `Operation::Paint` en la guarda: `src-tauri/crates/cam-app/src/authoring.rs:493` | fuera-de-alcance | descartar | S6: el relleno de autoría sale; la operación de `paint` sigue en `04` (C-JOB-32) |
| — | Eraser | Geo editor | No existe la herramienta en el árbol | fuera-de-alcance | descartar | S6: el eraser edita geometría de autor (gap retirado) |
| — | Union | Geo editor | `combine` (`src-tauri/crates/cam-geom/src/boolean.rs:3045`) y `CombineEntities` (`src-tauri/crates/cam-app/src/command.rs:257`) sin superficie | fuera-de-alcance | descartar | S6: los booleanos editan geometría de autor (gap retirado) |
| — | Explode | Geo editor | No existe: `src-tauri/crates/cam-app/src/command.rs:257` | fuera-de-alcance | descartar | S6: explotar es cirugía de geometría de autor (gap retirado) |
| — | Intersection | Geo editor | `BooleanOp::Intersection` existe (`src-tauri/crates/cam-geom/src/boolean.rs:1714`) y ninguna variante de `Command` la usa (`src-tauri/crates/cam-app/src/command.rs:114`) | fuera-de-alcance | descartar | S6: los booleanos editan geometría de autor (gap retirado) |
| — | Subtraction | Geo editor | `SubtractEntities` (`src-tauri/crates/cam-app/src/command.rs:270`) sin superficie | fuera-de-alcance | descartar | S6: los booleanos editan geometría de autor (gap retirado) |
| — | Alt Subtraction | Geo editor | No hay variante que conserve el minuendo | fuera-de-alcance | descartar | S6: los booleanos editan geometría de autor (gap retirado) |
| — | Cut Path | Geo editor | `Trim` no tiene superficie en el host | fuera-de-alcance | descartar | S6: recortar es editar geometría de autor (gap retirado) |
| — | Copy | Geo editor | Ver §5.2 | fuera-de-alcance | descartar | S6: duplicar geometría es autoría (`G-UI-02` retirado) |
| — | Delete | Geo editor | Ver §5.2 | fuera-de-alcance | descartar | S6: el editor modal no existe; borrar objetos desde la ventana es `G-UI-03`, que sigue en §5.2 |
| — | Transform | Geo editor | Ver §5.3 | fuera-de-alcance | descartar | S6: transformar geometría es autoría (`G-UI-09` retirado) |
| — | Move | Geo editor | Ver §5.2 | fuera-de-alcance | descartar | S6: desplazar geometría es autoría (`G-UI-04` retirado) |
| → G-GEO-13 | Toggle Corner Snap | Geo editor | `SnapKind` en `cam-view` (`src-tauri/crates/cam-view/src/pick.rs:150`), sin interruptor en el host | ausente | deseable | C-GEO-27 |
| → G-DOC-05 | Select (Excellon) | Exc editor | Ídem: sin picking no hay selección de un taladro importado | ausente | deseable | C-DOC-26 |
| — | Drill | Exc editor | `src-tauri/crates/cam-excellon/src/lib.rs:93` modela el agujero; no hay comando que lo cree | fuera-de-alcance | descartar | S6: teclear un taladro es autoría; el agujero entra del CAD. El job sigue en `04` (C-JOB-29) |
| — | Drill Array | Exc editor | Ídem, en matriz | fuera-de-alcance | descartar | S6: teclear una matriz de taladros es autoría; entra del CAD |
| — | Slot | Exc editor | Modelado (`src-tauri/crates/cam-excellon/src/lib.rs:338`); el generador rechaza la entidad slot (`src-tauri/crates/cam-app/src/generate.rs:547`) | fuera-de-alcance | descartar | S6: teclear una ranura es autoría; entra del CAD. Mecanizarla sigue siendo `G-JOB-13` (C-JOB-29) |
| — | Slot Array | Exc editor | Ídem | fuera-de-alcance | descartar | S6: teclear una matriz de ranuras es autoría; entra del CAD |
| — | Resize Drill | Exc editor | No existe: el diámetro es de la herramienta de la biblioteca (`src-tauri/crates/cam-excellon/src/lib.rs:489`) | fuera-de-alcance | descartar | S6: cambiar el diámetro en la app edita el dato de origen; el diámetro es de la herramienta |
| — | Copy (Exc) | Exc editor | Ver §5.2 | fuera-de-alcance | descartar | S6: duplicar geometría es autoría (`G-UI-02` retirado) |
| — | Delete (Exc) | Exc editor | Ver §5.2 | fuera-de-alcance | descartar | S6: el editor modal no existe; borrar objetos desde la ventana es `G-UI-03`, que sigue en §5.2 |
| — | Move (Exc) | Exc editor | Ver §5.2 | fuera-de-alcance | descartar | S6: desplazar geometría es autoría (`G-UI-04` retirado) |
| — | Select (Gerber) | Grb editor | No hay editor de Gerber | ausente | descartar | §6 |
| — | Pad | Grb editor | No hay modelo de aperturas: `src-tauri/crates/cam-model/src/lib.rs:395` es contorno, agujero y ranura | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; el objeto Gerber no existe en el modelo |
| — | Pad Array | Grb editor | Ídem | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; el objeto Gerber no existe en el modelo |
| — | Track | Grb editor | Ídem | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; el objeto Gerber no existe en el modelo |
| — | Region | Grb editor | Ídem | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; el objeto Gerber no existe en el modelo |
| — | Poligonize | Grb editor | Ídem | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; el objeto Gerber no existe en el modelo |
| — | SemiDisc / Disc | Grb editor | Ídem | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; el objeto Gerber no existe en el modelo |
| — | Buffer (Grb) | Grb editor | Ver `Buffer` de Geo: el motor existe, el editor no | fuera-de-alcance | descartar | S6: el buffer edita geometría de autor, y el editor de Gerber tampoco entra |
| — | Simplification (Grb) | Grb editor | Ver `03` | fuera-de-alcance | descartar | S6: simplificar edita geometría de autor, y el editor de Gerber tampoco entra |
| — | Scale | Grb editor | `Transform::Scale` (`src-tauri/crates/cam-app/src/command.rs:45`) sin superficie | fuera-de-alcance | descartar | S6: transformar geometría es autoría (`G-UI-09` retirado) |
| — | Mark Area | Grb editor | No existe | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; el objeto Gerber no existe en el modelo |
| — | Import (Grb) | Grb editor | Sin editor de Gerber | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; importar geometría es de `02` |
| — | Eraser (Grb) | Grb editor | Ver `03` | fuera-de-alcance | descartar | S6: el eraser edita geometría de autor, y el editor de Gerber tampoco entra |
| — | Copy / Delete / Transform / Move (Grb) | Grb editor | Ver §5.2 y §5.3 | fuera-de-alcance | descartar | S6: el editor de Gerber es autoría; la capacidad de fondo sigue en el motor |

## 6. Lo que no deberíamos copiar

**Renunciado por la decisión de producto (S6).** El banco de trabajo es un **visor**: la geometría entra
del CAD, el origen de trabajo sale siempre del tablero y la doble cara se alinea en el taller. Estas
filas quedan `fuera-de-alcance` con `Propuesta: descartar`, y sus gaps `retirado (S6)` en §7:

- **Toda la autoría geométrica de la app**: dibujar (`Circle`, `Arc`, `Rectangle`, `Path`, `Polygon`,
  `Text`), editar (`Simplification`, `Buffer`, `Eraser`, `Cut Path`, `Explode`), transformar (`Num Move`,
  `Rotate`, `Skew`, `Flip`, `Align`, `Transform`, `Move`, `Scale`) y los booleanos (`Union`,
  `Subtraction`, `Alt Subtraction`, `Intersection`). La evidencia de que el motor sabe hacerlo sigue en
  la columna `Camcraft` de §5; lo que se decidió es no exponerla.
- **Crear geometría dentro de la app**: `New > Geometry`, `New > Gerber`, `New > Excellon`, `Copy` y las
  matrices. Una capa nace de la importación, con su rol.
- **Teclear taladros y ranuras** (`Drill`, `Drill Array`, `Slot`, `Slot Array`, `Resize Drill`) y todo el
  editor de Gerber (`Pad`, `Track`, `Region`, `Poligonize`, `Mark Area`, `Import`): vienen del CAD.
  Mecanizar la ranura que llega sigue siendo `G-JOB-13` (C-JOB-29), y el job de taladrado C-JOB-16.
- **El origen de trabajo**: `Set Origin`, `Move to Origin` y `Custom Origin`. El origen sale del tablero.
- **2-Sided**: la alineación de dos caras es procedimiento de taller, no un asistente de la app.

Lo que **no** sale con esta decisión, y conviene decirlo porque es la mitad de lo que un visor hace:
abrir, reciente, guardar, borrar un objeto cargado (`G-UI-03`), reordenar, visibilidad y selección de
capa; la biblioteca de herramientas y su ficha; y toda la generación de operaciones, que es de `04`.
Borrar algo que abriste no es autoría.

**Rechazado por modelo ajeno (D1).** Sólo tiene sentido dentro de la shell de FlatCAM o de su objeto
Gerber:

- **Recent files** y **Exit Editor**: son el modelo de ventana de FlatCAM (C-DOC-11, D1).
- **Command Line** y **Open Example**: la consola Tcl no se replica (D1); la cubre `cam-cli`.
- **Obsolete Online Help**, **Bookmarks Manager**, **Excellon/Gerber Specification**, **YouTube**,
  **Donate**: enlaces de un proyecto de escritorio de 2010, no comandos de CAM.

**Descartado por el redactor (el humano puede revertirlo).** Ninguna de estas filas es autoría ni
decisión de S6; siguen siendo una propuesta:

- **Objetos de tipo Gerber/Excellon/Document** (`New > Gerber`, `New > Excellon`, `New > Document`,
  `Import > SVG as Gerber`, `Import > DXF as Gerber`): nuestro documento tiene capas con rol y
  entidades, y no hay objeto de notas; un «objeto Gerber» con tabla de aperturas es el modelo de FlatCAM
  (C-IMP-27). Lo que entra del CAD entra como capa con su rol, que es `02`.
- **Conversiones entre tipos de objeto** (`Any to Geo/Gerber/Excellon`, `Single↔MultiGeo`): no hay tipos
  entre los que convertir.
- **View source**: no conservamos el texto del archivo de origen — el documento guarda nombre, formato,
  fecha y hash (`src-tauri/crates/cam-model/src/lib.rs:277`), y la procedencia basta para auditar.
- **Enable/Disable non-selected**: FlatCAM dibuja *objetos* y filtra por selección; nosotros dibujamos
  capas con visibilidad propia, y el filtro sería una segunda regla de visibilidad.
- **Locate in Object**: centra la vista en un punto predefinido del objeto, y no hay puntos de
  referencia por objeto ni picking en el lienzo (G-DOC-05).
- **Shortcuts List**: hoy no hay un solo atajo de aplicación (`src/lib/components/organisms/SettingsDialog.svelte:416`),
  así que la lista saldría vacía; el comando se propone cuando existan atajos, no antes.
- **Film, Thieving, Markers, Punch**: artefactos de insoladora, parches de cobre y punzonado de un Gerber.
  No son fresado de un tablero y ninguna fila de `01`–`06` los cuenta.
- **Levelling**: FlatCAM también lo entrega deshabilitado y el sondeo es de la máquina.

Los editores modales de objeto no son un caso aparte: el editor modal es la shell de FlatCAM y, además,
toda su autoría está renunciada por S6. Con dos excepciones que §5.9 conserva vivas porque no son
autoría: **Select** (el picking del lienzo, G-DOC-05) y **Toggle Corner Snap** (el ajuste, G-GEO-13).

## 7. Gaps priorizables

Brechas **nuevas de superficie de comando**: el motor ya tiene la capacidad y ningún comando del producto
la invoca. Un comando que falta porque falta la capacidad de fondo **no** aparece aquí: su fila de §5
apunta al gap de su dominio (`03`, `04`, `05`, `01`). De las 22 de esta tabla, **14 están vivas** y 8
quedan `retirado (S6)`: conservan su id, su sitio y el criterio, y su `Tamaño` dice que no son trabajo,
para que el roadmap no las programe y un lector futuro vea la decisión.

| ID | Qué falta | Criterio de paridad verificable | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|---|
| G-UI-01 | Abrir un G-code existente como programa | Abrir un `.gcode` de `fixtures/` produce un `MoveStream` del mismo número de movimientos y el mismo tiempo que su documento de origen; un archivo que el lector no entiende se rechaza nombrando la línea | `cam-post` (lector) | L | none |
| G-UI-02 | Copiar la selección una vez | **Retirado (S6):** duplicar geometría es autoría; el motor conserva `ArrayCopy`. Criterio original: Copiar una entidad deja dos con ids distintos y la copia cae en el mismo sitio; dos copias seguidas no colisionan de id y un deshacer las retira en un paso | — | retirado (S6) | — |
| G-UI-03 | Borrar geometría desde la ventana | Seleccionar una entidad y borrarla la quita del documento y del lienzo, es un paso de deshacer, y una entidad citada por un toolpath se rechaza nombrándolo | — | S | none |
| G-UI-04 | Mover lo seleccionado una distancia numérica | **Retirado (S6):** desplazar la geometría es autoría; el motor conserva `Transform::Translate`. Criterio original: Un desplazamiento de (10, −4) mm mueve exactamente esa distancia medida en el HUD, es un paso de deshacer, y un valor no finito se rechaza antes de tocar el documento | — | retirado (S6) | — |
| G-UI-05 | Fijar el origen de trabajo | **Retirado (S6):** el origen de trabajo sale siempre del tablero y no se fija en la app. Criterio original: Fijar el origen en (20, 15) hace que el programa emitido reste ese punto a cada coordenada y que el HUD marque (0, 0) ahí; el origen viaja en el documento y un deshacer lo restituye | — | retirado (S6) | — |
| G-UI-06 | Mover lo seleccionado al origen | **Retirado (S6):** sin un origen escribible no hay a qué mover la selección. Criterio original: Con el origen en (20, 15), la orden deja el contorno tocando el origen y el programa emitido empieza en coordenadas cercanas a cero | — | retirado (S6) | — |
| G-UI-07 | Centrar la vista en una coordenada tecleada | Teclear (30, 40) deja ese punto en el centro del lienzo con el zoom intacto y un valor no numérico se rechaza sin mover la vista | — | S | none |
| G-UI-08 | Seleccionar todo y no seleccionar nada | `Ctrl+A` selecciona todas las capas visibles y `Esc` o el botón de vaciar deja el panel sin selección; con el documento vacío ambas responden sin error | — | S | none |
| G-UI-09 | Aplicar transformaciones a la selección desde la ventana | **Retirado (S6):** transformar la geometría es autoría; el motor conserva rotar, escalar y espejar. Criterio original: Rotar 90° y espejar una selección con dos entidades produce los mismos puntos que el mismo `Transform` aplicado por el motor (ε 1e-9) y cada uno es un paso de deshacer | — | retirado (S6) | — |
| G-UI-10 | Voltear la selección sobre un eje | **Retirado (S6):** espejar la geometría es autoría; el motor conserva `Transform::Mirror`. Criterio original: Espejar sobre X duplica la coordenada Y de cada punto y deja X intacta; sobre Y, al revés; aplicarlo dos veces restituye el original bit a bit | — | retirado (S6) | — |
| G-UI-11 | Mostrar u ocultar todas las capas de una vez | Con tres capas, «mostrar todas» deja `visible: true` en las tres y el lienzo dibuja tres contornos; «ocultar todas» deja el lienzo con la rejilla y ningún contorno | — | S | none |
| G-UI-12 | Encuadrar el dibujo | Encuadrar con el tablero en 100×80 deja sus bordes dentro del lienzo con 24 px de margen y la misma escala en ambos ejes | — | S | none |
| G-UI-13 | Acercar y alejar con paso fijo | Cada pulsación multiplica la escala por 1,5 y el encuadre se mantiene; veinte pulsaciones no cruzan el límite de 0,05–500 px/mm | — | S | none |
| G-UI-14 | Alternar pantalla completa | El comando entra y sale de pantalla completa y la ribbon y el lienzo siguen ocupando el alto disponible; el estado no se escribe en el documento | — | S | none |
| G-UI-15 | Ocultar y mostrar los paneles | Ocultar el browser deja el lienzo con el ancho liberado y el botón vuelve a mostrarlo; ocultar los dos paneles no deja ninguna zona muerta sobre el dibujo | — | M | none |
| G-UI-16 | Mostrar u ocultar el HUD | Ocultar el HUD lo retira y el lienzo conserva su encuadre; mostrarlo lo devuelve con las mismas coordenadas que antes | — | S | none |
| G-UI-17 | Informar de un fallo desde la ventana | El comando abre un destino con la versión, el sistema y la ruta del log; sin log escrito el texto lo dice en vez de inventar una ruta | G-DOC-12 | S | none |
| G-UI-18 | Mostrar versión y build | El diálogo muestra la versión del manifiesto de Tauri y la del esquema del documento, y ninguna de las dos se teclea a mano | — | S | none |
| G-UI-19 | Medir una distancia | Dos clics sobre el lienzo dan la distancia en mm con la misma cifra que el HUD para las mismas coordenadas, y `Esc` cancela sin dejar trazo | C-DOC-26 (picking) | M | none |
| G-UI-20 | Alinear la selección | **Retirado (S6):** alinear la geometría es autoría; el motor conserva `AlignEntities`. Criterio original: Alinear a la izquierda dos entidades de anchos distintos deja sus `min.x` iguales y no mueve la Y; centrar usa la misma regla que el motor y cada alineado es un paso de deshacer | — | retirado (S6) | — |
| G-UI-21 | Alinear las dos caras de un tablero | **Retirado (S6):** la alineación de dos caras es procedimiento de taller, no un asistente de la app. Criterio original: Tras importar las dos caras, alinear dos taladros de referencia deja las dos capas en el mismo sistema de coordenadas y el desplazamiento aplicado se informa en mm; una cara sin el taladro de referencia se rechaza nombrándola | — | retirado (S6) | — |
| G-UI-22 | Calcular parámetros de corte | Con diámetro y ángulo incluido, la calculadora da la profundidad para un ancho de corte pedido, y el número coincide con el que `cam-cli isolate` deriva de los mismos datos | — | S | none |

## 8. Decisiones de producto, y cómo quedaron

Estas seis eran las elecciones que no eran técnicas. **Están resueltas por el humano** (L4 de
`odd/tasks/138-flatcam-parity.md`, S6), y la columna `Propuesta` de §5 ya las aplica. Se dejan aquí con
la respuesta y su efecto, porque la respuesta es lo que T7 va a planificar:

| Pregunta | Respuesta (L4) | Efecto en esta página |
|---|---|---|
| ¿Autoría en la ribbon o visor? | **Visor**: nada de autoría, la geometría viene del CAD | 56 filas a `fuera-de-alcance` con `descartar` —G-UI-02, 04, 05, 06, 09, 10, 20, 21, los tres `New`, `Join Geo`, `Custom Origin` y 41 de §5.9— y 8 gaps retirados en §7; en `03`, 19 filas y 10 gaps retirados |
| ¿El origen de trabajo se fija en la app? | **No**: sale siempre del tablero | `Set Origin`, `Move to Origin` y `Custom Origin` descartados; G-UI-05 y G-UI-06 retirados |
| ¿Los comandos de viso-confort entran en la misma ola? | **Sí, en la misma ola** que el resto de la superficie de trabajo; sin autoría pasan a ser la primera | G-UI-12…16 quedan `imprescindible`: encuadrar, zoom con paso, paneles, HUD y pantalla completa |
| ¿La doble cara se alinea en la app? | **No**: es procedimiento de taller | G-UI-21 descartado y retirado |
| ¿Entra la calculadora de V-bit y avances? | **Sí** | G-UI-22 queda `imprescindible` |
| ¿Se construyen «Informar de un fallo» y «Acerca de»? | **Sí**: el producto se distribuye fuera de este repositorio | G-UI-17 y G-UI-18 quedan `imprescindible` |

Ninguna queda abierta. Lo que sigue siendo propuesta del redactor es lo que S6 no toca —`View source`,
`Enable/Disable non-selected`, `Shortcuts List`, `Film`, `Thieving`, `Markers`, `Punch`, `Levelling`,
`Distance`, `Jump to Location`— y el humano puede revertirlo sin tocar la decisión de producto (§6).

## 9. Verificación de esta página

- Citas de Camcraft: **todas** verificadas contra el árbol con el comando de abajo —ruta de archivo
  existente y línea existente—, y leídas una por una para que digan lo que la fila afirma. Las de FlatCAM
  van en prosa a propósito (§1), porque no son rutas de este repositorio.
- Los nombres Tcl: `grep -Hn "^    aliases" tclCommands/*.py` sobre el árbol de FlatCAM, 71 archivos, todos
  los alias de §3 leídos de ahí.
- Esta pasada (S6) **no tocó ninguna cita**: no se releyó código ni cambió una línea de evidencia;
  lo que cambió es el estado, la propuesta y la razón de las filas afectadas (§5, §6, §8).
- `bash scripts/check-docs.sh` y `bash scripts/check-citations.sh` se ejecutan sobre archivos rastreados;
  esta página está sin rastrear, así que la comprobación de sus citas es la de arriba.

```sh
# Toda cita `path:line` de esta página, contra el árbol:
grep -o '`[a-zA-Z0-9_./-]*\.\(rs\|ts\|svelte\|json\|sh\):[0-9]*\(-[0-9]*\)\?`' docs/planning/flatcam-parity/08-superficie-de-comandos.md
```
