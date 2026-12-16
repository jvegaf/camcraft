---
title: Contexto de sistema (C4 nivel 1)
owner: TBD
sources:
  - src-tauri/src/**
  - src-tauri/capabilities/**
  - src-tauri/crates/cam-gerber/src/**
  - src-tauri/crates/cam-excellon/src/**
  - src-tauri/crates/cam-import/src/**
  - src-tauri/crates/cam-export/src/**
  - src-tauri/crates/cam-post/src/**
  - src-tauri/crates/cam-post/posts/*.pp
  - src-tauri/crates/cam-store/src/**
  - src/routes/**
verified: 0c19419
status: current
---

# Contexto de sistema (C4 nivel 1)

camcraft es una aplicación de escritorio para mecanizar placas PCB. Recibe los archivos de una placa
(Gerber RS-274X, taladrado Excellon, DXF, SVG), deja editarlos y emite el G-code que la mecaniza. El
**sistema en alcance** es la aplicación completa: el host Tauri (`src-tauri/src/main.rs:4-6` llama a
`camcraft_lib::run`, que vive en `src-tauri/src/lib.rs:2266`) y la SPA SvelteKit que ese host carga
(`src/routes/**`), montados sobre los crates del workspace (`Cargo.toml:3-22`).

El host tiene tres módulos propios: `src-tauri/src/lib.rs` (comandos IPC y estado de la aplicación),
`src-tauri/src/board_geometry.rs` (la placa del documento publicada como primitivas 2D por capa) y
`src-tauri/src/program.rs` (el programa G-code: generación, ensamblado y emisión).

```mermaid
flowchart LR
    user(["Usuario de PCB-CAM"])

    subgraph app["camcraft — sistema en alcance"]
        spa["SPA SvelteKit<br/><i>src/routes/**</i>"]
        host["Host Tauri<br/><i>src-tauri/src/{main,lib}.rs</i>"]
        core["Motor CAM<br/><i>cam-app, cam-ops, cam-store</i>"]
    end

    subgraph lee["Archivos que lee (externos)"]
        gerber["Gerber RS-274X<br/><i>cam-gerber</i>"]
        excellon["Taladrado Excellon<br/><i>cam-excellon</i>"]
        cad["DXF y SVG<br/><i>cam-import/src/{dxf,svg}.rs</i>"]
        cmc["Documento .cmc<br/><i>cam-store</i>"]
    end

    subgraph escribe["Archivos que escribe (externos)"]
        gcode["G-code por dialecto .pp<br/><i>cam-post</i>"]
        export["Gerber, Excellon, DXF, SVG<br/><i>cam-export</i>"]
    end

    user -->|"importa, edita, exporta"| spa
    spa -->|"IPC de Tauri"| host
    host --> core
    core -->|"parsea"| gerber
    core -->|"parsea"| excellon
    core -->|"parsea"| cad
    core -->|"abre y guarda"| cmc
    core -->|"emite"| gcode
    core -->|"exporta"| export
```

| Actor o sistema | Rol | Integración | Dueño en código |
|---|---|---|---|
| Usuario de PCB-CAM | Importa los archivos de la placa, edita geometrías, mantiene la librería de herramientas y emite el G-code | Ventana Tauri (WebView con la SPA); la ventana de librería de herramientas se dibuja dentro de la misma ventana (`src/lib/components/organisms/ToolLibraryWindow.svelte`, `role="dialog"`, montada en `src/routes/+layout.svelte:24`) | `src-tauri/src/lib.rs:2266`, `src/routes/**` |
| Gerber RS-274X | Fuente de las capas de cobre, máscara y serigrafía | Archivo en disco, leído como texto | `cam-gerber` (`src-tauri/crates/cam-gerber/src/`) |
| Taladrado Excellon | Fuente de los agujeros de taladrado | Archivo en disco, leído como texto | `cam-excellon` (`src-tauri/crates/cam-excellon/src/`) |
| DXF | Geometría de entrada en formato CAD | Archivo en disco, ASCII | `cam-import/src/dxf.rs` |
| SVG | Geometría de entrada vectorial | Archivo en disco, XML | `cam-import/src/svg.rs` |
| Documento `.cmc` | Contenedor de trabajo: ZIP con `document.json` | Archivo en disco, abierto y guardado por la app | `cam-store` (`src-tauri/crates/cam-store/src/lib.rs:5`) |
| G-code | Salida que mecaniza la placa | Archivo de texto o stdout, según el dialecto `.pp` | `cam-post` (`src-tauri/crates/cam-post/posts/{grbl,marlin,repetier}.pp`) |
| Gerber / Excellon / DXF / SVG | Salida de ida y vuelta para revisar o reutilizar la geometría | Archivo en disco | `cam-export` (`src-tauri/crates/cam-export/src/{gerber,excellon,dxf,svg}.rs`) |

## Límites del sistema

- **Sin servidor.** El producto es un solo proceso de escritorio. No hay backend, ni base de datos
  remota, ni proceso que escuche en red: la lista de dependencias del host son `tauri`,
  `tauri-plugin-opener`, `tauri-plugin-dialog`, `tauri-plugin-log`, `serde` y `serde_json`
  (`src-tauri/Cargo.toml:20-26`), y la única capability de la ventana principal concede
  `core:default`, `opener:default`, `log:default` y `dialog:default`
  (`src-tauri/capabilities/default.json`).
- **Sin cuentas.** No hay autenticación ni sesión de usuario en ninguna parte del árbol: el host no
  tiene comando de login y `cam-store` persiste documentos en disco, no identidades.
- **Sin dependencia de red.** Ningún crate del workspace declara un cliente HTTP
  (`Cargo.toml:31-58`); el trabajo ocurre sobre archivos que el usuario elige. El plugin `opener`
  abre rutas del sistema operativo con la aplicación que el usuario ya tiene, no trae datos.
- **La frontera es el sistema de archivos.** Todo lo externo entra o sale como archivo: los seis
  formatos de la tabla.
- **El estado propio vive en el directorio de datos de la aplicación.** `recents.json`
  (`src-tauri/src/lib.rs:49-50`), `settings.json` (`:121-122`) y la librería de herramientas
  `tools.sqlite` (`src-tauri/src/lib.rs:1982`, `src-tauri/src/lib.rs:2035-2044`) se guardan bajo `app_data_dir()/camcraft` (`src-tauri/src/lib.rs:3027`) y no salen de
  la máquina.

> Inferred: el motor CAM vive en crates separados del host (`cam-app`, `cam-ops`, `cam-store`, …)
> porque el mismo comportamiento tiene que ser alcanzable sin ventana — es lo que `cam-cli` declara
> como su razón de existir (`src-tauri/crates/cam-cli/src/lib.rs:1-5`). El contexto no depende de esa
> intención, pero explica por qué la frontera del sistema es de archivos y no de API.

## Open questions

- No hay una fuente que declare qué versiones de Gerber RS-274X o de Excellon se soportan por
  contrato. `TBD (owner: TBD)`.
- No hay una fuente que declare el tamaño máximo de placa o de archivo admitido. `TBD (owner: TBD)`.
