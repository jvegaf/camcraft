# Comparativa e2e: camcraft frente a los goldens de FlatCAM

Fecha: 2026-12-24. Referencia: [`fixtures/e2e/flujo_flatcam.md`](../../fixtures/e2e/flujo_flatcam.md) y
las capturas de [`fixtures/e2e/goldens/`](../../fixtures/e2e/goldens/). Parte actual: capturas de
[`fixtures/e2e/camcraft/`](../../fixtures/e2e/camcraft/) generadas por
[`scripts/e2e-flows/board-flow.sh`](../../scripts/e2e-flows/board-flow.sh) mediante
[`scripts/e2e-webdriver.sh`](../../scripts/e2e-webdriver.sh) `run`, sobre la ventana Tauri real
(headless sway, 1440x900) con `CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple`.

El recorrido termina con exit 0 y produce 13 PNG nuevos, todos de 1440x900 y con md5 distintos entre
sí (detalle y md5 en [`fixtures/e2e/camcraft/README.md`](../../fixtures/e2e/camcraft/README.md));
con `board-loaded.png` el directorio reúne 14 PNG. Ninguna captura está inventada: cuando un paso
no es posible en el producto actual se captura el estado alcanzado y se anota la laguna. Estas
capturas se regeneraron con el binario actual (incluidos el diálogo 2-Sided y el comando `Console`)
y añaden cuatro pasos: `14_layers_dialog.png`, `15_origin_dialog.png`, `16_two_sided_dialog.png` y
`17_console.png`. **B1, B2, B3, B5 y B6 están cerradas en código**; B4 sigue abierta y todas las
operaciones que producen geometría, G-code o movimientos 3D requieren un documento con toolpaths,
que el tablero sembrado no tiene.

## Lagunas ordenadas por lo que bloquean el flujo

1. **B1 · Cerrada en código; sin toolpaths en este tablero (bloquea el flujo a partir del paso 3).**
   El backend expone `cam_plan_generate`, el lienzo pinta la superposición de cortes y desplazamientos,
   y `Home → Generate plan` se habilita cuando el documento tiene toolpaths. Como el tablero sembrado
   no tiene ninguno, el botón sigue deshabilitado con el motivo literal `— no toolpath to plan yet`
   (recogido del atributo `title` en
   [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt); WebKit no
   dibuja el tooltip nativo en la captura) y la pestaña `Toolpaths` del Browser queda en `Toolpaths 0`
   ([`step1-ncc.png`](../../fixtures/e2e/camcraft/step1-ncc.png)). El flujo no crea toolpaths de
   limpieza (`top_clear`, `bottom_clear`), así que no se ve la superposición del plan ni hay CNC Job,
   G-code ni malla 3D con recorrido: los pasos 03–13 de FlatCAM siguen sin equivalente visual.

2. **B2 · Resuelta la lectura del esquema v3 de `tools.sqlite`.**
   Ya no aparecen ni `tool_library_unreadable: ... schema version 3 ... version 4` ni
   `The tool list is not available: [object Object]` en las capturas: el editor de código informa
   `no toolpaths: the document holds no toolpath, so there is no program to emit`
   ([`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png)) y el Inspector muestra los
   selectores `Operation` y `Tool` (`Choose...`) junto a `Create toolpath`
   ([`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png)). El flujo de capturas todavía no
   crea ningún toolpath, así que la comparación de toolpaths sigue pendiente de B1.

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

4. **B4 · Abierta: sin G-code ni simulación con movimientos (bloquea la comparación visual 3D).**
   `View → Code editor` abre un panel sin G-code con `no toolpaths: the document holds no toolpath,
   so there is no program to emit` ([`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png))
   y `View → 3D Area` abre una malla plana azul de `270 triangles · 0.0 s` con
   `0 moves · 0 crashes · 0.0 s` ([`07_top_cnc_3d.png`](../../fixtures/e2e/camcraft/07_top_cnc_3d.png)),
   frente al recorrido 3D azul de FlatCAM con tiempo estimado. **Falta:** un documento con toolpaths
   generados (B1) para que `cam_program` y `cam_simulation` reciban el `MoveStream` y se pinte el
   recorrido sobre la vista 3D.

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
| [`step1-ncc.png`](../../fixtures/e2e/goldens/step1-ncc.png) | `top.gbr` abierto antes de NCC, con la pestaña `NCC` lista y el toolbar `Cleaning` / `Isolation` / `NCC`. | [`step1-ncc.png`](../../fixtures/e2e/camcraft/step1-ncc.png): pestaña `Toolpaths` seleccionada, `Toolpaths 0`, `No toolpaths reported by cam_context.` | B1: el plan está conectado pero este tablero no tiene toolpaths que generar ni objeto NCC que dibujar. |
| [`02_shelltest.png`](../../fixtures/e2e/goldens/02_shelltest.png) | `top.gbr` abierto, comando `version` en la TCL Shell. | [`17_console.png`](../../fixtures/e2e/camcraft/17_console.png) (parcial): `View → Console` abierto sobre el tablero con `validate` en el log y `valid: 8 layer(s), 983 entity(ies), 0 toolpath(s)`. | B6: es un intérprete de líneas `cam-cli`, no TCL (`version` no se ejecutó); `dwell` oculto en el formulario de taladrado. |
| [`03_clearing_top.png`](../../fixtures/e2e/goldens/03_clearing_top.png) | `top_clear` (Geometry Object) seleccionado: Tools Table Ø0.135 mm, `Geometry Editor`, Plugins `Milling`/`Paint`/`NCC`, Transformations; trazados rojos de limpieza sobre el cobre verde. | [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png) + [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt): fila `top` seleccionada con su formulario (Role `Copper Top`, Side `Top`, Color `#c87533`, File `.../top.gbr`, Format `gerber`), `Layers`, `Origin` y `2-Sided` habilitados y `Generate plan` deshabilitado en la cinta `Home` (`— no toolpath to plan yet`). Los diálogos de `Layers` y `Origin` se abren después en [`14_layers_dialog.png`](../../fixtures/e2e/camcraft/14_layers_dialog.png) y [`15_origin_dialog.png`](../../fixtures/e2e/camcraft/15_origin_dialog.png). | B1 (cerrada en código, sin toolpaths que planear): no se genera el plan ni aparece la superposición de cortes; no hay geometría roja, Tools Table ni editor de geometría. |
| [`04_clearing_top_plotted.png`](../../fixtures/e2e/goldens/04_clearing_top_plotted.png) | `top_clear` reploteado (`plot_all`) tras aplicar parámetros, con la misma geometría roja. | Sin captura dedicada: sin geometría que replotear, el estado más cercano es [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png). | B1: no existe el objeto `top_clear` ni el comando de reploteo de geometría. |
| [`05_cncjob_top.png`](../../fixtures/e2e/goldens/05_cncjob_top.png) | `top_cnc` (CNC Job Object): travelled distance 3275,3765 mm, estimated time 23,0 min, CNC Tools Table Ø0.135 mm, `G-Code Editor`, `Leveling`, `Save`, trazados rojos sobre cobre verde. | [`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png): `View → Code editor` abierto sobre el workbench; sin G-code y con el aviso `no toolpaths: the document holds no toolpath, so there is no program to emit`. | B4: `cam_program` necesita un documento con toolpaths; B2 ya no bloquea la lectura de la biblioteca de herramientas. |
| [`06_geometry_edited_top.png`](../../fixtures/e2e/goldens/06_geometry_edited_top.png) | `top_clear` tras borrar artefactos en modo edición (`subtract_rectangle top_clear 154.98 -119.5 158.30 -108.4`, 563 paths). | Sin captura dedicada: [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png) es el estado máximo alcanzable (solo propiedades de capa). | B1: no hay geometría NCC ni editor de geometría para eliminar trazados. |
| [`07_top_cnc_3d.png`](../../fixtures/e2e/goldens/07_top_cnc_3d.png) | Paso a 3D del programa superior: vista 3D azul con trayectoria de fresado y estimación de tiempo. | [`07_top_cnc_3d.png`](../../fixtures/e2e/camcraft/07_top_cnc_3d.png): `View → 3D Area` (SimulationWindow), `270 triangles · 0.0 s`, `0 moves · 0 crashes · 0.0 s`, malla plana azul sin recorrido. | B4 (consecuencia de B1): `cam_simulation` no tiene `MoveStream` que simular. |
| [`08_frame_excellon.png`](../../fixtures/e2e/goldens/08_frame_excellon.png) | `frame` (Excellon Object): 4 taladros Ø0,3 mm añadidos con `add_drill`, Tools Table y puntos de alineación fuera del área de pistas. | [`16_two_sided_dialog.png`](../../fixtures/e2e/camcraft/16_two_sided_dialog.png) muestra el formulario del marco (`±25`, `±20`, Ø0,3 mm) y [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png) la capa `drill` del KiCad sin marco. | B5: el marco no se ejecutó en el flujo; cuando se ejecuta son 4 comandos `geometry_add_drill`, no un objeto Excellon `frame`. |
| [`09_frame_drill_cnc.png`](../../fixtures/e2e/goldens/09_frame_drill_cnc.png) | `frame_cnc` (CNC Job): 4 taladros, Ø0,3 mm, Cut Z −1,7 mm, travelled distance 443,2961 mm, estimated time 52,0 s. | Sin captura dedicada: no se puede generar ningún CNC de taladro sobre este tablero. | B5 + B1: sin marco ni toolpaths de taladrado; `dwell` oculto (sólo 0, generation rechaza `DwellUnsupported`). |
| [`10_bottom_clearing.png`](../../fixtures/e2e/goldens/10_bottom_clearing.png) | `bottom_clear` reflejado en X con el marco de 4 taladros y las rayas amarillas al origen `(0, 0)`; geometría roja densa sobre la cara inferior. | [`10_bottom_clearing.png`](../../fixtures/e2e/camcraft/10_bottom_clearing.png): se apagaron `copper_top`, `outline` y `silk_top` mediante los botones de ojo (`data-layer-visibility`) y queda visible el cobre inferior (azul) con `Home` abierta y `2-Sided` presente. Coincide la visibilidad selectiva de capas. | B5 + B1: el diálogo `2-Sided` se abre en [`16_two_sided_dialog.png`](../../fixtures/e2e/camcraft/16_two_sided_dialog.png), pero no se ejecutan sus acciones, así que no hay geometría `bottom_clear` reflejada, ni marco ni rayas al origen. |
| [`11_drills.png`](../../fixtures/e2e/goldens/11_drills.png) | Proyecto completo en la pestaña NCC con `drill_04` seleccionado, tabla de herramientas del Excellon y consola ejecutando `cncjob drill_1_5_mill ...`. | [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png): capa `drill` visible y seleccionada en el Browser (`88 ent.`, Role `Drill`, Side `Both`, Color `#808080`, Format `excellon`); Inspector `From layer drill` con selectores `Operation`/`Tool` (`Choose...`) y `Create toolpath`. Coincide la identificación de la capa de taladros. | B5: el recorrido no crea taladrado por diámetro ni programas `drill_*_cnc`; la consola del golden se sustituye por [`17_console.png`](../../fixtures/e2e/camcraft/17_console.png) ejecutando `validate`. |
| [`12_flow2_complete.png`](../../fixtures/e2e/goldens/12_flow2_complete.png) | `bottom_crc` (CNC Job): travelled distance 2294,2792 mm, estimated time 15,0 min, `drill_04` seleccionado en el árbol, trazados rojos/azules y rayas al origen. | [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png): estado final del recorrido, todas las capas restauradas (`Show all layers`), `Zoom fit`, `drill` seleccionado, cinta `Home` con `Generate plan` deshabilitado y `Layers`/`Origin`/`2-Sided` habilitados. | B1 + B5: sin CNC de cara inferior ni de taladros; B6: los diálogos nativos de archivo están fuera de WebDriver y no se guardó proyecto, así que la barra queda en `Unsaved changes`. |
| [`13_flow_final_state.png`](../../fixtures/e2e/goldens/13_flow_final_state.png) | Estado final: `bottom_crc` activo, `save_project flatcam_flow.FlatPrj`, log de exportación G-code en TCL Shell. | Sin captura dedicada: el cierre del recorrido es [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png), con el log de la consola en [`17_console.png`](../../fixtures/e2e/camcraft/17_console.png). | B1 + B6: no hay plan que exportar; el guardado existe en la cinta pero requiere un diálogo nativo fuera de WebDriver. |
| [`menu-view.png`](../../fixtures/e2e/goldens/menu-view.png) | Barra de menú `File Edit Options View Objects Plugins Help` y toolbar con `Gerber`, `Excellon`, `NCC`, `Cutout`, `2-Sided`, `Panel`, `Film`, etc. sobre `top.gbr`. | [`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png): cinta `View` abierta (Zoom, Jump, Measure, Edit, Layers con `Show all layers`/`Hide all layers`/`Toggle browser`/`Toggle inspector`, Panels, Code con `Code editor` y `Console`, Simulation, Display, Capture) con el estado de solo-cobre-inferior del paso anterior. Coincide el rol de comandos de vista y paneles. | B5: hoy los comandos CAM viven en `Home` o en los formularios del Inspector/consola, no en la barra superior; falta el menú clásico. |
| [`menu-alt.png`](../../fixtures/e2e/goldens/menu-alt.png) | Menú alternativo de FlatCAM. | Sin captura dedicada: no hay menú desplegable equivalente; la superficie de comandos es la cinta vista en [`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png). | B6: diferencia estructural de interfaz (barra de menú vs. cinta); sin impacto funcional frente a B1–B5. |

## Conclusión para el propietario

La carga del tablero y la inspección de capas ya funcionan y se parece al golden `01_gerber_x11.png`
en geometría y recuentos. **B1, B2, B3, B5 y B6 están cerradas en código**: la captura del flujo
`14_layers_dialog.png`, `15_origin_dialog.png`, `16_two_sided_dialog.png` y `17_console.png`
documenta los diálogos de Layers, Origin y 2-Sided y una ejecución real de `validate` en la consola
(`valid: 8 layer(s), 983 entity(ies), 0 toolpath(s)`). El tablero sembrado no tiene toolpaths, así
que `Generate plan` sigue deshabilitado (`— no toolpath to plan yet`), `Toolpaths` queda en 0,
`Code editor` no tiene G-code y `3D simulation` sigue en `0 moves · 0 crashes · 0.0 s`: **B4
permanece abierta** y la comparación de los pasos 03–13 sigue siendo contra una placa sin
mecanizar. Tampoco se ejecutaron las acciones de 2-Sided (el marco son 4 comandos
`geometry_add_drill`, `dwell` está oculto) ni el guardado de proyecto (diálogos nativos fuera de
WebDriver), por lo que la barra queda en `Unsaved changes`.
