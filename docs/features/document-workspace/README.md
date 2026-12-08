---
title: Feature — documento y espacio de trabajo
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/crates/cam-store/src/document.rs
  - src-tauri/crates/cam-app/src/lib.rs
  - src/routes/+page.svelte
  - src/routes/workspace/+page.svelte
  - src/routes/workbench/+page.svelte
  - src/routes/settings/+page.svelte
  - src/lib/components/organisms/StartScreen.svelte
  - src/lib/components/organisms/SettingsDialog.svelte
verified: 4b193bf
status: current
---

# Documento y espacio de trabajo

Abrir, crear y guardar un documento `.cmc`, la pantalla de inicio con los proyectos recientes, los
ajustes de la aplicación y el ciclo de vida del documento que se está editando (sucio, historial de
deshacer).

Casos de uso, uno por línea:

- **Crear** un documento nuevo: el estado arranca con el tablero por defecto del modelo y sin ruta
  (`new_document_impl`, `src-tauri/src/lib.rs:809`).
- **Abrir** un `.cmc` desde el disco o desde la lista de recientes (`open_document_impl`,
  `src-tauri/src/lib.rs:820`).
- **Guardar** sobre la ruta actual, o **guardar como** cuando el documento aún no tiene ruta
  (`save_document_impl`, `src-tauri/src/lib.rs:900`).
- **Ver y editar los ajustes** de la aplicación; hoy solo el tema (`SettingsDto`,
  `src-tauri/src/lib.rs:99`).

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    subgraph ui["Contenedor Svelte"]
        page["/ (pantalla de inicio) y /workspace"]
        start["StartScreen"]
        dlg["SettingsDialog"]
    end
    subgraph host["Contenedor Tauri"]
        rt["AppRuntime: Mutex de RuntimeState"]
        cmds["document_status · new_document · open_document · save_document · list_recents · get_settings · update_settings"]
    end
    subgraph core["Contenedor Rust de dominio"]
        app["AppState (historial, dirty, selección)"]
        store["cam_store::document"]
    end
    page --> start --> cmds
    dlg --> cmds
    cmds --> rt --> app
    cmds --> store
    store -->|"document.json"| file[("ruta .cmc, ZIP")]
    rt -->|"recents.json · settings.json"| data[("directorio de datos")]
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `RuntimeState` | Estado del proceso: `AppState`, ruta del documento, directorio de datos, recientes y ajustes | `src-tauri/src/lib.rs:139` |
| `AppState` | Documento, selección, historial de instantáneas y bandera `dirty` | `src-tauri/crates/cam-app/src/lib.rs:113` |
| `cam_store::document` | El contenedor `.cmc`: ZIP con `document.json`, escritura atómica | `src-tauri/crates/cam-store/src/document.rs` |
| `StartScreen` | Pantalla de inicio: crear, abrir, abrir carpeta de fabricación y recientes | `src/lib/components/organisms/StartScreen.svelte` |
| `SettingsDialog` | Diálogo de ajustes: el tema y la biblioteca de herramientas se confirman con un solo *Save changes* | `src/lib/components/organisms/SettingsDialog.svelte:217` |

Las formas exactas de los argumentos de cada comando IPC están en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md); los tres archivos que la aplicación escribe en su
directorio de datos y las variables de entorno, en
[docs/operations/config.md](../../operations/config.md); los códigos de error de esta capacidad,
`document_open_failed`, `document_save_failed` y `document_path_missing`, en el
[catálogo de errores](../../operations/errors.md). Este documento no los repite.

## El documento en memoria frente al documento en disco

`AppState` (`src-tauri/crates/cam-app/src/lib.rs:113`) es la única fuente de verdad mientras la
aplicación corre: el documento, la cámara, la selección, el historial y `dirty`. La ruta del archivo
**no** vive ahí, vive en `RuntimeState::path` (`src-tauri/src/lib.rs:141`), porque `AppState` no
conoce el sistema de archivos.

El historial son instantáneas completas del documento, no operaciones inversas
(`src-tauri/crates/cam-app/src/lib.rs:1-19`, decisión D-M1-1): `MAX_HISTORY` pasos
(`src-tauri/crates/cam-app/src/lib.rs:39`) y un contador de pasos descartados
(`history_dropped`, `src-tauri/crates/cam-app/src/lib.rs:258`).

## Depende de / lo usan

- Usa: `cam-store` para el contenedor `.cmc` y los dos archivos JSON del directorio de datos;
  `cam-app` para el estado editable.
- Lo usan: [cam-authoring](../cam-authoring/README.md) (cada comando de autoría pasa por
  `AppState::execute`) y [tool-library](../tool-library/README.md) (la biblioteca se abre desde el
  diálogo de ajustes, `src/lib/components/organisms/SettingsDialog.svelte:561`).
- La importación de una carpeta de fabricación es de
  [board-import](../board-import/README.md), aunque su comando viva en el mismo host.

## Ver también

[Datos](data.md) · [Estados](states.md) · [Flujos](flows.md) · IPC en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md) · configuración en
[docs/operations/config.md](../../operations/config.md)
