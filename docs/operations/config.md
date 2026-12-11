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
verified: 0c19419
status: current
---

# Configuración

Camcraft no tiene archivo de configuración de la aplicación ni `.env`: se configura con variables de
entorno, con los archivos que la aplicación escribe en su directorio de datos y con los archivos que la
persona abre (`.cmc`, `.pp`). Todo lo de esta página se lee en el código citado.

Hay **dos aplicaciones** en el repositorio y cada una resuelve su directorio de datos por su cuenta:

- la aplicación Tauri (`src-tauri`, interfaz Svelte en `src/`), que escribe en
  `<app_data_dir()>/camcraft` (`src-tauri/src/lib.rs:2137`);
- el shell de escritorio egui (`cam-desktop`, `cam-ui`), que escribe su biblioteca de herramientas en
  `$XDG_DATA_HOME/campilot` (`src-tauri/crates/cam-ui/src/tool_library/library.rs:47-71`).

`CAM_PILOT_DATA_DIR` solo afecta al segundo: la aplicación Tauri no la lee (`grep` de esa variable
sobre `src-tauri/src/` la encuentra únicamente en `cam-ui`).

## Tabla

| Nombre | Dónde vive | Valor por defecto | Efecto | Quién lo cambia |
|---|---|---|---|---|
| `CAM_UI_SCENE` | entorno del proceso del shell egui | sin definir | Levanta la ventana en una escena fija de revisión visual: `start-screen`, `floating-shell` o `settings` (`src-tauri/crates/cam-desktop/src/main.rs:23-42`). Un valor desconocido no rompe nada: escribe `CAM_UI_SCENE desconocida: <valor>` en stderr y arranca normal (`main.rs:38-41`) | `scripts/ui-review-sway.sh:128`, que la pone por escena; en uso normal no se define |
| `TAURI_DEV_HOST` | entorno del proceso | sin definir (Vite escucha en `127.0.0.1`) | Host del servidor de desarrollo de Vite y de HMR; cuando se define, HMR pasa a `ws://<host>:1421` (`vite.config.js:6`, `:17-28`). Tauri sigue apuntando a `http://localhost:1420` (`src-tauri/tauri.conf.json:8`) | la persona, para servir el frontend a otra máquina o dispositivo |
| `CAM_PILOT_DATA_DIR` | entorno del proceso del shell egui | sin definir | Sustituye por completo el directorio donde `cam-ui` guarda `tools.sqlite`; es su única variable de override y la única lectura de entorno de ese crate (`src-tauri/crates/cam-ui/src/tool_library/library.rs:9-12`, `:36-45`). La aplicación Tauri no la consulta | la persona que quiere dos bibliotecas separadas, y los tests, que se dan un directorio temporal (`cam-ui/tests/ui_snapshot.rs:30`, `:161`) |
| `XDG_DATA_HOME`, `HOME`, `APPDATA` | entorno del sistema | los del sistema operativo | Base del directorio de datos de `cam-ui` cuando `CAM_PILOT_DATA_DIR` no está: en Windows `%APPDATA%`; en el resto, `$XDG_DATA_HOME` o `$HOME/.local/share` (`library.rs:45-71`). La aplicación Tauri no las lee: usa el directorio de datos que le da Tauri | nadie desde la app; los pone el escritorio |
| `GENTLE_TOOLING_TESTS` | entorno del proceso | sin definir (el arnés corre) | `0` salta `scripts/test-worktree-tooling.sh` dentro del gate, para no correr el arnés dentro de un fixture (`scripts/check.sh:22-29`) | CI, las recetas de worktree y quien corre el gate desde un fixture |
| `recents.json` | `<datos de la app>/camcraft/recents.json` (`src-tauri/src/lib.rs:48-50`, `:2137`) | ausente (lista vacía) | Lista de proyectos recientes de la aplicación Tauri, en JSON con `name`, `path` y `lastOpened` (`RecentProjectDto`, `lib.rs:40-46`). El host trunca a **10 entradas** (`MAX_RECENTS`, `lib.rs:38`) al leer, al escribir y al insertar (`lib.rs:60`, `:70`, `:95`), y escribe con `recents.json.tmp` + `fs::rename`, así que un fallo a mitad no deja un archivo a medias (`lib.rs:64-78`). Un archivo ausente o ilegible se lee como lista vacía (`lib.rs:52-62`). `lastOpened` se escribe siempre como cadena vacía: el código no tiene reloj en ese camino (`lib.rs:92`) | la aplicación al abrir o guardar un `.cmc` (`lib.rs:947-952`, `:888`, `:973`) |
| `settings.json` | `<datos de la app>/camcraft/settings.json` (`src-tauri/src/lib.rs:120-122`, `:2137`) | `{"theme": "dark", "postProcessorPath": null}` (`SettingsDto::default`, `lib.rs:111-118`) | Preferencia de tema que la interfaz aplica como `data-theme` en el documento (`src/lib/ds/theme.ts:13`, `:23-28`), y la ruta del último post-procesador (`.pp`) elegido en `Export G-code`, que el diálogo abierto usa como `defaultPath` y que un `update_settings` sin ruta conserva (`update_settings_impl`, `lib.rs:1065`); sin ninguna guardada el valor es `null`, nunca `""`. Si el archivo no existe o no parsea, se usa el default (`lib.rs:124-131`); también se escribe con `.tmp` + rename (`lib.rs:133-144`) | la persona, desde el diálogo de ajustes, el botón de tema de la barra o el diálogo de exportación |
| `tools.sqlite` (aplicación Tauri) | `<datos de la app>/camcraft/tools.sqlite` (`src-tauri/src/lib.rs:1218`, `:1271-1280`) | ausente hasta la primera escritura; **no** se siembra | Biblioteca de herramientas que usan los comandos IPC. La primera lectura de la biblioteca no crea el archivo: un archivo ausente se lee como biblioteca vacía (`read_tool_library`, `lib.rs:1300-1320`). `ToolLibrary::open` —el único sitio que crea o migra— se usa solo en los comandos de escritura (`open_tool_library_for_write`, `lib.rs:1579-1592`). Una biblioteca que el store rechaza (versión de esquema vieja, `-wal`, archivo que no es una biblioteca) se informa como `tool_library_unreadable` con la frase del store (`lib.rs:1284-1299`) | la persona, desde la ventana de biblioteca de herramientas; este mismo archivo es el que lee `cam_program` para resolver la herramienta de cada toolpath (`lib.rs:1300-1320`) |
| `tools.sqlite` (shell egui) | `CAM_PILOT_DATA_DIR/tools.sqlite`, o `<base de datos>/campilot/tools.sqlite` (`src-tauri/crates/cam-ui/src/tool_library/library.rs:28`, `:36-71`) | ausente la primera vez: se siembra con el catálogo de fábrica | Biblioteca de herramientas del **shell de escritorio** —una sola, compartida por todos los documentos— (`library.rs:1-8`). Solo se siembra cuando el archivo no existía; una biblioteca vaciada a propósito queda vacía (`library.rs:95-113`) | la persona, desde la biblioteca del shell; `cam-cli tools` opera el mismo formato (`cam-cli/src/lib.rs:143-146`) |
| `.cmc` (documento) | cualquier ruta que elija la persona | `untitled.cmc` mientras no hay archivo (`cam-ui/src/shell/mod.rs:649-658`) | Contenedor del proyecto: un ZIP con una entrada `document.json` (`cam-store/src/document.rs:1`, `:13`). El payload lleva la etiqueta de esquema `camcraft/document@1` (`cam-model/src/lib.rs:27`), que debe coincidir con la que soporta el build (`cam-model/src/lib.rs:1341-1347`). Las demás entradas se preservan byte a byte al guardar (`document.rs:15-25`) | la persona al guardar; la aplicación en cada edición |
| `.pp` (post-procesador) | la ruta que la persona elige en el diálogo | ninguno: sin post elegido, generar el programa falla | Dialecto de G-code, dato y no código; se guarda como **texto fuente**, no como ruta, y se valida con `cam_post::parse_post` antes de aceptarse (`cam-ui/src/shell/action.rs:295-330`; del lado Tauri, `src-tauri/src/program.rs:143-146`). El repositorio trae tres incorporados por `include_str!`: `grbl.pp`, `marlin.pp`, `repetier.pp` (`cam-post/src/lib.rs:46-56`) | la persona, al elegir el post de la ventana |
| `.cmt` | — | — | **No existe en este repositorio.** `git grep cmt` sobre `*.rs`, `*.md` y `*.json` no encuentra ninguna lectura de ese formato; el único archivo de herramientas que se lee y se escribe es el JSON de biblioteca de `cam-store/src/tool_file.rs:1-15` (`format: "campilot-tool-library"`, versión 1) | — |

Los dos `tools.sqlite` son archivos distintos con el mismo nombre: la aplicación Tauri lo pone en su
directorio de datos y el shell egui en el suyo, así que cada superficie tiene su propia biblioteca y
`CAM_PILOT_DATA_DIR` mueve solo la del shell. `recents.json` y `settings.json` cuelgan del directorio
de datos que resuelve Tauri más el sufijo `camcraft` (`src-tauri/src/lib.rs:2137`). Son directorios
distintos por diseño de cada módulo, no uno solo.

Las dos listas de recientes son también dos: la aplicación Tauri lee y escribe `recents.json` con tope
de 10 (`src-tauri/src/lib.rs:38`), y el shell egui guarda la suya con tope de 12
(`cam-ui/src/start_screen.rs:43`). `list_recents` contesta el estado en memoria que el `setup` cargó al
arrancar (`src-tauri/src/lib.rs:2138-2147`, `:977-982`), no una relectura del archivo por llamada.

## Directorio de datos, en una vista

```mermaid
flowchart TD
  host["Datos del host<br/>app_data_dir()/camcraft"] --> recents["recents.json<br/>max 10, escritura atomica"]
  host --> settings["settings.json<br/>default theme dark"]
  host --> toolsapp["tools.sqlite<br/>creado en la primera escritura"]
  ui["Datos de cam-ui<br/>CAM_PILOT_DATA_DIR o base/campilot"] --> toolsshell["tools.sqlite<br/>sembrado solo si no existia"]
  doc[".cmc elegido por la persona"] --> zip["ZIP con document.json<br/>esquema camcraft/document@1"]
  post[".pp elegido por la persona"] --> pp["texto fuente validado<br/>parse_post"]
```

## Lo que no se configura aquí

Los flags de cada comando de línea de comandos (`--post`, `--diameter`, `--feed`, `--plunge`,
`--spindle`, `--out`, …) no se repiten en esta página: `cam-cli --help` los enumera desde la
constante `HELP` (`src-tauri/crates/cam-cli/src/lib.rs:57-156`), y su referencia por comando vive en
`docs/api/cli.md`.

## Preguntas abiertas

- Cuál de los dos directorios de datos es el definitivo cuando ambos crezcan: `TBD (owner: TBD)`.
  Hoy conviven `<app_data_dir>/camcraft` (`src-tauri/src/lib.rs:2137`) y `…/campilot`
  (`cam-ui/src/tool_library/library.rs:54`), y cada uno tiene su propio `tools.sqlite`.
- Si las dos bibliotecas de herramientas (la de la aplicación Tauri y la del shell egui) deben ser la
  misma: `TBD (owner: TBD)`. Hoy son archivos independientes en directorios independientes y ninguna
  fuente dice si esa separación es definitiva.
- Tope de la lista de recientes: el host Tauri escribe como máximo 10 (`src-tauri/src/lib.rs:38`) y el
  shell egui declara 12 (`cam-ui/src/start_screen.rs:43`). Cuál manda: `TBD (owner: TBD)`.
- `lastOpened` se escribe vacío (`src-tauri/src/lib.rs:92`) y ninguna fuente dice de dónde debe salir
  la marca de tiempo: `TBD (owner: TBD)`.
- Si `.cmt` (formato de herramientas de otra herramienta) debe leerse alguna vez: `TBD (owner: TBD)`.
  Hoy el repositorio no lo menciona.
