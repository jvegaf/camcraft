---
title: Clasificación de datos
owner: TBD
sources:
  - src-tauri/src/*.rs
  - src-tauri/crates/cam-store/src/*.rs
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/crates/cam-import/src/*.rs
  - src-tauri/Cargo.toml
  - src-tauri/tauri.conf.json
  - src-tauri/capabilities/*.json
  - package.json
verified: 4b193bf
status: current
---

# Clasificación de datos

camcraft es una aplicación de escritorio: los datos viven en el equipo de la persona que la usa,
en su sistema de archivos. No hay servidor, ni base de datos remota, ni copia de seguridad propia.
Este documento dice qué datos toca la aplicación, dónde quedan escritos y quién puede leerlos, con
la fuente de cada afirmación.

## Lo que la aplicación no tiene

Antes de clasificar nada hay que decir lo que no existe, porque es lo que determina qué datos no
hay que proteger. Todo lo de este apartado está comprobado sobre el código, no supuesto:

- **No hay cuentas ni autenticación.** No hay pantalla de acceso, ni sesión, ni usuario, ni rol. La
  búsqueda de `auth`, `login`, `password`, `credential`, `account` sobre `src-tauri/src/` y
  `src-tauri/crates/` no devuelve ninguna coincidencia de código (solo apariciones de *token* en el
  sentido de token de diseño, en `src-tauri/crates/cam-ui/src/theme.rs`). No hay middleware, guarda
  ni comprobación de identidad en ningún comando IPC. Por eso no existe `docs/security/auth.md`
  (S10): un documento que dijera «la app no autentica» sería el documento entero, y ya lo dice esta
  sección.
- **No hay credenciales.** No hay llavero (`keyring`), ni variables de entorno con secretos, ni
  fichero de configuración con claves, ni dependencia criptográfica (`aes`, `chacha`, `ring`, `sha2`,
  `argon2`): ninguna aparece en los `Cargo.toml` del workspace. Lo único que la aplicación guarda
  del usuario es lo que dice la tabla de abajo.
- **No hay telemetría, ni analítica, ni informes de fallo.** Ninguna dependencia de `Cargo.toml` ni
  de `package.json` envía datos a ningún sitio (`sentry`, `segment`, `analytics`: ninguna
  coincidencia). El plugin de log está registrado (`src-tauri/src/lib.rs:1834`) y el código de la
  aplicación no escribe ni una entrada de log: la búsqueda de `log::`, `info!`, `warn!`, `error!` en
  `src-tauri/src/*.rs` no devuelve coincidencias.
- **No hay red.** Ni un solo cliente HTTP: `reqwest`, `hyper`, `ureq`, `std::net`, `TcpStream` no
  aparecen en ningún `.rs` de `src-tauri/src/` ni de `src-tauri/crates/`. `src-tauri/Cargo.toml`
  solo declara `tauri`, `tauri-plugin-opener`, `tauri-plugin-dialog`, `serde`, `serde_json`,
  `tauri-plugin-log` y los crates del dominio. En el frontend no hay `fetch(`, `XMLHttpRequest`,
  `WebSocket` ni `navigator.sendBeacon` en `src/`; las dependencias son `@tauri-apps/api`,
  `plugin-dialog`, `plugin-log`, `plugin-opener` y `three` (`package.json`). Tampoco hay plugin de
  actualización (`tauri-plugin-updater`: no está), así que la aplicación no consulta si hay una
  versión nueva.
- **No hay cifrado en reposo ni en tránsito**, porque no hay tránsito y el reposo lo pone el sistema
  operativo. La aplicación no llama a `chmod`, ni a `set_permissions`, ni a `PermissionsExt`, ni fija
  `umask` (ninguna coincidencia en `src-tauri/`): los ficheros quedan con los permisos que el sistema
  aplique por defecto al usuario que ejecuta la aplicación.

## Clases

Se usan cuatro clases, las del vocabulario de la skill:

- **público** — sin consecuencias si se difunde.
- **interno** — información de trabajo del taller; no es un secreto, pero no se publica.
- **personal (PII)** — identifica a una persona.
- **restringido** — credenciales, datos financieros o de salud. *Esta aplicación no produce ninguno.*

## Tabla

| Datos | Clase | Dónde vive | Quién puede leerlo | Si se filtra | Si se pierde | Retención |
|---|---|---|---|---|---|---|
| Documento `.cmc`: el ZIP con `document.json` (tablero, capas con su geometría, entidades, toolpaths, anidado) | interno | la ruta que el usuario eligió; contenedor ZIP con la entrada `document.json` (`src-tauri/crates/cam-store/src/document.rs:13`) | el usuario del sistema operativo que ejecuta la app y quien tenga permiso de lectura sobre esa ruta; el fichero no se cifra y la app no restringe sus permisos | se lleva la geometría del trabajo: el diseño de la pieza y los planes de mecanizado | se pierde el proyecto; el guardado escribe a un temporal hermano y renombra, así que una escritura interrumpida deja intacto el fichero anterior (`document.rs:176`) | indefinida; la decide el usuario. La app no borra ni rota documentos |
| Entradas del ZIP que esta versión no interpreta (`extras`) | interno | dentro del mismo `.cmc`, conservadas byte a byte al cargar y guardar (`document.rs:23`) | igual que el documento | igual que el documento; pueden contener lo que otra versión escribiera ahí | se perderían al guardar, y por eso se conservan | igual que el documento |
| Lista de recientes: nombre y **ruta absoluta** de hasta 10 documentos, más `lastOpened` (siempre vacío hoy) | interno; puede tocar lo personal | `recents.json` en `app_data_dir()/camcraft` (`src-tauri/src/lib.rs:47`, `:1821`) | cualquiera con acceso al directorio de datos del usuario | revela la estructura del sistema de archivos y nombres de proyectos o clientes que aparezcan en la ruta; en muchos sistemas la ruta contiene el nombre de la persona | se pierde la comodidad, no el trabajo | máximo 10 entradas, sin caducidad ni purga (`MAX_RECENTS`, `lib.rs:37`); se reescribe entero en cada apertura o guardado (`lib.rs:63`) |
| Preferencias: hoy solo el tema (claro u oscuro) | público | `settings.json` en el mismo directorio (`src-tauri/src/lib.rs:111`) | cualquiera con acceso al directorio de datos | nada | se vuelve al tema por defecto, `dark` (`lib.rs:106`) | indefinida |
| Biblioteca de herramientas: geometrías, datos de corte por material y máquina, materiales, máquinas (fabricante, modelo, controlador, recorridos) y notas libres | interno | SQLite `tools.sqlite` en el mismo directorio (`TOOL_LIBRARY_FILE`, `src-tauri/src/lib.rs:1279`; tablas en `src-tauri/crates/cam-store/src/tools.rs:44`–`99`) | cualquiera con acceso al directorio de datos y al fichero; SQLite no se abre cifrado | las notas son texto libre: su contenido depende de lo que el usuario escriba, y la clase la fija el owner (ver **Open questions**) | se pierden los parámetros de corte afinados; hay exportación a JSON para conservarlos (`cam-store/src/tool_file.rs:122`) | indefinida; la app no purga |
| Ficheros de fabricación **importados**: Gerber, Excellon, DXF, SVG | interno | donde el usuario los tenga. La app los abre en modo lectura y copia lo que interpreta al documento; no los mueve ni los modifica (`src-tauri/crates/cam-import/src/folder.rs:112`, `:133`) | su dueño, fuera de control de la app | igual que el diseño original; la app no los copia a ningún otro sitio | nada: el original no lo toca la app. Si el usuario no guardó el `.cmc`, se pierde el trabajo de importación | la del sistema de archivos del usuario; la app no la gestiona |
| Programa G-code **emitido** (`.nc` o la extensión que declare el post) | interno | la ruta que devolvió el diálogo de guardado; se escribe entero o no se escribe (`src-tauri/src/program.rs:181`) | su dueño | describe la pieza y la máquina: el mismo diseño que el documento | se puede regenerar desde el documento y el post | la del sistema de archivos del usuario |
| Post-procesador `.pp` | interno | un fichero que el usuario elige; la app lo lee y lo parsea, nunca lo escribe (`src-tauri/src/program.rs:143`; parser en `src-tauri/crates/cam-post/src/parser.rs:13`) | su dueño | revela el dialecto y el modelo de máquina del taller | se puede volver a elegir; no se pierde nada de la app | la del sistema de archivos del usuario |
| Fichero de biblioteca de herramientas en JSON (`format: "campilot-tool-library"`) | interno | la ruta que el usuario elija al exportar o importar (`src-tauri/crates/cam-store/src/tool_file.rs:26`) | su dueño | lo mismo que la biblioteca, en un fichero que se puede enviar por correo | nada: es una copia, la biblioteca sigue en `tools.sqlite` | la del sistema de archivos del usuario |
| Log del plugin `tauri-plugin-log` | interno | destino por defecto del plugin: el repositorio no lo configura más allá del nivel `Info` (`src-tauri/src/lib.rs:1834`) | cualquiera con acceso a ese destino | el código de la app no escribe entradas propias, así que hoy contendría solo lo que emite Tauri y sus plugins | nada | la que aplique el plugin |

> Inferred: que el diseño de una PCB sea material confidencial del cliente del taller es una
> convención del sector, no algo que el repositorio declare. La tabla lo clasifica como **interno**;
> si el taller trata los diseños de sus clientes como confidenciales, la clase debe subir. Queda como
> decisión del owner en **Open questions**.

## El rastro de procedencia

El modelo de documento guarda, por capa y por entidad, un `Provenance` con cuatro campos opcionales:
`file`, `format`, `date` y `hash` (`src-tauri/crates/cam-model/src/lib.rs:259`–`279`; la capa lo
lleva en `source`, `lib.rs:307`, y la entidad también, `lib.rs:336`). Eso es la evidencia que viaja
con un dato importado: de qué fichero salió, en qué formato, con qué fecha y con qué huella.

Consecuencias para la clasificación:

- El `.cmc` **no es anónimo respecto de su origen**: puede llevar el nombre o la ruta del fichero
  Gerber del que salió cada capa. Compartir un documento comparte ese rastro.
- Es lo que permite responder «¿este contorno viene del fichero que creo?» sin volver al original,
  y por eso pertenece a la misma clase que el documento.
- Los cuatro campos son opcionales y el modelo admite que estén vacíos (`Provenance::is_empty`,
  `lib.rs:276`): un documento puede no tener rastro, y eso no es un error.

## Retención y borrado

No hay política de retención escrita en el repositorio, y la aplicación no borra nada por su cuenta:
no hay purga de recientes, ni caducidad de documentos, ni limpieza del directorio de datos. Los
límites que sí existen son dos, y son de forma, no de tiempo: 10 entradas de recientes (`lib.rs:37`)
y la versión de esquema del documento (`camcraft/document@1`, `cam-model/src/lib.rs:27`), que hace
que una versión futura rechace un documento que no entiende en vez de reinterpretarlo.

## Open questions

- **Clase del diseño de la pieza.** ¿El contenido de un `.cmc` es **interno** o **restringido** para
  el taller? El repositorio no lo dice. `TBD (owner: …)`.
- **Clase de las notas de herramienta.** `tool_geometry.notes` y `tool_cutting_data.notes`
  (`cam-store/src/tools.rs:47`, `:68`) son texto libre sin validación de contenido. ¿Puede un taller
  escribir ahí datos personales de un operario o un precio? `TBD (owner: …)`.
- **Retención.** No hay ninguna definida. ¿Debe haberla? `TBD (owner: …)`.
- **Permisos en disco.** ¿Debe la aplicación restringir los permisos del directorio de datos (por
  ejemplo `0700`) en equipos compartidos? Hoy no lo hace y el repositorio no expresa una postura.
  `TBD (owner: …)`.
- **Destino del log.** El plugin se registra con el builder por defecto y el nivel `Info`
  (`src-tauri/src/lib.rs:1834`); el repositorio no fija el destino. Confirmarlo y decidir si esos
  ficheros entran en la clasificación. `TBD (owner: …)`.
