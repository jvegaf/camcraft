---
title: Contrato de IPC de Tauri
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/src/program.rs
  - src-tauri/src/simulation.rs
  - src-tauri/src/board_geometry.rs
verified: e7138a6
status: current
---

# Contrato de IPC de Tauri

> **Documento mantenido a mano.** No lo genera ninguna herramienta: no hay OpenAPI, AsyncAPI ni
> esquema de IPC que generar. Su fuente real es el registro de handlers de
> `src-tauri/src/lib.rs:invoke_handler` (líneas 3570-3630) y el cuerpo de cada `#[tauri::command]`
> con los DTO que declara. Si el registro cambia y este documento no, este documento está obsoleto.

## Cómo se publica una respuesta

Cada comando devuelve `Result<T, CommandErrorDto>` —salvo `tool_kinds`, que devuelve el valor
directo (`src-tauri/src/lib.rs:tool_kinds`)— y vive en un `invoke_handler` único
(`src-tauri/src/lib.rs:3570`, `:invoke_handler`), compartido por la aplicación y por las pruebas que
invocan los comandos por IPC (`src-tauri/src/lib.rs:invoke_handler`; el arnés de prueba está en
`src-tauri/src/lib.rs:toolpath_app`, línea 8672). Un `Ok` llega al frontend como el valor de `T`; un
`Err` rechaza la promesa con el objeto serializado de `CommandErrorDto`:

```json
{ "code": "document_save_failed", "message": "…" }
```

`CommandErrorDto` se define en `src-tauri/src/lib.rs:CommandErrorDto` (`code: String`, `message:
String`, `#[serde(rename_all = "camelCase")]`). El código es estable y el mensaje es la
frase propia del crate que rechazó la operación, sin parafrasear (por ejemplo
`src-tauri/src/lib.rs:authoring_error`, `:geometry_error`). Desde el tramo 145 (T9, S21) todo
comando corre dentro de `catch_command_panics` (`src-tauri/src/lib.rs:3453`): un pánico no se
come — se escribe una entrada con su mensaje en el archivo de log del directorio de datos y la
ventana ve el texto — y cruza la frontera como un `Err` con el código `command_panicked`, cuyo
mensaje nombra la ruta del log.

Los DTO de entrada y salida usan `#[serde(rename_all = "camelCase")]`. Los DTO de entrada que
declaran además `deny_unknown_fields` son `AddToolpathRequestDto`, `SetToolpathSelectionRequestDto`,
`GeometryMoveRequestDto`, `GeometryDeleteRequestDto`, `GeometryCombineRequestDto`,
`GeometrySubtractRequestDto`, `GeometryJoinRequestDto`, `GeometryTrimRequestDto`,
`ToolSaveRequest`, `ToolCreateRequest`, `ToolDuplicateRequest`, `ToolImportRequest`,
`ToolExportRequest` (`src-tauri/src/lib.rs:721`, `:756`, `:770`, `:782`, `:790`, `:802`, `:816`,
`src-tauri/src/lib.rs:826`, `src-tauri/src/lib.rs:2391`, `src-tauri/src/lib.rs:2435`, `src-tauri/src/lib.rs:2443`, `src-tauri/src/lib.rs:2682`, `src-tauri/src/lib.rs:2694`), los de la
exportación, el script y los posts (`src-tauri/src/lib.rs:SettingsFileRequest`,
`src-tauri/src/export.rs:ExportWriteRequest`, `src-tauri/src/view.rs:ViewImageWriteRequest`,
`src-tauri/src/pdf.rs:PdfPrintRequest`, `src-tauri/src/script.rs:ScriptRunRequest`,
`src-tauri/src/posts.rs:PostSelectRequest`, `src-tauri/src/gcode.rs:GcodeOpenRequest`) y
`program::ProgramRequest` / `program::ProgramWriteRequest` (`src-tauri/src/program.rs:32`, `:54`): una clave de más se rechaza
en vez de ignorarse. `SettingsDto` es entrada de `update_settings` y **no** declara
`deny_unknown_fields` (`src-tauri/src/lib.rs:SettingsDto`), así que ahí una clave desconocida se
ignora.

Los nombres de argumento de las tablas son los de la firma Rust. Tauri los publica en camelCase al
frontend: la vista envía `layerId` (`src/lib/components/workbench/workbench.svelte.ts:611`) contra
el parámetro `layer_id` de `src-tauri/src/lib.rs:layer_set_visible`. El estado compartido
(`State<'_, AppRuntime>`) lo inyecta Tauri: no es un argumento del frontend, y los comandos que no
lo declaran (`tool_kinds`, `tool_library_import_peek`, `window_set_fullscreen`) no tocan ese estado
ni pueden responder `state_poisoned`.

Todos los comandos que tocan el estado comparten el código `state_poisoned` cuando el `Mutex`
interno quedó envenenado (`src-tauri/src/lib.rs:35`, `:CommandErrorDto::state_poisoned`).

## Ventana e importación

Dos comandos del tramo 145 viven fuera del documento: uno no toma `AppRuntime` y el otro lee una
etapa publicada junto al lock, sin tomarlo.

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `window_set_fullscreen` | `fullscreen: bool` | `bool` | `window_fullscreen_failed` | `src-tauri/src/lib.rs:window_set_fullscreen` |
| `import_progress` | — | `ImportProgressDto` | `state_poisoned` | `src-tauri/src/lib.rs:import_progress` |

## Información de la app y calculadora

Tres comandos del tramo 6 (ficha 149) tampoco tocan el documento: dos publican datos de la app y uno
hace aritmética pura. Ninguno toma `AppRuntime`, así que ninguno puede responder `state_poisoned`; el
único error que les queda es el `command_panicked` con que se envuelve todo comando.

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `app_info` | — | `AppInfoDto` | `command_panicked` | `src-tauri/src/lib.rs:app_info` |
| `bug_report_info` | — | `BugReportInfoDto` | `command_panicked` | `src-tauri/src/lib.rs:bug_report_info` |
| `vbit_isolation_depth` | `target_diameter_mm: f64`, `included_angle_deg: f64`, `tip_diameter_mm: f64` | `f64` | `vbit_depth_refused`, `command_panicked` | `src-tauri/src/lib.rs:vbit_isolation_depth` |

Forma de las respuestas (`src-tauri/src/lib.rs`):

| DTO | Campos | Línea |
|---|---|---|
| `AppInfoDto` | `schema` (`"cam-app-info@1"`), `version`, `documentSchema` | 519 |
| `BugReportInfoDto` | `schema` (`"bug-report-info@1"`), `version`, `system`, `logPath` (`null` cuando no hay log escrito) | 534 |

Notas de comportamiento, leídas del cuerpo de cada impl:

- `app_info` responde la versión del manifiesto de Tauri y el esquema del documento que este build lee
  y escribe. Ninguna de las dos se teclea: `tauri_manifest_version` parsea
  `src-tauri/tauri.conf.json`, embebido en el binario con `include_str!`, y `documentSchema` es
  `cam_model::DOCUMENT_SCHEMA`.
- `bug_report_info` responde la misma versión, el sistema del binario que corre (`{OS} ({ARCH})`, de
  `std::env::consts`, nunca de la página) y `logPath` **sólo cuando el archivo de log existe**:
  `written_log_path` filtra con `is_file`, así que antes del primer pánico es `null` y la ventana lo
  dice en vez de enseñar una ruta que no lleva a nada. El log es `camcraft.log` dentro del
  directorio de datos.
- `vbit_isolation_depth` no lleva fórmula propia: llama a `cam_cli::vbit_isolation_depth_mm`, el
  reexport de `cam_ops::vbit_isolation_depth_mm`, que es exactamente la ley que `cam-cli isolate`
  aplica a `--diameter` con `--vbit-angle` y `--vbit-tip` (la de `G-JOB-12`). Así la ventana y la CLI
  no pueden discrepar. Un rechazo llega con el código `vbit_depth_refused` y la frase del
  `GeomError`: entradas no finitas, ángulo fuera de (0, 180)°, diámetros negativos, o ancho objetivo
  menor que la punta.

## Documento y archivos

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `document_status` | — | `DocumentStatusDto` | `state_poisoned` | `src-tauri/src/lib.rs:document_status` |
| `new_document` | `confirmed: Option<bool>` | `DocumentStatusDto` | `document_unsaved`, `state_poisoned` | `src-tauri/src/lib.rs:new_document` |
| `open_document` | `path: String`, `confirmed: Option<bool>` | `DocumentStatusDto` | `document_unsaved`, `document_open_failed`, `state_poisoned` | `src-tauri/src/lib.rs:open_document` |
| `open_board_sources` | `path: String`, `confirmed: Option<bool>` | `BoardSourcesDto` | `document_unsaved`, `board_sources_import_failed`, `state_poisoned` | `src-tauri/src/lib.rs:open_board_sources` |
| `save_document` | `path: Option<String>` | `DocumentStatusDto` | `document_path_missing`, `document_save_failed`, `state_poisoned` | `src-tauri/src/lib.rs:save_document` |
| `autosave_document` | — | `DocumentStatusDto` | `document_save_failed`, `state_poisoned` | `src-tauri/src/lib.rs:autosave_document` |
| `list_recents` | — | `Vec<RecentProjectDto>` | `state_poisoned` | `src-tauri/src/lib.rs:list_recents` |
| `get_settings` | — | `SettingsDto` | `settings_version_unsupported`, `state_poisoned` | `src-tauri/src/lib.rs:get_settings` |
| `update_settings` | `settings: SettingsDto` | `SettingsDto` | `settings_units_invalid`, `settings_language_invalid`, `settings_dir_failed`, `settings_serialize_failed`, `settings_write_failed`, `settings_rename_failed`, `state_poisoned` | `src-tauri/src/lib.rs:update_settings` |
| `settings_export` | `request: SettingsFileRequest` | `()` | `settings_export_serialize_failed`, `settings_export_dir_failed`, `settings_export_write_failed`, `settings_export_rename_failed`, `state_poisoned` | `src-tauri/src/lib.rs:settings_export` |
| `settings_import` | `request: SettingsFileRequest` | `SettingsDto` | `settings_import_read_failed`, `settings_import_version_unsupported`, `settings_import_invalid`, `settings_dir_failed`, `settings_serialize_failed`, `settings_write_failed`, `settings_rename_failed`, `state_poisoned` | `src-tauri/src/lib.rs:settings_import` |

Forma de las respuestas (`src-tauri/src/lib.rs`):

| DTO | Campos | Línea |
|---|---|---|
| `DocumentStatusDto` | `schema` (`"cam-document-status@1"`), `documentSchema`, `dirty`, `path`, `layerCount`, `toolpathCount`, `boardWidthMm`, `boardHeightMm`, `boardThicknessMm` | 430 |
| `BoardSourcesDto` | `schema` (`"cam-board-sources@1"`), `document`, `importedCount`, `unrecognizedCount`, `warningCount` | 449 |
| `RecentProjectDto` | `name`, `path`, `lastOpened` | 44 |
| `WindowGeometryDto` | `x`, `y`, `width`, `height` (físicos), `maximized` | 107 |
| `SettingsDto` | `theme`, `postProcessorPath` (`null` mientras no se haya elegido un `.pp`), `window` (`WindowGeometryDto` de la última ventana cerrada), `autosave`, `gridX`, `gridY`, `snapMax`, `workspace` (doble opcional: `null` presente es «Off»), `units` (`"mm"` \| `"in"`), `unitsPrecision`, `language` (`"en"` \| `"es"`), `machining` (`MachiningSettingsDto` opcional), `version` | 175 |
| `MachiningSettingsDto` | `diameterMm`, `feedMmPerMin`, `plungeMmPerMin`, `spindleRpm`: cada uno opcional, `null`/ausente es «no enviado» | 160 |
| `SettingsFileRequest` | `path` | 271 |
| `ImportProgressDto` | `schema` (`"cam-import-progress@1"`), `active`, `stage` (`"reading"` \| `"applying"` \| `null` sin import en curso) | 3324 |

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
  (`src-tauri/src/lib.rs:41`).
- El directorio de datos se decide una vez al arrancar: si `CAMCRAFT_DATA_DIR` está definida y no
  vacía es ese directorio; si no, `app_data_dir()/camcraft` (`src-tauri/src/lib.rs:data_dir_from`,
  `:DATA_DIR_ENV`). Ahí caen `settings.json`, `recents.json`, `tools.sqlite` y el log, y ninguno en el
  directorio por defecto cuando la variable mueve la instalación. Una variable vacía cuenta como no
  definida (`src-tauri/src/lib.rs:3366-3380`).
- **Los tres comandos que sustituyen el documento** — `new_document`, `open_document` y
  `open_board_sources` — llevan `confirmed: Option<bool>` desde el tramo 145 (S14): la clave es
  opcional en el cable y **ausente es no confirmado**, así que un llamador que no la manda sigue
  funcionando igual que antes. Con el documento abierto modificado (`dirty: true`) y sin
  confirmación, los tres responden `document_unsaved` antes de tocar nada y el documento abierto no
  cambia (`src-tauri/src/lib.rs:may_replace_document`, `:document_unsaved_refusal`); el import no
  confirmado no consume ni el progreso ni el archivo. La ventana pide la confirmación con un diálogo
  antes de reintentar y reenvía `confirmed: true`
  (`src/routes/workbench/+page.svelte:225-260`).
- `autosave_document` es el tic que la página ofrece en un temporizador (145 T5, S14); sus reglas
  deciden si escribe: con `autosave` distinto de `true`, con el documento limpio o sin ruta a la
  que escribir, no hace nada y responde el estado tal cual; sólo con autoguardado activo, documento
  modificado y ruta escribe por el mismo camino que `save_document` (`save_into`), de modo que un
  fallo de escritura responde `document_save_failed` y no trunca el archivo previo
  (`src-tauri/src/lib.rs:autosave_document_impl`).
- `window_set_fullscreen` entra y sale de pantalla completa (145 T2, S7): el estado es de la
  **ventana**, nunca del documento — el comando no toma `AppRuntime`, así que no tiene camino a
  una escritura del documento, un paso de historial ni al archivo de preferencias — y responde el
  estado que aplicó para que la ribbon lo refleje; un gestor de ventanas que rechaza el cambio
  responde `window_fullscreen_failed` (`src-tauri/src/lib.rs:window_set_fullscreen`). La geometría
  de la ventana, en cambio, sí se persiste: `SettingsDto.window` guarda la geometría externa de la
  última ventana cerrada y el arranque la restaura
  (`src-tauri/src/lib.rs:persist_window_geometry`, `:restore_window_geometry`).
- `import_progress` es el progreso polleado de una importación de board-sources (145 T7, S19): no
  hay canal de eventos, oyente ni dependencia nueva — un comando y un byte detrás de él. La etapa
  de la importación vive junto al lock del runtime (`AppRuntime`'s `AtomicU8`), escrita y leída sin
  tomar el mutex, de modo que el progreso responde mientras la importación lo tiene o espera por
  él; el payload es `{ schema: "cam-import-progress@1", active, stage }` con `stage` `"reading"`
  mientras se lee y parsea, `"applying"` mientras se aplica al documento abierto, y `null` con
  `active: false` entre importaciones (`src-tauri/src/lib.rs:import_progress_impl`,
  `:ImportStage`).
- `SettingsDto` lleva `theme` (por defecto `"dark"`, `src-tauri/src/lib.rs:221`) y las preferencias
  del tramo 145 (T4–T6): `postProcessorPath`, la ruta del último `.pp` elegido —en el export o
  en el selector de `ProgramWindow`, que lo escribe con `select_post`
  (`src-tauri/src/lib.rs:153-157`); `window`, la geometría física de la última
  ventana cerrada (`WindowGeometryDto`); `autosave`, el flag del tic (145 T5, S14); `gridX`,
  `gridY`, `snapMax` y `workspace`, la rejilla, el snapping y la página del lienzo (145 T6, S16);
  `units` (`"mm"` \| `"in"`), `unitsPrecision` y `language` (`"en"` \| `"es"`), las unidades y el
  idioma de la copia (145 T6, S17 + S18). Todas menos `theme` son `#[serde(default)]` con
  `skip_serializing_if` cuando son opcionales, por la misma razón que la ruta: las superficies del
  tema envían sólo `theme` (`src/lib/ds/theme.ts`, `SettingsDialog`), así que una escritura parcial
  debe distinguirse de un «no enviado», y un `update_settings` sin una clave conserva la guardada
  (`src-tauri/src/lib.rs:update_settings_impl`). `workspace` es doble opcional: una clave presente
  con `null` es un valor —«Off»— y limpia, no conserva
  (`src-tauri/src/lib.rs:deserialize_workspace_presence`). Un `units` o `language` que la app no
  declara se rechaza antes de reparar o escribir nada, con su código propio
  (`settings_units_invalid`, `settings_language_invalid`; `src-tauri/src/lib.rs:validate_units`,
  `:validate_language`), y el archivo de settings lleva una etiqueta `version` escrita en cada
  guardado que `get_settings` reclama: una versión desconocida responde
  `settings_version_unsupported` y la interfaz arranca con los valores por defecto
  (`src-tauri/src/lib.rs:load_settings`). `machining` guarda los valores que el diálogo de programa
  recuerda entre sesiones —diámetro, avance, plunge y husillo—; cada campo es opcional y ausente
  significa «no enviado», así que una escritura del tema no olvida el conjunto guardado
  (`src-tauri/src/lib.rs:MachiningSettingsDto`, `:update_settings_impl`).
- `settings_export` escribe el `SettingsDto` vigente, con sus valores efectivos y su etiqueta de
  versión, en la ruta elegida: el archivo es exactamente lo que una instalación nueva importa
  (`src-tauri/src/lib.rs:settings_export_impl`). `settings_import` lo lee y lo valida antes de
  escribir nada; un archivo inválido responde `settings_import_invalid`, uno de versión
  desconocida `settings_import_version_unsupported`, y las preferencias vigentes y su archivo
  quedan como estaban. Uno válido se escribe con el mismo escritor atómico de toda preferencia y
  solo después cambia el runtime (`src-tauri/src/lib.rs:settings_import_impl`). La página reutiliza
  `postProcessorPath` como el post del export y abre el diálogo sólo cuando no hay ninguno guardado;
  la ruta elegida se guarda antes de `cam_program_write`, para que un export que el comando rechaza
  no olvide el archivo que la persona sí eligió
  (`src/routes/workbench/+page.svelte:handleExportGcode`).

## Estado CAM

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `cam_context` | — | `CamContextDto` | `state_poisoned` | `src-tauri/src/lib.rs:cam_context` |
| `board_geometry` | — | `board_geometry::BoardGeometryDto` | `state_poisoned` | `src-tauri/src/lib.rs:board_geometry` |
| `entity_check` | `request: EntityCheckRequestDto` | `EntityCheckDto` | `entity_check_unknown_layer`, `entity_check_unknown_entity`, `entity_check_not_a_contour`, `state_poisoned` | `src-tauri/src/lib.rs:entity_check` |
| `cam_operations` | — | `CamOperationsDto` | `state_poisoned`, `operation_type_missing` | `src-tauri/src/lib.rs:cam_operations` |
| `cam_output` | — | `CamOutputDto` | `state_poisoned` | `src-tauri/src/lib.rs:cam_output` |
| `cam_simulation` | — | `simulation::SimulationDto` | `no_document`, `simulation_grid_refused`, `tool_library_path_missing`, `tool_library_unreadable`, `toolpath_generate_failed`, `state_poisoned` | `src-tauri/src/lib.rs:cam_simulation` |
| `cam_program` | `request: program::ProgramRequest` | `program::ProgramDto` | `tool_library_path_missing`, `tool_library_unreadable`, `state_poisoned`, `no_toolpaths`, `post_not_selected`, `post_unreadable`, `post_invalid`, `toolpath_generate_failed`, `program_emit_failed` | `src-tauri/src/lib.rs:cam_program` |
| `cam_program_write` | `request: program::ProgramWriteRequest` | `program::ProgramFileDto` | los de `cam_program` más `program_write_failed` | `src-tauri/src/lib.rs:cam_program_write` |

- `cam_context` publica `schema: "cam-context@2"`, `layerNames` (los ids de capa, conservados para
  consumidores previos), `layers` (por capa: `id`, `effectiveName`, `role`, `side`, `color` (el
  color de display tal como el modelo lo guarda, `#RRGGBB`; publicado, nunca re-derivado, para que
  el formulario de capa lea lo que el documento tiene, 145 T5, S15), `visible`,
  `entityCount`, `authorableOperations` y `provenance` con `file`, `format`, `date` y `hash`),
  `material` (`None` porque el modelo no lo guarda), `stockWidthMm`/`stockHeightMm`/
  `stockThicknessMm` del board del documento y `setupOrigin`/`setupSideUp`
  (`src-tauri/src/lib.rs:CamContextDto`, `:cam_context_impl`).
- `authorableOperations` es la lista de operaciones que la capa puede llevar, en el orden de la matriz
  y con los tags serde del modelo (`isolation`, `non_copper_clear`, `cutout`, `drilling`, `panelize`;
  desde el tramo 146, O21 S18). No es una regla nueva: la matriz vive junto a la guarda que rechaza
  al enviar (`cam_app::authoring::OPERATION_REQUIREMENTS`) y el campo es su proyección sobre la capa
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
  `id`, `name`, `role`, `side`, `visible`, `color`, `bounds`, `contours` (`{ id, points, closed }`, con
  los puntos como `x0, y0, x1, y1, …` y sin repetir el primero en un contorno cerrado), `drills`
  (`{ id, x, y, diameter }`) y `slots` (`{ id, x1, y1, x2, y2, width }`) (`src-tauri/src/board_geometry.rs`).
  Cada primitiva lleva el `id` de la entidad que la produjo — es el mismo id por el que la
  selección y el borrado preguntan (145 T3/T8, S8 + S20).
  Los arcos se aplanan con error de cuerda máximo de 0.01 mm
  (`board_geometry::ARC_FLATTEN_TOLERANCE_MM`) y nunca en menos de 8 segmentos
  (`board_geometry::MIN_ARC_SEGMENTS`, privado).
- `entity_check` diagnostica la entidad seleccionada (tramo 4, O23 S5). Pide `{ layerId, entityId }`
  (`EntityCheckRequestDto`: los mismos ids que `board_geometry` publica por primitiva y por los
  que un clic selecciona) y responde `schema: "cam-entity-check@1"` con `layerId`, `entityId`,
  `openGapMm` (el hueco entre los extremos de un contorno abierto, en mm; ausente si está
  cerrado), `intersections` (cada auto-intersección con `x`, `y` y el par de segmentos
  `first`/`second`) y `degenerateSegments` (los índices de los segmentos más cortos que la
  tolerancia) (`src-tauri/src/lib.rs:EntityCheckDto`, `:EntityIntersectionDto`). Los números son
  exactamente los que `cam_geom::validate::inspect` calcula bajo la tolerancia estándar — la
  misma llamada que imprime `cam-cli check` —, así que panel y CLI nombran los mismos problemas
  con los mismos números por construcción; el comando no lleva cadenas formateadas, cada parte
  imprime las suyas (`src-tauri/src/lib.rs:entity_check_impl`). Rechaza con código propio la
  capa que no está en el documento (`entity_check_unknown_layer`), la entidad que no está en la
  capa (`entity_check_unknown_entity`) y la entidad sin contorno que inspeccionar
  (`entity_check_not_a_contour`): ninguna toca el documento, es un diagnóstico de lectura. El
  organismo `EntityDiagnostics` lo invoca mientras hay entidad seleccionada y rehace la petición
  cuando cambia la revisión del tablero
  (`src/lib/components/organisms/EntityDiagnostics.svelte:91-107`).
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
  documento, no una corrida) y `simulation`/`export`. `simulation` es `{ "state": "ran", "summary":
  "<n> triangles" }` cuando el documento abierto se simula, y `{ "state": "notRunYet" }` cuando no
  hay documento abierto o el barrido no pudo terminar; `export` sigue siendo `{ "state":
  "notAvailableInBuild" }` porque `Document` no guarda registro de exportación y el build de
  escritorio no enlaza `cam-export` (`src-tauri/src/lib.rs:CamOutputDto`, `:cam_output_impl`).
  `CamStepStateDto` declara tres estados —`notAvailableInBuild`, `notRunYet` y `ran` con
  `summary`—; `simulation` produce `notRunYet` o `ran` y `export` sólo el primero
  (`src-tauri/src/lib.rs:CamStepStateDto`).
- `cam_simulation` publica la superficie simulada del documento abierto, ya proyectada para el
  preview 3D: `schema: "cam-simulation@1"`, `triangleCount` (la cifra que resume `cam_output`),
  `streamTimeS` (el tiempo de máquina del mismo stream que publica `cam_program`, de
  `MoveStream::seconds_for`), `moves` (movimientos que barrió), `crashes` (rápidos que terminaron
  por debajo del material), `vertices` y `triangles` (`src-tauri/src/simulation.rs:SimulationDto`).
  Cada vértice es `{ x, y, depth }` (`SimulationVertexDto`): píxeles desde el borde izquierdo y
  superior del área fija de 800×600, y profundidad en milímetros a lo largo del eje de vista, mayor
  cuanto más lejos del ojo; `triangles` son índices a `vertices`, del más lejano a la cámara primero.
  No es un segundo camino de autoría: barre el mismo `MoveStream` que emite `cam_program`
  (`assembled_stream`) sobre el stock del documento, con la celda por defecto de `cam-sim`, y la
  malla la construye y proyecta `cam-view`. Rechaza `no_document` cuando no hay documento abierto,
  `simulation_grid_refused` cuando la retícula no cubre el stock, y propaga
  `tool_library_path_missing`, `tool_library_unreadable`, `toolpath_generate_failed` y
  `state_poisoned`.
- `cam_program` emite el documento completo y devuelve el texto y las cifras del movimiento
  (`ProgramDto`: `schema` (`"cam-program@2"`), `text`, `lines`, `blocks`, `totalTimeS`,
  `travelMm`, `cutMm`; `src-tauri/src/program.rs:38-56`). No escribe nada. Las tres cifras son
  del **mismo stream** del que salió el texto: `totalTimeS` es el tiempo de máquina que
  `cam_move::MoveStream::seconds_for` calcula para él, y `travelMm`/`cutMm` son las dos mitades
  de la distancia que recorre la herramienta —sin cortar y cortando— según
  `MoveStream::travel_length` y `MoveStream::cut_length`
  (`src-tauri/crates/cam-move/src/lib.rs:335`, `:371`, `:302`). El texto del programa lleva
  además la parametría de nivel programa que el documento declara en `Document.setup`
  (`cam_model::ProgramSetup`, `src-tauri/crates/cam-model/src/lib.rs:191-209`): la pausa
  `dwell`, el aparcamiento final `end_xy`/`end_z`, el sentido `spindle` y el
  `optimize_order` —nada de esto lo inventa el emisor.
  `cam_program_write` emite el mismo texto y lo escribe entero o nada en `outPath`
  (`ProgramFileDto`: `schema` (`"cam-program-file@1"`), `path`, `lines`, `blocks`;
  `src-tauri/src/program.rs:ProgramWriteRequest`, `:write_whole`). Ambas piden `postPath` (la ruta
  del `.pp` que devolvió el diálogo del host) y el orden de rechazos es: biblioteca de herramientas
  ilegible o sin ruta (`tool_library_unreadable`, `tool_library_path_missing`), estado envenenado,
  sin toolpaths `no_toolpaths`, sin post `post_not_selected`, post ilegible `post_unreadable`, post
  inválido `post_invalid`, toolpath que no genera `toolpath_generate_failed`, dialecto que no puede
  emitir `program_emit_failed` (`src-tauri/src/program.rs:render`). `program_write_failed` solo
  aparece en la escritura, que ocurre después de que el programa exista como texto.
- `cam_program_write` **ya no es el único de los dos que el frontend invoca**: `Export G-code`
  (grupo `Job` del ribbon) llama `handleExportGcode` (`src/routes/workbench/+page.svelte`),
  que toma `postPath` del `postProcessorPath` guardado y sólo abre el diálogo filtrado a `.pp`
  cuando no hay ninguno (la elección explícita del selector de `ProgramWindow` también vive ahí,
  escrita por `select_post`); `outPath` sale de un diálogo de guardado filtrado a `.gcode` y `.nc`,
  y sólo entonces invoca el comando con `{ request: { postPath, outPath } }`. Una cancelación en
  el diálogo que se abra no invoca nada. Y `cam_program` tiene consumidor desde el tramo 146 (O20, S15): la ventana de
  código `ProgramWindow`, montada en el layout raíz y abierta por el comando `Code editor` del
  ribbon (`Shift+E`, siempre disponible —un documento sin toolpath es una negativa que la
  ventana dice, no un comando que se deshabilita—). La ventana invoca `cam_program` con la ruta
  del `.pp` que los ajustes recordaron del último export, muestra el texto con sus tres cifras,
  y relee a demanda con `Refresh`; cada apertura limpia lo que la sesión anterior dejó en
  pantalla y cada lectura lleva una guardia de generación para que una respuesta en vuelo vieja
  no pise una nueva (`src/lib/components/organisms/ProgramWindow.svelte:10-16`,
  `src/lib/components/organisms/ProgramWindow.svelte:54-79`, `openProgram` en `src/lib/components/workbench/workbench.svelte.ts:385`,
  `src/lib/components/organisms/RibbonToolbar.svelte:331`, `src/routes/+layout.svelte:29`).

## Exportación, script y posts

Los siete comandos del tramo 5 (ficha 148) que no mutan la autoría del documento: escribir el
intercambio del documento o de la vista, imprimir a PDF, correr un script, listar y elegir post, y
abrir un G-code existente.

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `document_export_write` | `request: export::ExportWriteRequest` | `export::ExportFileDto` | `export_refused`, `export_write_failed`, `state_poisoned` | `src-tauri/src/lib.rs:document_export_write` |
| `view_image_write` | `request: view::ViewImageWriteRequest` | `view::ViewImageDto` | `view_bytes_invalid`, `view_bytes_too_large`, `view_write_failed` | `src-tauri/src/lib.rs:view_image_write` |
| `pdf_print_write` | `request: pdf::PdfPrintRequest` | `pdf::PdfFileDto` | `pdf_refused`, `pdf_write_failed`, `state_poisoned` | `src-tauri/src/lib.rs:pdf_print_write` |
| `script_run` | `request: script::ScriptRunRequest` | `script::ScriptRunDto` | `script_failed`, `state_poisoned` | `src-tauri/src/lib.rs:script_run` |
| `list_posts` | — | `posts::PostCatalogDto` | `posts_dir_unreadable`, `state_poisoned` | `src-tauri/src/lib.rs:list_posts` |
| `select_post` | `request: posts::PostSelectRequest` | `SettingsDto` | `post_unreadable`, `post_invalid`, `settings_dir_failed`, `settings_serialize_failed`, `settings_write_failed`, `settings_rename_failed`, `state_poisoned` | `src-tauri/src/lib.rs:select_post` |
| `open_gcode` | `request: gcode::GcodeOpenRequest` | `gcode::GcodeSummaryDto` | `gcode_unreadable`, `gcode_invalid` | `src-tauri/src/lib.rs:open_gcode` |

Forma de los payloads:

| DTO | Campos | Línea |
|---|---|---|
| `ExportWriteRequest` | `outPath` | `src-tauri/src/export.rs:28` |
| `ExportFileDto` | `schema` (`"cam-export-file@1"`), `path`, `bytes` | `src-tauri/src/export.rs:36` |
| `ViewImageWriteRequest` | `outPath`, `pngBase64` (el PNG que codificó el webview, en base64 como lo escribe `toDataURL` tras su prefijo) | `src-tauri/src/view.rs:49` |
| `ViewImageDto` | `schema` (`"cam-view-image@1"`), `path`, `bytes` | `src-tauri/src/view.rs:38` |
| `PdfPrintRequest` | `outPath` | `src-tauri/src/pdf.rs:24` |
| `PdfFileDto` | `schema` (`"cam-pdf-file@1"`), `path`, `bytes` | `src-tauri/src/pdf.rs:32` |
| `ScriptRunRequest` | `scriptPath` | `src-tauri/src/script.rs:19` |
| `ScriptRunDto` | `schema` (`"cam-script-run@1"`), `report`, `notices` | `src-tauri/src/script.rs:27` |
| `PostSelectRequest` | `path` (la ruta del `.pp` o el id `builtin:` de la entrada elegida) | `src-tauri/src/posts.rs:41` |
| `PostCatalogEntryDto` | `name`, `path`, `builtin` | `src-tauri/src/posts.rs:49` |
| `PostCatalogDto` | `schema` (`"cam-post-catalog@1"`), `posts` | `src-tauri/src/posts.rs:61` |
| `GcodeOpenRequest` | `path` | `src-tauri/src/gcode.rs:18` |
| `GcodeSummaryDto` | `schema` (`"cam-gcode@1"`), `path`, `moves`, `seconds` | `src-tauri/src/gcode.rs:26` |

- `document_export_write` produce los bytes con la misma entrada que `cam-cli export --format dxf`
  (`cam_export::export_bytes` sobre el documento abierto) y los escribe en `outPath`; un documento
  que el formato no lleva se rechaza con `export_refused` y el mensaje propio del crate
  (`"dxf refused: <motivo>"`), sin tocar el destino (`src-tauri/src/export.rs:export_write_impl`).
  La escritura es entera o nada, por el mismo `write_whole` del programa
  (`src-tauri/src/program.rs:write_whole`).
- `view_image_write` no toma `AppRuntime`: escribe la captura que el webview codificó y no toca el
  documento. La captura cruza como `pngBase64` y el host la decodifica una vez; antes de escribir
  valida el PNG entero —cada chunk con su tipo, longitud y CRC-32, `IHDR` primero e `IEND` al
  final— y rechaza con `view_bytes_invalid` lo que no lo sea. Un payload de más de 64 MiB se
  rechaza con `view_bytes_too_large`, comprobado antes de asignar nada. En ambos casos el archivo
  elegido no se reemplaza. Lo que escribió el navegador se guarda tal cual, sin re-codificar ni
  reescalar (`src-tauri/src/view.rs:view_image_write_impl`).
- `pdf_print_write` imprime el documento abierto, una página por toolpath, con los bytes de
  `cam_export::pdf::export`; un documento sin nada que imprimir o un toolpath que el PDF no puede
  llevar se rechaza con `pdf_refused` y el mensaje del crate (`"pdf refused: <motivo>"`), sin tocar
  el destino (`src-tauri/src/pdf.rs:pdf_print_write_impl`).
- `list_posts` ofrece los dialectos que el crate incorpora primero y después cada `.pp` del
  directorio de datos, por nombre de archivo; un `.pp` inválido también se lista, nombrado por su
  archivo, porque el rechazo ocurre al elegirlo. Un directorio de datos ausente lista solo los
  incorporados; otro fallo de lectura es `posts_dir_unreadable` y no silencio
  (`src-tauri/src/posts.rs:list_posts_impl`, `:data_dir_posts`).
- `select_post` lee la entrada elegida y la valida con `parse_post` **antes** de guardarla: un `.pp`
  ilegible es `post_unreadable` y uno inválido `post_invalid`, ambos nombrando el archivo, y el post
  vigente en el runtime y en `settings.json` queda como estaba. Una elección válida se escribe con
  el mismo archivo de preferencias y responde el `SettingsDto` resultante
  (`src-tauri/src/posts.rs:select_post_impl`).
- `script_run` corre el `.cam` sobre el documento abierto con el mismo motor que `cam-cli script`
  (`cam_cli::script::run_script_on_open`): `open` se acepta como no-op porque el documento ya es el
  que el script nombra, `save` se rechaza porque el documento es del host, y el reporte y el
  diagnóstico `line L:C` son los del motor. La corrida es una transacción sobre una copia: el
  documento abierto solo se reemplaza si terminó bien y cambió algo; un fallo lo deja intacto y
  responde `script_failed` con el mensaje del motor (`src-tauri/src/script.rs:script_run_impl`).
- `open_gcode` lee un programa existente y responde su resumen (`moves` y `seconds`, el tiempo que
  `cam_move::MoveStream::seconds_for` calcula para el stream reconstruido). No es `open_document`:
  no reemplaza el documento abierto. Un archivo ilegible es `gcode_unreadable` con su ruta, y una
  línea que el lector no entiende rechaza el programa entero con `gcode_invalid` y el diagnóstico
  `line N: … : <texto>` del lector (`src-tauri/src/gcode.rs:open_gcode_impl`).

## Mutaciones de autoría

Las diecisiete mutaciones viven en el mismo registro. Seis —`toolpath_add`, `toolpath_set_selection`,
`toolpath_set_operation`, `toolpath_set_name`, `toolpath_set_tool`, `toolpath_delete`— responden el
mismo payload que publica `cam_operations` (la lista entera de toolpaths,
`src-tauri/src/lib.rs:operations`). Once —`geometry_move`, `geometry_delete`,
`geometry_combine`, `geometry_subtract`, `geometry_join`, `geometry_trim`, `layer_set_visible`,
`layer_rename`, `layer_set_role`, `layer_set_side`, `layer_set_color`— responden `GeometryEditDto`, el estado del documento tras
el paso de undo (`src-tauri/src/lib.rs:geometry_edit_impl`). Un rechazo de autoría se mapea a un
código estable (`authoring_error`, `src-tauri/src/lib.rs:1366`):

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
| `layer_rename` | `layer_id: String`, `name: String` | `GeometryEditDto` | `layer_unknown`, `layer_name_empty`, `layer_name_duplicate`, los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:layer_rename` |
| `layer_set_role` | `layer_id: String`, `role: cam_model::LayerRole` | `GeometryEditDto` | `layer_unknown`, los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:layer_set_role` |
| `layer_set_side` | `layer_id: String`, `side: cam_model::Side` | `GeometryEditDto` | `layer_unknown`, los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:layer_set_side` |
| `layer_set_color` | `layer_id: String`, `color: String` | `GeometryEditDto` | `layer_unknown`, `layer_color_invalid`, los de `geometry_error`, `state_poisoned` | `src-tauri/src/lib.rs:layer_set_color` |

Forma de los payloads (`src-tauri/src/lib.rs`):

| DTO | Campos | Línea |
|---|---|---|
| `AddToolpathRequestDto` | `toolpathId`, `name`, `entityIds?`, `layerId?`, `toolId`, `toolNumber`, `operation` | 721 |
| `SetToolpathSelectionRequestDto` | `toolpathId`, `entityIds?`, `layerId?` | 756 |
| `GeometryMoveRequestDto` | `entityIds`, `dx`, `dy` | 770 |
| `GeometryDeleteRequestDto` | `entityIds` | 782 |
| `GeometryCombineRequestDto` | `entityIds`, `toleranceMm`, `firstEntityIndex` | 790 |
| `GeometrySubtractRequestDto` | `minuendId`, `subtrahendId`, `toleranceMm`, `firstEntityIndex` | 802 |
| `GeometryJoinRequestDto` | `entityIds`, `toleranceMm` | 816 |
| `GeometryTrimRequestDto` | `targetId`, `cutterId`, `toleranceMm`, `firstEntityIndex` | 826 |
| `GeometryEditDto` (salida) | `schema` (`"cam-geometry@1"`), `document`, `historyDepth`, `canUndo`, `canRedo`, `createdEntities`, `removedEntities` | 840 |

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
`src-tauri/src/lib.rs:layer_set_visible`). Cada propiedad escribible de una capa tiene su propio
mapeador de rechazo junto a su comando (145 T5, S15): `layer_rename` rechaza el nombre vacío y el
duplicado con `layer_name_empty` y `layer_name_duplicate` (`layer_rename_error`), `layer_set_role`
y `layer_set_side` sólo conocen la capa desconocida — el rol y el lado cruzan como los enums del
modelo, así que el variante no puede llevar un valor que el documento rechace —
(`layer_role_error`, `layer_side_error`), y `layer_set_color` añade `layer_color_invalid` para un
color que no es `#RRGGBB` (`layer_color_error`); todo lo demás cae en el mapa de geometría, y
ninguna de las cuatro escribe nada antes de un rechazo: sin paso de historial, sin flag de
modificación.

Un rechazo de geometría se mapea así (`geometry_error`, `src-tauri/src/lib.rs:1084`):

| Código | Variante de `cam_app::CommandError` |
|---|---|
| `geometry_entity_cited` | `EntityCitedByToolpath` |
| `geometry_entity_open_contour` | `OpenContour` |
| `geometry_entity_unknown` | `UnknownEntity` |
| `geometry_edit_refused` | cualquier otra |

`layer_set_visible` añade un mapeo previo: `UnknownLayer` sale como `layer_unknown` y todo lo demás
cae en el mapa de geometría (`layer_visibility_error`, `src-tauri/src/lib.rs:1223`).

## Biblioteca de herramientas

La biblioteca es de la aplicación, no del documento: un `tools.sqlite` por instalación dentro del
directorio de datos (`TOOL_LIBRARY_FILE`, `src-tauri/src/lib.rs:1982`). Las escrituras pasan por un
lock de proceso (`TOOL_LIBRARY_WRITE`, `src-tauri/src/lib.rs:1995`, tomado por
`with_tool_library_write`, `src-tauri/src/lib.rs:2477`).

| Comando | Argumentos (firma Rust) | Retorno | Errores que propaga | Fuente |
|---|---|---|---|---|
| `tool_library_tree` | — | `ToolTreeDto` | `tool_library_path_missing`, `tool_library_unreadable`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_tree` |
| `tool_detail` | `id: String` | `Option<ToolDetailDto>` (`null` si no existe) | `tool_library_path_missing`, `tool_library_unreadable`, `state_poisoned` | `src-tauri/src/lib.rs:tool_detail` |
| `tool_library_save` | `request: ToolSaveRequest` | `ToolDetailDto` | `tool_library_write_poisoned`, `tool_not_found`, `tool_kind_unknown`, `tool_invalid`, `tool_library_unwritable`, `tool_library_unreadable`, `tool_library_path_missing`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_save` |
| `tool_library_create` | `request: ToolCreateRequest` | `ToolDetailDto` | `tool_library_write_poisoned`, `tool_library_path_missing`, `tool_library_unwritable`, `tool_library_unreadable`, `tool_invalid`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_create` |
| `tool_library_duplicate` | `request: ToolDuplicateRequest` | `ToolDetailDto` | los de `tool_library_create` más `tool_not_found` | `src-tauri/src/lib.rs:tool_library_duplicate` |
| `tool_library_import` | `request: ToolImportRequest` | `ToolLibraryImportDto` | `tool_import_unreadable`, `tool_import_malformed_json`, `tool_import_not_library`, `tool_import_unsupported_version`, `tool_import_unknown_kind`, `tool_import_unknown_destination`, `tool_import_invalid_tool`, `tool_import_fingerprint_required`, `tool_import_changed_since_confirm`, `tool_library_write_poisoned`, `tool_library_unreadable`, `tool_library_unwritable`, `tool_library_path_missing`, `tool_invalid`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_import` |
| `tool_library_import_peek` | `request: ToolImportRequest` | `ToolLibraryImportPeekDto` | `tool_import_unreadable`, `tool_import_malformed_json`, `tool_import_not_library`, `tool_import_unsupported_version`, `tool_import_unknown_kind`, `tool_import_invalid_tool` | `src-tauri/src/lib.rs:tool_library_import_peek` |
| `tool_library_export` | `request: ToolExportRequest` | `ToolLibraryExportDto` | `tool_export_serialize_failed`, `tool_export_write_failed`, `tool_library_unreadable`, `tool_library_path_missing`, `state_poisoned` | `src-tauri/src/lib.rs:tool_library_export` |
| `tool_kinds` | — | `Vec<ToolKindDto>` | — (no devuelve `Result`) | `src-tauri/src/lib.rs:tool_kinds` |

Forma de los payloads (`src-tauri/src/lib.rs`):

| DTO | Campos | Línea |
|---|---|---|
| `ToolTreeDto` | `schema` (`"tool-tree@1"`), `groups` (cada grupo con `kind`, `label`, `count` y `tools`; cada tool con `id`, `number`, `name`, `meta`) | 2126 |
| `ToolDetailDto` | `schema` (`"tool-detail@1"`), `id`, `name`, `kind`, `kindLabel`, `number`, `diameterMm`, `flutes`, `cutLengthMm`, `shankMm`, `overallLengthMm`, `includedAngleDeg`, `flatDiameterMm`, `tipRadiusMm`, `spindleRpm`, `cutFeedMmPerMin`, `plungeFeedMmPerMin`, `stepoverMm`, `stepoverPercent` | 2216 |
| `ToolKindDto` | `schema` (`"tool-kind@1"`), `slug`, `label` | 2309 |
| `ToolSaveRequest` | `id`, `name`, `number`, `flutes`, `kind?` y las siete claves geométricas tri-state | 2391 |
| `ToolCreateRequest` | `name` | 2435 |
| `ToolDuplicateRequest` | `id` | 2443 |
| `ToolImportRequest` | `path`, `mode` (`"add"` \| `"replace"`), `expectedFingerprint?` (obligatorio al reemplazar una biblioteca que ya tiene herramientas) | 2682 |
| `ToolExportRequest` | `path` | 2694 |
| `ToolLibraryImportDto` | `schema` (`"tool-library-import@1"`), `added`, `skipped`, `replaced` | 2700 |
| `ToolLibraryExportDto` | `schema` (`"tool-library-export@1"`), `count` | 2710 |
| `ToolLibraryImportPeekDto` | `schema` (`"tool-library-import-peek@1"`), `count`, `fingerprint` | 2719 |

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
  vacía, y solo la escritura crea o migra el archivo (`src-tauri/src/lib.rs:2064`, `:2353`). Toda
  negativa del store se mapea a `tool_invalid` con la frase del store
  (`src-tauri/src/lib.rs:tool_write_error`).

## Conteo y verificación del registro

El registro `invoke_handler` (`src-tauri/src/lib.rs:invoke_handler`, líneas 3572-3632) enumera
**57** comandos, y hay exactamente 57 entradas — y 58 atributos `#[tauri::command]` en el archivo:
el que no está en el registro es `panic_probe`, que sólo registra el arnés de prueba de pánicos
(`app_with_panic_probe`, `src-tauri/src/lib.rs:12061`), nunca la aplicación. Por grupos:

- Documento y archivos: 11 (los 9 anteriores más `settings_export` y `settings_import`).
- Estado CAM: 8.
- Exportación, script y posts: 7 (`document_export_write`, `view_image_write`, `pdf_print_write`,
  `script_run`, `list_posts`, `select_post`, `open_gcode`).
- Mutaciones de autoría: 17.
- Biblioteca de herramientas: 9.
- Ventana: 1 (`window_set_fullscreen`).
- Importación: 1 (`import_progress`).
- Información y calculadora: 3 (`app_info`, `bug_report_info`, `vbit_isolation_depth`).

Total: **57**. Un comando que no esté en esa lista no existe para IPC aunque tenga su
`#[tauri::command]`, porque las pruebas invocan el mismo registro que envía la app
(`src-tauri/src/lib.rs:toolpath_app`).

Un segundo `invoke_handler` aparece en las pruebas de `cam_operations`
(`src-tauri/src/lib.rs:app_with_one_command`, línea 9488); es un arnés de prueba de un solo comando,
no un registro adicional de la aplicación.

## Open questions

- `TBD (owner: TBD)`: los códigos de error de `CommandErrorDto` no están enumerados en ningún
  catálogo central; las tablas de arriba se derivan del mapeo de cada comando y podrían crecer si
  un crate añade variantes. Falta una fuente única que los enumere.
- `TBD (owner: TBD)`: el contrato de IPC no declara versionado de payloads más allá de las etiquetas
  `schema` de cada DTO (`cam-document-status@1`, `cam-board-sources@1`, `cam-context@2`,
  `cam-operations@2`, `cam-geometry@1`, `cam-output@1`, `cam-program@2`, `cam-program-file@1`,
  `cam-board-geometry@1`, `cam-entity-check@1`, `tool-tree@1`, `tool-detail@1`, `tool-kind@1`,
  `tool-library-import@1`, `tool-library-import-peek@1`, `tool-library-export@1`,
  `cam-import-progress@1`, `cam-app-info@1`, `bug-report-info@1`, `cam-export-file@1`,
  `cam-view-image@1`, `cam-pdf-file@1`, `cam-script-run@1`, `cam-post-catalog@1`, `cam-gcode@1`); no
  hay política escrita de compatibilidad.
  escrita de compatibilidad.
- `TBD (owner: TBD)`: `CamStepStateDto` declara `notRunYet` y `ran` sin productor; no hay fuente que
  diga si la simulación y el export llegarán a emitirlos o si esos estados se retiran.
