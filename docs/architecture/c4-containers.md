---
title: Contenedores (C4 nivel 2)
owner: TBD
sources:
  - src-tauri/src/**
  - src-tauri/Cargo.toml
  - src-tauri/crates/*/Cargo.toml
  - src-tauri/crates/cam-cli/src/**
  - src-tauri/crates/cam-desktop/src/**
  - src/routes/**
  - svelte.config.js
  - vite.config.js
verified: 730f398
status: current
---

# Contenedores (C4 nivel 2)

Los procesos desplegables del producto. Todos corren en la máquina del usuario: el host Tauri y la
SPA que carga son **un solo proceso**; `cam-cli` es un binario aparte sin ventana, y el servidor de
Vite sólo existe mientras se desarrolla. `cam-desktop` es el shell egui heredado.

```mermaid
flowchart LR
    user(["Usuario de PCB-CAM"])

    subgraph bundle["Bundle de escritorio (un proceso)"]
        webview["WebView del sistema<br/><i>SPA SvelteKit, adapter-static</i>"]
        host["Host Tauri<br/><i>src-tauri/src/lib.rs</i>"]
        domain["Crates del workspace<br/><i>cam-app, cam-store, cam-ops, cam-post, …</i>"]
    end

    dev["Servidor de desarrollo Vite<br/><i>vite.config.js:17-35</i>"]

    subgraph headless["Binarios sin ventana"]
        cli["cam-cli<br/><i>src-tauri/crates/cam-cli</i>"]
        desktop["cam-desktop (egui, deprecated)<br/><i>src-tauri/crates/cam-desktop</i>"]
    end

    user -->|"opera"| webview
    webview -->|"IPC de Tauri"| host
    host --> domain
    dev -.->|"sirve la SPA en :1420 durante el desarrollo"| webview
    user -->|"ejecuta desde una terminal"| cli
    cli --> domain
    user -->|"shell heredado"| desktop
    desktop --> domain
```

| Contenedor | Tecnología | Responsabilidad | Código | Desplegado como |
|---|---|---|---|---|
| Host Tauri | Rust, `tauri` 2 | Ventana, ciclo de vida, comandos IPC (`#[tauri::command]`), plugins `opener`/`dialog`/`log`; módulos propios `board_geometry` (placa 2D por capa) y `program` (G-code) | `src-tauri/src/main.rs:4-6`, `src-tauri/src/lib.rs:2237`, `src-tauri/src/board_geometry.rs`, `src-tauri/src/program.rs`, `src-tauri/Cargo.toml:20-36` | Proceso del bundle `pnpm tauri build` |
| SPA SvelteKit | Svelte 5, SvelteKit, adapter-static, Panda CSS | Interfaz: workbench (`/`, `/workbench`, `/workspace`), ajustes (`/settings`), librería de herramientas (`/tool-library`) y catálogo del design system (`/ds`, sólo desarrollo); `ToolLibraryWindow` y `SettingsDialog` se montan una vez en el layout | `src/routes/**`, `src/routes/+layout.svelte:22-24`, `svelte.config.js:11-19` | Estático embebido en el bundle (`frontendDist: "../build"`, `src-tauri/tauri.conf.json:10`) |
| CLI headless | Rust, `cam-cli` | Pipeline sin ventana: `validate`, `inspect`, `import`, `export`, `check`, `drill`, `cutout`, `program`, `isolate`, `ncc`, `postp validate`, `tools`, `parts`, `cutlist`, `report` y `script` | `src-tauri/crates/cam-cli/src/lib.rs:240-268` (despacho), `:7-9` (códigos de salida), `src-tauri/crates/cam-cli/src/main.rs:8-15` | Binario del workspace |
| Shell egui heredado | `eframe`/`egui` 0.37, `cam-ui` | Editor CAD de documento único; **deprecated**, no recibe trabajo nuevo — su estado real está en disputa (*Open questions*) | `src-tauri/crates/cam-desktop/Cargo.toml:16`, `src-tauri/crates/cam-ui/` | Binario del workspace; su retiro queda atado a la cadena del workflow nuevo (`odd/tasks/129-pcb-workflow-spine.md:3,18`) |
| Servidor de desarrollo Vite | Vite + plugin SvelteKit | Sirve la SPA con HMR en el puerto 1420; sólo desarrollo, `devUrl: http://localhost:1420` | `vite.config.js:17-35`, `src-tauri/tauri.conf.json:8` | Proceso local (`pnpm dev`), nunca empaquetado |

## Rutas de la SPA

Una sola ventana Tauri carga todas las rutas; ninguna es un proceso aparte. Las rutas de abajo se
resuelven en el navegador porque el build es SPA (`src/routes/+layout.ts:5`, `ssr = false`).

| Ruta | Archivo | Qué hace |
|---|---|---|
| `/` | `src/routes/+page.svelte` | Monta `workbench/+page.svelte`: la aplicación abre directo en el workbench, sin pantalla de inicio |
| `/workbench` | `src/routes/workbench/+page.svelte` | El workbench: handlers de los diálogos Tauri, puente de datos al montar y estado del documento |
| `/workspace` | `src/routes/workspace/+page.svelte` | Alias que monta la misma página del workbench |
| `/settings` | `src/routes/settings/+page.svelte` | Abre el diálogo de ajustes y vuelve a `/` con `goto('/', { replaceState: true })` |
| `/tool-library` | `src/routes/tool-library/+page.svelte` | Ventana de librería de herramientas: llama a `openToolLibrary()` y vuelve a `/`; el overlay lo dibuja `ToolLibraryWindow.svelte`, montado en `src/routes/+layout.svelte:24` |
| `/ds` y `/ds/[slug]` | `src/routes/ds/+page.svelte`, `src/routes/ds/[slug]/+page.svelte` | Catálogo del design system, sólo desarrollo: `prerender = false` y `load` responde 404 fuera de `pnpm dev` (`src/routes/ds/+layout.ts:11-16`) |

> Inferred: `/settings` y `/tool-library` existen como rutas para que la ventana se pueda abrir por
> URL o por enlace y quede un historial limpio, pero la interfaz que muestran no es una página: es un
> overlay montado en el layout, así que la ruta vuelve a `/` en el mismo tick.

## Capas del workspace (18 crates)

Las aristas salen de cada `src-tauri/crates/*/Cargo.toml` (dependencias normales, no las de
`[dev-dependencies]`). El agrupamiento por capas es el que la tabla de abajo justifica, y no es
estrictamente acíclico: `cam-ops` depende de `cam-excellon`, que es un lector de la capa de E/S.

```mermaid
flowchart TB
    subgraph base["Base: unidades, geometría, movimiento"]
        l1["cam-units, cam-geom, cam-move"]
    end
    subgraph modelo["Modelo y persistencia"]
        l2["cam-model, cam-store"]
    end
    subgraph operaciones["Operaciones, post-proceso, simulación"]
        l3["cam-ops, cam-post, cam-sim"]
    end
    subgraph io["Entrada y salida de formatos"]
        l4["cam-gerber, cam-excellon, cam-import, cam-export"]
    end
    subgraph aplicacion["Aplicación y UI"]
        l5["cam-app, cam-view, cam-cli, cam-ui, cam-desktop, camcraft (host)"]
    end

    l2 --> l1
    l3 --> l1
    l3 --> l2
    l3 -->|"cam-ops -> cam-excellon"| l4
    l4 --> l1
    l4 --> l2
    l5 --> l1
    l5 --> l2
    l5 --> l3
    l5 --> l4
```

| Capa | Crate | Dependencias internas verificadas (`Cargo.toml`) |
|---|---|---|
| Base | `cam-units` | ninguna: sólo `serde` (`src-tauri/crates/cam-units/Cargo.toml:10`) |
| Base | `cam-geom` | ninguna: sólo `thiserror` y `serde` (`cam-geom/Cargo.toml:10-11`); `cam-gerber` y `cam-excellon` figuran como `dev-dependencies` (`:21-22`), fuera del grafo de librería |
| Base | `cam-move` | `cam-units` (`cam-move/Cargo.toml:10`), `cam-geom` (`:11`) |
| Modelo | `cam-model` | `cam-units` (`cam-model/Cargo.toml:10`), `cam-geom` (`:11`) |
| Modelo | `cam-store` | `cam-units` (`cam-store/Cargo.toml:10`), `cam-geom` (`:11`), `cam-model` (`:12`); además `rusqlite` y `zip` (`:16-17`) |
| Operaciones | `cam-ops` | `cam-units` (`:10`), `cam-geom` (`:11`), `cam-move` (`:12`), `cam-model` (`:13`), `cam-excellon` (`:14`), `rayon` (`:16`) |
| Operaciones | `cam-post` | `cam-move` (`cam-post/Cargo.toml:10`), `cam-units` (`:11`), `cam-geom` (`:12`) |
| Operaciones | `cam-sim` | `cam-units` (`cam-sim/Cargo.toml:10`), `cam-geom` (`:11`), `cam-move` (`:12`), `cam-model` (`:13`) |
| E/S | `cam-gerber` | `cam-geom` (`cam-gerber/Cargo.toml:10`) |
| E/S | `cam-excellon` | `cam-geom` (`cam-excellon/Cargo.toml:10`), `cam-units` (`:11`) |
| E/S | `cam-import` | `cam-excellon` (`cam-import/Cargo.toml:10`), `cam-geom` (`:11`), `cam-gerber` (`:12`), `cam-model` (`:13`), `cam-units` (`:14`) |
| E/S | `cam-export` | `cam-geom` (`cam-export/Cargo.toml:10`), `cam-model` (`:11`), `cam-units` (`:12`); `cam-import`, `cam-gerber` y `cam-excellon` sólo en `dev-dependencies` (`:17-19`) |
| Aplicación | `cam-app` | `cam-units` (`cam-app/Cargo.toml:10`), `cam-geom` (`:11`), `cam-model` (`:12`), `cam-move` (`:13`), `cam-ops` (`:14`), `cam-store` (`:15`) |
| Aplicación | `cam-view` | `cam-units` (`cam-view/Cargo.toml:10`), `cam-geom` (`:11`), `cam-model` (`:12`), `cam-move` (`:13`), `cam-sim` (`:14`), `cam-app` (`:15`) |
| Aplicación | `cam-cli` | `cam-units` (`cam-cli/Cargo.toml:10`), `cam-geom` (`:11`), `cam-move` (`:12`), `cam-model` (`:13`), `cam-store` (`:14`), `cam-post` (`:15`), `cam-import` (`:16`), `cam-export` (`:17`), `cam-excellon` (`:18`), `cam-ops` (`:19`), `cam-app` (`:21`) |
| Aplicación | `cam-ui` | `cam-app` (`cam-ui/Cargo.toml:11`), `cam-cli` (`:15`), `cam-geom` (`:16`), `cam-import` (`:17`), `cam-model` (`:18`), `cam-move` (`:19`), `cam-ops` (`:20`), `cam-post` (`:21`), `cam-sim` (`:22`), `cam-store` (`:23`), `cam-units` (`:24`), `cam-view` (`:25`) |
| Aplicación | `cam-desktop` | `cam-app` (`cam-desktop/Cargo.toml:10`), `cam-ui` (`:11`), `cam-model` (`:12`), `cam-geom` (`:13`), `cam-ops` (`:14`), `cam-units` (`:15`) |
| Host | `camcraft` | `cam-app` (`src-tauri/Cargo.toml:29`), `cam-import` (`:30`), `cam-model` (`:31`), `cam-post` (`:32`), `cam-store` (`:33`), `cam-units` (`:34`), `cam-geom` (`:35`), `cam-move` (`:36`). El host **no** enlaza `cam-view` ni `cam-sim` (`:29-36`): hoy `cam-view` sólo lo usa `cam-ui` (`cam-ui/Cargo.toml:25`) y `cam-sim` aparece en `cam-ui` (`:22`) y como `dev-dependency` de `cam-cli` (`cam-cli/Cargo.toml:27`) y `cam-ops` (`cam-ops/Cargo.toml:20`) |

> Inferred: que `cam-ops` dependa de `cam-excellon` parece deliberado — las operaciones de taladrado
> necesitan el modelo de agujeros del lector en vez de una copia propia —, pero ningún comentario del
> manifiesto lo declara. La arista es un hecho verificado; la intención no.

## Open questions

- No hay una fuente que declare cuál es el contenedor "soportado" entre el bundle Tauri y el shell
  egui. `odd/tasks/129-pcb-workflow-spine.md:3,18` declara egui deprecated y lo retira cuando la
  cadena nueva esté viva; la fecha no está escrita. La tensión no la resuelve este documento: la fila
  «Shell egui heredado» lo declara sin trabajo nuevo, mientras
  `docs/features/simulation-preview/README.md:24` y `docs/planning/GAPS_CAMCRAFT.md:398` presentan
  `cam-ui` como la interfaz con el preview 3D integrado, y el código no decide la disputa — la
  capacidad de 3D y de simulación existe **sólo** ahí
  (`src-tauri/crates/cam-ui/src/view3d/mod.rs:199`) y el host del producto no enlaza `cam-view` ni
  `cam-sim` y contesta `NotAvailableInBuild` para simulación y export
  (`src-tauri/src/lib.rs:902-903`). De qué lado cae decide dos capacidades de la comparativa con
  FlatCAM (`C-DOC-29` y `C-DOC-34` en `docs/planning/flatcam-parity/01-documento-y-espacio.md`), así
  que la decisión es del owner. `TBD (owner: TBD)`.
- `cam-ui` depende de `cam-cli` (`cam-ui/Cargo.toml:15`) para el panel de scripting. Si ese borde se
  mantiene cuando `cam-ui` se retire no está escrito en ninguna fuente. `TBD (owner: TBD)`.
