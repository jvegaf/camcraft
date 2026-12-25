# Comparativa e2e: camcraft frente a los goldens de FlatCAM

Fecha: 2026-12-25 (capturas B4 regeneradas tras `ee5909b`). Referencia:
[`fixtures/e2e/flujo_flatcam.md`](../../fixtures/e2e/flujo_flatcam.md) y las capturas de [`fixtures/e2e/goldens/`](../../fixtures/e2e/goldens/). Parte actual: capturas de
[`fixtures/e2e/camcraft/`](../../fixtures/e2e/camcraft/) generadas por
[`scripts/e2e-flows/board-flow.sh`](../../scripts/e2e-flows/board-flow.sh) mediante
[`scripts/e2e-webdriver.sh`](../../scripts/e2e-webdriver.sh) `run`, sobre la ventana Tauri real
(headless sway, 1440x900) con `CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple`. El arnés
fija `WD_CURL_MAX_TIME` en 180 s por defecto para fallar rápido ante un driver o una app colgados;
con el join y el desvío acotado de NCC (`540304d`, `ee5909b`), `board-flow.sh` eleva
`WD_CALL_MAX_TIME=600` sólo para el click de `Generate plan` como margen sobre el binario debug
(la generación es más rápida tras `ee5909b`; el llamador puede ajustar el default).

El recorrido termina con exit 0 y produce 16 PNG nuevos, todos de 1440x900 y con md5 distintos entre
sí (detalle y tabla de md5 de la corrida registrada, que coinciden con
`md5sum fixtures/e2e/camcraft/*` salvo `README.md`, en
[`fixtures/e2e/camcraft/README.md`](../../fixtures/e2e/camcraft/README.md)); con `board-loaded.png`
el directorio reúne 17 PNG. El HUD de rendimiento en vivo puede desplazar unos píxeles entre
corridas, así que no se afirma igualdad byte a byte entre corridas. Ninguna captura está inventada:
cuando un paso inicial no es posible en el producto actual se captura el estado alcanzado y se anota
la laguna, pero el bloque B4 falla cerrado (abajo). Estas capturas se regeneraron con el binario
actual y añaden siete pasos: los cuatro diálogos/consola `14_`–`17_` y los tres de B4
`18_plan_overlay.png`, `19_code_editor.png` y `20_simulation_3d.png`, además de
[`18_plan_overlay_reason.txt`](../../fixtures/e2e/camcraft/18_plan_overlay_reason.txt) con el estado
real del plan, las líneas de G-code y los movimientos 3D. **B1, B2, B3, B5 y B6 están cerradas en
código y B4 está capturada con la limpieza real de cobre superior**: el arnés aísla
`CAMCRAFT_DATA_DIR` en `$TMP_ROOT/data` y el flujo siembra esa biblioteca, solo cuando falta el id
`e2e-cutout-135`, con una sola fresa `e2e-cutout-135` (Ø0,135 mm, T1, `flat-end-mill`, feed 120,
plunge 25, spindle 1000) mediante `cam-cli tools add`. Con el arreglo de `authoring.rs`, B4 autoriza
`top_clear` (`non_copper_clear` sobre `copper_top`: overlap 0,6, margin 0, method standard,
connect false, contour false, direction climb, cut_depth 0,1, rest false), de modo que
`18_plan_overlay.png` dibuja la superposición de limpieza sobre el cobre, `19_code_editor.png` emite
**12891 líneas de G-code GRBL** y `20_simulation_3d.png` simula
**`12887 moves · 0 crashes · 2146.6 s`**. Quedan diferencias de coste/densidad de trayectoria y de
interfaz (CNC Job Object / Tools Table / TCL Shell) frente a los goldens 03–07, documentadas abajo.

## Lagunas ordenadas por lo que bloquean el flujo

1. **B1 · Cerrada en código y ejercitada al final del flujo.** El backend expone
   `cam_plan_generate`, el lienzo pinta la superposición de cortes y desplazamientos, y
   `Home → Generate plan` se habilita cuando el documento tiene toolpaths. En los pasos iniciales el
   tablero sembrado no tiene ninguno: el botón está deshabilitado con el motivo literal
   `— no toolpath to plan yet` (recogido del atributo `title` en
   [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt); WebKit no
   dibuja el tooltip nativo en la captura) y `Toolpaths 0`
   ([`step1-ncc.png`](../../fixtures/e2e/camcraft/step1-ncc.png)). Al final el flujo crea
   `top_clear` (`non_copper_clear` sobre `copper_top`) con la fresa sembrada `e2e-cutout-135` y pulsa
   `Generate plan`: `Toolpaths 1`, `Generate plan` habilitado y la **superposición cian de la limpieza
   sobre el cobre superior** se ven en
   [`18_plan_overlay.png`](../../fixtures/e2e/camcraft/18_plan_overlay.png), seguida de G-code real
   y movimientos 3D (B4).

2. **B2 · Resuelta la lectura del esquema v3 de `tools.sqlite` y datos de corte sembrados.**
   Ya no aparecen ni `tool_library_unreadable: ... schema version 3 ... version 4` ni
   `The tool list is not available: [object Object]` en las capturas: el editor de código informa
   `no toolpaths: the document holds no toolpath, so there is no program to emit` antes de crear el
   toolpath ([`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png)) y el Inspector
   muestra los selectores `Operation` y `Tool` (`Choose...`) junto a `Create toolpath`
   ([`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png)). El arnés corre la app contra
   `$TMP_ROOT/data` (`CAMCRAFT_DATA_DIR`, exportado como `CAMCRAFT_E2E_DATA_DIR`), sin tocar la
   biblioteca real del usuario; el flujo siembra una sola fresa con `cam-cli tools add` y datos de
   corte explícitos (`--diameter 0.135 --number 1 --kind flat-end-mill --feed 120 --plunge 25
   --spindle 1000`): `e2e-cutout-135` (Ø0,135 mm, T1), visible en `#new-toolpath-tool`. El sembrado
   está guardado por la presencia del id `e2e-cutout-135` en `tools.sqlite`: el flujo comprueba si ese
   id existe en la biblioteca y ejecuta `cam-cli tools add` solo cuando falta, de modo que una
   biblioteca existente sin ese id recibe la herramienta y un id existente se omite (una segunda
   corrida contra el mismo `CAMCRAFT_DATA_DIR` lo omite y deja intactas las herramientas del llamador).
   `OperationInspector` lee `tool_library_tree` una sola vez en `onMount`, por lo que el flujo
   refresca la página cuando siembra.

3. **B3 · Cerrada y ejercitada en el flujo.**
   [`14_layers_dialog.png`](../../fixtures/e2e/camcraft/14_layers_dialog.png) muestra `LayersDialog`
   abierto desde `Home → Layers` con la lista de capas del documento (`bottom`, `drill`,
   `mask-bottom`, `mask-top`, `outline`, `silk-bottom` visibles en la tabla con Name, Role, Side,
   Visible, Color y Entities; desplazable a las dos restantes). No es un árbol jerárquico como el
   `Project` de FlatCAM. [`15_origin_dialog.png`](../../fixtures/e2e/camcraft/15_origin_dialog.png)
   muestra `OriginDialog` con `Current origin: Bottom left bottom_left` y las tres esquinas de
   máquina (`Bottom left` seleccionada, `Top left`, `Center`); no se pulsó ninguna para no cambiar el
   documento. La pestaña `View` sigue ofreciendo `Show all layers`, `Hide all layers`,
   `Toggle browser` y `Toggle inspector` ([`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png)).

4. **B4 · Capturada con la limpieza real de cobre superior (plan, G-code y 3D); quedan
   diferencias de densidad y de UI frente a los goldens 03–07.** Antes de crear el toolpath,
   `05_cncjob_top.png` muestra `no toolpaths: the document holds no toolpath, so there is no program
   to emit` y `07_top_cnc_3d.png` una malla plana azul de `270 triangles · 0.0 s` con
   `0 moves · 0 crashes · 0.0 s`. Con la biblioteca aislada sembrada, el rechazo previo
   `toolpath_generate_failed: tool "tool-2" has no feed rate in the tool library, and toolpath
   "TP-TOP-ISO" cannot run without one: a substitute the generator invented would be a number nobody
   measured` desaparece. El arreglo de `src-tauri/crates/cam-app/src/authoring.rs` resuelve también
   el rechazo previo de `non_copper_clear` desde el formulario:
   `toolpath_generate_failed: toolpath "TP-TOP-CLEAR" cannot be cleared: toolpath "top_clear"
   cannot be cleared: edit refused: the arrangement revisits a piece, so its pieces cannot be chained
   closed` ocurría cuando `resolve_selection` citaba sólo las 35 entidades de `copper_top`; ahora
   añade los contornos de `outline` (37 entidades en total, deduplicadas), igual que `cam-cli ncc`
   del corpus. Dos operaciones probadas durante la investigación siguen rechazando en esta placa y
   no se usan en el flujo: `isolation` con Ø1,0 mm en `copper_top`
   (`toolpath_generate_failed: toolpath "TP-TOP-ISO" cannot be generated: the tool does not fit;
   edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed`) y
   `cutout` sobre `outline` con `margin 0` (`toolpath_generate_failed: toolpath "TP-BOARD-OUTLINE"
   cannot be generated: the tool does not fit: offset collapsed the contour: an arc radius would
   collapse`).

   El flujo crea **sólo** `top_clear` (`non_copper_clear` sobre `copper_top`, `e2e-cutout-135`
   Ø0,135 mm, overlap 0,6, margin 0, method standard, connect false, contour false, direction climb,
   cut_depth 0,1, rest false) —sin paso de `cutout` de respaldo, porque la limpieza genera en las
   dos corridas de verificación—, refresca `document_status` con `validate` en la consola y pulsa
   `Generate plan`. [`18_plan_overlay.png`](../../fixtures/e2e/camcraft/18_plan_overlay.png) muestra
   `Toolpaths 1`, `Generate plan` habilitado, el Inspector con `top_clear` (`non_copper_clear`,
   Z cut 0,1 mm) y la **superposición cian de la limpieza sobre el cobre superior**, barra de estado
   `Unsaved changes · No errors`;
   [`19_code_editor.png`](../../fixtures/e2e/camcraft/19_code_editor.png) muestra `builtin:grbl` y
   **12891 líneas / 12889 bloques de G-code** en `pre[data-testid="program-text"]`
   (`M3 S1000`, `G20.500`, `G12-0.100F25.0`, `F120.0`, `Time 2146.6 s · Travel 1139.4 mm · Cut 2902.5 mm`);
   [`20_simulation_3d.png`](../../fixtures/e2e/camcraft/20_simulation_3d.png) muestra
   `3D simulation · 270 triangles · 2146.6 s` y **`12887 moves · 0 crashes · 2146.6 s`**. Los valores
   observados se registran en
   [`18_plan_overlay_reason.txt`](../../fixtures/e2e/camcraft/18_plan_overlay_reason.txt). El bloque
   B4 es fail-closed: si `generate_plan_and_wait` devuelve `Error:`/`toolpath_generate_failed`, la
   rama de rechazo de `Generate plan` escribe el motivo literal en `18_plan_overlay_reason.txt` y
   aborta (`exit 1`); si el plan se genera, el archivo registra `generated: non_copper_clear
   (top_clear, …)` antes de abrir el editor de código, y un G-code ausente (`program_lines == 0`)
   aborta después sin reescribirlo, por lo que `generated: non_copper_clear` permanece y no se añaden
   las líneas `gcode:` ni `simulation:`; en la simulación 3D unas estadísticas `N moves · …` (incluso
   `0 moves`) se aceptan como superficie proyectada y solo el rechazo literal del backend se registra
   por separado como `refused:`.
   El commit `f04f63e` añadió un rápido a una altura de despeje de trabajo de 0,5 mm sobre el stock
   antes de la alimentación de inmersión en NCC y aislamiento: cada contorno baja rápido desde
   `safe_z` (`G20.500`) y alimenta solo 0,6 mm (despeje + profundidad de corte) a la velocidad de
   inmersión en lugar de 5,1 mm. El commit `540304d` mejoró además el join del relleno recortado a
   un punto fijo con pasadas extra acotadas y un puente de `max_gap 4×diameter` (cuatro diámetros
   de herramienta, verificado despejado por `bridge_clears`): en el corpus `top_clear` pasa de
   278 paths a 156 paths con +2,2 % de longitud de corte y la cobertura intacta. El commit
   `ee5909b` añadió además un desvío acotado de dos segmentos alrededor de islas pequeñas vedadas
   (148 de las 156 raíces supervivientes): el clear del corpus baja a **87 paths** (FlatCAM: 120) con
   +44,7 mm de corte (+1,56 %) y cobertura intacta, sin cambiar el número de movimientos
   (12887 movimientos / 12891 líneas de G-code / 12889 bloques). En este flujo B4 el desvío bajó
   `travel` de `1941,4 mm` a `1139,4 mm` (−802,0 mm, −41 %) y el tiempo en 478,0 s (−18 %) hasta
   `2146,6 s ≈ 35,8 min`, con `cut` subiendo solo de `2857,7 mm` a
   `2902,5 mm` (+44,8 mm, +1,57 %).
   **Falta para igualar los goldens 03–07:** aun con esas mejoras la trayectoria sigue siendo más
   densa y lenta que la de FlatCAM (`cut 2902,5 mm`, `travel 1139,4 mm`,
   `2146,6 s ≈ 35,8 min`, 12887 movimientos frente a `travelled 3275,3765 mm`,
   `estimated 23,0 min` de `top_cnc`, es decir FlatCAM sigue siendo ~1,6× más rápida), no hay
   `CNC Job Object` con CNC Tools Table ni G-Code Editor embebido, y la vista 3D proyecta una marca
   tenue sobre la malla en lugar de la trayectoria densa de fresado azul sobre el cobre verde.

5. **B5 · Cerrada en código, no ejercitada en este recorrido (bloquea la cara inferior y los pasos 8–11).**
   [`16_two_sided_dialog.png`](../../fixtures/e2e/camcraft/16_two_sided_dialog.png) muestra
   `TwoSidedDialog` con el marco de alineación en sus valores por defecto (`Frame X 25`,
   `Frame Y 20`, `Drill diameter 0.3` mm, esquinas `(-25, 20), (25, 20), (-25, -20), (25, -20)`)
   y la sección `Reflect in X` con su selector y botón. El marco se crea en el backend mediante
   **cuatro comandos `geometry_add_drill` independientes** (uno por agujero), no como una sola
   operación de Excellon; tampoco se ejecutó en el flujo para no modificar el documento. El Browser
   muestra `drill` (`88 ent.`, formato `excellon`, Role `Drill`, Side `Both`) y el Inspector ofrece
   taladrado por diámetro y recorte, pero no hay tabla de herramientas del golden
   (`0,3 / 0,5 / 0,7 / 1 / 3 mm`), ni objeto `frame` de 4 taladros, ni programas `drill_*_cnc`, ni
   contorno recortado con puentes, ni geometría reflejada en
   [`10_bottom_clearing.png`](../../fixtures/e2e/camcraft/10_bottom_clearing.png),
   [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png) o
   [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png). Además, el campo
   `dwell` está **oculto** en el formulario de taladrado (se fija a 0 porque la generación rechaza
   cualquier valor no nulo con `DwellUnsupported`). **Falta:** ejercitar estas acciones sobre un
   documento abierto y comparar la geometría resultante.

6. **B6 · Cerrada en código para consola y guardado; guardado no ejercitado por WebDriver.**
   [`17_console.png`](../../fixtures/e2e/camcraft/17_console.png) muestra `ConsoleDialog` abierto
   desde `View → Console`: tras comprobar el estado de ayuda con el log vacío (`cam-cli script
   commands`: `open, import, isolate, ncc, drill, cutout, export, validate, save, sheet, part,
   parts, cutlist`), se escribió `validate`, se pulsó Run y apareció la entrada
   `valid: 8 layer(s), 983 entity(ies), 0 toolpath(s)` (mismo informe en el Inspector y la barra de
   estado). No es una TCL Shell y no se ejecutó `version`. `Save`, `Save as` y `Export G-code` están
   conectados en la cinta, pero **los diálogos nativos de archivo (Save, Open) quedan fuera de
   WebDriver**, así que este recorrido no guarda proyecto y la barra sigue en `Unsaved changes`
   ([`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png)).

## Comparativa paso a paso

| Golden de FlatCAM | Qué muestra el reference | Qué muestra camcraft hoy (captura) | Laguna concreta a arreglar |
|---|---|---|---|
| [`01_gerber_x11.png`](../../fixtures/e2e/goldens/01_gerber_x11.png) | `top.gbr` abierto: cobre verde con pistas, rejilla milimetrada, árbol Project (`top.gbr`, `top.gbr_1`, `top.gbr_2`, `Excellon`, `Geometry`, `CNC Job`, `Document`), TCL Shell con `[SUCCESS]: Opened .../top.gbr`. | [`01_gerber_x11.png`](../../fixtures/e2e/camcraft/01_gerber_x11.png): placa completa en el lienzo 2D, Browser `Sources` con las 8 capas y sus recuentos (top 35, bottom 64, drill 88, mask-top 126, mask-bottom 169, outline 2, silk-top 152, silk-bottom 347), cinta `Home`, Inspector vacío. Coincide la geometría de la placa y el inventario de capas. | B6 (sin TCL Shell ni árbol Project/Properties); estética y pestaña `Toolpaths` en lugar de pestañas Project/Properties/NCC; el aspecto verde de máscara no se reproduce (camcraft dibuja la pila completa). |
| [`step1-ncc.png`](../../fixtures/e2e/goldens/step1-ncc.png) | `top.gbr` abierto antes de NCC, con la pestaña `NCC` lista y el toolbar `Cleaning` / `Isolation` / `NCC`. | [`step1-ncc.png`](../../fixtures/e2e/camcraft/step1-ncc.png): pestaña `Toolpaths` seleccionada, `Toolpaths 0`, `No toolpaths reported by cam_context.` | B1: el plan está conectado pero este tablero no tiene toolpaths que generar ni objeto NCC que dibujar; B4 crea al final el `top_clear` (`non_copper_clear`) con los mismos parámetros que el golden. |
| [`02_shelltest.png`](../../fixtures/e2e/goldens/02_shelltest.png) | `top.gbr` abierto, comando `version` en la TCL Shell. | [`17_console.png`](../../fixtures/e2e/camcraft/17_console.png) (parcial): `View → Console` abierto sobre el tablero con `validate` en el log y `valid: 8 layer(s), 983 entity(ies), 0 toolpath(s)`. | B6: es un intérprete de líneas `cam-cli`, no TCL (`version` no se ejecutó); `dwell` oculto en el formulario de taladrado. |
| [`03_clearing_top.png`](../../fixtures/e2e/goldens/03_clearing_top.png) | `top_clear` (Geometry Object) seleccionado: Tools Table Ø0.135 mm, `Geometry Editor`, Plugins `Milling`/`Paint`/`NCC`, Transformations; trazados rojos de limpieza sobre el cobre verde. | [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png) + [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt): fila `top` seleccionada con su formulario (Role `Copper Top`, Side `Top`, Color `#c87533`, File `.../top.gbr`, Format `gerber`), `Layers`, `Origin` y `2-Sided` habilitados y `Generate plan` deshabilitado en la cinta `Home` (`— no toolpath to plan yet`). Los diálogos de `Layers` y `Origin` se abren después en [`14_layers_dialog.png`](../../fixtures/e2e/camcraft/14_layers_dialog.png) y [`15_origin_dialog.png`](../../fixtures/e2e/camcraft/15_origin_dialog.png); el toolpath `top_clear` se crea al final en `18_plan_overlay.png`. | B4: en este paso no hay aún toolpath; al final sí se dibuja la superposición cian de la limpieza del cobre superior, pero no la geometría roja ni la Tools Table / Geometry Editor del golden. |
| [`04_clearing_top_plotted.png`](../../fixtures/e2e/goldens/04_clearing_top_plotted.png) | `top_clear` reploteado (`plot_all`) tras aplicar parámetros, con la misma geometría roja. | Sin captura dedicada: el estado más cercano tras crear `top_clear` y pulsar `Generate plan` es [`18_plan_overlay.png`](../../fixtures/e2e/camcraft/18_plan_overlay.png), con la superposición cian de la limpieza sobre el cobre y `Unsaved changes · No errors` en la barra. | B4: la limpieza ya genera, pero no hay objeto de geometría NCC ni comando de reploteo de geometría (`plot_all`). |
| [`05_cncjob_top.png`](../../fixtures/e2e/goldens/05_cncjob_top.png) | `top_cnc` (CNC Job Object): travelled distance 3275,3765 mm, estimated time 23,0 min, CNC Tools Table Ø0.135 mm, `G-Code Editor`, `Leveling`, `Save`, trazados rojos sobre cobre verde. | [`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png): antes de crear el toolpath, `no toolpaths: the document holds no toolpath, so there is no program to emit`. Tras crear `top_clear`, [`19_code_editor.png`](../../fixtures/e2e/camcraft/19_code_editor.png) abre el editor con `GRBL (mm) (*.nc)` (`builtin:grbl`), Refresh pulsado y **12891 líneas / 12889 bloques de G-code** en `pre[data-testid="program-text"]` (`M3 S1000`, `G20.500`, `G12-0.100F25.0`, `F120.0`, `Time 2146.6 s · Travel 1139.4 mm · Cut 2902.5 mm`). | B4: hay G-code real de la limpieza del cobre superior con los datos de corte sembrados; `f04f63e` redujo la inmersión de 5,1 mm a 0,6 mm desde un despeje de trabajo de 0,5 mm, `540304d` unió el relleno recortado (278→156 paths en el corpus) y `ee5909b` añadió un desvío acotado alrededor de islas vedadas (→87 paths en el corpus, FlatCAM: 120; +1,56 % de corte, sin cambiar los 12887 movimientos; −802,0 mm de travel y −478,0 s en este flujo), pero la trayectoria sigue siendo más densa y lenta (2902,5 mm de corte, 2146,6 s ≈ 35,8 min frente a los 3275,3765 mm y 23,0 min del golden, ~1,6× más rápido); tampoco hay CNC Tools Table ni G-Code Editor embebido en un panel `CNC Job Object`. |
| [`06_geometry_edited_top.png`](../../fixtures/e2e/goldens/06_geometry_edited_top.png) | `top_clear` tras borrar artefactos en modo edición (`subtract_rectangle top_clear 154.98 -119.5 158.30 -108.4`, 563 paths). | Sin captura dedicada: [`18_plan_overlay.png`](../../fixtures/e2e/camcraft/18_plan_overlay.png) muestra el `top_clear` generado como superposición del plan (y [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png) las propiedades de capa antes de crearlo). | B1: no hay geometría NCC ni editor de geometría para eliminar trazados. |
| [`07_top_cnc_3d.png`](../../fixtures/e2e/goldens/07_top_cnc_3d.png) | Paso a 3D del programa superior: vista 3D azul con trayectoria de fresado y estimación de tiempo. | [`07_top_cnc_3d.png`](../../fixtures/e2e/camcraft/07_top_cnc_3d.png): antes del toolpath, `270 triangles · 0.0 s`, `0 moves · 0 crashes · 0.0 s`, malla plana azul sin recorrido. Tras crear `top_clear`, [`20_simulation_3d.png`](../../fixtures/e2e/camcraft/20_simulation_3d.png) muestra `3D simulation · 270 triangles · 2146.6 s`, `12887 moves · 0 crashes · 2146.6 s` y la superficie proyectada con una marca tenue de la limpieza. | B4: `cam_simulation` recibe un `MoveStream` real de la limpieza del cobre superior (rápidos de despeje de `f04f63e` y 87 paths tras el join de `540304d` y el desvío acotado de `ee5909b`), pero la proyección no dibuja la trayectoria densa de fresado 3D azul sobre el cobre verde del golden, y el tiempo estimado (2146,6 s ≈ 35,8 min) sigue siendo mayor que los 23,0 min de FlatCAM (~1,6×). |
| [`08_frame_excellon.png`](../../fixtures/e2e/goldens/08_frame_excellon.png) | `frame` (Excellon Object): 4 taladros Ø0,3 mm añadidos con `add_drill`, Tools Table y puntos de alineación fuera del área de pistas. | [`16_two_sided_dialog.png`](../../fixtures/e2e/camcraft/16_two_sided_dialog.png) muestra el formulario del marco (`±25`, `±20`, Ø0,3 mm) y [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png) la capa `drill` del KiCad sin marco. | B5: el marco no se ejecutó en el flujo; cuando se ejecuta son 4 comandos `geometry_add_drill`, no un objeto Excellon `frame`. |
| [`09_frame_drill_cnc.png`](../../fixtures/e2e/goldens/09_frame_drill_cnc.png) | `frame_cnc` (CNC Job): 4 taladros, Ø0,3 mm, Cut Z −1,7 mm, travelled distance 443,2961 mm, estimated time 52,0 s. | Sin captura dedicada: no se puede generar ningún CNC de taladro sobre este tablero. | B5 + B1: sin marco ni toolpaths de taladrado; `dwell` oculto (sólo 0, generation rechaza `DwellUnsupported`). |
| [`10_bottom_clearing.png`](../../fixtures/e2e/goldens/10_bottom_clearing.png) | `bottom_clear` reflejado en X con el marco de 4 taladros y las rayas amarillas al origen `(0, 0)`; geometría roja densa sobre la cara inferior. | [`10_bottom_clearing.png`](../../fixtures/e2e/camcraft/10_bottom_clearing.png): se apagaron `copper_top`, `outline` y `silk_top` mediante los botones de ojo (`data-layer-visibility`) y queda visible el cobre inferior (azul) con `Home` abierta y `2-Sided` presente. Coincide la visibilidad selectiva de capas. | B5 + B1: el diálogo `2-Sided` se abre en [`16_two_sided_dialog.png`](../../fixtures/e2e/camcraft/16_two_sided_dialog.png), pero no se ejecutan sus acciones, así que no hay geometría `bottom_clear` reflejada, ni marco ni rayas al origen. |
| [`11_drills.png`](../../fixtures/e2e/goldens/11_drills.png) | Proyecto completo en la pestaña NCC con `drill_04` seleccionado, tabla de herramientas del Excellon y consola ejecutando `cncjob drill_1_5_mill ...`. | [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png): capa `drill` visible y seleccionada en el Browser (`88 ent.`, Role `Drill`, Side `Both`, Color `#808080`, Format `excellon`); Inspector `From layer drill` con selectores `Operation`/`Tool` (`Choose...`) y `Create toolpath`. Coincide la identificación de la capa de taladros. | B5: el recorrido no crea taladrado por diámetro ni programas `drill_*_cnc`; la consola del golden se sustituye por [`17_console.png`](../../fixtures/e2e/camcraft/17_console.png) ejecutando `validate`. |
| [`12_flow2_complete.png`](../../fixtures/e2e/goldens/12_flow2_complete.png) | `bottom_crc` (CNC Job): travelled distance 2294,2792 mm, estimated time 15,0 min, `drill_04` seleccionado en el árbol, trazados rojos/azules y rayas al origen. | [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png): todas las capas restauradas (`Show all layers`), `Zoom fit`, `drill` seleccionado, cinta `Home` con `Generate plan` deshabilitado y `Layers`/`Origin`/`2-Sided` habilitados (antes de crear el toolpath del bloque B4). | B1 + B5: sin CNC de cara inferior ni de taladros; B6: los diálogos nativos de archivo están fuera de WebDriver y no se guardó proyecto, así que la barra queda en `Unsaved changes`. |
| [`13_flow_final_state.png`](../../fixtures/e2e/goldens/13_flow_final_state.png) | Estado final: `bottom_crc` activo, `save_project flatcam_flow.FlatPrj`, log de exportación G-code en TCL Shell. | Sin captura dedicada: el cierre del recorrido es [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png), con el log de la consola en [`17_console.png`](../../fixtures/e2e/camcraft/17_console.png) y el plan/G-code/3D reales en `18_`–`20_`. | B6: el guardado de proyecto y la exportación a archivo existen en la cinta pero requieren diálogos nativos fuera de WebDriver; además no se ejercita `bottom_crc` (B5). |
| [`menu-view.png`](../../fixtures/e2e/goldens/menu-view.png) | Barra de menú `File Edit Options View Objects Plugins Help` y toolbar con `Gerber`, `Excellon`, `NCC`, `Cutout`, `2-Sided`, `Panel`, `Film`, etc. sobre `top.gbr`. | [`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png): cinta `View` abierta (Zoom, Jump, Measure, Edit, Layers con `Show all layers`/`Hide all layers`/`Toggle browser`/`Toggle inspector`, Panels, Code con `Code editor` y `Console`, Simulation, Display, Capture) con el estado de solo-cobre-inferior del paso anterior. Coincide el rol de comandos de vista y paneles. | B5: hoy los comandos CAM viven en `Home` o en los formularios del Inspector/consola, no en la barra superior; falta el menú clásico. |
| [`menu-alt.png`](../../fixtures/e2e/goldens/menu-alt.png) | Menú alternativo de FlatCAM. | Sin captura dedicada: no hay menú desplegable equivalente; la superficie de comandos es la cinta vista en [`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png). | B6: diferencia estructural de interfaz (barra de menú vs. cinta); sin impacto funcional frente a B1–B5. |

## Conclusión para el propietario

La carga del tablero y la inspección de capas ya funcionan y se parece al golden `01_gerber_x11.png`
en geometría y recuentos. **B1, B2, B3, B5 y B6 están cerradas en código y B4 está capturada con
movimientos reales**: la captura del flujo `14_layers_dialog.png`, `15_origin_dialog.png`,
`16_two_sided_dialog.png` y `17_console.png` documenta los diálogos de Layers, Origin y 2-Sided y una
ejecución real de `validate` en la consola (`valid: 8 layer(s), 983 entity(ies), 0 toolpath(s)`). El
arnés aísla `CAMCRAFT_DATA_DIR` en `$TMP_ROOT/data` y el flujo siembra una sola fresa
`e2e-cutout-135` (Ø0,135 mm, T1, `flat-end-mill`) con datos de corte (`feed 120`, `plunge 25`,
`spindle 1000`) mediante `cam-cli tools add`, solo si el id `e2e-cutout-135` falta en la biblioteca
(una biblioteca existente sin ese id recibe la herramienta; un id existente se omite), de modo que la
negativa `toolpath_generate_failed: tool "tool-2" has no feed rate in the tool library …` ya no
aparece.
El arreglo de `authoring.rs` permite que `non_copper_clear` desde el formulario cite también los
contornos de `outline`, de modo que `top_clear` (Ø0,135 mm, overlap 0,6, standard) genera sobre
`copper_top` sin el rechazo previo del kernel. El flujo autoriza **sólo** esa limpieza y obtiene
[`18_plan_overlay.png`](../../fixtures/e2e/camcraft/18_plan_overlay.png) con superposición cian del
plan sobre el cobre, [`19_code_editor.png`](../../fixtures/e2e/camcraft/19_code_editor.png) con
12891 líneas de G-code GRBL (`builtin:grbl`) y
[`20_simulation_3d.png`](../../fixtures/e2e/camcraft/20_simulation_3d.png) con
`12887 moves · 0 crashes · 2146.6 s`
([`18_plan_overlay_reason.txt`](../../fixtures/e2e/camcraft/18_plan_overlay_reason.txt)).
`f04f63e` añadió el rápido a 0,5 mm de despeje de trabajo antes de la inmersión; `540304d` unió
el relleno recortado a un punto fijo con puente de cuatro diámetros (`max_gap 4×diameter`, 278→156
paths en el corpus) y `ee5909b` enrutó un desvío acotado de dos segmentos alrededor de islas
vedadas pequeñas (148 de las 156 raíces), de modo que el clear del corpus bajó a **87 paths**
(FlatCAM: 120) con +44,7 mm de corte (+1,56 %, cobertura intacta) y los mismos 12887 movimientos /
12891 líneas de G-code; en este flujo `travel` bajó a `1139,4 mm` (−802,0 mm), `cut` subió a
`2902,5 mm` (+44,8 mm, +1,57 %) y el tiempo bajó otros 478,0 s hasta
`2146,6 s ≈ 35,8 min` (−18 %).
Lo que aún no iguala a los goldens `03_`–`07_` es la **densidad y el coste de la trayectoria**
(2902,5 mm de corte, 2146,6 s ≈ 35,8 min frente a los 3275,3765 mm y 23,0 min de FlatCAM,
~1,6× más rápida), la
proyección 3D (marca tenue sobre la malla, sin la trayectoria densa de fresado azul) y la ausencia
de `CNC Job Object`, CNC Tools Table y editor de geometría NCC. Tampoco se ejecutaron las acciones
de 2-Sided (el marco son 4 comandos `geometry_add_drill`, `dwell` está oculto) ni el guardado de
proyecto (diálogos nativos fuera de WebDriver), por lo que la barra queda en `Unsaved changes`.
