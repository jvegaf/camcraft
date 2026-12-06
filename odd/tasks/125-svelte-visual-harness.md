# 125 — el workbench Svelte no tiene gate visual, y las referencias que existen miden otra UI

`fixtures/ui/` guarda tres referencias canónicas, pero `scripts/ui-review-sway.sh` no levanta la app Svelte:
corre `CAM_UI_SCENE=<escena> cargo run -p cam-desktop` y espera una ventana `campilot`, que es una ventana
**eframe/egui** montando `cam_ui::Shell`. El workbench Tauri + Svelte —el que se entrega— no tiene ninguna
referencia visual, y `just ui-review` era un stub. Estado: `delivered` — el arnés existe, las tres
escenas están capturadas de la ventana Tauri real y las referencias se revisaron antes de commitearlas.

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
- **L4 (la prueba que habilitó todo, y los hallazgos que cambian el cómo).** Con `sway` 1.12, `grim`,
  `webkit2gtk-4.1` 2.54.4 y `tauri-cli` 2.12.6 disponibles, la pregunta era si WebKitGTK renderiza bajo
  `WLR_RENDERER=pixman`. **Sí, pero no con las variables que uno pondría por instinto**: con
  `WEBKIT_DISABLE_COMPOSITING_MODE=1` y/o `LIBGL_ALWAYS_SOFTWARE=1` la superficie **alterna entre un
  rectángulo de 2 colores y la UI real cada 1–2 s**, y 4 de 5 capturas con sleep fijo cayeron en gris. Sin
  ellas, el primer paint real llega en ~1,2 s y se queda. De ahí la regla del arnés: **la espera se detecta
  por contenido** (`identify -format %k` > 100 colores), nunca por sleep, porque una ventana puede existir 6 s
  y ser un gris de 2 colores.
  **Determinismo, medido**: dos arranques en frío del mismo estado difieren **0,007–0,016 %** de los píxeles
  (89–208 de 1 296 000) contra una tolerancia de **0,5 %**, y la única región que varía es el **HUD de FPS**
  (`FPS avg/min/1% low`). O sea que no hace falta congelar nada para poder medir, y así quedó escrito en el
  script en vez de quedar como folclore.
  **Estado determinista sin tocar `src/`:** la ruta se fija con un overlay de `TAURI_CONFIG`
  (`build.devUrl: null` + `url: "/workbench"`), y los recientes **no dependen de `$HOME` sino de
  `XDG_DATA_HOME`** (`app.path().app_data_dir()` + `"camcraft"`, `src-tauri/src/lib.rs:1236`): con un
  `XDG_DATA_HOME` fresco la lista es la declarada, y sembrar
  `…/me.jvegaf.camcraft/camcraft/recents.json` da una lista fija. Probado byte a byte: `$HOME` no influye.
  **Trampa de loop:** sway hereda `$SWAYSOCK`, así que la segunda captura del mismo shell moría al bindear el
  socket; el arnés desincroniza `SWAYSOCK` y `WAYLAND_DISPLAY` en cada lanzamiento.
  **Costo:** build del frontend 4 s + build del binario Tauri 3 s con `target/` caliente + 3,3 s por captura
  en frío. Lo caro en CI sería el build de Rust en frío (minutos) y las dependencias webkit.
- **L5 (lo que quedó declarado afuera, a propósito).** Tres escenas y no cuatro: **no hay escena de ribbon
  colapsado** porque colapsarlo requiere un click y no hay capa de interacción todavía; una escena que muestra
  algo distinto de su nombre es peor que una escena que no existe. Y **no se cablea a CI**: el arnés es local
  (`just ui-review`, `just ui-review-determinism`) porque meterlo en el runner implica build de Rust en frío
  más webkit, y esa decisión no la tomé por mi cuenta.
- **L6 (las referencias se revisaron antes de commitearlas).** Las tres capturas se miraron una por una y
  después se corrieron de nuevo contra sí mismas: **0,000 %** en las dos pantallas de inicio y **0,016 %** en
  el workbench. Recién ahí entraron a `fixtures/ui/`, como dice su `update_policy`.
- **L7 (dos rondas de revisión nativa, y qué quedó decidido).** El arnés se aprobó dos veces: linaje
  `review-9f3e0256d38a37d4` (el arnés y las referencias) y `review-5e9de5bcad2b4120` (la extracción del
  comparador), los dos con ack consumido. La primera ronda encontró cuatro defectos reales —comparación
  duplicada entera, escena inexistente reportada como «del otro renderer», `$sway_pid` sin guarda en el trap,
  y el test que permitía que la duplicación volviera— y quedaron cerrados con evidencia de mutación.
  La segunda encontró tres, también cerrados: el header del comparador afirmaba una tolerancia uniforme que el
  código no tiene, y el comparador y el diagnóstico de escena desconocida estaban pineados **sólo por grep**,
  no por comportamiento. Ahora se ejecutan de verdad sobre PNG sintéticos de 2×2 y sobre la rama real de
  escena desconocida (con stubs de `sway`/`grim`/`cargo`), 69 aserciones.
  **Lo que queda como decisión del owner y no se tocó:** el estilo `sway` (gate de egui) **no aplica el
  presupuesto de canal** que sí aplica el estilo `svelte`: un par con todos los píxeles bajo el piso por píxel
  pero con delta agregado alto pasa en uno y falla en el otro. Es comportamiento preexistente del arnés de
  egui, fielmente transportado; igualar los gates cambiaría veredictos y no lo hice por mi cuenta. Queda
  pineado como asimetría conocida, con el header diciéndolo.

- **L8 (cierre).** Mergeado en `f5e1b57` (PR #10). El arnés corre en local con `just ui-review <escena>` y
  `just ui-review-determinism`; los dos gates comparten `scripts/lib/ui-diff.py`; el manifest distingue
  `renderer` y cada arnés toma sus escenas. Tres referencias nuevas en `fixtures/ui/`, verificadas contra sí
  mismas a 0,000 % / 0,000 % / 0,016 % con tolerancia 0,5 %.
  **Queda abierto, por decisión y no por olvido:** (a) no está cableado a CI — meterlo pide build de Rust en
  frío más webkit en el runner, y hoy alcanza con correrlo a pedido; (b) no hay escena de ribbon colapsado
  porque colapsarlo requiere un click y no existe capa de interacción; (c) las fixtures del shell **egui**
  siguen derivando 45–89 % contra su UI actual, deuda preexistente; (d) el estilo `sway` del comparador no
  aplica el presupuesto de canal que sí aplica `svelte` — asimetría pineada como conocida; (e) tres copias de
  PNG sintético en el test llevan su porqué y una no, cosmético.
