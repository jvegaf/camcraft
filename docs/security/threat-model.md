---
title: Modelo de amenaza (STRIDE)
owner: TBD
sources:
  - src-tauri/src/*.rs
  - src-tauri/crates/cam-store/src/*.rs
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/crates/cam-import/src/*.rs
  - src-tauri/crates/cam-gerber/src/lib.rs
  - src-tauri/crates/cam-excellon/src/lib.rs
  - src-tauri/crates/cam-post/src/*.rs
  - src-tauri/capabilities/*.json
  - Cargo.lock
  - src-tauri/tauri.conf.json
  - src-tauri/Cargo.toml
  - src/routes/**/*.svelte
  - src/lib/components/organisms/ToolLibraryPanel.svelte
  - src/lib/components/organisms/ToolLibraryWindow.svelte
  - package.json
verified: f873622
status: current
---

# Modelo de amenaza

Una aplicación de escritorio sin red, sin cuentas y sin servidor tiene una superficie pequeña, pero
no vacía: el código ejecuta dentro de un webview, escribe en rutas que le llegan como cadena y
parsea ficheros que el usuario recibe de terceros. Este documento recorre esas fronteras reales, lo
que hay hoy para cada amenaza y lo que falta.

Las clases de dato que atraviesan cada frontera están en
[data-classification.md](data-classification.md); este documento no las repite.

## Fronteras de confianza

```mermaid
flowchart LR
  user[Persona] -->|elige ruta| dialog[Diálogo nativo<br/>tauri-plugin-dialog]
  dialog -->|devuelve una ruta como texto| webview[Webview Svelte]
  webview -->|invoke con path o id| ipc[Comandos IPC<br/>lib.rs]
  ipc -->|std::fs| fs[Sistema de archivos]
  ipc -->|ZIP + JSON| cmc[Parser .cmc]
  ipc -->|carpeta| folder[Parser de carpeta<br/>Gerber / Excellon / DXF / SVG]
  ipc -->|texto| post[Parser .pp]
  ipc -->|JSON de biblioteca| toolfile[Lector de biblioteca .json]
  ipc -->|JSON de biblioteca| toolout[Fichero de biblioteca exportado]
  ipc -->|SQLite| sqlite[(tools.sqlite)]
  ipc -->|JSON| state[recents.json / settings.json]
  webview -->|open-url / reveal| opener[tauri-plugin-opener]
  acl[capabilities/default.json<br/>ACL de Tauri] -.limita.-> ipc
  acl -.limita.-> opener
  acl -.limita.-> dialog
  file[Fichero ajeno<br/>.cmc / .pp / .json de biblioteca / Gerber] --> webview
  file --> cmc
  file --> folder
  file --> post
  file --> toolfile
```

Las fronteras, y la línea que las prueba:

| # | Frontera | Qué la cruza | Prueba en código |
|---|---|---|---|
| B1 | Diálogo nativo → ruta | una ruta absoluta elegida por la persona | `src/routes/workbench/+page.svelte:74`, `:98`, `:161`; `src/lib/components/organisms/ToolLibraryPanel.svelte:142`, `:149`, `:156`; plugin en `src-tauri/src/lib.rs:2253` |
| B2 | Webview → Rust (IPC) | el nombre de un comando y sus argumentos, entre ellos rutas e ids | `src-tauri/src/lib.rs:1083`–`:1104` (comandos con `path`/`id`), `:2182`, `:2190`, `:2215`; registro en `:2264`–`:2304` |
| B3 | Comando → sistema de archivos | rutas que llegan como `String` y se convierten en `Path` | `src-tauri/src/lib.rs:938`, `:976`, `:1018`, `:2174`; `cam-store/src/document.rs:29`, `:176`; `src-tauri/src/program.rs:143`, `:181` |
| B4 | Webview → `tauri-plugin-opener` | una URL o una ruta para revelar en el explorador | plugin en `src-tauri/src/lib.rs:2252`; permiso `opener:default` en `src-tauri/capabilities/default.json`; dependencia JS en `package.json` |
| B5 | Ventana → ACL de Tauri | el conjunto de permisos que la ventana `main` puede usar | `src-tauri/capabilities/default.json`; `Cargo.lock` (versión fijada de cada plugin, cuyo `permissions/default.toml` define el conjunto); `src-tauri/tauri.conf.json:21` |
| B6 | Entrada no confiable → parsers | `.cmc` (ZIP + JSON), Gerber, Excellon, DXF, SVG, `.pp`, JSON de herramientas | `cam-store/src/document.rs:29`; `cam-gerber/src/lib.rs:2354`; `cam-excellon/src/lib.rs:146`; `cam-import/src/folder.rs:112`; `cam-post/src/parser.rs:13`; `cam-store/src/tool_file.rs:136` |
| B7 | Comando → directorio de datos de la app | `recents.json`, `settings.json`, `tools.sqlite` | `src-tauri/src/lib.rs:2234`, `:49`, `:113`, `:1300`, `:1353` |

## B1 · Diálogo nativo → ruta

La persona elige un fichero o una carpeta en el diálogo del sistema y el plugin devuelve una **ruta
como texto**; los `filters` (por ejemplo `extensions: ['cmc']`,
`src/routes/workbench/+page.svelte:76`) son una sugerencia de la interfaz del diálogo, no una
garantía.

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | se presenta un fichero con extensión `.cmc` que no es un documento | el formato se comprueba al cargar: el ZIP tiene que abrirse, llevar `document.json` y pasar `Document::validate` (`cam-store/src/document.rs:29`–`83`) | ninguna sobre el nombre o la extensión: el contenido es lo que se valida, y eso es correcto pero no identifica al autor |
| **T** Tampering | el fichero cambió entre que se eligió y se abrió | no aplica: se lee una vez y lo leído se valida antes de entrar en el documento | no hay verificación de integridad contra el `hash` de `Provenance` (`cam-model/src/lib.rs:259`), que hoy solo se guarda |
| **R** Repudiation | quién guardó qué y cuándo | `recents.json` apunta la ruta y un `lastOpened` que se escribe **siempre vacío** (`lib.rs:80`–`96`) | no hay traza utilizable de aperturas ni de guardados |
| **I** Information disclosure | el diálogo muestra contenido ajeno al elegir carpeta | el diálogo lo dibuja el sistema operativo; la app no lo filtra | nada que la app pueda hacer aquí |
| **D** Denial of service | una carpeta enorme o un fichero enorme | ninguno en la elección | se lee entero (ver B6) |
| **E** Elevation of privilege | la ruta elegida es un ejecutable | la app solo lee el fichero como texto o lo parsea; nunca lo ejecuta | no aplica por diseño |

La elección de un fichero de biblioteca de herramientas pasa por el mismo diálogo del plugin, con
filtro `json` (`src/lib/components/organisms/ToolLibraryPanel.svelte:142`, `:149`), y el contenido se
valida con `from_json` en el host antes de tocar `tools.sqlite` (ver B6). La confirmación previa a un
reemplazo es un `ask` del plugin (`ToolLibraryPanel.svelte:156`), una frontera de B1, y el comando
exige además la huella del contenido revisado cuando el reemplazo destruiría herramientas (ver B5):
eso cierra la omisión accidental, no acredita que una persona haya confirmado.

## B2 · Webview → Rust (IPC)

La frontera está en `invoke_handler` (`src-tauri/src/lib.rs:2264`–`:2304`): esos son los comandos que
la página puede llamar, y ninguna otra cosa existe. La tabla no selecciona por tener argumento sino por
lo que el argumento alcanza: entra la fila cuyo argumento **nombra algo que está fuera del documento
abierto** —una ruta del sistema de archivos, un fichero `.pp`, un id de la biblioteca de herramientas,
que vive en `tools.sqlite` y sobrevive al documento— y la del comando que, sin argumento, **publica la
geometría del documento** en primitivas 2D, la única respuesta que devuelve la geometría como
números: `board_geometry`, cuyo argumento de confianza es el vacío. Un id de entidad, de capa o de
toolpath direcciona algo que ya está dentro de ese documento, así que `toolpath_*` y `geometry_*`
reciben ids y valores que solo cambian el documento abierto: su peor caso es un documento inválido, que
el modelo rechaza al cargar y antes de guardar (`cam-store/src/document.rs:78`, `:90`–`:96`), y eso es
integridad del documento, no esta frontera. `layer_set_visible` sí entra, y no porque su id sea de otra
clase —un id es un id, y `layer_id` nombra una capa de ese mismo documento—, sino porque lo único que
envía son dos valores que el host publicó, el id de la capa y su bandera `visible`, sin contenido que la
página fabrique; `geometry_*` y `toolpath_*` sí lo llevan —desplazamientos, tolerancias, el número desde
el que se acuñan ids nuevos (`src-tauri/src/lib.rs:511`), una `Operation` entera—. Los demás comandos sin
argumento (`document_status`, `cam_context`, `cam_operations`, `cam_output`, `list_recents`,
`get_settings`, `tool_library_tree`, `tool_kinds`, `new_document`) publican identidad, conteos y listas
del estado del host, no la geometría, y la tabla no los desarrolla; `update_settings` recibe un valor,
pero lo que escribe es `settings.json`, que es de B7.

| Comando | Argumento de confianza | Qué hace con él |
|---|---|---|
| `open_document` (`lib.rs:1083`) | `path: String` | lo pasa a `cam_store::document::load_document` (`lib.rs:942`–`943`) |
| `open_board_sources` (`lib.rs:1091`) | `path: String` (carpeta) | `cam_import::import_folder` (`lib.rs:981`) |
| `save_document` (`lib.rs:1099`) | `path: Option<String>` | `cam_store::document::save_document`; si falta, usa la ruta del documento abierto (`lib.rs:1018`–`1036`) |
| `cam_program` (`lib.rs:1277`) | `post_path: Option<String>` | `fs::read_to_string` del post (`src-tauri/src/program.rs:143`) |
| `cam_program_write` (`lib.rs:1286`) | `post_path` y `out_path: String` | emite y escribe en `out_path` (`program.rs:96`–`114`) |
| `board_geometry` (`lib.rs:286`) | ninguno: lee el documento del host | publica la geometría 2D del documento (`board_geometry.rs:97`) |
| `layer_set_visible` (`lib.rs:1259`) | `layer_id`, `visible` | cambia un booleano del documento como paso de historial (`lib.rs:719`) |
| `tool_detail` (`lib.rs:1617`) | `id: String` | busca la herramienta en la biblioteca; no toca el sistema de archivos |
| `tool_library_save` / `_create` / `_duplicate` (`lib.rs:1963`, `:1971`, `:1979`) | `id` y los campos de la herramienta | escriben en `tools.sqlite`, cuya ruta **no** viene del frontend (`lib.rs:1353`) |
| `tool_library_import` (`lib.rs:2182`) | `path: String` y `mode` (`add` o `replace`) | **lee** ese fichero y escribe la biblioteca; el modo `replace` borra las herramientas actuales (`lib.rs:2132`) |
| `tool_library_import_peek` (`lib.rs:2215`) | `path: String` | lee y valida el fichero y responde recuento y huella, sin escribir nada (`lib.rs:2200`) |
| `tool_library_export` (`lib.rs:2190`) | `path: String` | serializa la biblioteca y **escribe** ese fichero con `fs::write` (`lib.rs:2174`) |

El camino por el que la aplicación llega a estos comandos existe ya para once de las doce filas de
la tabla: `open_document` se invoca desde `Open` y desde un reciente
(`src/routes/workbench/+page.svelte:80`, `:120`), `open_board_sources` (`:100`), `save_document`
(`:143`, `:166`) y `cam_program_write` (`:211`), que es el que dispara `Export G-code` (129 T6,
`handleExportGcode`, pasado a la cinta en `RibbonToolbar.svelte:239`); `board_geometry` lo pide el
lienzo (`src/lib/components/organisms/BoardCanvas.svelte:273`), `layer_set_visible` el estado del
workbench (`src/lib/components/workbench/workbench.svelte.ts:560`), y las cinco filas de la
biblioteca de herramientas pasan por `src/lib/components/organisms/ToolLibraryPanel.svelte`
(`tool_detail` `:119`, `tool_library_save` `:120`, `tool_library_create` `:121`,
`tool_library_duplicate` `:123`, `tool_library_import` `:126`, `tool_library_export` `:136`,
`tool_library_import_peek` `:138`). La fila que ninguna página recorre todavía es `cam_program`, la
emisión en memoria: la interfaz solo escribe el programa, con el par de diálogos del host que
alimenta `cam_program_write` —`post_path` filtrado a `.pp` y `out_path` a `.gcode`/`.nc`—, y no
invoca nada si cualquiera de los dos se cancela. Que la ruta *venga* de un diálogo no lo puede
comprobar el comando —el argumento sigue siendo una cadena—, así que el hueco 1 del resumen no
cambia porque la interfaz pase por once de las doce filas.

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | la página llama a un comando que no debería | solo existen los comandos registrados en `invoke_handler` (`lib.rs:2264`); no hay comodín ni comando genérico de sistema de archivos | la identidad de quien llama no se comprueba: cualquier contenido que corra en la ventana `main` es, a efectos de IPC, la aplicación |
| **T** Tampering | se guarda un documento inválido o se pisa un fichero ajeno | `save_document` valida antes de escribir y escribe a un temporal hermano + `rename` (`cam-store/src/document.rs:156`, `:176`) | el destino puede ser cualquier ruta, incluida la de un fichero que la app no creó: no hay comprobación de que el destino sea un `.cmc` ni de que la ruta venga de un diálogo. La exportación de la biblioteca es peor: `fs::write` directo, sin temporal (`lib.rs:2174`) |
| **R** Repudiation | dos escrituras del mismo documento | no hay versión ni bloqueo entre procesos para el `.cmc` | ninguna traza de quién guardó qué. La biblioteca sí tiene un lock de proceso (`TOOL_LIBRARY_WRITE`, `lib.rs:1313`), pero no deja traza |
| **I** Information disclosure | `open_document` sobre una ruta arbitraria | el contenido tiene que ser un ZIP con `document.json` válido; el mensaje de error nombra la ruta y el motivo (`StoreError`, `cam-store/src/lib.rs:22`–`75`) | la app acepta **cualquier** ruta que la página nombre, no solo las que devolvió un diálogo: lectura de ficheros ajenos con forma de `.cmc`, de `.json` de biblioteca (`tool_library_import`, `tool_library_import_peek`) y el error confirma si la ruta existe |
| **D** Denial of service | `open_board_sources` sobre una carpeta enorme, o un `.cmc` comprimido que expande mucho | ningún límite de tamaño, número de entradas ni tiempo (ver B6) | sin límites |
| **E** Elevation of privilege | la página usa el IPC para salir de su caja | el diálogo es la única fuente de rutas *prevista*; no hay ninguna otra capacidad peligrosa expuesta | ver B5: sin CSP y con `core:default`, un fallo de inyección en el webview equivale a control del IPC |

## B3 · Comando → sistema de archivos

`open_document_impl` (`lib.rs:938`) entrega la cadena a `load_document`, que hace
`std::fs::read(path)` (`cam-store/src/document.rs:29`–`33`), y solo después construye
`PathBuf::from(path)` para recordarla (`lib.rs:949`).
`save_document_impl` (`lib.rs:1018`) hace lo mismo con `save_document`, y `write_atomically` **crea
los directorios padre que falten** (`document.rs:176`–`186`) antes de escribir el temporal y
renombrarlo. `program_write_impl` (`program.rs:96`) escribe con `write_whole` (`program.rs:181`),
que crea un temporal exclusivo junto al destino y renombra. `tool_export_impl` (`lib.rs:2166`) **no**
hace nada de eso: `fs::write` sobre la ruta recibida, sin temporal, sin crear el directorio padre y
truncando lo que hubiera (`lib.rs:2174`).

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | un path con `..` o un enlace simbólico que apunta a otro sitio | ninguna resolución de ruta canónica, ningún rechazo de `..` | el path se usa tal cual. *Es la decisión de diseño actual*, no un olvido: la ruta la elige la persona en el diálogo. Pero el código no puede distinguir una ruta del diálogo de una escrita por la página |
| **T** Tampering | escritura parcial que deja un `.cmc` truncado | temporal hermano + `rename`, y borrado del temporal si el `rename` falla (`document.rs:176`–`203`); lo mismo para el G-code (`program.rs:181`–`194`) | el temporal es `.nombre.tmp` en el mismo directorio (`document.rs:206`–`212`): predecible, y en un directorio compartido otro usuario podría crearlo antes. La exportación de la biblioteca no es atómica en absoluto (`lib.rs:2174`) |
| **R** Repudiation | — | — | no hay ninguno; la app no audita |
| **I** Information disclosure | `cam_program` sobre un `.pp` ajeno; `open_board_sources` sobre una carpeta que no es de tableros | el post tiene que parsear como dialecto (`cam-post/src/parser.rs:13`) y el error nombra la ruta (`program.rs:144`); de la carpeta solo se leen ficheros que se reconocen por nombre o contenido (`cam-import/src/folder.rs:141`–`151`) | `import_folder` **lee el contenido de todos los ficheros de la carpeta** antes de decidir si los reconoce (`folder.rs:133`), y `path.is_file()` sigue enlaces simbólicos (`folder.rs:125`) |
| **D** Denial of service | un fichero de varios GB | ninguno | sin límite de tamaño ni de tiempo en ninguna lectura |
| **E** Elevation of privilege | escribir en `~/.ssh/authorized_keys`, en el `.bashrc` del usuario o encima de `tools.sqlite` | ninguna restricción de destino | **sin mitigación**: `save_document`, `cam_program_write` y `tool_library_export` escriben donde la cadena diga. La única barrera es que la página sea de confianza (ver B5) |

## B4 · `tauri-plugin-opener`

El plugin se registra (`src-tauri/src/lib.rs:2252`), la ventana `main` recibe `opener:default`
(`src-tauri/capabilities/default.json`) y `@tauri-apps/plugin-opener` está en `package.json`. Lo que
ese permiso concede lo fija la dependencia fijada, `tauri-plugin-opener` 2.7.3 (`Cargo.lock`), en su
`permissions/default.toml`: `allow-open-url`, `allow-reveal-item-in-dir` y `allow-default-urls`; los
esquemas de URL por defecto están en su `permissions/allow-default-urls.toml` (`mailto:*`, `tel:*`,
`https://*`, `http://*`). **No** concede `allow-open-path`: ese permiso existe en el crate
(`permissions/autogenerated/commands/open_path.toml`) pero no está en `opener:default` ni en la
capability, así que la página no puede lanzar un ejecutable o abrir un fichero arbitrario con la
aplicación asociada. El conjunto ya resuelto que Tauri aplica se puede leer localmente en
`src-tauri/gen/schemas/acl-manifests.json`, que es un artefacto de `tauri-build` e ignorado por git
(`src-tauri/.gitignore:7`): no forma parte del repositorio y no es una fuente para un clon limpio.

Y, sin embargo, hoy no se usa: la búsqueda de `opener`, `revealItemInDir` y `openUrl` sobre `src/`
solo encuentra la dependencia declarada en `package.json`; ningún `.svelte` ni `.ts` lo importa.

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | abrir una URL que suplanta un sitio conocido en el navegador del sistema | no hay filtro de dominio: `allow-open-url` acepta cualquier `http(s)` | sin usar hoy; si se usa, la lista de URLs permitidas es una decisión de producto que no existe |
| **T** Tampering | — | el plugin no escribe | — |
| **R** Repudiation | — | — | — |
| **I** Information disclosure | `reveal-item-in-dir` con una ruta arbitraria: existe o no existe, y el explorador la abre | el permiso no restringe rutas | oráculo de existencia de rutas y apertura del explorador sobre un directorio cualquiera |
| **D** Denial of service | — | — | — |
| **E** Elevation of privilege | abrir un fichero con su aplicación asociada | `allow-open-path` no está concedido | superficie innecesaria: el permiso se concede a un plugin que la aplicación no usa |

## B5 · Capabilities y ACL

La única capability es `default`, atada a la ventana `main`
(`src-tauri/capabilities/default.json`), con `core:default`, `opener:default`, `log:default` y
`dialog:default`. `dialog:default` concede exactamente `allow-message`, `allow-save` y `allow-open`
(`permissions/default.toml` de la dependencia fijada, `tauri-plugin-dialog` 2.8.4, `Cargo.lock`), y
nada más: no hay permiso de lectura de ficheros en ese conjunto. El diálogo de confirmación que usa
el reemplazo de la biblioteca es el `ask` del plugin
(`src/lib/components/organisms/ToolLibraryPanel.svelte:156`); en 2.8.4 `ask` es el comando `message`
y `allow-ask` es un alias **deprecado** de `allow-message` (`permissions/ask.toml` del crate), así
que `dialog:default` lo cubre. El conjunto ya resuelto que Tauri aplica se puede leer localmente en
`src-tauri/gen/schemas/acl-manifests.json`, artefacto de `tauri-build` ignorado por git
(`src-tauri/.gitignore:7`); no está en el repositorio y no sirve como fuente en un clon limpio.
`core:default` es el conjunto base de Tauri (eventos, ventanas, rutas, webview).

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | una segunda ventana o un webview con otro origen llama al IPC | la capability nombra solo `windows: ["main"]` | no hay otras ventanas de Tauri, y el webview no navega a orígenes remotos: `devUrl`/`frontendDist` son locales (`tauri.conf.json`). La ruta `/tool-library` **no** abre una ventana del sistema: monta el workbench, abre el panel por estado y vuelve a `/` (`src/routes/tool-library/+page.svelte:6`–`9`), y `ToolLibraryWindow` es una capa `position: fixed` dentro de esa misma página, montada una sola vez en el layout raíz (`src/routes/+layout.svelte:24`) |
| **T** Tampering | contenido inyectado en la página manipula el DOM | no hay `{@html}` en `src/`, ni `innerHTML`, ni `DOMParser` (búsqueda sin coincidencias): la interfaz no inyecta HTML ajeno | no hay CSP: `"csp": null` (`tauri.conf.json:21`). Tauri no inyecta política, así que un fallo de inyección no tiene segunda barrera |
| **R** Repudiation | — | — | — |
| **I** Information disclosure | la página lee lo que no debería a través de `core:default` | `core:default` no incluye lectura de ficheros | el riesgo real no es `core:default`, es que el IPC de la app sí lee y escribe |
| **D** Denial of service | — | — | — |
| **E** Elevation of privilege | la página obtiene capacidades que la interfaz no necesita | permisos al mínimo por plugin, una sola ventana | `opener:default` se concede sin uso (B4) y `core:default` es amplio por definición. Con `csp: null`, un XSS en la página es control del IPC |

La conclusión que importa sigue en pie y no depende del manifiesto generado: el diálogo de
confirmación de un reemplazo lo pone la interfaz (`ask` en
`src/lib/components/organisms/ToolLibraryPanel.svelte:156`), y el host comprueba una cosa más. La
huella del fichero (`expected_fingerprint`, `src-tauri/src/lib.rs:2005`) es obligatoria cuando el
reemplazo destruiría herramientas: si la biblioteca ya tiene al menos una y el request de
`tool_library_import` con `mode: "replace"` no la lleva, el comando rechaza con
`tool_import_fingerprint_required` sin tocar ninguna herramienta, con el conteo leído bajo el mismo
lock de escritura que hace el reemplazo (`src-tauri/src/lib.rs:2117`–`2130`); el rechazo no evita
que una biblioteca con un esquema anterior se migre en esa misma apertura. Lo que esa comprobación
cierra es la **omisión accidental**: un llamante que se saltea el `peek` ya no vacía por olvido la
biblioteca que nadie revisó. No acredita que una persona haya confirmado: cualquier llamante del
IPC que pueda nombrar el fichero llama a `tool_library_import_peek`, se queda con la huella que
responde y reemplaza sin pasar por el `ask` de la interfaz. Ese camino no lo abre esta comprobación,
que solo mira si la huella está presente, y un comando sin estado de sesión no puede distinguir esa
llamada de la de la interfaz: el riesgo sigue ahí, como antes de esta comprobación. Lo único que
sigue sin exigir la huella es un reemplazo sobre una biblioteca vacía o inexistente, donde no hay
nada que perder. La huella sigue siendo detección de cambios y no criptografía: ata el import a los
bytes revisados, no al autor (B6).

## B6 · Parsers de entrada no confiable

Es la frontera más expuesta, porque un `.cmc`, un `.pp`, un JSON de biblioteca o una carpeta Gerber
pueden llegar por correo desde un tercero. Los puntos de entrada son:

| Formato | Punto de entrada | Lo que ya se comprueba | Lo que falta |
|---|---|---|---|
| `.cmc` (ZIP + JSON) | `DocumentFile::load` (`cam-store/src/document.rs:29`) | el ZIP abre, existe la entrada `document.json` (`:13`), el JSON deserializa, la etiqueta de esquema es `camcraft/document@1` y `Document::validate` acepta el registro (`cam-model/src/lib.rs:1343`) antes de que el documento entre en la app (`document.rs:78`) | ninguna cota de tamaño: el fichero se lee entero en memoria (`document.rs:32`) y **cada** entrada se descomprime entera con `read_to_end` (`document.rs:57`), sin límite de número ni de tamaño descomprimido. Un ZIP pequeño puede expandir hasta agotar la memoria |
| entradas no interpretadas del `.cmc` | `extras` (`document.rs:24`) | se guardan byte a byte y nunca se interpretan ni se ejecutan | se cargan íntegras en memoria y se reescriben al guardar (`document.rs:136`) |
| Gerber | `cam_gerber::parse` (`cam-gerber/src/lib.rs:2354`) | errores con línea y columna; macros y regiones acotadas por el propio parser | sin cota de tamaño de entrada ni de número de objetos |
| Excellon | `cam_excellon::parse` (`cam-excellon/src/lib.rs:146`) | errores posicionados | sin cota de tamaño |
| Carpetas (Gerber/Excellon/DXF/SVG) | `import_folder` (`cam-import/src/folder.rs:112`) → `detect_role` (`cam-import/src/folder.rs:243`) | solo se parsea lo que se reconoce; un fichero ilegible se reporta como aviso, no aborta la importación (`folder.rs:133`–`140`) | todos los ficheros se leen enteros antes de clasificarlos; sin cota de número de ficheros, tamaño total ni tiempo |
| DXF | `cam_import::dxf::import` (`cam-import/src/dxf.rs:45`) | `MAX_FLATTEN_DEPTH = 12` acota la recursión de aplanado (`dxf.rs:36`) | sin cota de tamaño ni de número de entidades |
| SVG | `cam_import::svg::import` (`cam-import/src/svg.rs:80`) | `MAX_SUBDIVISION_DEPTH = 32` (`svg.rs:77`) y un presupuesto de teselación que se agota (`svg.rs:1851`) | sin cota de tamaño de entrada |
| `.pp` post-procesador | `parse_post` (`cam-post/src/parser.rs:13`) | bloques y variables desconocidos se rechazan con línea y columna; se parsea **antes** de generar movimiento (`program.rs:121`–`146`) | sin cota de tamaño. El texto es una plantilla: se emite, no se ejecuta |
| JSON de biblioteca de herramientas | `from_json` (`cam-store/src/tool_file.rs:136`) | `format` y `version` se comprueban por nombre (`tool_file.rs:26`, `:29`); un `kind` desconocido es un rechazo, nunca un valor por defecto; **cada** herramienta valida con la misma regla que el almacén antes de instalar ninguna (`tool_file.rs:136`–`160`) | sin cota de tamaño ni de número de herramientas: `fs::read_to_string` del fichero entero (`src-tauri/src/lib.rs:2097`). La escritura de la biblioteca va en una sola transacción (`tool_edit.rs:310`), pero ella sí sustituye el contenido anterior |
| `tools.sqlite` | `ToolLibrary::open` / `open_read_only` (`cam-store/src/tools.rs:458`, `:500`; llamados desde `src-tauri/src/lib.rs:1669`, `:1382`) | las lecturas abren en solo lectura y no crean ni migran nada; un fichero que no es una biblioteca o una versión futura se rechaza con el motivo; una biblioteca en modo WAL se rechaza | la app es el único escritor previsto: no hay bloqueo entre procesos ni columna de versión en `cam-store` (comentario en `lib.rs:1302`–`1312`) |

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | un `.cmc` que dice ser de otra versión o un JSON de herramientas con otro `format` | etiqueta de esquema obligatoria en el documento (`cam-model/src/lib.rs:27`) y `format`/`version` obligatorios en el fichero de herramientas (`tool_file.rs:26`, `:29`) | nada ata un fichero a su autor; no hay firma. La huella que acompaña a una importación confirmada es un FNV-1a de 64 bits para detectar cambios, no criptografía (`tool_file_fingerprint`, `src-tauri/src/lib.rs:2041`) |
| **T** Tampering | un `.cmc` manipulado con ids duplicados, dimensiones no finitas o entidades solapadas; un JSON de biblioteca manipulado | `Document::validate` rechaza esquema distinto, dimensiones no positivas o no finitas, ids duplicados por capa y por entidad (`cam-model/src/lib.rs:1343`–`1435`) y se ejecuta al cargar **y** antes de guardar (`document.rs:78`, `:90`–`96`, `:159`); la importación de biblioteca valida el fichero entero antes de escribir (`src-tauri/src/lib.rs:2113`) | `Provenance::hash` existe (`cam-model/src/lib.rs:271`) pero no se verifica contra el contenido: es un dato informativo, no una comprobación. Un fichero de biblioteca puede llevar cualquier herramienta válida, incluidas herramientas que sobrescriban el número de otra (`replace_tools`, `tool_edit.rs:310`) |
| **R** Repudiation | — | — | la importación informa de lo que reconoció y de lo que no (`BoardSourcesDto`, `lib.rs:171`–`177`) y de cuántas herramientas entraron o se omitieron, pero no se persiste |
| **I** Information disclosure | un SVG o un Gerber que consigue que la app lea otro fichero | los parsers reciben el texto ya leído; no hay rutas dentro de ningún formato que la app siga | un DXF/SVG con referencias externas no se resuelve: no se sigue ninguna ruta declarada dentro del fichero |
| **D** Denial of service | ZIP que expande, carpeta con miles de ficheros, SVG con subdivisiones, JSON de biblioteca de cientos de MB | profundidades acotadas en DXF y SVG (`dxf.rs:36`, `svg.rs:77`) y presupuesto de teselación (`svg.rs:1851`) | **el hueco mayor**: ninguna cota de bytes, de número de entradas, de ficheros por carpeta ni de tiempo total. Un `.cmc` es el caso más directo (`document.rs:57`) y el JSON de biblioteca el más nuevo (`lib.rs:2097`) |
| **E** Elevation of privilege | contenido de un fichero que se interpreta como código | ningún parser evalúa: el post es una plantilla de texto, el G-code se escribe, el SVG se convierte en geometría, el JSON de biblioteca se convierte en filas de SQLite | no aplica por diseño; conviene mantenerlo así |

## Resumen de huecos

Lo que hoy no tiene mitigación, dicho sin rodeos:

1. **La ruta que llega por IPC no se valida.** `open_document`, `save_document`,
   `open_board_sources`, `cam_program`, `cam_program_write`, `tool_library_import`,
   `tool_library_import_peek` y `tool_library_export` usan la cadena tal cual; no hay
   canonicalización, ni allowlist de extensiones, ni comprobación de que la ruta venga de un
   diálogo (B2, B3).
2. **No hay límites de tamaño ni de tiempo en ninguna lectura ni en ningún parser** (B3, B6).
3. **No hay CSP** (`tauri.conf.json:21`): el webview no tiene segunda barrera contra inyección, y
   con `core:default` y los comandos de la app, un XSS sería control del IPC (B5).
4. **`opener:default` se concede a un plugin que la aplicación no usa** (B4).
5. **Un reemplazo de la biblioteca destruye la anterior y ninguna comprobación acredita que una
   persona lo confirmó.** La interfaz pregunta con un `ask`, y el host exige la huella cuando la
   biblioteca tiene herramientas (`tool_import_fingerprint_required`, `lib.rs:2117`–`2130`), lo que
   cierra la omisión accidental pero no la confirmación humana: quien pueda nombrar el fichero pide
   el `peek` y obtiene la misma huella sin pasar por el `ask`. Además la huella es un FNV-1a de 64
   bits, detección de cambios y no criptografía: ata el import a los bytes revisados, no al autor
   del fichero (B2, B6).
6. **La exportación de la biblioteca no es atómica**: `fs::write` directo sobre la ruta elegida
   (`lib.rs:2174`) (B3).
7. **`recents.json` guarda rutas absolutas y `lastOpened` siempre vacío**; no hay traza de
   auditoría de aperturas ni guardados (B1, B2).
8. **El temporal de guardado tiene nombre predecible** (`.nombre.tmp`, `document.rs:206`) en el
   directorio del destino (B3).
9. **No hay fuzzing ni campaña de pruebas de robustez** en el repositorio para los parsers de B6:
   lo que hay son tests de ejemplo por formato.

## Open questions

- **¿El contenido del webview es de confianza?** Hoy el modelo implícito es que sí: no hay CSP, ni
  validación de rutas en Rust, ni capacidades por comando. Si la respuesta es «no», hay trabajo que
  hacer en B2, B3 y B5. `TBD (owner: …)`.
- **¿Se restringe el destino de escritura a `.cmc` y a rutas que devolvió un diálogo?** El
  repositorio no lo hace ni lo prohíbe. `TBD (owner: …)`.
- **¿Se retira `opener:default`, o se usa el plugin para algo previsto?** Hoy el permiso se concede
  sin consumidor. `TBD (owner: …)`.
- **¿Qué cotas se fijan para los parsers** (bytes de entrada, entradas de ZIP, ficheros por carpeta,
  tiempo)? No hay ninguna y el repositorio no expresa una cifra. `TBD (owner: …)`.
- **¿Se añade una CSP?** `csp: null` es una ausencia, no una decisión escrita. `TBD (owner: …)`.
- **¿Cuál es el modelo de atacante?** El repositorio solo implica uno: alguien que entrega a la
  persona un fichero que la aplicación va a abrir. No hay escenario de red, ni multiinquilino, ni
  elevación de privilegios del sistema operativo. Confirmarlo o corregirlo es del owner.
  `TBD (owner: …)`.
- **¿Quién confirma un reemplazo de la biblioteca?** Hoy lo decide la interfaz con un `ask` y el
  host solo exige la huella de lo revisado; no hay una política de quién puede confirmar ni un
  registro de la confirmación. Si debe haberla es del owner. `TBD (owner: …)`.
