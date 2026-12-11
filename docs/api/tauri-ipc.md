---
title: Contrato de IPC de Tauri
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/src/program.rs
  - src-tauri/src/board_geometry.rs
verified: 0c19419
status: current
---

# Contrato de IPC de Tauri

> **Documento mantenido a mano.** No lo genera ninguna herramienta: no hay OpenAPI, AsyncAPI ni
> esquema de IPC que generar. Su fuente real es el registro de handlers de
> `src-tauri/src/lib.rs:invoke_handler` (líneas 2264-2304) y el cuerpo de cada `#[tauri::command]`
> con los DTO que declara. Si el registro cambia y este documento no, este documento está obsoleto.

## Cómo se publica una respuesta

Cada comando devuelve `Result<T, CommandErrorDto>` —salvo `tool_kinds`, que devuelve el valor
directo (`src-tauri/src/lib.rs:tool_kinds`)— y vive en un `invoke_handler` único
(`src-tauri/src/lib.rs:2264`, `:invoke_handler`), compartido por la aplicación y por las pruebas que
invocan los comandos por IPC (`src-tauri/src/lib.rs:invoke_handler`; el arnés de prueba está en
`src-tauri/src/lib.rs:toolpath_app`, línea 6136). Un `Ok` llega al frontend como el valor de `T`; un
`Err` rechaza la promesa con el objeto serializado de `CommandErrorDto`:

```json
{ "code": "document_save_failed", "message": "…" }
```

`CommandErrorDto` se define en `src-tauri/src/lib.rs:CommandErrorDto` (`code: String`, `message:
String`, `#[serde(rename_all = "camelCase")]`). El código es estable y el mensaje es la
frase propia del crate que rechazó la operación, sin parafrasear (por ejemplo
`src-tauri/src/lib.rs:authoring_error`, `:geometry_error`).

Los DTO de entrada y salida usan `#[serde(rename_all = "camelCase")]`. Los DTO de entrada que
declaran además `deny_unknown_fields` son `AddToolpathRequestDto`, `SetToolpathSelectionRequestDto`,
`GeometryMoveRequestDto`, `GeometryDeleteRequestDto`, `GeometryCombineRequestDto`,
`GeometrySubtractRequestDto`, `GeometryJoinRequestDto`, `GeometryTrimRequestDto`,
`ToolSaveRequest`, `ToolCreateRequest`, `ToolDuplicateRequest`, `ToolImportRequest`,
`ToolExportRequest` (`src-tauri/src/lib.rs:436`, `:471`, `:485`, `:497`, `:505`, `:517`, `:531`,
`:541`, `:1707`, `:1751`, `:1759`, `:1998`, `:2010`) y `program::ProgramRequest` /
`program::ProgramWriteRequest` (`src-tauri/src/program.rs:32`, `:54`): una clave de más se rechaza
en vez de ignorarse. `SettingsDto` es entrada de `update_settings` y **no** declara
`deny_unknown_fields` (`src-tauri/src/lib.rs:SettingsDto`), así que ahí una clave desconocida se
ignora.

Los nombres de argumento de las tablas son los de la firma Rust. Tauri los publica en camelCase al
frontend: la vista envía `layerId` (`src/lib/components/workbench/workbench.svelte.ts:541`) contra
el parámetro `layer_id` de `src-tauri/src/lib.rs:layer_set_visible`. El estado compartido
(`State<'_, AppRuntime>`) lo inyecta Tauri: no es un argumento del frontend, y los comandos que no
lo declaran (`tool_kinds`, `tool_library_import_peek`) no tocan ese estado ni pueden responder
`state_poisoned`.

Todos los comandos que tocan el estado comparten el código `state_poisoned` cuando el `Mutex`
interno quedó envenenado (`src-tauri/src/lib.rs:33`, `:CommandErrorDto::state_poisoned`).

## Documento y archivos

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `document_status` | — | `DocumentStatusDto` | `state_poisoned` | `src-tauri/src/lib.rs:document_status` |
| `new_document` | — | `DocumentStatusDto` | `state_poisoned` | `src-tauri/src/lib.rs:new_document` |
| `open_document` | `path: String` | `DocumentStatusDto` | `document_open_failed`, `state_poisoned` | `src-tauri/src/lib.rs:open_document` |
| `open_board_sources` | `path: String` | `BoardSourcesDto` | `board_sources_import_failed`, `state_poisoned` | `src-tauri/src/lib.rs:open_board_sources` |
| `save_document` | `path: Option<String>` | `DocumentStatusDto` | `document_path_missing`, `document_save_failed`, `state_poisoned` | `src-tauri/src/lib.rs:save_document` |
| `list_recents` | — | `Vec<RecentProjectDto>` | `state_poisoned` | `src-tauri/src/lib.rs:list_recents` |
| `get_settings` | — | `SettingsDto` | `state_poisoned` | `src-tauri/src/lib.rs:get_settings` |
| `update_settings` | `settings: SettingsDto` | `SettingsDto` | `settings_dir_failed`, `settings_serialize_failed`, `settings_write_failed`, `settings_rename_failed`, `state_poisoned` | `src-tauri/src/lib.rs:update_settings` |

Forma de las respuestas (`src-tauri/src/lib.rs`):

| DTO | Campos | Línea |
|---|---|---|
| `DocumentStatusDto` | `schema` (`"cam-document-status@1"`), `documentSchema`, `dirty`, `path`, `layerCount`, `toolpathCount`, `boardWidthMm`, `boardHeightMm`, `boardThicknessMm` | 152 |
| `BoardSourcesDto` | `schema` (`"cam-board-sources@1"`), `document`, `importedCount`, `unrecognizedCount`, `warningCount` | 171 |
| `RecentProjectDto` | `name`, `path`, `lastOpened` | 42 |
| `SettingsDto` | `theme`, `postProcessorPath` (`null` mientras no se haya elegido un `.pp`) | 100 |

Notas de comportamiento, leídas del cuerpo de cada impl:

- `open_document` carga con `cam_store::document::load_document` y registra el archivo en recientes
  (`src-tauri/src/lib.rs:open_document_impl`). `save_document` usa la ruta dada o la del documento
  abierto, y sin ninguna de las dos responde `document_path_missing` con el mensaje
  `no document path; use save as` (`src-tauri/src/lib.rs:save_document_impl`).
- `open_board_sources` importa una carpeta (Gerber y Excellon) con
  `cam_import::import_folder`: sobre un documento prístino lo reemplaza y deja el documento sin
  ruta; sobre un documento abierto fusiona las capas nuevas, conserva ruta y board, y una fusión
  inválida deja el documento como estaba (`src-tauri/src/lib.rs:open_board_sources_impl`). Ambos
  caminos son un paso de undo (`replace_document_undoable`) y responden los conteos
  `importedCount`, `unrecognizedCount` y `warningCount` de `BoardSourcesDto`.
- Las escrituras de recientes y de settings son archivos JSON dentro del directorio de datos de la
  app (`<app_data_dir>/camcraft`, `recents.json`, `settings.json`,
  `src-tauri/src/lib.rs:run`, `:recents_file`, `:settings_file`); un fallo al escribir recientes se
  descarta (`src-tauri/src/lib.rs:record_recent`), uno al escribir settings se propaga
  (`src-tauri/src/lib.rs:write_settings`). Los recientes se recortan a `MAX_RECENTS = 10`
  (`src-tauri/src/lib.rs:38`).
- `SettingsDto` lleva `theme` (por defecto `"dark"`, `src-tauri/src/lib.rs:111`) y
  `postProcessorPath`, la ruta del último `.pp` que se eligió para `Export G-code`
  (`src-tauri/src/lib.rs:100`). La clave es opcional en la entrada (`#[serde(default)]`) porque las
  superficies del tema envían solo `theme` (`src/lib/ds/theme.ts`, `SettingsDialog`): un
  `update_settings` sin ruta conserva la guardada (`src-tauri/src/lib.rs:1065`), y sin ninguna
  guardada el valor es `null`, nunca `""` (`:124-131`). La página la usa como `defaultPath` del
  diálogo abierto y guarda la ruta elegida antes de `cam_program_write`, para que un export que el
  comando rechaza no olvide el archivo que la persona sí eligió
  (`src/routes/workbench/+page.svelte:205-238`).

## Estado CAM

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `cam_context` | — | `CamContextDto` | `state_poisoned` | `src-tauri/src/lib.rs:cam_context` |
| `board_geometry` | — | `board_geometry::BoardGeometryDto` | `state_poisoned` | `src-tauri/src/lib.rs:board_geometry` |
| `cam_operations` | — | `CamOperationsDto` | `state_poisoned`, `operation_type_missing` | `src-tauri/src/lib.rs:cam_operations` |
| `cam_output` | — | `CamOutputDto` | `state_poisoned` | `src-tauri/src/lib.rs:cam_output` |
| `cam_program` | `request: program::ProgramRequest` | `program::ProgramDto` | `tool_library_path_missing`, `tool_library_unreadable`, `state_poisoned`, `no_toolpaths`, `post_not_selected`, `post_unreadable`, `post_invalid`, `toolpath_generate_failed`, `program_emit_failed` | `src-tauri/src/lib.rs:cam_program` |
| `cam_program_write` | `request: program::ProgramWriteRequest` | `program::ProgramFileDto` | los de `cam_program` más `program_write_failed` | `src-tauri/src/lib.rs:cam_program_write` |

- `cam_context` publica `schema: "cam-context@2"`, `layerNames` (los ids de capa, conservados para
  consumidores previos), `layers` (por capa: `id`, `effectiveName`, `role`, `side`, `visible`,
  `entityCount`, `authorableOperations` y `provenance` con `file`, `format`, `date` y `hash`),
  `material` (`None` porque el modelo no lo guarda), `stockWidthMm`/`stockHeightMm`/
  `stockThicknessMm` del board del documento y `setupOrigin`/`setupSideUp`
  (`src-tauri/src/lib.rs:CamContextDto`, `:cam_context_impl`).
- `authorableOperations` es la lista de operaciones que la capa puede llevar, en el orden de la matriz
  y con los tags serde del modelo (`isolation`, `non_copper_clear`, `cutout`, `drilling`). No es una
  regla nueva: la matriz vive junto a la guarda que rechaza al enviar
  (`cam_app::authoring::OPERATION_REQUIREMENTS`) y el campo es su proyección sobre la capa
  (`authorable_operations_for_layer`). Una capa sin geometría que alguna operación consuma, con rol
  `keepout`, `silk` o `mask` —los tres que el modelo rechaza como fuente de mecanizado,
  `LayerRole::is_machinable`—, o que mezcla tipos de entidad, publica `[]`; el campo siempre está
  presente para que ausencia y "no lleva ninguna" no se confundan. El inspector filtra su selector de
  creación por esta lista y no decide por su cuenta qué rol o tipo de entidad mecaniza una tool
  (129 T3, S7; 129 T3b).
- `board_geometry` publica el board del documento abierto como primitivas 2D, sin caché: el mismo
  `AppState` que lee `cam_context`, leído por llamada, y la conversión pura vive en
  `src-tauri/src/board_geometry.rs:geometry_for` (`src-tauri/src/lib.rs:board_geometry_impl`).
  Payload: `schema: "cam-board-geometry@1"`, `units: "mm"`, `bounds` (unión de las capas, ausente si
  ninguna tiene geometría) y `layers` en orden de documento, incluidas las vacías, cada una con
  `id`, `name`, `role`, `side`, `visible`, `color`, `bounds`, `contours` (`{ points, closed }`, con
  los puntos como `x0, y0, x1, y1, …` y sin repetir el primero en un contorno cerrado), `drills`
  (`{ x, y, diameter }`) y `slots` (`{ x1, y1, x2, y2, width }`) (`src-tauri/src/board_geometry.rs`).
  Los arcos se aplanan con error de cuerda máximo de 0.01 mm
  (`board_geometry::ARC_FLATTEN_TOLERANCE_MM`) y nunca en menos de 8 segmentos
  (`board_geometry::MIN_ARC_SEGMENTS`, privado).
- `scene_snapshot` y su código `scene_build_failed` se retiraron en el commit `5639ee1`: hoy no
  hay ningún `#[tauri::command]` ni ninguna entrada del registro con ese nombre
  (`grep -n scene_snapshot src-tauri/src/lib.rs` no devuelve nada).
- `cam_operations` publica `schema: "cam-operations@2"` con un `CamOperationDto` por toolpath: `id`,
  `index` (1-based), `name`, `operationType`, `tool` (el id de biblioteca o, si el registro solo
  trae número, `T<n>`), `zCutMm` (ausente en `panelize`), `operation` (la operación del modelo tal
  cual, con su tag `kind`), y `plungeFeedMmPerMin`, `spindleRpm`, `hits`, `durationS` siempre
  ausentes (`None`) porque el documento no los guarda (`src-tauri/src/lib.rs:CamOperationDto`,
  `:operations`). `operation_type_missing` solo puede salir del invariante roto de una operación sin
  tag `kind` (`src-tauri/src/lib.rs:operation_type_missing`).
- `cam_output` publica `schema: "cam-output@1"`, `postProcessor` (el nombre configurado en el
  documento, no una corrida) y `simulation`/`export` como `{ "state": "notAvailableInBuild" }`:
  `AppState` y `Document` no almacenan resultado de simulación ni registro de export, y el build de
  escritorio no enlaza `cam-export` ni `cam-post` (`src-tauri/src/lib.rs:CamOutputDto`,
  `:cam_output_impl`). `CamStepStateDto` declara tres estados —`notAvailableInBuild`, `notRunYet` y
  `ran` con `summary`— pero solo el primero se produce hoy; los otros dos no tienen emisor
  (`src-tauri/src/lib.rs:CamStepStateDto`).
- `cam_program` emite el documento completo y devuelve el texto (`ProgramDto`: `schema`
  (`"cam-program@1"`), `text`, `lines`, `blocks`, `src-tauri/src/program.rs:ProgramDto`). No escribe
  nada. `cam_program_write` emite el mismo texto y lo escribe entero o nada en `outPath`
  (`ProgramFileDto`: `schema` (`"cam-program-file@1"`), `path`, `lines`, `blocks`;
  `src-tauri/src/program.rs:ProgramWriteRequest`, `:write_whole`). Ambas piden `postPath` (la ruta
  del `.pp` que devolvió el diálogo del host) y el orden de rechazos es: biblioteca de herramientas
  ilegible o sin ruta (`tool_library_unreadable`, `tool_library_path_missing`), estado envenenado,
  sin toolpaths `no_toolpaths`, sin post `post_not_selected`, post ilegible `post_unreadable`, post
  inválido `post_invalid`, toolpath que no genera `toolpath_generate_failed`, dialecto que no puede
  emitir `program_emit_failed` (`src-tauri/src/program.rs:render`). `program_write_failed` solo
  aparece en la escritura, que ocurre después de que el programa exista como texto.
- `cam_program_write` **es el único de los dos que el frontend invoca**: `Export G-code` (grupo `Job`
  del ribbon) llama `handleExportGcode` (`src/routes/workbench/+page.svelte`), que toma `postPath` de
  un diálogo de apertura filtrado a `.pp` y `outPath` de un diálogo de guardado filtrado a `.gcode` y
  `.nc`, y sólo entonces invoca el comando con `{ request: { postPath, outPath } }`. Una cancelación
  en cualquiera de los dos diálogos no invoca nada. `cam_program` sigue sin consumidor en `src/`.

## Mutaciones de autoría

Las trece mutaciones viven en el mismo registro. Seis —`toolpath_add`, `toolpath_set_selection`,
`toolpath_set_operation`, `toolpath_set_name`, `toolpath_set_tool`, `toolpath_delete`— responden el
mismo payload que publica `cam_operations` (la lista entera de toolpaths,
`src-tauri/src/lib.rs:operations`). Siete —`geometry_move`, `geometry_delete`,
`geometry_combine`, `geometry_subtract`, `geometry_join`, `geometry_trim`,
`layer_set_visible`— responden `GeometryEditDto`, el estado del documento tras
el paso de undo (`src-tauri/src/lib.rs:geometry_edit_impl`). Un rechazo de autoría se mapea a un
código estable (`authoring_error`, `src-tauri/src/lib.rs:744`):

| Código | Variante de `cam_app::AuthoringError` |
|---|---|
| `toolpath_unknown` | `UnknownToolpath` |
| `toolpath_selection_ambiguous` | `AmbiguousSelection` |
| `toolpath_selection_missing` | `MissingSelection` |
| `toolpath_layer_unknown` | `UnknownLayer` |
| `toolpath_selection_empty` | `EmptySelection` |
| `toolpath_entity_unknown` | `UnknownEntity` |
| `toolpath_entity_kind_mismatch` | `WrongEntityKind` |
| `toolpath_entity_open_contour` | `OpenContourNotCuttable` |
| `toolpath_layer_unmachinable` | `UnmachinableLayer` |
| `toolpath_operation_unsupported` | `UnsupportedOperation` |
| `toolpath_command_refused` | `Command(_)` |

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `toolpath_add` | `request: AddToolpathRequestDto` | `CamOperationsDto` | los de `authoring_error`, `operation_type_missing`, `state_poisoned` | `src-tauri/src/lib.rs:toolpath_add` |
| `toolpath_set_selection` | `request: SetToolpathSelectionRequestDto` | `CamOperationsDto` | los de `authoring_error`, `operation_type_missing`, `state_poisoned` | `src-tauri/src/lib.rs:toolpath_set_selection` |
| `toolpath_set_operation` | `toolpath_id: String`, `operation: cam_model::Operation` | `CamOperationsDto` | los de `authoring_error`, `operation_type_missing`, `state_poisoned` | `src-tauri/src/lib.rs:toolpath_set_operation` |
| `toolpath_set_name` | `toolpath_id: String`, `name: String` | `CamOperationsDto` | los de `authoring_error`, `operation_type_missing`, `state_poisoned` | `src-tauri/src/lib.rs:toolpath_set_name` |
| `toolpath_set_tool` | `toolpath_id: String`, `tool_id: Option<String>`, `tool_number: u32` | `CamOperationsDto` | los de `authoring_error`, `operation_type_missing`, `state_poisoned` | `src-tauri/src/lib.rs:toolpath_set_tool` |
| `toolpath_delete` | `toolpath_id: String` | `CamOperationsDto` | los de `authoring_error`, `operation_type_missing`, `state_poisoned` | `src-tauri/src/lib.rs:toolpath_delete` |
| `geometry_move` | `request: GeometryMoveRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:geometry_move` |
| `geometry_delete` | `request: GeometryDeleteRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:geometry_delete` |
| `geometry_combine` | `request: GeometryCombineRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:geometry_combine` |
| `geometry_subtract` | `request: GeometrySubtractRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:geometry_subtract` |
| `geometry_join` | `request: GeometryJoinRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:geometry_join` |
| `geometry_trim` | `request: GeometryTrimRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:geometry_trim` |
| `layer_set_visible` | `layer_id: String`, `visible: bool` | `GeometryEditDto` | `layer_unknown`, los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:layer_set_visible` |

Forma de los payloads (`src-tauri/src/lib.rs`):

| DTO | Campos | Línea |
|---|---|---|
| `AddToolpathRequestDto` | `toolpathId`, `name`, `entityIds?`, `layerId?`, `toolId`, `toolNumber`, `operation` | 436 |
| `SetToolpathSelectionRequestDto` | `toolpathId`, `entityIds?`, `layerId?` | 471 |
| `GeometryMoveRequestDto` | `entityIds`, `dx`, `dy` | 485 |
| `GeometryDeleteRequestDto` | `entityIds` | 497 |
| `GeometryCombineRequestDto` | `entityIds`, `toleranceMm`, `firstEntityIndex` | 505 |
| `GeometrySubtractRequestDto` | `minuendId`, `subtrahendId`, `toleranceMm`, `firstEntityIndex` | 517 |
| `GeometryJoinRequestDto` | `entityIds`, `toleranceMm` | 531 |
| `GeometryTrimRequestDto` | `targetId`, `cutterId`, `toleranceMm`, `firstEntityIndex` | 541 |
| `GeometryEditDto` (salida) | `schema` (`"cam-geometry@1"`), `document`, `historyDepth`, `canUndo`, `canRedo`, `createdEntities`, `removedEntities` | 555 |

Reglas que el payload mismo impone: exactamente uno de `entityIds` y `layerId` (la ausencia es
`null`, nunca `[]`; una lista vacía es el rechazo de selección vacía), y `toolId` es opcional
mientras `toolNumber` es obligatorio (`src-tauri/src/lib.rs:AddToolpathRequestDto`). En
`GeometryEditDto`, `createdEntities` son las entidades que la operación creó, en orden de creación
—en `geometry_trim` una por pieza conservada, en el orden del kernel a lo largo del contorno— y
`removedEntities` las que consumió, en orden de request: las del request en `geometry_delete`,
todas menos la primera en `geometry_combine` y en `geometry_join`, la subtrahenda en
`geometry_subtract`, el target en `geometry_trim`, y vacía en `geometry_move` y `layer_set_visible`
(`src-tauri/src/lib.rs:geometry_delete_impl`, `:geometry_combine_impl`, `:geometry_join_impl`,
`:geometry_subtract_impl`, `:geometry_trim_impl`, `:geometry_move_impl`,
`:layer_set_visible_impl`). El id del target de un recorte se libera y el cutter nunca se toca. La
guarda de citación de `delete`/`combine`/`subtract` también cubre lo que consumen `geometry_join`
(toda la selección menos la primera, que conserva id y procedencia) y `geometry_trim` (el target):
un `EntityCitedByToolpath` sale como `geometry_entity_cited` y el documento no cambia
(`src-tauri/crates/cam-app/src/command.rs:ensure_entities_uncited`).
`layer_set_visible` solo cambia el flag `visible`: la geometría sigue en
el documento y sigue contando para los bounds del board (comentario de
`src-tauri/src/lib.rs:layer_set_visible`).

Un rechazo de geometría se mapea así (`geometry_error`, `src-tauri/src/lib.rs:579`):

| Código | Variante de `cam_app::CommandError` |
|---|---|
| `geometry_entity_cited` | `EntityCitedByToolpath` |
| `geometry_entity_open_contour` | `OpenContour` |
| `geometry_entity_unknown` | `UnknownEntity` |
| `geometry_edit_refused` | cualquier otra |

`layer_set_visible` añade un mapeo previo: `UnknownLayer` sale como `layer_unknown` y todo lo demás
cae en el mapa de geometría (`layer_visibility_error`, `src-tauri/src/lib.rs:718`).

## Biblioteca de herramientas

La biblioteca es de la aplicación, no del documento: un `tools.sqlite` por instalación dentro del
directorio de datos (`TOOL_LIBRARY_FILE`, `src-tauri/src/lib.rs:1300`). Las escrituras pasan por un
lock de proceso (`TOOL_LIBRARY_WRITE`, `src-tauri/src/lib.rs:1313`, tomado por
`with_tool_library_write`, `:1346`).

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `tool_library_tree` | — | `ToolTreeDto` | `tool_library_path_missing`, `tool_library_unreadable`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_tree` |
| `tool_detail` | `id: String` | `Option<ToolDetailDto>` (`null` si no existe) | `tool_library_path_missing`, `tool_library_unreadable`, `state_poisoned` | `src-tauri/src/lib.rs:tool_detail` |
| `tool_library_save` | `request: ToolSaveRequest` | `ToolDetailDto` | `tool_library_write_poisoned`, `tool_not_found`, `tool_kind_unknown`, `tool_invalid`, `tool_library_unwritable`, `tool_library_unreadable`, `tool_library_path_missing`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_save` |
| `tool_library_create` | `request: ToolCreateRequest` | `ToolDetailDto` | `tool_library_write_poisoned`, `tool_library_path_missing`, `tool_library_unwritable`, `tool_library_unreadable`, `tool_invalid`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_create` |
| `tool_library_duplicate` | `request: ToolDuplicateRequest` | `ToolDetailDto` | los de `tool_library_create` más `tool_not_found` | `src-tauri/src/lib.rs:tool_library_duplicate` |
| `tool_library_import` | `request: ToolImportRequest` | `ToolLibraryImportDto` | `tool_import_unreadable`, `tool_import_malformed_json`, `tool_import_not_library`, `tool_import_unsupported_version`, `tool_import_unknown_kind`, `tool_import_invalid_tool`, `tool_import_fingerprint_required`, `tool_import_changed_since_confirm`, `tool_library_write_poisoned`, `tool_library_unreadable`, `tool_library_unwritable`, `tool_library_path_missing`, `tool_invalid`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_import` |
| `tool_library_import_peek` | `request: ToolImportRequest` | `ToolLibraryImportPeekDto` | `tool_import_unreadable`, `tool_import_malformed_json`, `tool_import_not_library`, `tool_import_unsupported_version`, `tool_import_unknown_kind`, `tool_import_invalid_tool` | `src-tauri/src/lib.rs:tool_library_import_peek` |
| `tool_library_export` | `request: ToolExportRequest` | `ToolLibraryExportDto` | `tool_export_serialize_failed`, `tool_export_write_failed`, `tool_library_unreadable`, `tool_library_path_missing`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_export` |
| `tool_kinds` | — | `Vec<ToolKindDto>` | — (no devuelve `Result`) | `src-tauri/src/lib.rs:tool_kinds` |

Forma de los payloads (`src-tauri/src/lib.rs`):

| DTO | Campos | Línea |
|---|---|---|
| `ToolTreeDto` | `schema` (`"tool-tree@1"`), `groups` (cada grupo con `kind`, `label`, `count` y `tools`; cada tool con `id`, `number`, `name`, `meta`) | 1444 |
| `ToolDetailDto` | `schema` (`"tool-detail@1"`), `id`, `name`, `kind`, `kindLabel`, `number`, `diameterMm`, `flutes`, `cutLengthMm`, `shankMm`, `overallLengthMm`, `includedAngleDeg`, `flatDiameterMm`, `tipRadiusMm`, `spindleRpm`, `cutFeedMmPerMin`, `plungeFeedMmPerMin`, `stepoverMm`, `stepoverPercent` | 1534 |
| `ToolKindDto` | `schema` (`"tool-kind@1"`), `slug`, `label` | 1627 |
| `ToolSaveRequest` | `id`, `name`, `number`, `flutes`, `kind?` y las siete claves geométricas tri-state | 1707 |
| `ToolCreateRequest` | `name` | 1751 |
| `ToolDuplicateRequest` | `id` | 1759 |
| `ToolImportRequest` | `path`, `mode` (`"add"` \| `"replace"`), `expectedFingerprint?` (obligatorio al reemplazar una biblioteca que ya tiene herramientas) | 1998 |
| `ToolExportRequest` | `path` | 2010 |
| `ToolLibraryImportDto` | `schema` (`"tool-library-import@1"`), `added`, `skipped`, `replaced` | 2016 |
| `ToolLibraryExportDto` | `schema` (`"tool-library-export@1"`), `count` | 2026 |
| `ToolLibraryImportPeekDto` | `schema` (`"tool-library-import-peek@1"`), `count`, `fingerprint` | 2035 |

- `ToolSaveRequest` admite los campos editables de la página: `id`, `name`, `number`, `flutes`,
  `kind` opcional (slug) y las siete claves geométricas opcionales `diameterMm`, `cutLengthMm`,
  `shankMm`, `overallLengthMm`, `includedAngleDeg`, `flatDiameterMm`, `tipRadiusMm` (S12). Las
  claves geométricas son **tri-state**: una clave ausente significa "no cambiar"; un `null` explícito
  significa "limpiar el campo"; un número significa "establecer este valor". (Un `Option<f64>`
  colapsaría ausente y `null`, haciendo imposible limpiar a propósito.) `kind` ausente significa "no
  cambiar el tipo" (compat con drafts de tres claves). Cuando el mismo guardado trae `kind` nuevo y
  valores geométricos explícitos, se aplica primero el cambio de tipo (que completa sólo
  dependientes faltantes, S5) y luego se escriben encima los valores explícitos del request: el
  valor de la persona manda (S13). Sobre la herramienta final se re-verifican los invariantes del
  tipo (`cam_store::tool_edit::check_kind_invariants`); si el tipo final es bola y el request no trae
  `tipRadiusMm`, el radio se re-deriva del diámetro final (`diameterMm / 2`) para que ambos sigan
  coherentes (`src-tauri/src/lib.rs:save_tool_under_write_lock`). Un slug desconocido responde
  `tool_kind_unknown`; un resultado inválido responde `tool_invalid` y no escribe nada. Con
  `deny_unknown_fields`, cualquier otro campo se rechaza
  (`src-tauri/src/lib.rs:ToolSaveRequest`).
- `ToolDetailDto` (respuesta de `tool_detail`, y también de `tool_library_save` / `tool_library_create` / `tool_library_duplicate`) publica `tipRadiusMm: number | null` (camelCase, milímetros, misma convención que `flatDiameterMm`/`shankMm`) mapeado desde `geometry.tip_radius`; `null` cuando la herramienta no lo tiene. `stepoverPercent` se publica como `null`: el modelo guarda un stepover en milímetros y no un porcentaje del diámetro (`src-tauri/src/lib.rs:tool_detail_of`).
- `ToolCreateRequest` solo lleva `name` (`src-tauri/src/lib.rs:ToolCreateRequest`); el id (`tool-1`,
  `tool-2`, …) y el número libre los deriva el comando del snapshot actual, leído dentro del lock
  de escritura (`src-tauri/src/lib.rs:fresh_tool_id`, `:free_tool_number`,
  `:create_tool_under_write_lock`).
- `ToolDuplicateRequest` solo lleva `id` (camelCase, `deny_unknown_fields`); duplica la herramienta
  con un id fresco y un número libre derivados bajo el mismo lock de escritura. Un `id` inexistente
  devuelve `tool_not_found` y no escribe nada (`src-tauri/src/lib.rs:ToolDuplicateRequest`,
  `:duplicate_tool_under_write_lock`).
- `tool_kinds` no toma estado ni argumentos: publica `ToolKind::ALL` como `{ schema, slug, label }`
  (`src-tauri/src/lib.rs:tool_kinds_impl`).
- `tool_library_import` lee y valida el archivo completo con `cam_store::tool_file::from_json` antes
  de escribir. `mode: "add"` saltea duplicados con `cam_store::tool_edit::is_duplicate_import`
  (id, nombre normalizado case-insensitive, o número) y escribe el conjunto final en una sola
  transacción (`replace_tools`); responde `{ added, skipped, replaced: 0 }`. `mode: "replace"`
  reemplaza toda la librería en una transacción y responde `{ added, skipped: 0, replaced }` donde
  `replaced` es la cantidad de herramientas que la librería tenía antes. Si el request lleva
  `expectedFingerprint` (confirmación de reemplazo), el comando compara la huella del archivo leído
  con la confirmada y, si no coincide, rechaza con `tool_import_changed_since_confirm` sin escribir
  nada: el archivo cambió desde que se revisó y hay que revisarlo otra vez. `mode: "replace"` sobre
  una librería que ya tiene al menos una herramienta **exige** esa huella: sin
  `expectedFingerprint` el comando rechaza con `tool_import_fingerprint_required`, porque el
  reemplazo destruiría herramientas que nadie confirmó. Ese rechazo no toca ninguna herramienta y
  deja intactas las que la biblioteca ya tenía; pero la guarda comprueba después de
  `open_tool_library_for_write`, así que una biblioteca con un esquema anterior se migra en esa
  apertura antes de que la guarda decida y el archivo no queda byte a byte como estaba. El conteo se
  lee dentro del mismo lock de escritura que hace el reemplazo, así que no puede quedar viejo entre
  la comprobación y la escritura. Un reemplazo sobre una librería vacía o inexistente sigue sin
  exigirla: no hay nada que perder, y es el flujo de exportar e importar en una instalación nueva.
  Los dos códigos no se confunden a propósito: `tool_import_fingerprint_required` significa «no
  confirmaste» y `tool_import_changed_since_confirm`, «el archivo cambió después de confirmarlo».
  `mode: "add"` no cambia: una huella presente se compara igual que antes. Un archivo inválido o
  ilegible devuelve un código `tool_import_*` propio y no modifica la librería
  (`src-tauri/src/lib.rs:tool_import_impl`, `:tool_import_parse_error`). La huella es un FNV-1a de
  64 bits del texto del archivo, en hex (`src-tauri/src/lib.rs:tool_file_fingerprint`).
- `tool_library_import_peek` lee y valida el archivo y devuelve `{ count, fingerprint }` (sin
  escribir nada y sin tocar el estado de la app: no declara `State`). El frontend lo usa para
  nombrar cuántas herramientas trae el archivo en la confirmación de `Replace…` y para atar el
  import confirmado a los bytes exactos revisados (`src-tauri/src/lib.rs:tool_import_peek_impl`).
- `tool_library_export` serializa la librería con `cam_store::tool_file::to_json` (formato
  `campilot-tool-library` v1) y la escribe en la ruta dada; responde `{ count }`
  (`src-tauri/src/lib.rs:tool_export_impl`).
- Un archivo de biblioteca que no existe todavía no es un error de lectura: se lee como biblioteca
  vacía, y solo la escritura crea o migra el archivo (`src-tauri/src/lib.rs:1382`, `:1669`). Toda
  negativa del store se mapea a `tool_invalid` con la frase del store
  (`src-tauri/src/lib.rs:tool_write_error`).

## Conteo y verificación del registro

El registro `invoke_handler` (`src-tauri/src/lib.rs:invoke_handler`, líneas 2264-2304) enumera
**36** comandos, y hay exactamente 36 atributos `#[tauri::command]` en el archivo, uno por entrada
de la lista:

- Documento y archivos: 8.
- Estado CAM: 6.
- Mutaciones de autoría: 13.
- Biblioteca de herramientas: 9.

Total: **36**. Un comando que no esté en esa lista no existe para IPC aunque tenga su
`#[tauri::command]`, porque las pruebas invocan el mismo registro que envía la app
(`src-tauri/src/lib.rs:toolpath_app`).

Un segundo `invoke_handler` aparece en las pruebas de `cam_operations`
(`src-tauri/src/lib.rs:app_with_one_command`, línea 6147); es un arnés de prueba de un solo comando,
no un registro adicional de la aplicación.

## Open questions

- `TBD (owner: TBD)`: los códigos de error de `CommandErrorDto` no están enumerados en ningún
  catálogo central; las tablas de arriba se derivan del mapeo de cada comando y podrían crecer si
  un crate añade variantes. Falta una fuente única que los enumere.
- `TBD (owner: TBD)`: el contrato de IPC no declara versionado de payloads más allá de las etiquetas
  `schema` de cada DTO (`cam-document-status@1`, `cam-board-sources@1`, `cam-context@2`,
  `cam-operations@2`, `cam-geometry@1`, `cam-output@1`, `cam-program@1`, `cam-program-file@1`,
  `cam-board-geometry@1`, `tool-tree@1`, `tool-detail@1`, `tool-kind@1`,
  `tool-library-import@1`, `tool-library-import-peek@1`, `tool-library-export@1`); no hay política
  escrita de compatibilidad.
- `TBD (owner: TBD)`: `CamStepStateDto` declara `notRunYet` y `ran` sin productor; no hay fuente que
  diga si la simulación y el export llegarán a emitirlos o si esos estados se retiran.
