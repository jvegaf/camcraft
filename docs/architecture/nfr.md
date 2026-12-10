---
title: Requisitos no funcionales
owner: TBD
sources:
  - Cargo.toml
  - justfile
  - scripts/perf-board-compose.sh
  - .github/workflows/ci.yml
  - src-tauri/crates/cam-geom/tests/board_compose_time.rs
  - src-tauri/crates/cam-import/tests/folder.rs
  - src-tauri/crates/cam-geom/benches/check_regression.sh
  - src-tauri/crates/cam-ops/benches/check_regression.sh
verified: 0c19419
status: current
---

# Requisitos no funcionales

Este documento sólo cita números que una fuente del repositorio declara como medidos o como techo.
No hay SLO de producto, ni SLA, ni límite de escala escrito en ninguna parte del árbol: lo que existe
son **techos de regresión de performance** y **presupuestos de tiempo de CI**. Un techo de regresión
no es una promesa al usuario: dice cuánto puede crecer una medición host-relativa antes de que el
gate se ponga en rojo.

| Área | Objetivo | Cómo se mide | Fuente | Valor actual |
|---|---|---|---|---|
| Composición de una capa de cobre | ≤ 1.25× el tiempo release pineado | `cam-geom --release --test board_compose_time -- --ignored`, `Instant::elapsed` sobre la composición | `src-tauri/crates/cam-geom/tests/board_compose_time.rs:115,116,152` | Techo **2.78 s** (`top`, base 2.22 s) y **2.88 s** (`bottom`, base 2.30 s) |
| Importación de una placa entera | ≤ 1.25× el tiempo release pineado | Suma de los tiempos parse-plus-compose por capa de `import_folder` en `kicad-2l-simple` | `src-tauri/crates/cam-import/tests/folder.rs:716,750,796` | Techo **9.51 s** (base 7.61 s) |
| Regresión de benchmarks Criterion | +10 % relativo, sólo para benches de ≥ 1 ms | `check_regression.sh` parsea el intervalo `change:` de Criterion | `src-tauri/crates/cam-geom/benches/check_regression.sh:44`, `src-tauri/crates/cam-ops/benches/check_regression.sh:44,46` | `THRESHOLD_PCT=10`; los benches bajo 1 ms son informativos y nunca deciden el rojo |
| Costo de corrida del gate de performance | informativo, no gate | Reloj de pared del script completo | `scripts/perf-board-compose.sh:28-31` | ~35 s después del build, de los cuales ~4 s son la capa recuperada |
| Tiempo de CPU del perfil de tests | informativo | Comentario del manifiesto que justifica `[profile.test]` | `Cargo.toml:68-70` | Los tests de geometría en debug cuestan ~5× más que optimizados |
| Delta release → debug | informativo | Comentario del gate | `scripts/perf-board-compose.sh:9-10` | El mismo código es ~4.3× más lento en debug |
| Presupuesto de CI: paraguas `gate` | 15 min | `timeout-minutes` del job | `.github/workflows/ci.yml:46` | 15 min |
| Presupuesto de CI: shards de Rust | 30 min cada uno | `timeout-minutes` | `.github/workflows/ci.yml:246,300` | 30 min |
| Presupuesto de CI: `frontend` | 15 min | `timeout-minutes` | `.github/workflows/ci.yml:183` | 15 min |
| Presupuesto de CI: `perf`, `bench`, `parity` | 30 / 60 / 30 min | `timeout-minutes` | `.github/workflows/ci.yml:477,419,358` | 30, 60 y 30 min; sólo `workflow_dispatch` |
| Disponibilidad (SLO) | TBD | — | ninguna fuente | `TBD (owner: TBD)` |
| Latencia percibida por el usuario (p95 de importar / emitir) | TBD | — | ninguna fuente | `TBD (owner: TBD)` |
| Límite de escala (tamaño de placa, capas, agujeros, memoria) | TBD | — | ninguna fuente | `TBD (owner: TBD)` |
| Retención de datos | TBD | — | ninguna fuente | `TBD (owner: TBD)` |
| Backup / RPO / RTO | TBD | — | ninguna fuente | `TBD (owner: TBD)` |

## Perfiles de compilación

`Cargo.toml:61-66` define `[profile.release]` con `codegen-units = 1`, `lto = true`,
`opt-level = 3`, `panic = "abort"` y `strip = true`. Lo que implican:

- `lto = true` junto con `codegen-units = 1` es lo que hace que el número de release sea el número
  del producto: es el perfil en el que corren los dos gates de performance
  (`scripts/perf-board-compose.sh:58,87,115`) y por eso el mismo trabajo mide ~4.3× menos que en
  debug (`scripts/perf-board-compose.sh:9-10`).
- `panic = "abort"` significa que un pánico termina el proceso: no hay unwinding que un `catch_unwind`
  pueda recuperar en release.
- `strip = true` quita los símbolos del binario distribuido, así que un reporte de fallo de un bundle
  no trae backtrace con nombres.

`Cargo.toml:71-72` define `[profile.test]` con `opt-level = 2`: todos los tests del workspace se
compilan optimizados, y el comentario del manifiesto (`Cargo.toml:68-70`) dice que es porque los tests
de geometría en debug cuestan ~5× más. El costo es una recompilación del grafo la primera vez.

## Open questions

- **Disponibilidad.** No hay fuente: es una aplicación de escritorio, no un servicio, y ninguna
  decisión escribe un objetivo. `TBD (owner: TBD)`.
- **Latencia SLO.** Los únicos números de tiempo son techos de regresión medidos en un host quieto
  (`board_compose_time.rs:97-146`, `folder.rs:685-751`), explícitamente **no** promesas de latencia
  percibida. `TBD (owner: TBD)`.
- **Límites de escala.** No hay fuente que declare un máximo de placa, de capas, de agujeros ni de
  memoria. El corpus de `fixtures/` mide casos concretos, no un límite. `TBD (owner: TBD)`.
- **Retención.** No hay fuente: los documentos `.cmc` viven en disco del usuario y la app no impone
  política de retención. `TBD (owner: TBD)`.
- **Backup / RPO / RTO.** No hay fuente. `TBD (owner: TBD)`.
- El criterio "+10 % sólo bloquea desde 1 ms" está medido en el host de referencia
  (`src-tauri/crates/cam-ops/benches/check_regression.sh:46`), pero ningún documento fija cuál es ese
  host fuera de `odd/reports/ncc-regression.md`. `TBD (owner: TBD)`.
