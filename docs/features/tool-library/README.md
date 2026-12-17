---
title: Feature — biblioteca de herramientas
owner: TBD
sources:
  - src-tauri/crates/cam-store/src/tools.rs
  - src-tauri/crates/cam-store/src/tool_edit.rs
  - src-tauri/crates/cam-store/src/tool_file.rs
  - src-tauri/src/lib.rs
  - src/lib/components/organisms/ToolLibraryWindow.svelte
  - src/lib/components/organisms/ToolLibraryPanel.svelte
  - src/lib/components/organisms/ToolLibraryTree.svelte
  - src/lib/components/organisms/ToolLibraryDetail.svelte
  - src/lib/components/organisms/ToolLibraryPage.svelte
  - src/lib/components/organisms/ToolLibraryPreview.svelte
  - src/lib/components/organisms/toolLibrary.ts
  - src/lib/components/atoms/Select.svelte
  - src/lib/components/organisms/RibbonToolbar.svelte
  - src/lib/components/workbench/workbench.svelte.ts
  - src/routes/tool-library/+page.svelte
  - src/routes/+layout.svelte
verified: 0c19419
status: current
---

# Biblioteca de herramientas

La biblioteca SQLite de herramientas: geometría de la fresa, datos de corte por material y máquina, y
cómo un `Toolpath` se ata a una de ellas. Se abre como una capa modal de la biblioteca (`Tool library`)
dibujada encima de la página del banco de trabajo, no como una página de Preferencias: es un overlay
`position: fixed` con un `role="dialog"` propio (`ToolLibraryWindow.svelte:65`, `:215-224`), no una
ventana del sistema operativo ni un webview aparte —la única ventana que declara la capability es `main`
(`src-tauri/capabilities/default.json:5`)—.

Casos de uso, uno por línea:

- **Abrir la biblioteca** desde el comando `Tool library` de la cinta (grupo App, en la banda completa
  y en la fila mini colapsada) o desde la ruta `/tool-library`, que la abre y redirige a `/`
  (`RibbonToolbar.svelte:236`, `:320`; `workbench.svelte.ts:309 openToolLibrary`;
  `routes/tool-library/+page.svelte:6`). El componente se monta una sola vez en el layout raíz
  (`routes/+layout.svelte:24`) y solo dibuja algo mientras `workbenchState.toolLibraryOpen` es `true`
  (`ToolLibraryWindow.svelte:215`).
- **Ver la biblioteca** agrupada por tipo de herramienta, con su número y un resumen
  (`tool_library_tree`, `src-tauri/src/lib.rs:2743`; `tool_tree_impl`, `:2627`).
- **Filtrar** por el buscador de la barra de título (`⌘F` / `Ctrl+F`): el texto filtra nombre, número,
  el resumen de la fila, la etiqueta del grupo y el *slug* del tipo (`ToolLibraryPanel.svelte:183`,
  `ToolLibraryWindow.svelte:34`).
- **Ver una herramienta** con su geometría, sus avances y un dibujo de su zona de corte (`tool_detail`,
  `src-tauri/src/lib.rs:1661`; `ToolLibraryPreview.svelte:318`).
- **Editar** nombre, número, filos, tipo y los siete campos de geometría, y guardarlos
  (`tool_library_save`, `src-tauri/src/lib.rs:3096`).
- **Crear** una herramienta nueva (`tool_library_create`, `src-tauri/src/lib.rs:3104`).
- **Duplicar** la herramienta seleccionada (`tool_library_duplicate`, `src-tauri/src/lib.rs:3112`).
- **Importar** un archivo de biblioteca en JSON, **añadiendo** o **reemplazando** la biblioteca, y
  **exportarla** (`tool_library_import`, `src-tauri/src/lib.rs:3319`; `tool_library_import_peek`, `:3352`;
  `tool_library_export`, `src-tauri/src/lib.rs:3327`).
- **Listar los tipos** que el selector de tipo ofrece (`tool_kinds`, `src-tauri/src/lib.rs:2776`).

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    subgraph entry["Puntos de entrada"]
        ribbon["RibbonToolbar\n(comando Tool library)"]
        route["/tool-library\n(abre y redirige a /)"]
        store["workbench.svelte.ts\nopenToolLibrary()"]
    end
    subgraph ui["Contenedor Svelte"]
        window["ToolLibraryWindow"]
        panel["ToolLibraryPanel\n(dueño del borrador)"]
        page["ToolLibraryPage\n(riel, Tools, Detail, Preview)"]
        tree["ToolLibraryTree"]
        detail["ToolLibraryDetail"]
        preview["ToolLibraryPreview"]
    end
    subgraph host["Contenedor Tauri"]
        cmds["tool_library_tree · tool_detail · tool_kinds\ntool_library_save · _create · _duplicate\n_library_import · _import_peek · _export"]
        lock["TOOL_LIBRARY_WRITE (Mutex del proceso)"]
        read["read_tool_library: solo lectura"]
    end
    lib["cam-store: ToolLibrary, validate_tool, tool_file"]
    file[("tools.sqlite")]
    doc[("*.json")]
    ribbon --> store
    route --> store
    store --> window
    window --> panel
    panel --> page
    page --> tree
    page --> detail
    page --> preview
    panel --> cmds
    cmds --> lock
    lock --> read
    read --> lib
    cmds -->|"solo al escribir"| lib
    lib --> file
    lib --> doc
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `ToolLibraryWindow` | El modal de la biblioteca: con `workbenchState.toolLibraryOpen` en `true` dibuja un overlay `position: fixed` sobre la página y, dentro, un `<div role="dialog" aria-label="Tool library">` con barra de título propia (marca, contador de herramientas, búsqueda `⌘F`, cerrar), cuerpo con el panel y pie con la línea de error/aviso y `Close` / `Save changes`; `Escape` y el clic en el fondo lo cierran. No abre una ventana del sistema ni un webview: vive en la ventana `main` de Tauri, montado una vez en el layout raíz | `src/lib/components/organisms/ToolLibraryWindow.svelte` |
| `ToolLibraryPanel` | Único punto que habla con el backend: carga el árbol y los tipos, mantiene el borrador y el id seleccionado, y expone `save()` al modal. `source` inyectable para el catálogo de diseño; por defecto los comandos Tauri reales (`tauriSource`, `src/lib/components/organisms/ToolLibraryPanel.svelte:117`) | `src/lib/components/organisms/ToolLibraryPanel.svelte` |
| `ToolLibraryPage` | Disposición de cuatro pistas cuando recibe `rail` (`196px 292px minmax(0, 1fr) 264px`) y de tres cuando no (`260px minmax(0, 1fr) 220px`); solo presentación | `src/lib/components/organisms/ToolLibraryPage.svelte:88` |
| `ToolLibraryTree` / `Detail` / `Preview` | Organismos de presentación; no conocen comandos, reciben el *payload* y emiten ediciones por `onedit` | `src/lib/components/organisms/` |
| `toolLibrary.ts` | El contrato compartido del *payload*: `ToolDetail`, `ToolKindOption` y `ToolSaveRequest`, una sola declaración para panel, formulario y vista previa | `src/lib/components/organisms/toolLibrary.ts` |
| `ToolLibrary` | Abre y migra la base; dos constructores: lectura pura y escritura | `src-tauri/crates/cam-store/src/tools.rs:378` |
| `MIGRATIONS` | Escalera de esquema v1-v3, solo hacia adelante | `cam-store/src/tools.rs:39` |
| `ToolKind` | El vocabulario de siete tipos, con su código almacenado y su *slug* de archivo | `cam-store/src/tools.rs:173` |
| `validate_tool` | La única regla de qué es una herramienta escribible, con una frase por negativa | `cam-store/src/tool_edit.rs:157` |
| `check_kind_invariants` | Las reglas que dependen del tipo, verificadas sobre la herramienta final | `cam-store/src/tool_edit.rs:783` |

El esquema, las columnas y el diccionario de datos están en [data.md](data.md); los payloads de los
comandos, en [docs/api/tauri-ipc.md](../../api/tauri-ipc.md); sus códigos de error, en el
[catálogo de errores](../../operations/errors.md). La ruta del archivo y sus variables de entorno, en
[docs/operations/config.md](../../operations/config.md).

## El modal, el panel y la página

Son tres capas con una responsabilidad cada una:

- `ToolLibraryWindow` dibuja la capa modal y el marco —un `position: fixed` centrado sobre la página,
  no una ventana del sistema (`ToolLibraryWindow.svelte:65`, `:218`)— y no invoca ningún comando: guarda
  el borrador a través de `panel.save()` y solo cierra el modal si la respuesta no es `false`
  (`saveAndClose`, `ToolLibraryWindow.svelte:47`). El error o el aviso del panel se muestran en el pie, en
  una línea `aria-live` (`ToolLibraryWindow.svelte:279-283`), y también informa el contador de
  herramientas que publica el panel.
- `ToolLibraryPanel` es el dueño del borrador y el único que llama a `invoke` (`tauriSource`, `src/lib/components/organisms/ToolLibraryPanel.svelte:117`).
  Compone la página con cuatro pistas: riel `Library` (`All tools` y un grupo por tipo **presente en el
  árbol**, con su conteo — `kindOptions`, `src/lib/components/organisms/ToolLibraryPanel.svelte:173`), columna `Tools` con `+ New`, el detalle y la vista
  previa.
- `ToolLibraryPage` solo coloca: cabeceras `Library`, `Tools`, `Detail` y `Preview`, la insignia `Valid`
  (`src/lib/components/organisms/ToolLibraryPage.svelte:237`), la insignia `Unsaved` cuando el borrador tiene cambios (`src/lib/components/organisms/ToolLibraryPage.svelte:240`) y la fila de acciones
  `Duplicate` / `Import…` / `Export…` / `Replace…` (`src/lib/components/organisms/ToolLibraryPage.svelte:196`). Cada acción se deshabilita cuando el panel
  no le pasa el *callback* correspondiente, y `Duplicate` además cuando no hay selección.

El estado de la lectura distingue «cargado y vacío» de «no se pudo leer»: `treeLoaded` solo pasa a
`true` tras una lectura que respondió, y una lectura fallida deja la columna `Tools` con
`The tool library could not be read.` en vez de un estado vacío (`ToolLibraryPanel.svelte:253`, `:595`).
Una recarga fallida de una biblioteca ya cargada conserva las filas que ya tenía.

## El modal y el detalle que muestra

Las secciones del detalle siguen el esquema real del store (`ToolGeometry` / `CuttingData`), no campos
inventados (`ToolLibraryDetail.svelte`):

- **Identification**: nombre y número de herramienta.
- **Geometry**: tipo, diámetro, filos, longitud de corte, caña (*shank*), longitud total, ángulo
  incluido, diámetro plano y radio de punta.
- **Cutting data**: husillo, avance de corte, avance de *plunge* y *stepover* en mm.

Qué es editable y qué no lo decide el contrato, no una preferencia de la interfaz:

- Son editables el nombre, el número, los filos, el tipo y los siete campos de geometría: diámetro,
  longitud de corte, caña, longitud total, ángulo incluido, diámetro plano y radio de punta
  (`ToolLibraryDetail.svelte:218-397`). Cada edición llega al panel como un parche de una sola clave
  (`onedit`) y se queda en el borrador: nada se escribe hasta `Save changes`.
- El tipo se edita con un `<select>` nativo estilizado (`Select.svelte`) alimentado por `tool_kinds`;
  si ese comando no respondió, el tipo se muestra como fila de solo lectura en vez de ofrecer un
  selector vacío (`ToolLibraryDetail.svelte:248-263`).
- Los campos de **Cutting data** son de solo lectura (`ToolLibraryDetail.svelte:401`): `ToolSaveRequest`
  no acepta claves de avance, así que la interfaz no ofrece una edición que el backend rechazaría. Un
  valor que la biblioteca no tiene se dibuja con el guion de la aplicación (`—`), nunca con un cero.

El *stepover* se expresa en milímetros (el valor real del store), no como porcentaje: el backend publica
`stepoverPercent` como `null` por diseño, porque el modelo guarda una longitud y no una fracción del
diámetro (`tool_detail_of`, `src-tauri/src/lib.rs:2700`).

## La vista previa y su silueta por tipo

`ToolLibraryPreview` dibuja el mango con el color de texto atenuado del tema y la zona de corte con el
color de corte (`shankShape` / `cuttingShape`, `ToolLibraryPreview.svelte:609-610`), con una sola escala
derivada de la longitud de corte real del registro (`CUT_UNITS`, `src/lib/components/organisms/ToolLibraryPreview.svelte:53`), y elige la silueta de la zona de
corte por el `kind` que publica `tool_detail` (`silhouetteOf`, `src/lib/components/organisms/ToolLibraryPreview.svelte:318`):

| `kind` | Silueta | Cuándo cae al cuerpo recto |
|---|---|---|
| `v-bit`, `engraving` | Cono al ángulo incluido, con el diámetro plano como punta; se trunca en el fondo de la zona si el cono es más alto que la longitud de corte | sin ángulo incluido, sin diámetro plano, o plano ≥ diámetro |
| `drill` | Punta al ángulo incluido (sin plano) | sin ángulo incluido |
| `ball-nose` | Cuerpo al diámetro publicado con semiesfera del radio de punta; si la bola es más alta que la zona, se recorta a la tapa que la zona muestra (radio real, no una bola menor) | sin diámetro |
| `corner-radius` | Extremo recto con las esquinas redondeadas al radio de punta | sin radio de punta |
| `flat-end-mill`, `isolation-mill` | Cuerpo recto al diámetro real | — |

Lo que el *payload* no trae no se inventa: la etiqueta accesible del dibujo dice qué se dibujó y qué
faltó (`drawingLabel`, `src/lib/components/organisms/ToolLibraryPreview.svelte:560`). Un `Typical use` solo existe para `flat-end-mill`; los demás tipos leen
el guion (`TYPICAL_USE`, `src/lib/components/organisms/ToolLibraryPreview.svelte:62`).

## Acciones del detalle

Las cuatro acciones viven en el panel, porque es el único componente que invoca comandos:

- **Duplicar** copia la herramienta seleccionada con un id y un número frescos que decide el host, y el
  nombre de la copia es el original más `" (copy)"` (`duplicate_tool`, `cam-store/src/tool_edit.rs:978`).
  La copia pasa a ser la selección y el árbol se relee (`ToolLibraryPanel.svelte:313`).
- **Importar…** abre un diálogo de archivo JSON y llama a `tool_library_import` con `mode: 'add'`. El
  store descarta como duplicadas las herramientas que colisionan por id, nombre (recortado y sin
  distinguir mayúsculas) o número (`is_duplicate_import`, `cam-store/src/tool_edit.rs:1007`), y el panel
  informa `Imported N tools, skipped M.`.
- **Reemplazar…** primero pregunta el contenido del archivo sin escribirlo (`tool_library_import_peek`
  devuelve `count` y `fingerprint`), pide confirmación con un `ask` de `@tauri-apps/plugin-dialog`
  (`ToolLibraryPanel.svelte:155`) y luego importa con `mode: 'replace'` y `expectedFingerprint`. El host
  rechaza el archivo si cambió desde la confirmación
  (`tool_import_changed_since_confirm`, `src-tauri/src/lib.rs:3241`). Tras reemplazar, la selección se
  limpia porque puede apuntar a una herramienta que ya no existe (`ToolLibraryPanel.svelte:379`).
- **Exportar…** pide una ruta con el nombre por defecto `tool-library.json`, llama a
  `tool_library_export` y avisa cuántas herramientas escribió (`ToolLibraryPanel.svelte:390`).

## Qué no existe a propósito

El modal solo dibuja lo que respalda un comando. Siguen sin existir: **borrar** una herramienta (el
store tiene `remove_tool`, `cam-store/src/tool_edit.rs:313`, pero ningún comando lo expone — la lista de
`invoke_handler`, `src-tauri/src/lib.rs:3572`, no lo registra), el panel `Used by`, el selector de fuente
de biblioteca y la edición de los avances o de `spindle_dir`.

Tampoco hay confirmación al cerrar: `Close`, `Escape` y el clic en el fondo cierran el modal
(`ToolLibraryWindow.svelte:34-45`, `:221`) y el borrador sin guardar se descarta con el desmontaje del
panel.

## Lectura y escritura son dos caminos distintos

- **Leer** usa `ToolLibrary::open_read_only` (`cam-store/src/tools.rs:592`): conexión SQLite en modo
  solo lectura, sin crear directorio, sin crear archivo y **sin migrar**. Se niega, nombrando el
  motivo, si el archivo está en modo WAL o si tiene un `-wal` al lado, porque leerlo crearía sus
  acompañantes (`-shm`, `-wal`) y una lectura nunca escribe. Un archivo que no existe no es error: es
  la biblioteca vacía (`read_tool_library`, `src-tauri/src/lib.rs:2513`).
- **Escribir** usa `ToolLibrary::open` (`cam-store/src/tools.rs:550`): crea el archivo si falta y
  aplica todas las migraciones pendientes. Es el único lugar del host donde una herramienta puede
  crear o migrar la biblioteca (`open_tool_library_for_write`, `src-tauri/src/lib.rs:2802`).

Una consecuencia deliberada: una biblioteca de un build anterior **se rechaza** al leerla en vez de
repararse en silencio. Quien la posee la migra al escribirla.

## El cerrojo de escritura

Un `Mutex` estático del proceso cubre el ciclo completo leer-modificar-escribir
(`TOOL_LIBRARY_WRITE`, `src-tauri/src/lib.rs:2100`; `with_tool_library_write`, `:2477`). No es
redundante con la transacción del store: la lectura va por una conexión aparte que ninguna transacción
de escritura abarca, así que sin el cerrojo dos guardados podrían partir de la misma instantánea y uno
devolvería los valores viejos de los campos que no editó. Un cerrojo envenenado no se limpia: se
responde `tool_library_write_poisoned` y no se escribe (`lock_or_refuse`, `src-tauri/src/lib.rs:2452`).

Los cuatro comandos que escriben lo toman: guardar, crear, duplicar e importar en cualquiera de sus dos
modos. Leer el árbol, leer el detalle, listar tipos, exportar y leer la cabecera de un archivo de
importación no lo toman, porque no escriben.

## La ventana de tolerancia y el destino

La ficha guarda dos campos propios del tramo 4 (O22), los dos en `tool_geometry` y los dos
opcionales:

- `tol_min`/`tol_max` (`cam-store/src/tools.rs:388`, `:390`), la ventana de tolerancia del
  diámetro, en mm. Cada límite, si está, es finito y `>= 0`, y la ventana no puede estar
  invertida: `tol_min > tol_max` se rechaza con su propia frase (`TolMinNegative`,
  `TolMaxNegative`, `TolWindowInverted`; `cam-store/src/tool_edit.rs:73-77`, reglas en
  `cam-store/src/tool_edit.rs:238-257`). Las dos columnas son de la migración 4
  (`cam-store/src/tools.rs:126-134`) y el
  archivo de biblioteca las lleva y las repone, así que exportar e importar reproduce la
  ventana (`cam-store/src/tool_file.rs:116-118`, `:200-201`, `:228-229`).
- `destination` (`cam-store/src/tools.rs:393`), el destino de un conjunto cerrado:
  `ToolDestination` (`cam-store/src/tools.rs:288`) son las seis operaciones que este build
  calcula — `Isolation`, `NonCopperClear`, `Cutout`, `Paint`, `Drilling`, `Panelize`
  (`cam-store/src/tools.rs:305`) — y nada más. Es opcional: ausente es «sin destino», y una
  herramienta sin destino se informa como tal, nunca archivada bajo un valor por defecto
  silencioso (`cam-store/src/tools.rs:282-286`). La biblioteca se lee ya ordenada por destino,
  con las sin-destino al final (`ToolLibrary::tools`, `cam-store/src/tools.rs:942-957`), y el
  archivo de biblioteca lleva el destino como su *slug*, que el import
  decodifica y uno que este build no conoce se rechaza por nombre
  (`tool_import_unknown_destination`, `src-tauri/src/lib.rs:3215`).

## Cómo se ata una herramienta a un toolpath

El `Toolpath` guarda `tool_id` (la identidad estable de la geometría en la biblioteca) y
`tool_number` (`cam-model/src/lib.rs:809-814`). Al generar el programa:

- si hay `tool_id`, es la atadura autoritativa; un id que la biblioteca no tiene es
  `UnknownTool` (`cam-app/src/generate.rs:362-365`);
- si no lo hay, se busca por número; un número que nadie lleva es una negativa, y un número que llevan
  varias herramientas también, porque elegir una sería adivinar (`cam-app/src/generate.rs:262-286`);
- sin biblioteca no se genera nada: `NoToolLibrary` (`cam-app/src/generate.rs:339`).

La huella que la generación barre sale de `ToolShape`
(`cam-move/src/lib.rs:124`), que cubre los siete `ToolKind` (O22, S1): fresa plana, grabado y
aislamiento son el cilindro; la nariz esférica es `BallNose`, la semiesfera de radio `diameter/2`
(`cam-move/src/lib.rs:139`); el radio de esquina es `CornerRadius`, el fondo plano con su filete
hasta el radio completo (`cam-move/src/lib.rs:147`); la V y el taladro son el cono (`VBit`). El
mapeo es `tool_shape` (`cam-app/src/generate.rs:1005`), nunca una adivinanza: un kind cuya fila no
lleva el dato que su forma necesita —el ángulo de la V o el radio de esquina— se rechaza
nombrando el kind y el campo que falta (`ToolShapeIncomplete`, `cam-app/src/generate.rs:231`),
porque tratarlo como cilindro barrería una huella que nadie midió.

## Archivos opcionales de esta carpeta

- [data.md](data.md): sí, es obligatorio aquí — el esquema sale de las migraciones.
- [flows.md](flows.md): sí, guardar, crear, duplicar e importar tienen un ciclo crítico con cerrojo y
  negativas propias.
- `states.md`: **no**. Una herramienta no tiene ciclo de vida: no hay columna de estado ni transición
  alguna; una fila existe o no existe, y «guardar» es una escritura idempotente sobre las mismas tres
  filas (`write_tool`, `cam-store/src/tool_edit.rs:384`). Un `stateDiagram-v2` sería inventado.

## Open questions

- Owner de este documento: `TBD (owner: TBD)`; lo mismo para `data.md` y `flows.md` de esta carpeta.

## Ver también

[Data](data.md) · [Flows](flows.md) · [cam-authoring](../cam-authoring/README.md) ·
[document-workspace](../document-workspace/README.md) · IPC en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md)
