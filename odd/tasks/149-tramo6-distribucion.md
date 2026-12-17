# 149 — Tramo 6: distribución, la calculadora y las ventanas (O31–O33)

Tres olas del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.7), **3 gaps
`G-UI-*`**, declaradas 180–360 líneas en 3 slices. Cada una tiene su muro: son tres PRs pequeñas,
independientes entre sí, y ninguna se mezcla con el trabajo de superficie. La calculadora va después del
Tramo 3 y de O22 porque su criterio compara contra la derivación de la punta en V y lee la ficha; las
dos ventanas van después de O15 porque el informe de un fallo publica la ruta del log.

## Surfaces

- `src/` — la calculadora, el diálogo `About` y el diálogo de informe de fallo (componentes, ribbon, i18n)
- `src-tauri/src/` — registro IPC y DTOs: versión, esquema del documento, ruta del log
- `src-tauri/crates/cam-ops/` o `cam-app/` — sólo lo que la calculadora necesite para comparar con la derivación de `G-JOB-12`
- `docs/`, `odd/tasks/149-*.md`, `odd/tasks/INDEX.md`

## Specs

Cada criterio es **verbatim** del roadmap; el origen es la línea citada.

- **S1 · `G-UI-22`** — «Con diámetro y ángulo incluido, la calculadora da la profundidad para un ancho de corte pedido, y el número coincide con el que `cam-cli isolate` deriva de los mismos datos.» (`07:634-645`)
- **S2 · `G-UI-18`** — «El diálogo muestra la versión del manifiesto de Tauri y la del esquema del documento, y ninguna de las dos se teclea a mano.» (`07:646-656`)
- **S3 · `G-UI-17`** — «El comando abre un destino con la versión, el sistema y la ruta del log; sin log escrito el texto lo dice en vez de inventar una ruta.» (`07:657-668`)

## Tasks

- **T1 · O31, S1** — La calculadora de V-bit y avances: profundidad para un ancho de corte pedido desde diámetro y ángulo incluido, con **la misma ley** que `cam-cli isolate` deriva (la de `G-JOB-12`, O19), no dos fórmulas que coinciden hoy. Sin riesgo Task Size. 1 slice. Route: writer. Commit: sí.
- **T2 · O32, S2** — Acerca de: la versión del **manifiesto de Tauri** y la del **esquema del documento**, ambas leídas del código, ninguna tecleada. Sin riesgo. 1 slice. Route: writer. Commit: sí.
- **T3 · O33, S3** — Informar de un fallo: abre un destino con la versión, el sistema y la **ruta del log** (de O15), y sin log escrito lo dice en vez de inventar una ruta. Depende de O15 y O32. Sin riesgo. 1 slice. Route: writer. Commit: sí.

## Log

- **L1** — «arranca el tramo 6» (2026-12-17), tras publicar y mergear el Tramo 5 en `master` (`39ce9bd`) con CI verde.
- **L2** — Las tres son pequeñas e independientes (§3.7): se recorren en orden O31→O33. O31 depende de O22 (la ficha) y de la derivación de O19 (`G-JOB-12`); O33 depende de O15 (ruta del log) y O32 (versión). Ninguna tiene riesgo Task Size.
- **L3** — Rama `feat/149-tramo6-distribucion` sobre `origin/master` (`39ce9bd`); ficha 149 y fila en `odd/tasks/INDEX.md`.

- **L4 — Cierre de O31 (`784a0c7`), S1.** `Calculators` es un diálogo en el grupo App con el patrón existente (flag en
  el store, montado una vez en el layout, cierre por Escape/fondo): toma las **tres** entradas que la ley tiene
  (ancho de corte, ángulo incluido, punta), porque en el CLI el `--diameter` **es** el ancho objetivo y un cuarto
  campo sería inerte. El número sale de un comando IPC que llama al mismo `cam_ops::vbit_isolation_depth_mm` que
  aplica `cam-cli isolate`, nunca una fórmula re-escrita en TypeScript; un rechazo se muestra verbatim, un campo
  vacío o no finito se rechaza sin invocar, y la respuesta vieja se limpia al cambiar una entrada. El test del
  criterio maneja `cam_cli::run` sobre un documento real y compara el Z que imprime el post GRBL contra la
  respuesta exacta del comando (5e-4, medio dígito impreso), así calculadora y CLI quedan atadas a la misma ley.
  `src-tauri` llega a `cam-ops` por un re-export documentado en `cam-cli` porque su manifiesto está fuera de la
  superficie; una dependencia directa sería la alternativa de una línea. Assess: `medium`, `reviewDue: false`.
  Suites: `--workspace` verde, `pnpm vitest` 651, lint y check limpios.

- **L5 — Cierre de O32 (`6f078ac`), S2.** `About` en el grupo App abre un diálogo con el patrón de sus vecinos
  (flag en el store, montado una vez en el layout, cierre por Escape/fondo). Los dos valores vienen de un
  comando IPC de sólo lectura: la versión se parsea del **manifiesto de Tauri embebido** (`include_str!` +
  serde_json, cacheado en `OnceLock`), no de un literal del frontend ni de la versión del paquete, así que un
  bump sólo del manifiesto mueve el diálogo; el esquema es `cam_model::DOCUMENT_SCHEMA`. El test ata cada
  valor a su dueño (el manifiesto leído del directorio del crate y la constante del modelo), así que una
  cadena tecleada falla; el test del frontend responde valores que ningún literal podría llevar y afirma que
  las cadenas reales no están. Assess: `medium`, `reviewDue: false`. Suites: `--workspace` verde,
  `pnpm vitest` 657, lint y check limpios.

- **L6 — Cierre de O33 (`ccc08fb`), S3. TRAMO 6 COMPLETO: O31–O33.** `Report a bug` (grupo App, junto a About)
  abre un diálogo compuesto por un comando IPC de sólo lectura: la misma versión del manifiesto que lee About,
  el OS y arco del target de Rust desde `std::env::consts` (nunca tecleado en el frontend) y la ruta del log.
  **La ruta se informa sólo si el archivo existe** (`is_file`, no `exists`): sin log escrito el texto lo dice
  liso y la acción del opener está ausente; con log, `Open log location` lo revela por el plugin ya registrado
  y un fallo se muestra verbatim. El texto es un bloque seleccionable para copiar el reporte. Assess:
  `medium`, `reviewDue: false`. Suites: `--workspace` verde, `pnpm vitest` 665, lint y check limpios.

- **L7 — Cierre documental del Tramo 6.** 96 citas de símbolo re-ancladas (sólo los números; el gate estricto
  vuelve a 0 misses con 369 matched) y, en los casos donde el gate no juzga un extremo de la misma cita, se
  corrigieron también esos extremos pareados. Documentado en `docs/api/tauri-ipc.md` la sección nueva de la
  calculadora y la información de la app (`app_info`, `bug_report_info`, `vbit_isolation_depth`, sus DTOs,
  `logPath` nulo sin log y el código `vbit_depth_refused`, con el reconteo de comandos), en
  `08-superficie-de-comandos.md` las tres ventanas del grupo `App` y el estado de `G-UI-17/18/22`, en la
  página de toolpaths que la calculadora lee la misma ley de punta en V, y en `errors.md` que nunca se
  inventa la ruta de un log. Gates: citas strict 0 misses, docs 261 archivos, deuda 7 filas.
  **Tramo 6 completo en código y documentado; sin publicar.**
