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
  - src/lib/components/organisms/RibbonToolbar.svelte
  - src/lib/components/workbench/workbench.svelte.ts
  - src/routes/tool-library/+page.svelte
  - src/routes/+layout.svelte
verified: 53974f4
status: current
---

# Biblioteca de herramientas

La biblioteca SQLite de herramientas: geometría de la fresa, datos de corte por material y máquina, y
cómo un `Toolpath` se ata a una de ellas. Se abre en su propia ventana de primer nivel (`Tool library`),
no como una página de Preferencias.

Casos de uso, uno por línea:

- **Abrir la biblioteca** desde el comando `Tool library` de la cinta (grupo App, en la banda completa
  y en la fila mini colapsada) o desde la ruta `/tool-library`, que la abre y redirige a `/`
  (`RibbonToolbar.svelte`, `workbench.svelte.ts:openToolLibrary`, `routes/tool-library/+page.svelte`).
- **Ver la biblioteca** agrupada por tipo de herramienta, con su número y un resumen
  (`tool_library_tree`, `src-tauri/src/lib.rs:1588`).
- **Ver una herramienta** con su geometría y sus avances (`tool_detail`,
  `src-tauri/src/lib.rs:1593`).
- **Editar** nombre, número y número de filos y guardarlos (`tool_library_save`,
  `src-tauri/src/lib.rs:1793`).
- **Crear** una herramienta nueva (`tool_library_create`, `src-tauri/src/lib.rs:1801`).
- **Exportar e importar un archivo de biblioteca** en JSON (`cam_store::tool_file`), que hoy solo usa
  la interfaz antigua `cam-ui` (`cam-ui/src/tool_library/shell.rs:153`, `:194`): el host Tauri no
  expone esos dos comandos.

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
        panel["ToolLibraryPanel"]
        page["ToolLibraryPage\n(riel de tipos, lista, detalle, vista previa)"]
        tree["ToolLibraryTree"]
        detail["ToolLibraryDetail"]
        preview["ToolLibraryPreview"]
    end
    subgraph host["Contenedor Tauri"]
        cmds["tool_library_tree · tool_detail · tool_library_save · tool_library_create"]
        lock["TOOL_LIBRARY_WRITE (Mutex del proceso)"]
        read["read_tool_library: solo lectura"]
    end
    lib["cam-store: ToolLibrary, migraciones, validate_tool"]
    file[("tools.sqlite")]
    ribbon --> store
    route --> store
    store --> window
    window --> panel
    panel --> page
    page --> tree
    page --> detail
    page --> preview
    panel --> cmds
    cmds --> lock --> read
    read --> lib
    cmds -->|"solo al escribir"| lib
    lib --> file
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `ToolLibraryWindow` | Ventana de primer nivel: barra de título (marca, contador, búsqueda `⌘F`, cerrar), pie (`Close` / `Save changes`) y montaje del panel; abre/cierra por el estado del workbench | `src/lib/components/organisms/ToolLibraryWindow.svelte` |
| `ToolLibraryPanel` | Único punto de la ventana que habla con el backend; mantiene el borrador y llama a `save()` | `src/lib/components/organisms/ToolLibraryPanel.svelte` |
| `ToolLibraryPage` | Disposición de cuatro pistas (riel de tipos, lista agrupada, detalle, vista previa); solo presentación | `src/lib/components/organisms/ToolLibraryPage.svelte` |
| `ToolLibraryTree` / `Detail` / `Preview` | Organismos de presentación; no conocen comandos, reciben el payload | `src/lib/components/organisms/` |
| `ToolLibrary` | Abre y migra la base; dos constructores: lectura pura y escritura | `src-tauri/crates/cam-store/src/tools.rs:456` |
| `MIGRATIONS` | Escalera de esquema v1-v3, solo hacia adelante | `cam-store/src/tools.rs:39-127` |
| `ToolKind` | El vocabulario de siete tipos, con su código almacenado y su *slug* de archivo | `cam-store/src/tools.rs:148` |
| `validate_tool` | La única regla de qué es una herramienta escribible, con una frase por negativa | `cam-store/src/tool_edit.rs:148` |

El esquema, las columnas y el diccionario de datos están en [data.md](data.md); los payloads de los
comandos, en [docs/api/tauri-ipc.md](../../api/tauri-ipc.md); sus códigos de error, en el
[catálogo de errores](../../operations/errors.md). La ruta del archivo y sus variables de entorno, en
[docs/operations/config.md](../../operations/config.md).

## La ventana y el detalle que muestra

La ventana hospeda `ToolLibraryPanel`, que sigue siendo el dueño del borrador y de las llamadas al
backend, y compone `ToolLibraryPage` con cuatro pistas: riel de tipos (`All tools` y un grupo por tipo
con su conteo), lista agrupada por tipo con `+ New tool`, detalle y vista previa.

Las secciones del detalle siguen el esquema real del store (`ToolGeometry` / `CuttingData`), no campos
inventados:

- **Identification**: nombre y número de herramienta.
- **Geometry**: tipo, diámetro, filos, longitud de corte, caña, longitud total y, cuando existen,
  ángulo incluido y diámetro plano.
- **Cutting data**: husillo, avance de corte, avance de plunge y *stepover* en mm.

El *stepover* se expresa en milímetros (el valor real del store), no como porcentaje.

## Qué no existe a propósito

La ventana solo dibuja lo que respalda un comando. No hay importar/exportar biblioteca, borrar
herramienta, duplicar herramienta, selector de fuente de biblioteca ni panel `Used by`, porque no hay
comando Tauri que los respalde. La importación/exportación JSON de la biblioteca existe solo en la
interfaz antigua `cam-ui` (ver arriba); esa brecha se mantiene explícita en vez de documentar funciones
que la aplicación no tiene.

## Lectura y escritura son dos caminos distintos

- **Leer** usa `ToolLibrary::open_read_only` (`cam-store/src/tools.rs:500`): conexión SQLite en modo
  solo lectura, sin crear directorio, sin crear archivo y **sin migrar**. Se niega, nombrando el
  motivo, si el archivo está en modo WAL o si tiene un `-wal` al lado, porque leerlo crearía sus
  acompañantes (`-shm`, `-wal`) y una lectura nunca escribe. Un archivo que no existe no es error: es
  la biblioteca vacía (`read_tool_library`, `src-tauri/src/lib.rs:1361`).
- **Escribir** usa `ToolLibrary::open` (`cam-store/src/tools.rs:458`): crea el archivo si falta y
  aplica todas las migraciones pendientes. Es el único lugar del host donde una herramienta puede
  crear o migrar la biblioteca (`open_tool_library_for_write`, `src-tauri/src/lib.rs:1620`).

Una consecuencia deliberada: una biblioteca de un build anterior **se rechaza** al leerla en vez de
repararse en silencio. Quien la posee la migra al escribirla.

## El cerrojo de escritura

Un `Mutex` estático del proceso cubre el ciclo completo leer-modificar-escribir
(`TOOL_LIBRARY_WRITE`, `src-tauri/src/lib.rs:1292`; `with_tool_library_write`, `:1325`). No es
redundante con la transacción del store: la lectura va por una conexión aparte que ninguna transacción
de escritura abarca, así que sin el cerrojo dos guardados podrían partir de la misma instantánea y uno
devolvería los valores viejos de los campos que no editó. Un cerrojo envenenado no se limpia: se
responde `tool_library_write_poisoned` y no se escribe (`lock_or_refuse`, `src-tauri/src/lib.rs:1300`).

## Cómo se ata una herramienta a un toolpath

El `Toolpath` guarda `tool_id` (la identidad estable de la geometría en la biblioteca) y
`tool_number` (`cam-model/src/lib.rs:580-593`). Al generar el programa:

- si hay `tool_id`, es la atadura autoritativa; un id que la biblioteca no tiene es
  `UnknownTool` (`cam-app/src/generate.rs:276-283`);
- si no lo hay, se busca por número; un número que nadie lleva es una negativa, y un número que llevan
  varias herramientas también, porque elegir una sería adivinar (`cam-app/src/generate.rs:255-290`);
- sin biblioteca no se genera nada: `NoToolLibrary` (`cam-app/src/generate.rs:255`).

## Archivos opcionales de esta carpeta

- [data.md](data.md): sí, es obligatorio aquí — el esquema sale de las migraciones.
- [flows.md](flows.md): sí, guardar y crear tienen un ciclo crítico con cerrojo y negativas propias.
- `states.md`: **no**. Una herramienta no tiene ciclo de vida: no hay columna de estado ni transición
  alguna; una fila existe o no existe, y «guardar» es una escritura idempotente sobre las mismas tres
  filas (`write_tool`, `cam-store/src/tool_edit.rs:327`). Un `stateDiagram-v2` sería inventado.

## Ver también

[Data](data.md) · [Flows](flows.md) · [cam-authoring](../cam-authoring/README.md) ·
[document-workspace](../document-workspace/README.md) · IPC en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md)
