---
title: Feature — Flujos de simulación y vista del tablero
owner: TBD
sources:
  - src-tauri/src/board_geometry.rs
  - src-tauri/crates/cam-sim/src/**
  - src-tauri/crates/cam-view/src/**
  - src-tauri/crates/cam-ui/src/view3d/**
  - src-tauri/src/lib.rs
  - src/lib/components/organisms/BoardCanvas.svelte
  - src/lib/components/organisms/boardView.ts
verified: 0c19419
status: current
---

# Flujos

Hay dos superficies y **no comparten el camino de datos**. Se documentan por separado porque
confundirlas es el error fácil: una dibuja el documento abierto en 2D y la otra simula un programa
sobre un campo de alturas y lo reproduce.

## Flujo A — ventana Tauri: el tablero dibujado con `Canvas2D`

`BoardCanvas.svelte` invoca `board_geometry` cuando cambia el documento abierto y rasteriza en un
`Canvas2D`: una `Path2D` por capa y tipo de primitiva, y el desplazamiento o el zoom solo vuelven a
trazarlas (`src/lib/components/organisms/BoardCanvas.svelte:197-244`, `:90-130`). El servidor lee el
documento en cada lectura, sin copia cacheada (`src-tauri/src/lib.rs:276-284`).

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

## Flujo B — shell de escritorio: simular y reproducir

El shell genera un `MoveStream` de preview desde el documento, crea el campo, lo barre y entrega todo
al panel, que reparte el tiempo en tramos por movimiento (`src-tauri/crates/cam-ui/src/view3d/shell.rs:531-560`,
`src-tauri/crates/cam-ui/src/view3d/playback.rs:326`).

```mermaid
sequenceDiagram
    autonumber
    actor U as Operador
    participant S as Shell
    participant PR as view3d::program
    participant HF as cam_sim::Heightfield
    participant SW as cam_sim::sweep
    participant P as Preview3d
    U->>S: pedir preview
    S->>PR: build_preview_stream(document, tools)
    PR-->>S: MoveStream + warnings (avances constantes)
    S->>HF: Heightfield::new(board, 0.5 mm)
    S->>SW: apply(stream, field)
    SW-->>S: Removal (descartado)
    S->>S: pcb_gouge_over_max_depth(field, max_depth, 0.01 mm)
    S->>P: Preview3d::new(field, stream, job)
    U->>P: avanzar dt
    P->>P: consume dt * speed de segundos del programa
    P->>HF: aplica el movimiento solo al cruzarlo entero
    P-->>U: superficie, herramienta, lectura de desvíos
```

Tres hechos que este flujo fija:

- **La reproducción y el reporte no pueden discrepar.** Un movimiento consume su longitud sobre el
  avance del segmento —penetración si solo baja, avance en el resto, arcos medidos sobre su propio
  círculo— y el campo al final es celda por celda el que produce `sweep::apply` sobre el stream entero
  (`src-tauri/crates/cam-ui/src/view3d/mod.rs:22-30`).
- **El tiempo es inyectado.** Nada del panel lee un reloj: `advance(dt)` es una función pura del delta
  que el host pasa, y la única lectura de reloj está en `Shell::show_in`, que le pide `stable_dt` a
  `egui` (`view3d/mod.rs:22-30`).
- **Un rápido que rams no se simula.** `sweep` lo reporta como `Crash` y no lo aplica; el preview no
  lleva lista de choques propia (`src-tauri/crates/cam-sim/src/sweep.rs:14-20`,
  `src-tauri/crates/cam-ui/src/view3d/playback.rs:376-380`).

## Falla y degradación

| Situación | Qué se ve | Fuente |
|---|---|---|
| `board_geometry` falla | el canvas escribe `Board geometry error: …`, vacía las rutas y deja de publicar zoom | `BoardCanvas.svelte:286-292` |
| el documento no tiene ninguna primitiva | el canvas escribe `No geometry in this document.` | `BoardCanvas.svelte:397-401`, `boardView.ts:212-221` |
| el documento está cerrado | no se pide nada y el viewport queda como estaba; `clearProject` limpia documento, selección, cursor y zoom | `workbench.svelte.ts:285-302` |
| el campo no se puede crear | el preview se descarta y queda un aviso en la barra | `src-tauri/crates/cam-ui/src/view3d/shell.rs:543-549` |
| el documento no produce ningún toolpath de preview | `preview = None`, con los avisos acumulados | `view3d/shell.rs:533-540` |
| un toolpath no se puede generar para el preview | se omite con un aviso, el resto se simula | `src-tauri/crates/cam-ui/src/view3d/program.rs:29-39` |

La línea `Scene error: …` que esta tabla listaba antes ya no existe: era el camino de
`scene_snapshot` y el comando se retiró junto con el visor de `three.js`.
