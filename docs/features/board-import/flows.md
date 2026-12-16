---
title: Feature — flujos de importación
owner: TBD
sources:
  - src-tauri/crates/cam-import/src/folder.rs
  - src-tauri/crates/cam-import/src/document.rs
  - src-tauri/src/lib.rs
  - src/routes/+page.svelte
  - src/routes/workbench/+page.svelte
  - src/lib/components/organisms/BoardEmptyState.svelte
  - src/lib/components/organisms/RibbonToolbar.svelte
verified: 0c19419
status: current
---

# Flujos

El flujo crítico es *Open board sources*: una carpeta de fabricación sobre la aplicación, con o sin un
documento abierto. Tiene dos caminos de éxito (sustituir un documento intacto, o añadir capas a uno
abierto) y un camino de fallo que debe dejar el documento anterior exactamente como estaba.

Tres entradas llegan al mismo manejador `handleOpenBoardSources`
(`src/routes/workbench/+page.svelte:95-112`): el comando `Open board sources`
(`src/lib/components/organisms/RibbonToolbar.svelte:290`), el comando `New`
(`src/routes/workbench/+page.svelte:176-180`) y el botón `Open board folder` del estado vacío
(`src/lib/components/organisms/BoardEmptyState.svelte:111`). `New` no crea un documento vacío: pide la
carpeta, porque el tablero es el que la carpeta dibuja.

## Abrir una carpeta de fabricación

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Page as "workbench/+page.svelte (en / , /workbench o /workspace)"
    participant Host as "open_board_sources"
    participant Imp as "cam_import::import_folder"
    participant App as "AppState"

    P->>Page: Open board sources, New u Open board folder
    Page->>Page: diálogo de directorio (directory: true, multiple: false)
    alt la persona cancela
        Page-->>P: no ocurre nada: sin invoke, sin mutación, sin mensaje
    else hay ruta
        Page->>Host: invoke open_board_sources { path }
        Host->>Imp: import_folder(carpeta, ImportOptions::default())
        Imp->>Imp: detect_role + parse_layer por archivo
        alt el directorio no se puede leer o no hay ninguna capa
            Imp-->>Host: ImportError (Io o NothingImported)
            Host-->>Page: board_sources_import_failed
            Page-->>P: "Error: …" en la barra de estado; el documento abierto no cambió
        else hay capas
            Imp-->>Host: FolderImport (documento, imported, unrecognized, warnings, report, tiempos)
            Host->>Host: toma el Mutex del estado
            alt el documento está intacto (sin ruta, sin cambios, sin capas, sin toolpaths, sin nesting)
                Host->>App: replace_document_undoable(import.document)
                Host->>Host: path = None
            else hay un proyecto abierto
                Host->>App: clona el documento abierto
                Host->>App: merge_into_document(clon, import.document)
                alt el merge o la validación fallan
                    App-->>Host: ImportError
                    Host-->>Page: board_sources_import_failed
                    Note over App: el clon se descarta: el documento abierto no cambió
                else el merge vale
                    Host->>App: replace_document_undoable(clon)
                    Note over Host: path se conserva: la importación cayó dentro del proyecto abierto
                end
            end
            Host-->>Page: BoardSourcesDto con los contadores
            Page->>Page: setDocument, bumpBoardRevision, setStatus con capas, archivos, no reconocidos y avisos
            Page->>Page: refreshCamContext() y refreshOperations()
        end
    end
```

## Por qué el orden es este

- **Parsear antes de tomar el cerrojo** (`src-tauri/src/lib.rs:933-942`). `import_folder` puede tardar
  lo que tarden los archivos; hacerlo bajo el `Mutex` del estado bloquearía todos los comandos durante
  toda la lectura del directorio. El estado solo se toca cuando ya hay un documento que aplicar.
- **El merge se hace sobre un clon** (`src-tauri/src/lib.rs:947-952`). `merge_into_document` puede
  fallar validando; el clon se descarta y el documento real nunca se toca
  (`cam-import/src/document.rs:104-135`).
- **La sustitución es un paso de historial** (`replace_document_undoable`,
  `cam-app/src/lib.rs:170`): el dibujo cambia, pero la persona no pidió perderlo, así que un `undo`
  trae el documento anterior. Abrir un archivo, en cambio, sí reinicia el historial
  ([document-workspace/states.md](../document-workspace/states.md)).
- **El resultado se cuenta, no se resume**: `importedCount`, `unrecognizedCount` y `warningCount`
  salen de `FolderImport` (`src-tauri/crates/cam-import/src/folder.rs:61`) y la página los escribe en la barra de
  estado junto con el número de capas del documento resultante
  (`boardSourcesSummary`, `src/routes/workbench/+page.svelte:53-55`, `:106`).
- **La vista 2D se entera por una revisión**: una importación puede dejar el mismo `path` (`null`) y
  el mismo número de capas que antes, así que `bumpBoardRevision` es la señal que hace que
  `BoardCanvas` vuelva a pedir `board_geometry`
  (`src/routes/workbench/+page.svelte:103-105`,
  `src/lib/components/workbench/workbench.svelte.ts:217-220`,
  `src/lib/components/organisms/BoardCanvas.svelte:297-308`).

## Qué no ocurre

- No hay reintento ni import parcial transaccional más allá de lo descrito: una capa que falla al
  parsearse se salta con un aviso y las demás entran (`folder.rs:292-299`).
- No hay diálogo de progreso ni cancelación: la carpeta se importa entera antes de responder, y el
  único punto de cancelación es el diálogo de directorio, que no invoca nada
  (`src/routes/workbench/+page.svelte:97-98`).
- La ruta del documento **no** se rellena al sustituir un documento intacto: `path = None`
  (`src-tauri/src/lib.rs:946`), así que un proyecto importado sigue sin ruta hasta el primer
  *Guardar como* —`Save` responde `document_path_missing`
  ([document-workspace/flows.md](../document-workspace/flows.md))—. En el camino del merge, en cambio,
  se conserva la ruta del proyecto abierto (`src-tauri/src/lib.rs:1490-1492`).
