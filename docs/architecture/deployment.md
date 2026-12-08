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
verified: 7a02ad1
status: current
---

# Despliegue

camcraft es una aplicación de escritorio: **no hay entorno de servidor**. Los dos entornos son la
máquina del desarrollador y el bundle que produce `pnpm tauri build`. El bundle se declara en
`src-tauri/tauri.conf.json`: `targets: "all"` (`:26`), identificador `me.jvegaf.camcraft` (`:5`),
versión `0.1.0` (`:4`) y el frontend servido desde `../build` (`:10`). El `version` del bundle es el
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
| Máquina del desarrollador | Local: `pnpm tauri dev` levanta Vite en `:1420` (`vite.config.js:17-20`) y el host Tauri apunta a esa URL (`src-tauri/tauri.conf.json:8`) | El propio desarrollador, con `just tauri-dev` o `just run` (`justfile`) | Los del usuario, en su disco |
| Bundle de escritorio | Local: la máquina que ejecuta `pnpm tauri build` (`just tauri-build`) | El propio desarrollador | Los del usuario, en su disco |
| CI (verificación, no despliegue) | Runners `ubuntu-latest` de GitHub Actions (`.github/workflows/ci.yml:46,132,155,183,246`) | Push o pull request a `master`, y `workflow_dispatch` | Corpus y fixtures del repositorio |

## Flujo de CI

`just check` corre `scripts/check.sh`, el gate local, en este orden: worktree, docs, estados de GAPS,
records, tooling, `pnpm lint`, `pnpm check`, `cargo check --workspace`, `cargo test --manifest-path
src-tauri/Cargo.toml` y `pnpm test` (`scripts/check.sh:6-67`).

En CI el paraguas es el job `gate` (`.github/workflows/ci.yml:41-127`): depende por `needs` de
`changes`, `frontend`, `rust-a`, `rust-b` y `policy` (`:43`), corre `if: always()` (`:44`) los dos
chequeos baratos —forma del workflow (`:57-59`) y estados de GAPS (`:63-65`)— y emite el veredicto
(`:70-127`), donde un `skipped` sólo se acepta cuando `changes` dijo que no había Rust que probar.

- `policy` (`:129-150`, 5 min): la forma del workflow, los invariantes del gate de bench y los
  estados de GAPS. Sin dependencias y sin instalar nada.
- `changes` (`:152-178`, 5 min): decide si el diff toca un input de Rust; **falla abierto** — ante un
  diff indeterminable imprime `rust=true` y corre todo.
- `frontend` (`:180-212`, 15 min): `pnpm install --frozen-lockfile`, `pnpm codegen` y `pnpm test`.
- `rust-a` (`:241-294`) y `rust-b` (`:295-350`), 30 min cada uno: shards disjuntos del workspace por
  `RUST_CRATES`, y cada uno separa construir de correr y suma los doctests. `cam-ui` y `cam-desktop`
  quedan fuera porque necesitan display (`:214-216`).

A pedido, nunca por push:

- `perf` (`.github/workflows/ci.yml:473-504`): corre `scripts/perf-board-compose.sh`, el mismo gate
  de `just perf` (`justfile`, receta `perf`). Tres mediciones en release: composición por capa de
  cobre, importación completa de la placa y la capa recuperada (`scripts/perf-board-compose.sh:4-21`).
  Tarda ~35 s después del build y no entra en `just check` (`:28-31`).
- `bench` (`:415-471`): los dos arneses de `src-tauri/crates/*/benches/check_regression.sh`. Se niega
  a comparar en un host que no sea el de referencia, porque los baselines son tiempos absolutos.
- `parity` (`:352-413`): el corpus de `cam-geom/tests/parity.rs`, cuyos cuatro tests están
  `#[ignore]`d en la suite por defecto.

## Distribución, versionado y rollback

No se documentan acá: viven en [deploy-and-rollback](../operations/deploy-and-rollback.md).

## Open questions

- Ningún archivo del repositorio firma ni notariza el bundle: `src-tauri/tauri.conf.json` no tiene
  configuración de firma. `TBD (owner: TBD)`.
- No hay una fuente que diga a qué canal se publica un build ni quién lo publica.
  `TBD (owner: TBD)`.
