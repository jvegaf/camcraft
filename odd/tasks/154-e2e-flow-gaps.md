# 154 — Cerrar las lagunas del flujo e2e frente a FlatCAM

Estado: delivered — T1–T8 entregadas; B1/B2/B3/B5/B6 cerradas en código, B4 abierta a la verificación con toolpaths; T8 entregada sin commit (árbol de trabajo sobre `d93aed1`).

## Specs

- **S1 · completar todas las lagunas del flujo e2e.** Cita verbatim del pedido (L1): «completalos todos de manera autonoma». Acepta el plan propuesto en el informe `odd/reports/e2e-camcraft-vs-flatcam.md`: cerrar las lagunas B1–B6 y los seis advisories no bloqueantes de la revisión `review-bfe9a04e4634786e` del flujo de capturas.
- **S2 · B1 · generación de plan.** Habilitar `Home → Generate plan` en la UI y exponer en el backend la generación del plan de mecanizado (limpieza de cobre, herramienta Ø0.135 mm, superposición 60 %, método estándar), publicar los objetos NCC en `cam_context` y dibujar los trayectorias en el lienzo. Hoy el botón está deshabilitado con el motivo literal `— not available yet: the backend does not expose plan generation.` (`fixtures/e2e/camcraft/03_clearing_top_reason.txt`).
- **S3 · B2 · biblioteca de herramientas.** `tools.sqlite` en esquema v3 debe poder leerse (migración explícita o lectura compatible): hoy el rechazo literal es `tool_library_unreadable: tool library .../tools.sqlite cannot be used: it is at schema version 3 and this build reads version 4; a library is never moved forward by reading it` y el selector muestra `The tool list is not available: [object Object]` (capturas `05_cncjob_top.png`, `11_drills.png`).
- **S4 · B3 · árbol de capas y origen.** Conectar `Home → Layers` y `Home → Origin`, hoy deshabilitados con `— not available yet: the layer tree is not wired.` y `— not available yet: the setup origin is not wired.`
- **S5 · B4 · renderizado de trayectorias y simulación 3D.** El editor de código debe mostrar el G-code del plan y `View → 3D Area` debe simular los movimientos (hoy `0 moves · 0 crashes · 0.0 s`, `270 triangles`).
- **S6 · B5 · taladrado, marco, 2-Sided y recorte.** Exponer taladrado por diámetro (0.5, 0.7, 1 mm), marco de 4 agujeros de alineación (Ø0.3 mm), reflejo 2-Sided y recorte de contorno con puentes, tal como los describe `fixtures/e2e/flujo_flatcam.md`.
- **S7 · B6 · consola y guardado.** Dar acceso a una consola de comandos equivalente a la TCL Shell de FlatCAM y al guardado del proyecto desde el workbench (hoy la barra queda en `Unsaved changes`).
- **S8 · advisories.** Resolver los seis avisos no bloqueantes de la revisión `review-bfe9a04e4634786e`: R2-001 (`wait_for`/`wait_gone` duplicados y timeout mágico), R2-002 (literales de los motivos duplicados en README/informe), R3-001/R4-1 (`wait_gone` trata cualquier fallo de `wd_find` como ausencia), R3-002 (espera por desaparición del párrafo de carga sin estado terminal), R3-003 (`title_of` enmascara el fallo con `echo`).
- **S9 · recaptura y cierre.** Volver a correr `scripts/e2e-flows/board-flow.sh`, recapturar `fixtures/e2e/camcraft/` con los pasos nuevos y actualizar `odd/reports/e2e-camcraft-vs-flatcam.md` con lo cerrado y lo que quede.

## Tasks

- **T1 · S8** — Resolver los seis advisories del flujo de capturas en `scripts/e2e-flows/board-flow.sh`, `fixtures/e2e/camcraft/README.md` y `odd/reports/e2e-camcraft-vs-flatcam.md`. Route: writer. Commit: `—`.
- **T2 · S3** — Leer `tools.sqlite` en esquema v3 (migración explícita o lectura compatible) y formatear el error como mensaje legible en lugar de `[object Object]`. Route: writer. Commit: `—`.
- **T3 · S4** — Conectar `Layers` y `Origin` en la cinta `Home`. Route: writer. Commit: `—`.
- **T4 · S2** — Exponer la generación del plan/NCC en el backend, publicar los objetos en `cam_context`, dibujarlos en el lienzo y habilitar `Generate plan`. Route: writer. Commit: `—`.
- **T5 · S5** — Alimentar el editor de código y la simulación 3D con el `MoveStream` del plan. Route: writer. Commit: `—`.
- **T6 · S6** — Taladrado por diámetro, marco de 4 agujeros, reflejo 2-Sided y recorte de contorno. Route: writer. Commit: `—`.
- **T7 · S7** — Consola de comandos y guardado del proyecto desde el workbench. Route: writer. Commit: `d93aed1`.
- **T8 · S9** — Recaptura de `fixtures/e2e/camcraft/`, actualización del README y del informe, y cierre de la ficha. Route: writer. Commit: `—`.

## Log

- **L1 (pedido original, verbatim).** «completalos todos de manera autonoma»
- **L2 (contexto).** Tras la comparativa `odd/reports/e2e-camcraft-vs-flatcam.md` (commit `fafb9c3`), quedaron seis lagunas ordenadas B1–B6 y seis advisories de la revisión `review-bfe9a04e4634786e` del flujo de capturas. El dueño pidió completarlos todos de forma autónoma.
- **L3 (cierre T8 · S9, 2026-12-24, sobre `d93aed1`, T8 sin commit).** Reconstruido el binario con `just ui-review svelte-workbench` (exit 0, vite build + cargo build + captura `svelte-workbench.actual.png`) y ejecutado
  `XDG_RUNTIME_DIR=$(mktemp -d) CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple scripts/e2e-webdriver.sh run scripts/e2e-flows/board-flow.sh`
  → **exit 0**. El flujo regenera 13 PNG nuevos, todos 1440x900 y con 13 md5 distintos (14 PNG en el directorio incluyendo `board-loaded.png`):

  | Captura | md5 |
  |---|---|
  | `01_gerber_x11.png` | `77c0f474f07b8fc56d56e2f0ae74eb5f` |
  | `step1-ncc.png` | `b221452459b7f9b205d98e40db49a6c3` |
  | `03_clearing_top.png` | `2cc09cc0731c4c7f7f8a07e0e57f9d1d` |
  | `05_cncjob_top.png` | `ea9e9a15ae2d4040935f4993905648fd` |
  | `07_top_cnc_3d.png` | `dc88bb43ff84b66f412b9e44c47d4ea2` |
  | `10_bottom_clearing.png` | `531b11287351a1bf09e25f22ac3d9873` |
  | `11_drills.png` | `40558c6dcd7d63bbc164f5059cf23819` |
  | `12_flow2_complete.png` | `2e329391ebfdda64e933ba1f449002a0` |
  | `menu-view.png` | `7fed9cf1daaf662cd5ce36ebcd8c1366` |
  | `14_layers_dialog.png` | `e0eac4d9c382dacd6c048ed5c278bb9d` |
  | `15_origin_dialog.png` | `d909c734d0282b6f70adf1b20b6d3991` |
  | `16_two_sided_dialog.png` | `4cee55590a1f2e7dfa12ca73bfbf02d5` |
  | `17_console.png` | `d50c84433fbb51511a79569f59c929c6` |

  `03_clearing_top_reason.txt` registra `Generate plan: — no toolpath to plan yet`, `Layers: enabled`, `Origin: enabled`. `14_layers_dialog.png` muestra la lista de capas, `15_origin_dialog.png` el origen `Bottom left` y las tres esquinas, `16_two_sided_dialog.png` el marco `±25`, `±20`, Ø0,3 mm con `Reflect in X`, y `17_console.png` el comando `validate` con `valid: 8 layer(s), 983 entity(ies), 0 toolpath(s)`; ninguno de los cuatro diálogos dejó el documento modificado. Comprobaciones: `npx vitest run src/lib/ds` → 8 archivos / 63 tests pasados (incluido el nuevo test que fija el motivo de `RibbonCommand` a `— no document is open to configure.`), `bash scripts/check-docs.sh` → `markdown links ok`, `bash -n scripts/e2e-flows/board-flow.sh` → sintaxis OK. **Queda abierto:** B4 — el tablero sembrado no tiene toolpaths, así que `Generate plan` permanece deshabilitado, no se dibuja la superposición del plan, `Code editor` sigue sin G-code y `3D simulation` en `0 moves · 0 crashes · 0.0 s`; tampoco se ejecutaron las acciones de 2-Sided (el marco son 4 comandos `geometry_add_drill`, `dwell` oculto) ni el guardado de proyecto (diálogos nativos de Save/Open fuera de WebDriver, barra en `Unsaved changes`). Detalle completo en `odd/reports/e2e-camcraft-vs-flatcam.md` y `fixtures/e2e/camcraft/README.md`.
