# Comparativa e2e: camcraft frente a los goldens de FlatCAM

Fecha: 2026-12-24. Referencia: [`fixtures/e2e/flujo_flatcam.md`](../../fixtures/e2e/flujo_flatcam.md) y
las capturas de [`fixtures/e2e/goldens/`](../../fixtures/e2e/goldens/). Parte actual: capturas de
[`fixtures/e2e/camcraft/`](../../fixtures/e2e/camcraft/) generadas por
[`scripts/e2e-flows/board-flow.sh`](../../scripts/e2e-flows/board-flow.sh) mediante
[`scripts/e2e-webdriver.sh`](../../scripts/e2e-webdriver.sh) `run`, sobre la ventana Tauri real
(headless sway, 1440x900) con `CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple`.

El recorrido termina con exit 0 y produce 9 PNG nuevos, todos de 1440x900 y con md5 distintos entre
sí (detalle y md5 en [`fixtures/e2e/camcraft/README.md`](../../fixtures/e2e/camcraft/README.md)).
Ninguna captura está inventada: cuando un paso no es posible en el producto actual se captura el
estado alcanzado y se anota la laguna. Estas capturas se regeneraron tras conectar `Generate plan`
(B1), leer `tools.sqlite` v3 (B2) y conectar `Layers`/`Origin` (B3); el tablero sembrado sigue sin
toolpaths, así que el flujo no dibuja todavía ningún plan ni toolpath.

## Lagunas ordenadas por lo que bloquean el flujo

1. **B1 · Generación de plan conectada, pero sin toolpaths en este tablero (bloquea el flujo a partir del paso 3).**
   El backend ya expone `cam_plan_generate`, el lienzo pinta la superposición de cortes y desplazamientos,
   y `Home → Generate plan` está conectado y se habilita cuando el documento tiene toolpaths. Como el
   tablero sembrado no tiene ninguno, el botón sigue deshabilitado con el motivo literal
   `— no toolpath to plan yet` (recogido del atributo `title` en
   [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt); WebKit no
   dibuja el tooltip nativo en la captura) y la pestaña `Toolpaths` del Browser queda en
   `Toolpaths 0` ([`step1-ncc.png`](../../fixtures/e2e/camcraft/step1-ncc.png)). Sin geometría de
   limpieza (`top_clear`, `bottom_clear`) no hay trazados rojos, ni CNC Job, ni G-code, ni malla 3D:
   los pasos 03–13 de FlatCAM no tienen equivalente en estas capturas. **Falta:** autorizar toolpaths
   de limpieza desde el flujo (formulario `non_copper_clear` ya en el Inspector) y publicar los objetos
   NCC para comparar el dibujo del plan.

2. **B2 · Resuelta la lectura del esquema v3 de `tools.sqlite`.**
   Ya no aparecen ni `tool_library_unreadable: ... schema version 3 ... version 4` ni
   `The tool list is not available: [object Object]` en las capturas: el editor de código informa
   `no toolpaths: the document holds no toolpath, so there is no program to emit`
   ([`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png)) y el Inspector muestra los
   selectores `Operation` y `Tool` (`Choose...`) junto a `Create toolpath`
   ([`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png)). El flujo de capturas todavía no
   crea ningún toolpath, así que la comparación de toolpaths sigue pendiente de B1.

3. **B3 · `Layers` y `Origin` conectados a sus diálogos (falta ejercitarlos en el flujo).**
   [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt) registra
   `Layers: enabled` y `Origin: enabled`: ambos comandos están habilitados cuando hay documento abierto
   y abren sus diálogos de configuración (`LayersDialog` / `OriginDialog`, con `board_set_origin` en el
   backend). Las capturas no abren esos diálogos, por lo que no se observa aquí el ajuste de origen
   ni un árbol jerárquico de capas para el marco de alineación a `(0, 0)`; la pestaña `View` sí
   ofrece `Show all layers`, `Hide all layers`, `Toggle browser` y `Toggle inspector`
   ([`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png)).

4. **B4 · Sin renderizado de toolpaths ni simulación con movimientos (bloquea la comparación visual 3D).**
   `View → Code editor` abre un panel sin G-code y `View → 3D Area` abre una malla plana azul de
   270 triángulos con `0 moves · 0 crashes · 0.0 s`
   ([`07_top_cnc_3d.png`](../../fixtures/e2e/camcraft/07_top_cnc_3d.png)), frente al recorrido 3D
   en azul de FlatCAM con tiempo estimado. **Arreglo:** alimentar `cam_program` y `cam_simulation`
   con el `MoveStream` producido por el plan (B1) y pintar el recorrido sobre la vista 3D.

5. **B5 · Sin taladrado, marco de 4 agujeros ni Excellon derivado (bloquea la cara inferior y los pasos 8–11).**
   El Browser muestra `drill` (`88 ent.`, formato `excellon`, Role `Drill`, Side `Both`) pero no hay
   tabla de herramientas por diámetro (`0,3 / 0,5 / 0,7 / 1 / 3 mm`), ni objeto `frame` de 4
   taladros simétricos, ni programas `drill_*_cnc`, ni recorte de contorno con puentes. La cinta
   `Home` ya muestra el comando `2-Sided`, pero este recorrido no lo ejecuta, así que no aparece
   geometría reflejada.
   ([`10_bottom_clearing.png`](../../fixtures/e2e/camcraft/10_bottom_clearing.png),
   [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png),
   [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png)). **Falta:**
   ejercitar taladrado por diámetro, marco de alineación, reflejo 2-Sided y recorte en el flujo.

6. **B6 · Sin consola TCL ni guardado de proyecto en el recorrido (diferencia de interfaz y de trazabilidad).**
   FlatCAM registra cada comando en `TCL Shell` y guarda `flatcam_flow.FlatPrj`; camcraft no tiene
   consola equivalente y la barra de estado queda en `Unsaved changes`
   ([`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png)). **Arreglo:** dar
   acceso a la consola de comandos y al guardado del documento desde el workbench.

## Comparativa paso a paso

| Golden de FlatCAM | Qué muestra el reference | Qué muestra camcraft hoy (captura) | Laguna concreta a arreglar |
|---|---|---|---|
| [`01_gerber_x11.png`](../../fixtures/e2e/goldens/01_gerber_x11.png) | `top.gbr` abierto: cobre verde con pistas, rejilla milimetrada, árbol Project (`top.gbr`, `top.gbr_1`, `top.gbr_2`, `Excellon`, `Geometry`, `CNC Job`, `Document`), TCL Shell con `[SUCCESS]: Opened .../top.gbr`. | [`01_gerber_x11.png`](../../fixtures/e2e/camcraft/01_gerber_x11.png): placa completa en el lienzo 2D, Browser `Sources` con las 8 capas y sus recuentos (top 35, bottom 64, drill 88, mask-top 126, mask-bottom 169, outline 2, silk-top 152, silk-bottom 347), cinta `Home`, Inspector vacío. Coincide la geometría de la placa y el inventario de capas. | B6 (sin TCL Shell ni árbol Project/Properties); estética y pestaña `Toolpaths` en lugar de pestañas Project/Properties/NCC; el aspecto verde de máscara no se reproduce (camcraft dibuja la pila completa). |
| [`step1-ncc.png`](../../fixtures/e2e/goldens/step1-ncc.png) | `top.gbr` abierto antes de NCC, con la pestaña `NCC` lista y el toolbar `Cleaning` / `Isolation` / `NCC`. | [`step1-ncc.png`](../../fixtures/e2e/camcraft/step1-ncc.png): pestaña `Toolpaths` seleccionada, `Toolpaths 0`, `No toolpaths reported by cam_context.` | B1: el plan está conectado pero este tablero no tiene toolpaths que generar ni objeto NCC que dibujar. |
| [`02_shelltest.png`](../../fixtures/e2e/goldens/02_shelltest.png) | `top.gbr` abierto, comando `version` en la TCL Shell. | Sin captura dedicada: el estado es el de [`01_gerber_x11.png`](../../fixtures/e2e/camcraft/01_gerber_x11.png). | B6: no hay shell TCL ni intérprete de comandos en el workbench. |
| [`03_clearing_top.png`](../../fixtures/e2e/goldens/03_clearing_top.png) | `top_clear` (Geometry Object) seleccionado: Tools Table Ø0.135 mm, `Geometry Editor`, Plugins `Milling`/`Paint`/`NCC`, Transformations; trazados rojos de limpieza sobre el cobre verde. | [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png) + [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt): fila `top` seleccionada con su formulario (Role `Copper Top`, Side `Top`, Color `#c87533`, File `.../top.gbr`, Format `gerber`), `Layers` y `Origin` habilitados y `Generate plan` deshabilitado en la cinta `Home` (`— no toolpath to plan yet`). | B1: sin toolpaths no se genera el plan ni aparece la superposición de cortes; B3: los diálogos de Layers/Origin están conectados pero no se abren en este recorrido; no hay geometría roja, Tools Table ni editor de geometría. |
| [`04_clearing_top_plotted.png`](../../fixtures/e2e/goldens/04_clearing_top_plotted.png) | `top_clear` reploteado (`plot_all`) tras aplicar parámetros, con la misma geometría roja. | Sin captura dedicada: sin geometría que replotear, el estado más cercano es [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png). | B1: no existe el objeto `top_clear` ni el comando de reploteo de geometría. |
| [`05_cncjob_top.png`](../../fixtures/e2e/goldens/05_cncjob_top.png) | `top_cnc` (CNC Job Object): travelled distance 3275,3765 mm, estimated time 23,0 min, CNC Tools Table Ø0.135 mm, `G-Code Editor`, `Leveling`, `Save`, trazados rojos sobre cobre verde. | [`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png): `View → Code editor` abierto sobre el workbench; sin G-code y con el aviso `no toolpaths: the document holds no toolpath, so there is no program to emit`. | B1: no hay toolpaths ni CNC Job; B2 ya no bloquea la lectura de la biblioteca de herramientas. |
| [`06_geometry_edited_top.png`](../../fixtures/e2e/goldens/06_geometry_edited_top.png) | `top_clear` tras borrar artefactos en modo edición (`subtract_rectangle top_clear 154.98 -119.5 158.30 -108.4`, 563 paths). | Sin captura dedicada: [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png) es el estado máximo alcanzable (solo propiedades de capa). | B1: no hay geometría NCC ni editor de geometría para eliminar trazados. |
| [`07_top_cnc_3d.png`](../../fixtures/e2e/goldens/07_top_cnc_3d.png) | Paso a 3D del programa superior: vista 3D azul con trayectoria de fresado y estimación de tiempo. | [`07_top_cnc_3d.png`](../../fixtures/e2e/camcraft/07_top_cnc_3d.png): `View → 3D Area` (SimulationWindow), `270 triangles · 0.0 s`, `0 moves · 0 crashes · 0.0 s`, malla plana azul sin recorrido. | B4 (consecuencia de B1): `cam_simulation` no tiene `MoveStream` que simular. |
| [`08_frame_excellon.png`](../../fixtures/e2e/goldens/08_frame_excellon.png) | `frame` (Excellon Object): 4 taladros Ø0,3 mm añadidos con `add_drill`, Tools Table y puntos de alineación fuera del área de pistas. | Sin captura dedicada: el estado más cercano es [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png) (capa `drill` del KiCad, sin marco). | B5: no hay creación de Excellon `frame` ni taladros de alineación. |
| [`09_frame_drill_cnc.png`](../../fixtures/e2e/goldens/09_frame_drill_cnc.png) | `frame_cnc` (CNC Job): 4 taladros, Ø0,3 mm, Cut Z −1,7 mm, travelled distance 443,2961 mm, estimated time 52,0 s. | Sin captura dedicada: no se puede generar ningún CNC de taladro. | B5 + B1: no hay programa CNC para el marco de taladros. |
| [`10_bottom_clearing.png`](../../fixtures/e2e/goldens/10_bottom_clearing.png) | `bottom_clear` reflejado en X con el marco de 4 taladros y las rayas amarillas al origen `(0, 0)`; geometría roja densa sobre la cara inferior. | [`10_bottom_clearing.png`](../../fixtures/e2e/camcraft/10_bottom_clearing.png): se apagaron `copper_top`, `outline` y `silk_top` mediante los botones de ojo (`data-layer-visibility`) y queda visible el cobre inferior (azul) con `Home` abierta y `2-Sided` presente. Coincide la visibilidad selectiva de capas. | B5 + B1: el comando `2-Sided` no se ejecuta en este flujo, así que no hay geometría `bottom_clear` reflejada, ni marco de alineación ni rayas al origen. |
| [`11_drills.png`](../../fixtures/e2e/goldens/11_drills.png) | Proyecto completo en la pestaña NCC con `drill_04` seleccionado, tabla de herramientas del Excellon y consola ejecutando `cncjob drill_1_5_mill ...`. | [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png): capa `drill` visible y seleccionada en el Browser (`88 ent.`, Role `Drill`, Side `Both`, Color `#808080`, Format `excellon`); Inspector `From layer drill` con selectores `Operation`/`Tool` (`Choose...`) y `Create toolpath`. Coincide la identificación de la capa de taladros. | B5: el recorrido no crea taladrado por diámetro ni programas `drill_*_cnc`; B2 ya no produce `[object Object]`. |
| [`12_flow2_complete.png`](../../fixtures/e2e/goldens/12_flow2_complete.png) | `bottom_crc` (CNC Job): travelled distance 2294,2792 mm, estimated time 15,0 min, `drill_04` seleccionado en el árbol, trazados rojos/azules y rayas al origen. | [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png): estado final del recorrido, todas las capas restauradas (`Show all layers`), `Zoom fit`, `drill` seleccionado, cinta `Home` con `Generate plan` deshabilitado y `Layers`/`Origin` habilitados. | B1 + B5 + B6: sin CNC de cara inferior ni de taladros, sin guardado de proyecto, barra en `Unsaved changes`. |
| [`13_flow_final_state.png`](../../fixtures/e2e/goldens/13_flow_final_state.png) | Estado final: `bottom_crc` activo, `save_project flatcam_flow.FlatPrj`, log de exportación G-code en TCL Shell. | Sin captura dedicada: el cierre del recorrido es [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png). | B1 + B6: no hay plan que exportar ni flujo de guardado de proyecto. |
| [`menu-view.png`](../../fixtures/e2e/goldens/menu-view.png) | Barra de menú `File Edit Options View Objects Plugins Help` y toolbar con `Gerber`, `Excellon`, `NCC`, `Cutout`, `2-Sided`, `Panel`, `Film`, etc. sobre `top.gbr`. | [`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png): cinta `View` abierta (Zoom, Jump, Measure, Edit, Layers con `Show all layers`/`Hide all layers`/`Toggle browser`/`Toggle inspector`, Panels, Code, Simulation, Display, Capture) con el estado de solo-cobre-inferior del paso anterior. Coincide el rol de comandos de vista y paneles. | B3/B5: falta el acceso a operaciones CAM de la barra superior (2-Sided, Cutout, Isolation, NCC) y el menú clásico; hoy los comandos CAM viven en `Home`. |
| [`menu-alt.png`](../../fixtures/e2e/goldens/menu-alt.png) | Menú alternativo de FlatCAM. | Sin captura dedicada: no hay menú desplegable equivalente; la superficie de comandos es la cinta vista en [`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png). | B6: diferencia estructural de interfaz (barra de menú vs. cinta); sin impacto funcional frente a B1–B5. |

## Conclusión para el propietario

La carga del tablero y la inspección de capas ya funcionan y se parece al golden `01_gerber_x11.png`
en geometría y recuentos; **B2** está resuelta (lectura de `tools.sqlite` v3) y **B3** tiene `Layers`
y `Origin` conectados a sus diálogos y habilitados con documento abierto. **B1** tiene el backend de
plan y la superposición en el lienzo conectados, pero el tablero sembrado no tiene toolpaths, así
que `Generate plan` sigue deshabilitado (`— no toolpath to plan yet`), `Toolpaths` queda en 0,
`Code editor` no tiene G-code y `3D simulation` sigue en 0 movimientos. Hasta que el flujo autorice
toolpaths y **B4/B5/B6** se cierren, la comparación pixel a pixel de los pasos 03–13 seguirá siendo
contra una placa sin mecanizar.
