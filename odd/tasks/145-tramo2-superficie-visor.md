# 145 — Tramo 2: la superficie del visor (O7–O15)

Nueve olas del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.3), 21 gaps
`G-UI-*`/`G-DOC-*`, declaradas 2.270–4.290 líneas en 15 slices. S6 puso el confort del visor al principio
de la superficie de trabajo: es barato, se usa a diario y no depende de nada. El tramo entero es **un solo
carril** (ventana: la ribbon `RibbonToolbar.svelte` y el registro IPC `src-tauri/src/lib.rs`), y §5.2 lo
serializa: las olas se cierran una por una, en el orden de §3, que es el orden en que se cierran las
dependencias — O11 y O12 esperan a O10, y O14 espera a O9 y O10.

## Surfaces

- `src/` — frontend Svelte: página del workbench, ribbon, paneles browser/inspector, HUD, vista del tablero
- `src-tauri/src/lib.rs` — registro IPC: ajustes, comandos, ciclo de vida del documento
- `src-tauri/crates/cam-app/` — comandos de la app y sus tests
- `src-tauri/crates/cam-model/src/` — modelo del documento y ajustes (sólo O10/O12, si hace falta)
- `fixtures/corpus/` — sólo lectura, para la prueba de importación de O13
- `docs/features/`, `docs/planning/flatcam-parity/`, `odd/tasks/145-*.md`, `odd/tasks/INDEX.md`

## Specs

Cada criterio es **verbatim** del roadmap; el origen es la línea citada.

- **S1 · `G-UI-12`** — «Encuadrar con el tablero en 100×80 deja sus bordes dentro del lienzo con 24 px de margen y la misma escala en ambos ejes.» (`07:277-279`)
- **S2 · `G-UI-13`** — «Cada pulsación multiplica la escala por 1,5 y el encuadre se mantiene; veinte pulsaciones no cruzan el límite de 0,05–500 px/mm.» (`07:277-279`)
- **S3 · `G-UI-07`** — «Teclear (30, 40) deja ese punto en el centro del lienzo con el zoom intacto y un valor no numérico se rechaza sin mover la vista.» (`07:277-279`)
- **S4 · `G-UI-11`** — «Con tres capas, «mostrar todas» deja `visible: true` en las tres y el lienzo dibuja tres contornos; «ocultar todas» deja el lienzo con la rejilla y ningún contorno.» (`07:292-295`)
- **S5 · `G-UI-16`** — «Ocultar el HUD lo retira y el lienzo conserva su encuadre; mostrarlo lo devuelve con las mismas coordenadas que antes.» (`07:292-295`)
- **S6 · `G-UI-15`** — «Ocultar el browser deja el lienzo con el ancho liberado y el botón vuelve a mostrarlo; ocultar los dos paneles no deja ninguna zona muerta sobre el dibujo.» (`07:292-295`)
- **S7 · `G-UI-14`** — «El comando entra y sale de pantalla completa y la ribbon y el lienzo siguen ocupando el alto disponible; el estado no se escribe en el documento.» (`07:292-295`)
- **S8 · `G-DOC-05`** — «Un clic sobre un contorno selecciona su capa y su entidad, la fila correspondiente del browser queda seleccionada y un clic en vacío limpia la selección; un test de `boardView` sobre una coordenada conocida devuelve el id esperado y otro sobre el hueco devuelve ninguno.» (`07:308-310`)
- **S9 · `G-UI-19`** — «Dos clics sobre el lienzo dan la distancia en mm con la misma cifra que el HUD para las mismas coordenadas, y `Esc` cancela sin dejar trazo.» (`07:308-310`)
- **S10 · `G-UI-08`** — «`Ctrl+A` selecciona todas las capas visibles y `Esc` o el botón de vaciar deja el panel sin selección; con el documento vacío ambas responden sin error.» (`07:308-310`)
- **S11 · `G-DOC-01`** — «Cerrar la ventana y relanzar la app restaura tamaño, posición y tema; el archivo de preferencias lleva una etiqueta de versión y una desconocida se rechaza con código propio en vez de ignorarse. Test: un `settings.json` con `version: 99` hace que `get_settings` responda el código de versión y la UI arranca con los valores por defecto.» (`07:325-327`)
- **S12 · `G-DOC-03`** — «Un comando de la ventana instala un documento sin capas ni toolpaths con un stock de dimensiones positivas; después, `document_status` da `dirty: false`, `path: null`, `layerCount: 0` y `board_geometry` da `layers: []` con `bounds: null`.» (`07:325-327`)
- **S13 · `G-DOC-06`** — «Un comando de renombrado cambia `Layer.name` como paso de historial; `cam_context` devuelve el `effectiveName` nuevo, renombrar a un nombre repetido devuelve `DuplicateLayerName` y no escribe nada, y un deshacer restaura el nombre anterior.» (`07:325-327`)
- **S14 · `G-DOC-04`** — «Con `dirty: true`, `open_document`, `open_board_sources` y el nuevo documento vacío no sustituyen el documento sin una respuesta explícita; con autoguardado activo, un documento con ruta se escribe en disco sin intervención y un fallo de escritura no trunca el archivo previo.» (`07:339-340`)
- **S15 · `G-DOC-07`** — «Seleccionar una capa en el browser abre un formulario con al menos `role`, `side`, `color` y `visible` leídos de `cam_context`, y cada campo escribible tiene su comando con su test de rechazo.» (`07:339-340`)
- **S16 · `G-DOC-08`** — «Los ajustes declaran `gridX`, `gridY`, `snapMax` y `workspace`; con `gridX: 0.5` la rejilla menor mide 0,5 mm en un test de `gridStep` y con `snapMax: 0.05` un punto a 0,03 mm de la rejilla se ajusta mientras uno a 0,07 mm no; con `workspace: "A4"` el lienzo dibuja el rectángulo de la página.» (`07:353-355`)
- **S17 · `G-DOC-09`** — «Con `units: "in"` y `unitsPrecision: 3`, el HUD y la barra de estado muestran pulgadas con tres decimales mientras `board_geometry` sigue publicando milímetros; `get_settings` devuelve el valor escrito y un valor fuera de `mm`/`in` se rechaza con código propio.» (`07:353-355`)
- **S18 · `G-DOC-13`** — «Con `language: "es"` los textos del estado vacío, el HUD y la barra de estado salen en español, y un catálogo ausente deja la interfaz en inglés sin error; el test cambia la preferencia y compara el título del estado vacío.» (`07:353-355`)
- **S19 · `G-DOC-02`** — «Importar `fixtures/corpus/kicad-2l-simple` desde la ventana no bloquea el hilo de UI: durante la importación, `document_status` responde antes de que el comando de importación termine y la barra de estado muestra un progreso que cambia al menos una vez.» (`07:367`)
- **S20 · `G-UI-03`** — «Seleccionar una entidad y borrarla la quita del documento y del lienzo, es un paso de deshacer, y una entidad citada por un toolpath se rechaza nombrándolo.» (`07:378`)
- **S21 · `G-DOC-12`** — «Un pánico provocado en un comando deja una entrada con el mensaje en el archivo de log bajo el directorio de datos, y la ventana muestra el texto del error con la ruta del log; ambos se comprueban en un test que provoca el pánico y lee el archivo.» (`07:390`)

## Tasks

- **T1 · O7, S1–S3** — Encuadrar, zoom con paso y salto a coordenada. `G-UI-12`, `G-UI-13`, `G-UI-07`.
  No depende de nada; `fitToBounds` ya existe en la vista 2D. 1 slice. Route: writer. Commit: sí.
- **T2 · O8, S4–S7** — Visibilidad global, paneles, HUD y pantalla completa. `G-UI-11`, `G-UI-16`,
  `G-UI-15`, `G-UI-14`. No depende de nada, pero comparte ribbon e IPC con T3/T9. 2 slices.
  Route: writer. Commit: sí.
- **T3 · O9, S8–S10** — El lienzo resuelve hover y selección, medición y seleccionar todo. `G-DOC-05`,
  `G-UI-19`, `G-UI-08`. `G-UI-19` declara `C-DOC-26 (picking)`, que es el mismo trabajo que `G-DOC-05`;
  la dependencia es real aunque `G-UI-08` no la declare. 2 slices. Route: writer. Commit: sí.
- **T4 · O10, S11–S13** — Ciclo del documento y capas con identidad. `G-DOC-01`, `G-DOC-03`, `G-DOC-06`.
  **Riesgo item 1** (`G-DOC-01`: datos de preferencias que no se pueden rehacer). Raíz de la cadena
  `G-DOC-01 → G-DOC-08, G-DOC-09, G-DOC-13`. 1 slice. Route: writer. Commit: sí.
- **T5 · O11, S14–S15** — Autoguardado, aviso antes de descartar y propiedades de capa. `G-DOC-04`,
  `G-DOC-07`. **Riesgo item 1** (`G-DOC-04`: escribir en disco sin truncar el previo). Depende de T4.
  2 slices. Route: writer. Commit: sí.
- **T6 · O12, S16–S18** — Rejilla, snapping, unidades e idioma. `G-DOC-08`, `G-DOC-09`, `G-DOC-13`.
  Depende de T4 entera; comparte el archivo de preferencias con T4. 3 slices. Route: writer. Commit: sí.
- **T7 · O13, S19** — Trabajo largo con progreso y sin bloquear. `G-DOC-02` (tamaño L). No depende de
  nada técnico; conviene después de O3–O6 (ya cerradas) para que el corpus que se importa sea el que
  entra entero. 2 slices. Route: writer. Commit: sí.
- **T8 · O14, S20** — Borrar lo que se cargó no es autoría. `G-UI-03`. Depende de T3 (`G-DOC-05`, la
  selección) y T4 (`G-DOC-06`, la tabla de comandos de capa); toca la tabla de comandos y la ribbon.
  1 slice. Route: writer. Commit: sí.
- **T9 · O15, S21** — Fallo visible y reportable. `G-DOC-12`. No depende de nada; desbloquea O33.
  1 slice. Route: writer. Commit: sí.

## Log

- **L1** — «arranca el tramo 2» (2026-12-13), después de cerrar y publicar las fichas 142, 143 y 144
  (política de deuda, retiro del egui y pago de `DEBT-001`/`DEBT-002`). Autoriza ejecutar las olas O7–O15
  del roadmap de paridad.
- **L2** — Orden y serialización, leído de §5 del roadmap antes de escribir una línea: las nueve olas son
  el mismo carril (ventana) y §5.2 las serializa — la ribbon de una sola pestaña
  (`src/lib/components/organisms/RibbonToolbar.svelte:56`) y la página del workbench son la misma
  superficie, y O8/O9/O14 añaden comandos al mismo registro IPC (`src-tauri/src/lib.rs:2311`), «el par de
  archivos con más conflictos del plan». Por eso el tramo se recorre en el orden de §3 (O7→O15), que es el
  orden en que se cierran las dependencias, y no se lanzan olas en paralelo aunque seis de ellas no tengan
  dependencia lógica: compartan superficie física.
- **L3** — Las dos olas con riesgo Task Size item 1 son T4 (`G-DOC-01`, el archivo de preferencias con su
  etiqueta de versión) y T5 (`G-DOC-04`, autoguardado que escribe en disco). Ambas tocan datos del usuario
  que no se pueden rehacer, así que llevan su propia revisión y su commit aislado.
- **L4** — Puerta A ya resuelta (ficha 143): la ventana del producto es el host Tauri y no hay otra
  superficie, así que los criterios de O7, O8, O9, O14 se leen como están y tienen un solo referente.
- **L5 — Cierre de O7 (`b0773a9`).** Los tres criterios verdes con RED observado (7 fallas) antes de que
  existiera la superficie de comandos. **No hizo falta IPC**: `fitToBounds` y `zoomAt` ya estaban en el
  núcleo geométrico, pero el transform vivía como local de `BoardCanvas.svelte` y nada lo comandaba. Se
  agregaron `ZOOM_STEP = 1.5`, `centreOn` y `parseJumpTarget` puros; un registro de comandos que el lienzo
  publica al montar (`boardViewCommands.ts`); un marco de vista publicado para que encuadre/zoom/salto sean
  estado observable y no internals del lienzo; y una pestaña `View` aditiva en la ribbon (`Zoom fit`,
  `Zoom in`, `Zoom out`, `Jump to location`) con Home intacta. Suite completa 459 passed. Dos cosas quedan
  dichas para la revisión: la pestaña `View` es UI nueva que el artboard (`1 pestaña · 4 grupos`) no
  dibuja, y la ribbon colapsada ahora muestra la fila mini de la pestaña activa (Home por defecto, así que
  el pin de paridad sigue en verde).

- **L6 — Cierre de O8 (`af573e5`).** Los cuatro criterios verdes con RED observado (7 fallas) antes de la
  superficie. Hallazgo que ahorra trabajo: **S4 no necesitó IPC nuevo** — `layer_set_visible`
  (`src-tauri/src/lib.rs:1317`) ya existía y «mostrar todas» se resuelve como dos comandos de lote que
  llaman al existente por cada capa que no está ya en el estado pedido. Lo único que sí hizo falta en el
  host fue `window_set_fullscreen` (`:2373`), registrado como **última** entrada de `invoke_handler`
  (`:2362`) para no mover ninguna línea citada por encima. El estado de chrome (HUD, browser, inspector,
  pantalla completa) vive en un módulo hermano, `workbenchView.svelte.ts`, y no en `WorkbenchState`:
  agregar campos ahí movería `workbench.svelte.ts:535-552`, citado por `docs/features/document-workspace/*`
  — la misma restricción que O7 ya había encontrado en el registro IPC. El «ancho liberado» de S6 es real
  porque `WorkbenchTemplate.svelte` deriva la combinación de paneles y `src/lib/ds/templates.ts` gana una
  variante `panels`, en vez de dejar una zona muerta. Suite completa 471 passed (47 files); `cargo test -p
  camcraft` 129 passed. Assess: riesgo `medium`, `reviewDue: false` (under budget). Queda dicha una deuda
  de clase 2: `docs/api/tauri-ipc.md` y los rangos del handler list en el roadmap quedaron desfasados por
  un comando nuevo, y `docs` estaba fuera de la superficie del writer.
  Nota de entrega: el tramo acumula 2.210 líneas en 3 commits, así que al publicar se entrega en PRs
  encadenados y no en un solo PR.

- **L7 — Cierre de O9 (`mxlq9wqu-11-6uj6` + `mxlqt7sk-12-zpm6`).** Los tres criterios verdes con RED
  observado en dos rondas (18 fallas y 13 fallas, capturadas verbatim). El hit-test vive como función pura
  en `boardView.ts` (`pickLayerAt`: sólo el trazo del contorno, no el área que encierra; taladros como
  discos, ranuras como cuerpo; orden de payload invertido para que gane la capa dibujada arriba; una capa
  oculta no posee nada), así que S8 se prueba sin DOM. `BoardCanvas` convierte un soltar-donde-se-presionó
  en clic (3 px de tolerancia, paneo excluido, `pointercancel` nunca es clic). S9 y S10 se apoyan en un
  canal nuevo, `workbenchView.layerSelection`, y **no hubo IPC ni Rust**, como se esperaba.
  **Defecto encontrado por el propio writer y cerrado dentro de la ola** (segunda ronda): `layerSelection`
  sobrevivía al cambio de documento y, como los ids de capa son posicionales (`l1`, `l2`, …),
  **colisionan entre documentos** — cargar otro tablero dejaba filas marcadas que nadie eligió. Se resolvió
  **podando** la selección contra las filas que `cam_context` publica (función pura + `$effect`
  idempotente), y no limpiando en el borde: el caso `path: null → null` de un documento sin guardar es
  invisible para `documentIdentity`, y la poda lo cubre igual porque se auto-cura al leer.
  `workbench.svelte.ts` quedó **sin tocar** en toda la ola, que es la prueba de que la decisión de O8
  (módulo hermano) era la correcta. Suite 507 passed (47 files); `pnpm lint` 143 files; `pnpm check` 0
  errores.
  Trampa registrada para futuras olas: **un comentario `//` entre bloques `{#snippet}` en markup de Svelte
  se compila como texto renderizado** — se probó con el compilador; va comentario HTML. El barrido de los
  organismos no encontró otros.

- **L8 — Cierre de O10 (`mxlqzfj5-14-2r4b`).** S11 y S13 nuevos; **S12 ya estaba implementada** y se
  verificó cláusula por cláusula sin tocar código (`new_document_impl` `lib.rs:944`, comando `:1136`,
  registrado `:2327`; el único hueco real era el conteo de capas/toolpaths *después* del comando, que se
  fijó con un pin nuevo sobre IPC). `New` de la ribbon **no** se cableó a `new_document`: `page.test.ts:565`
  sella que pide carpeta y no crea documento.
  **S11.** El archivo de preferencias gana etiqueta de versión y geometría de ventana; `load_settings`
  distingue tres desenlaces (sin archivo/ilegible/no parsea → valores por defecto; etiqueta de esta build
  → cargado; otra etiqueta → `VersionUnsupported`), así que un archivo de otro formato se **rechaza, no se
  adivina**. El rechazo lo responde `get_settings` (`settings_version_unsupported`, con la versión
  encontrada y la soportada en el mensaje) leyendo el archivo: el runtime **no guarda una segunda copia
  del motivo**, así que el diagnóstico no puede desincronizarse de lo que hay en disco. Un archivo sin
  etiqueta (formato previo) se acepta como versión 1 vía `serde(default)`: las instalaciones existentes
  no se rompen. Decisiones del padre respetadas: **cero dependencias nuevas** — tamaño y posición van
  dentro del mismo `settings.json`, no con `tauri-plugin-window-state`, porque S11 habla del archivo de
  preferencias en singular y un segundo almacén sin versión anularía la etiqueta; y **la captura al
  cerrar se saltea un archivo rechazado**, de modo que un archivo de una versión futura nunca queda
  pisado por datos de esta build (protección del riesgo item 1).
  **S13.** `Command::SetLayerName` sobre el molde exacto de `SetLayerVisible`, con `layer_rename` al final
  del handler (nada por encima se movió). Duplicado → `layer_name_duplicate` reusando el
  `DuplicateLayerName` que el modelo ya tenía; vacío → `layer_name_empty` con un `EmptyLayerName` nuevo
  que espeja el de `SetToolpathName`; un rechazo no escribe ni deja paso de historial. La UI de renombrado
  queda **diferida a T8** (toca el browser y la tabla de comandos).
  RED observado: 13 errores de compilación, cada uno nombrando una pieza faltante de la superficie nueva.
  GREEN: `cargo test -p camcraft` 143 passed (129 + 14). `cargo test -p cam-app -p cam-model`: 13 suites,
  0 fallos. `pnpm vitest run` 507 (sin cambio, no hubo frontend). `pnpm lint` 143 files; `pnpm check` 0.

- **L9 — Cierre de O10 (`fe17b4a`), tras dos transacciones de revisión nativa.** S11 y S13 nuevos; **S12
  ya estaba implementada** y se verificó cláusula por cláusula sin tocar código (`new_document_impl`
  `lib.rs:944`, comando `:1136`, registrado `:2327`; el único hueco real era el conteo de capas/toolpaths
  *después* del comando, fijado con un pin nuevo sobre IPC). `New` de la ribbon **no** se cableó a
  `new_document`: `page.test.ts:565` sella que pide carpeta y no crea documento.
  **S11.** El archivo de preferencias gana etiqueta de versión y geometría de ventana. `load_settings`
  separa **cuatro** desenlaces leyendo la etiqueta cruda antes de deserializar el esquema: sin archivo →
  `Defaults`; etiqueta de esta build → `Loaded`; otra etiqueta → `VersionUnsupported`; no se puede leer o
  no parsea → `Unreadable`. La captura al cerrar **escribe** `Defaults` y `Loaded` y **se niega** ante las
  otras dos. Decisiones del padre respetadas: cero dependencias nuevas (tamaño y posición en el mismo
  `settings.json`, no `tauri-plugin-window-state`) y un archivo que esta build no entiende nunca se pisa.
  **S13.** `Command::SetLayerName` sobre el molde de `SetLayerVisible`, con `layer_rename` al final del
  handler; duplicado → `layer_name_duplicate` reusando el `DuplicateLayerName` del modelo, vacío →
  `layer_name_empty`, y un rechazo no escribe ni deja paso de historial. La UI de renombrado queda
  diferida a T8.
  **Lo que costó, y es la lección del tramo**: cuatro defectos críticos y una regresión, todos reales, en
  dos rondas. (1) Un archivo de versión futura **con esquema cambiado** no parseaba y se clasificaba como
  «sin archivo», que es el único desenlace escribible: se lo pisaba con versión 1 al cerrar. (2) Una
  ventana cerrada **minimizada** guardaba geometría de relleno fuera de pantalla. (3) La primera
  corrección negó de más y un usuario **con** archivo válido nunca habría guardado geometría. (4) Un
  archivo **no-UTF-8** se leía como «sin archivo» y se lo pisaba igual. La causa común: la protección era
  más angosta que la promesa escrita al lado — se razonó sobre el caso previsto, no sobre el espacio de
  fallos del archivo. Ahora cada promesa es una rama con su test, no un comentario.
  Suites: `cargo test -p camcraft` 150 passed (129 + 21 nuevos); `cam-app`/`cam-model` verde; `pnpm
  vitest` 507; lint y check limpios. Revisión nativa **aprobada** y acuse consumado
  (`review-47477ac9ac26c3e6`); la entrega vuelve a la política normal del repo.
  **Follow-ups no bloqueantes que la revisión dejó dichos** (trabajo posterior, no corrigen este review):
  `persist_captured_geometry` escribe en disco pero no reasigna a `state.settings`, así que un update
  sólo-tema posterior puede volver a escribir geometría vieja (`lib.rs:2628-2629`); se captura con
  `outer_size` y se restaura con `set_size`, que fija el tamaño **interno**, así que la ventana crece por
  las decoraciones en cada arranque (`lib.rs:146`, `:2600`); `restore_window_geometry` no tiene test
  (`lib.rs:2592`); y el caso «archivo previo sin etiqueta carga como versión 1» tampoco (`lib.rs:194`).

- **L10 — Cierre de O11/T5a (`e1448e6`), S14.** La barrera de descarte vive en el **borde del comando**:
  `new_document`, `open_document` y `open_board_sources` aceptan `confirmed: Option<bool>` (ausente = no
  confirmado) y se niegan con `document_unsaved` **sin escribir nada** cuando el documento está sucio;
  en los dos comandos de archivo la negativa ocurre antes de leer o importar. La página pregunta con el
  diálogo del host y sólo un sí explícito reintenta con `confirmed: true`; un rechazo re-muestra el aviso
  y no reintenta.
  La pregunta es **veraz por comando**: `open_document`/`new_document` sustituyen y ofrecen descartar;
  `open_board_sources` **fusiona**, así que su aviso dice que la importación se suma al documento abierto
  y que los cambios sin guardar quedan. Un test prohíbe la palabra «Discard» en ese camino.
  Autoguardado: `SettingsDto.autosave: Option<bool>` (ausente = apagado) más el comando
  `autosave_document`, que guarda sólo si el flag está encendido, el documento sucio y hay ruta, reusando
  el camino atómico existente. Un fallo contesta `document_save_failed` y deja `dirty` en true — nada
  afirma «guardado». La página lo dispara cada 30 s mientras hay documento y limpia el intervalo al
  desmontar; el diálogo de ajustes gana una página `Document` para encenderlo (sin ella el flag no sería
  alcanzable). La propiedad de no-truncado ya se cumplía por `write_atomically` (temp + rename) y ahora
  tiene su prueba en `cam-store`: se sabotea el temporal como directorio y se afirma que el archivo viejo
  quedó idéntico byte a byte y se sigue cargando.
  **Ronda de revisión nativa (1)**: encontró tres hallazgos — dos eran el mismo (`confirmed` obligatorio
  sin nadie que lo pasara → Tauri rechazaba la llamada antes de que el comando corriera) y el tercero que
  el aviso de importación ofrecía un descarte que el comando no hace. Se corrigió pasando el argumento a
  opcional y volviendo veraz la pregunta; verificado que **no hay llamador de `new_document` en la UI**
  (el `New` de la ribbon pide carpeta por decisión sellada), así que no se inventó botón. Segunda ronda
  con validador dirigido: **aprobada** (`review-77c5f46f92d26de1`).
  Suites: `cargo test -p camcraft` 160; `cam-store` 13 en `document.rs`; `pnpm vitest` 522; lint y check
  limpios; `workbench.svelte.ts` ganó líneas y ninguna se borró.
  **Follow-ups no bloqueantes que la revisión dejó dichos**: el timer dispara `runAutosave()` sin esperar
  al anterior, así que una escritura trabada encola invocaciones que salen en ráfaga; y guardar
  preferencias son ahora **dos** mutaciones (`update_settings` del autoguardado y luego el tema) sin
  rollback: si la segunda falla, el autoguardado puede quedar activo aunque el diálogo reporte fallo.

- **L11 — Cierre de O11/T5b (`8d54f78`), S15.** `cam_context` publica `color` leído del campo del
  modelo, sin derivar ni inventar. Tres comandos nuevos sobre el molde exacto de `layer_set_visible` y
  `layer_rename` — `layer_set_role`, `layer_set_side`, `layer_set_color` —, cada uno con su mapeo de
  error (`layer_color_invalid` para un color que no es `#RRGGBB`; `layer_unknown` reusado), un rechazo
  que no escribe ni deja paso de historial, y un paso de historial al acertar. El bloque de detalles de
  una fila de capa se vuelve formulario con `role`, `side`, `color` y `visible`, y las filas vuelven de
  re-leer `cam_context`, nunca de parchear la fila local. Nombre, conteo de entidades y procedencia
  quedan de sólo lectura.
  Arreglo real que el comando nuevo destapó: la `each` de grupos de fuentes estaba keyed por `role` y
  tiraba `each_key_duplicate` apenas una edición de rol dejaba dos grupos del mismo rol no adyacentes.
  `workbench.svelte.ts` recibió tres adiciones mínimas in-place (dos campos de tipo y una línea de
  normalización) porque el color tiene que llegar a la fila; el resto se agregó al final. Ojo: el writer
  tocó también `src-tauri/crates/cam-app/tests/commands.rs`, que no estaba en la superficie declarada —
  son los tests de los comandos nuevos, en el mismo crate, y es lo que corresponde; lo anoto para no
  barrerlo bajo la alfombra.
  Suites: `cargo test -p camcraft` 171; `cam-app` commands 88; `pnpm vitest` 531; lint y check limpios.
  Assess: riesgo `medium`, `reviewDue: false` (under budget).

- **L12 — Cierre de O12/T6a (`85f2ccf`), S16–S17.** Ajustes con `gridX`, `gridY`, `snapMax`, `workspace`,
  `units` y `unitsPrecision`, todos `Option<…>` para que un guardado sólo-tema no los resetee; ausencia
  de campo resuelve a los defaults (rejilla 1 mm, sin snap, sin página, mm, 2 decimales) y **ambas
  respuestas de ajustes llevan los valores efectivos**, así el diálogo y el store no adivinan. La rejilla
  se dibuja por eje con `gridStep`; el snapping es `snapToGrid` puro (0.03 ajusta, 0.07 no; `snapMax: 0`
  nunca mueve); `workspace: "A4"` dibuja la hoja orientada según el aspecto del tablero. Con
  `units: "in"` y `unitsPrecision: 3` el HUD y la barra muestran pulgadas por un formateador compartido,
  y **`board_geometry` sigue publicando milímetros**, fijado con un test de Rust. `units` fuera de
  `mm`/`in` se rechaza con `settings_units_invalid` antes de reparar o escribir.
  **Ronda de revisión nativa**: halló que `workspace: Option<String>` colapsa «omitido» y «null», así que
  elegir «Off» no podía borrar un A4 guardado (el repair lo leía como «no lo mandé» y respondía éxito).
  Se corrigió con doble opcional y deserializador de presencia: `Some(Some("A4"))` pone, `Some(None)`
  borra, `None` conserva — con las dos caras probadas. Segunda ronda con validador dirigido:
  **aprobada** (`review-2ea046acfd07ab0d`).
  Suites: `cargo test -p camcraft` 177; `pnpm vitest` 560; lint y check limpios.
  **Follow-ups no bloqueantes dichos por la revisión**: valores fuera del dominio documentado (rejilla 0,
  decimales 7) se aceptan y persisten pero después `normalizeDisplaySettings` los mapea a default, así que
  el guardado aceptado y los efectivos pueden discrepar; y el refresh tras guardar es fire-and-forget —
  si `get_settings` falla, el diálogo cierra como si todo hubiera salido bien y el store queda viejo.

- **L13 — Cierre de O12/T6b (`3c06729`), S18.** `language` como campo de ajustes opcional en el cable
  (ausente = `"en"`), con caída a inglés al **leer** un valor desconocido y rechazo al **escribir** uno
  inválido con `settings_language_invalid`, sin tocar el archivo — la misma forma que fijaron las
  unidades. Catálogo mínimo con registros `en` y `es` y una única búsqueda, sin dependencias ni
  framework: el registro `en` reproduce byte a byte los textos de hoy, por eso todas las expectativas ya
  fijadas pasan sin tocarse. Las tres superficies que nombra el criterio leen su copia del catálogo y
  nada más se tradujo en esta ola. `catalogueFor` responde el registro inglés ante cualquier valor que
  su tabla no declare, así que un catálogo ausente degrada en vez de tirar. El selector vive en la página
  `Appearance` del diálogo, junto a `Theme`. **Ningún comando IPC nuevo**: el idioma viaja por
  `get_settings`/`update_settings`. Revisión nativa **aprobada** en una sola ronda
  (`review-093093c04e73a048`), sin bloqueantes; queda un aviso: `catalogueFor` busca directo sobre un
  objeto plano, así que un valor como `"constructor"` devolvería algo del prototipo en vez del inglés —
  brecha de robustez en el borde, no en el camino normal. Suites: `cargo test -p camcraft` 181;
  `pnpm vitest` 572 en 48 archivos; lint y check limpios.

- **L14 — Cierre de O13 (`3bd153b`), S19.** Etapa de importación en el runtime como **atómico junto al
  lock** (leerla no compite con el parseo ni con la aplicación): el comando publica `reading` antes del
  parseo sin lock, `applying` después del parseo y antes de tomar el lock para el intercambio, y la
  limpia en todo desenlace — éxito, rechazo de parseo, o rechazo de barrera que nunca la fijó. Un comando
  nuevo `import_progress` la responde sin lock; la página lo sondea mientras la promesa está pendiente y
  muestra la etapa por el mensaje que la barra **ya renderiza** (la barra y el store no se tocaron), con
  un guardia de generación para que un sondeo tardío no pise el resumen, el error ni el cancelado.
  `src-tauri/src/program.rs` cambió **una sola línea**: su helper de test construye el runtime entero.
  La prueba de que `document_status` responde durante la importación usa un handshake (tomar el lock
  después de leer la etapa y afirmar que sigue en `reading`); el writer la presentó como determinista,
  pero la revisión mostró que la aserción posterior depende del tiempo de parseo — es un handshake con
  margen ancho, no una garantía. Revisión nativa **aprobada** en una sola ronda
  (`review-50ef6f1cb78bf1d5`). Suites: `cargo test -p camcraft` 186; `pnpm vitest` 575 en 48 archivos.
  **Follow-ups no bloqueantes dichos por la revisión**: `ImportProgressTracker.start()` pisa `timer` sin
  limpiar el intervalo anterior, así que una segunda importación deja un intervalo huérfano sondeando
  cada 150 ms; el `AtomicU8` es único del proceso, así que dos importaciones concurrentes se pisan la
  etapa; y la prueba de handshake depende del tiempo de parseo.

- **L15 — Cierre de O14 (`9ffb9c1`), S20.** El comando de borrado **ya existía y estaba registrado**
  (`geometry_delete`, un paso de historial, con el rechazo que nombra los toolpaths); lo que faltaba era
  que la ventana pudiera **nombrar una entidad**. `board_geometry` publica ahora el `id` del modelo en
  cada contorno, taladro y ranura; `pickEntityAt` es puro y reusa el mismo recorrido que `pickLayerAt`
  (que ahora delega: la semántica de S8 queda igual porque es el mismo código). Un clic selecciona
  entidad y capa, el lienzo resalta exactamente la primitiva que un borrado quitaría, y un efecto de poda
  suelta una selección cuya entidad ya no está — la misma regla de auto-curación de las filas. `Delete`
  y `Backspace` (con guarda de entrada de texto) más un botón `Delete selection` en un grupo `Edit`
  nuevo llaman al comando registrado con un id: un comando, un paso de historial, sin segundo camino. Al
  acertar instala el documento y sube la revisión para que el lienzo redibuje sin la entidad; al rechazar
  muestra la frase del comando, que nombra el toolpath, y no instala nada. Sobre vacío no hace nada y no
  da error. `workbench.svelte.ts` **no se tocó**. El pin de JSON de `board_geometry` cambió sólo en el
  taladro (gana `id`, aditivo); el de documento vacío no se movió porque su payload no tiene capas.
  Assess: riesgo `medium`, `reviewDue: false` (under budget). Suites: `cargo test -p camcraft` 187;
  `pnpm vitest` 597 en 48 archivos.

- **L16 — Cierre de O15 (`30e1cf0`), S21. TRAMO 2 COMPLETO: O7–O15.** Un hook de pánico instalado una vez
  al arrancar escribe una línea por pánico en `<data_dir>/camcraft.log` (el mismo `data_dir` de
  `recitas.json`/`settings.json`/`tools.sqlite`); la entrada lleva el mensaje y dónde ocurrió, porque el
  hook ve la ubicación y el envoltorio que atrapa el unwind no. Se encadena al hook anterior y la
  escritura **falla suave**: sin `data_dir` o sin permiso, no tira ni aborta. Los **43 comandos** corren
  dentro de un `catch_command_panics` compartido, así que un pánico se vuelve un rechazo estructurado
  `command_panicked` cuyo mensaje es el texto del pánico **más la ruta del log**; la ventana lo muestra
  por el camino de rechazo que ya tenía, **sin tocar `workbench.svelte.ts` ni `StatusBar.svelte`**.
  `tool_kinds` fue el único comando cuya respuesta tuvo que ganar un brazo de rechazo, y su lista desnuda
  de éxito quedó pinneada. El test provoca el pánico por un comando sonda `#[cfg(test)]` envuelto por el
  mismo helper de producción (ningún pánico deliberado en código de producción), lee el archivo y afirma
  la entrada y el rechazo. Sin `data_dir` el hook no escribe y el rechazo igual lleva el texto, diciendo
  que no se registró. Revisión nativa **aprobada** (`review-a544938fe81b8038`) en una sola ronda; avisos:
  el rechazo afirma que el pánico quedó registrado aunque el hook haya descartado un fallo de escritura
  — con disco lleno o directorio sin permiso, el diagnóstico miente.
  Suites: `cargo test -p camcraft` 189; `pnpm vitest` 598 en 48 archivos; lint y check limpios.

- **L17 — Cierre documental del Tramo 2.** `b92562b`: 81 citas de símbolo re-ancladas en 21 archivos de
  docs (las líneas de `lib.rs` crecieron por las nueve olas), y `docs/api/tauri-ipc.md` documenta lo que
  el tramo agregó — ventana e importación, capas y autoguardado, `confirmed` con su rechazo
  `document_unsaved`, los campos nuevos de `SettingsDto` con sus códigos, `color` en `cam_context`, el
  `id` de entidad en las primitivas y la lista de handlers con su recuento. Cuatro referencias desnudas
  falsas en `document-workspace/data.md` se pagaron en la misma unidad, junto con la frase que decía que
  el DTO llevaba dos campos. `mxnst7ms-i-8zvu`: **`DEBT-006`** (clase 3) registra que el gate de citas
  saltea 528 referencias — 243 desnudas sin ancla y 284 ambiguas —, la forma de deuda clase 1 que este
  cierre pagó dos veces a mano. Verificación: citas strict 0 misses, docs 257 archivos, deuda 6 filas,
  registros 137 tareas. Suites al cerrar: `cargo test -p camcraft` 189; `pnpm vitest` 598 en 48 archivos;
  lint y check limpios. **Tramo 2 completo en código, documentación y deuda registrada; sin publicar.**
