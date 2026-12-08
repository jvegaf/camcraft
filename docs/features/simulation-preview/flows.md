---
title: Feature — Flujos de simulación y preview
owner: TBD
sources:
  - src-tauri/crates/cam-sim/src/**
  - src-tauri/crates/cam-view/src/**
  - src-tauri/crates/cam-ui/src/view3d/**
  - src-tauri/src/lib.rs
  - src/lib/components/organisms/BoardCanvas.svelte
verified: 4b193bf
status: current
---

# Flujos

Hay dos superficies de preview y **no comparten el camino de datos**. Se documentan por separado
porque confundirlas es el error fácil: una dibuja el documento simulado, la otra dibuja una escena fija.

## Flujo A — ventana Tauri: escena fija dibujada con three.js

`BoardCanvas.svelte` invoca `scene_snapshot` una vez al montar, recibe vértices, triángulos y caja del
stock, y los pinta con `THREE.Mesh`; el raycast de three.js resuelve el triángulo bajo el puntero
(`src/lib/components/organisms/BoardCanvas.svelte:87-96`, `:283-311`). El servidor no lee el
documento (`src-tauri/src/lib.rs:1053-1127`).

```mermaid
sequenceDiagram
    autonumber
    participant BC as BoardCanvas.svelte
    participant IPC as scene_snapshot
    participant HF as cam_sim::Heightfield
    participant V as cam_view::build_surface
    BC->>IPC: invoke("scene_snapshot")
    IPC->>IPC: canonical_job (100 x 100 x 20 mm)
    IPC->>HF: Heightfield::new(job, 1.0 mm)
    IPC->>HF: lower de un rectángulo fijo a -5 mm
    IPC->>V: build_surface(field, camera, stride 2)
    V-->>IPC: SurfaceMesh {vertices con depth, triangles}
    IPC-->>BC: SceneSnapshotDto {stock*, vertices, triangles, camera*}
    BC->>BC: three.js: Mesh, color por depth, OrbitControls
    BC-->>BC: click: rayo sobre la malla y setSelection({kind: "triangle"})
```

Lo que este camino **no** hace: no simula ningún programa, no conoce el documento abierto, no
reproduce movimiento y no informa desvíos. El HUD del viewport lo dice sin prometer nada: la tarjeta
nombra «3D Viewport» y muestra un solo triángulo seleccionado o «No selection»
(`src/lib/components/organisms/ViewportHud.svelte:40-53`), porque la selección del viewport es un
triángulo o nada. La retícula de `GridHelper` son celdas de escena, no milímetros, y el HUD evita
repetir la etiqueta «2D Board · Grid 1 mm» del diseño por eso
(`ViewportHud.svelte:6-18`).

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
| `scene_snapshot` falla | el canvas escribe `Scene error: …` y no dibuja | `BoardCanvas.svelte:89-91` |
| el campo no se puede crear | el preview se descarta y queda un aviso en la barra | `src-tauri/crates/cam-ui/src/view3d/shell.rs:543-549` |
| el documento no produce ningún toolpath de preview | `preview = None`, con los avisos acumulados | `view3d/shell.rs:533-540` |
| un toolpath no se puede generar para el preview | se omite con un aviso, el resto se simula | `src-tauri/crates/cam-ui/src/view3d/program.rs:29-39` |
