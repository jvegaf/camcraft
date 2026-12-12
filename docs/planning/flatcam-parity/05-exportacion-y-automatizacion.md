---
page-id: 40
title: "Exportación y automatización: FlatCAM vs Camcraft"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Exportación y automatización: FlatCAM vs Camcraft

Qué puede sacar FlatCAM de la aplicación y qué puede hacer sin ratón —formatos de intercambio, contrato
del G-code, archivo de proyecto, preferencias y scripting— y qué de todo eso existe hoy en Camcraft,
comprobado contra su código. No cubre la importación de datos de fabricación, la autoría de geometría, el
cálculo de operaciones ni el visor, y no repite el registro de esos dominios.

## 1. Alcance y fuentes

| Fuente | Qué se leyó |
|---|---|
| FlatCAM `features/project-io/README.md`, `data.md`, `flows.md` | **Sólo su mitad de exportación e intercambio**: los escritores por objeto, el PDF, y `.FlatPrj` como contenedor de objetos, opciones y `version`. La mitad de ciclo de vida del documento (abrir, restaurar, autoguardado como estado de UI) pertenece a T1. |
| FlatCAM `features/scripting/README.md`, `data.md`, `flows.md`, `states.md` | Consola Tcl, contrato de comando (aliases, argumentos, opciones, `required`, ayuda), familias de comandos, ejecución de un script y semántica de error. |
| FlatCAM `operations/config.md` | Las cuatro superficies de configuración, `.FlatConfig`, `QSettings`, `configuration.txt` y el modo headless. |
| FlatCAM `architecture/c4-containers.md`, `glossary.md` | La capa de preprocesadores y qué es «headless» en este producto; entradas *Preprocessor* y *Preprocessor name contract*. |
| FlatCAM `appPreProcessor.py`, `preprocessors/`, `tclCommands/TclCommandExport*.py`, `TclCommandWriteGCode.py`, `TclCommandSaveSys.py`, `appHandlers/appIO.py` | Sólo para desambiguar una afirmación de sus documentos: registro de preprocesadores, opciones de `write_gcode` y exportadores por objeto. |
| `docs/features/export-interchange/{README,flows}.md`, `docs/features/cli-automation/{README,flows}.md`, `docs/api/cli.md`, `docs/operations/config.md`, `docs/architecture/{c4-context,c4-containers,deployment}.md` | Intención declarada de Camcraft. Se contrasta, no se cree: cada afirmación de §3 sale del código. |
| Código de Camcraft: `cam-export`, `cam-post`, `cam-store`, `cam-model`, `cam-cli`, `cam-ui`, host `src-tauri` | Estado real, citado `path:line`. |
| `cargo run -p cam-cli -- --help` | Superficie observada de la CLI en `730f398`. |

Dos convenciones de cita, para que el verificador mecánico de citas pueda leer esta página:

- **Camcraft** se cita como `path:line` sobre archivos de este repositorio.
- **FlatCAM** se cita como `flatcam:<ruta>:<línea>` (`flatcam:docs/operations/config.md:15-28`, por
  ejemplo): la ruta es relativa a la raíz de su repositorio, `/home/th3g3ntl3man/Code/flatcam`, con la
  línea, el rango `N-M` o la lista `N,M` detrás, y se comprueba a mano abriendo esa ruta en ese checkout.
  `scripts/check-citations.sh` no la juzga: sólo lee rutas de este árbol, y una ruta con esquema no lo es.

## 2. Capacidades de FlatCAM en este dominio

### 2.1 Intercambio de archivos

- **La exportación es por objeto, no por documento.** El nombre del objeto es el argumento y el archivo el
  destino: `export_gerber`, `export_excellon`, `export_svg` y `export_dxf` (alias `edxf`)
  (`tclCommands/TclCommandExport*.py`; los manejadores `export_excellon`, `export_gerber`, `export_svg` y
  `export_dxf` están en `flatcam:appHandlers/appIO.py:1558,1715,1418,1849`).
  Gerber sale de un objeto Gerber, Excellon de un Excellon, y SVG/DXF de una Geometry; `export_svg` acepta
  `-scale_stroke_factor` y `export_dxf` no tiene opciones
  (`flatcam:tclCommands/TclCommandExportSVG.py:15-27`).
  Sin nombre de archivo, el destino se deriva de `global_last_save_folder`
  (`flatcam:tclCommands/TclCommandExportSVG.py:55-60`).
- **La vista también se exporta.** El plot se guarda como SVG y como PNG
  (`flatcam:appHandlers/appIO.py:296,351`) y los objetos seleccionados —o todo el workspace— se
  imprimen a PDF con reportlab (`flatcam:appHandlers/appIO.py:1183-1416`).
- **La configuración se intercambia como archivo.** `File → Import/Export Preferences` lee y escribe un
  `.FlatConfig` con el diccionario de defaults (`flatcam:appHandlers/appIO.py:1483,1513`;
  `flatcam:docs/operations/config.md:96-108`).

### 2.2 El contrato de salida G-code

- **Escritura a archivo, con preámbulo y postámbulo opcionales.**
  `write_gcode <name> <filename> [-preamble …] [-postamble …] [-muted 0|1]` escribe el programa de un CNC
  job (`flatcam:tclCommands/TclCommandWriteGCode.py:13,26-30`).
- **Devolución del programa como texto.** `export_gcode` devuelve el G-code a la consola, y el ejemplo del
  propio módulo lo captura en una variable Tcl (`set EXPORT [export_gcode …]`) para encadenarlo a otra llamada
  con `${EXPORT}`: así se unen dos programas (`flatcam:tclCommands/TclCommandExportGcode.py:19-26`).
- **El dialecto lo pone un preprocesador, registrado por nombre de clase.** 27 módulos en `preprocessors/`, un
  registro que asocia `newclass.__name__` a la instancia (`flatcam:appPreProcessor.py:19-30`) y un
  contrato de once
  métodos por máquina —`start_code`, `lift_code`, `down_code`, `toolchange_code`, `up_to_zero_code`,
  `rapid_code`, `linear_code`, `end_code`, `feedrate_code`, `spindle_code`, `spindle_stop_code`— más una
  variante para pasta/dispensado con dieciocho (`flatcam:appPreProcessor.py:33-71,78-142`). El
  nombre es el contrato de selección: `pp_*` y
  `tools_*_ppname_*` lo referencian y `cncjob` lo usa (`flatcam:docs/glossary.md:232-244`;
  `flatcam:defaults.py:427-428,478-479`).
- **El usuario añade preprocesadores por archivo.** Se cargan los `.py` de `<datos>/preprocessors/` y de
  `preprocessors/` (`flatcam:appPreProcessor.py:148-160`): no hay lista blanca ni registro central, y el
  resultado es un preprocesador de código Python ejecutado en el proceso.
- **Los números de salida son preferencias.** `cncjob_coords_type` (`G90`/`G91`), `cncjob_coords_decimals`,
  `cncjob_fr_decimals`, `cncjob_prepend`, `cncjob_append` (`flatcam:defaults.py:332-334,371-372`;
  `flatcam:docs/operations/config.md:67-70`).

### 2.3 El proyecto `.FlatPrj`

- **Tres claves.** `objs` (uno por `obj.to_dict()`), `options` (copia del diccionario de opciones de la app) y
  `version` (la de la app), escritas como JSON o como JSON comprimido en LZMA según `global_save_compressed`
  (`flatcam:docs/features/project-io/README.md:74-79`; `flatcam:docs/features/project-io/data.md:59-77`).
- **Lectura tolerante.** JSON plano primero y LZMA como respaldo; detección de proyectos heredados por claves
  de herramientas (`cnc_tools`, `exc_cnc_tools`, `apertures`) con confirmación del usuario, normalización de
  claves a `int`/`float` y `name` con respaldo (`flatcam:docs/features/project-io/data.md:79-86`).
  `version` se
  escribe y no se usa para migrar (`flatcam:docs/features/project-io/data.md:79-81`).
- **Las preferencias viajan en el proyecto** y al abrirlo se ofrece importarlas («Import Settings»)
  (`flatcam:docs/features/project-io/flows.md:94-97`; `flatcam:docs/operations/config.md:96-104`).
- **Autoguardado al mismo archivo** cada `global_autosave_timeout`, por el camino del guardado manual
  (`flatcam:docs/features/project-io/flows.md:53`; `flatcam:docs/operations/config.md:51`).
- **Un proyecto puede contener objetos `script` y `document`**: un script abierto se guarda con el proyecto
  (`flatcam:docs/features/project-io/data.md:68`).

### 2.4 Configuración y preferencias

- **Cuatro superficies que no son intercambiables**: `defaults.py` → `current_defaults_<version>.FlatConfig`;
  `AppOptions` en memoria; `QSettings("Open Source", "FlatCAM_EVO")` para estilo, fuente, tema, idioma y
  geometría; `config/configuration.txt` para `portable` y `headless`
  (`flatcam:docs/operations/config.md:15-28`).
- **Todas las preferencias en un único diccionario plano con valor de fábrica** (`flatcam:defaults.py:25-868`,
  según cita `flatcam:docs/operations/config.md:30-95`); de ahí lee este dominio las claves
  `cncjob_*`, y de ahí
  guarda la app **todas** en el `.FlatConfig`.
- **Persistencia defensiva**: JSON ordenado; un archivo ilegible no es fatal (log y valores de fábrica); con
  `beta=True` una versión distinta se descarta en vez de migrarse (`flatcam:docs/operations/config.md:78-94`).
  Los cambios se guardan en un ciclo propio de 20 s (`global_defaults_save_period_ms`), no en el instante
  (`flatcam:docs/operations/config.md:57-58`).
- **Recientes** en `recent.json` y `recent_projects.json` con tope 10
  (`flatcam:docs/operations/config.md:57,162`).

### 2.5 Scripting y operación sin GUI

- **Una consola interactiva** sobre un intérprete `tkinter.Tcl`, con 73 módulos de comando agrupados en siete
  familias —creación de objetos, apertura/import, export, operaciones CAM, get/set, gestión de proyecto y
  utilidades— (`flatcam:docs/features/scripting/README.md:18-98`).
- **Contrato de comando uniforme**: `aliases`, `description`, `arg_names` posicionales, `option_types` con
  `-opción valor`, `required` y `help` con ejemplos; el parseo castea por tipo declarado y un fallo vuelve
  como error Tcl, no como excepción (`flatcam:docs/features/scripting/README.md:66-104`;
  `flatcam:docs/features/scripting/data.md:59-76`).
- **Ejecución de un script**: `File → Run script` sobre `.FlatScript`, `.tcl` o `.txt`, línea a línea, con
  continuación por acumulación cuando `tk.TclError` indica una línea incompleta y aborto cuando un comando
  devuelve `fail` (`flatcam:docs/features/scripting/flows.md:66-70`).
- **Arranque por línea de comandos**: `--shellfile=`, `--shellvar=` (lista de valores), `--headless=1`, y un
  archivo posicional `.FlatPrj`, `.FlatConfig` o `.FlatScript`
  (`flatcam:appMain.py:157-200,1440-1540,1704`).
- **«Headless» no es un binario aparte**: el `App` completo —GUI, canvas, objetos— se construye
igual y sólo se
  saltan splash y ventana; un proyecto heredado no se carga en ese modo
  (`flatcam:docs/architecture/c4-containers.md:148-156`; `flatcam:docs/features/project-io/data.md:82`).

## 3. Estado de Camcraft, verificado contra código

### 3.1 Exportación: `cam-export`

- Una sola entrada, `export_bytes` (`cam-export/src/lib.rs:113`), sobre `Format` con cuatro variantes
  (`cam-export/src/lib.rs:28`), nombre canónico (`:41`), extensión (`:51`), mapeo desde nombre (`:72`) y desde
  extensión (`cam-export/src/lib.rs:61`). El documento no se muta y nada se escribe aquí.
- Escritores: DXF `LWPOLYLINE` con bulge y `$INSUNITS=4` (`cam-export/src/dxf.rs:1-20`); SVG con un `<path>`
  por contorno y página en milímetros (`cam-export/src/svg.rs:1-30`); Gerber con regiones `G36`/`G37`,
  `FSLAX46Y46`, `MOMM` y polaridad oscura (`cam-export/src/gerber.rs:1-20`); Excellon `M48`…`%` con una línea
  `TnC` por diámetro y ranuras `M15`/`M16` (`cam-export/src/excellon.rs:1-20`).
- Lo que un formato no puede llevar se rechaza por nombre y no se aproxima (`cam-export/src/lib.rs:82-96`),
  con las negativas de cada módulo en `cam-export/src/dxf.rs:81`, `cam-export/src/svg.rs:211`,
  `cam-export/src/gerber.rs:68` y `cam-export/src/excellon.rs:94`.
- El crate **no lo enlaza ninguna ventana**: no está en las dependencias del host (`src-tauri/Cargo.toml:28-36`)
  ni en las del shell egui (`cam-ui/Cargo.toml:13-15`); sólo lo enlaza la CLI (`cam-cli/Cargo.toml:17`).

### 3.2 La CLI, observada

`cargo run -p cam-cli -- --help` en `730f398` imprime esta superficie, que coincide con el despacho de
`cam-cli/src/lib.rs:240-268` y el texto de la constante `HELP` (`cam-cli/src/lib.rs:57-156`):

- `validate`, `inspect`, `import`, `export`, `check`, `drill`, `cutout`, `isolate`, `ncc`, `program`, `parts`,
  `cutlist`, `report`, `tools list`, `tools add`, `postp validate`, `script`.
- Cinco códigos de salida —0, 2, 3, 4, 5— y `error: {mensaje}` por stderr, sin traducción del código
  (`cam-cli/src/main.rs:8-16`; constructores en `cam-cli/src/lib.rs:172-201`).
- `export` escribe entero o no escribe (`cam-cli/src/commands/export.rs:101-119`, reusado por `drill --out`) y
  rechaza un `--out` que sea el documento que lee (`cam-cli/src/commands/export.rs:57-70`).
- Observado, además de la ayuda: `export --format gerber` y `export --format excellon` **escriben archivo**
  (197 y 59 bytes sobre un documento con un contorno de 16×6 mm), aunque la ayuda y el mensaje digan «dxf or
  svg» (`cam-cli/src/commands/export.rs:27`, `:50`) y que el `Format` de cuatro variantes se acepte
  (`cam-export/src/lib.rs:72`).

### 3.3 El lenguaje de script

- Siete comandos: `open`, `sheet`, `part`, `validate`, `save`, `parts`, `cutlist`
  (`cam-cli/src/script.rs:70-119`); sin variables, condicionales ni bucles, porque el estado es el documento
  (`cam-cli/src/script.rs:1-13`); la invocación toma una sola ruta (`cam-cli/src/script.rs:121`) y
  cada rechazo
  nombra línea y columna (`cam-cli/src/script.rs:20-28`).
- El panel del shell egui ejecuta un script contra el documento en memoria con `run_script_on`
  (`cam-ui/src/script_panel.rs:194`), que rechaza `open` y `save` porque el archivo lo escribe el
  propio shell.
- El host Tauri **no registra ningún comando de script**: la lista de IPC no lo tiene
  (`src-tauri/src/lib.rs:2281-2320`).

### 3.4 G-code

- El `.pp` es dato, no código: trece directivas y veinte bloques, con un parser que los conoce todos
  (`cam-post/src/lib.rs:1-30`), tres incorporados por `include_str!` —GRBL, Marlin, Repetier—
  (`cam-post/src/lib.rs:46`, `:51`, `:56`) y `postp validate` para comprobarlos antes de emitir
  (`cam-cli/src/commands/postp.rs:5`).
- Emisión: `emit_program` (`cam-cli/src/commands/cutout.rs:551`) y `emit_program_from_source` (`:580`), que es
  lo que la ventana egui usa (`cam-ui/src/shell/action.rs:375`). Sin `--out` el programa va a stdout y el
  reporte a stderr (`cam-cli/src/commands/cutout.rs:379`).
- El host emite con `program_impl` y `program_write_impl` (`src-tauri/src/program.rs:77`, `:96`), escribe
  entero-o-nada (`src-tauri/src/program.rs:181`) y el botón «Export G-code» de la cinta lo llama
  (`src/lib/components/organisms/RibbonToolbar.svelte:239`). El post y el destino son siempre rutas que el
  diálogo devolvió (`src-tauri/src/program.rs:31-40`).
- No hay opción de preámbulo/postámbulo por invocación: el texto extra vive en los bloques `HEADER`/`FOOTER`
  del `.pp`.

### 3.5 Proyecto, recientes y preferencias

- El documento es un ZIP con `document.json` (`cam-store/src/document.rs:13`), con etiqueta de esquema
  `camcraft/document@1` (`cam-model/src/lib.rs:27`), guardado atómico tras validar
  (`cam-store/src/document.rs:90`, `:156`, `:176`). **T11 corrigió este bullet:** decía que el guardado
  conserva byte a byte las entradas que el build no interpreta, citando la declaración del campo
  `DocumentFile.extras` (`cam-store/src/document.rs:24`). Es falso en el camino que usa la aplicación:
  `load_document` descarta los extras (`cam-store/src/document.rs:171`) y `save_document` los escribe con
  un mapa vacío (`cam-store/src/document.rs:156`), así que abrir y guardar borra lo que este build no
  entiende. La fila C-EXP-01 decía `paridad` por ese bullet y pasa a `divergente` (DIV-DOC-1, gap
  G-DOC-10 en `01`).
- El documento lleva `postp` como nombre de archivo (`cam-model/src/lib.rs:616`) y no lleva opciones de
  aplicación: no hay nada que «importar» del proyecto salvo lo que ya es del documento.
- Preferencias del host: `settings.json` con dos claves, `theme` y `postProcessorPath`
  (`src-tauri/src/lib.rs:100-118`), leído con el default ante archivo ausente o ilegible
  (`src-tauri/src/lib.rs:124`) y escrito con `.tmp` y `rename` (`src-tauri/src/lib.rs:133`); el tema se aplica
  en `src/lib/ds/theme.ts:23`.
- Recientes: `recents.json` con tope 10 (`src-tauri/src/lib.rs:38`, `:52`) y `lastOpened` siempre vacío
  (`src-tauri/src/lib.rs:92`); el shell egui mantiene la suya con tope 12 (`cam-ui/src/start_screen.rs:43`).
- Directorio de datos: `<app_data_dir>/camcraft` (`src-tauri/src/lib.rs:2249`); la biblioteca del
shell egui en
  `CAM_PILOT_DATA_DIR` o `<base>/campilot` (`cam-ui/src/tool_library/library.rs:9-12`).
- **No hay autoguardado**: ni `autosave` ni equivalente en `src-tauri/` ni en `src/`; el único escritor del
  documento es el guardado explícito (`src-tauri/src/lib.rs:1026`).

### Divergencias doc↔código

| Hallazgo | Documento | Código |
|---|---|---|
| La ayuda de `export` y su mensaje dicen «dxf or svg», pero el parser acepta los cuatro formatos y los cuatro escriben archivo (observado). | `docs/api/cli.md` §`export`; `docs/features/export-interchange/README.md` (Open questions) | `cam-cli/src/commands/export.rs:27`, `:50` frente a `cam-export/src/lib.rs:72` |
| Un comentario del host y la referencia IPC afirman que el build de escritorio «does not even link cam-export or cam-post»; `cam-post` sí está enlazado y es el emisor de `cam_program` y `cam_program_write`. | `src-tauri/src/lib.rs:879`; `docs/api/tauri-ipc.md:160` | `src-tauri/Cargo.toml:32`; `src-tauri/src/program.rs:121` |
| El diagrama de contexto presenta Gerber/Excellon/DXF/SVG como salida del producto sin decir por qué interfaz; hoy sólo `cam-cli` la alcanza, porque el host no enlaza `cam-export`. | `docs/architecture/c4-context.md:73` | `src-tauri/Cargo.toml:28-36`; `cam-cli/Cargo.toml:17` |
| La tabla de contenedores enumera los comandos de `cam-cli` y **omite `isolate` y `ncc`**, que el despacho sí tiene. | `docs/architecture/c4-containers.md:54` | `cam-cli/src/lib.rs:262`, `:263` |
| `theme.ts` cita `src-tauri/src/lib.rs:265-333` como ubicación de `get_settings`/`update_settings`; ese rango es `cam_context`/`board_geometry` y las implementaciones están más abajo. | `src/lib/ds/theme.ts:8` | `src-tauri/src/lib.rs:1057`, `:1065` |

Dos divergencias ya registradas en la documentación de la CLI y no repetidas aquí salvo como recordatorio de
que son superficie de automatización: el código `7` prometido en el doc de módulo y no producido por ningún
constructor, y el `--help` de `parts` que anuncia flags que su parser no acepta
(`cam-cli/src/lib.rs:129-130` frente a `cam-cli/src/pieces.rs:59-87`; ver
[referencia de la CLI](../../api/cli.md#open-questions)).

## 4. Registro de capacidades

Una advertencia que vale para esta tabla: **`fuera-de-alcance` aquí no significa «no pudimos»**. De
las tres filas con ese token, C-EXP-20 es un rechazo de D1 (la consola Tcl no se replica), C-EXP-32 es
una delegación a `01` por el idioma y la geometría de ventana, y C-EXP-25 es la decisión de producto S6
(L4 de la ficha) aplicada a la única capacidad de autoría geométrica que este dominio tenía: editar
geometría desde un guion. La columna `Camcraft` de las tres sigue diciendo lo que el código hace —no hay
REPL, la geometría de ventana y el idioma son de `01`, y el lenguaje de script no tiene comandos de
geometría—; lo que cambió es el objetivo del producto, no un hallazgo. El gap de C-EXP-25 queda
`retirado (S6)` en §6, con su id y su criterio a la vista.

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-EXP-01 | Guardar el proyecto con sus objetos, sus opciones y la versión de la app | `flatcam:docs/features/project-io/README.md:74-79`, `flatcam:docs/features/project-io/data.md:59-67` | `cam-store/src/document.rs:13`, `:156`; `src-tauri/src/lib.rs:1114` | divergente | `.cmc` es ZIP+`document.json` con etiqueta de esquema; FlatCAM es JSON/LZMA con `options`. El documento no lleva opciones de app (C-EXP-31). **Corregido en T11:** esta fila decía `paridad` y citaba `cam-store/src/document.rs:24` como prueba de que el contenedor conserva byte a byte lo que no interpreta; es falso — `load_document` descarta los extras (`cam-store/src/document.rs:171`) y `save_document` los escribe con un mapa vacío (`cam-store/src/document.rs:156`). Abrir y guardar pierde lo que el build no entiende: DIV-DOC-1, gap G-DOC-10 en `01`. |
| C-EXP-02 | Abrir un proyecto tolerando archivo dañado o heredado, y decir qué pasó | `flatcam:docs/features/project-io/flows.md:55-92`, `flatcam:docs/features/project-io/data.md:79-86` | `cam-store/src/document.rs:29`; `cam-cli/src/lib.rs:183` | paridad | Camcraft no migra: rechaza por etiqueta de esquema con salida 3. FlatCAM detecta claves heredadas y pregunta. |
| C-EXP-03 | Autoguardar el proyecto mientras se trabaja | `flatcam:docs/features/project-io/flows.md:53`, `flatcam:docs/operations/config.md:51` | sin `autosave` en `src-tauri/` ni en `src/`; único escritor `src-tauri/src/lib.rs:1026` | ausente | Lo declara `01` con G-DOC-04, que cubre además el aviso antes de descartar; este documento no lo cuenta otra vez (T11, §7 C-4 de `06`) |
| C-EXP-04 | Exportar un Gerber desde una ventana | `flatcam:appHandlers/appIO.py:605,1715` | `src-tauri/Cargo.toml:28-36` (sin `cam-export`) | ausente | G-EXP-02 |
| C-EXP-05 | Exportar Gerber desde automatización | `flatcam:docs/features/scripting/README.md:92` | `cam-export/src/lib.rs:113`; observado `--format gerber` = 197 bytes | divergente | La doc de la CLI declara dos formatos y el código escribe cuatro (§3); además, el Gerber sale como regiones `G36`/`G37`, sin aperturas ni flashes (`cam-export/src/gerber.rs:12-20`), así que no re-emite el archivo original. G-EXP-14 |
| C-EXP-06 | Exportar un Excellon desde una ventana | `flatcam:appHandlers/appIO.py:560,1558` | `src-tauri/Cargo.toml:28-36` | ausente | G-EXP-02 |
| C-EXP-07 | Exportar Excellon (taladros y ranuras) desde automatización | `flatcam:docs/features/scripting/README.md:92` | `cam-export/src/excellon.rs:37`; observado `--format excellon` | divergente | La doc de la CLI declara dos formatos y el código escribe cuatro (§3). La escritura en sí es completa para lo que el modelo lleva: tabla por diámetro único, `G90`/`G05`, ranuras `M15`/`M16`. |
| C-EXP-08 | Exportar un DXF desde una ventana | `flatcam:appHandlers/appIO.py:650,1849` | `src-tauri/Cargo.toml:28-36` | ausente | G-EXP-02 |
| C-EXP-09 | Exportar DXF desde automatización | `flatcam:docs/features/scripting/README.md:92` | `cam-export/src/dxf.rs:59`; observado `--format dxf` | paridad | `LWPOLYLINE` con bulge, `$INSUNITS=4`; las capas con nombre que el lector alteraría se rechazan (`cam-export/src/dxf.rs:81`). |
| C-EXP-10 | Exportar la geometría a SVG desde una ventana | `flatcam:appHandlers/appIO.py:296,1418` | `src-tauri/Cargo.toml:28-36` | ausente | G-EXP-02 |
| C-EXP-11 | Exportar SVG desde automatización | `flatcam:docs/features/scripting/README.md:92` | `cam-export/src/svg.rs:96`; observado `--format svg` | paridad | Página en milímetros igual a los bounds; un documento sin geometría se rechaza (`cam-export/src/svg.rs:211`). La identidad de capa se pierde. |
| C-EXP-12 | Exportar la vista (encuadre en pantalla) a SVG o PNG | `flatcam:appHandlers/appIO.py:296,351` | sin escritor de vista: `cam-export` escribe geometría | ausente | G-EXP-03 (depende de T1) |
| C-EXP-13 | Imprimir el trabajo a PDF | `flatcam:appHandlers/appIO.py:1183-1416` | ninguna coincidencia de PDF como salida; `cam-ui/src/actions/mod.rs:176` sólo lo importa | ausente | G-EXP-04 |
| C-EXP-14 | Elegir el dialecto de la máquina de un catálogo por nombre | `flatcam:docs/glossary.md:232-244`, `flatcam:defaults.py:427-428` | `cam-post/src/lib.rs:46`, `:51`, `:56` | parcial | Tres incorporados y el resto por ruta de archivo; no hay catálogo ni selección por nombre. G-EXP-05 |
| C-EXP-15 | Añadir un post-procesador propio sin pasar la ruta en cada uso | `flatcam:appPreProcessor.py:148-160` | `src-tauri/src/program.rs:31-40` (la ruta la da el diálogo) | ausente | G-EXP-05 |
| C-EXP-16 | Escribir el programa G-code a un archivo desde la ventana | `flatcam:tclCommands/TclCommandWriteGCode.py:13-30` | `src-tauri/src/program.rs:96`; `src/lib/components/organisms/RibbonToolbar.svelte:239`; `cam-ui/src/shell/action.rs:375` | paridad | Escritura entera-o-nada (`src-tauri/src/program.rs:181`). |
| C-EXP-17 | Preámbulo y postámbulo arbitrarios al escribir el programa | `flatcam:tclCommands/TclCommandWriteGCode.py:26-30` | bloques `HEADER`/`FOOTER` del `.pp` (`cam-post/src/lib.rs:1-30`) | sustituido | Sin flag de texto libre: el texto viaja en el dialecto, no en la invocación. §5 D3. |
| C-EXP-18 | Obtener el programa como texto en la salida en vez de en un archivo | `flatcam:tclCommands/TclCommandExportGcode.py:19-26` | `cam-cli/src/commands/cutout.rs:551`; observado `--help` («Write the G-code to stdout») | paridad | Con `--post` y sin `--out` stdout lleva sólo el programa; el reporte va a stderr (`cam-cli/src/commands/cutout.rs:379`). |
| C-EXP-19 | Unir dos programas ya emitidos | `flatcam:tclCommands/TclCommandExportGcode.py:19-26` | `cam-cli/src/commands/cutout.rs:580` (una emisión, un documento) | sustituido | La unión es concatenación de archivos fuera de la herramienta; el `.pp` fija cabecera y pie. §5 D3. |
| C-EXP-20 | Consola interactiva de comandos | `flatcam:docs/features/scripting/README.md:26-54` | ningún REPL: el panel ejecuta un archivo (`cam-ui/src/script_panel.rs:1-27`) | fuera-de-alcance | D1: la consola Tcl no se replica; la capacidad que habilita se juzga en C-EXP-21 y C-EXP-22. |
| C-EXP-21 | Ejecutar un archivo de script contra el documento | `flatcam:appMain.py:7884-7949` | `cam-cli/src/script.rs:121`; observado en `--help` | sustituido | Un proceso, un documento, una transacción; el rechazo nombra línea y columna (`cam-cli/src/script.rs:20-28`). |
| C-EXP-22 | Ejecutar un script desde la aplicación de escritorio | `flatcam:docs/features/scripting/README.md:24`, `flatcam:appHandlers/appIO.py:997-1076` | `cam-ui/src/script_panel.rs:194` (shell egui) frente a `src-tauri/src/lib.rs:2281-2320` (host sin comando) | parcial | Sólo el shell egui lo tiene. G-EXP-06 |
| C-EXP-23 | Pasar parámetros a un script en la invocación | `flatcam:appMain.py:157-192,1440-1447` | `cam-cli/src/script.rs:121` (una sola ruta) | ausente | G-EXP-07 |
| C-EXP-24 | Variables, condicionales y bucles dentro de un script | `flatcam:docs/features/scripting/README.md:26-54` (intérprete Tcl) | `cam-cli/src/script.rs:1-13` (sin variables ni control de flujo) | ausente | G-EXP-08 |
| C-EXP-25 | Editar geometría desde un script (mirror, scale, skew, align, offset, join) | `flatcam:docs/features/scripting/README.md:93-96` | `cam-cli/src/script.rs:70-119` (siete comandos, ninguno de geometría) | fuera-de-alcance | S6: editar geometría es autoría y el visor no la lleva en ninguna superficie, tampoco desde un guion; `G-EXP-09` queda retirado. El lenguaje de `cam-cli` sigue con sus siete comandos (C-EXP-21). |
| C-EXP-26 | Importar y emitir dentro del mismo script | `flatcam:docs/features/scripting/README.md:90-92` | `cam-cli/src/script.rs:98` (`save` sí; `import`/`export`/`program` no) | parcial | G-EXP-10 |
| C-EXP-27 | Un fallo detiene el script y dice por qué | `flatcam:docs/features/scripting/flows.md:72-80` | `cam-cli/src/lib.rs:172-201`; `cam-cli/src/main.rs:12-13` | paridad | Camcraft añade código de proceso por clase de fallo; FlatCAM deja texto en el shell. |
| C-EXP-28 | Operar la herramienta completa sin GUI | `flatcam:docs/operations/config.md:135-151`, `flatcam:docs/architecture/c4-containers.md:148-156` | `cam-cli/src/main.rs:8-16` (binario sin ventana) | sustituido | El «headless» de FlatCAM construye la GUI igualmente; aquí no hay proceso gráfico. §5 D4. |
| C-EXP-29 | Persistir preferencias y recuperarlas al reabrir | `flatcam:docs/operations/config.md:30-94` | `src-tauri/src/lib.rs:100-118`, `src-tauri/src/lib.rs:124` | parcial | Dos claves (tema y último post) frente al diccionario completo de FlatCAM; el resto de números son flags por invocación. G-EXP-11 |
| C-EXP-30 | Intercambiar el archivo de preferencias entre instalaciones | `flatcam:docs/operations/config.md:106-108`, `flatcam:appHandlers/appIO.py:1483,1513` | no existe: `update_settings_impl` escribe sólo el archivo propio (`src-tauri/src/lib.rs:1065`) | ausente | G-EXP-12 |
| C-EXP-31 | Llevar las preferencias de la app dentro del proyecto y re-aplicarlas al abrir | `flatcam:docs/operations/config.md:96-104`, `flatcam:docs/features/project-io/flows.md:94-97` | el documento sólo lleva `postp` (`cam-model/src/lib.rs:616`) | sustituido | No hay opciones globales de mecanizado que transportar; lo del documento ya es del documento. §5 D5. |
| C-EXP-32 | Guardar idioma y geometría de ventana con el estado de escritorio | `flatcam:docs/operations/config.md:110-133` | sólo tema (`src-tauri/src/lib.rs:100-118`) | fuera-de-alcance | Idioma y geometría de ventana son de T1 (shell); el tema se verificó aquí porque su almacén es `settings.json`. |
| C-EXP-33 | Elegir el directorio de datos (modo portable) | `flatcam:docs/operations/config.md:135-151` | `cam-ui/src/tool_library/library.rs:9-12` frente a `src-tauri/src/lib.rs:2249` | parcial | El override mueve sólo los datos del shell egui. G-EXP-13 |
| C-EXP-34 | Recordar los proyectos recientes con un tope | `flatcam:docs/operations/config.md:57,162` | `src-tauri/src/lib.rs:38`, `:52` | paridad | Tope 10 en el host y 12 en el shell (`cam-ui/src/start_screen.rs:43`): dos listas. `lastOpened` se escribe vacío (`src-tauri/src/lib.rs:92`). |
| C-EXP-35 | Sobrevivir a un archivo de preferencias ilegible | `flatcam:docs/operations/config.md:85-89` | `src-tauri/src/lib.rs:124` | paridad | Default en vez de fallo; el archivo se reescribe en la siguiente escritura. |
| C-EXP-36 | Descubrir los comandos y su ayuda desde la herramienta | `flatcam:docs/features/scripting/README.md:24` | `cam-cli/src/lib.rs:57`; observado en `--help` | paridad | La ayuda de `parts` promete flags que su parser no acepta (§3 divergencias). |
| C-EXP-37 | Guardar un script dentro del proyecto, junto a los objetos | `flatcam:docs/features/project-io/data.md:68` (`kind` incluye `script` y `document`) | el script es un archivo con ruta: `cam-cli/src/script.rs:121`, `cam-ui/src/script_panel.rs:194` | sustituido | El `.cmc` no embebe scripts. No cuesta paridad: un job de CI ejecuta el archivo, y el documento guarda lo que el script produjo. §5 D1. |

## 5. Divergencias deliberadas

- **D1 — La consola Tcl no se replica.** Ningún binario de Camcraft abre un intérprete interactivo; el panel
  del shell ejecuta un archivo y muestra su salida (`cam-ui/src/script_panel.rs:1-27`). La capacidad que la
  consola habilita —operar sin el ratón, con guion y sin ventana— se juzga por lo que `cam-cli` ofrece
  (C-EXP-18, C-EXP-21, C-EXP-27, C-EXP-28). No es un gap: un REPL no aporta nada a un job de CI, y mantener un
  intérprete embebido obliga a un lenguaje de scripting propio que nadie pidió.
  Cuatro afinidades de FlatCAM quedan sin equivalente, y ninguna bloquea la paridad por sí sola: el REPL
  (C-EXP-20), las variables y el control de flujo (C-EXP-24), los parámetros de invocación (C-EXP-23) y el
  script como objeto del proyecto (C-EXP-37). Las dos primeras son del lenguaje Tcl, que no se replica; las
  otras dos son una diferencia de contenedor —archivo frente a objeto— y no de capacidad.
- **D2 — El post-procesador es dato, no código.** FlatCAM carga `.py` del usuario y ejecuta su lógica
  (`flatcam:appPreProcessor.py:148-160`); Camcraft parsea un dialecto declarativo de trece directivas y veinte
  bloques y lo valida antes de emitir (`cam-post/src/lib.rs:1-30`; `cam-cli/src/commands/postp.rs:5`). Se gana
  validación previa, determinismo y un post que no puede obrar sobre el proceso; se pierde la lógica
  condicional que un `.py` podía tener, que hoy sólo se recupera con una variante distinta del `.pp`. No es un
  gap, y el límite se nombra en el criterio de G-EXP-05.
- **D3 — No se inyecta texto arbitrario en el programa.** FlatCAM acepta `-preamble`/`-postamble`
  (`flatcam:tclCommands/TclCommandWriteGCode.py:26-30`); Camcraft pone ese texto en los bloques
  `HEADER`/`FOOTER` del
  dialecto. Es lo que sostiene la promesa de que el mismo documento produce los mismos bytes
  (`cam-export/src/lib.rs:1-16` y, para el G-code, `cam-post/src/lib.rs:15-17`). Un prefijo por
  invocación haría
  que dos corridas del mismo job no fueran comparables, y por eso C-EXP-17 y C-EXP-19 son `sustituido` y no
  gaps.
- **D4 — Sin GUI no es un modo, es otro binario.** El `--headless` de FlatCAM salta splash y ventana pero
  construye el `App` completo (`flatcam:docs/architecture/c4-containers.md:148-156`); Camcraft
  separa el producto
  headless en `cam-cli`, que no enlaza ninguna UI. La consecuencia deliberada: lo que sólo existe en
  la ventana
  no es verificable, y por eso la CLI es la superficie de prueba (`docs/features/cli-automation/README.md`).
- **D5 — El proyecto no transporta preferencias de la aplicación.** `.FlatPrj` guarda el diccionario de
  opciones y lo re-aplica (`flatcam:docs/operations/config.md:96-104`); `.cmc` guarda el documento
  (`cam-model/src/lib.rs:602`) y de la configuración sólo el nombre del post (`:616`). Camcraft casi no tiene
  preferencias de mecanizado que transportar (C-EXP-29), así que copiarlas al documento sería inventar el
  problema antes que la solución.
- **Ventajas de Camcraft que el registro no puntúa como gap** (y que conviene no perder en el roadmap): el
  export es reproducible byte a byte (`cam-export/src/lib.rs:1-16`), toda escritura es atómica
  (`cam-cli/src/commands/export.rs:101-119`, `cam-store/src/document.rs:176`), el fallo es un código
  de proceso
  (`cam-cli/src/main.rs:12-13`) y la biblioteca de herramientas es operable por consola
  (`cam-cli/src/commands/tools.rs:7`), cosa que la tabla de herramientas de FlatCAM no permite sin diálogo
  (`flatcam:docs/features/project-io/README.md:20-22`). El catálogo de herramientas en sí es de T3.

## 6. Gaps priorizables

| ID | Qué falta | Criterio de paridad verificable | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|---|
| G-EXP-02 | Alcanzar la exportación de intercambio desde la ventana | El diálogo de exportación del documento escribe `out.dxf` y `cam-cli export --format dxf` sobre el mismo `.cmc` produce los mismos bytes; con un documento que el formato no lleva, la ventana no escribe archivo y nombra el motivo | — | M | 5 (añade una dependencia al binario entregado) |
| G-EXP-03 | Exportar la vista a SVG o PNG | Guardar la vista produce un archivo que se abre fuera y cuyo encuadre coincide con la pantalla en el momento de guardar | T1 (visor) | S | 5 (añade una dependencia al binario entregado) |
| G-EXP-04 | Impresión y exportación a PDF | Imprimir a PDF un documento con dos objetos produce un PDF de dos páginas cuya geometría coincide con los bounds de cada objeto dentro de 0,1 mm | — | M | 5 (añade una dependencia al binario entregado) |
| G-EXP-05 | Catálogo de post-procesadores e instalación sin ruta | Un `.pp` copiado al directorio de datos de la app aparece en el selector sin escribir su ruta, el archivo elegido se valida con `parse_post` antes de usarse y un `.pp` inválido se rechaza nombrando el archivo y sin cambiar el post vigente | — | M | 2 (superficie de seguridad) |
| G-EXP-06 | Ejecutar scripts desde el host de escritorio | La ventana ejecuta un `.cam` sobre el documento abierto y muestra el mismo reporte y el mismo diagnóstico `line L:C` que `cam-cli script` sobre el mismo archivo y documento | — | M | 1 (escribe datos del usuario) |
| G-EXP-07 | Parámetros nombrados en la invocación de un script | `cam-cli script` acepta al menos un parámetro nombrado que el script lee, y una referencia a un parámetro no provisto falla con código 2 nombrando el parámetro | — | S | none |
| G-EXP-08 | Control de flujo en el lenguaje de script | Un script repite un bloque por cada fila de un archivo y el reporte nombra la iteración; el documento resultante es igual al de N invocaciones equivalentes | — | M | none |
| G-EXP-09 | **Retirado (S6):** editar geometría desde un guion es autoría, y S6 renunció a la autoría geométrica en todas las superficies. Su fundamento era la superficie de geometría que `G-GEO-02` ya no construye (`03` §6), y un guion que editara geometría habría sido una segunda puerta a lo mismo. | *(criterio original, conservado para la historia)* Un script aplica offset y join sobre una capa y el documento guardado difiere del inicial sólo en esa capa, según `validate` e `inspect` | — | retirado (S6) | — |
| G-EXP-10 | Import y emisión dentro del lenguaje de script | Un solo `cam-cli script` ejecuta import, isolate y export sobre el mismo documento y termina con el código del primer subcomando que falla, sin escribir el documento | — | M | none |
| G-EXP-11 | Defectos globales de mecanizado persistentes | Tras reiniciar, el diálogo de programa trae puestos el último diámetro, avance, plunge y husillo usados, y el valor escrito es el que `settings.json` guarda | — | S | 1 (escribe datos del usuario) |
| G-EXP-12 | Intercambio del archivo de preferencias | Exportar las preferencias a un archivo y reimportarlas en una instalación nueva reproduce los mismos valores sin editar JSON a mano, y un archivo inválido se rechaza sin cambiar los vigentes | — | S | 1 (escribe datos del usuario) |
| G-EXP-13 | Directorio de datos configurable en el host | Arrancar el host con un directorio de datos alternativo escribe allí `settings.json`, `recents.json` y `tools.sqlite` y ninguno en el directorio por defecto | — | S | none |
| G-EXP-14 | Gerber de salida con aperturas y flashes | Exportar al Gerber un documento importado de un archivo con tres aperturas y doce flashes produce un archivo cuyo texto declara tres `%ADD` y doce `D03`, y cuyas regiones, imageadas, coinciden con las del original dentro de 1e-3 mm | T2 (modelo de importación) | L | none |

El autoguardado no tiene gap propio en este documento. Lo declara `01` con `G-DOC-04`, que además cubre el
aviso antes de descartar el documento, y la fila C-EXP-03 apunta allí: hasta T11 este documento contaba
`G-EXP-01`, un subconjunto estricto de `G-DOC-04` —dos gaps para la misma capacidad— (§7 C-4 de `06`).
