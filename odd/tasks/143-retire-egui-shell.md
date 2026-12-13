# 143 — Retirar el shell egui (`cam-ui` + `cam-desktop`)

Decisión del humano (2026-12-13): el producto es el host Tauri. `cam-ui` es la interfaz egui
heredada, `cam-desktop` es su binario, y **nadie más las consume** — verificado con grep sobre todos
los `Cargo.toml`: sólo `cam-desktop` depende de `cam-ui`. Se retiran, con sus tres escenas visuales.

Esto paga `DEBT-003` por la vía que la política manda para clase 4: **arreglar el instrumento, no la
zona que falla.** Los dos tests rojos de `cam-ui` dejan de existir porque deja de existir la crate, no
porque se hayan reparado — el defecto real que escondían (el modal que se deslizaba) ya está arreglado
y documentado en `225dd0a`, así que no se pierde el hallazgo.

## Surfaces

- `src-tauri/crates/cam-ui/`, `src-tauri/crates/cam-desktop/` (baja completa)
- `Cargo.lock`, `Cargo.toml` (workspace), `src-tauri/Cargo.toml`
- `fixtures/ui/manifest.json` y los tres PNG de escenas `egui`
- `scripts/ui-review-sway.sh`, `justfile`
- `.github/workflows/ci.yml`, `scripts/ci-changed-paths.sh`, `scripts/check.sh`
- `docs/`, `odd/`, `README.md`

## Specs

- **S1** — `cam-ui` y `cam-desktop` desaparecen del árbol y del workspace; `cargo check --workspace`
  y `cargo test --workspace` compilan y pasan sin ellas. Origen: retiro decidido (L1).
- **S2** — Las tres superficies que sólo el egui cubría siguen cubiertas por el host, y eso se
  **verifica, no se asume**: `start-screen` (la cubre el host en `svelte-start-empty` /
  `svelte-start-recents`), `settings` (`src/routes/settings`) y `floating-shell` (el estudio flotante
  del workbench). Si alguna no estuviera cubierta, se dice antes de borrar nada.
- **S3** — Las tres escenas `egui` salen de `fixtures/ui/manifest.json` junto con sus PNG, y con ellas
  el arnés que sólo existía para capturarlas (`scripts/ui-review-sway.sh` y su receta del `justfile`).
  Lo que queda del gate visual cubre sólo el host.
- **S4** — La documentación deja de describir un producto que ya no existe: `docs/architecture/c4-containers.md`
  (que hoy declara `cam-ui` «heredado, deprecated, no recibe trabajo nuevo»), las páginas de features que
  atribuían superficies al egui, y —en el set de paridad— la **Puerta A del roadmap**, que queda
  **resuelta** con esta decisión y con su consecuencia escrita sobre las filas y criterios que dependían
  de ella. Toda cita `path:line` a los archivos borrados desaparece o se re-ancla: ninguna debe quedar
  colgando.
- **S5** — `DEBT-003` pasa a `pagada` con la evidencia de este cambio, y `DEBT-001` (el `--workspace`)
  queda **desbloqueada**: su dependencia era ese rojo. No se paga acá — se anota que ya se puede.
- **S6** — Los gates quedan verdes: `check-docs.sh`, `check-citations.sh --symbols-strict`,
  `check-gaps-states.sh`, `check-records.sh`, `check-debts.sh`, y la suite del workspace. Si retirar
  deja alguna referencia sin destino, se reporta en vez de borrarse a ciegas.

## Tasks

- **T1 · S1, S2, S3** — verificación de cobertura en el host, baja de las dos crates, del manifiesto, de
  los PNG, del arnés egui y de su receta; compilación y suite del workspace verdes. Route: writer.
  Commit: sí.
- **T2 · S4, S5, S6** — documentación, Puerta A resuelta, registro de deudas y los gates verdes, con el
  re-anclaje de toda cita que apuntaba a lo borrado. Route: writer. Commit: sí.

## Log

- **L1** — «2. cam-ui es solo egui ?» y después la elección explícita: **«Retirar cam-ui y
  cam-desktop»** (2026-12-13), sobre las opciones presentadas con el fixture y la captura delante.
- **L2** — Lo que la decisión arrastra, medido antes de escribir: de las seis escenas de
  `fixtures/ui/manifest.json`, tres son `egui` (`start-screen`, `floating-shell`, `settings`) y tres son
  del host. El fixture de `start-screen` no describía la pantalla real: es un artboard del diseño
  split-workbench, y por eso el gate comparaba la app contra un dibujo (83 % de píxeles distintos, sin
  que la app estuviera mal).
- **L3** — El host cubre las tres superficies: `src/routes/settings`, `src/routes/tool-library` y el
  estudio flotante del `workbench`. Por eso no hay porteo previo: se retira y se deja el gate visual
  cubriendo lo que el producto es.
- **L4 — entregada (2026-12-13).** T1 en `d7568dc` (las dos crates, sus tres escenas, el arnés egui y su
  receta fuera del árbol) y T2 en `c2cc11a` (la documentación que describía un producto que ya no existe)
  y `84b8ccb` (la Puerta A del roadmap resuelta y las filas que dependían de ella re-etiquetadas). Los
  totales del retiro, medidos con `cargo test --workspace`: **154 binarios y 1783 tests** antes,
  **141 y 1478** después, cero fallos en ambos lados, y la diferencia son exactamente los 13 binarios de
  `cam-ui`. El registro de deudas cierra con `DEBT-003` pagada y `DEBT-001` desbloqueada (no pagada:
  `scripts/check.sh` sigue sin `--workspace`), y la propia retirada produjo `DEBT-005`.
- **L5** — Tres decisiones quedan en manos del humano, no en las de una unidad: **C-GEO-41**, que declaró
  `ausente` la edición de geometría al retirarse el shell y necesita la reconciliación de alcance que la
  política manda para una decisión nueva; los `--exclude` del `justfile` (`DEBT-005`), que se pagan en la
  unidad que toque ese archivo porque hoy lleva trabajo sin commitear de otra; y las filas de paridad que
  el retiro re-etiquetó de `parcial` a `ausente` (C-DOC-29, C-DOC-34, C-GEO-31, C-GEO-32, C-GEO-41,
  C-EXP-22, C-EXP-33, C-JOB-24 y C-JOB-26, `07-roadmap-paridad.md:824`), que el humano puede discutir fila
  a fila sin reabrir la Puerta A.
