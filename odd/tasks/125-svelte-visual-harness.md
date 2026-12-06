# 125 — el workbench Svelte no tiene gate visual, y las referencias que existen miden otra UI

`fixtures/ui/` guarda tres referencias canónicas, pero `scripts/ui-review-sway.sh` no levanta la app Svelte:
corre `CAM_UI_SCENE=<escena> cargo run -p cam-desktop` y espera una ventana `campilot`, que es una ventana
**eframe/egui** montando `cam_ui::Shell`. El workbench Tauri + Svelte —el que se entrega— no tiene ninguna
referencia visual, y `just ui-review` sigue siendo un stub. Estado: `open`.

- `scripts/ui-review-sway.sh`
- `justfile`
- `fixtures/ui/manifest.json`
- `fixtures/ui/`
- `src/routes/workbench/+page.svelte`
- `odd/tasks/125-svelte-visual-harness.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `scripts/` — arnés nuevo o reescrito para la app Svelte
- `justfile` — el target `ui-review` que hoy imprime un TODO
- `fixtures/ui/manifest.json` y `fixtures/ui/*.png` — referencias y su contrato
- `src/routes/**` — solo si una escena necesita un estado de arranque determinista
- `odd/tasks/125-svelte-visual-harness.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (el agujero, medido).** Con `sway` 1.12 + `grim` instalados, las tres escenas del arnés actual fallan
  contra sus referencias: `start-screen` **75,5 %** de pixeles distintos, `floating-shell` **88,9 %**,
  `settings` **44,5 %**. La referencia más nueva (`floating-shell.png`) es del **2026-11-23**; `cam-ui/` y
  `cam-desktop/` cambiaron el **2026-11-28** (`3eccded feat(cam-ui): generate a program from the app bar`,
  `c0f41be`) y `cam-ui/` otra vez el **2026-11-30**. La rama que se estaba entregando no toca ni un archivo
  Rust (`git diff --name-only cb05583..HEAD -- src-tauri/ Cargo.toml Cargo.lock` → 0), así que la deriva es
  preexistente. Además `floating-shell` ya no fotografía un floating shell: devuelve la start screen con el
  diálogo «New project» abierto.
- **S2 (determinismo antes que referencias).** La misma escena, mismo branch, misma máquina, dio **91,2 %** y
  después **88,9 %**. La tolerancia del arnés es `max_pct=0.50` con piso por canal
  `UI_REVIEW_PIXEL_THRESHOLD=16` (`scripts/ui-review-sway.sh:229,259`). **Ninguna referencia nueva se
  re-pinnea hasta que dos corridas consecutivas del mismo estado den el mismo resultado** dentro de esa
  tolerancia: re-pinnear sobre una captura que varía deja un gate que se rompe solo.
- **S3 (la app que se entrega, no la que se dejó).** El arnés nuevo fotografía **la ventana Tauri real** del
  workbench Svelte bajo sway — camino C1 — y **no** un shim de `invoke` sobre un navegador. El shim sería más
  rápido y determinista, pero se convierte en una segunda fuente de verdad del contrato de comandos
  (`src-tauri` → `invoke`), que derivaría sin que nadie lo note.
- **S4 (escenas que dicen lo que capturan).** Cubre como mínimo: workbench con el ribbon **expandido**,
  workbench con el ribbon **colapsado**, start screen y settings. Cada escena arranca de un documento fijo y
  no depende de archivos del `$HOME` (la lista de recientes es una fuente de no-determinación): el estado se
  declara, no se hereda. El nombre de la escena y su `covers` en el manifest tienen que describir la captura
  real.
- **S5 (las fixtures de egui no se tocan acá).** Las tres referencias actuales y sus escenas quedan como
  están: ni se re-pinnean, ni se borran, ni se corrigen en esta ficha. Qué hacer con el shell egui —arreglar
  sus escenas o declararlas obsoletas— es una decisión aparte del owner, y esta ficha no la toma por él.
- **S6 (cierre con evidencia).** Dos corridas consecutivas de cada escena en verde y estables entre sí; el
  manifest actualizado con el artboard y el `covers` reales; `just ui-review` deja de imprimir un TODO y dice
  qué corre y qué no. Si el arnés queda fuera de CI, el documento lo dice y explica por qué (costo, webkit en
  el runner) en vez de dejarlo implícito: un gate que no corre no protege nada.

## Tasks

| ID  | Tarea                                                                                                   | Specs  | Ruta   | Commit |
| --- | ------------------------------------------------------------------------------------------------------- | ------ | ------ | ------ |
| T1  | Medir el determinismo: dos corridas del mismo estado y el delta entre ellas, antes de tocar referencias | S2     | worker | —      |
| T2  | Capturar la ventana Tauri real del workbench bajo sway (C1), con arranque esperado de forma explícita   | S1, S3 | worker | —      |
| T3  | Declarar las cuatro escenas con estado determinista y contenido fijo                                    | S4     | worker | —      |
| T4  | Cablear `just ui-review` y actualizar `manifest.json` con lo que cada escena captura de verdad          | S4, S6 | worker | —      |
| T5  | Cierre: dos corridas verdes y estables, decisión explícita sobre CI, verificador independiente          | S6     | parent | —      |

## Log

- **L1 (decisión del owner, verbatim).** «C · arnés del shell Svelte (recomendado)», elegida entre tres
  salidas: arreglar las escenas de `cam-ui`, re-pinnear las referencias como puente, o cablear el arnés del
  webview. La recomendación fue C por proteger la UI que se entrega, y empezar por el determinismo porque sin
  captura estable las otras dos se deshacen.
- **L2 (cómo se llegó acá).** Durante la [tarea 124](124-ribbon-toolbar.md) el L8 afirmó primero que las
  fixtures describían la barra de 48 px y que hacía falta `sway`/`grim` para regenerarlas. El L9 corrigió eso
  al mirar el arnés y una captura real: las fixtures son del shell egui. Los números de S1 y S2 salieron de
  correr el arnés: la primera corrida falló por el build de Rust dentro de la ventana de 30 s que el script
  espera la ventana (`floating-shell.app.log` termina en `Compiling cam-cli`); con `cargo build -p
  cam-desktop` previo, las tres escenas capturaron y difirieron.
- **L3 (por qué no se toca `cam-ui` acá).** Arreglar sus escenas es arreglar el gate de una UI que el producto
  ya dejó atrás: `cam-ui` son 6 784 líneas de shell egui y el workbench se entrega en Svelte. S5 lo deja
  fuera de alcance a propósito, para que esta ficha no mantenga vivo un gate que no protege lo que el usuario
  ve.
