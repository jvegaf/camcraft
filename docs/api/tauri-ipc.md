---
title: Contrato de IPC de Tauri
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/src/program.rs
verified: 4b193bf
status: current
---

# Contrato de IPC de Tauri

> **Documento mantenido a mano.** No lo genera ninguna herramienta: no hay OpenAPI, AsyncAPI ni
> esquema de IPC que generar. Su fuente real es el registro de handlers de
> `src-tauri/src/lib.rs` (`invoke_handler`, líneas 1844-1882) y el cuerpo de cada
> `#[tauri::command]` con los DTO que declara. Si el registro cambia y este documento no, este
> documento está obsoleto.

## Cómo se publica una respuesta

Cada comando devuelve `Result<T, CommandErrorDto>` y vive en un `invoke_handler` único
(`src-tauri/src/lib.rs:1851`), compartido por la aplicación y por las pruebas que invocan los
comandos por IPC (`src-tauri/src/lib.rs:1844-1850`). Un `Ok` llega al frontend como el valor de `T`;
un `Err` rechaza la promesa con el objeto serializado de `CommandErrorDto`:

```json
{ "code": "document_save_failed", "message": "…" }
```

`CommandErrorDto` se define en `src-tauri/src/lib.rs:18-22` (`code: String`, `message: String`,
`#[serde(rename_all = "camelCase")]`). El código es estable y el mensaje es la frase propia del
crate que rechazó la operación, sin parafrasear (`src-tauri/src/lib.rs:613-616`).

Los DTO de entrada y salida usan `#[serde(rename_all = "camelCase")]`; los que aceptan payload
declaran además `deny_unknown_fields` (`src-tauri/src/lib.rs:1649`, `:1669`, `:408`, `:443`,
`:457`, `:469`, `:477`, `:489`; `src-tauri/src/program.rs:31`, `:53`), así que una clave de más
se rechaza en vez de ignorarse. El estado compartido (`State<'_, AppRuntime>`) lo inyecta Tauri:
no es un argumento del frontend.

Todos los comandos que tocan el estado comparten el código `state_poisoned` cuando el `Mutex`
interno quedó envenenado (`src-tauri/src/lib.rs:32-34`).

## Documento y archivos

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `document_status` | — | `DocumentStatusDto` | `state_poisoned` | `src-tauri/src/lib.rs:954` |
| `new_document` | — | `DocumentStatusDto` | `state_poisoned` | `src-tauri/src/lib.rs:959` |
| `open_document` | `path: String` | `DocumentStatusDto` | `document_open_failed`, `state_poisoned` | `src-tauri/src/lib.rs:964` |
| `open_board_sources` | `path: String` | `BoardSourcesDto` | `board_sources_import_failed`, `state_poisoned` | `src-tauri/src/lib.rs:972` |
| `save_document` | `path: Option<String>` | `DocumentStatusDto` | `document_path_missing`, `document_save_failed`, `state_poisoned` | `src-tauri/src/lib.rs:980` |
| `list_recents` | — | `Vec<RecentProjectDto>` | `state_poisoned` | `src-tauri/src/lib.rs:988` |
| `get_settings` | — | `SettingsDto` | `state_poisoned` | `src-tauri/src/lib.rs:993` |
| `update_settings` | `settings: SettingsDto` | `SettingsDto` | `settings_dir_failed`, `settings_serialize_failed`, `settings_write_failed`, `settings_rename_failed`, `state_poisoned` | `src-tauri/src/lib.rs:998` |

Notas de comportamiento, leídas del cuerpo de cada impl:

- `open_document` carga con `cam_store::document::load_document` y registra el archivo en recientes
  (`src-tauri/src/lib.rs:820-835`). `save_document` usa la ruta dada o la del documento abierto, y
  sin ninguna de las dos responde `document_path_missing` con el mensaje
  `no document path; use save as` (`src-tauri/src/lib.rs:900-925`).
- `open_board_sources` importa una carpeta (Gerber y Excellon) con
  `cam_import::import_folder`: sobre un documento prístino lo reemplaza; sobre un documento abierto
  fusiona las capas nuevas, conserva ruta y board, y una fusión inválida deja el documento como
  estaba (`src-tauri/src/lib.rs:858-891`). Responde los conteos `importedCount`,
  `unrecognizedCount` y `warningCount` de `BoardSourcesDto` (`src-tauri/src/lib.rs:170-178`).
- Las escrituras de recientes y de settings son archivos JSON dentro del directorio de datos de la
  app (`recents.json`, `settings.json`, `src-tauri/src/lib.rs:47-49`, `:111-113`); un fallo al
  escribir recientes se descarta (`src-tauri/src/lib.rs:893-897`), uno al escribir settings se
  propaga.
- `SettingsDto` hoy solo lleva `theme` (`src-tauri/src/lib.rs:99-102`), por defecto `"dark"`.

## Estado CAM

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `scene_snapshot` | — | `SceneSnapshotDto` | `scene_build_failed` | `src-tauri/src/lib.rs:1129` |
| `cam_context` | — | `CamContextDto` | `state_poisoned` | `src-tauri/src/lib.rs:1134` |
| `cam_operations` | — | `CamOperationsDto` | `state_poisoned`, `operation_type_missing` | `src-tauri/src/lib.rs:1139` |
| `cam_output` | — | `CamOutputDto` | `state_poisoned` | `src-tauri/src/lib.rs:1246` |
| `cam_program` | `request: program::ProgramRequest` | `program::ProgramDto` | `state_poisoned`, `tool_library_unreadable`, `tool_library_path_missing`, `no_toolpaths`, `post_not_selected`, `post_unreadable`, `post_invalid`, `toolpath_generate_failed`, `program_emit_failed` | `src-tauri/src/lib.rs:1255` |
| `cam_program_write` | `request: program::ProgramWriteRequest` | `program::ProgramFileDto` | los de `cam_program` más `program_write_failed` | `src-tauri/src/lib.rs:1264` |

- `scene_snapshot` no lee el documento abierto: construye un `Heightfield` sobre un job canónico de
  100 × 100 × 20 mm (`src-tauri/src/lib.rs:1043-1051`) y devuelve stock, malla, triangles y cámara.
  Un fallo al construir el campo responde `scene_build_failed`.
- `cam_context` publica `schema: "cam-context@2"`, las capas con su procedencia, y stock/origen del
  board del documento; `material` es `None` porque el modelo no lo guarda
  (`src-tauri/src/lib.rs:224-265`).
- `cam_operations` publica `schema: "cam-operations@2"` con un `CamOperationDto` por toolpath: `id`,
  `index` (1-based), `name`, `operationType`, `tool`, `zCutMm`, `operation` (la operación del modelo
  tal cual, con su tag `kind`), y `plungeFeedMmPerMin`, `spindleRpm`, `hits`, `durationS` siempre
  ausentes (`None`) porque el documento no los guarda (`src-tauri/src/lib.rs:275-305`, `:367-404`).
  `operation_type_missing` solo puede salir del invariante roto de una operación sin tag `kind`
  (`src-tauri/src/lib.rs:331-336`).
- `cam_output` publica `schema: "cam-output@1"`. Simulación y export son
  `{ "state": "notAvailableInBuild" }`: `AppState` y `Document` no almacenan resultado de
  simulación ni registro de export, y el build de escritorio no enlaza `cam-export` ni `cam-post`
  (`src-tauri/src/lib.rs:730-765`). `postProcessor` es el nombre configurado en el documento, no
  una corrida.
- `cam_program` emite el documento completo y devuelve el texto (`ProgramDto`: `schema`, `text`,
  `lines`, `blocks`, `src-tauri/src/program.rs:40-50`). No escribe nada.
  `cam_program_write` emite el mismo texto y lo escribe entero o nada en `outPath`
  (`src-tauri/src/program.rs:96-119`). Ambas piden `postPath` (la ruta del `.pp` que devolvió el
  diálogo del host) y lo leen antes de generar movimiento; el orden de rechazos es: sin toolpaths
  `no_toolpaths`, sin post `post_not_selected`, post ilegible `post_unreadable`, post inválido
  `post_invalid` (`src-tauri/src/program.rs:121-168`).

## Mutaciones de autoría

Las once responden el mismo payload que publica `cam_operations` —la lista entera de toolpaths— o
el estado del documento tras el paso de undo (`src-tauri/src/lib.rs:367-372`). Un rechazo de
autoría se mapea a un código estable (`authoring_error`, `src-tauri/src/lib.rs:617-632`):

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
| `toolpath_add` | `request: AddToolpathRequestDto` | `CamOperationsDto` | los de `authoring_error`, `operation_type_missing`, `state_poisoned` | `src-tauri/src/lib.rs:1149` |
| `toolpath_set_selection` | `request: SetToolpathSelectionRequestDto` | `CamOperationsDto` | los de `authoring_error`, `state_poisoned` | `src-tauri/src/lib.rs:1162` |
| `toolpath_set_operation` | `toolpath_id: String`, `operation: cam_model::Operation` | `CamOperationsDto` | los de `authoring_error`, `state_poisoned` | `src-tauri/src/lib.rs:1171` |
| `toolpath_set_name` | `toolpath_id: String`, `name: String` | `CamOperationsDto` | los de `authoring_error`, `state_poisoned` | `src-tauri/src/lib.rs:1181` |
| `toolpath_set_tool` | `toolpath_id: String`, `tool_id: Option<String>`, `tool_number: u32` | `CamOperationsDto` | los de `authoring_error`, `state_poisoned` | `src-tauri/src/lib.rs:1191` |
| `toolpath_delete` | `toolpath_id: String` | `CamOperationsDto` | los de `authoring_error`, `state_poisoned` | `src-tauri/src/lib.rs:1202` |
| `geometry_move` | `request: GeometryMoveRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:1211` |
| `geometry_delete` | `request: GeometryDeleteRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:1220` |
| `geometry_combine` | `request: GeometryCombineRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:1229` |
| `geometry_subtract` | `request: GeometrySubtractRequestDto` | `GeometryEditDto` | los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:1238` |
| `layer_set_visible` | `layer_id: String`, `visible: bool` | `GeometryEditDto` | `layer_unknown`, los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:1175` |

Forma de los payloads (`src-tauri/src/lib.rs`):

| DTO | Campos | Línea |
|---|---|---|
| `AddToolpathRequestDto` | `toolpathId`, `name`, `entityIds?`, `layerId?`, `toolId`, `toolNumber`, `operation` | 407 |
| `SetToolpathSelectionRequestDto` | `toolpathId`, `entityIds?`, `layerId?` | 442 |
| `GeometryMoveRequestDto` | `entityIds`, `dx`, `dy` | 456 |
| `GeometryDeleteRequestDto` | `entityIds` | 468 |
| `GeometryCombineRequestDto` | `entityIds`, `toleranceMm`, `firstEntityIndex` | 476 |
| `GeometrySubtractRequestDto` | `minuendId`, `subtrahendId`, `toleranceMm`, `firstEntityIndex` | 488 |
| `GeometryEditDto` (salida) | `schema`, `document`, `historyDepth`, `canUndo`, `canRedo`, `createdEntities`, `removedEntities` | 502 |

Reglas que el payload mismo impone: exactamente uno de `entityIds` y `layerId` (la ausencia es
`null`, nunca `[]`; una lista vacía es el rechazo de selección vacía), y `toolId` es opcional
mientras `toolNumber` es obligatorio (`src-tauri/src/lib.rs:407-431`). Un rechazo de geometría se
mapea así (`geometry_error`, `src-tauri/src/lib.rs:518-526`):

| Código | Variante de `cam_app::CommandError` |
|---|---|
| `geometry_entity_cited` | `EntityCitedByToolpath` |
| `geometry_entity_open_contour` | `OpenContour` |
| `geometry_entity_unknown` | `UnknownEntity` |
| `geometry_edit_refused` | cualquier otra |

## Biblioteca de herramientas

La biblioteca es de la aplicación, no del documento: un `tools.sqlite` por instalación dentro del
directorio de datos (`TOOL_LIBRARY_FILE`, `src-tauri/src/lib.rs:1272-1279`). Las escrituras pasan
por un lock de proceso (`TOOL_LIBRARY_WRITE`, `src-tauri/src/lib.rs:1281-1292`).

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `tool_library_tree` | — | `ToolTreeDto` | `tool_library_path_missing`, `tool_library_unreadable`, `state_poisoned` | `src-tauri/src/lib.rs:1587` |
| `tool_detail` | `id: String` | `Option<ToolDetailDto>` (`null` si no existe) | `tool_library_path_missing`, `tool_library_unreadable`, `state_poisoned` | `src-tauri/src/lib.rs:1592` |
| `tool_library_save` | `request: ToolSaveRequest` | `ToolDetailDto` | `tool_library_write_poisoned`, `tool_not_found`, `tool_kind_unknown`, `tool_invalid`, `tool_library_unwritable`, `tool_library_unreadable`, `tool_library_path_missing`, `state_poisoned` | `src-tauri/src/lib.rs:1792` |
| `tool_library_create` | `request: ToolCreateRequest` | `ToolDetailDto` | los mismos que `tool_library_save` | `src-tauri/src/lib.rs:1800` |
| `tool_library_duplicate` | `request: ToolDuplicateRequest` | `ToolDetailDto` | los mismos que `tool_library_save` | `src-tauri/src/lib.rs:1823` |
| `tool_library_import` | `request: ToolImportRequest` | `ToolLibraryImportDto` | `tool_import_unreadable`, `tool_import_malformed_json`, `tool_import_not_library`, `tool_import_unsupported_version`, `tool_import_unknown_kind`, `tool_import_invalid_tool`, `tool_import_changed_since_confirm`, `tool_library_write_poisoned`, `tool_library_unreadable`, `tool_library_unwritable`, `tool_library_path_missing`, `tool_invalid`, `state_poisoned` | `src-tauri/src/lib.rs` |
| `tool_library_import_peek` | `request: ToolImportRequest` | `ToolLibraryImportPeekDto` (`{ schema, count, fingerprint }`) | `tool_import_unreadable`, `tool_import_malformed_json`, `tool_import_not_library`, `tool_import_unsupported_version`, `tool_import_unknown_kind`, `tool_import_invalid_tool` | `src-tauri/src/lib.rs` |
| `tool_library_export` | `request: ToolExportRequest` | `ToolLibraryExportDto` | `tool_export_serialize_failed`, `tool_export_write_failed`, `tool_library_unreadable`, `tool_library_path_missing`, `state_poisoned` | `src-tauri/src/lib.rs` |
| `tool_kinds` | — | `Vec<ToolKindDto>` | — | `src-tauri/src/lib.rs` |

- `ToolSaveRequest` admite los campos editables de la página: `id`, `name`, `number`, `flutes`,
  `kind` opcional (slug) y las siete claves geométricas opcionales `diameterMm`, `cutLengthMm`,
  `shankMm`, `overallLengthMm`, `includedAngleDeg`, `flatDiameterMm`, `tipRadiusMm` (S12). Las
  claves geométricas son **tri-state**: una clave ausente significa "no cambiar"; un `null` explícito
  significa "limpiar el campo"; un número significa "establecer este valor". (Un `Option<f64>`
  colapsaría ausente y `null`, haciendo imposible limpiar a propósito.) `kind` ausente significa "no
  cambiar el tipo" (compat con drafts de tres claves). Cuando el mismo guardado trae `kind` nuevo y
  valores geométricos explícitos, se aplica primero el cambio de tipo (que completa sólo
  dependientes faltantes, S5) y luego se escriben encima los valores explícitos del request: el
  valor de la persona manda (S13). Un slug desconocido responde `tool_kind_unknown`; un resultado
  inválido responde `tool_invalid` y no escribe nada. Con `deny_unknown_fields`, cualquier otro
  campo se rechaza (`src-tauri/src/lib.rs`).
- `ToolDetailDto` (respuesta de `tool_detail`, y también de `tool_library_save` / `tool_library_create` / `tool_library_duplicate`) publica `tipRadiusMm: number | null` (camelCase, milímetros, misma convención que `flatDiameterMm`/`shankMm`) mapeado desde `geometry.tip_radius`; `null` cuando la herramienta no lo tiene.
- `ToolCreateRequest` solo lleva `name` (`src-tauri/src/lib.rs:1668-1673`); el id (`tool-1`,
  `tool-2`, …) y el número libre los deriva el comando del snapshot actual
  (`src-tauri/src/lib.rs:1681-1707`).
- `ToolDuplicateRequest` solo lleva `id` (camelCase, `deny_unknown_fields`); duplica la herramienta
  con un id fresco y un número libre derivados bajo el mismo lock de escritura. Un `id` inexistente
  devuelve `tool_not_found` y no escribe nada (`src-tauri/src/lib.rs:1768-1805`).
- `tool_library_import` lee y valida el archivo completo con `cam_store::tool_file::from_json` antes
  de escribir. `mode: "add"` saltea duplicados con `cam_store::tool_edit::is_duplicate_import`
  (id, nombre normalizado case-insensitive, o número) y escribe el conjunto final en una sola
  transacción (`replace_tools`); responde `{ added, skipped, replaced: 0 }`. `mode: "replace"`
  reemplaza toda la librería en una transacción y responde `{ added, skipped: 0, replaced }` donde
  `replaced` es la cantidad de herramientas que la librería tenía antes. Si el request lleva
  `expectedFingerprint` (confirmación de reemplazo), el comando compara la huella del archivo leído
  con la confirmada y, si no coincide, rechaza con `tool_import_changed_since_confirm` sin escribir
  nada: el archivo cambió desde que se revisó y hay que revisarlo otra vez. Un archivo inválido o
  ilegible devuelve un código `tool_import_*` propio y no modifica la librería.
- `tool_library_import_peek` lee y valida el archivo y devuelve `{ count, fingerprint }` (sin
  escribir nada). El frontend lo usa para nombrar cuántas herramientas trae el archivo en la
  confirmación de `Replace…` y para atar el import confirmado a los bytes exactos revisados.
- `tool_library_export` serializa la librería con `cam_store::tool_file::to_json` (formato
  `campilot-tool-library` v1) y la escribe en la ruta dada; responde `{ count }`.
- Un archivo de biblioteca que no existe todavía no es un error de lectura: se lee como biblioteca
  vacía, y solo la escritura crea o migra el archivo (`src-tauri/src/lib.rs:1361-1382`, `:1612-1624`).
  Toda negativa del store se mapea a `tool_invalid` con la frase del store
  (`src-tauri/src/lib.rs:1632-1639`).

## Conteo y verificación del registro

El registro `invoke_handler` (`src-tauri/src/lib.rs:1790-1820`, dentro de la función que empieza
en `:1788`) enumera **29** comandos, y hay
exactamente 30 atributos `#[tauri::command]` en el archivo, uno por entrada de la lista:

- Documento y archivos: 8.
- Estado CAM: 6.
- Mutaciones de autoría: 11.
- Biblioteca de herramientas: 8.

Total: **33**. Un comando que no esté en esa lista no existe para IPC aunque tenga su
`#[tauri::command]`, porque las pruebas invocan el mismo registro que envía la app
(`src-tauri/src/lib.rs:1844-1850`).

Un segundo `invoke_handler` aparece en las pruebas de `cam_operations`
(`src-tauri/src/lib.rs:4119`); es un arnés de prueba de un solo comando, no un registro adicional
de la aplicación.

## Open questions

- `TBD (owner: TBD)`: los códigos de error de `CommandErrorDto` no están enumerados en ningún
  catálogo central; las tablas de arriba se derivan del mapeo de cada comando y podrían crecer si
  un crate añade variantes. Falta una fuente única que los enumere.
- `TBD (owner: TBD)`: el contrato de IPC no declara versionado de payloads más allá de las etiquetas
  `schema` de cada DTO (`cam-document-status@1`, `cam-context@2`, `cam-operations@2`,
  `cam-output@1`, `cam-program@1`, `cam-program-file@1`); no hay política escrita de compatibilidad.
