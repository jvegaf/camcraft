---
title: Feature — autoría de toolpaths y geometría
owner: TBD
sources:
  - src-tauri/crates/cam-app/src/command.rs
  - src-tauri/crates/cam-app/src/authoring.rs
  - src-tauri/crates/cam-app/src/lib.rs
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/src/lib.rs
  - src/lib/components/organisms/OperationInspector.svelte
  - src/lib/components/workbench/workbench.svelte.ts
verified: 0c19419
status: current
---

# Autoría de toolpaths y geometría

Todo cambio visible del documento, como un comando aplicado a través de `AppState::execute`: añadir un
toolpath y fijar su operación, nombre y herramienta, borrarlo, mover, borrar, combinar o restar
geometría, y ocultar o mostrar una capa de origen (`Command::SetLayerVisible`, que se documenta con
la vista por capa en [document-workspace](../document-workspace/README.md)).

Casos de uso, uno por línea:

- **Añadir un toolpath** sobre una selección de entidades o sobre una capa entera, con su operación,
  su nombre y su número de herramienta (`Command::AddToolpath`, `command.rs:410`).
- **Re-apuntar** un toolpath a otra selección sin cambiar su identidad (`SetToolpathSelection`,
  `command.rs:445`). El comando está registrado (`src-tauri/src/lib.rs:1197`) pero hoy ninguna página
  lo invoca: la interfaz re-apunta creando un toolpath nuevo sobre la capa seleccionada.
- **Cambiar la operación** de un toolpath (`SetToolpathOperation`, `command.rs:456`), **renombrarlo**
  (`SetToolpathName`, `command.rs:468`), **reasignar su herramienta** (`SetToolpathToolNumber`,
  `command.rs:428`) o **borrarlo** (`DeleteToolpath`, `command.rs:475`).
- **Editar geometría**: mover (`TransformEntities`, `command.rs:286`), borrar
  (`DeleteEntities`, `command.rs:246`), combinar (`CombineEntities`, `command.rs:257`) y restar
  (`SubtractEntities`, `command.rs:270`). El kernel hace la geometría; `cam-app` la valida y guarda lo
  que el kernel devolvió (`command.rs:24-28`, decisión D-M2-3).

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    subgraph ui["Contenedor Svelte"]
        insp["OperationInspector"]
        ops["cam_operations (lista de toolpaths)"]
    end
    subgraph host["Contenedor Tauri"]
        tp["toolpath_add · set_selection · set_operation · set_name · set_tool · delete"]
        geo["geometry_move · delete · combine · subtract"]
    end
    subgraph app["cam-app"]
        guard["authoring: la guarda que el documento no puede hacer"]
        cmd["Command: una variante por edición"]
        exec["AppState::execute: copia, valida, o se niega"]
    end
    model["cam_model: Document, Toolpath, Operation, LayerRole"]
    insp --> tp --> guard --> cmd --> exec
    geo --> cmd
    exec --> model
    exec -->|"una instantánea"| hist["historial (MAX_HISTORY 128)"]
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `authoring` | Resuelve la selección (entidades o capa), comprueba que cada entidad sirve para la operación y recién entonces aplica el comando | `src-tauri/crates/cam-app/src/authoring.rs` |
| `Command` | Una variante por edición; ninguna genera ids ni valida el documento resultante | `src-tauri/crates/cam-app/src/command.rs:114` |
| `AppState::execute_with_outcome` | Aplica el comando a una **copia**, valida, y solo entonces lo sustituye y apunta la instantánea | `src-tauri/crates/cam-app/src/lib.rs:210` |
| `Document::validate` | Las invariantes que ningún comando puede saltarse | `src-tauri/crates/cam-model/src/lib.rs:1343` |
| `toolpath_*` / `geometry_*` / `layer_set_visible` | Adaptadores IPC: deserializan el payload de la página, aplican el comando y traducen el error a un código | `src-tauri/src/lib.rs:1184-1309` |
| `invoke_handler` | La lista única de comandos que la ventana sirve: añadir uno aquí es lo que lo hace llamable | `src-tauri/src/lib.rs:2311-2348` |

Las formas de los payloads y los códigos de error de cada comando están en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md), y las variantes que los producen en el
[catálogo de errores](../../operations/errors.md). Este documento no las repite.

## Las guardas de autoría

La guarda vive en `authoring.rs` y corre **antes** del comando, para poder decir qué entidad falló y
qué hacía falta, en vez de la queja genérica del modelo (`authoring.rs:10-25`).

| Guarda | Cuándo | Error / código IPC | Código |
|---|---|---|---|
| El toolpath existe | el id del toolpath no está en el documento | `UnknownToolpath` / `toolpath_unknown` (`src-tauri/src/lib.rs:1367`) | `authoring.rs:358` |
| Una sola forma de selección | se pasan entidades y capa, o ninguna de las dos | `AmbiguousSelection` / `toolpath_selection_ambiguous` (`src-tauri/src/lib.rs:1368`); `MissingSelection` / `toolpath_selection_missing` (`src-tauri/src/lib.rs:1369`) | `authoring.rs:232-246` |
| La capa existe | `layer_id` no está en el documento | `UnknownLayer` / `toolpath_layer_unknown` (`src-tauri/src/lib.rs:1370`) | `authoring.rs:251` |
| La selección no está vacía | cero entidades (una capa vacía también resuelve a cero) | `EmptySelection` / `toolpath_selection_empty` (`src-tauri/src/lib.rs:1371`) | `authoring.rs:416` |
| La entidad existe | un id de la selección no está en el documento | `UnknownEntity` / `toolpath_entity_unknown` | `authoring.rs:424`, `:449` |
| El tipo encaja con la operación | `Isolation`, `NonCopperClear`, `Cutout` y `Panelize` consumen contornos; `Drilling` consume agujeros | `WrongEntityKind` / `toolpath_entity_kind_mismatch` | `authoring.rs:439`, `:487-499` |
| El contorno está cerrado | una operación de corte sobre un contorno abierto | `OpenContourNotCuttable` / `toolpath_entity_open_contour` (`src-tauri/src/lib.rs:1374`) | `authoring.rs:434` |
| La capa es mecanizable | el rol de la capa dueña de la entidad no lo permite | `UnmachinableLayer` / `toolpath_layer_unmachinable` (`src-tauri/src/lib.rs:1375`) | `authoring.rs:455`, `cam-model/src/lib.rs:241` |
| La operación tiene estrategia | `Paint`, la única sin estrategia desde que `Panelize` es autorizable (tramo 146, O21 S18) | `UnsupportedOperation` / `toolpath_operation_unsupported` | `authoring.rs:409`, `:487-499` |
| El nombre no está en blanco | añadir o renombrar con nombre vacío | `EmptyToolpathName` / `toolpath_command_refused` (`src-tauri/src/lib.rs:1377`) | `authoring.rs:212-214`, `command.rs:891` |

La regla del rol la decide el modelo y la guarda la consulta, no la reimplementa: `keepout`, `silk`
y `mask` son los roles que el modelo marca como no mecanizables (`cam-model/src/lib.rs:241`).
`keepout` lo es porque el rol define «áreas donde la herramienta no debe entrar»; la máscara de
soldadura y la serigrafía, porque se exponen y se imprimen y no las toca ningún cortador. El contorno
sigue siendo mecanizable: `cutout` lo sigue para cortar la placa. `authoring_error` traduce cada
variante a su código IPC estable (`src-tauri/src/lib.rs:753-768`), así que la página recibe el
nombre de la regla y no solo la frase.

## Un cambio, un paso de deshacer

Cada mutación que sobrevive a la validación se aplica a la copia del documento y deja **una**
instantánea en el historial (`AppState::execute_with_outcome`, `cam-app/src/lib.rs:210`); el historial
retiene como máximo `MAX_HISTORY` = `128` pasos y descarta los más viejos al crecer
(`cam-app/src/lib.rs:39`, `:82`). `can_undo`, `can_redo` y `history_depth` se publican en el payload de
geometría y visibilidad de capa (`GeometryEditDto`, `src-tauri/src/lib.rs:1067-1078`).

La ventana Svelte **no** expone hoy ningún control de deshacer o rehacer: la búsqueda de `undo` en
`src/` no devuelve más que comentarios (`workbench.svelte.ts:525`, `SettingsDialog.svelte:114`,
`ToolLibraryPanel.svelte:490`), así que las instantáneas existen y ninguna página las recorre.

## Lo que el modelo sigue comprobando

Aunque la guarda pase, la edición puede negarse al validar; entonces no se escribe nada, ni documento
ni paso de historial (`cam-app/src/lib.rs:210-216`):
- ids de toolpath únicos y cada `entity_ids` existente (`cam-model/src/lib.rs:1379-1387`);
- `Drilling` sobre geometría de taladro, y las operaciones de corte sobre contorno cerrado
  (`cam-model/src/lib.rs:1390-1412`);
- los parámetros propios de cada operación (`check_isolation`, `check_cutout`, `check_drilling`…,
  `cam-model/src/lib.rs:1418-1424`);
- un borrado de geometría citada por un toolpath se rechaza nombrando el toolpath
  (`CommandError::EntityCitedByToolpath`, `command.rs:957`), que es el código `geometry_entity_cited`.

## La herramienta de un toolpath

`Toolpath` guarda `tool_id` (identidad en la biblioteca) y `tool_number` (`cam-model/src/lib.rs:814`).
La autoría **no** consulta la biblioteca: `cam-app` no depende de `cam-store`, así que un número que
ninguna herramienta lleva se rechaza en la generación, donde la biblioteca sí se lee
(`Command::AddToolpath`, `command.rs:410-423`; `cam-app/src/generate.rs:255-290`). Cómo se ata un
toolpath a una herramienta de la biblioteca está en [tool-library](../tool-library/README.md).

## Archivos opcionales de esta carpeta

- `flows.md`: sí, añadir un toolpath y editar geometría tienen caminos de negativa propios.
- `states.md`: **no**. El código no tiene ciclo de vida de toolpath: no hay campo de estado, ni
  transiciones, ni estados terminales. Un toolpath existe mientras esté en `Document::toolpaths`, y
  «añadido», «renombrado» y «borrado» son comandos con su paso de deshacer, no estados. Dibujar un
  `stateDiagram-v2` aquí sería inventar una máquina de estados que no existe.
- `data.md`: **no**. Los campos de `Toolpath` y de `Operation` no tienen diccionario propio porque su
  fuente es el modelo serrado (`cam-model/src/lib.rs:563-597`), y las entidades sobre las que trabajan
  ya están descritas en [board-import/data.md](../board-import/data.md). Repetirlos aquí rompería la
  regla de un hecho en un solo sitio.

## Ver también

[Flows](flows.md) · [board-import/data.md](../board-import/data.md) ·
[document-workspace/states.md](../document-workspace/states.md) · IPC en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md)
