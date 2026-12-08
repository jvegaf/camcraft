# 077 — Spike Tauri 2 + webview

Spike de viabilidad: Tauri 2 con webview para el chrome DS HTML/CSS y viewport 3D conectado a `cam-view`, para comparar contra GPUI con métricas comunes.

## Surfaces

- `spikes/tauri/`

## Specs

- **S1 (pedido original, verbatim).** «hay que sacar un plan para elaborar los dos spikes por dos agentes en paralelo, cada uno en su worktree, y luego sacaremos metricas y llegaremos a conclusiones»
- **S2 (confirmación, verbatim).** «si. preparalo todo»
- **S3 (slice vertical común, verbatim).** «Ventana desktop con theme dark/light tokens del DS. Start screen mínima (marca, New/Open, lista reciente mock o real). Un viewport con una escena fija exportada por `cam-view` (mismo fixture/escena). Cámara básica: orbit/pan/zoom. Un overlay UI sobre/junto al viewport (status o panel) para probar composición.»
- **S4 (scorecard común, verbatim).** «Fidelidad DS | Comparar start screen/panel contra `design/` (checklist visual: tipografía, spacing, radios, bordes, colores, estados) | Tauri debería ser alto; GPUI “aceptable sin CSS”. Viewport FPS | Escena fija, 60s, orbit continuo; reportar avg/min/1% low | >= 60 avg, sin stutters visibles. Input latency | Sensación/medición de orbit/pan/zoom y click | Sin lag perceptible. Integración `cam-view` | Esfuerzo y forma: directo Rust, serialización, o adaptación | Menos glue = mejor. Complejidad de build | Pasos desde cero, deps extra, CI Linux | Reproducible en <15 min. Tamaño/packaging | Binario/appimage/deb aproximado | Informativo. Riesgo técnico | Bloqueos encontrados, hacks, APIs inestables | Clasificar alto/medio/bajo. Costo de migración estimado | Por crate: reusar/rewrite/bridge | Semanas/persona grueso.»

## Tasks

| ID  | Tarea                                                                                                                                                       | Specs | Ruta     | Commit |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- | -------- | ------ |
| T1  | Bootstrap del spike en `spikes/tauri/`: app Tauri 2 que levanta en Linux, README con deps y comandos reproducibles                                          | S1,S2 | worktree | —      |
| T2  | Chrome DS: start screen mínima usando tokens/componentes derivados de `design/system.md` y `design/start-screen/03-split-workbench.html`; dark/light toggle | S2,S3 | worktree | —      |
| T3  | Viewport 3D: escena fija de `cam-view` renderizada en webview (WebGPU o WebGL, documentar elección) con orbit/pan/zoom                                      | S2,S3 | worktree | —      |
| T4  | Bridge Rust↔webview: comando/evento para cargar escena y estado de cámara/selección; overlay UI junto al viewport                                           | S2,S3 | worktree | —      |
| T5  | Medición y reporte: completar `spikes/tauri/REPORT.md` con scorecard S4, capturas/gif, bloqueos, comandos de reproducción                                   | S1,S4 | worktree | —      |

## Log

- **L1 (pedido original, verbatim).** «hay que sacar un plan para elaborar los dos spikes por dos agentes en paralelo, cada uno en su worktree, y luego sacaremos metricas y llegaremos a conclusiones»
- **L2 (confirmación, verbatim).** «si. preparalo todo»
- **L3 (preparación).** Documento de tarea creado. Spike hermano: 078 (GPUI). Regla de no-solape: código nuevo solo en `spikes/tauri/`; no tocar `crates/cam-ui`; no tocar `crates/cam-view` salvo cambio mínimo coordinado y declarado antes; `design/`, `fixtures/ui/`, `spikes/shared/` solo lectura.
- **L4 (reparación de la referencia de commit, 2026-12-08).** La fila de `INDEX.md` citaba `1b41dec` como commit de esta tarea, y ese objeto no existe en este repositorio: `git rev-parse --verify '1b41dec^{commit}'` responde `fatal: Needed a single revision`. El spike se corrió en worktrees y ramas que nunca se mergearon: `docs/planning/MIGRATION_TAURI.md` registra `feat/077-spike-tauri-webview` @ `1b41dec` y sus reportes bajo `.worktrees/077/`, y ni esa rama ni esos objetos están en este clon. Lo único que tocó `spikes/` acá es `2b0e50a` (`chore(spikes): prepare tauri and gpui evaluation spikes`, la preparación de L3: `spikes/README.md` y la plantilla de `REPORT.md` con «Estado: pendiente» y el scorecard S4 vacío); el directorio se retiró después en `24eaa31` (`scaffolding`) y su copia `prev/spikes` en `8a29b03` (`housekeepin`). Por eso la fila ya no promete un commit: cita `—`, el valor de «sin commit en este repositorio». El estado `delivered` se conserva porque la evaluación sí se hizo y su resultado es el que sostiene la decisión de [079-tauri-migration-plan.md](079-tauri-migration-plan.md); lo que falta acá es el commit de la rama, no el spike.
