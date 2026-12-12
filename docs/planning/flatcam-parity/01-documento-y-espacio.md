---
page-id: 36
title: "Documento, shell y simulación: FlatCAM vs Camcraft"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Documento, shell y simulación: FlatCAM vs Camcraft

Responde qué capacidades de FlatCAM en el shell, el ciclo de vida del documento, las capas, el visor
2D/3D y la simulación existen hoy en Camcraft, verificadas contra su código en `730f398`, y qué
distancia queda como gaps priorizables (`G-DOC-*`). No compara importación de fabricación, geometría,
operaciones CAM ni exportación/CLI: esas cuatro viven en `02`–`05` de este set.

## 1. Alcance y fuentes

**Qué cubre este documento.** Arranque y ventana; preferencias, recientes y diagnóstico de fallos;
ciclo de vida del documento (nuevo/abrir/guardar/autoguardado/cierre, contenedor, formato de proyecto);
presentación de capas y del modelo de objetos; visor 2D y 3D; simulación y reproducción del mecanizado.

**Qué queda fuera, y dónde se compara.**

| Fuera | Dónde |
|---|---|
| Gerber/Excellon, detección de roles, ensamblado de board | `02-importacion-de-fabricacion.md` |
| Edición de geometría, primitivas, booleanos, biblioteca de herramientas | `03-geometria-y-autoria.md` |
| Operaciones de mecanizado, `CNCJob`, post-procesadores, orden de trabajo | `04-toolpaths-y-cncjob.md` |
| Formato de exportación (G-code, SVG, DXF, PDF), CLI y scripting (la consola Tcl de FlatCAM se compara allí) | `05-exportacion-y-automatizacion.md` |

**Fuentes leídas.**

| Fuente | Qué se leyó |
|---|---|
| FlatCAM `docs/architecture/` | `c4-context.md`, `c4-containers.md` completos; `nfr.md` (proceso, concurrencia, log) |
| FlatCAM `docs/features/app-shell/` | `README.md`, `data.md`, `flows.md`, `states.md` completos |
| FlatCAM `docs/features/project-io/` | `README.md`, `data.md`, `flows.md`, `states.md` completos |
| FlatCAM `docs/operations/config.md` | las cuatro superficies de configuración (defaults, `QSettings`, `configuration.txt`, rutas de datos) |
| FlatCAM `docs/glossary.md` | entradas de *project*, *object*, *obj_options*, *autosave*, *workspace canvas* |
| FlatCAM fuente | sólo para desambiguar una afirmación de sus documentos: `appMain.py` (opciones de lienzo y ruta de `draw_workspace`) |
| Camcraft `docs/architecture/` | `c4-context.md`, `c4-containers.md`, `nfr.md` |
| Camcraft `docs/features/document-workspace/`, `docs/features/simulation-preview/` | `README.md`, `data.md`, `flows.md`, `states.md` (sólo como afirmaciones a verificar) |
| Camcraft `docs/api/tauri-ipc.md` | comandos de documento y estado de CAM |
| Camcraft código | `src-tauri/src/lib.rs`, `src-tauri/src/board_geometry.rs`, `crates/cam-app`, `cam-store`, `cam-model`, `cam-view`, `cam-sim`, `cam-ui`, `cam-desktop`, `src/lib/**`, `src/routes/**` |

**Dos convenciones que usa la tabla del §4.**

- Los tokens clasifican **la capacidad de FlatCAM** frente a Camcraft: `paridad` (existe y cumple lo
  mismo), `parcial` (existe ángulo o parte, no la capacidad entera), `ausente` (no hay código que la
  haga), `divergente` (los documentos de Camcraft dicen una cosa y el código otra), `sustituido`
  (Camcraft la cubre por otro mecanismo, decisión D1/D3 del set), `fuera-de-alcance` (rechazada a
  propósito por D1 o por una decisión de `GAPS_CAMCRAFT.md`). Una capacidad que existe **sólo** en el
  shell egui heredado se marca `parcial`, y la nota dice dónde vive.
- Las citas a FlatCAM llevan el prefijo `flatcam:` (`flatcam:docs/architecture/c4-context.md:20`, por
  ejemplo): lo que sigue al prefijo es la ruta relativa a la raíz de su repositorio,
  `/home/th3g3ntl3man/Code/flatcam`, con la línea, el rango `N-M` o la lista `N,M` detrás. Se
  comprueban a mano abriendo esa ruta en ese checkout, y el gate de citas de este repositorio no las
  juzga porque sólo lee rutas de este árbol y una ruta con esquema no lo es. Las citas a Camcraft son
  `path:line` normales.

## 2. Capacidades de FlatCAM en este dominio

### 2.1 Shell de la aplicación

Un solo proceso de escritorio, sin servidor ni identidad (`flatcam:docs/architecture/c4-context.md:20`).
El arranque tiene fases ordenadas: comprobación de versión de Python, elección del directorio de datos,
`sys.excepthook`, `QApplication` con estilo y fuente leídos de `QSettings`, y `App.__init__` con once
pasos de montaje (`flatcam:docs/features/app-shell/flows.md:46`). El QSettings guarda además geometría
de ventana y estado de la GUI entre ejecuciones —`saved_gui_state`, `maximized_gui`,
`window_geometry`, `splitter_left`, `layout`— (`flatcam:docs/operations/config.md:124`). La GUI es
splash, menús, árbol de proyecto, notebook, dock del shell, vista de actividad y cambio de layout
(`flatcam:docs/architecture/c4-containers.md:99`), con `global_layout` por defecto `compact`
(`flatcam:docs/features/app-shell/data.md:70`).

Las preferencias son un diccionario plano versionado (`factory_defaults`) que se escribe como
`current_defaults_<version>.FlatConfig` y se migra cuando cambia la versión
(`flatcam:docs/features/app-shell/data.md:88`). La apariencia y el lienzo oscuro piden reinicio
(`flatcam:docs/operations/config.md:119`), y el idioma se resuelve con gettext sobre `locale/`
(`flatcam:docs/features/app-shell/README.md:75`). Hay bandeja del sistema
(`flatcam:docs/architecture/c4-context.md:70`) y modo headless por archivo de configuración o
`--headless=` (`flatcam:docs/operations/config.md:147`).

Lo lento no bloquea: hay un registro de actividad visible para cada operación larga
(`flatcam:docs/architecture/c4-containers.md:112`), hilos de trabajo con barrera de baja prioridad
(`flatcam:docs/architecture/nfr.md:34`) y un pool de procesos para teselar el lienzo
(`flatcam:docs/architecture/c4-containers.md:111`). Los recientes son dos listas con tope de 10
(`flatcam:docs/operations/config.md:57`). Un fallo no capturado escribe la traza en `log.txt` y muestra
un diálogo crítico con Quit/Return (`flatcam:docs/features/app-shell/flows.md:56`), sin rotación de log
(`flatcam:docs/architecture/nfr.md:45`). El cierre es una secuencia de diez pasos que persiste
preferencias y estado de ventana (`flatcam:docs/features/app-shell/states.md:50`). La consola Tcl vive
en el mismo proceso y ejecuta `tclCommands/` (`flatcam:docs/architecture/c4-containers.md:108`).

### 2.2 Ciclo de vida del documento

Un proyecto es una lista de objetos tipados más un diccionario de opciones de aplicación:
`AppIO.save_project()` escribe `objs` (cada `obj.to_dict()`), `options` y `version`
(`flatcam:docs/features/project-io/README.md:76`), con extensión `.FlatPrj` y escritura comprimida
LZMA cuando `global_save_compressed` está activo (`flatcam:docs/operations/config.md:49`). El estado del
documento es una bandera `should_we_save` que se
pone al añadir o cambiar objetos (`flatcam:docs/features/project-io/states.md:40`); no hay modelo formal
de documento. `on_file_new_project()` vacía el proyecto, y abrir puede reemplazarlo o importar sus
opciones (`flatcam:docs/features/project-io/README.md:79`).

Abrir prueba JSON plano y, si falla el parseo, LZMA (`flatcam:docs/features/project-io/data.md:86`); los
proyectos viejos se detectan por claves `cnc_tools`/`apertures` y piden confirmación antes de cargar
(`flatcam:docs/features/project-io/data.md:82`). El guardado pasa por `worker_task`, y su fallo deja
`save_in_progress` en falso sin tocar el archivo anterior (`flatcam:docs/features/project-io/flows.md:51`).
El autoguardado es un temporizador que reusa el guardado manual y se bloquea mientras se abre o se
guarda (`flatcam:docs/features/project-io/states.md:42`). El ciclo de vida no tiene transición de
deshacer: va de `unsaved_new` a `modified`, `saved` y `loading`, y de vuelta
(`flatcam:docs/features/project-io/states.md:18-30`).

### 2.3 Capas y presentación del modelo de objetos

La colección son objetos tipados —Gerber, Excellon, Geometry, CNCJob, Script, Document— guardados en el
árbol del proyecto (`flatcam:docs/architecture/c4-containers.md:102`). El nombre vive en
`obj_options.name`, con las colisiones resueltas al añadir (`flatcam:docs/features/project-io/data.md:70`),
y `obj_options` lleva además las banderas de ploteo por objeto (`flatcam:docs/glossary.md:209`). El
lienzo es quien resuelve hover y selección, con colecciones de formas separadas para hover, selección y
herramienta (`flatcam:docs/architecture/c4-containers.md:126`). Cada tipo tiene su editor propio:
Gerber, Excellon, Geometry y G-code con sub-plugins (`flatcam:docs/architecture/c4-containers.md:105`).

### 2.4 Visor 2D/3D

El motor gráfico es una preferencia: VisPy con `global_graphic_engine` en `'3D'` por defecto, o el
lienzo matplotlib heredado en `'2D'` (`flatcam:docs/operations/config.md:45`), y el lienzo hace
paneo/zoom/hover/selección (`flatcam:docs/architecture/c4-containers.md:100`). La rejilla y el
snap son preferencias con defecto 0,1 mm y 0,05 mm (`flatcam:docs/features/app-shell/data.md:71`, `:72`), y
"workspace" es además la página de trabajo opcional, con tamaño y orientación
(`flatcam:docs/glossary.md:327`), que el lienzo dibuja con `draw_workspace`
(`flatcam:appMain.py:4296`). Las unidades de trabajo y su precisión son preferencias
(`flatcam:docs/operations/config.md:43`), y las lecturas del lienzo —HUD, ejes, fuente— también
(`flatcam:appMain.py:1803`, `flatcam:docs/operations/config.md:123`). El teselado de las formas corre en
el pool de procesos para no bloquear el redibujo (`flatcam:docs/architecture/nfr.md:39`).

### 2.5 Simulación y vista del mecanizado

FlatCAM **no simula remoción de material**: ninguna página de `docs/` describe una simulación, ni un
campo de alturas, ni reproducción de programa (`flatcam:docs/architecture/c4-containers.md:100` es todo
lo que hay sobre el lienzo, y no menciona simulación). Lo que sí tiene es el trabajo mecanizado dibujado
en el lienzo 3D: el `PlotCanvas3d` de VisPy, seleccionable por preferencia
(`flatcam:docs/operations/config.md:45`).

## 3. Estado de Camcraft, verificado contra código

### 3.1 Ventana y shell

Hay **dos shells** en el árbol, y sólo uno es el producto. El host Tauri arranca el proceso
(`src-tauri/src/main.rs:5`), monta un `RuntimeState` con `AppState`, ruta, directorio de datos, recientes
y ajustes (`src-tauri/src/lib.rs:2237`), registra tres plugins —log, opener, dialog—
(`src-tauri/src/lib.rs:2262`) y una ventana en `tauri.conf.json`
(`src-tauri/tauri.conf.json:13`). El shell egui (`cam-desktop`) existe, con pantalla de inicio y
recientes propios (`src-tauri/crates/cam-ui/src/view3d/mod.rs:199` es su preview 3D;
`src-tauri/crates/cam-desktop/src/main.rs:1` describe ese binario), y la documentación de arquitectura lo
declara heredado y sin trabajo nuevo, mientras la documentación de features describe la simulación como
capacidad suya: la tensión está en el §3.7.

Lo que la ventana Tauri publica hacia la interfaz son 36 comandos IPC
(`src-tauri/src/lib.rs:2281`). Para este dominio: `document_status`, `new_document`, `open_document`,
`open_board_sources`, `save_document`, `list_recents`, `get_settings`, `update_settings`,
`board_geometry`, `cam_context`, `layer_set_visible` y `cam_output`. No hay comandos de deshacer, de
rehacer, de renombrar capa, ni de estado de ventana.

Las preferencias son dos campos: `theme` y `postProcessorPath` (`src-tauri/src/lib.rs:100`), sin
etiqueta de versión ni migración, persistidas en `settings.json` bajo el directorio de datos
(`src-tauri/src/lib.rs:133`). El tema se aplica como `data-theme` con preferencia
`dark`/`light`/`system` (`src/lib/ds/theme.ts:13`). No hay i18n: las cadenas visibles están escritas en
inglés en el componente (`src/lib/components/organisms/BoardEmptyState.svelte:104`). No hay bandeja ni
segundo plano: los únicos plugins registrados son los tres de arriba. El registro es
`tauri-plugin-log` a nivel `Info` sin destinos propios (`src-tauri/src/lib.rs:2263`); no hay diálogo de
error ni camino que muestre un fallo fatal al operador.

El trabajo no sale del hilo de la interfaz: `board_geometry` recalcula la geometría del documento en
cada lectura, bajo el cerrojo del estado (`src-tauri/src/lib.rs:289`), y el lienzo la rasteriza en la
página (`src/lib/components/organisms/BoardCanvas.svelte:199`). El progreso de una importación no se
publica: el comando es síncrono (`src-tauri/src/lib.rs:1106`) y el parseo ocurre dentro de él. La
interfaz conoce estados de carga de datos de panel (`src/lib/components/workbench/workbench.svelte.ts:147`),
no progreso de operación.

Los recientes sí están completos: `recents.json` con tope 10 (`src-tauri/src/lib.rs:38`), recorte al
leer, al escribir y al insertar (`src-tauri/src/lib.rs:80`), escritura con `.tmp` + `rename`, y lista en
el estado vacío del visor (`src/lib/components/organisms/BoardEmptyState.svelte:117`). `lastOpened` se
escribe siempre vacío (`src-tauri/src/lib.rs:92`) y la fila lo pinta igual.

### 3.2 Ciclo de vida del documento

`AppState` es la única fuente de verdad en memoria: documento, cámara, selección, historial de
instantáneas y bandera `dirty` (`src-tauri/crates/cam-app/src/lib.rs:113`). La ruta del archivo **no**
está ahí: vive en `RuntimeState` (`src-tauri/src/lib.rs:148`).

- **Nuevo.** `new_document_impl` sustituye el documento por el tablero por defecto y borra la ruta
  (`src-tauri/src/lib.rs:935`), y está registrado en IPC, pero ninguna pantalla lo invoca: el `New` del
  ribbon pide la carpeta de fabricación y llama `open_board_sources`
  (`src/routes/workbench/+page.svelte:177`).
- **Abrir.** `open_document_impl` carga con `cam_store::document::load_document`, instala el documento
  con `replace_document` —que vacía historial y selección— y registra el reciente
  (`src-tauri/src/lib.rs:946`). El diálogo filtra por `.cmc` (`src/routes/workbench/+page.svelte:72`).
- **Guardar.** `save_document_impl` usa la ruta dada o la del documento, valida y escribe con un
  temporal y `rename`, y marca guardado (`src-tauri/src/lib.rs:1026`; la escritura atómica es
  `src-tauri/crates/cam-store/src/document.rs:90`).
- **Contenedor.** Un `.cmc` es un ZIP con `document.json` (`src-tauri/crates/cam-store/src/document.rs:13`),
  siempre `Deflated` y sin opción de compresión (`src-tauri/crates/cam-store/src/document.rs:106`), con
  etiqueta de esquema `camcraft/document@1` que se valida al leer y al escribir
  (`src-tauri/crates/cam-model/src/lib.rs:27`).
- **Modificado.** `execute_with_outcome` apila una instantánea y pone `dirty`
  (`src-tauri/crates/cam-app/src/lib.rs:207`); `mark_saved` lo baja
  (`src-tauri/crates/cam-app/src/lib.rs:189`). El estado se publica en `DocumentStatusDto.dirty`
  (`src-tauri/src/lib.rs:160`) y la barra de estado escribe *Unsaved changes*
  (`src/lib/components/workbench/workbench.svelte.ts:265`). Ningún camino de la pantalla lee `dirty`
  antes de sustituir el documento: abrir, importar y volver no preguntan.
- **Deshacer.** El historial existe y está probado: `MAX_HISTORY = 128` instantáneas completas
  (`src-tauri/crates/cam-app/src/lib.rs:39`), `undo`/`redo` (`src-tauri/crates/cam-app/src/lib.rs:218`) y
  contador de descartes (`src-tauri/crates/cam-app/src/lib.rs:258`). `GeometryEditDto` publica
  `canUndo`/`canRedo` (`src-tauri/src/lib.rs:560-569`), pero no hay comando `undo`/`redo` registrado
  (`src-tauri/src/lib.rs:2281`), así que la ventana no puede deshacer. El shell egui sí: mapea
  `Ctrl+Z` y `Ctrl+Shift+Z` (`src-tauri/crates/cam-ui/src/shell/input.rs:324`).
- **Autoguardado.** No existe: guardar sólo ocurre cuando la persona lo pide
  (`src-tauri/src/lib.rs:1026`), y no hay temporizador ni opción en `SettingsDto`
  (`src-tauri/src/lib.rs:100`).
- **Cierre.** El host no registra ningún gancho de salida: `run()` monta plugins y el
  `invoke_handler` y no observa el evento `ExitRequested` de Tauri (`src-tauri/src/lib.rs:2237`).

### 3.3 Capas y presentación del modelo de objetos

`cam_context` publica una descripción por capa —`id`, `effectiveName`, `role`, `side`, `visible`,
`entityCount`, `authorableOperations`, `provenance`— (`src-tauri/src/lib.rs:203`) y el tablero con sus
dimensiones y *setup* (`src-tauri/src/lib.rs:227`). El modelo guarda `name`, `role`, `side`, `color` y
`visible` por capa (`src-tauri/crates/cam-model/src/lib.rs:291`), con `effective_name` cayendo al id
(`src-tauri/crates/cam-model/src/lib.rs:319`). El `Browser` agrupa las capas por rol, separa fuentes de
toolpaths en dos pestañas y deja plegar secciones
(`src/lib/components/workbench/workbench.svelte.ts:33`).

La visibilidad es un booleano del documento y un paso de historial: `layer_set_visible`
(`src-tauri/src/lib.rs:1274`), etiquetado *change layer visibility*
(`src-tauri/crates/cam-app/src/command.rs:505`), con una capa desconocida rechazada sin escribir. El
nombre **no** es editable: no hay comando que lo cambie, y el error `DuplicateLayerName` que el modelo
puede producir no es alcanzable desde la interfaz
(`src-tauri/crates/cam-model/src/lib.rs:1343` es el validador que lo emite).

El lienzo no resuelve hover ni selección: sus únicos gestos son arrastrar para panear, rueda para zoom y
salir para borrar el cursor (`src/lib/components/organisms/BoardCanvas.svelte:391`). La selección que
existe es de panel. El único editor por objeto es el inspector de toolpaths
(`src/lib/components/organisms/OperationInspector.svelte:1`); una capa no tiene formulario de
propiedades.

### 3.4 Vista 2D

`board_geometry` publica `cam-board-geometry@1` en milímetros, con todas las capas del documento
—incluidas las vacías— y contornos, taladros y ranuras ya aplanados a 0,01 mm de tolerancia de cuerda
(`src-tauri/src/board_geometry.rs:87`, `:19`). El lienzo dibuja fondo `#121821`
(`src/lib/components/organisms/BoardCanvas.svelte:205`), rejilla menor de 1 mm y mayor de una década,
omitidas por debajo de 4 px (`src/lib/components/organisms/boardView.ts:63`), ejes del origen
(`src/lib/components/organisms/BoardCanvas.svelte:173`) y salta las capas ocultas. El encaje deja 24 px
de margen y la escala queda entre 0,05 y 500 px/mm (`src/lib/components/organisms/boardView.ts:80`).
El HUD muestra el cursor en mm y el zoom en px/mm, o una raya cuando no hay dato
(`src/lib/components/organisms/ViewportHud.svelte:50`), y la barra de estado repite X/Y/Z
(`src/lib/components/organisms/StatusBar.svelte:47-49`).

Dos límites fijos: las unidades son milímetros en el payload y en la barra de estado, que escribe
literalmente `mm · Grid 1 mm · GRBL` (`src/lib/components/organisms/StatusBar.svelte:51`), y no hay
página de trabajo ni snapping: no existe la noción en el payload ni en los ajustes.

### 3.5 Vista 3D y simulación

La ventana Tauri **no** enlaza `cam-view` ni `cam-sim` (`src-tauri/Cargo.toml:29`) y su comando de
estado contesta `NotAvailableInBuild` para simulación y export (`src-tauri/src/lib.rs:892`). La cadena
3D completa vive en `cam-view`/`cam-sim`/`cam-ui`: una cámara perspectiva pura
(`src-tauri/crates/cam-view/src/camera3d.rs:82`), una escena 2D con picking y snapping
(`src-tauri/crates/cam-view/src/pick.rs:25`), un campo de alturas que barre un `MoveStream`
(`src-tauri/crates/cam-sim/src/heightfield.rs:26`) y un panel que lo reproduce
(`src-tauri/crates/cam-ui/src/view3d/mod.rs:199`). El preview de escritorio se construye con avances,
penetración y husillo constantes y un diámetro por defecto cuando la herramienta no resuelve
(`src-tauri/crates/cam-ui/src/view3d/program.rs:10`), simula con celda de 0,5 mm y descarta el
`Removal` del barrido, midiendo *gouge* contra el corte declarado más profundo
(`src-tauri/crates/cam-ui/src/view3d/shell.rs:533`).

### 3.6 Simulación: qué no hay

No hay reproducción ni campo de alturas en la ventana del producto; no hay reporte de choques en la
interfaz (el `Crash` del barrido existe en el crate y el preview no lo muestra); no hay objetivo
geométrico por operación. Nada de esto tiene contrapartida en FlatCAM, que tampoco simula (§2.5), así
que no genera gap de paridad: se registra en §5.

### 3.7 Divergencias doc↔código

1. **Entradas desconocidas del `.cmc`: el documento promete conservarlas y el camino de la aplicación
   las borra.** `docs/features/document-workspace/data.md:43` dice que una entrada que este build no
   interpreta se carga en `DocumentFile::extras` y "se reescribe byte a byte", y el comentario del
   propio módulo afirma que así un ciclo de carga/guardado nunca pierde datos en silencio
   (`src-tauri/crates/cam-store/src/document.rs:17-19`). Es cierto de `DocumentFile::load`/`to_bytes`, pero
   el host usa las funciones libres: `load_document` descarta los extras
   (`src-tauri/crates/cam-store/src/document.rs:171`) y `save_document` escribe un mapa de extras vacío
   (`src-tauri/crates/cam-store/src/document.rs:156`). Ningún llamador de producción usa `DocumentFile`
   —sólo el test `unknown_archive_entries_survive_a_load_and_save_cycle`
   (`src-tauri/crates/cam-store/tests/document.rs:142-160`)—, así que abrir y guardar un `.cmc` con entradas
   extra las elimina. Se convierte en `G-DOC-10`.
2. **Qué contenedor es el producto.** `docs/architecture/c4-containers.md:55` declara el shell egui
   "heredado, deprecated, no recibe trabajo nuevo", mientras `docs/features/simulation-preview/README.md`
   y `docs/planning/GAPS_CAMCRAFT.md:398` tratan `cam-ui` como la interfaz con el preview 3D integrado.
   El código no resuelve la disputa: la capacidad 3D/simulación existe **sólo** ahí
   (`src-tauri/crates/cam-ui/src/view3d/mod.rs:199`) y el host del producto la declara ausente
   (`src-tauri/src/lib.rs:892`). Decide el estado de C-DOC-29 y C-DOC-34, y queda como riesgo del
   roadmap.
3. **Citas desplazadas en los documentos de este dominio.** Varias citas de Camcraft apuntan a líneas
   que ya no llevan lo que la frase dice: `docs/features/document-workspace/states.md:113` cita
   `src-tauri/src/lib.rs:2184-2219` para la lista de comandos, que hoy empieza en
   `src-tauri/src/lib.rs:2281`; `docs/features/document-workspace/states.md:92` cita
   `src-tauri/src/lib.rs:1191-1198` para `layer_set_visible`, que hoy es
   `src-tauri/src/lib.rs:1274`; `docs/features/document-workspace/README.md:48` cita
   `workbench.svelte.ts:285` para `clearProject`, que hoy es
   `src/lib/components/workbench/workbench.svelte.ts:297`. Es deriva de número de línea, no de
   comportamiento: las tres afirmaciones siguen siendo verdaderas. Se registra y no se corrige aquí
   (este documento no edita otros documentos).
4. **La extensión del diálogo del shell egui no es la del contenedor.** El filtro del diálogo del
   binario egui es `c2d` (`src-tauri/crates/cam-desktop/src/main.rs:283`), mientras el contenedor que el
   árbol escribe y lee es `.cmc` y el resto de esa misma interfaz lo llama `.cmc`
   (`src-tauri/crates/cam-ui/src/shell/mod.rs:658`). Un `.cmc` no aparece en el filtro de ese diálogo.

## 4. Registro de capacidades

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-DOC-01 | Arrancar como aplicación de escritorio de un solo proceso y una sola ventana, sin servidor ni multiusuario | `flatcam:docs/architecture/c4-context.md:20` | `src-tauri/src/main.rs:5`, `src-tauri/src/lib.rs:2237`, `src-tauri/tauri.conf.json:13` | paridad | El host Tauri es el producto; el segundo shell está en C-DOC-29 |
| C-DOC-02 | Restaurar geometría y estado de la ventana entre ejecuciones | `flatcam:docs/operations/config.md:124` | `src-tauri/Cargo.toml:20-36` (sin plugin de estado de ventana), `src-tauri/src/lib.rs:2237` | ausente | La ventana abre con el tamaño del manifiesto en cada arranque |
| C-DOC-03 | Preferencias persistentes en archivo versionado, con migración entre versiones | `flatcam:docs/features/app-shell/data.md:88` | `src-tauri/src/lib.rs:100` (dos campos), `src-tauri/src/lib.rs:133` (escritura) | parcial | Hay archivo y escritura atómica; no hay etiqueta de versión ni migración |
| C-DOC-04 | Apariencia claro/oscuro/auto y lienzo oscuro, aplicados al reiniciar | `flatcam:docs/operations/config.md:119` | `src/lib/ds/theme.ts:13`, `src/lib/components/organisms/BoardCanvas.svelte:205` | parcial | Preferencia `dark`/`light`/`system` aplicada en caliente; el lienzo es siempre oscuro y no se elige |
| C-DOC-05 | Idioma de la interfaz con catálogo de traducciones y selector | `flatcam:docs/features/app-shell/README.md:75` | `src/lib/components/organisms/BoardEmptyState.svelte:104` (literales en inglés) | ausente | Sin gettext, sin archivos de locale, sin selector |
| C-DOC-06 | Ejecutar sin ventana desde la línea de comandos | `flatcam:docs/operations/config.md:147` | `src-tauri/crates/cam-cli/src/lib.rs:1` | sustituido | `cam-cli` cubre el caso; el detalle y sus códigos de salida están en `05` |
| C-DOC-07 | Bandeja del sistema y ejecución en segundo plano | `flatcam:docs/architecture/c4-context.md:70` | `src-tauri/src/lib.rs:2262` (sólo log, opener, dialog) | fuera-de-alcance | Presentación Qt rechazada por D1: no hay trabajo en segundo plano que atender |
| C-DOC-08 | Árbol de proyecto con docks, pestañas y cambio de layout | `flatcam:docs/architecture/c4-containers.md:99` | `src/lib/components/workbench/workbench.svelte.ts:33`, `:351` | parcial | Hay browser con secciones plegables y pestañas fijas; no hay docks ni layouts |
| C-DOC-09 | Vista de actividad con una entrada por operación larga | `flatcam:docs/architecture/c4-containers.md:112` | `src/lib/components/workbench/workbench.svelte.ts:147` (estados de carga de panel) | ausente | Sin registro de operaciones ni progreso |
| C-DOC-10 | Lista de proyectos recientes con tope | `flatcam:docs/operations/config.md:57` | `src-tauri/src/lib.rs:38`, `src-tauri/src/lib.rs:80`, `src/lib/components/organisms/BoardEmptyState.svelte:117` | paridad | Tope 10, recorte en lectura y escritura, `.tmp` + `rename`; `lastOpened` se escribe vacío |
| C-DOC-11 | Lista de archivos recientes sueltos (`recent.json`) | `flatcam:docs/operations/config.md:162` | `src/routes/workbench/+page.svelte:72` (sólo `.cmc`) | fuera-de-alcance | Camcraft abre proyectos, no archivos; su entrada es la carpeta de fabricación (`02`) |
| C-DOC-12 | Diagnóstico de fallos: log persistente y diálogo de error crítico | `flatcam:docs/features/app-shell/flows.md:56` | `src-tauri/src/lib.rs:2263` (nivel `Info`, sin destinos ni diálogo) | parcial | Hay log del plugin; no hay presentación del fallo ni ruta de reporte |
| C-DOC-13 | Consola de comandos embebida en la ventana | `flatcam:docs/architecture/c4-containers.md:108` | `src-tauri/crates/cam-cli/src/lib.rs:1` | sustituido | D1: la consola Tcl no se replica; el equivalente es `cam-cli script`, comparado en `05` |
| C-DOC-14 | Crear un proyecto nuevo vacío y empezar a añadir objetos | `flatcam:docs/features/project-io/README.md:79` | `src-tauri/src/lib.rs:935` (existe y está registrado), `src/routes/workbench/+page.svelte:177` (nadie lo invoca) | parcial | El comando existe y no tiene consumidor: `New` importa una carpeta |
| C-DOC-15 | Abrir un proyecto guardado y recuperar sus objetos con su estado | `flatcam:docs/features/project-io/flows.md:96` | `src-tauri/src/lib.rs:946`, `src-tauri/crates/cam-store/src/document.rs:171` | paridad | Capas, entidades, toolpaths, board y `postp` vuelven; ver §3.7.1 para los extras |
| C-DOC-16 | Recuperar los parámetros guardados con el proyecto | `flatcam:docs/operations/config.md:101` | `src-tauri/crates/cam-model/src/lib.rs:602` | parcial | El documento guarda stock y `postp`; no hay diccionario de opciones del proyecto que importar |
| C-DOC-17 | Guardar y guardar como, con verificación de la escritura | `flatcam:docs/features/project-io/flows.md:51` | `src-tauri/src/lib.rs:1026`, `src-tauri/crates/cam-store/src/document.rs:90` | paridad | Valida antes de escribir y escribe con temporal + `rename` |
| C-DOC-18 | Guardar comprimido con nivel de compresión configurable | `flatcam:docs/operations/config.md:50` | `src-tauri/crates/cam-store/src/document.rs:106` | sustituido | Contenedor propio (D3): ZIP `Deflated` siempre, sin nivel elegible |
| C-DOC-19 | Leer el proyecto `.FlatPrj` de FlatCAM (JSON plano o LZMA) | `flatcam:docs/features/project-io/data.md:86` | `src-tauri/crates/cam-model/src/lib.rs:27` (esquema propio), `src-tauri/crates/cam-store/tests/document.rs:280` | fuera-de-alcance | Diferido por D6 de `GAPS_CAMCRAFT.md`; el flujo de migración es importar la carpeta |
| C-DOC-20 | Autoguardado temporizado, bloqueado mientras se abre o se guarda | `flatcam:docs/features/project-io/states.md:42` | `src-tauri/src/lib.rs:100` (sin opción), `src-tauri/src/lib.rs:1026` (sólo a petición) | ausente | Sin temporizador, sin banderas de bloqueo |
| C-DOC-21 | Bandera de cambios sin guardar, publicada a la interfaz | `flatcam:docs/features/project-io/states.md:40` | `src-tauri/crates/cam-app/src/lib.rs:184`, `src-tauri/src/lib.rs:160`, `src/lib/components/workbench/workbench.svelte.ts:265` | paridad | Publicada y visible; ningún camino la consulta antes de sustituir el documento |
| C-DOC-22 | Detectar un proyecto de otra versión y migrarlo o confirmarlo | `flatcam:docs/features/project-io/data.md:82` | `src-tauri/crates/cam-model/src/lib.rs:1343`, `src-tauri/crates/cam-store/tests/document.rs:280` | sustituido | Política de D3: un esquema distinto se rechaza nombrando ambos; no hay migrador ni confirmación |
| C-DOC-23 | Cierre ordenado que persiste preferencias y estado de la ventana | `flatcam:docs/features/app-shell/states.md:50` | `src-tauri/src/lib.rs:2237` (sin gancho de salida) | ausente | Cerrar la ventana descarta el documento modificado sin escribir nada |
| C-DOC-24 | Colección de objetos tipados en árbol, con nombre editable | `flatcam:docs/architecture/c4-containers.md:102` | `src-tauri/src/lib.rs:203`, `src-tauri/crates/cam-model/src/lib.rs:319`, `src-tauri/src/lib.rs:2281` (sin comando de renombrado) | parcial | Se listan y agrupan por rol; el nombre no se puede cambiar desde la ventana |
| C-DOC-25 | Visibilidad por objeto, persistida con el proyecto | `flatcam:docs/glossary.md:209` | `src-tauri/crates/cam-model/src/lib.rs:291-305`, `src-tauri/src/lib.rs:1274` | paridad | `Layer.visible` es estado del documento y su cambio es un paso de historial |
| C-DOC-26 | Hover y selección de objetos sobre el lienzo | `flatcam:docs/architecture/c4-containers.md:126` | `src/lib/components/organisms/BoardCanvas.svelte:391` (sólo paneo y zoom) | ausente | La selección existe en los paneles; el lienzo no tiene picking (sí lo tiene `cam-view`, en el shell egui) |
| C-DOC-27 | Editor propio por tipo de objeto (propiedades, herramientas, geometría) | `flatcam:docs/architecture/c4-containers.md:105` | `src/lib/components/organisms/OperationInspector.svelte:1` | parcial | Hay inspector de toolpaths; una capa no tiene formulario de propiedades |
| C-DOC-28 | Lienzo 2D con paneo, zoom y encaje al tablero | `flatcam:docs/architecture/c4-containers.md:100` | `src/lib/components/organisms/boardView.ts:80`, `:135`, `:153` | paridad | Un `Path2D` por capa; encaje con 24 px y escala 0,05–500 px/mm |
| C-DOC-29 | Elegir motor de lienzo 2D/3D por preferencia, con repliegue al 2D | `flatcam:docs/operations/config.md:45` | `src-tauri/Cargo.toml:29`, `src-tauri/crates/cam-ui/src/view3d/mod.rs:199` | parcial | El 3D sólo existe en el shell egui; el host del producto no enlaza `cam-view` ni `cam-sim` |
| C-DOC-30 | Rejilla, ejes, página de trabajo y snapping configurables | `flatcam:docs/features/app-shell/data.md:71`, `flatcam:docs/glossary.md:327` | `src/lib/components/organisms/boardView.ts:63`, `src/lib/components/organisms/BoardCanvas.svelte:173`, `src-tauri/src/lib.rs:100` | parcial | Rejilla de 1 mm y ejes dibujados; sin snapping, sin página y sin claves de ajuste |
| C-DOC-31 | Unidades de trabajo mm/pulgada y precisión decimal | `flatcam:docs/operations/config.md:43` | `src-tauri/src/board_geometry.rs:107`, `src/lib/components/organisms/StatusBar.svelte:51` | ausente | Milímetros fijos en payload, HUD y barra de estado |
| C-DOC-32 | Lectura de coordenadas del cursor y de la escala del lienzo | `flatcam:docs/operations/config.md:123` | `src/lib/components/organisms/ViewportHud.svelte:50`, `src/lib/components/organisms/StatusBar.svelte:47-49` | paridad | Cursor y zoom en el HUD; X/Y/Z en la barra, con raya cuando no hay dato |
| C-DOC-33 | Redibujar y teselar sin bloquear la interfaz | `flatcam:docs/architecture/nfr.md:39` | `src-tauri/src/lib.rs:289`, `src/lib/components/organisms/BoardCanvas.svelte:199` | ausente | La geometría se recalcula en cada lectura bajo el cerrojo y se pinta en la página |
| C-DOC-34 | Ver el trabajo mecanizado en 3D sobre el tablero | `flatcam:docs/architecture/c4-containers.md:100` | `src-tauri/src/lib.rs:892`, `src-tauri/crates/cam-ui/src/view3d/mod.rs:199` | parcial | Existe en el shell egui con campo de alturas y reproducción; el host responde `NotAvailableInBuild` |

## 5. Divergencias deliberadas

Lo que Camcraft decide hacer distinto a propósito, y por qué no es un gap.

- **No se replica la presentación Qt (D1).** Bandeja del sistema (C-DOC-07), docks y cambio de layout
  (C-DOC-08) y consola Tcl embebida (C-DOC-13) son presentación del shell Qt. Lo que esas piezas
  habilitan se compara por capacidad: el scripting queda cubierto por `cam-cli` (documento `05`) y la
  organización del proyecto por el browser de secciones plegables.
- **Contenedor propio en lugar de `.FlatPrj` (D3, D6).** Camcraft escribe ZIP `Deflated` con
  `document.json` y esquema `camcraft/document@1`, y no descomprime LZMA. Leer `.FlatPrj` está diferido
  por decisión, así que C-DOC-18 y C-DOC-19 no son trabajo pendiente por omisión sino alcance cerrado.
  La contrapartida aceptada: la política de esquema es rechazar, no migrar (C-DOC-22), y el flujo de
  migración es importar la carpeta de fabricación.
- **La carpeta de fabricación es el punto de partida.** FlatCAM crea un proyecto vacío y luego importa;
  Camcraft trata la carpeta como el documento (`src/routes/workbench/+page.svelte:177`). Por eso el
  comando de documento vacío quedó sin consumidor: es una decisión de flujo, no un olvido, pero deja
  C-DOC-14 en `parcial` porque un tablero sin archivos de origen sigue sin camino en la ventana.
- **Preferencias de aplicación separadas del documento.** FlatCAM guarda el diccionario entero de
  opciones dentro del proyecto y puede importarlo al abrir; Camcraft distingue `settings.json` (de la
  aplicación) del documento (que lleva stock y `postp`). La separación es deliberada y deja C-DOC-16 en
  `parcial`: no hay opciones de proyecto que viajen con el archivo.
- **Camcraft supera a FlatCAM en tres puntos, y no son gaps.** El historial de deshacer por
  instantáneas con tope 128 (`src-tauri/crates/cam-app/src/lib.rs:39`) no tiene contrapartida en
  FlatCAM, que no documenta deshacer en ninguna página de `project-io` ni de `app-shell`. La simulación
  de remoción con campo de alturas, desvíos *gouge/uncut* y reproducción con velocidad
  (`src-tauri/crates/cam-ui/src/view3d/mod.rs:199`) tampoco: FlatCAM no simula (§2.5). Y el picking con
  caja de selección y snapping de `cam-view` (`src-tauri/crates/cam-view/src/pick.rs:25`) es más de lo
  que FlatCAM documenta. Lo que sí es deuda interna, y no paridad: deshacer y picking existen en el
  código pero no en la ventana del producto (C-DOC-26 y §3.2).

## 6. Gaps priorizables

Cada gap cierra al menos una fila del §4 y su criterio se puede comprobar sin juicio de valor. `Tamaño`
es S/M/L; `Riesgo` nombra un ítem de riesgo por tamaño de tarea —el que usan los registros de `odd/`:
1 escribe datos persistidos del usuario (`odd/tasks/015-shell-save-document.md:46`), 2 es superficie de
seguridad (`odd/tasks/016-shell-tools-ref.md:37`), 3 cambia salida que un consumidor existente usa
(`odd/tasks/013-raster-far-edge-pass.md:37`)— o `none`.

| ID | Qué falta | Criterio de paridad verificable | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|---|
| G-DOC-01 | Estado de ventana y preferencias que sobrevivan al cierre (C-DOC-02, C-DOC-03, C-DOC-23) | Cerrar la ventana y relanzar la app restaura tamaño, posición y tema; el archivo de preferencias lleva una etiqueta de versión y una desconocida se rechaza con código propio en vez de ignorarse. Test: un `settings.json` con `version: 99` hace que `get_settings` responda el código de versión y la UI arranca con los valores por defecto | — | S | 1 |
| G-DOC-02 | Trabajo largo con progreso y sin bloquear la interfaz (C-DOC-09, C-DOC-33) | Importar `fixtures/corpus/kicad-2l-simple` desde la ventana no bloquea el hilo de UI: durante la importación, `document_status` responde antes de que el comando de importación termine y la barra de estado muestra un progreso que cambia al menos una vez | — | L | none |
| G-DOC-03 | Proyecto nuevo vacío alcanzable desde la ventana (C-DOC-14) | Un comando de la ventana instala un documento sin capas ni toolpaths con un stock de dimensiones positivas; después, `document_status` da `dirty: false`, `path: null`, `layerCount: 0` y `board_geometry` da `layers: []` con `bounds: null` | — | S | none |
| G-DOC-04 | Autoguardado y aviso antes de descartar (C-DOC-20, C-DOC-21) | Con `dirty: true`, `open_document`, `open_board_sources` y el nuevo documento vacío no sustituyen el documento sin una respuesta explícita; con autoguardado activo, un documento con ruta se escribe en disco sin intervención y un fallo de escritura no trunca el archivo previo | G-DOC-03 | M | 1 |
| G-DOC-05 | Hover y selección sobre el lienzo 2D (C-DOC-26) | Un clic sobre un contorno selecciona su capa y su entidad, la fila correspondiente del browser queda seleccionada y un clic en vacío limpia la selección; un test de `boardView` sobre una coordenada conocida devuelve el id esperado y otro sobre el hueco devuelve ninguno | — | M | none |
| G-DOC-06 | Identidad de capa editable (C-DOC-24) | Un comando de renombrado cambia `Layer.name` como paso de historial; `cam_context` devuelve el `effectiveName` nuevo, renombrar a un nombre repetido devuelve `DuplicateLayerName` y no escribe nada, y un deshacer restaura el nombre anterior | — | S | none |
| G-DOC-07 | Propiedades y herramientas por capa en la ventana (C-DOC-27) | Seleccionar una capa en el browser abre un formulario con al menos `role`, `side`, `color` y `visible` leídos de `cam_context`, y cada campo escribible tiene su comando con su test de rechazo | G-DOC-06 | M | none |
| G-DOC-08 | Rejilla, snapping y página de trabajo configurables (C-DOC-30) | Los ajustes declaran `gridX`, `gridY`, `snapMax` y `workspace`; con `gridX: 0.5` la rejilla menor mide 0,5 mm en un test de `gridStep` y con `snapMax: 0.05` un punto a 0,03 mm de la rejilla se ajusta mientras uno a 0,07 mm no; con `workspace: "A4"` el lienzo dibuja el rectángulo de la página | G-DOC-01 | M | none |
| G-DOC-09 | Unidades de trabajo configurables (C-DOC-31) | Con `units: "in"` y `unitsPrecision: 3`, el HUD y la barra de estado muestran pulgadas con tres decimales mientras `board_geometry` sigue publicando milímetros; `get_settings` devuelve el valor escrito y un valor fuera de `mm`/`in` se rechaza con código propio | G-DOC-01 | M | none |
| G-DOC-10 | El `.cmc` conserva las entradas que este build no interpreta (C-DOC-15, §3.7.1) | Abrir un `.cmc`, añadirle una entrada extra al ZIP, abrirlo y guardarlo desde la ventana conserva esa entrada byte a byte; el test parte de un archivo con `assets/logo.png` y compara los bytes después del ciclo completo por los comandos IPC | — | S | 1 |
| G-DOC-11 | Vista 3D del mecanizado en la ventana del producto (C-DOC-29, C-DOC-34) | La ventana Tauri enlaza `cam-view` y `cam-sim` y publica un comando que devuelve la malla de la superficie simulada del documento abierto; con un documento de `fixtures/` la malla tiene más de cero triángulos y `cam_output` deja de responder `NotAvailableInBuild` para simulación | `04` (stream de movimiento), G-DOC-02 | L | none |
| G-DOC-12 | Fallo visible y reportable (C-DOC-12) | Un pánico provocado en un comando deja una entrada con el mensaje en el archivo de log bajo el directorio de datos, y la ventana muestra el texto del error con la ruta del log; ambos se comprueban en un test que provoca el pánico y lee el archivo | — | S | none |
| G-DOC-13 | Idioma de la interfaz (C-DOC-05) | Con `language: "es"` los textos del estado vacío, el HUD y la barra de estado salen en español, y un catálogo ausente deja la interfaz en inglés sin error; el test cambia la preferencia y compara el título del estado vacío | G-DOC-01 | M | none |
