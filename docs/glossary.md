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
verified: 4b193bf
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
| procedencia | `Provenance`: archivo, formato, fecha y hash del dato de origen; los cuatro son opcionales y `is_empty` cuando ninguno lo está | El `id`, que es identidad estable y no linaje | `src-tauri/crates/cam-model/src/lib.rs:257-279` |

## Herramientas y corte

| Término | Significado exacto | No confundir con | Fuente |
|---|---|---|---|
| herramienta (tool) | Una pieza de la biblioteca: geometría de corte (diámetro, ángulo, filos, longitudes) más sus datos de corte por material y máquina | El `toolpath`, que la usa pero no la define | `src-tauri/crates/cam-store/src/tools.rs:273-330` |
| biblioteca de herramientas | La base SQLite `tools.sqlite` con ocho tablas y migraciones solo hacia adelante (v1-v3); se lee en modo solo lectura o se abre para escribir, que es lo único que migra | El archivo JSON de biblioteca (`campilot-tool-library`), que es otro formato | `src-tauri/crates/cam-store/src/tools.rs:39-127`, `:456-500` |
| datos de corte | `CuttingData`: avance, avance de penetración, husillo, `stepdown` y `stepover` de una herramienta en un material y una máquina; avance, penetración y husillo son `Option` a propósito | Los parámetros de la operación, que viven en el `Toolpath` | `src-tauri/crates/cam-store/src/tools.rs:273-330` |
| diámetro de herramienta | `diameter`: el diámetro de corte en milímetros, `> 0` para una herramienta válida | `shank_diameter` (mango) y `flat_diameter` (plano de la punta) | `src-tauri/crates/cam-store/src/tools.rs`; `docs/features/tool-library/data.md` |
| v-bit | Herramienta de punta cónica que se reconoce por `included_angle` (`> 0` y `< 180`) con un `flat_diameter`; en el archivo de biblioteca su tipo va como el *slug* `v-bit` | Fresa plana (`flat-end-mill`) o de nariz esférica | `src-tauri/crates/cam-store/src/tools.rs:217`; `docs/features/tool-library/data.md` |
| avance (feed) | `feed_rate`: la velocidad de corte horizontal en mm/min, que es el número que va a la palabra `F` | `plunge_rate`, que es el descenso | `src-tauri/crates/cam-move/src/lib.rs:215`; `docs/features/tool-library/data.md` |
| plunge | `plunge_rate`: la velocidad de penetración vertical en mm/min, con que la herramienta entra en el material | `peck`, que es cuánto baja por arranque | `src-tauri/crates/cam-move/src/lib.rs:217` |
| peck | `peck_depth`: la profundidad que se quita por arranque en un taladro; `0` significa una sola pasada | `cut_depth`, que es la profundidad total bajo la superficie | `src-tauri/crates/cam-model/src/lib.rs:534-541` |
| retracción | `RetractMode`: subir a la `safe_z` del job (`Full`) o una cantidad fija sobre el fondo del arranque (`Amount`) | La altura segura del `MoveStream`, que es la referencia que `Full` usa | `src-tauri/crates/cam-ops/src/params.rs:44-53` |

## Toolpaths y operaciones

| Término | Significado exacto | No confundir con | Fuente |
|---|---|---|---|
| toolpath | `Toolpath`: una operación con sus parámetros, atada a `entity_ids` y a una herramienta (`tool_id` autoritativo, `tool_number` para el programa) | La ruta que la máquina recorre, que se calcula al generar | `src-tauri/crates/cam-model/src/lib.rs:580-596` |
| operación | `Operation`: la variante etiquetada por dentro que decide la estrategia — `isolation`, `non_copper_clear`, `cutout`, `paint`, `drilling`, `panelize` | Los parámetros de cada operación, que son su carga | `src-tauri/crates/cam-model/src/lib.rs:561-576` |
| isolation | `Isolation`: rutear pasadas de aislamiento alrededor de las pistas de cobre, con `passes`, `overlap`, `direction`, `kind`, `cut_depth` y `keep_pours` | NCC, que despeja el área entera | `src-tauri/crates/cam-model/src/lib.rs:461-475` |
| NCC / non-copper clear | `NonCopperClear`: despejar las áreas sin cobre del tablero, con `margin`, `method`, `connect`, `contour` y `copper_offset` | Isolation, que solo separa el cobre | `src-tauri/crates/cam-model/src/lib.rs:479-492`; `src-tauri/crates/cam-app/src/ncc.rs` |
| cutout | `Cutout`: cortar la placa del stock siguiendo el contorno, con `margin`, `tabs`, `tab_kind`, `pass_depth`, `cut_depth` y `cut_interiors` | Taladro, que quita agujeros | `src-tauri/crates/cam-model/src/lib.rs:500-513` |
| drilling | `Drilling`: taladrar agujeros con `cut_depth`, `peck_depth` y `dwell` (permanencia en el fondo, en segundos) | El `peck`, que es una parte de este | `src-tauri/crates/cam-model/src/lib.rs:534-541` |
| paint | `Paint`: fresar un patrón de máscara de soldadura, con `overlap`, `offset`, `method`, `connect`, `contour` y `cut_depth` | `cutout`, que separa la placa | `src-tauri/crates/cam-model/src/lib.rs:517-530` |
| panelize | `Panelize`: acomodar varias copias del tablero en un panel, con `rows`, `columns`, `spacing_x`, `spacing_y` y los topes `constrain_x`/`constrain_y` | Nesting, que es otra sección del documento | `src-tauri/crates/cam-model/src/lib.rs:545-558` |

## Salida y simulación

| Término | Significado exacto | No confundir con | Fuente |
|---|---|---|---|
| MoveStream | El programa antes del dialecto: `segments` en orden, `safe_z` de la máquina y `home` en XY; cada `Segment` lleva herramienta, avance, penetración, husillo y sus `Move` | El texto G-code, que sale del emisor | `src-tauri/crates/cam-move/src/lib.rs:204-234` |
| `.cmc` | La extensión del documento: un ZIP con una entrada `document.json` (y las entradas que este build no interpreta); esquema `camcraft/document@1` | El `.pp`, que es texto de post-proceso | `src-tauri/crates/cam-store/src/document.rs:1-13`; `src-tauri/crates/cam-model/src/lib.rs:27` |
| `.pp` | El dialecto de post-proceso, en texto plano: trece directivas y veinte bloques que el parser y el emisor conocen; un post-procesador es dato, nunca código | El G-code emitido, que es su salida | `src-tauri/crates/cam-post/src/lib.rs:1-20` |
| heightfield | `Heightfield`: el stock como un campo de alturas de superficie en milímetros y Z de máquina — la cara superior es `0`, una celda cortada es negativa, el fondo es `-espesor` | La malla de dibujo, que se deriva de él | `src-tauri/crates/cam-sim/src/heightfield.rs:1-5` |

## Ver también

[Mapa de la documentación](README.md) · [Documento y modelo](features/document-workspace/data.md) ·
[Esquema de la biblioteca](features/tool-library/data.md) ·
[Generación y post-proceso](features/toolpath-generation-post/README.md) ·
[Simulación](features/simulation-preview/README.md)
