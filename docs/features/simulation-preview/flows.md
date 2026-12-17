---
title: Feature — Flujos de simulación y vista del tablero
owner: TBD
sources:
  - src-tauri/src/board_geometry.rs
  - src-tauri/crates/cam-sim/src/**
  - src-tauri/crates/cam-view/src/**
  - src-tauri/src/lib.rs
  - src/lib/components/organisms/BoardCanvas.svelte
  - src/lib/components/organisms/boardView.ts
verified: 0c19419
status: current
---

# Flujos

Hay dos superficies: la ventana Tauri dibuja el documento abierto en 2D y la ventana 3D pinta su
superficie simulada.

## El tablero dibujado con `Canvas2D`

`BoardCanvas.svelte` invoca `board_geometry` cuando cambia el documento abierto y rasteriza en un
`Canvas2D`: una `Path2D` por capa y tipo de primitiva, y el desplazamiento o el zoom solo vuelven a
trazarlas (`src/lib/components/organisms/BoardCanvas.svelte:197-244`, `:90-130`). El servidor lee el
documento en cada lectura, sin copia cacheada (`src-tauri/src/lib.rs:293-301`).

```mermaid
sequenceDiagram
    autonumber
    participant Page as "página /workbench"
    participant BC as BoardCanvas.svelte
    participant IPC as board_geometry
    participant Geo as "board_geometry::geometry_for"
    participant TS as boardView.ts
    participant HUD as ViewportHud.svelte
    Page->>BC: documento nuevo, importación o cambio de visibilidad
    BC->>BC: $effect: clave path + layerCount + boardRevision
    BC->>IPC: invoke("board_geometry")
    IPC->>Geo: geometry_for(document)
    Geo-->>IPC: BoardGeometryDto (capa: contornos, taladros, ranuras, bounds)
    IPC-->>BC: payload cam-board-geometry@1 en mm
    BC->>BC: buildLayerPaths por capa, en el propio componente
    BC->>TS: fitToBounds si los bounds cambiaron
    BC->>BC: draw: rejilla, capas visibles, origen y ejes
    BC->>HUD: setViewportZoom(escala), setPointerPosition(x, y)
    BC-->>Page: nada: la vista no manda comandos
```

Lo que este camino fija:

- **El disparador es el store, no un temporizador.** El `$effect` compone la clave
  `${path}\u0000${layerCount}\u0000${revision}` y solo vuelve a pedir el payload cuando cambia
  (`BoardCanvas.svelte:296-308`); `boardRevision` lo incrementa la página tras una importación y tras
  un cambio de visibilidad de capa (`workbench.svelte.ts:218`, `:546`).
- **Solo la última respuesta aterriza.** Cada petición lleva un contador y una respuesta vieja se
  descarta (`loadRequest`, `BoardCanvas.svelte:270-293`), porque los cambios de documento pueden
  solaparse.
- **El encuadre pertenece a un tablero.** Un payload con otros `bounds` reencuadra; el mismo tablero
  de nuevo conserva el desplazamiento y el zoom de la persona (`sameBounds`, `boardView.ts:224-231`).
- **El cursor se publica en milímetros.** `millimetresAt` invierte la transformación de la vista y el
  HUD escribe `X … · Y … mm`; sin vista publica `Cursor —` (`ViewportHud.svelte:38-47`). El zoom que
  se publica es la escala en px/mm, y el HUD la escribe o `Zoom —`.
- **Una capa oculta no se traza, pero sigue en el encuadre.** El `visible` de la capa se consulta en
  el bucle de dibujo (`BoardCanvas.svelte:213`) mientras los `bounds` son la unión de todas las capas
  (`src-tauri/src/board_geometry.rs:97-113`).

## La superficie simulada en la ventana 3D

`SimulationWindow.svelte` invoca `cam_simulation` al abrir la ventana y en cada Refresh: el documento
puede cambiar mientras la ventana sigue abierta, así que cada lectura lleva una generación y una
respuesta vieja nunca pisa a una nueva (`SimulationWindow.svelte:43-71`, `:54`). El comando toma sólo
el documento bajo el cerrojo y hace el trabajo caro con el guardia suelto, para que el preview 3D no
atasque otro comando que dependa del estado (`src-tauri/src/simulation.rs:94-122`).

```mermaid
sequenceDiagram
    autonumber
    participant Win as SimulationWindow.svelte
    participant IPC as cam_simulation
    participant Prog as "program::assembled_stream"
    participant Sim as "simulation::simulate"
    participant View as "cam-view"
    Win->>IPC: invoke("cam_simulation")
    IPC->>Sim: simulate_open_document(runtime)
    Sim->>Sim: copia el documento bajo el cerrojo y lo suelta
    Sim->>Prog: assembled_stream(document, tools)
    Prog-->>Sim: el mismo MoveStream que emite cam_program
    Sim->>Sim: barre el stream sobre el Heightfield del stock
    Sim->>View: build_surface + camera.project
    View-->>Sim: vértices proyectados y triángulos
    Sim-->>IPC: SimulationDto (cam-simulation@1)
    IPC-->>Win: malla, tiempo, movimientos, choques
```

- **Un solo `MoveStream`.** La simulación no genera su propio movimiento: llama a
  `program::assembled_stream` (`src-tauri/src/program.rs:197-211`), que es la misma función de la que
  sale el texto de `cam_program`. Cambiar un avance en el documento cambia el tiempo simulado
  (`stream.seconds_for()`) y el texto emitido en la misma proporción
  (`src-tauri/src/simulation.rs:125-150`).
- **La malla la hace `cam-view`.** Sobre el `Heightfield` del stock con la celda por defecto de
  `cam-sim`, `build_surface` genera los triángulos con `STRIDE` (una de cada cuatro líneas) y
  `Camera3d::project` los lleva a píxeles; el payload son números, no geometría que el frontend tenga
  que recalcular (`src-tauri/src/simulation.rs:22-27`, `:169-197`).
- **Lo que se pinta es lo que se midió.** `triangleCount`, `streamTimeS`, `moves` y `crashes` salen
  del mismo barrido que la malla: los triángulos que sobreviven a la proyección, el tiempo del stream,
  los movimientos recorridos y los rápidos que terminaron por debajo del material
  (`src-tauri/src/simulation.rs:139-148`).

## Falla y degradación

| Situación | Qué se ve | Fuente |
|---|---|---|
| `board_geometry` falla | el canvas escribe `Board geometry error: …`, vacía las rutas y deja de publicar zoom | `BoardCanvas.svelte:286-292` |
| el documento no tiene ninguna primitiva | el canvas escribe `No geometry in this document.` | `BoardCanvas.svelte:397-401`, `boardView.ts:212-221` |
| el documento está cerrado | no se pide nada y el viewport queda como estaba; `clearProject` limpia documento, selección, cursor y zoom | `workbench.svelte.ts:285-302` |
| `cam_simulation` falla | la ventana escribe `código: mensaje` de la negativa y no pinta malla | `SimulationWindow.svelte:59-61` |
| no hay documento abierto | `cam_simulation` contesta `no_document` | `src-tauri/src/simulation.rs:71-77` |
| la retícula no cubre el stock | `cam_simulation` contesta `simulation_grid_refused` | `src-tauri/src/simulation.rs:131-132` |

La línea `Scene error: …` que esta tabla listaba antes ya no existe: era el camino de
`scene_snapshot` y el comando se retiró junto con el visor de `three.js`.
