---
title: Feature — flujos del documento
owner: TBD
sources:
  - src/routes/workbench/+page.svelte
  - src/routes/+page.svelte
  - src/lib/components/organisms/CamObjectBrowser.svelte
  - src/lib/components/workbench/workbench.svelte.ts
  - src-tauri/src/lib.rs
  - src-tauri/crates/cam-store/src/document.rs
  - src-tauri/crates/cam-app/src/lib.rs
verified: 0c19419
status: current
---

# Flujos

Tres flujos son críticos: abrir un documento que ya existe, guardarlo y cambiar la visibilidad de una
capa. Los tres pasan por el mismo cerrojo del proceso (`AppRuntime::0`, un `Mutex`), así que cada uno
es una sección crítica completa: mientras corre, ningún otro comando IPC toca el estado
(`RuntimeState` en `src-tauri/src/lib.rs:475`, `AppRuntime(Mutex<RuntimeState>)` en `:426`).

El flujo de creación —importar la carpeta Gerber/Excellon— es de
[board-import/flows.md](../board-import/flows.md); lo disparan el `New` del ribbon, `Open board
sources` y el botón `Open board folder` del estado vacío.

## Abrir un `.cmc`

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant WB as "workbench/+page.svelte"
    participant Host as "IPC (src-tauri)"
    participant Store as "cam_store::document"
    participant Disk as Disco

    P->>WB: Open, o un reciente del estado vacío
    opt Open (no un reciente)
        WB->>Disk: diálogo de archivo (extensions cmc)
    end
    alt no se eligió ruta
        WB-->>P: return: no hay invoke ni mensaje
    else hay ruta
        WB->>Host: invoke open_document { path }
        Host->>Store: load_document(path)
        Store->>Disk: lee el ZIP y document.json
        alt el ZIP, el JSON o la validación fallan
            Store-->>Host: StoreError
            Host-->>WB: document_open_failed
            WB-->>P: "Error: …" en la barra de estado; sigue la misma pantalla
        else documento válido
            Host->>Host: replace_document: historial y selección vacíos, dirty = false
            Host->>Host: path = Some, record_recent
            Host-->>WB: DocumentStatusDto
            WB->>WB: setDocument, "Document opened"
            WB->>Host: refreshCamContext y refreshOperations
        end
    end
```

Dos entradas, un solo comando: `handleOpen` (`src/routes/workbench/+page.svelte:71-89`) abre el
diálogo con el filtro `cmc` (`src/routes/workbench/+page.svelte:73-76`), y `handleOpenRecent` (`src/routes/workbench/+page.svelte:324-326`) pasa directamente la ruta
que el estado vacío entrega (`BoardEmptyState.svelte:124`). Ninguna navega: `/` y `/workspace`
montan la misma página (`src/routes/+page.svelte:10`, `src/routes/workspace/+page.svelte:11`), así
que el documento recién abierto se ve donde se estaba.

El orden importa: se parsea y valida **antes** de tomar el cerrojo (`open_document_impl`,
`src-tauri/src/lib.rs:957-972`), así que un archivo ilegible no bloquea el estado ni deja el documento
anterior a medias. Al fallar, el documento abierto sigue siendo el de antes. La interfaz no distingue
el código del error: escribe el rechazo tal cual en la barra de estado
(`src/routes/workbench/+page.svelte:86-88`).

## Guardar y guardar como

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant WB as "workbench/+page.svelte"
    participant Host as "IPC (src-tauri)"
    participant Store as "cam_store::document"
    participant Disk as Disco

    P->>WB: Save o Save as
    alt no hay documento instalado
        WB-->>P: "No project open"; nunca invoca save_document
    else hay documento
        opt Save as
            WB->>Disk: diálogo save (extensions cmc)
        end
        WB->>Host: invoke save_document { path }
        Host->>Host: ruta = argumento, o state.path
        alt no hay ninguna ruta
            Host-->>WB: document_path_missing
            WB-->>P: "Error: …"; usar Save as
        else hay ruta
            Host->>Store: save_document(ruta, documento)
            Store->>Store: validate() y to_bytes()
            Store->>Disk: escribe .nombre.cmc.tmp
            Store->>Disk: rename al nombre final
            alt validación, escritura o rename fallan
                Store-->>Host: StoreError (el temporal se borra)
                Host-->>WB: document_save_failed
                WB-->>P: mensaje de error; el archivo anterior sigue intacto
            else escrito
                Host->>Host: path = Some, mark_saved, record_recent
                Host-->>WB: DocumentStatusDto con dirty = false
                WB-->>P: Document saved
            end
        end
    end
```

Sin reintentos y sin idempotencia: un fallo no se reintenta solo, se informa. La atomicidad la da el
`rename` a un archivo hermano, no un *journal*: un corte entre la escritura del temporal y el `rename`
deja el documento anterior legible y un `.tmp` huérfano (`write_atomically`,
`cam-store/src/document.rs:176-204`).

El guardado escribe una **copia** del documento tomada bajo el cerrojo y solo después marca
`saved` (`save_document_impl`, `src-tauri/src/lib.rs:1786-1800`), así que un comando de edición no puede
colarse entre lo que se escribió y lo que se marcó como guardado.

La guarda de la interfaz (`src/routes/workbench/+page.svelte:136-139`, `:156-159`) no es defensa
redundante: `save_document` cae a `state.path` cuando el argumento es `null`
(`src-tauri/src/lib.rs:1055-1060`), así que guardar un proyecto cerrado volvería a escribir el
documento anterior. Con un documento instalado, `Save` pasa `document.path ?? null` (`src/routes/workbench/+page.svelte:141`); si ese
documento viene de una importación y nunca se guardó, la ruta es `null` tanto en la interfaz como en
el host y la respuesta es `document_path_missing`, que la interfaz muestra como `Error: …`. Para ese
caso el camino es `Save as`.

## Mostrar u ocultar una capa

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant BR as CamObjectBrowser
    participant ST as workbench.svelte.ts
    participant Host as "IPC (src-tauri)"
    participant App as AppState

    P->>BR: botón de visibilidad de la fila
    BR->>ST: setLayerVisible(layerId, visible)
    ST->>Host: invoke layer_set_visible { layerId, visible }
    Host->>App: execute_with_outcome(SetLayerVisible)
    alt la capa no existe
        App-->>Host: CommandError::UnknownLayer
        Host-->>ST: layer_unknown
        ST-->>BR: false
        Note over ST: no instala documento, no sube la revisión, no relee cam_context;<br/>la fila conserva lo que mostraba
    else la capa existe
        App->>App: apila la instantánea previa, dirty = true
        App-->>Host: CommandOutcome vacío
        Host-->>ST: GeometryEditDto { document, can_undo, … }
        ST->>ST: setDocument, bumpBoardRevision, refreshCamContext
        ST-->>BR: true
        Note over BR: la fila se pinta desde el cam_context releído,<br/>y BoardCanvas vuelve a pedir board_geometry
    end
```

El botón solo existe en las filas de capa (`src/lib/components/organisms/CamObjectBrowser.svelte:309`)
y su etiqueta alterna `Hide layer …` / `Show layer …` según el estado publicado
(`src/lib/components/organisms/CamObjectBrowser.svelte:375-377`). El comando (`src-tauri/src/lib.rs:1302-1309`) delega en
`geometry_edit_impl_with` (`src-tauri/src/lib.rs:1101-1124`), que ejecuta `Command::SetLayerVisible`
(`src-tauri/crates/cam-app/src/command.rs:806-814`) y responde con el documento ya escrito.

La interfaz nunca cambia la fila por su cuenta: instala el `DocumentStatusDto` que el comando
devolvió, sube `boardRevision` para que la vista 2D relea `board_geometry`, y vuelve a leer
`cam_context` (`src/lib/components/workbench/workbench.svelte.ts:681-706`). Una negativa devuelve
`false` y no toca nada (`src/lib/components/workbench/workbench.svelte.ts:631-633`); la frase del rechazo no se muestra todavía en ninguna parte de
la pantalla (`src/lib/components/workbench/workbench.svelte.ts:529-534`).

## Qué no hace este flujo

- No hay diálogo de «¿descartar los cambios?» antes de sustituir el documento: ver
  [estados](states.md) y sus hallazgos.
- No hay autoguardado ni archivo de recuperación.
- `lastOpened` de los recientes no se rellena (`src-tauri/src/lib.rs:93`), así que la lista no ordena
  por fecha real, sino por el orden de inserción.
- Ningún comando IPC expone `undo`/`redo`: la lista registrada
  (`src-tauri/src/lib.rs:2311-2348`) no los incluye, así que el paso de historial que crea
  `layer_set_visible` no se puede deshacer desde la interfaz todavía.
