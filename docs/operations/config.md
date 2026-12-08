---
title: Configuración
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/crates/cam-ui/src/tool_library/library.rs
  - src-tauri/crates/cam-ui/src/start_screen.rs
  - src-tauri/crates/cam-store/src/document.rs
  - src-tauri/crates/cam-store/src/tool_file.rs
  - src-tauri/crates/cam-post/src/lib.rs
  - src-tauri/crates/cam-desktop/src/main.rs
  - vite.config.js
  - scripts/check.sh
verified: 4b193bf
status: current
---

# Configuración

Camcraft no tiene archivo de configuración de la aplicación ni `.env`: se configura con variables de
entorno, con tres archivos que la aplicación escribe en su directorio de datos y con los archivos que
la persona abre (`.cmc`, `.pp`). Todo lo de esta página se lee en el código citado.

## Tabla

| Nombre | Dónde vive | Valor por defecto | Efecto | Quién lo cambia |
|---|---|---|---|---|
| `CAM_UI_SCENE` | entorno del proceso | sin definir | Levanta la ventana en una escena fija de revisión visual: `start-screen`, `floating-shell` o `settings` (`src-tauri/crates/cam-desktop/src/main.rs:26-43`). Un valor desconocido no rompe nada: escribe `CAM_UI_SCENE desconocida: <valor>` en stderr y arranca normal (`main.rs:38-41`) | `scripts/ui-review-sway.sh:128`, que la pone por escena; en uso normal no se define |
| `TAURI_DEV_HOST` | entorno del proceso | sin definir (Vite escucha en `127.0.0.1`) | Host del servidor de desarrollo de Vite y de HMR; cuando se define, HMR pasa a `ws://<host>:1421` (`vite.config.js:6`, `:17-28`). Tauri sigue apuntando a `http://localhost:1420` (`src-tauri/tauri.conf.json:8`) | la persona, para servir el frontend a otra máquina o dispositivo |
| `CAM_PILOT_DATA_DIR` | entorno del proceso | sin definir | Sustituye por completo el directorio donde `cam-ui` guarda `tools.sqlite`; es su única variable de override (`src-tauri/crates/cam-ui/src/tool_library/library.rs:9-12`, `:36-45`) | la persona que quiere dos bibliotecas separadas, y los tests, que se dan un directorio temporal (`cam-ui/tests/ui_snapshot.rs:30`, `:161`) |
| `XDG_DATA_HOME`, `HOME`, `APPDATA` | entorno del sistema | los del sistema operativo | Base del directorio de datos cuando `CAM_PILOT_DATA_DIR` no está: en Windows `%APPDATA%`; en el resto, `$XDG_DATA_HOME` o `$HOME/.local/share` (`library.rs:46-71`) | nadie desde la app; los pone el escritorio |
| `GENTLE_TOOLING_TESTS` | entorno del proceso | sin definir (el arnés corre) | `0` salta `scripts/test-worktree-tooling.sh` dentro del gate, para no correr el arnés dentro de un fixture (`scripts/check.sh:18-25`) | CI, las recetas de worktree y quien corre el gate desde un fixture |
| `recents.json` | `<datos de la app>/camcraft/recents.json` | ausente (lista vacía) | Lista de proyectos recientes de la pantalla de inicio, en JSON con `name`, `path` y `lastOpened` (`src-tauri/src/lib.rs:40-47`). El host trunca a **10 entradas** al leer, al escribir y al insertar (`lib.rs:37`, `:59`, `:69`, `:94`) y escribe con `recents.json.tmp` + `fs::rename`, así que un fallo a mitad no deja un archivo a medias (`lib.rs:63-77`) | la aplicación al abrir o guardar un `.cmc` (`lib.rs:894-896`) |
| `settings.json` | `<datos de la app>/camcraft/settings.json` | `{"theme":"dark"}` (`src-tauri/src/lib.rs:99-107`) | Preferencia de tema que la interfaz aplica como `data-theme` en el documento (`src/lib/ds/theme.ts:13`, `:23-28`). Si el archivo no existe o no parsea, se usa el default (`lib.rs:114-122`); también se escribe con `.tmp` + rename (`lib.rs:124-139`) | la persona, desde el diálogo de ajustes o el botón de tema de la barra |
| `tools.sqlite` | `CAM_PILOT_DATA_DIR/tools.sqlite`, o `<base de datos>/campilot/tools.sqlite` | ausente la primera vez: se siembra con el catálogo de fábrica | Biblioteca de herramientas de la **aplicación** —una sola, compartida por todos los documentos— (`library.rs:1-8`, `:28`). Solo se siembra cuando el archivo no existía; una biblioteca vaciada a propósito queda vacía (`library.rs:16-19`) | la persona, desde la biblioteca de herramientas; `cam-cli tools` opera el mismo formato (`cam-cli/src/lib.rs:143-146`) |
| `.cmc` (documento) | cualquier ruta que elija la persona | `untitled.cmc` mientras no hay archivo (`cam-ui/src/shell/mod.rs:649-658`) | Contenedor del proyecto: un ZIP con una entrada `document.json` (`cam-store/src/document.rs:1`, `:13`). El payload lleva la etiqueta de esquema `camcraft/document@1` (`cam-model/src/lib.rs:27`), que debe coincidir con la que soporta el build (`cam-model/src/lib.rs:1341-1347`). Las demás entradas se preservan byte a byte al guardar (`document.rs:15-25`) | la persona al guardar; la aplicación en cada edición |
| `.pp` (post-procesador) | la ruta que la persona elige en el diálogo | ninguno: sin post elegido, generar el programa falla | Dialecto de G-code, dato y no código; se guarda como **texto fuente**, no como ruta, y se valida con `cam_post::parse_post` antes de aceptarse (`cam-ui/src/shell/action.rs:295-330`). El repositorio trae tres incorporados por `include_str!`: `grbl.pp`, `marlin.pp`, `repetier.pp` (`cam-post/src/lib.rs:46-56`) | la persona, al elegir el post de la ventana |
| `.cmt` | — | — | **No existe en este repositorio.** `git grep cmt` sobre `*.rs`, `*.md` y `*.json` no encuentra ninguna lectura de ese formato; el único archivo de herramientas que se lee y escribe es el JSON de biblioteca de `cam-store/src/tool_file.rs:1-15` (`format: "campilot-tool-library"`, versión 1) | — |

`recents.json` y `settings.json` cuelgan del directorio de datos que resuelve Tauri más el sufijo
`camcraft` (`src-tauri/src/lib.rs:1821`), mientras que `tools.sqlite` cuelga de
`$XDG_DATA_HOME/campilot` o de `CAM_PILOT_DATA_DIR` (`library.rs:36-71`). Son dos directorios
distintos por diseño de cada módulo, no uno solo.

## Directorio de datos, en una vista

```mermaid
flowchart TD
  host["Datos del host<br/>app_data_dir()/camcraft"] --> recents["recents.json<br/>max 10, escritura atomica"]
  host --> settings["settings.json<br/>default theme dark"]
  ui["Datos de cam-ui<br/>CAM_PILOT_DATA_DIR o base/campilot"] --> tools["tools.sqlite<br/>sembrado solo si no existia"]
  doc[".cmc elegido por la persona"] --> zip["ZIP con document.json<br/>esquema camcraft/document@1"]
  post[".pp elegido por la persona"] --> pp["texto fuente validado<br/>parse_post"]
```

## Lo que no se configura aquí

Los flags de cada comando de línea de comandos (`--post`, `--diameter`, `--feed`, `--plunge`,
`--spindle`, `--out`, …) no se repiten en esta página: `cam-cli --help` los enumera desde la
constante `HELP` (`src-tauri/crates/cam-cli/src/lib.rs:60-149`), y su referencia por comando vive en
`docs/api/cli.md` (T4 de `odd/tasks/130-architecture-docs.md`, todavía no escrito en este commit).

## Preguntas abiertas

- Cuál de los dos directorios de datos es el definitivo cuando ambos crezcan: `TBD (owner: TBD)`.
  Hoy conviven `<app_data_dir>/camcraft` (`src-tauri/src/lib.rs:1821`) y `…/campilot`
  (`cam-ui/src/tool_library/library.rs:54`).
- Tope de la lista de recientes: el host escribe como máximo 10 (`src-tauri/src/lib.rs:37`) y la
  interfaz declara 12 (`cam-ui/src/start_screen.rs:43`). Cuál manda: `TBD (owner: TBD)`.
- Si `.cmt` (formato de herramientas de otra herramienta) debe leerse alguna vez: `TBD (owner: TBD)`.
  Hoy el repositorio no lo menciona.
