---
title: Feature — documento y espacio de trabajo
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/src/board_geometry.rs
  - src-tauri/crates/cam-store/src/document.rs
  - src-tauri/crates/cam-app/src/lib.rs
  - src/routes/+page.svelte
  - src/routes/workspace/+page.svelte
  - src/routes/workbench/+page.svelte
  - src/routes/settings/+page.svelte
  - src/lib/components/workbench/workbench.svelte.ts
  - src/lib/components/organisms/BoardCanvas.svelte
  - src/lib/components/organisms/BoardEmptyState.svelte
  - src/lib/components/organisms/ViewportHud.svelte
  - src/lib/components/organisms/boardView.ts
  - src/lib/components/organisms/RibbonToolbar.svelte
  - src/lib/components/organisms/StatusBar.svelte
  - src/lib/components/organisms/SettingsDialog.svelte
verified: 0c19419
status: current
---

# Documento y espacio de trabajo

Abrir, crear y guardar un documento `.cmc`, el banco de trabajo que lo muestra, los ajustes de la
aplicación y el ciclo de vida del documento que se está editando (sucio, historial de deshacer).

La aplicación arranca **directamente en el banco de trabajo**: no hay pantalla de inicio. Un proyecto
llega importando la carpeta de fabricación que lo contiene o abriendo un `.cmc` ya guardado, y ambos
caminos están en el propio banco (`src/routes/+page.svelte:4-10`). El antiguo `StartScreen` lo
sustituyó el estado vacío del visor, `BoardEmptyState`.

Casos de uso, uno por línea:

- **Crear** un proyecto: el comando `New` del ribbon pide primero la carpeta con los archivos
  Gerber/Excellon y la importa (`handleNew` → `handleOpenBoardSources`,
  `src/routes/workbench/+page.svelte:177-181`). No se crea un documento vacío: el tablero es el que
  dibuja la carpeta. El comando IPC `new_document` sigue registrado
  (`src-tauri/src/lib.rs:1136`, `:2313`) pero ninguna pantalla lo invoca.
- **Abrir** un `.cmc` desde el disco (`handleOpen`, `src/routes/workbench/+page.svelte:71-89`) o
  desde la lista de recientes del estado vacío (`handleOpenRecent`, `src/routes/workbench/+page.svelte:324-326`).
- **Guardar** sobre la ruta actual, o **guardar como** cuando el documento aún no tiene ruta
  (`handleSave` `src/routes/workbench/+page.svelte:328`, `handleSaveAs` `src/routes/workbench/+page.svelte:350`; `save_document_impl`, `src-tauri/src/lib.rs:1716`).
- **Volver** (`Home` del ribbon) cierra el proyecto en la pantalla sin tocar el documento del host
  (`handleBack`, `src/routes/workbench/+page.svelte:260-263`; `clearProject`,
  `src/lib/components/workbench/workbench.svelte.ts:285`).
- **Ver y editar los ajustes** de la aplicación; hoy el tema y la ruta del último post-procesador
  elegido en `Export G-code`, que el diálogo abierto usa como `defaultPath` (`SettingsDto`,
  `src-tauri/src/lib.rs:101`; `handleExportGcode`, `src/routes/workbench/+page.svelte:205`). La
  biblioteca de herramientas ya no vive en este diálogo: tiene su propia ventana
  (`src/lib/components/organisms/SettingsDialog.svelte:4`).

## Rutas de la interfaz

| Ruta | Archivo | Qué monta |
|---|---|---|
| `/` | `src/routes/+page.svelte:10` | `WorkbenchPage`: el banco de trabajo; no hay pantalla de inicio |
| `/workbench` | `src/routes/workbench/+page.svelte` | la pantalla real, con todos los manejadores Tauri |
| `/workspace` | `src/routes/workspace/+page.svelte:11` | la misma `WorkbenchPage`, sin copia de los manejadores |
| `/settings` | `src/routes/settings/+page.svelte:6-9` | abre el diálogo de ajustes y vuelve a `/` |
| `/tool-library` | `src/routes/tool-library/+page.svelte:6-9` | abre la ventana de la biblioteca y vuelve a `/`; no es de esta capacidad, ver [tool-library](../tool-library/README.md) |
| `/ds` | `src/routes/ds/+page.svelte:6-8` | catálogo e inventario del sistema de diseño, fuera del flujo de trabajo |

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    subgraph ui["Contenedor Svelte"]
        page["WorkbenchPage: / , /workbench y /workspace"]
        empty["BoardEmptyState"]
        canvas["BoardCanvas"]
        hud["ViewportHud"]
        dlg["SettingsDialog"]
    end
    subgraph host["Contenedor Tauri"]
        rt["AppRuntime: Mutex de RuntimeState"]
        cmds["document_status · new_document · open_document · save_document · board_geometry · list_recents · get_settings · update_settings"]
    end
    subgraph core["Contenedor Rust de dominio"]
        app["AppState (historial, dirty, selección)"]
        geo["board_geometry::geometry_for"]
        store["cam_store::document"]
    end
    page --> empty
    page --> canvas
    page --> dlg
    canvas -->|"publica puntero y zoom"| hud
    empty --> cmds
    canvas --> cmds
    dlg --> cmds
    cmds --> rt --> app
    cmds --> geo
    geo --> app
    cmds --> store
    store -->|"document.json"| file[("ruta .cmc, ZIP")]
    rt -->|"recents.json · settings.json"| data[("directorio de datos")]
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `RuntimeState` | Estado del proceso: `AppState`, ruta del documento, directorio de datos, recientes y ajustes | `src-tauri/src/lib.rs:149` |
| `AppState` | Documento, selección, historial de instantáneas y bandera `dirty` | `src-tauri/crates/cam-app/src/lib.rs:116` |
| `cam_store::document` | El contenedor `.cmc`: ZIP con `document.json`, escritura atómica | `src-tauri/crates/cam-store/src/document.rs` |
| `WorkbenchPage` | La pantalla única: manejadores Tauri, montaje del estado y las regiones del `WorkbenchTemplate` | `src/routes/workbench/+page.svelte:1` | <!-- citations-check: no-symbol -->
| `BoardEmptyState` | Estado vacío del visor: dos formas de abrir un proyecto y la lista de recientes | `src/lib/components/organisms/BoardEmptyState.svelte:102` |
| `BoardCanvas` | La vista 2D del tablero sobre `Canvas2D` | `src/lib/components/organisms/BoardCanvas.svelte:1` | <!-- citations-check: no-symbol -->
| `boardView.ts` | La aritmética de la vista: mundo↔pantalla, encaje, zoom, paneo, rejilla | `src/lib/components/organisms/boardView.ts:1` |
| `ViewportHud` | Tres tarjetas: `2D Board`, el punto del cursor en mm y el zoom en px/mm | `src/lib/components/organisms/ViewportHud.svelte:50` |
| `SettingsDialog` | Diálogo de ajustes: solo el tema, confirmado con *Save changes* | `src/lib/components/organisms/SettingsDialog.svelte:551` |

Las formas exactas de los argumentos de cada comando IPC y los códigos de rechazo que cada uno
puede devolver —`document_open_failed`, `document_save_failed`, `document_path_missing`,
`layer_unknown`— están en [docs/api/tauri-ipc.md](../../api/tauri-ipc.md); los errores de validación
del modelo, en el [catálogo de errores](../../operations/errors.md); los archivos que la aplicación
escribe en su directorio de datos y las variables de entorno, en
[docs/operations/config.md](../../operations/config.md). Este documento no los repite.

## La vista 2D del tablero

El visor dibuja el tablero del documento abierto, de arriba abajo, en milímetros y con la Y hacia
arriba (`src/lib/components/organisms/BoardCanvas.svelte:19-27`). Todo número que dibuja sale de
`board_geometry` (`cam-board-geometry@1`) o de `boardView.ts`; el lienzo no calcula ninguna
coordenada propia (`boardView.ts:1-9`).

### Qué publica el host

`board_geometry` responde `BoardGeometryDto` (`src-tauri/src/board_geometry.rs:87-112`):

| Campo | Contenido |
|---|---|
| `schema` | `cam-board-geometry@1` (`board_geometry.rs:106`) |
| `units` | `mm` (`src-tauri/src/board_geometry.rs:113`) |
| `bounds` | Unión de las cajas de todas las capas, o `null` si ninguna tiene geometría (`src-tauri/src/board_geometry.rs:106-111`) |
| `layers[]` | Una entrada por capa del documento, en orden, **incluidas las que no tienen entidades** (`src-tauri/src/board_geometry.rs:98`) |
| `layers[].id`, `.name`, `.role`, `.side`, `.visible`, `.color` | La identidad que ya guarda el modelo; `name` es `Layer::effective_name()` (`src-tauri/src/board_geometry.rs:76-90`) |
| `layers[].bounds` | Caja de las primitivas de esa capa, o `null` (`src-tauri/src/board_geometry.rs:191`) |
| `layers[].contours[]` | `points` planos `x0,y0,x1,y1,…` y `closed`; un contorno cerrado no repite el primer punto (`src-tauri/src/board_geometry.rs:41-48`, `src-tauri/src/board_geometry.rs:200-219`) |
| `layers[].drills[]` | `x`, `y`, `diameter` del agujero (`src-tauri/src/board_geometry.rs:50-59`) |
| `layers[].slots[]` | `x1`, `y1`, `x2`, `y2`, `width` de la ranura (`src-tauri/src/board_geometry.rs:61-69`) |

Un arco se aplana en cuerdas con error máximo `ARC_FLATTEN_TOLERANCE_MM = 0.01` mm y nunca menos de
`MIN_ARC_SEGMENTS = 8` muestras (`board_geometry.rs:19-22`, `:230-241`). El comando lee el documento
bajo el mismo cerrojo que `cam_context`, sin copia cacheada (`src-tauri/src/lib.rs:289-299`).

### Qué se dibuja

| Elemento | Cómo | Código |
|---|---|---|
| Fondo | Relleno `#121821` | `BoardCanvas.svelte:203-206` |
| Rejilla menor | 1 mm mientras esté a ≥ 4 px; si no, no se dibuja | `boardView.ts:62-69`, `:194` |
| Rejilla mayor | Una década por encima de la menor; sube de década hasta superar los 4 px | `boardView.ts:195-198` |
| Ejes del origen | Líneas `rgba(214,160,80,0.8)` con las etiquetas `X` e `Y` | `BoardCanvas.svelte:173-190` |
| Contornos | Trazo del color de la capa, ancho `1/scale`, sin relleno | `BoardCanvas.svelte:225-229` |
| Agujeros | Círculo del diámetro terminado | `BoardCanvas.svelte:103-110`, `:231-235` |
| Ranuras | Línea con extremos redondeados y el ancho de la ranura; una ruta por ancho distinto | `BoardCanvas.svelte:113-124`, `:236-241` |
| Capas ocultas | Se saltan: no se dibujan, pero siguen en `layers[]` y en `bounds` | `BoardCanvas.svelte:213`, `board_geometry.rs:618` |

Las rutas se construyen una vez por payload (un `Path2D` por capa y tipo de primitiva), así que
panear y hacer zoom solo vuelven a trazar (`BoardCanvas.svelte:19-27`, `:90-127`). Un payload con la
misma extensión conserva el paneo y el zoom de la persona; uno con extensión distinta vuelve a
encajar el tablero (`src/lib/components/organisms/BoardCanvas.svelte:279-281`, `boardView.ts:222-231`). Los límites de escala son `MIN_SCALE = 0.05`
y `MAX_SCALE = 500` px/mm (`boardView.ts:58-60`) y el encaje deja `FIT_PADDING_PX = 24` px de margen
(`src/lib/components/organisms/boardView.ts:66-67`).

### El estado vacío

`WorkbenchPage` muestra `BoardEmptyState` en lugar del lienzo cuando no hay documento o cuando el
documento no tiene capas (`src/routes/workbench/+page.svelte:274-283`). Dice, literalmente:

- cejilla `Camera view`, título `No board is open` (`BoardEmptyState.svelte:104-105`);
- la entradilla «Open the folder that holds the Gerber and Excellon files to see its layers, or open
  a saved Camcraft project.» (`src/lib/components/organisms/BoardEmptyState.svelte:116-118`);
- dos botones: `Open board folder` y `Open project (.cmc)` (`src/lib/components/organisms/BoardEmptyState.svelte:119-125`);
- `Recent projects`, solo si la lista no está vacía, con nombre, ruta y `lastOpened` (`src/lib/components/organisms/BoardEmptyState.svelte:126-139`).

El lienzo tiene su propio mensaje para el caso de un documento con capas pero sin primitivas: `No
geometry in this document.` (`BoardCanvas.svelte:398-402`, `boardView.ts:211-220`). Un
`board_geometry` rechazado deja el lienzo vacío y escribe `Board geometry error: …`
(`BoardCanvas.svelte:283-291`).

### El HUD y el puntero

`ViewportHud` (`src/lib/components/organisms/ViewportHud.svelte:50-54`) muestra tres tarjetas:

| Tarjeta | Con dato | Sin dato |
|---|---|---|
| Etiqueta | `2D Board` | — |
| Cursor | `X <mm> · Y <mm> mm`, dos decimales | `Cursor —` (`src/lib/components/organisms/ViewportHud.svelte:47-54`) |
| Zoom | `Zoom <px/mm> px/mm`, dos decimales | `Zoom —` (`src/lib/components/organisms/ViewportHud.svelte:56-59`) |

El lienzo publica el punto del tablero bajo el puntero en cada movimiento y en cada zoom, y la escala
en cada encaje o cambio de zoom (`setPointerPosition` / `setViewportZoom`,
`src/lib/components/workbench/workbench.svelte.ts:208-215`; llamadas en `BoardCanvas.svelte:246-251`,
`src/lib/components/organisms/BoardCanvas.svelte:335-342` y `src/lib/components/organisms/BoardCanvas.svelte:376-384`), y lo borra al salir del lienzo
(`BoardCanvas.svelte:371-374`) y al desmontarse (`:318-323`). La vista 2D no tiene altura:
`PointerPosition.z` queda ausente y la barra de estado sigue mostrando `—` en `Z`
(`workbench.svelte.ts:7-13`, `StatusBar.svelte:42-49`).

Interacción: arrastrar con el botón izquierdo panea (`BoardCanvas.svelte:344-363`), la rueda hace
zoom alrededor del cursor con factor `exp(-deltaY * 0.0015)` (`src/lib/components/organisms/BoardCanvas.svelte:376-384`), y el punto que se publica
durante el arrastre es el de la vista ya paneada (`src/lib/components/organisms/BoardCanvas.svelte:356-362`).

## El documento en memoria frente al documento en disco

`AppState` (`src-tauri/crates/cam-app/src/lib.rs:116`) es la única fuente de verdad mientras la
aplicación corre: el documento, la cámara, la selección, el historial y `dirty`. La ruta del archivo
**no** vive ahí, vive en `RuntimeState::path` (`src-tauri/src/lib.rs:477`), porque `AppState` no
conoce el sistema de archivos.

El historial son instantáneas completas del documento, no operaciones inversas
(`src-tauri/crates/cam-app/src/lib.rs:1-19`, decisión D-M1-1): `MAX_HISTORY` pasos
(`src-tauri/crates/cam-app/src/lib.rs:39`) y un contador de pasos descartados
(`history_dropped`, `src-tauri/crates/cam-app/src/lib.rs:261`).

El estado de la interfaz es otra cosa: `workbenchState` guarda el `DocumentStatus` del documento
instalado, los recientes, las filas del navegador y el estado de los paneles
(`src/lib/components/workbench/workbench.svelte.ts:141-202`). `clearProject` vacía esa copia sin
tocar `AppState`: `clearProject` solo vacía `workbenchState` (`src/lib/components/workbench/workbench.svelte.ts:349-364`), así que «volver» cierra el proyecto en pantalla, no en el host.

## Depende de / lo usan

- Usa: `cam-store` para el contenedor `.cmc` y los dos archivos JSON del directorio de datos;
  `cam-app` para el estado editable; `board_geometry` para la vista 2D.
- Lo usan: [cam-authoring](../cam-authoring/README.md) (cada comando de autoría pasa por
  `AppState::execute`) y [tool-library](../tool-library/README.md) (la biblioteca se abre desde el
  comando *Tool library* del ribbon, `src/routes/workbench/+page.svelte:254-256`, y la ventana se
  monta en `src/routes/+layout.svelte:24`).
- La importación de una carpeta de fabricación es de
  [board-import](../board-import/README.md), aunque su comando viva en el mismo host; el mismo
  manejador sirve a `New`, a `Open board sources` y al botón del estado vacío.

## Ver también

[Datos](data.md) · [Estados](states.md) · [Flujos](flows.md) · IPC en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md) · configuración en
[docs/operations/config.md](../../operations/config.md)
