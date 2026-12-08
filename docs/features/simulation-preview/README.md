---
title: Feature — Simulación de remoción de material y preview 3D
owner: TBD
sources:
  - src-tauri/crates/cam-sim/src/**
  - src-tauri/crates/cam-view/src/**
  - src-tauri/crates/cam-ui/src/view3d/**
  - src-tauri/src/lib.rs
  - src/lib/components/organisms/BoardCanvas.svelte
  - src/lib/components/organisms/ViewportHud.svelte
verified: 4b193bf
status: current
---

# Simulación de remoción de material y preview 3D

Responde «qué le hace este programa a la pieza» sin tocar una máquina: barre el `MoveStream` sobre un
campo de alturas y dibuja el resultado. La entrada de la simulación es el movimiento que el emisor
correría, nunca la intención de una estrategia — un oráculo que vuelve a leer el intento que debe
verificar no es un oráculo (`src-tauri/crates/cam-sim/src/lib.rs:1-7`).

Casos de uso, uno por línea:

- Ver el desbaste de un programa con su reporte de volúmenes y desvíos, en el shell de escritorio
  (`Shell::set_preview`, `src-tauri/crates/cam-ui/src/shell/mod.rs:686`).
- Simular los toolpaths del documento abierto sin salir de la ventana
  (`Shell::simulate_pcb_preview`, `src-tauri/crates/cam-ui/src/view3d/shell.rs:531`).
- Reproducir el programa con un cursor y velocidad ajustable, quitando material a medida que avanza
  (`Preview3d::advance`, `src-tauri/crates/cam-ui/src/view3d/playback.rs:326`).
- Pintar el stock y su superficie en la ventana Tauri, que hoy dibuja una escena fija
  (`scene_snapshot`, `src-tauri/src/lib.rs:1130`).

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
    subgraph ui["cam-ui view3d"]
        pv["Preview3d y playback"]
    end
    field --> sweep
    grid --> field
    sweep --> target
    field --> mesh
    cam --> mesh
    mesh --> pv
    sweep --> pv
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `cam_sim::Heightfield` | El stock como un campo de alturas de superficie, en milímetros y en Z de máquina: la cara superior es `0`, una celda cortada es negativa, el fondo es `-espesor`. Una celda nunca sube ni baja del fondo | `src-tauri/crates/cam-sim/src/heightfield.rs:1-30` |
| `cam_sim::sweep::apply` | Barre cada movimiento del programa sobre el campo, por segmento y con la forma de herramienta de cada segmento | `src-tauri/crates/cam-sim/src/sweep.rs:53-70` |
| `cam_sim::target` | Deriva la superficie autorizada y reporta *gouge* (remoción de más) y *uncut* (material que quedó) | `src-tauri/crates/cam-sim/src/target.rs:114-144` |
| `cam_view::Camera3d` | Proyección perspectiva pura: órbita alrededor de un objetivo, sin pintar nada | `src-tauri/crates/cam-view/src/camera3d.rs:1-20` |
| `cam_view::build_surface` | Convierte un `Heightfield` en triángulos sombreados por profundidad, con decimación acotada | `src-tauri/crates/cam-view/src/mesh.rs:1-22` |
| `Preview3d` | Panel de escritorio: capas, reproducción, barra y lectura de desvíos; no autora ni toca el documento | `src-tauri/crates/cam-ui/src/view3d/mod.rs:1-30` |

## Límites que el código fija

Números que una constante del repositorio declara, no mediciones:

| Límite | Valor | Fuente |
|---|---|---|
| Celda por defecto de la simulación | `1.0` mm | `src-tauri/crates/cam-sim/src/grid.rs:17` |
| Tope de celdas de una simulación | `4_000_000` (32 MB de `f64`) | `src-tauri/crates/cam-sim/src/grid.rs:23` |
| Celda que usa el preview de escritorio | `0.5` mm | `src-tauri/crates/cam-ui/src/view3d/shell.rs:542` |
| Líneas de retícula del preview | `200` como máximo (`MAX_LATTICE`) | `src-tauri/crates/cam-ui/src/view3d/mod.rs:81` |
| Velocidad de reproducción | `60` s de programa por segundo de reloj, escala `1, 5, 20, 60, 200` | `src-tauri/crates/cam-ui/src/view3d/mod.rs:88`, `:95` |
| Inclinación de cámara | 1e-3 rad antes de la vertical (`PITCH_LIMIT`), porque en el polo la base de proyección se colapsa | `src-tauri/crates/cam-view/src/camera3d.rs:26` |
| Distancia de cámara | entre `1` mm y `100_000` mm | `src-tauri/crates/cam-view/src/camera3d.rs:29`, `:32` |

La retícula cubre el stock en celdas enteras, así que su área puede exceder la del job hasta una celda
por lado; todos los volúmenes se miden sobre la retícula, nunca sobre el rectángulo nominal
(`src-tauri/crates/cam-sim/src/grid.rs:1-7`). Los objetivos de performance y los techos de escala de
producto viven en [NFR](../../architecture/nfr.md).

## Lo que el preview NO simula

Leído del código, no supuesto:

- **La ventana Tauri no dibuja el documento.** `scene_snapshot` construye un job canónico
  (`canonical_job`, `src-tauri/src/lib.rs:1043`: 100 × 100 × 20 mm), baja un rectángulo fijo de
  20-80 × 30-70 mm en 5 mm y devuelve una cámara fija (`src-tauri/src/lib.rs:1053-1127`). No lee
  `AppState` ni el documento abierto.
- **La simulación de la ventana de escritorio no es la del programa emitido.** El preview arma su
  propio `MoveStream` con avance, penetración y husillo constantes —`100` mm/min, `30` mm/min,
  `18_000` rpm— y un diámetro de `1.0` mm cuando la herramienta no resuelve
  (`src-tauri/crates/cam-ui/src/view3d/program.rs:10-13`, `:123-125`, `:249-251`). No pasa por
  `cam_app::generate`, así que **no rechaza** un toolpath cuyos avances nunca se midieron: lo simula con
  números de relleno. Los toolpaths que no puede generar (`Panelize` y los que fallan) se omiten con un
  aviso, no abortan el preview (`program.rs:29-39`).
- **No hay reporte de choques en el preview.** `sweep` sí detecta un rápido que termina bajo la
  superficie (`Crash`, `sweep.rs:34-44`) y lo reporta en lugar de simularlo, pero el shell descarta el
  `Removal` que devuelve `apply` (`src-tauri/crates/cam-ui/src/view3d/shell.rs:550`) y la reproducción
  no lleva lista de choques propia, a propósito (`src-tauri/crates/cam-ui/src/view3d/playback.rs:376`).
- **El barrido es geométrico, no físico.** Interpola la profundidad a lo largo del movimiento y remueve
  con la huella de la herramienta; no modela deflexión, vibración, desgaste, temperatura ni dinámica de
  máquina — el crate no tiene esos conceptos (`sweep.rs:1-20`, `heightfield.rs:1-5`).
- **El objetivo de mecanizado no es geométrico por operación.** La superficie autorizada de una PCB es
  el corte declarado más profundo de todo el documento
  (`max_pcb_cut_depth_mm`, `src-tauri/crates/cam-sim/src/target.rs:114`), y `target_for` lo dice: no es
  un objetivo *uncut* por operación (`target.rs:146-162`). La derivación de objetivos por operación
  figura como no implementada (`target.rs:1-5`).
- **El preview no edita.** No emite `UiAction` ni tiene camino de vuelta del dibujo a la geometría:
  reproducir mueve un cursor, nunca el documento (`src-tauri/crates/cam-ui/src/view3d/mod.rs:12-20`).

## Depende de / lo usan

- **Usa**: `cam-move` (`MoveStream`, `Move`, `ToolShape`), `cam-model` (`Job`, `Frame`, `Document`),
  `cam-geom` (regiones, tolerancias), `cam-units`.
- **Lo usan**: el shell de escritorio (`cam-ui`, `cam-desktop`) y el frontend Tauri
  (`BoardCanvas.svelte` invoca `scene_snapshot` y dibuja con three.js); los tests de la CLI simulan
  programas para verificar que no chocan
  (`src-tauri/crates/cam-cli/tests/isolate.rs:219-220`, `src-tauri/crates/cam-cli/tests/cutout.rs:403-404`).
- La forma del payload `SceneSnapshotDto` y su comando están en
  [contrato de IPC](../../api/tauri-ipc.md).

## Ver también

[Flujos](flows.md) · [Contrato de IPC](../../api/tauri-ipc.md) · [NFR](../../architecture/nfr.md) ·
[Generación y post-proceso](../toolpath-generation-post/README.md) ·
[Contenedores](../../architecture/c4-containers.md)

## Open questions

- `TBD (owner: TBD)`: el preview de escritorio simula con avances constantes y un diámetro por defecto
  (`src-tauri/crates/cam-ui/src/view3d/program.rs:10-13`) mientras la generación real rechaza un
  toolpath sin datos medidos. Ninguna fuente dice si el preview debe pasar por
  `cam_app::generate` o si la diferencia es deliberada para ver algo aunque falte la biblioteca.
- `TBD (owner: TBD)`: `scene_snapshot` sirve una escena fija y no el documento abierto
  (`src-tauri/src/lib.rs:1053-1127`). No hay fuente que lo declare maqueta, provisorio o definitivo.
- `TBD (owner: TBD)`: la derivación de objetivos por operación figura como no implementada
  (`src-tauri/crates/cam-sim/src/target.rs:1-5`) y hoy todo se mide contra el corte declarado más
  profundo del documento. Ninguna fuente fija cuándo llega el objetivo por operación.

## Archivos opcionales que este feature no lleva

`data.md` no existe aquí: la simulación no persiste nada — el campo de alturas vive en memoria y
`Document` no guarda resultado de simulación, que es exactamente lo que publica `cam_output` como
`NotAvailableInBuild` (`src-tauri/src/lib.rs:758-783`). `states.md` tampoco: la reproducción tiene un
cursor y una velocidad, no una máquina de estados con transiciones que documentar.
