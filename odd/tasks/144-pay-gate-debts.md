# 144 — Pagar `DEBT-001` y `DEBT-002`

Las dos deudas de clase 4 que quedan abiertas desde la ficha 142, y las dos que rompen el instrumento:
el gate local no corre lo que dice correr, y el linter que el gate invoca está rojo mientras CI no lo
mira. Se pagan en orden, no en paralelo, porque la primera cambia cuánto tarda el gate y la segunda
cambia qué corre CI.

## Surfaces

- `scripts/check.sh`, `scripts/tests/gate.sh`
- `biome.json`, `package.json`, `.github/workflows/ci.yml`, `scripts/tests/ci-workflow.sh`
- `docs/operations/`, `odd/debts.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 · `DEBT-001`: el paso de Rust de `check.sh` corre todo el workspace.** Hoy invoca
  `cargo test --manifest-path src-tauri/Cargo.toml` sin forma de workspace: dos binarios de test y 128
  tests, todos del host, mientras `--workspace` da 141 binarios. La forma correcta hoy es `--workspace`
  a secas (los dos `--exclude` que usaba el `justfile` nombran crates que ya no existen, y eso quedó
  registrado como `DEBT-005`). Origen: medido en la ficha 141, L18.
- **S2 · `DEBT-002`: el linter se separa por tipo de archivo y entra en CI.** `pnpm lint`
  (`biome check .`) da 98 errores en `master`: 62 en las 62 páginas de `docs/` y ~26 en `odd/`, más los
  de código. Los de documentación no son deuda de estilo: **el formateador de markdown destruye el
  frontmatter YAML** (`title/owner/sources/verified/status` pasa a lista suelta), que es la convención de
  esas páginas. Pagar esto es: (a) excluir `docs/` y `odd/` del formateador con la razón escrita, porque
  el formateador y la convención son incompatibles y la convención manda; (b) arreglar de verdad los
  errores de código que quedan; (c) **cablear `pnpm lint` en CI**, en el job que ya instala node — el
  candado va después del lote, nunca antes. Origen: medido en la ficha 142 y en `camcraft/debt-policy`.
- **S3** — Las dos filas del registro pasan a `pagada` con la evidencia del cambio, y la política queda
  diciendo lo que ahora es cierto: el gate local corre lo que promete y CI mira el linter.

## Tasks

- **T1 · S1** — `--workspace` en `check.sh`, su aserción en `scripts/tests/gate.sh` (hoy no hay ninguna que
  lo note), `local-setup.md` con la forma correcta, y `DEBT-001` a `pagada`. Route: writer. Commit: sí.
- **T2 · S2** — exclusión razonada en `biome.json`, lote de formato sobre el código, `pnpm lint` verde,
  cableado en el job `frontend` de CI con su aserción en `scripts/tests/ci-workflow.sh`, y `DEBT-002` a
  `pagada`. Route: writer. Commit: sí (Riesgo item 5: toca CI de todos).

## Log

- **L1** — «liquida deb1 y 2» (2026-12-13), después de la política y del retiro del egui.
- **L2** — El orden no es preferencia: `--workspace` hace que el gate local corra la suite completa, y
  arreglar biome cambia CI. Hacerlos a la vez deja un árbol donde no se sabe cuál de los dos rompió el
  gate si algo se pone rojo.
- **L3** — La trampa que hace que este pago sea delicado: `biome format --write` sobre `docs/` no
  «formatea», **rompe** 63 frontmatters. Por eso S2 separa en vez de reformatear: el linter tiene que
  dejar de mirar lo que no debe formatear, no doblar la documentación a su gusto.
- **L4 — entregada (2026-12-13).** T1 en `5af0e39` (`scripts/check.sh:57` corre `cargo test
  --workspace`, `scripts/tests/gate.sh:44` falla si el flag se cae, la forma nueva en
  `docs/operations/local-setup.md` y `DEBT-001` a `pagada`) y T2 en `d3a6ac2` (`!**/*.md` y
  `!.gentle-graph` en `biome.json`, el lote de formato sobre 7 archivos de `src/` más un error real de
  linter a mano, el paso `Run the biome linter` en el job `frontend` de CI con su aserción en
  `scripts/tests/ci-workflow.sh`, y `DEBT-002` a `pagada`); `9fa7720` re-ancló el recorrido del gate en
  `local-setup.md`. Los dos números que eran el punto del pago: el paso de Rust pasó de **3 objetivos de
  test y 128 tests** (14,6 s) a **141 objetivos y 1478 tests** (449 s en caliente, 495 s en frío), así que
  el gate local por fin corre lo que siempre dijo correr, y `pnpm lint` pasó de **392 archivos con 101
  errores** a **139 archivos con 0**, ya mirado por CI. El registro cierra con tres de sus cinco filas
  `pagada` (`DEBT-003` desde la ficha 143, más `DEBT-001` y `DEBT-002`); quedan abiertas `DEBT-004`
  (clase 3, el artefacto `%ADD10P`) y `DEBT-005` (clase 4, los dos `--exclude` del `justfile`).
