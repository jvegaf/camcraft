---
title: Feature — estados del documento
owner: TBD
sources:
  - src-tauri/crates/cam-app/src/lib.rs
  - src-tauri/src/lib.rs
  - src/lib/components/workbench/workbench.svelte.ts
verified: 4b193bf
status: current
---

# Estados del documento

El ciclo de vida vive en `AppState` (`src-tauri/crates/cam-app/src/lib.rs:113`): una bandera `dirty`
y un historial de instantáneas. Lo que decide cada transición es el método de `AppState` que se
llama, no la interfaz: la ruta del archivo la pone el host (`RuntimeState::path`,
`src-tauri/src/lib.rs:141`) y `AppState` nunca la ve.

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
| arranque | Nuevo | `Document::new(Board::default_board())` sin ruta | — | `src-tauri/src/lib.rs:1811` |
| Nuevo | Limpio | `open_document` | el archivo carga y valida | `open_document_impl` (`src-tauri/src/lib.rs:820`), `AppState::replace_document` (`cam-app/src/lib.rs:157`) |
| Nuevo, Limpio, Modificado | Nuevo | `new_document` | — | `new_document_impl` (`src-tauri/src/lib.rs:809`) |
| Nuevo | Modificado | `open_board_sources` sobre un documento intacto | `is_pristine_default_document` | `src-tauri/src/lib.rs:873`, `replace_document_undoable` (`cam-app/src/lib.rs:170`) |
| Nuevo, Limpio, Modificado | Modificado | cualquier `AppState::execute` | el comando se aplica a una copia y el documento valida | `execute_with_outcome` (`cam-app/src/lib.rs:207`) |
| Modificado | Modificado | `undo` / `redo` | hay historial | `cam-app/src/lib.rs:218`, `:228` |
| Modificado | Limpio | `save_document` | la escritura terminó bien | `save_document_impl` (`src-tauri/src/lib.rs:900`), `mark_saved` (`cam-app/src/lib.rs:189`) |

Cada estado y su significado, en términos del código:

- **Nuevo**: `dirty == false` y `RuntimeState::path == None`. Es el estado de arranque y el que deja
  `new_document` (`src-tauri/src/lib.rs:815`).
- **Limpio**: `dirty == false` y `path == Some(...)`. Se llega abriendo o guardando. El historial
  puede estar vacío (recién abierto) o lleno (recién guardado).
- **Modificado**: `dirty == true`. El historial tiene al menos un paso, salvo que se haya agotado por
  `undo` —`can_undo` consulta el historial, no `dirty` (`cam-app/src/lib.rs:238`)—.

## Qué reinicia el historial

| Operación | Historial | Selección | `dirty` | Código |
|---|---|---|---|---|
| `replace_document` (nuevo, abrir) | se vacía por completo, incluido el contador de descartes (`History::default()`) | se vacía | `false` | `cam-app/src/lib.rs:157-165` |
| `replace_document_undoable` (importar) | conserva el anterior como **un** paso: un `undo` lo trae de vuelta | se vacía | `true` | `cam-app/src/lib.rs:170-176` |
| `execute` / `execute_with_outcome` | apila la instantánea previa y descarta la rama de redo | no cambia | `true` | `cam-app/src/lib.rs:79-84`, `:207` |
| `undo` / `redo` | mueve la instantánea entre las dos pilas | descarta los ids que ya no existen (`prune_selection`) | `true` | `cam-app/src/lib.rs:218-236`, `:285` |
| `mark_saved` | no cambia | no cambia | `false` | `cam-app/src/lib.rs:189` |

`MAX_HISTORY = 128` pasos (`cam-app/src/lib.rs:39`); al desbordar se descarta el más viejo y se cuenta
en `history_dropped` (`cam-app/src/lib.rs:79-87`, `:258`).

## Hallazgos

- **`dirty` no significa «difiere del archivo»**, sino «cambió desde la última carga o guardado». No
  hay marca del punto guardado, así que deshacer hasta el estado que está en disco deja `dirty` en
  `true` y la barra de estado sigue diciendo *Unsaved changes*
  (`src/lib/components/workbench/workbench.svelte.ts:227`). Documentado, no corregido: este documento
  describe el código.
- **No hay confirmación al descartar cambios.** `new_document` y `open_document` sustituyen el
  documento modificado sin preguntar: ningún consumidor lee `dirty` antes de invocarlos (solo la
  barra de estado lo lee, `workbench.svelte.ts:227`).
- **`new_document` deja el documento sin ruta y sin stock propio**: usa `Board::default_board()`, así
  que el tamaño del tablero de un documento nuevo es el del modelo (1219 × 2438 × 18 mm) hasta que un
  import o un documento abierto lo sustituya (`src-tauri/src/lib.rs:807-815`).
- **El contador de ids de entidad se recalcula al cargar**: `next_free_entity_number` toma el mayor
  `E<n>` del documento y arranca en el siguiente (`cam-app/src/lib.rs:304`), de modo que un documento
  cargado nunca reusa un id.
