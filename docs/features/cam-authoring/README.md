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
verified: 4b193bf
status: current
---

# Autoría de toolpaths y geometría

Todo cambio visible del documento, como un comando aplicado a través de `AppState::execute`: añadir un
toolpath y fijar su operación, nombre y herramienta, borrarlo, y mover, borrar, combinar o restar
geometría.

Casos de uso, uno por línea:

- **Añadir un toolpath** sobre una selección de entidades o sobre una capa entera, con su operación,
  su nombre y su número de herramienta (`Command::AddToolpath`, `command.rs:406`).
- **Re-apuntar** un toolpath a otra selección sin cambiar su identidad (`SetToolpathSelection`,
  `command.rs:441`).
- **Cambiar la operación** de un toolpath (`SetToolpathOperation`, `command.rs:452`), **renombrarlo**
  (`SetToolpathName`, `command.rs:464`), **reasignar su herramienta** (`SetToolpathToolNumber`,
  `command.rs:424`) o **borrarlo** (`DeleteToolpath`, `command.rs:471`).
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
| `Command` | Una variante por edición; ninguna genera ids ni valida el documento resultante | `src-tauri/crates/cam-app/src/command.rs:110` |
| `AppState::execute_with_outcome` | Aplica el comando a una **copia**, valida, y solo entonces lo sustituye y apunta la instantánea | `src-tauri/crates/cam-app/src/lib.rs:207` |
| `Document::validate` | Las invariantes que ningún comando puede saltarse | `src-tauri/crates/cam-model/src/lib.rs:1341` |
| `toolpath_*` / `geometry_*` | Adaptadores IPC: deserializan el payload de la página y traducen el error a un código | `src-tauri/src/lib.rs:1150-1245` |

Las formas de los payloads y los códigos de error de cada comando están en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md), y las variantes que los producen en el
[catálogo de errores](../../operations/errors.md). Este documento no las repite.

## Las guardas de autoría

La guarda vive en `authoring.rs` y corre **antes** del comando, para poder decir qué entidad falló y
qué hacía falta, en vez de la queja genérica del modelo (`authoring.rs:9-24`).

| Guarda | Cuándo | Error / código IPC | Código |
|---|---|---|---|
| Una sola forma de selección | se pasan entidades y capa, o ninguna de las dos | `AmbiguousSelection` / `toolpath_selection_ambiguous`; `MissingSelection` / `toolpath_selection_missing` | `authoring.rs:221-235` |
| La capa existe | `layer_id` no está en el documento | `UnknownLayer` / `toolpath_layer_unknown` | `authoring.rs:240` |
| La selección no está vacía | cero entidades (una capa vacía también resuelve a cero) | `EmptySelection` / `toolpath_selection_empty` | `authoring.rs:405` |
| La entidad existe | un id de la selección no está en el documento | `UnknownEntity` / `toolpath_entity_unknown` | `authoring.rs:413`, `:438` |
| El tipo encaja con la operación | `Isolation`, `NonCopperClear` y `Cutout` consumen contornos; `Drilling` consume agujeros | `WrongEntityKind` / `toolpath_entity_kind_mismatch` | `authoring.rs:428`, `:469` |
| El contorno está cerrado | una operación de corte sobre un contorno abierto | `OpenContourNotCuttable` / `toolpath_entity_open_contour` | `authoring.rs:423` |
| La capa es mecanizable | el rol de la capa dueña de la entidad no lo permite | `UnmachinableLayer` / `toolpath_layer_unmachinable` | `authoring.rs:444`, `cam-model/src/lib.rs:239` |
| La operación tiene estrategia | `Paint` o `Panelize` | `UnsupportedOperation` / `toolpath_operation_unsupported` | `authoring.rs:398`, `:469-481` |
| El nombre no está en blanco | añadir o renombrar con nombre vacío | `EmptyToolpathName` / `toolpath_command_refused` | `authoring.rs:201-203`, `command.rs:891` |

La regla del rol la decide el modelo y la guarda la consulta, no la reimplementa: solo `keepout` se
rechaza, porque el modelo define ese rol como «áreas donde la herramienta no debe entrar»; los otros
seis nombran características de fabricación y el modelo no prohíbe mecanizarlas
(`cam-model/src/lib.rs:230-241`).

## Lo que el modelo sigue comprobando

Aunque la guarda pase, la edición puede negarse al validar; entonces no se escribe nada, ni documento
ni paso de historial (`cam-app/src/lib.rs:207-216`):
- ids de toolpath únicos y cada `entity_ids` existente (`cam-model/src/lib.rs:1379-1387`);
- `Drilling` sobre geometría de taladro, y las operaciones de corte sobre contorno cerrado
  (`cam-model/src/lib.rs:1390-1412`);
- los parámetros propios de cada operación (`check_isolation`, `check_cutout`, `check_drilling`…,
  `cam-model/src/lib.rs:1418-1424`);
- un borrado de geometría citada por un toolpath se rechaza nombrando el toolpath
  (`CommandError::EntityCitedByToolpath`, `command.rs:855`), que es el código `geometry_entity_cited`.

## La herramienta de un toolpath

`Toolpath` guarda `tool_id` (identidad en la biblioteca) y `tool_number` (`cam-model/src/lib.rs:580`).
La autoría **no** consulta la biblioteca: `cam-app` no depende de `cam-store`, así que un número que
ninguna herramienta lleva se rechaza en la generación, donde la biblioteca sí se lee
(`Command::AddToolpath`, `command.rs:406-420`; `cam-app/src/generate.rs:255-290`). Cómo se ata un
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
