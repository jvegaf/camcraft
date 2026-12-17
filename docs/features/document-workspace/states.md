---
title: Feature — estados del documento
owner: TBD
sources:
  - src-tauri/crates/cam-app/src/lib.rs
  - src-tauri/crates/cam-app/src/command.rs
  - src-tauri/src/lib.rs
  - src-tauri/src/board_geometry.rs
  - src/lib/components/workbench/workbench.svelte.ts
  - src/lib/components/organisms/CamObjectBrowser.svelte
verified: 0c19419
status: current
---

# Estados del documento

El ciclo de vida vive en `AppState` (`src-tauri/crates/cam-app/src/lib.rs:116`): una bandera `dirty`
y un historial de instantáneas. Lo que decide cada transición es el método de `AppState` que se
llama, no la interfaz: la ruta del archivo la pone el host (`RuntimeState::path`,
`src-tauri/src/lib.rs:151`) y `AppState` nunca la ve.

## Documento

```mermaid
stateDiagram-v2
    state "Nuevo — dirty=false, sin ruta" as N
    state "Limpio — dirty=false, con ruta" as A
    state "Modificado — dirty=true" as M
    [*] --> N: arranque con el tablero por defecto
    N --> A: open_document
    N --> M: execute / replace_document_undoable
    A --> M: execute, undo o redo
    A --> A: open_document (replace_document)
    M --> A: save_document (mark_saved)
    M --> N: new_document
    A --> N: new_document
```

| Desde | A | Disparo | Guarda | Código |
|---|---|---|---|---|
| arranque | Nuevo | `Document::new(Board::default_board())` sin ruta | — | `src-tauri/src/lib.rs:2268-2269` |
| Nuevo | Limpio | `open_document` | el archivo carga y valida | `open_document_impl` (`src-tauri/src/lib.rs:1543`), `AppState::replace_document` (`cam-app/src/lib.rs:160`) |
| Nuevo, Limpio, Modificado | Nuevo | `new_document` | — | `new_document_impl` (`src-tauri/src/lib.rs:1526`) |
| Nuevo | Modificado | `open_board_sources` sobre un documento intacto | `is_pristine_default_document` | `src-tauri/src/lib.rs:1577`, `:1586-1592`, `replace_document_undoable` (`cam-app/src/lib.rs:173`) |
| Nuevo, Limpio, Modificado | Modificado | cualquier `AppState::execute` | el comando se aplica a una copia y el documento valida | `execute_with_outcome` (`cam-app/src/lib.rs:210`) |
| Modificado | Modificado | `undo` / `redo` | hay historial | `cam-app/src/lib.rs:218`, `:228` |
| Modificado | Limpio | `save_document` | la escritura terminó bien | `save_document_impl` (`src-tauri/src/lib.rs:1716`), `mark_saved` (`cam-app/src/lib.rs:192`) |

Cada estado y su significado, en términos del código:

- **Nuevo**: `dirty == false` y `RuntimeState::path == None`. Es el estado de arranque y el que deja
  `new_document` (`src-tauri/src/lib.rs:1936`).
- **Limpio**: `dirty == false` y `path == Some(...)`. Se llega abriendo o guardando. El historial
  puede estar vacío (recién abierto) o lleno (recién guardado).
- **Modificado**: `dirty == true`. El historial tiene al menos un paso, salvo que se haya agotado por
  `undo` —`can_undo` consulta el historial, no `dirty` (`cam-app/src/lib.rs:238`)—.

Una importación de carpeta sobre un documento **no** intacto también deja el documento en
*Modificado*, pero por el otro camino: clona el documento abierto, le añade las capas y lo instala con
`replace_document_undoable`, conservando la ruta (`src-tauri/src/lib.rs:947-955`). Los detalles de
esa transición están en [board-import/flows.md](../board-import/flows.md).

## Qué reinicia el historial

| Operación | Historial | Selección | `dirty` | Código |
|---|---|---|---|---|
| `replace_document` (nuevo, abrir) | se vacía por completo, incluido el contador de descartes (`History::default()`) | se vacía | `false` | `cam-app/src/lib.rs:160-165` |
| `replace_document_undoable` (importar) | conserva el anterior como **un** paso: un `undo` lo trae de vuelta | se vacía | `true` | `cam-app/src/lib.rs:173-176` |
| `execute` / `execute_with_outcome` | apila la instantánea previa y descarta la rama de redo | no cambia | `true` | `cam-app/src/lib.rs:79-84`, `:207` |
| `undo` / `redo` | mueve la instantánea entre las dos pilas | descarta los ids que ya no existen (`prune_selection`) | `true` | `cam-app/src/lib.rs:218-236`, `:285` |
| `mark_saved` | no cambia | no cambia | `false` | `cam-app/src/lib.rs:192` |

`MAX_HISTORY = 128` pasos (`cam-app/src/lib.rs:39`); al desbordar se descarta el más viejo y se cuenta
en `history_dropped` (`cam-app/src/lib.rs:79-86`, `:258`). <!-- citations-check: no-symbol -->

## Visibilidad de una capa

La visibilidad es un booleano del documento (`Layer::visible`), no un estado de la interfaz: cambiarla
es una edición más y por eso pasa por el historial.

```mermaid
stateDiagram-v2
    state "Visible — visible=true" as V
    state "Oculta — visible=false" as H
    [*] --> V: importar o abrir el documento
    V --> H: layer_set_visible(false)
    H --> V: layer_set_visible(true)
```

| Desde | A | Disparo | Qué queda en el documento | `dirty` | Código |
|---|---|---|---|---|---|
| Visible | Oculta | `layer_set_visible { layerId, visible: false }` | la geometría intacta; solo cambia la bandera; la caja del tablero no se mueve | `true` | `cam-app/src/command.rs:806-814`, `src-tauri/src/lib.rs:1220-1227` |
| Oculta | Visible | `layer_set_visible { layerId, visible: true }` | ídem, al revés | `true` | ídem |
| cualquiera | cualquiera | `undo` sobre el paso | la instantánea previa vuelve con su bandera | `true` | `cam-app/src/lib.rs:218-225` |

Hechos que el código fija:

- **Es un paso de historial, no un ajuste de vista.** `geometry_edit_impl_with`
  (`src-tauri/src/lib.rs:573-596`) llama `execute_with_outcome`, que apila la instantánea previa
  (`cam-app/src/lib.rs:210-216`), y la etiqueta de ese paso es `change layer visibility`
  (`cam-app/src/command.rs:501`). Las pruebas de la propia capa afirman que el `undo` la trae de
  vuelta (`src-tauri/src/lib.rs:7041-7044`).
- **Ocultar no borra.** La capa sigue en `document.layers`, sigue contando para los bounds del tablero
  y sigue publicándose en `board_geometry` con sus primitivas y su `visible: false`
  (`src-tauri/src/board_geometry.rs:113-174`, prueba `hiding_a_layer_keeps_global_and_layer_bounds_and_primitives`
  en `src-tauri/src/board_geometry.rs:630`). El lienzo la salta al dibujar (`src/lib/components/organisms/BoardCanvas.svelte:213`),
  así que la vista no se reencaja al ocultarla.
- **Una capa inexistente se rechaza sin escribir nada**: `CommandError::UnknownLayer` llega como
  `layer_unknown` (`src-tauri/src/lib.rs:1169-1176`) y la interfaz devuelve `false` sin instalar
  documento ni releer `cam_context` (`src/lib/components/workbench/workbench.svelte.ts:615-628`).
- **Hoy no se puede deshacer desde la pantalla**: `AppState::undo` existe y las respuestas del comando
  publican `can_undo`/`can_redo` (`src-tauri/src/lib.rs:1066-1067`), pero `undo` y `redo` no están en
  la lista de comandos IPC registrados (`src-tauri/src/lib.rs:2213-2248`).

## Hallazgos

- **`dirty` no significa «difiere del archivo»**, sino «cambió desde la última carga o guardado». No
  hay marca del punto guardado, así que deshacer hasta el estado que está en disco deja `dirty` en
  `true` y la barra de estado sigue diciendo *Unsaved changes*
  (`src/lib/components/workbench/workbench.svelte.ts:253`). Documentado, no corregido: este documento
  describe el código.
- **No hay confirmación al descartar cambios.** `new_document` y `open_document` sustituyen el
  documento modificado sin preguntar: ningún consumidor lee `dirty` antes de invocarlos (solo la
  barra de estado lo lee, `workbench.svelte.ts:253`).
- **`new_document` no tiene consumidor en la interfaz.** Sigue registrado y sigue dejando el documento
  en *Nuevo* con `Board::default_board()`, pero el `New` del ribbon pide la carpeta de fabricación y
  llama `open_board_sources` (`src/routes/workbench/+page.svelte:177-181`); ninguna pantalla invoca <!-- citations-check: no-symbol -->
  `new_document` (`workbench.svelte.ts` no lo menciona).
- **`Back` cierra el proyecto solo en la pantalla.** `clearProject` pone a `null` el documento de la
  interfaz y vacía las filas de los paneles (`workbench.svelte.ts:285-299`), pero no invoca ningún
  comando: `AppState` y `RuntimeState::path` siguen como estaban, y el siguiente `document_status`
  devuelve el documento anterior.
- **`new_document` deja el documento sin ruta y sin stock propio**: usa `Board::default_board()`, así
  que el tamaño del tablero de un documento nuevo es el del modelo (1219 × 2438 × 18 mm) hasta que un
  import o un documento abierto lo sustituya (`src-tauri/src/lib.rs:880-889`).
- **El contador de ids de entidad se recalcula al cargar**: `next_free_entity_number` toma el mayor
  `E<n>` del documento y arranca en el siguiente (`cam-app/src/lib.rs:304`), de modo que un documento
  cargado nunca reusa un id.
