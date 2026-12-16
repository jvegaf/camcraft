---
title: Feature — Flujos de generación y post-proceso
owner: TBD
sources:
  - src-tauri/crates/cam-app/src/generate.rs
  - src-tauri/crates/cam-post/src/**
  - src-tauri/src/program.rs
  - src-tauri/src/lib.rs
verified: 0c19419
status: current
---

# Flujos

## Camino feliz: del toolpath al archivo

El orden importa y está en el código: el post se lee y se parsea **antes** del bucle de generación, así
un dialecto inutilizable se rechaza sin calcular movimiento para él, y el programa existe como texto
antes de tocar el destino (`src-tauri/src/program.rs:10-20`, `:121-168`).

```mermaid
sequenceDiagram
    autonumber
    actor FE as Frontend
    participant IPC as cam_program_write
    participant R as program::render
    participant L as biblioteca de herramientas
    participant G as cam_app::generate
    participant O as cam-ops
    participant P as cam_post::emit
    participant FS as disco
    FE->>IPC: {postPath, outPath}
    Note over FE: Export G-code: diálogo del .pp, luego del destino; cancelar no invoca nada
    IPC->>R: render(runtime, postPath)
    R->>L: leer la biblioteca por la vía de solo lectura
    L-->>R: StoredTool[]
    R->>R: leer el .pp y parse_post
    loop por cada toolpath del documento
        R->>G: generate(GenerateRequest)
        G->>O: unite_copper / isolation_moves / cutout / drill / ncc_moves
        O-->>G: Vec<Move>
        G-->>R: MoveStream de un segmento
    end
    R->>P: emit(post, stream, ProgramMeta del setup del documento)
    P-->>R: Emitted {text, lines, blocks}
    R-->>IPC: Emitted
    IPC->>FS: write_whole: temporal exclusivo y rename
    IPC-->>FE: ProgramFileDto {path, lines, blocks}
```

Lo que este diagrama fija además:

- `cam_program` es el mismo camino sin el último paso: emite y responde `ProgramDto {schema:
  "cam-program@2", text, lines, blocks, totalTimeS, travelMm, cutMm}` sin escribir nada
  (`program_impl`, `src-tauri/src/program.rs:83-99`). Las tres cifras son las del stream que
  se emitió: `seconds_for` para el tiempo y `travel_length`/`cut_length` para las dos
  distancias (`src-tauri/crates/cam-move/src/lib.rs:371`, `:335`, `:302`).
- La unión de streams es un solo `MoveStream` al que se le extienden los segmentos toolpath por
  toolpath (`program.rs:157-167`); si el documento declara `setup.optimize_order`, los segmentos
  —que son exactamente los toolpaths del documento— se reordenan por cercanía de viaje antes
  de emitir, con `cam_move::ordered_by_proximity`, un orden determinista que dos corridas
  producen igual y que no toca ningún `Move` de ningún segmento
  (`src-tauri/src/program.rs:171-173`, `ordered_by_proximity` en
  `src-tauri/crates/cam-move/src/lib.rs:472`).
- La metadata del programa por nombre y ruta va **vacía**: un documento no tiene nombre propio
  en el modelo y la ruta del runtime es estado del host. Nombrar la ruta haría que el mismo
  documento emitiera texto distinto antes y después de su primer guardado. Lo que **sí viaja**
  es la parametría que el documento declara en `Document.setup`: el `dwell` de arranque, el
  aparcamiento final derivado de `end_xy`/`end_z` —un XY con Z propia, o a la altura de
  clearance; un `end_z` solo mantiene el XY actual— y el sentido del husillo
  (`src-tauri/src/program.rs:183-189`, `end_park` en `src-tauri/crates/cam-post/src/emit.rs:43-57`).
- La escritura va por `write_whole`: un temporal hermano creado con `create_new` y un `rename`; toda
  falla borra el temporal que creó, así que el destino es entero o no existe (`program.rs:174-229`).
- La pantalla que hoy recorre este camino es `Export G-code` (129 T6): el comando del ribbon
  (`Job`, `src/lib/components/organisms/RibbonToolbar.svelte`) llama `handleExportGcode`
  (`src/routes/workbench/+page.svelte`), que pide el `.pp` en un diálogo de apertura y el destino en
  un diálogo de guardado (`.gcode`/`.nc`) y sólo entonces invoca `cam_program_write` con
  `{ request: { postPath, outPath } }`. Cerrar cualquiera de los dos diálogos no invoca nada, y las
  negativas de la tabla de abajo son las del comando: la página las repite con su código y su
  mensaje, no las vuelve a decidir. `cam_program` tiene consumidor desde el tramo 146 (O20, S15):
  la ventana de código `ProgramWindow`, que lo invoca al abrirse y a demanda con `Refresh`
  (`src/routes/+layout.svelte:29`). Los comandos están registrados y probados contra la misma lista
  que sirve la ventana (`src-tauri/src/lib.rs:2311-2348`).

Determinismo: el emisor no lee reloj ni ordena por hash, y el `ProgramMeta` deja nombre y ruta
vacíos, así que la misma entrada produce el mismo texto (`cam-post/src/emit.rs:12-16`). No hay
reintentos ni timeouts en este camino; una falla es una respuesta con error, no un reintento.

## Camino de negativa: el avance que nadie midió

El caso que da forma a todo el módulo. La biblioteca guarda `feed_rate: None`; el `ToolSpec` de
`cam-ops` lo exige; nadie lo sustituye.

```mermaid
sequenceDiagram
    autonumber
    actor FE as Frontend
    participant IPC as cam_program
    participant R as program::render
    participant G as cam_app::generate
    participant L as biblioteca de herramientas
    FE->>IPC: {postPath}
    IPC->>R: render(runtime, postPath)
    R->>R: parse_post del .pp
    R->>G: generate(GenerateRequest) del primer toolpath
    G->>L: resolver herramienta del toolpath
    L-->>G: CuttingData {feed_rate: None, …}
    G-->>R: GenerateError::MissingCuttingData
    R-->>IPC: CommandErrorDto "toolpath_generate_failed"
    IPC-->>FE: error con el toolpath, la herramienta y el campo que falta
    Note over IPC,FE: no se devuelve texto y no se escribe ningún archivo
```

Las negativas que pueden aparecer en este mismo punto, todas con el toolpath en el mensaje
(`src-tauri/crates/cam-app/src/generate.rs:66-201`):

| Negativa | Cuándo |
|---|---|
| `MissingCuttingData` | falta `usable diameter`, `feed rate`, `plunge rate` o `spindle speed` |
| `NoToolLibrary` | no hay biblioteca abierta |
| `UnknownTool` / `UnknownToolNumber` | la vinculación del toolpath no resuelve |
| `AmbiguousToolNumber` | más de una herramienta lleva el número y el documento no dice cuál |
| `UnknownToolpath` / `UnknownEntity` / `WrongEntityKind` | la referencia no resuelve o resuelve al tipo equivocado |
| `DrillDiameterMismatch` / `DrillContourNotCircular` | el agujero no es del diámetro de la herramienta, o el contorno cerrado no es un círculo; en modo `Trajectory`, una ranura cuyo ancho no es el diámetro de la herramienta también cae aquí |
| `DwellUnsupported` | el toolpath declara un `dwell` que el motor de movimiento no expresa |
| `UnsupportedOperation` | `Paint`, la única operación sin estrategia en `cam-ops` |
| `Operation` / `Clearing` / `Geometry` | la estrategia de `cam-ops` rechazó los parámetros del propio toolpath |

`program::render` las envuelve en `toolpath_generate_failed` y emite sin escribir
(`src-tauri/src/program.rs:158`). Emitir puede rechazar además por dialecto
(`program_emit_failed`, `EmitError`), también antes de que exista un destino.

## Antes de generar: las negativas del comando

| Código de error | Cuándo | Fuente |
|---|---|---|
| `no_toolpaths` | el documento no tiene ningún toolpath | `src-tauri/src/program.rs:130-135` |
| `post_not_selected` | `postPath` es `null`: no se elige un dialecto incorporado por el operador | `program.rs:136-142` |
| `post_unreadable` | el `.pp` no se puede leer | `program.rs:143-144` |
| `post_invalid` | `parse_post` falla, con `linea:columna` | `program.rs:145-146` |

El catálogo de variantes de error y su forma DTO está en [errores](../../operations/errors.md); el
mapeo a comando IPC, en [contrato de IPC](../../api/tauri-ipc.md).
