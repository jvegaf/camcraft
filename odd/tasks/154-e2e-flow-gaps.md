# 154 — Cerrar las lagunas del flujo e2e frente a FlatCAM

Estado: `open` — ficha abierta el 2026-12-24; documentación únicamente, sin código tocado todavía.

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
- **T7 · S7** — Consola de comandos y guardado del proyecto desde el workbench. Route: writer. Commit: `—`.
- **T8 · S9** — Recaptura de `fixtures/e2e/camcraft/`, actualización del README y del informe, y cierre de la ficha. Route: writer. Commit: `—`.

## Log

- **L1 (pedido original, verbatim).** «completalos todos de manera autonoma»
- **L2 (contexto).** Tras la comparativa `odd/reports/e2e-camcraft-vs-flatcam.md` (commit `fafb9c3`), quedaron seis lagunas ordenadas B1–B6 y seis advisories de la revisión `review-bfe9a04e4634786e` del flujo de capturas. El dueño pidió completarlos todos de forma autónoma.
