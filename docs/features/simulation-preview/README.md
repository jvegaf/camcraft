---
title: Feature — simulación de remoción de material y vista del tablero
owner: TBD
sources:
  - src-tauri/src/board_geometry.rs
  - src-tauri/crates/cam-sim/src/**
  - src-tauri/crates/cam-view/src/**
  - src-tauri/src/lib.rs
  - src-tauri/src/program.rs
  - src-tauri/src/simulation.rs
  - src/lib/components/organisms/BoardCanvas.svelte
  - src/lib/components/organisms/SimulationWindow.svelte
  - src/lib/components/organisms/boardView.ts
  - src/lib/components/organisms/ViewportHud.svelte
verified: 0c19419
status: current
---

# Simulación de remoción de material y vista del tablero

Dos capacidades distintas viven bajo este nombre y **no comparten camino de datos**, y ambas tienen
superficie en la aplicación:

| Superficie | Qué dibuja | De dónde sale |
|---|---|---|
| La ventana Tauri (Svelte + `Canvas2D`, `src/`) | El tablero abierto en 2D, en milímetros, capa por capa | `board_geometry` leído del documento (`src-tauri/src/board_geometry.rs`) |
| La ventana 3D (`SimulationWindow.svelte`, «3D Area» de la pestaña View) | La superficie mecanizada simulada, ya proyectada a la pantalla | `cam_simulation`, que barre el `MoveStream` del documento y malla/proyecta con `cam-view` |

La ventana Tauri enlaza `cam-sim` y `cam-view` (`src-tauri/Cargo.toml:47-48`) y simula el **mismo**
`MoveStream` que emite `cam_program`: `assembled_stream` vive en `program` y lo comparten el emisor y
la simulación (`src-tauri/src/simulation.rs:1-8`). `cam_output` ya no contesta
`NotAvailableInBuild` para la simulación: con un documento abierto publica `ran` con el número de
triángulos, y `notRunYet` cuando no hay documento o el barrido no pudo terminar
(`CamOutputDto`, `src-tauri/src/lib.rs:1506-1512`); el paso de exportación sigue sin productor y
sigue contestando `NotAvailableInBuild`. El visor 3D con `three.js` y la escena fija de
`scene_snapshot` ya no existen: esa escena era de `cam-view`, y con ella se fue el comando
(`grep scene_snapshot` sobre `src/` y `src-tauri/src/` no devuelve nada).

De la simulación se mantiene lo que ya decía el crate: su entrada es el movimiento que el emisor
correría, nunca la intención de una estrategia — un oráculo que vuelve a leer el intento que debe
verificar no es un oráculo (`src-tauri/crates/cam-sim/src/lib.rs:1-7`).

Casos de uso, uno por línea:

- **Ver el tablero importado** capa por capa, en milímetros y con rejilla, en la ventana Tauri
  (`board_geometry`, `src-tauri/src/lib.rs:691-701`; `BoardCanvas.svelte:197-244`).
- **Ver la superficie mecanizada** del documento abierto, proyectada, con el tiempo de máquina, los
  movimientos y los choques que reporta el barrido (`cam_simulation`;
  `SimulationWindow.svelte:54`).

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    subgraph sim["cam-sim"]
        grid["grid: Grid, DEFAULT_CELL, MAX_CELLS"]
        field["heightfield: Heightfield, Volumes"]
        sweep["sweep: apply, Crash, Removal"]
        target["target: Target, deviations, gouge/uncut"]
    end
    subgraph view["cam-view"]
        cam["camera3d: Camera3d, Screen3"]
        mesh["mesh: build_surface, build_stock_box"]
        pick["pick: pick, box_select, snap"]
    end
    field --> sweep
    grid --> field
    sweep --> target
    field --> mesh
    cam --> mesh
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `cam_sim::Heightfield` | El stock como un campo de alturas de superficie, en milímetros y en Z de máquina: la cara superior es `0`, una celda cortada es negativa, el fondo es `-espesor`. Una celda nunca sube ni baja del fondo | `src-tauri/crates/cam-sim/src/heightfield.rs:1-30` |
| `cam_sim::sweep::apply` | Barre cada movimiento del programa sobre el campo, por segmento y con la forma de herramienta de cada segmento | `src-tauri/crates/cam-sim/src/sweep.rs:53-70` |
| `cam_sim::target` | Deriva la superficie autorizada y reporta *gouge* (remoción de más) y *uncut* (material que quedó) | `src-tauri/crates/cam-sim/src/target.rs:114-144` |
| `cam_view::Camera3d` | Proyección perspectiva pura: órbita alrededor de un objetivo, sin pintar nada | `src-tauri/crates/cam-view/src/camera3d.rs:1-20` |
| `cam_view::build_surface` | Convierte un `Heightfield` en triángulos sombreados por profundidad, con decimación acotada | `src-tauri/crates/cam-view/src/mesh.rs:1-22` |
| `cam_simulation` | Compone la superficie del documento abierto: barre el `MoveStream` compartido sobre el stock, la malla con `cam-view`, la proyecta y acota el payload con `STRIDE` (una de cada cuatro líneas de la retícula) | `src-tauri/src/simulation.rs:125-150`, `:27` |

La vista 2D de la ventana Tauri es un camino aparte y más corto:

```mermaid
flowchart LR
    doc["Document abierto"] --> geo["board_geometry::geometry_for"]
    geo --> dto["BoardGeometryDto<br/>cam-board-geometry@1, mm"]
    dto --> ts["boardView.ts<br/>encuadre, zoom, rejilla"]
    ts --> canvas["BoardCanvas.svelte<br/>Canvas2D: una Path2D por capa"]
    canvas --> hud["ViewportHud<br/>cursor y zoom"]
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `board_geometry::geometry_for` | Publica cada capa del documento con sus contornos, taladros y ranuras en milímetros; los arcos se aplanan con tolerancia de cuerda | `src-tauri/src/board_geometry.rs:16-22`, `:97-113` |
| `BoardCanvas.svelte` | Rasteriza: una `Path2D` por capa y tipo de primitiva, y solo vuelve a trazar al desplazar o hacer zoom. Salta las capas ocultas | `src/lib/components/organisms/BoardCanvas.svelte:197-244`, `:213` |
| `boardView.ts` | La aritmética que el canvas no hace: transformación mundo↔pantalla con Y hacia arriba, encuadre, zoom sobre el cursor, desplazamiento y paso de rejilla | `src/lib/components/organisms/boardView.ts:1-9` |
| `ViewportHud.svelte` | Publica la ausencia en vez de un número inventado: `X … · Y … mm` o `Cursor —`, `Zoom … px/mm` o `Zoom —` | `src/lib/components/organisms/ViewportHud.svelte:38-53` |

## Límites que el código fija

Números que una constante del repositorio declara, no mediciones:

| Límite | Valor | Fuente |
|---|---|---|
| Celda por defecto de la simulación | `1.0` mm | `src-tauri/crates/cam-sim/src/grid.rs:17` |
| Tope de celdas de una simulación | `4_000_000` (32 MB de `f64`) | `src-tauri/crates/cam-sim/src/grid.rs:23` |
| Inclinación de cámara | 1e-3 rad antes de la vertical (`PITCH_LIMIT`), porque en el polo la base de proyección se colapsa | `src-tauri/crates/cam-view/src/camera3d.rs:26` |
| Distancia de cámara | entre `1` mm y `100_000` mm | `src-tauri/crates/cam-view/src/camera3d.rs:29`, `:32` |

La retícula cubre el stock en celdas enteras, así que su área puede exceder la del job hasta una celda
por lado; todos los volúmenes se miden sobre la retícula, nunca sobre el rectángulo nominal
(`src-tauri/crates/cam-sim/src/grid.rs:1-7`). Los objetivos de performance y los techos de escala de
producto viven en [NFR](../../architecture/nfr.md).

La vista 2D tiene sus propias constantes, todas en `boardView.ts`:

| Límite | Valor | Fuente |
|---|---|---|
| Escala de la vista | entre `MIN_SCALE` = `0.05` y `MAX_SCALE` = `500` px/mm | `src/lib/components/organisms/boardView.ts:59-60` |
| Rejilla menor y mayor | `1` mm y `10` mm; la menor se omite cuando quedaría a menos de `MIN_GRID_PX` = `4` px, y la mayor sube de década hasta separarse | `boardView.ts:63-69`, `:173-200` |
| Margen al encuadrar | `FIT_PADDING_PX` = `24` px | `boardView.ts:66`, `:80-107` |
| Tolerancia de cuerda al aplanar arcos | `ARC_FLATTEN_TOLERANCE_MM` = `0.01` mm, y nunca menos de `MIN_ARC_SEGMENTS` = `8` muestras | `src-tauri/src/board_geometry.rs:19`, `:22` |

## Lo que el preview NO hace

Leído del código, no supuesto:

- **La ventana 2D no simula.** Dibuja contornos, taladros como círculos de su diámetro y ranuras
  como líneas de extremos redondeados (`BoardCanvas.svelte:229-241`), todo en el plano del tablero:
  no hay campo de alturas, ni reproducción, ni desvíos. La simulación vive en la ventana 3D, que
  sólo pinta la malla ya proyectada y no re-deriva ninguna coordenada
  (`SimulationWindow.svelte:13-16`).
- **La vista 2D ignora el stock y la profundidad.** El payload `cam-board-geometry@1` no lleva
  espesor ni Z de ningún tipo (`BoardGeometryDto`, `src-tauri/src/board_geometry.rs:87-95`), así que
  el cursor publica `x`/`y` y no una altura (`PointerPosition`, `workbench.svelte.ts:5-14`).
- **Una capa oculta no se dibuja pero sigue contando para el encuadre.** El encuadre usa
  `BoardGeometryDto::bounds`, la unión de todas las capas, y el `visible` de cada capa solo decide si
  se traza (`board_geometry.rs:97-113`, `BoardCanvas.svelte:213`); ocultarla no reencuadra.
- **El barrido es geométrico, no físico.** Interpola la profundidad a lo largo del movimiento y remueve
  con la huella de la herramienta; no modela deflexión, vibración, desgaste, temperatura ni dinámica de
  máquina — el crate no tiene esos conceptos (`sweep.rs:1-20`, `heightfield.rs:1-5`).
- **El objetivo de mecanizado no es geométrico por operación.** La superficie autorizada de una PCB es
  el corte declarado más profundo de todo el documento
  (`max_pcb_cut_depth_mm`, `src-tauri/crates/cam-sim/src/target.rs:114`), y `target_for` lo dice: no es
  un objetivo *uncut* por operación (`target.rs:146-162`). La derivación de objetivos por operación
  figura como no implementada (`target.rs:1-5`).
- **La vista 2D tampoco edita.** Publica cursor y zoom en el store (`setPointerPosition`,
  `setViewportZoom`, `workbench.svelte.ts:206-217`) y no manda ningún comando.

## Depende de / lo usan

- **Usa**: `cam-move` (`MoveStream`, `Move`, `ToolShape`), `cam-model` (`Job`, `Frame`, `Document`),
  `cam-geom` (regiones, tolerancias), `cam-units`.
- **Lo usan**: el frontend Tauri
  para la vista 2D (`BoardCanvas.svelte` invoca `board_geometry` y rasteriza con `Canvas2D`) y para la
  vista 3D (`SimulationWindow.svelte` invoca `cam_simulation`); los tests
  de la CLI simulan programas para verificar que no chocan
  (`src-tauri/crates/cam-cli/tests/isolate.rs:219-220`, `src-tauri/crates/cam-cli/tests/cutout.rs:403-404`).
- La forma del payload `SceneSnapshotDto` se retiró con el comando; la de `BoardGeometryDto` y la de
  `CamOutputDto` están en [contrato de IPC](../../api/tauri-ipc.md).

## Ver también

[Flujos](flows.md) · [Contrato de IPC](../../api/tauri-ipc.md) · [NFR](../../architecture/nfr.md) ·
[Generación y post-proceso](../toolpath-generation-post/README.md) ·
[Contenedores](../../architecture/c4-containers.md)

## Open questions

- `Resuelto por el código actual`: la pregunta anterior sobre `scene_snapshot` («sirve una escena fija y
  no el documento abierto») ya no aplica — el comando y el visor 3D se retiraron, y el viewport pide
  `board_geometry` del documento (`src-tauri/src/lib.rs:293-301`).
- `TBD (owner: TBD)`: la derivación de objetivos por operación figura como no implementada
  (`src-tauri/crates/cam-sim/src/target.rs:1-5`) y hoy todo se mide contra el corte declarado más
  profundo del documento. Ninguna fuente fija cuándo llega el objetivo por operación.

## Archivos opcionales que este feature no lleva

`data.md` no existe aquí: la simulación no persiste nada — el campo de alturas vive en memoria y
`Document` no guarda resultado de simulación, así que `cam_output` calcula el estado en cada lectura
(`notRunYet` o `ran`, nunca un resultado cacheado; `src-tauri/src/lib.rs:1514-1536`); la vista 2D
tampoco persiste: su payload se deriva del documento en cada lectura. `states.md` tampoco: la reproducción tiene un cursor y una
velocidad, no una máquina de estados con transiciones que documentar, y la vista 2D tiene una
transformación de vista (escala y desplazamiento), no estados.
