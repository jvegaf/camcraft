---
title: Configuración
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/crates/cam-store/src/document.rs
  - src-tauri/crates/cam-store/src/tool_file.rs
  - src-tauri/crates/cam-post/src/lib.rs
  - vite.config.js
  - scripts/check.sh
verified: 0c19419
status: current
---

# Configuración

Camcraft no tiene archivo de configuración de la aplicación ni `.env`: se configura con variables de
entorno, con los archivos que la aplicación escribe en su directorio de datos y con los archivos que la
persona abre (`.cmc`, `.pp`). Todo lo de esta página se lee en el código citado.

Hay **una aplicación** en el repositorio: la aplicación Tauri (`src-tauri`, interfaz Svelte en `src/`),
que escribe en `<app_data_dir()>/camcraft` (`src-tauri/src/lib.rs:2279`).

## Tabla

| Nombre | Dónde vive | Valor por defecto | Efecto | Quién lo cambia |
|---|---|---|---|---|
| `TAURI_DEV_HOST` | entorno del proceso | sin definir (Vite escucha en `127.0.0.1`) | Host del servidor de desarrollo de Vite y de HMR; cuando se define, HMR pasa a `ws://<host>:1421` (`vite.config.js:6`, `:17-28`). Tauri sigue apuntando a `http://localhost:1420` (`src-tauri/tauri.conf.json:8`) | la persona, para servir el frontend a otra máquina o dispositivo |
| `GENTLE_TOOLING_TESTS` | entorno del proceso | sin definir (el arnés corre) | `0` salta `scripts/test-worktree-tooling.sh` dentro del gate, para no correr el arnés dentro de un fixture (`scripts/check.sh:22-29`) | CI, las recetas de worktree y quien corre el gate desde un fixture |
| `CAMCRAFT_DATA_DIR` | entorno del proceso | sin definir (`app_data_dir()/camcraft`) | Directorio de datos de la aplicación: si está definida y no vacía, `settings.json`, `recents.json`, `tools.sqlite` y el log se escriben ahí y ninguno en el directorio por defecto; vacía cuenta como no definida (`src-tauri/src/lib.rs:3366-3380`, `:3397-3401`) | la persona, para una instalación de prueba, una copia portable o un segundo perfil |
| `recents.json` | `<datos de la app>/camcraft/recents.json` (`src-tauri/src/lib.rs:49-51`, `:2279`) | ausente (lista vacía) | Lista de proyectos recientes de la aplicación Tauri, en JSON con `name`, `path` y `lastOpened` (`RecentProjectDto`, `lib.rs:40-46`). El host trunca a **10 entradas** (`MAX_RECENTS`, `lib.rs:38`) al leer, al escribir y al insertar (`lib.rs:60`, `:70`, `:95`), y escribe con `recents.json.tmp` + `fs::rename`, así que un fallo a mitad no deja un archivo a medias (`lib.rs:64-78`). Un archivo ausente o ilegible se lee como lista vacía (`lib.rs:52-62`). `lastOpened` se escribe siempre como cadena vacía: el código no tiene reloj en ese camino (`lib.rs:92`) | la aplicación al abrir o guardar un `.cmc` (`lib.rs:947-952`, `:888`, `:973`) |
| `settings.json` | `<datos de la app>/camcraft/settings.json` (`src-tauri/src/lib.rs:121-123`, `:3372-3380`) | `{"theme": "dark", "postProcessorPath": null}` (`SettingsDto::default`, `lib.rs:111-118`) | Preferencia de tema que la interfaz aplica como `data-theme` en el documento (`src/lib/ds/theme.ts:13`, `:23-28`), la ruta del último post-procesador (`.pp`) elegido en `Export G-code`, que el diálogo abierto usa como `defaultPath` y que un `update_settings` sin ruta conserva (`update_settings_impl`, `lib.rs:1065`), y los valores de mecanizado que el diálogo de programa recuerda entre sesiones (`machining`: diámetro, avance, plunge y husillo, `MachiningSettingsDto`, `src-tauri/src/lib.rs:160-171`); sin post guardado el valor es `null`, nunca `""`. Si el archivo no existe o no parsea, se usa el default (`lib.rs:124-131`); también se escribe con `.tmp` + rename (`lib.rs:133-144`) | la persona, desde el diálogo de ajustes, el botón de tema de la barra, el diálogo de exportación o el diálogo de programa |
| `tools.sqlite` (aplicación Tauri) | `<datos de la app>/camcraft/tools.sqlite` (`src-tauri/src/lib.rs:1344`, `:1397`) | ausente hasta la primera escritura; **no** se siembra | Biblioteca de herramientas que usan los comandos IPC. La primera lectura de la biblioteca no crea el archivo: un archivo ausente se lee como biblioteca vacía (`read_tool_library`, `lib.rs:1397`). `ToolLibrary::open` —el único sitio que crea o migra— se usa solo en los comandos de escritura (`open_tool_library_for_write`, `lib.rs:1684`). Una biblioteca que el store rechaza (versión de esquema vieja, `-wal`, archivo que no es una biblioteca) se informa como `tool_library_unreadable` con la frase del store (`lib.rs:1386`) | la persona, desde la ventana de biblioteca de herramientas; este mismo archivo es el que lee `cam_program` para resolver la herramienta de cada toolpath (`lib.rs:1292`) |
| `.cmc` (documento) | cualquier ruta que elija la persona | — | Contenedor del proyecto: un ZIP con una entrada `document.json` (`cam-store/src/document.rs:1`, `:13`). El payload lleva la etiqueta de esquema `camcraft/document@1` (`cam-model/src/lib.rs:27`), que debe coincidir con la que soporta el build (`cam-model/src/lib.rs:1341-1347`). Las demás entradas se preservan byte a byte al guardar (`document.rs:15-25`) | la persona al guardar; la aplicación en cada edición |
| `.pp` (post-procesador) | la ruta que la persona elige en el diálogo | ninguno: sin post elegido, generar el programa falla | Dialecto de G-code, dato y no código; se guarda como **texto fuente**, no como ruta, y se valida con `cam_post::parse_post` antes de aceptarse (del lado Tauri, `src-tauri/src/program.rs:143-146`). El repositorio trae tres incorporados por `include_str!`: `grbl.pp`, `marlin.pp`, `repetier.pp` (`cam-post/src/lib.rs:46-56`) | la persona, al elegir el post de la ventana |
| `.cmt` | — | — | **No existe en este repositorio.** `git grep cmt` sobre `*.rs`, `*.md` y `*.json` no encuentra ninguna lectura de ese formato; el único archivo de herramientas que se lee y se escribe es el JSON de biblioteca de `cam-store/src/tool_file.rs:1-15` (`format: "campilot-tool-library"`, versión 1) | — |

`recents.json` y `settings.json` cuelgan del directorio de datos: `CAMCRAFT_DATA_DIR` si está
definida y no vacía, o el que resuelve Tauri más el sufijo `camcraft` (`src-tauri/src/lib.rs:3372-3380`). La lista de recientes tiene tope de 10
(`src-tauri/src/lib.rs:39`). `list_recents` contesta el estado en memoria que el `setup` cargó al
arrancar (`src-tauri/src/lib.rs:2182-2191`, `:1003-1008`), no una relectura del archivo por llamada.

## Directorio de datos, en una vista

```mermaid
flowchart TD
  host["Datos del host<br/>app_data_dir()/camcraft"] --> recents["recents.json<br/>max 10, escritura atomica"]
  host --> settings["settings.json<br/>default theme dark"]
  host --> toolsapp["tools.sqlite<br/>creado en la primera escritura"]
  doc[".cmc elegido por la persona"] --> zip["ZIP con document.json<br/>esquema camcraft/document@1"]
  post[".pp elegido por la persona"] --> pp["texto fuente validado<br/>parse_post"]
```

## Lo que no se configura aquí

Los flags de cada comando de línea de comandos (`--post`, `--diameter`, `--feed`, `--plunge`,
`--spindle`, `--out`, …) no se repiten en esta página: `cam-cli --help` los enumera desde la
constante `HELP` (`src-tauri/crates/cam-cli/src/lib.rs:57-156`), y su referencia por comando vive en
`docs/api/cli.md`.

## Preguntas abiertas

- `lastOpened` se escribe vacío (`src-tauri/src/lib.rs:93`) y ninguna fuente dice de dónde debe salir
  la marca de tiempo: `TBD (owner: TBD)`.
- Si `.cmt` (formato de herramientas de otra herramienta) debe leerse alguna vez: `TBD (owner: TBD)`.
  Hoy el repositorio no lo menciona.
