---
title: Despliegue
owner: TBD
sources:
  - .github/workflows/**
  - scripts/check.sh
  - scripts/perf-board-compose.sh
  - justfile
  - src-tauri/tauri.conf.json
  - package.json
  - vite.config.js
  - svelte.config.js
  - src/routes/**
verified: 0c19419
status: current
---

# Despliegue

camcraft es una aplicación de escritorio: **no hay entorno de servidor**. Los dos entornos son la
máquina del desarrollador y el bundle que produce `pnpm tauri build`. El bundle se declara en
`src-tauri/tauri.conf.json`: `targets: "all"` (`src-tauri/tauri.conf.json:26`), identificador `me.jvegaf.camcraft` (`src-tauri/tauri.conf.json:5`),
versión `0.1.0` (`src-tauri/tauri.conf.json:4`) y el frontend servido desde `../build` (`src-tauri/tauri.conf.json:10`). El `version` del bundle es el
de `tauri.conf.json`, no el del workspace (`Cargo.toml:25`, `0.0.1`): son dos números distintos por
diseño y no se sincronizan en ninguna parte del árbol.

```mermaid
flowchart TB
    subgraph dev["Máquina del desarrollador"]
        vite["Vite dev server :1420<br/><i>pnpm dev</i>"]
        devhost["Host Tauri en modo dev<br/><i>pnpm tauri dev</i>"]
        local["just check<br/><i>scripts/check.sh</i>"]
    end

    subgraph ci["CI — .github/workflows/ci.yml"]
        gate["gate<br/><i>15 min</i>"]
        policy["policy<br/><i>5 min</i>"]
        changes["changes<br/><i>5 min</i>"]
        frontend["frontend — vitest<br/><i>15 min</i>"]
        rusta["rust-a — shard de suites<br/><i>30 min</i>"]
        rustb["rust-b — shard de suites<br/><i>30 min</i>"]
    end

    subgraph byhand["Sólo a pedido (workflow_dispatch)"]
        perf["perf<br/><i>scripts/perf-board-compose.sh</i>"]
        bench["bench<br/><i>check_regression.sh</i>"]
        parity["parity<br/><i>corpus de tests ignorados por defecto</i>"]
    end

    subgraph bundle["Bundle local"]
        build["pnpm tauri build"]
        artifact["Binario + instaladores<br/><i>targets: all</i>"]
    end

    vite --> devhost
    local --> gate
    gate --> policy
    gate --> changes
    gate --> frontend
    gate --> rusta
    gate --> rustb
    build --> artifact
```

| Entorno | Dónde corre | Lo despliega | Datos |
|---|---|---|---|
| Máquina del desarrollador | Local: `pnpm tauri dev` levanta Vite en `vite.config.js:18` (`vite.config.js:17-20`) y el host Tauri apunta a esa URL (`src-tauri/tauri.conf.json:8`) | El propio desarrollador, con `just tauri-dev` o `just run` (`justfile:41-46`) | Los del usuario, en su disco |
| Bundle de escritorio | Local: la máquina que ejecuta `pnpm tauri build` (`just tauri-build`) | El propio desarrollador | Los del usuario, en su disco |
| CI (verificación, no despliegue) | Runners `ubuntu-latest` de GitHub Actions (`.github/workflows/ci.yml:45,139,170,198,261`) | Push o pull request a `master`, y `workflow_dispatch` | Corpus y fixtures del repositorio |

## Flujo de CI

`just check` corre `scripts/check.sh`, el gate local, en este orden: worktree, docs, citas, estados de
GAPS, deuda, records, tooling, `pnpm lint`, `pnpm check`, `cargo check --workspace`, `cargo test
--workspace` y `pnpm test` (`scripts/check.sh:6-76`).

En CI el paraguas es el job `gate` (`.github/workflows/ci.yml:41-128`): depende por `needs` de
`changes`, `frontend`, `rust-a`, `rust-b` y `policy` (`ci.yml:43`), corre `if: always()` (`ci.yml:44`)
los tres chequeos baratos —forma del workflow (`ci.yml:57-58`), estados de GAPS (`ci.yml:63-64`) y
citas de la documentación (`ci.yml:71-72`)— y emite el veredicto (`ci.yml:78-128`), donde un
`skipped` sólo se acepta cuando `changes` dijo que no había Rust que probar.

- `policy` (`ci.yml:137-160`, 5 min): la forma del workflow, los invariantes del gate de bench, los
  estados de GAPS y las citas de la documentación viva. Sin dependencias y sin instalar nada.
- `changes` (`ci.yml:168-191`, 5 min): decide si el diff toca un input de Rust; **falla abierto** —
  ante un diff indeterminable imprime `rust=true` y corre todo.
- `frontend` (`ci.yml:196-224`, 15 min): `pnpm install --frozen-lockfile`, `pnpm codegen` y `pnpm test`.
- `rust-a` (`ci.yml:257-309`) y `rust-b` (`ci.yml:311-361`), 30 min cada uno: shards disjuntos del
  workspace por `RUST_CRATES` (`ci.yml:287`, `:341`), y cada uno separa construir de correr y suma los
  doctests. No queda ninguna exclusión: las dos que había —`cam-ui` y su binario `cam-desktop`— se
  retiraron con la ficha 143 porque necesitaban display (`ci.yml:253-254`).

A pedido, nunca por push:

- `perf` (`.github/workflows/ci.yml:489-520`): corre `scripts/perf-board-compose.sh`, el mismo gate
  de `just perf` (`justfile:82-83`, receta `perf`). Tres mediciones en release: composición por capa de
  cobre, importación completa de la placa y la capa recuperada (`scripts/perf-board-compose.sh:4-21`).
  Tarda ~35 s después del build y no entra en `just check` (`scripts/perf-board-compose.sh:28-31`).
- `bench` (`ci.yml:431-478`): los dos arneses de `src-tauri/crates/*/benches/check_regression.sh`. Se niega
  a comparar en un host que no sea el de referencia, porque los baselines son tiempos absolutos.
- `parity` (`ci.yml:368-382`): el corpus de `cam-geom/tests/parity.rs`, cuyos cuatro tests están
  `#[ignore]`d en la suite por defecto.

## Qué rutas viajan en el bundle

El bundle no empaqueta una página por ruta: `adapter-static` emite un único `index.html` de fallback
(`svelte.config.js:12-14`) y `ssr = false` (`src/routes/+layout.ts:5`) resuelve cada ruta en el
WebView (el comentario de `src/routes/ds/+layout.ts:6-9` dice lo mismo). Las rutas que la aplicación
sirve son todas las de `src/routes/`:

| Ruta | Pantalla |
|---|---|
| `/` | Workbench; monta `src/routes/workbench/+page.svelte` (`src/routes/+page.svelte:2-8`) |
| `/workbench` | Workbench |
| `/workspace` | Workbench, misma página |
| `/settings` | Abre `SettingsDialog` y vuelve a `/` (`src/routes/settings/+page.svelte:6-9`) |
| `/tool-library` | Abre `ToolLibraryWindow` y vuelve a `/` (`src/routes/tool-library/+page.svelte:6-9`) |

`ToolLibraryWindow` y `SettingsDialog` no son rutas: el layout raíz los monta una vez
(`src/routes/+layout.svelte:22-24`), así que existen en todas las pantallas. `/ds` y `/ds/[slug]` son
el catálogo del design system y **no** viajan en el bundle: `prerender = false` y su `load` responde
404 fuera de `pnpm dev` (`src/routes/ds/+layout.ts:11-16`).

## Distribución, versionado y rollback

No se documentan acá: viven en [deploy-and-rollback](../operations/deploy-and-rollback.md).

## Open questions

- Ningún archivo del repositorio firma ni notariza el bundle: `src-tauri/tauri.conf.json` no tiene
  configuración de firma. `TBD (owner: TBD)`.
- No hay una fuente que diga a qué canal se publica un build ni quién lo publica.
  `TBD (owner: TBD)`.
