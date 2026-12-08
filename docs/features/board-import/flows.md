---
title: Feature — flujos de importación
owner: TBD
sources:
  - src-tauri/crates/cam-import/src/folder.rs
  - src-tauri/crates/cam-import/src/document.rs
  - src-tauri/src/lib.rs
  - src/routes/+page.svelte
  - src/routes/workbench/+page.svelte
verified: 4b193bf
status: current
---

# Flujos

El flujo crítico es *Open board sources*: una carpeta de fabricación sobre la aplicación, con o sin un
documento abierto. Tiene dos caminos de éxito (sustituir un documento intacto, o añadir capas a uno
abierto) y un camino de fallo que debe dejar el documento anterior exactamente como estaba.

## Abrir una carpeta de fabricación

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Page as "página (/ o /workbench)"
    participant Host as "open_board_sources"
    participant Imp as "cam_import::import_folder"
    participant App as "AppState"

    P->>Page: Open board sources…
    Page->>Page: diálogo de directorio
    Page->>Host: invoke open_board_sources { path }
    Host->>Imp: import_folder(carpeta, ImportOptions::default())
    Imp->>Imp: detect_role + parse_layer por archivo
    alt ninguna capa se pudo importar
        Imp-->>Host: ImportError (Io o NothingImported)
        Host-->>Page: board_sources_import_failed
        Page-->>P: mensaje de error; el documento abierto no cambió
    else hay capas
        Imp-->>Host: FolderImport (documento, imported, unrecognized, warnings, report, tiempos)
        Host->>Host: toma el Mutex del estado
        alt el documento está intacto (sin ruta, sin cambios, sin capas ni toolpaths)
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
        Page->>Page: setStatus con capas, archivos, no reconocidos y avisos
        Page->>Page: refreshCamContext() y refreshOperations()
    end
```

## Por qué el orden es este

- **Parsear antes de tomar el cerrojo** (`src-tauri/src/lib.rs:858-869`). `import_folder` puede tardar
  lo que tarden los archivos; hacerlo bajo el `Mutex` del estado bloquearía todos los comandos durante
  toda la lectura del directorio. El estado solo se toca cuando ya hay un documento que aplicar.
- **El merge se hace sobre un clon** (`src-tauri/src/lib.rs:874-881`). `merge_into_document` puede
  fallar validando; el clon se descarta y el documento real nunca se toca
  (`cam-import/src/document.rs:104-135`).
- **La sustitución es un paso de historial** (`replace_document_undoable`,
  `cam-app/src/lib.rs:170`): el dibujo cambia, pero la persona no pidió perderlo, así que un `undo`
  trae el documento anterior. Abrir un archivo, en cambio, sí reinicia el historial
  ([document-workspace/states.md](../document-workspace/states.md)).
- **El resultado se cuenta, no se resume**: `importedCount`, `unrecognizedCount` y `warningCount`
  salen de `FolderImport` (`src-tauri/src/lib.rs:866-868`) y la página los escribe en la barra de
  estado (`src/routes/+page.svelte:41`).

## Qué no ocurre

- No hay reintento ni import parcial transaccional más allá de lo descrito: una capa que falla al
  parsearse se salta con un aviso y las demás entran (`folder.rs:184-194`).
- No hay diálogo de progreso ni cancelación: la carpeta se importa entera antes de responder.
- La ruta del documento **no** se rellena al importar: una carpeta no es un documento guardado, así
  que un `.cmc` importado sigue sin ruta hasta el primer *Guardar como*.
