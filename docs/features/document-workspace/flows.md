---
title: Feature — flujos del documento
owner: TBD
sources:
  - src/routes/+page.svelte
  - src/routes/workbench/+page.svelte
  - src-tauri/src/lib.rs
  - src-tauri/crates/cam-store/src/document.rs
  - src-tauri/crates/cam-app/src/lib.rs
verified: 4b193bf
status: current
---

# Flujos

Dos flujos son críticos: abrir un documento que ya existe y guardarlo. Los dos pasan por el mismo
cerrojo del proceso (`AppRuntime::0`, un `Mutex`), así que cada uno es una sección crítica completa:
mientras corre, ningún otro comando IPC toca el estado (`RuntimeState` en
`src-tauri/src/lib.rs:139`, `AppRuntime(Mutex<RuntimeState>)` en `:147`).

## Abrir un `.cmc`

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Page as "+page.svelte"
    participant Host as "IPC (src-tauri)"
    participant Store as "cam_store::document"
    participant Disk as Disco

    P->>Page: Abrir…
    Page->>Disk: diálogo (extensions cmc, json)
    alt la persona cancela
        Page-->>P: no ocurre nada (return)
    else hay ruta
        Page->>Host: invoke open_document { path }
        Host->>Store: load_document(path)
        Store->>Disk: lee el ZIP y document.json
        alt el ZIP, el JSON o la validación fallan
            Store-->>Host: StoreError
            Host-->>Page: document_open_failed
            Page-->>P: mensaje de error, sigue en la pantalla de inicio
        else documento válido
            Host->>Host: replace_document: historial y selección vacíos, dirty = false
            Host->>Host: path = Some, record_recent
            Host-->>Page: DocumentStatusDto
            Page->>Page: goto('/workspace')
        end
    end
```

El orden importa: se parsea y valida **antes** de tomar el cerrojo (`open_document_impl`,
`src-tauri/src/lib.rs:820`), así que un archivo ilegible no bloquea el estado ni deja el documento
anterior a medias. Al fallar, el documento abierto sigue siendo el de antes.

## Guardar y guardar como

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant WB as "workbench/+page.svelte"
    participant Host as "IPC (src-tauri)"
    participant Store as "cam_store::document"
    participant Disk as Disco

    P->>WB: Guardar o Guardar como
    opt Guardar como
        WB->>Disk: diálogo save (extensions cmc)
    end
    WB->>Host: invoke save_document { path }
    Host->>Host: ruta = argumento, o state.path
    alt no hay ninguna ruta
        Host-->>WB: document_path_missing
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
```

Sin reintentos y sin idempotencia: un fallo no se reintenta solo, se informa. La atomicidad la da el
`rename` a un archivo hermano, no un *journal*: un corte entre la escritura del temporal y el `rename`
deja el documento anterior legible y un `.tmp` huérfano (`write_atomically`,
`cam-store/src/document.rs:176-204`).

El guardado escribe una **copia** del documento tomada bajo el cerrojo y solo después marca
`saved` (`save_document_impl`, `src-tauri/src/lib.rs:900-921`), así que un comando de edición no puede
colarse entre lo que se escribió y lo que se marcó como guardado.

## Qué no hace este flujo

- No hay diálogo de «¿descartar los cambios?» antes de sustituir el documento: ver
  [estados](states.md) y sus hallazgos.
- No hay autoguardado ni archivo de recuperación.
- `lastOpened` de los recientes no se rellena (`src-tauri/src/lib.rs:86`), así que la lista no ordena
  por fecha real, sino por el orden de inserción.
