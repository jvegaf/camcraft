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
estado alcanzado y se anota la laguna.

## Lagunas ordenadas por lo que bloquean el flujo

1. **B1 · No existe generación de plan ni de geometría NCC (bloquea todo el flujo a partir del paso 3).**
   `Home → Generate plan` está deshabilitado con el motivo literal
   `— not available yet: the backend does not expose plan generation.` (recogido del atributo
   `title` en [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt);
   WebKit no dibuja el tooltip nativo en la captura). La pestaña `Toolpaths` del Browser queda en
   `Toolpaths 0` ([`step1-ncc.png`](../../fixtures/e2e/camcraft/step1-ncc.png)). Sin geometría de
   limpieza (`top_clear`, `bottom_clear`) no hay trazados rojos, ni CNC Job, ni G-code, ni malla 3D:
   los pasos 03–13 de FlatCAM no tienen equivalente funcional. **Arreglo:** exponer en el backend la
   generación del plan de mecanizado (limpieza de cobre con herramienta Ø0,135 mm, 60 % de
   superposición, método estándar), publicar los objetos NCC en `cam_context` y dibujarlos en el
   lienzo; habilitar `Generate plan` cuando haya un plan generable.

2. **B2 · Biblioteca de herramientas ilegible en este entorno (bloquea la creación de toolpaths incluso desde el Inspector).**
   Al seleccionar una capa, el Inspector ofrece `New toolpath / Create toolpath`, pero el selector
   de operación está vacío y muestra `The tool list is not available: [object Object]`; el editor de
   código reporta `tool_library_unreadable: tool library
   ~/.local/share/me.jvegaf.camcraft/camcraft/tools.sqlite cannot be used: it is at schema version 3
   and this build reads version 4; a library is never moved forward by reading it`
   ([`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png),
   [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png)). **Arreglo:** migración explícita
   o lectura compatible del esquema v3 de `tools.sqlite`, y formateo del error como mensaje legible
   en lugar de `[object Object]`.

3. **B3 · Árbol de capas y origen no conectados (bloquea la configuración de la placa).**
   `Home → Layers`: `— not available yet: the layer tree is not wired.`;
   `Home → Origin`: `— not available yet: the setup origin is not wired.`
   ([`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt)). El
   Browser sí lista las 8 fuentes con sus recuentos y permite activar/desactivar visibilidad y
   editar Role/Side/Color/Visible, pero no hay un árbol jerárquico de capas ni definición de origen
   para el marco de alineación a `(0, 0)`. **Arreglo:** conectar el árbol de capas al documento y
   exponer el ajuste de origen.

4. **B4 · Sin renderizado de toolpaths ni simulación con movimientos (bloquea la comparación visual 3D).**
   `View → Code editor` abre un panel sin G-code y `View → 3D Area` abre una malla plana azul de
   270 triángulos con `0 moves · 0 crashes · 0.0 s`
   ([`07_top_cnc_3d.png`](../../fixtures/e2e/camcraft/07_top_cnc_3d.png)), frente al recorrido 3D
   en azul de FlatCAM con tiempo estimado. **Arreglo:** alimentar `cam_program` y `cam_simulation`
   con el `MoveStream` producido por el plan (B1) y pintar el recorrido sobre la vista 3D.

5. **B5 · Sin taladrado, marco de 4 agujeros ni Excellon derivado (bloquea la cara inferior y los pasos 8–11).**
   El Browser muestra `drill` (`88 ent.`, formato `excellon`, Role `Drill`, Side `Both`) pero no hay
   tabla de herramientas por diámetro (`0,3 / 0,5 / 0,7 / 1 / 3 mm`), ni objeto `frame` de 4
   taladros simétricos, ni programas `drill_*_cnc`, ni operación de reflejo en X / 2-Sided, ni
   recorte de contorno con puentes.
   ([`10_bottom_clearing.png`](../../fixtures/e2e/camcraft/10_bottom_clearing.png),
   [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png),
   [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png)). **Arreglo:**
   exponer taladrado por diámetro, creación del marco de alineación, reflejo 2-Sided y recorte.

6. **B6 · Sin consola TCL ni guardado de proyecto en el recorrido (diferencia de interfaz y de trazabilidad).**
   FlatCAM registra cada comando en `TCL Shell` y guarda `flatcam_flow.FlatPrj`; camcraft no tiene
   consola equivalente y la barra de estado queda en `Unsaved changes`
   ([`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png)). **Arreglo:** dar
   acceso a la consola de comandos y al guardado del documento desde el workbench.

## Comparativa paso a paso

| Golden de FlatCAM | Qué muestra el reference | Qué muestra camcraft hoy (captura) | Laguna concreta a arreglar |
|---|---|---|---|
| [`01_gerber_x11.png`](../../fixtures/e2e/goldens/01_gerber_x11.png) | `top.gbr` abierto: cobre verde con pistas, rejilla milimetrada, árbol Project (`top.gbr`, `top.gbr_1`, `top.gbr_2`, `Excellon`, `Geometry`, `CNC Job`, `Document`), TCL Shell con `[SUCCESS]: Opened .../top.gbr`. | [`01_gerber_x11.png`](../../fixtures/e2e/camcraft/01_gerber_x11.png): placa completa en el lienzo 2D, Browser `Sources` con las 8 capas y sus recuentos (top 35, bottom 64, drill 88, mask-top 126, mask-bottom 169, outline 2, silk-top 152, silk-bottom 347), cinta `Home`, Inspector vacío. Coincide la geometría de la placa y el inventario de capas. | B6 (sin TCL Shell ni árbol Project/Properties); estética y pestaña `Toolpaths` en lugar de pestañas Project/Properties/NCC; el aspecto verde de máscara no se reproduce (camcraft dibuja la pila completa). |
| [`step1-ncc.png`](../../fixtures/e2e/goldens/step1-ncc.png) | `top.gbr` abierto antes de NCC, con la pestaña `NCC` lista y el toolbar `Cleaning` / `Isolation` / `NCC`. | [`step1-ncc.png`](../../fixtures/e2e/camcraft/step1-ncc.png): pestaña `Toolpaths` seleccionada, `Toolpaths 0`, `No toolpaths reported by cam_context.` | B1: no hay herramienta de limpieza de cobre ni objeto NCC. |
| [`02_shelltest.png`](../../fixtures/e2e/goldens/02_shelltest.png) | `top.gbr` abierto, comando `version` en la TCL Shell. | Sin captura dedicada: el estado es el de [`01_gerber_x11.png`](../../fixtures/e2e/camcraft/01_gerber_x11.png). | B6: no hay shell TCL ni intérprete de comandos en el workbench. |
| [`03_clearing_top.png`](../../fixtures/e2e/goldens/03_clearing_top.png) | `top_clear` (Geometry Object) seleccionado: Tools Table Ø0.135 mm, `Geometry Editor`, Plugins `Milling`/`Paint`/`NCC`, Transformations; trazados rojos de limpieza sobre el cobre verde. | [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png) + [`03_clearing_top_reason.txt`](../../fixtures/e2e/camcraft/03_clearing_top_reason.txt): fila `top` seleccionada con su formulario (Role `Copper Top`, Side `Top`, Color `#c87533`, File `.../top.gbr`, Format `gerber`) y `Generate plan` deshabilitado en la cinta `Home`. | B1, B3: Generate plan deshabilitado («the backend does not expose plan generation»), Layers y Origin deshabilitados; no hay geometría roja, Tools Table ni editor de geometría. |
| [`04_clearing_top_plotted.png`](../../fixtures/e2e/goldens/04_clearing_top_plotted.png) | `top_clear` reploteado (`plot_all`) tras aplicar parámetros, con la misma geometría roja. | Sin captura dedicada: sin geometría que replotear, el estado más cercano es [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png). | B1: no existe el objeto `top_clear` ni el comando de reploteo de geometría. |
| [`05_cncjob_top.png`](../../fixtures/e2e/goldens/05_cncjob_top.png) | `top_cnc` (CNC Job Object): travelled distance 3275,3765 mm, estimated time 23,0 min, CNC Tools Table Ø0.135 mm, `G-Code Editor`, `Leveling`, `Save`, trazados rojos sobre cobre verde. | [`05_cncjob_top.png`](../../fixtures/e2e/camcraft/05_cncjob_top.png): `View → Code editor` abierto sobre el workbench; sin G-code y con el rechazo `tool_library_unreadable` (esquema v3 frente a v4). | B1 + B2: no hay CNC Job ni G-code; además la biblioteca de herramientas es ilegible, lo que impide incluso crear un toolpath desde el Inspector. |
| [`06_geometry_edited_top.png`](../../fixtures/e2e/goldens/06_geometry_edited_top.png) | `top_clear` tras borrar artefactos en modo edición (`subtract_rectangle top_clear 154.98 -119.5 158.30 -108.4`, 563 paths). | Sin captura dedicada: [`03_clearing_top.png`](../../fixtures/e2e/camcraft/03_clearing_top.png) es el estado máximo alcanzable (solo propiedades de capa). | B1: no hay geometría NCC ni editor de geometría para eliminar trazados. |
| [`07_top_cnc_3d.png`](../../fixtures/e2e/goldens/07_top_cnc_3d.png) | Paso a 3D del programa superior: vista 3D azul con trayectoria de fresado y estimación de tiempo. | [`07_top_cnc_3d.png`](../../fixtures/e2e/camcraft/07_top_cnc_3d.png): `View → 3D Area` (SimulationWindow), `270 triangles · 0.0 s`, `0 moves · 0 crashes · 0.0 s`, malla plana azul sin recorrido. | B4 (consecuencia de B1): `cam_simulation` no tiene `MoveStream` que simular. |
| [`08_frame_excellon.png`](../../fixtures/e2e/goldens/08_frame_excellon.png) | `frame` (Excellon Object): 4 taladros Ø0,3 mm añadidos con `add_drill`, Tools Table y puntos de alineación fuera del área de pistas. | Sin captura dedicada: el estado más cercano es [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png) (capa `drill` del KiCad, sin marco). | B5: no hay creación de Excellon `frame` ni taladros de alineación. |
| [`09_frame_drill_cnc.png`](../../fixtures/e2e/goldens/09_frame_drill_cnc.png) | `frame_cnc` (CNC Job): 4 taladros, Ø0,3 mm, Cut Z −1,7 mm, travelled distance 443,2961 mm, estimated time 52,0 s. | Sin captura dedicada: no se puede generar ningún CNC de taladro. | B5 + B1: no hay programa CNC para el marco de taladros. |
| [`10_bottom_clearing.png`](../../fixtures/e2e/goldens/10_bottom_clearing.png) | `bottom_clear` reflejado en X con el marco de 4 taladros y las rayas amarillas al origen `(0, 0)`; geometría roja densa sobre la cara inferior. | [`10_bottom_clearing.png`](../../fixtures/e2e/camcraft/10_bottom_clearing.png): se apagaron `copper_top`, `outline` y `silk_top` mediante los botones de ojo (`data-layer-visibility`) y queda visible el cobre inferior (azul) con `Home` abierta. Coincide la visibilidad selectiva de capas. | B5 + B1: no hay reflejo 2-Sided, ni geometría `bottom_clear`, ni marco de alineación ni rayas al origen. |
| [`11_drills.png`](../../fixtures/e2e/goldens/11_drills.png) | Proyecto completo en la pestaña NCC con `drill_04` seleccionado, tabla de herramientas del Excellon y consola ejecutando `cncjob drill_1_5_mill ...`. | [`11_drills.png`](../../fixtures/e2e/camcraft/11_drills.png): capa `drill` visible y seleccionada en el Browser (`88 ent.`, Role `Drill`, Side `Both`, Color `#808080`, Format `excellon`); Inspector `From layer drill` con `Create toolpath` inutilizable (`The tool list is not available: [object Object]`). Coincide la identificación de la capa de taladros. | B2 + B5: sin taladrado por diámetro ni programas `drill_*_cnc`; la lista de herramientas falla por el esquema v3/v4. |
| [`12_flow2_complete.png`](../../fixtures/e2e/goldens/12_flow2_complete.png) | `bottom_crc` (CNC Job): travelled distance 2294,2792 mm, estimated time 15,0 min, `drill_04` seleccionado en el árbol, trazados rojos/azules y rayas al origen. | [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png): estado final del recorrido, todas las capas restauradas (`Show all layers`), `Zoom fit`, `drill` seleccionado, cinta `Home` con `Generate plan` deshabilitado. | B1 + B5 + B6: sin CNC de cara inferior ni de taladros, sin guardado de proyecto, barra en `Unsaved changes`. |
| [`13_flow_final_state.png`](../../fixtures/e2e/goldens/13_flow_final_state.png) | Estado final: `bottom_crc` activo, `save_project flatcam_flow.FlatPrj`, log de exportación G-code en TCL Shell. | Sin captura dedicada: el cierre del recorrido es [`12_flow2_complete.png`](../../fixtures/e2e/camcraft/12_flow2_complete.png). | B1 + B6: no hay plan que exportar ni flujo de guardado de proyecto. |
| [`menu-view.png`](../../fixtures/e2e/goldens/menu-view.png) | Barra de menú `File Edit Options View Objects Plugins Help` y toolbar con `Gerber`, `Excellon`, `NCC`, `Cutout`, `2-Sided`, `Panel`, `Film`, etc. sobre `top.gbr`. | [`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png): cinta `View` abierta (Zoom, Jump, Measure, Edit, Layers, Panels, Code, Simulation, Display, Capture) con el estado de solo-cobre-inferior del paso anterior. Coincide el rol de comandos de vista y paneles. | B3: falta el acceso a operaciones CAM de la barra superior (2-Sided, Cutout, Isolation, NCC) y el menú clásico; hoy los comandos CAM viven en `Home`, con `Layers`/`Origin`/`Generate plan` deshabilitados. |
| [`menu-alt.png`](../../fixtures/e2e/goldens/menu-alt.png) | Menú alternativo de FlatCAM. | Sin captura dedicada: no hay menú desplegable equivalente; la superficie de comandos es la cinta vista en [`menu-view.png`](../../fixtures/e2e/camcraft/menu-view.png). | B6: diferencia estructural de interfaz (barra de menú vs. cinta); sin impacto funcional frente a B1–B5. |

## Conclusión para el propietario

La carga del tablero y la inspección de capas ya funcionan y se parece al golden `01_gerber_x11.png`
en geometría y recuentos; el resto del recorrido de FlatCAM está bloqueado en cascada por **B1**
(backend sin generación de plan), agravado por **B2** (biblioteca de herramientas v3 frente a v4 en
esta máquina) y **B3** (árbol de capas y origen sin conectar). Mientras B1 no se resuelva,
`Toolpaths` seguirá en 0, `Code editor` no tendrá G-code y `3D simulation` seguirá en 0 movimientos:
cualquier comparación pixel a pixel de los pasos 03–13 será una comparación contra una placa sin
mecanizar.
