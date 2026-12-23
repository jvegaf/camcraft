---
title: Feature — modelo de datos del documento
owner: TBD
sources:
  - src-tauri/crates/cam-store/src/document.rs
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/crates/cam-units/src/lib.rs
  - src-tauri/src/lib.rs
verified: 730f398
status: current
---

# Modelo de datos del documento

Tres piezas de datos, tres sitios: el contenedor `.cmc` con su `document.json`, el archivo
`recents.json` y el archivo `settings.json`. Los dos últimos viven en el directorio de datos de la
aplicación, que resuelve Tauri con el sufijo `camcraft` (`src-tauri/src/lib.rs:2279`); su ruta y sus
variables de entorno están en [docs/operations/config.md](../../operations/config.md).

Los campos de `Layer` y de `Entity` son de [board-import/data.md](../board-import/data.md): aquí solo
se nombra la forma del contenedor y de los dos archivos de estado.

## Contenedor y documento

```mermaid
erDiagram
    CMC_CONTAINER ||--|| DOCUMENT_JSON : "entrada document.json"
    CMC_CONTAINER ||--o{ EXTRA_ENTRY : "entradas no interpretadas"
    DOCUMENT_JSON ||--|| BOARD : "board"
    DOCUMENT_JSON ||--o{ LAYER : "layers"
    DOCUMENT_JSON ||--o{ TOOLPATH : "toolpaths"
    DOCUMENT_JSON ||--o| NESTING : "nesting"
    DOCUMENT_JSON ||--o{ REGION : "exc_areas"
```

## Entradas del contenedor `.cmc`

Un `.cmc` es un ZIP (`src-tauri/crates/cam-store/src/document.rs:1`).

| Entrada | Tipo | Significado | Valores válidos | Quién la escribe |
|---|---|---|---|---|
| `document.json` | JSON, comprimido `Deflated` | El documento completo; nombre fijo en `DOCUMENT_ENTRY` (`document.rs:13`) | obligatoria; su ausencia es `StoreError::MissingEntry` (`document.rs:69`) | `DocumentFile::to_bytes` (`document.rs:106`); la ventana la escribe con `DocumentFile::save` (`document.rs:90`), la CLI con `save_document` (`document.rs:156`) |
| cualquier otra | bytes | Entradas que este build no interpreta; `DocumentFile::load` las lee en `DocumentFile::extras` (`document.rs:24`) y `to_bytes` las reescribe con su nombre y sus bytes (`document.rs:136`), ordenadas por nombre (`BTreeMap`) | cualquiera; los directorios se ignoran (`document.rs:52`) | la ventana, que las conserva entre abrir y guardar: `open_document_impl` (`src-tauri/src/lib.rs:1623`) las guarda en `RuntimeState` y `save_document_impl` (`:1796`) las reescribe; `save_document` (`document.rs:156`) escribe el mapa vacío a propósito y no la usa la ventana |

Un ciclo de carga y guardado conserva esas entradas en el camino que atiende la ventana: `document_open`
abre con `DocumentFile::load` (`document.rs:29`) y guarda el documento junto con sus entradas en el campo
`extras` de `RuntimeState` (`src-tauri/src/lib.rs:476`, `:415`, `:1365`), y `document_save` —también el
guardado como, que es el mismo comando con una ruta— escribe con `DocumentFile::save`
(`document.rs:90`) desde ese estado (`src-tauri/src/lib.rs:1065`), así que `assets/logo.png` vuelve al ZIP
con los mismos bytes bajo el mismo nombre y ninguna otra entrada se reinterpreta. Las entradas solo
existen mientras existe el archivo del que se leyeron: `new_document_impl` borra la ruta y las entradas
juntas (`src-tauri/src/lib.rs:944`, `:953`) y un import sobre un documento en blanco hace lo mismo
(`src-tauri/src/lib.rs:1482-1484`), que es lo que impide que un guardado escriba las entradas de un archivo en el archivo de otro.

La regla la fijan `opening_and_saving_keeps_the_archive_entries_this_build_does_not_interpret`
(`src-tauri/src/lib.rs:3478`) —el ciclo completo por los comandos, guardado en el sitio y guardado como— y
`a_refused_save_writes_nothing_and_keeps_no_archive_entry_of_its_own` (`src-tauri/src/lib.rs:5838`): un documento que el modelo
rechaza no escribe nada, ni las entradas. Además, `unknown_archive_entries_survive_a_load_and_save_cycle`
cubre el round trip del propio store (`src-tauri/crates/cam-store/tests/document.rs:142-160`).

`load_document` (`document.rs:171`) y `save_document` (`document.rs:156`) son las puertas de los caminos
que **crean** un archivo en vez de continuar uno: la CLI autora un documento y lo guarda, así que escribe
el mapa de extras vacío porque no hay archivo previo del que traerlos. Ninguno de los dos atiende la
ventana; `load_document` no tiene hoy ningún llamador de producción.

Guardar valida el documento antes de escribir (`document.rs:96`, `:106`), y la escritura es atómica:
un archivo hermano `.<nombre>.tmp` y `fs::rename` (`temporary_path`, `document.rs:206`;
`write_atomically`, `document.rs:176`). Un `rename` fallido borra el temporal y devuelve el error del
`rename`, nunca el de la limpieza (`document.rs:196-204`).

## `document.json` — campos de raíz

La etiqueta de esquema es `camcraft/document@1` (`cam-model/src/lib.rs:27`) y un valor distinto se
rechaza nombrando ambas versiones (`cam-model/src/lib.rs:1342`). Los enums se serializan en
`snake_case`; las variantes de `EntityKind` y de `Operation` van etiquetadas por dentro (`type` y
`kind`), así que una etiqueta desconocida es un error duro y no un registro ignorado
(`cam-model/src/lib.rs:5-15`).

| Campo | Tipo | Significado | Valores válidos | Unidades | Quién lo escribe |
|---|---|---|---|---|---|
| `schema` | string | Etiqueta de esquema | exactamente `camcraft/document@1` | — | `Document::new` (`cam-model/src/lib.rs:1480`); el importador conserva el suyo |
| `board` | objeto | El tablero físico, ver abajo | dimensiones positivas y finitas (`cam-model/src/lib.rs:1351`) | mm | `Document::new(board)`; `new_document_impl` usa `Board::default_board()` (`src-tauri/src/lib.rs:949`) |
| `layers` | array | Capas de geometría | ids únicos (`cam-model/src/lib.rs:1361`) | mm | importadores y comandos de dibujo |
| `toolpaths` | array | Operaciones de mecanizado | ids únicos; cada `entity_ids` debe existir (`cam-model/src/lib.rs:1381`) | mm | [cam-authoring](../cam-authoring/README.md) |
| `setup` | objeto | Los parámetros de nivel programa que el emisor y los generadores leen (`ProgramSetup`): `safe_z` (clearance de rápidos y retracts, mm, defecto 5,0), `dwell` (pausa `G4` de arranque en segundos, defecto 0), `end_xy`/`end_z` (aparcamiento final opcionales), `spindle` (`cw` por defecto, `ccw` emite `M4`) y `optimize_order` (reordenar los toolpaths por cercanía de viaje, defecto `false`); todo campo toma su default serde cuando el documento no lo declara, así que un documento viejo carga y emite igual (`cam-model/src/lib.rs:813-815`, `:191-222`) | — | el propio documento; nadie la escribe por comandos hoy |
| `tools_ref` | string opcional | Nombre de archivo de biblioteca de herramientas, resuelto por el store | ausente en lo que escribe la aplicación | — | nadie en este build: los `Toolpath` llevan `tool_id` |
| `postp` | string opcional | Nombre de post-procesador | ausente en lo que escribe la aplicación | — | nadie en este build |
| `nesting` | objeto opcional | Sección de anidado | validada por `check_nesting` (`cam-model/src/lib.rs:1796`) | mm | fuera del alcance de esta capacidad |
| `exc_areas` | array de `Region` | Áreas que las maniobras en vacío no deben cruzar; cada contorno cerrado (`cam-model/src/lib.rs:1490`) | vacío por defecto | mm | fuera del alcance de esta capacidad |

### `board`

| Campo | Tipo | Significado | Valores válidos | Unidades | Quién lo escribe |
|---|---|---|---|---|---|
| `width` | número | Tamaño del tablero en X | `> 0`, finito | mm | `Board::default_board()` = 1219.0 (`cam-model/src/lib.rs:137`) o el importador |
| `height` | número | Tamaño en Y | `> 0`, finito | mm | ídem, 2438.0 por defecto |
| `thickness` | número | Espesor | `> 0`, finito | mm | ídem, 18.0 por defecto |
| `origin` | enum | Esquina donde se ancla el origen de la máquina | `bottom_left` (por defecto), `top_left`, `center` (`cam-model/src/lib.rs:32`) | — | nadie desde la interfaz; el valor por defecto del modelo |
| `side_up` | enum | Cara del tablero hacia arriba | `top` — única variante (`cam-model/src/lib.rs:45`) | — | nadie |

`Length` y `Angle` son transparentes: un número suelto, siempre en milímetros y radianes
respectivamente (`cam-units/src/lib.rs:44-52`, `:151-157`). La conversión de pulgadas ocurre solo en
el borde del documento, con `Length::from_value_in` / `value_in` (`cam-units/src/lib.rs:70-90`).

## `recents.json`

Lista de proyectos recientes que ofrece el estado vacío del visor
(`BoardEmptyState`), hasta `MAX_RECENTS = 10`
(`src-tauri/src/lib.rs:40`).

| Campo | Tipo | Significado | Valores válidos | Quién lo escribe |
|---|---|---|---|---|
| `name` | string | Nombre visible, el *file stem* de la ruta (`push_recent`, `src-tauri/src/lib.rs:89`) | no vacío en la práctica; cae a la ruta completa si no hay *stem* | `push_recent` |
| `path` | string | Ruta del `.cmc`; es la clave de unicidad: se borra la entrada previa con la misma ruta antes de insertar al frente | cualquiera | `push_recent` |
| `lastOpened` | string | Marca temporal de la última apertura | **siempre vacía**: `push_recent` escribe `String::new()` y nada la rellena (`src-tauri/src/lib.rs:93`) | `push_recent` |

El recorte a 10 ocurre en los tres puntos —al leer (`src-tauri/src/lib.rs:61`), al escribir
(`src-tauri/src/lib.rs:71`) y al insertar (`src-tauri/src/lib.rs:96`)—, y un archivo ilegible o ausente se lee como lista vacía
(`src-tauri/src/lib.rs:54-60`). La escritura usa `recents.json.tmp` y `rename`, y borra el temporal si el `rename`
falla (`src-tauri/src/lib.rs:65-81`). La lista se persiste al abrir o guardar un `.cmc` (`record_recent`,
`src-tauri/src/lib.rs:1040`).

## `settings.json`

| Campo | Tipo | Significado | Valores válidos | Quién lo escribe |
|---|---|---|---|---|
| `theme` | string | Tema que la interfaz aplica como `data-theme` | `dark` (por defecto, `src-tauri/src/lib.rs:115`) y los que conozca `src/lib/ds/theme.ts` | `update_settings_impl` (`src-tauri/src/lib.rs:1875`) |
| `postProcessorPath` | string \| null | Ruta del post-procesador (`.pp`) guardado: la exportación del workbench la lee y escribe el programa con ella directamente; el selector `.pp` solo se abre cuando no hay ninguno guardado; una elección explícita del selector de la ventana de programa la persiste `select_post` y la exportación no la vuelve a preguntar, salvo que el post guardado sea rechazado con un código atribuible a él (`post_unreadable` o `post_invalid`): entonces ofrece un reemplazo y reintenta la escritura una vez | una ruta a un `.pp`, o `null` mientras no se haya elegido ninguno (nunca `""`) | la página cuando el post se elige en la exportación: `update_settings` (`src/routes/workbench/+page.svelte:485`) y `cam_program_write` (`src/routes/workbench/+page.svelte:433`), tanto para la primera elección como para el reemplazo elegido tras un rechazo del post guardado que se reintenta una vez; y `select_post` en el selector de la ventana de programa (`src-tauri/src/lib.rs:2417`); un `update_settings` sin ruta conserva la guardada (`src-tauri/src/lib.rs:1891-1892`) |
| `machining` | objeto \| ausente | Valores que el diálogo de programa recuerda entre sesiones: diámetro, avance, plunge y husillo | `diameterMm`, `feedMmPerMin`, `plungeMmPerMin`, `spindleRpm`, cada uno opcional; ausente significa «no enviado» | el diálogo de programa, vía `update_settings`; una escritura que no lo trae conserva el guardado (`src-tauri/src/lib.rs:1848-1852`) |

El DTO lleva doce campos de preferencias —los tres de la tabla y, añadidos por el tramo 145,
`window`, `autosave`, `gridX`, `gridY`, `snapMax`, `workspace`, `units`, `unitsPrecision` y
`language`— más la etiqueta `version` que el archivo lleva en cada guardado (`SettingsDto`,
`src-tauri/src/lib.rs:175`); la forma de cada campo —valores, opcionalidad y conservación entre
escrituras parciales— está en [docs/api/tauri-ipc.md](../../api/tauri-ipc.md).
La ruta del post es opcional en la entrada (`#[serde(default)]`) porque el diálogo de ajustes y el
botón de tema envían solo `theme` (`src/lib/ds/theme.ts`), así que un `update_settings` sin ruta
conserva la guardada (`src-tauri/src/lib.rs:1633-1636`). Un archivo ausente o que no parsea se lee como el valor por defecto
(`src-tauri/src/lib.rs:345-349`, `src-tauri/src/lib.rs:357`, `src-tauri/src/lib.rs:375`); la escritura usa `settings.json.tmp` y `rename` con la misma limpieza que los recientes
(`src-tauri/src/lib.rs:391-401`).

## Retención

No se borra nada por política: el documento se conserva hasta que la persona lo sustituya, y los dos
archivos JSON solo se truncan por la regla de los 10 recientes. `TBD (owner:…)` para cualquier
política de retención o de limpieza de los temporales que un fallo pudiera dejar.
