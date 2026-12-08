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
  - src-tauri/gen/schemas/*.json
  - src-tauri/tauri.conf.json
  - src-tauri/Cargo.toml
  - src/routes/**/*.svelte
  - package.json
verified: 4b193bf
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
  ipc -->|JSON| toolfile[Parser de biblioteca de herramientas]
  ipc -->|SQLite| sqlite[(tools.sqlite)]
  ipc -->|JSON| state[recents.json / settings.json]
  webview -->|open-url / reveal| opener[tauri-plugin-opener]
  acl[capabilities/default.json<br/>ACL de Tauri] -.limita.-> ipc
  acl -.limita.-> opener
  acl -.limita.-> dialog
  file[Fichero ajeno<br/>.cmc / .pp / Gerber] --> webview
  file --> cmc
  file --> folder
  file --> post
  file --> toolfile
```

Las fronteras, y la línea que las prueba:

| # | Frontera | Qué la cruza | Prueba en código |
|---|---|---|---|
| B1 | Diálogo nativo → ruta | una ruta absoluta elegida por la persona | `src/routes/+page.svelte:73`, `:88`; `src/routes/workbench/+page.svelte:66`, `:86`, `:117`; plugin en `src-tauri/src/lib.rs:1840` |
| B2 | Webview → Rust (IPC) | el nombre de un comando y sus argumentos, entre ellos rutas e ids | `src-tauri/src/lib.rs:965`–`1005` (comandos con `path`/`id`), `:1265`, registro en `:1853`–`1882` |
| B3 | Comando → sistema de archivos | rutas que llegan como `String` y se convierten en `Path` | `src-tauri/src/lib.rs:820`, `:858`, `:900`; `cam-store/src/document.rs:42`, `:176`; `src-tauri/src/program.rs:143`, `:181` |
| B4 | Webview → `tauri-plugin-opener` | una URL o una ruta para revelar en el explorador | plugin en `src-tauri/src/lib.rs:1839`; permiso `opener:default` en `src-tauri/capabilities/default.json`; dependencia JS en `package.json` |
| B5 | Ventana → ACL de Tauri | el conjunto de permisos que la ventana `main` puede usar | `src-tauri/capabilities/default.json`; `src-tauri/gen/schemas/capabilities.json`; `src-tauri/tauri.conf.json:21` |
| B6 | Entrada no confiable → parsers | `.cmc` (ZIP + JSON), Gerber, Excellon, DXF, SVG, `.pp`, JSON de herramientas | `cam-store/src/document.rs:42`; `cam-gerber/src/lib.rs:2354`; `cam-excellon/src/lib.rs:146`; `cam-import/src/folder.rs:112`; `cam-post/src/parser.rs:13`; `cam-store/src/tool_file.rs:136` |
| B7 | Comando → directorio de datos de la app | `recents.json`, `settings.json`, `tools.sqlite` | `src-tauri/src/lib.rs:1821`, `:47`, `:111`, `:1279`, `:1332` |

## B1 · Diálogo nativo → ruta

La persona elige un fichero o una carpeta en el diálogo del sistema y el plugin devuelve una **ruta
como texto**; los `filters` (por ejemplo `extensions: ['cmc']`, `src/routes/+page.svelte:74`) son una
sugerencia de la interfaz del diálogo, no una garantía.

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | se presenta un fichero con extensión `.cmc` que no es un documento | el formato se comprueba al cargar: el ZIP tiene que abrirse, llevar `document.json` y pasar `Document::validate` (`cam-store/src/document.rs:42`–`96`) | ninguna sobre el nombre o la extensión: el contenido es lo que se valida, y eso es correcto pero no identifica al autor |
| **T** Tampering | el fichero cambió entre que se eligió y se abrió | no aplica: se lee una vez y lo leído se valida antes de entrar en el documento | no hay verificación de integridad contra el `hash` de `Provenance` (`cam-model/src/lib.rs:259`), que hoy solo se guarda |
| **R** Repudiation | quién guardó qué y cuándo | `recents.json` apunta la ruta y un `lastOpened` que se escribe **siempre vacío** (`lib.rs:79`–`92`) | no hay traza utilizable de aperturas ni de guardados |
| **I** Information disclosure | el diálogo muestra contenido ajeno al elegir carpeta | el diálogo lo dibuja el sistema operativo; la app no lo filtra | nada que la app pueda hacer aquí |
| **D** Denial of service | una carpeta enorme o un fichero enorme | ninguno en la elección | se lee entero (ver B6) |
| **E** Elevation of privilege | la ruta elegida es un ejecutable | la app solo lee el fichero como texto o lo parsea; nunca lo ejecuta | no aplica por diseño |

## B2 · Webview → Rust (IPC)

La frontera está en `invoke_handler` (`src-tauri/src/lib.rs:1853`–`1882`): esos son los comandos que
la página puede llamar, y ninguna otra cosa existe. Los que aceptan una ruta o un id del frontend:

| Comando | Argumento de confianza | Qué hace con él |
|---|---|---|
| `open_document` (`lib.rs:965`) | `path: String` | lo pasa a `cam_store::document::load_document` (`lib.rs:820`–`823`) |
| `open_board_sources` (`lib.rs:973`) | `path: String` (carpeta) | `cam_import::import_folder` (`lib.rs:858`–`862`) |
| `save_document` (`lib.rs:981`) | `path: Option<String>` | `cam_store::document::save_document`; si falta, usa la ruta del documento abierto (`lib.rs:900`–`912`) |
| `cam_program` (`lib.rs:1256`) | `post_path: Option<String>` | `fs::read_to_string` del post (`src-tauri/src/program.rs:143`) |
| `cam_program_write` (`lib.rs:1265`) | `post_path` y `out_path: String` | emite y escribe en `out_path` (`program.rs:100`–`107`) |
| `tool_detail` (`lib.rs:1593`) | `id: String` | busca la herramienta en la biblioteca; no toca el sistema de archivos |
| `tool_library_save` / `tool_library_create` | `id` y los campos de la herramienta | escriben en `tools.sqlite`, cuya ruta **no** viene del frontend (`lib.rs:1332`) |

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | la página llama a un comando que no debería | solo existen los comandos registrados en `invoke_handler` (`lib.rs:1853`); no hay comodín ni comando genérico de sistema de archivos | la identidad de quien llama no se comprueba: cualquier contenido que corra en la ventana `main` es, a efectos de IPC, la aplicación |
| **T** Tampering | se guarda un documento inválido o se pisa un fichero ajeno | `save_document` valida antes de escribir y escribe a un temporal hermano + `rename` (`cam-store/src/document.rs:153`, `:176`) | el destino puede ser cualquier ruta, incluida la de un fichero que la app no creó: no hay comprobación de que el destino sea un `.cmc` ni de que la ruta venga de un diálogo |
| **R** Repudiation | dos escrituras del mismo documento | no hay versión ni bloqueo entre procesos para el `.cmc` | ninguna traza de quién guardó qué |
| **I** Information disclosure | `open_document` sobre una ruta arbitraria | el contenido tiene que ser un ZIP con `document.json` válido; el mensaje de error nombra la ruta y el motivo (`StoreError`, `cam-store/src/lib.rs:22`–`70`) | la app acepta **cualquier** ruta que la página nombre, no solo las que devolvió un diálogo: lectura de ficheros ajenos con forma de `.cmc`, y el error confirma si la ruta existe |
| **D** Denial of service | `open_board_sources` sobre una carpeta enorme, o un `.cmc` comprimido que expande mucho | ningún límite de tamaño, número de entradas ni tiempo (ver B6) | sin límites |
| **E** Elevation of privilege | la página usa el IPC para salir de su caja | el diálogo es la única fuente de rutas *prevista*; no hay ninguna otra capacidad peligrosa expuesta | ver B5: sin CSP y con `core:default`, un fallo de inyección en el webview equivale a control del IPC |

## B3 · Comando → sistema de archivos

`open_document_impl` (`lib.rs:820`) construye `PathBuf::from(path)` y lo entrega a
`load_document`, que hace `std::fs::read(path)` (`cam-store/src/document.rs:42`).
`save_document_impl` (`lib.rs:900`) hace lo mismo con `save_document`, y `write_atomically` **crea
los directorios padre que falten** (`document.rs:179`–`186`) antes de escribir el temporal y
renombrarlo. `program_write_impl` (`program.rs:100`) escribe con `write_whole` (`program.rs:181`),
que crea un temporal exclusivo junto al destino y renombra.

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | un path con `..` o un enlace simbólico que apunta a otro sitio | ninguna resolución de ruta canónica, ningún rechazo de `..` | el path se usa tal cual. *Es la decisión de diseño actual*, no un olvido: la ruta la elige la persona en el diálogo. Pero el código no puede distinguir una ruta del diálogo de una escrita por la página |
| **T** Tampering | escritura parcial que deja un `.cmc` truncado | temporal hermano + `rename`, y borrado del temporal si el `rename` falla (`document.rs:176`–`204`); lo mismo para el G-code (`program.rs:181`–`197`) | el temporal es `.nombre.tmp` en el mismo directorio (`document.rs:206`–`212`): predecible, y en un directorio compartido otro usuario podría crearlo antes |
| **R** Repudiation | — | — | no hay ninguno; la app no audita |
| **I** Information disclosure | `cam_program` sobre un `.pp` ajeno; `open_board_sources` sobre una carpeta que no es de tableros | el post tiene que parsear como dialecto (`cam-post/src/parser.rs:13`) y el error nombra la ruta (`program.rs:144`); de la carpeta solo se leen ficheros que se reconocen por nombre o contenido (`cam-import/src/folder.rs:141`–`151`) | `import_folder` **lee el contenido de todos los ficheros de la carpeta** antes de decidir si los reconoce (`folder.rs:133`), y `path.is_file()` sigue enlaces simbólicos (`folder.rs:125`) |
| **D** Denial of service | un fichero de varios GB | ninguno | sin límite de tamaño ni de tiempo en ninguna lectura |
| **E** Elevation of privilege | escribir en `~/.ssh/authorized_keys` o similar | ninguna restricción de destino | **sin mitigación**: `save_document` y `cam_program_write` escriben donde la cadena diga. La única barrera es que la página sea de confianza (ver B5) |

## B4 · `tauri-plugin-opener`

El plugin se registra (`src-tauri/src/lib.rs:1839`), la ventana `main` recibe `opener:default`
(`src-tauri/capabilities/default.json`) y `@tauri-apps/plugin-opener` está en `package.json`. Según
`src-tauri/gen/schemas/acl-manifests.json`, `opener:default` concede `allow-open-url` (solo
`mailto:`, `tel:`, `http://` y `https://`), `allow-reveal-item-in-dir` y `allow-default-urls`. **No**
concede `allow-open-path`, así que la página no puede lanzar un ejecutable o abrir un fichero
arbitrario con la aplicación asociada.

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
`dialog:default`. `dialog:default` concede `allow-open`, `allow-save` y `allow-message` — los tres
diálogos que la interfaz usa. `core:default` es el conjunto base de Tauri (eventos, ventanas, rutas,
webview).

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | una segunda ventana o un webview con otro origen llama al IPC | la capability nombra solo `windows: ["main"]` | no hay otras ventanas, y el webview no navega a orígenes remotos: `devUrl`/`frontendDist` son locales (`tauri.conf.json`) |
| **T** Tampering | contenido inyectado en la página manipula el DOM | no hay `{@html}` en `src/`, ni `innerHTML`, ni `DOMParser` (búsqueda sin coincidencias): la interfaz no inyecta HTML ajeno | no hay CSP: `"csp": null` (`tauri.conf.json:21`). Tauri no inyecta política, así que un fallo de inyección no tiene segunda barrera |
| **R** Repudiation | — | — | — |
| **I** Information disclosure | la página lee lo que no debería a través de `core:default` | `core:default` no incluye lectura de ficheros | el riesgo real no es `core:default`, es que el IPC de la app sí lee y escribe |
| **D** Denial of service | — | — | — |
| **E** Elevation of privilege | la página obtiene capacidades que la interfaz no necesita | permisos al mínimo por plugin, una sola ventana | `opener:default` se concede sin uso (B4) y `core:default` es amplio por definición. Con `csp: null`, un XSS en la página es control del IPC |

## B6 · Parsers de entrada no confiable

Es la frontera más expuesta, porque un `.cmc`, un `.pp` o una carpeta Gerber pueden llegar por correo
desde un tercero. Los puntos de entrada son:

| Formato | Punto de entrada | Lo que ya se comprueba | Lo que falta |
|---|---|---|---|
| `.cmc` (ZIP + JSON) | `DocumentFile::load` (`cam-store/src/document.rs:42`) | el ZIP abre, existe la entrada `document.json` (`:13`), el JSON deserializa, la etiqueta de esquema es `camcraft/document@1` y `Document::validate` acepta el registro (`cam-model/src/lib.rs:1341`) antes de que el documento entre en la app (`document.rs:96`) | ninguna cota de tamaño: el fichero se lee entero en memoria (`document.rs:42`) y **cada** entrada se descomprime entera con `read_to_end` (`document.rs:70`), sin límite de número ni de tamaño descomprimido. Un ZIP pequeño puede expandir hasta agotar la memoria |
| entradas no interpretadas del `.cmc` | `extras` (`document.rs:23`) | se guardan byte a byte y nunca se interpretan ni se ejecutan | se cargan íntegras en memoria y se reescriben al guardar |
| Gerber | `cam_gerber::parse` (`cam-gerber/src/lib.rs:2354`) | errores con línea y columna; macros y regiones acotadas por el propio parser | sin cota de tamaño de entrada ni de número de objetos |
| Excellon | `cam_excellon::parse` (`cam-excellon/src/lib.rs:146`) | errores posicionados | sin cota de tamaño |
| Carpetas (Gerber/Excellon/DXF/SVG) | `import_folder` (`cam-import/src/folder.rs:112`) → `detect` (`cam-import/src/lib.rs:208`) | solo se parsea lo que se reconoce; un fichero ilegible se reporta como aviso, no aborta la importación (`folder.rs:133`–`140`) | todos los ficheros se leen enteros antes de clasificarlos; sin cota de número de ficheros, tamaño total ni tiempo |
| DXF | `cam_import::dxf::import` (`cam-import/src/dxf.rs:45`) | `MAX_FLATTEN_DEPTH = 12` acota la recursión de aplanado (`dxf.rs:36`) | sin cota de tamaño ni de número de entidades |
| SVG | `cam_import::svg::import` (`cam-import/src/svg.rs:80`) | `MAX_SUBDIVISION_DEPTH = 32` (`svg.rs:77`) y un presupuesto de teselación que se agota (`svg.rs:1851`) | sin cota de tamaño de entrada |
| `.pp` post-procesador | `parse_post` (`cam-post/src/parser.rs:13`) | bloques y variables desconocidos se rechazan con línea y columna; se parsea **antes** de generar movimiento (`program.rs:118`–`146`) | sin cota de tamaño. El texto es una plantilla: se emite, no se ejecuta |
| JSON de biblioteca de herramientas | `from_json` (`cam-store/src/tool_file.rs:136`) | `format` y `version` se comprueban por nombre (`tool_file.rs:26`, `:29`); un `kind` desconocido es un rechazo, nunca un valor por defecto; **cada** herramienta valida con la misma regla que el almacén antes de instalar ninguna | sin cota de tamaño ni de número de herramientas |
| `tools.sqlite` | `ToolLibrary::open` / `open_read_only` (`src-tauri/src/lib.rs:1620`, `:1361`) | las lecturas abren en solo lectura y no crean ni migran nada; un fichero que no es una biblioteca o una versión futura se rechaza con el motivo; una biblioteca en modo WAL se rechaza | la app es el único escritor previsto: no hay bloqueo entre procesos ni columna de versión en `cam-store` (comentario en `lib.rs:1281`–`1291`) |

| Amenaza (STRIDE) | Escenario | Mitigación hoy | Hueco |
|---|---|---|---|
| **S** Spoofing | un `.cmc` que dice ser de otra versión o un JSON de herramientas con otro `format` | etiqueta de esquema obligatoria en el documento (`cam-model/src/lib.rs:27`) y `format`/`version` obligatorios en el fichero de herramientas (`tool_file.rs:26`) | nada ata un fichero a su autor; no hay firma |
| **T** Tampering | un `.cmc` manipulado con ids duplicados, dimensiones no finitas o entidades solapadas | `Document::validate` rechaza esquema distinto, dimensiones no positivas o no finitas, ids duplicados por capa y por entidad (`cam-model/src/lib.rs:1341`–`1372`) y se ejecuta al cargar **y** antes de guardar (`document.rs:96`, `:123`, `:153`) | `Provenance::hash` existe (`cam-model/src/lib.rs:270`) pero no se verifica contra el contenido: es un dato informativo, no una comprobación |
| **R** Repudiation | — | — | la importación informa de lo que reconoció y de lo que no (`BoardSourcesDto`, `lib.rs:881`–`888`), pero no se persiste |
| **I** Information disclosure | un SVG o un Gerber que consigue que la app lea otro fichero | los parsers reciben el texto ya leído; no hay rutas dentro de ningún formato que la app siga | un DXF/SVG con referencias externas no se resuelve: no se sigue ninguna ruta declarada dentro del fichero |
| **D** Denial of service | ZIP que expande, carpeta con miles de ficheros, SVG con subdivisiones | profundidades acotadas en DXF y SVG (`dxf.rs:36`, `svg.rs:77`) y presupuesto de teselación (`svg.rs:1851`) | **el hueco mayor**: ninguna cota de bytes, de número de entradas, de ficheros por carpeta ni de tiempo total. Un `.cmc` es el caso más directo (`document.rs:70`) |
| **E** Elevation of privilege | contenido de un fichero que se interpreta como código | ningún parser evalúa: el post es una plantilla de texto, el G-code se escribe, el SVG se convierte en geometría | no aplica por diseño; conviene mantenerlo así |

## Resumen de huecos

Lo que hoy no tiene mitigación, dicho sin rodeos:

1. **La ruta que llega por IPC no se valida.** `open_document`, `save_document`,
   `open_board_sources`, `cam_program` y `cam_program_write` usan la cadena tal cual; no hay
   canonicalización, ni allowlist de extensiones, ni comprobación de que la ruta venga de un
   diálogo (B2, B3).
2. **No hay límites de tamaño ni de tiempo en ninguna lectura ni en ningún parser** (B3, B6).
3. **No hay CSP** (`tauri.conf.json:21`): el webview no tiene segunda barrera contra inyección, y
   con `core:default` y los comandos de la app, un XSS sería control del IPC (B5).
4. **`opener:default` se concede a un plugin que la aplicación no usa** (B4).
5. **`recents.json` guarda rutas absolutas y `lastOpened` siempre vacío**; no hay traza de
   auditoría de aperturas ni guardados (B1, B2).
6. **El temporal de guardado tiene nombre predecible** (`.nombre.tmp`, `document.rs:206`) en el
   directorio del destino (B3).
7. **No hay fuzzing ni campaña de pruebas de robustez** en el repositorio para los parsers de B6:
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
