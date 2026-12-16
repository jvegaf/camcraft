---
title: Glosario
owner: TBD
sources:
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/crates/cam-move/src/lib.rs
  - src-tauri/crates/cam-ops/src/params.rs
  - src-tauri/crates/cam-post/src/lib.rs
  - src-tauri/crates/cam-sim/src/heightfield.rs
  - src-tauri/crates/cam-store/src/document.rs
  - src-tauri/crates/cam-store/src/tools.rs
  - src-tauri/crates/cam-store/src/tool_file.rs
  - src-tauri/crates/cam-store/src/tool_edit.rs
  - src-tauri/src/board_geometry.rs
  - src-tauri/src/lib.rs
  - src/lib/components/organisms/ToolLibraryWindow.svelte
  - src/lib/components/organisms/ToolLibraryPreview.svelte
  - src/lib/components/organisms/BoardCanvas.svelte
  - src/lib/components/organisms/boardView.ts
  - src/lib/components/workbench/workbench.svelte.ts
verified: 0c19419
status: current
---

# Glosario

El vocabulario que usan el código y los documentos de `docs/features/`. Cada fila da el significado
exacto tal como lo fija su fuente; el resto de los documentos enlaza aquí en vez de redefinir.

## El documento y su geometría

| Término | Significado exacto | No confundir con | Fuente |
|---|---|---|---|
| documento | `Document`: etiqueta de esquema, `board`, `layers`, `toolpaths`, `tools_ref`, `postp`, `nesting` y `exc_areas`; es lo único que se guarda y se valida | El archivo `.cmc`, que es su contenedor | `src-tauri/crates/cam-model/src/lib.rs:598-622` |
| capa (layer) | `Layer`: grupo de geometría con nombre propio, rol, lado y color, con un `id` estable que los toolpaths referencian | Entidad, que es la geometría concreta dentro de la capa | `src-tauri/crates/cam-model/src/lib.rs:288-308` |
| rol de capa | `LayerRole`: qué representa la capa en la placa — `copper_top`, `copper_bottom`, `mask`, `silk`, `outline`, `drill`, `keepout` | El lado (`Side`), que dice si la capa es de arriba o de abajo | `src-tauri/crates/cam-model/src/lib.rs:177-193` |
| entidad | `Entity`, con `id` único en el documento y un `EntityKind`: `contour` (cadena de rectas y arcos), `drill` (centro y diámetro), `slot` (extremos y ancho) | Una capa, que agrupa entidades | `src-tauri/crates/cam-model/src/lib.rs:329-365` |
| procedencia | `Provenance`: archivo, formato, fecha y hash del dato de origen; los cuatro son opcionales y `is_empty` cuando ninguno lo está | El `id`, que es identidad estable y no linaje | `src-tauri/crates/cam-model/src/lib.rs:259-279` |
| visibilidad de capa | `Layer::visible`: booleano del **documento**, no de la interfaz; lo cambia el comando `layer_set_visible` como un paso de historial y la geometría no se toca | Un estado solo de la interfaz: la bandera vive en el documento y se guarda con él; la vista 2D se limita a no dibujar las capas ocultas, que siguen en el documento y en sus límites | `src-tauri/crates/cam-model/src/lib.rs:303`; `src-tauri/src/lib.rs:1303`; [estados del documento](features/document-workspace/states.md) |

## Herramientas y corte

| Término | Significado exacto | No confundir con | Fuente |
|---|---|---|---|
| herramienta (tool) | Una pieza de la biblioteca: geometría de corte (diámetro, ángulo, filos, longitudes) más sus datos de corte por material y máquina | El `toolpath`, que la usa pero no la define | `src-tauri/crates/cam-store/src/tools.rs:273-330` |
| biblioteca de herramientas | La base SQLite `tools.sqlite` con siete tablas en v1-v2 y una migración v3 que añade dos columnas a `tool_geometry`; las migraciones van solo hacia adelante y abrir para escribir es lo único que migra | El archivo JSON de biblioteca (`campilot-tool-library`), que es otro formato | `src-tauri/crates/cam-store/src/tools.rs:39-127`, `:456-500` |
| datos de corte | `CuttingData`: avance, avance de penetración, husillo, `stepdown` y `stepover` de una herramienta en un material y una máquina; avance, penetración y husillo son `Option` a propósito | Los parámetros de la operación, que viven en el `Toolpath` | `src-tauri/crates/cam-store/src/tools.rs:273-330` | <!-- citations-check: no-symbol -->
| diámetro de herramienta | `diameter`: el diámetro de corte en milímetros, `> 0` para una herramienta válida | `shank_diameter` (mango) y `flat_diameter` (plano de la punta) | `src-tauri/crates/cam-store/src/tools.rs`; `docs/features/tool-library/data.md` |
| v-bit | Herramienta de punta cónica que se reconoce por `included_angle` (`> 0` y `< 180`) con un `flat_diameter`; en el archivo de biblioteca su tipo va como el *slug* `v-bit` | Fresa plana (`flat-end-mill`) o de nariz esférica | `src-tauri/crates/cam-store/src/tools.rs:217`; `docs/features/tool-library/data.md` |
| avance (feed) | `feed_rate`: la velocidad de corte horizontal en mm/min, que es el número que va a la palabra `F` | `plunge_rate`, que es el descenso | `src-tauri/crates/cam-move/src/lib.rs:215`; `docs/features/tool-library/data.md` |
| plunge | `plunge_rate`: la velocidad de penetración vertical en mm/min, con que la herramienta entra en el material | `peck`, que es cuánto baja por arranque | `src-tauri/crates/cam-move/src/lib.rs:217` |
| peck | `peck_depth`: la profundidad que se quita por arranque en un taladro; `0` significa una sola pasada | `cut_depth`, que es la profundidad total bajo la superficie | `src-tauri/crates/cam-model/src/lib.rs:534-541` |
| retracción | `RetractMode`: subir a la `safe_z` del job (`Full`) o una cantidad fija sobre el fondo del arranque (`Amount`) | La altura segura del `MoveStream`, que es la referencia que `Full` usa | `src-tauri/crates/cam-ops/src/params.rs:44-53` |
| tipo de herramienta | `ToolKind`: el vocabulario cerrado de tipos; cada uno tiene un código almacenado y un *slug* de archivo (`ToolKind::slug`), y `tool_kinds` publica ambos para el selector de tipo | El nombre libre de la herramienta, que es su identidad para una persona | `src-tauri/crates/cam-store/src/tools.rs:148`, `:248`; `src-tauri/src/lib.rs:1689` |
| archivo de biblioteca de herramientas | El JSON que exporta e importa la biblioteca: `format: "campilot-tool-library"`, `version: 1`, una herramienta por objeto con el `kind` como *slug* y cada longitud en milímetros; no lleva notas ni atributos libres | La biblioteca misma, que es `tools.sqlite`; el archivo es una copia y su importación puede reemplazarla | `src-tauri/crates/cam-store/src/tool_file.rs:26-29`, `:122`, `:136`; [biblioteca de herramientas](features/tool-library/data.md) |
| silueta | La forma de la zona de corte de una herramienta tal como la dibuja la vista previa, derivada del tipo y de los números del *payload*; lo que el *payload* no puede dar se declara aparte en la propia silueta | El dibujo 2D del tablero, que es geometría del documento | `src/lib/components/organisms/ToolLibraryPreview.svelte:77`, `:318`; [biblioteca de herramientas](features/tool-library/README.md) |

## Toolpaths y operaciones

| Término | Significado exacto | No confundir con | Fuente |
|---|---|---|---|
| toolpath | `Toolpath`: una operación con sus parámetros, atada a `entity_ids` y a una herramienta (`tool_id` autoritativo, `tool_number` para el programa) | La ruta que la máquina recorre, que se calcula al generar | `src-tauri/crates/cam-model/src/lib.rs:580-596` |
| operación | `Operation`: la variante etiquetada por dentro que decide la estrategia — `isolation`, `non_copper_clear`, `cutout`, `paint`, `drilling`, `panelize` | Los parámetros de cada operación, que son su carga | `src-tauri/crates/cam-model/src/lib.rs:768-784` |
| isolation | `Isolation`: rutear pasadas de aislamiento alrededor de las pistas de cobre, con `passes`, `overlap`, `direction`, `kind`, `cut_depth`, `pass_depth` (0 = una sola pasada), `target_width` (el ancho que una punta en V corta en superficie; `None` conserva el `cut_depth` nominal) y `keep_pours` | NCC, que despeja el área entera | `src-tauri/crates/cam-model/src/lib.rs:566-587` |
| NCC / non-copper clear | `NonCopperClear`: despejar las áreas sin cobre del tablero, con `margin`, `method`, `connect`, `contour`, `direction` (`Conventional` invierte cada contorno del relleno), `copper_offset` y `rest` (despejar sólo lo que pases previos de la misma capa dejaron) | Isolation, que solo separa el cobre | `src-tauri/crates/cam-model/src/lib.rs:591-616`; `src-tauri/crates/cam-app/src/ncc.rs` |
| cutout | `Cutout`: cortar la placa del stock siguiendo el contorno, con `margin`, `tabs`, `tab_kind`, `pass_depth`, `cut_depth`, `cut_interiors`, `extracut_length` (tramo extra hasta el punto de cierre) y los números del mouse-bite `mouse_bite_diameter` (0,8 mm) y `mouse_bite_pitch` (1,6 mm) | Taladro, que quita agujeros | `src-tauri/crates/cam-model/src/lib.rs:661-696` |
| drilling | `Drilling`: taladrar agujeros con `cut_depth`, `peck_depth` y `dwell` (permanencia en el fondo, en segundos), y `slot_mode` (`Drill`, un golpe en el punto medio de la ranura, o `Trajectory`, recorrerla a lo largo) | El `peck`, que es una parte de este | `src-tauri/crates/cam-model/src/lib.rs:736-749` |
| paint | `Paint`: fresar un patrón de máscara de soldadura, con `overlap`, `offset`, `method`, `connect`, `contour` y `cut_depth` | `cutout`, que separa la placa | `src-tauri/crates/cam-model/src/lib.rs:698-707` |
| panelize | `Panelize`: acomodar varias copias del tablero en un panel, con `rows`, `columns`, `spacing_x`, `spacing_y` y los topes `constrain_x`/`constrain_y` | Nesting, que es otra sección del documento | `src-tauri/crates/cam-model/src/lib.rs:751-766` |
| setup del programa | `ProgramSetup`: los parámetros de nivel programa que el documento declara — `safe_z` (clearance de rápidos y retracts, 5,0 mm), `dwell` (pausa `G4` de arranque, en segundos), `end_xy`/`end_z` (aparcamiento final), `spindle` (CW emite `M3`, CCW `M4`) y `optimize_order` (reordenar por cercanía de viaje) — cada uno con el default que conserva los bytes de un documento que no lo declara | La parametría de cada operación, que es otra cosa | `src-tauri/crates/cam-model/src/lib.rs:174-222` |

## Salida y simulación

| Término | Significado exacto | No confundir con | Fuente |
|---|---|---|---|
| MoveStream | El programa antes del dialecto: `segments` en orden, `safe_z` de la máquina y `home` en XY; cada `Segment` lleva herramienta, avance, penetración, husillo y sus `Move` | El texto G-code, que sale del emisor | `src-tauri/crates/cam-move/src/lib.rs:204-234` |
| `.cmc` | La extensión del documento: un ZIP con una entrada `document.json` (y las entradas que este build no interpreta); esquema `camcraft/document@1` | El `.pp`, que es texto de post-proceso | `src-tauri/crates/cam-store/src/document.rs:1-13`; `src-tauri/crates/cam-model/src/lib.rs:27` |
| `.pp` | El dialecto de post-proceso, en texto plano: trece directivas y veinte bloques que el parser y el emisor conocen; un post-procesador es dato, nunca código | El G-code emitido, que es su salida | `src-tauri/crates/cam-post/src/lib.rs:1-20` |
| heightfield | `Heightfield`: el stock como un campo de alturas de superficie en milímetros y Z de máquina — la cara superior es `0`, una celda cortada es negativa, el fondo es `-espesor` | La malla de dibujo, que se deriva de él | `src-tauri/crates/cam-sim/src/heightfield.rs:1-5` |

## Interfaz

| Término | Significado exacto | No confundir con | Fuente |
|---|---|---|---|
| ventana de biblioteca de herramientas | El panel modal de la biblioteca, dibujado por `ToolLibraryWindow` dentro de la página del banco de trabajo (capa `position: fixed`), montado una sola vez en el layout raíz y abierto por el estado `toolLibraryOpen` | Una ventana del sistema operativo: es la misma ventana `main` de Tauri, no un webview nuevo | `src/lib/components/organisms/ToolLibraryWindow.svelte`; `src/lib/components/workbench/workbench.svelte.ts:309`; `src/routes/+layout.svelte:24`; [biblioteca de herramientas](features/tool-library/README.md) |
| vista 2D del tablero | `BoardCanvas` sobre `Canvas2D`: pinta el `BoardGeometryDto` que publica el comando `board_geometry` (`cam-board-geometry@1`), con todas las coordenadas calculadas por `boardView.ts` | El modelo del documento, que es quien guarda la geometría; la vista no calcula geometría propia | `src/lib/components/organisms/BoardCanvas.svelte`; `src/lib/components/organisms/boardView.ts:1`; `src-tauri/src/board_geometry.rs:97`, `:106`; [documento y espacio de trabajo](features/document-workspace/README.md) |

## Ver también

[Mapa de la documentación](README.md) · [Documento y modelo](features/document-workspace/data.md) ·
[Esquema de la biblioteca](features/tool-library/data.md) ·
[Generación y post-proceso](features/toolpath-generation-post/README.md) ·
[Simulación](features/simulation-preview/README.md)
