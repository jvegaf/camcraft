# 147 — Tramo 4: la ficha de herramienta y el diagnóstico (O22–O23)

Dos olas del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.5), **5 gaps
`G-GEO-*`**, declaradas 390–780 líneas en 3 slices. Es lo que queda vivo de `03` después de S6: la ficha
de herramienta que cualquier toolpath necesita y el diagnóstico que el visor sigue mostrando. Ninguna ola
de este tramo autoriza geometría.

## Surfaces

- `src-tauri/crates/cam-store/` — la ficha de herramienta y la biblioteca (`tools.rs`, `tool_edit.rs`)
- `src-tauri/crates/cam-move/` — la huella de la herramienta en el barrido (`ToolShape`)
- `src-tauri/crates/cam-ops/` — lo que consume la huella y la ventana de tolerancia
- `src-tauri/crates/cam-geom/` — diagnóstico de contorno (auto-intersecciones, degenerados, hueco)
- `src-tauri/crates/cam-cli/` — `check` y el diagnóstico por entidad
- `src-tauri/src/` — registro IPC y DTOs de la ficha si hace falta
- `src/` — formularios de la biblioteca, snap por eje, chip de rejilla, panel de diagnóstico
- `docs/`, `odd/tasks/147-*.md`, `odd/tasks/INDEX.md`

## Specs

Cada criterio es **verbatim** del roadmap; el origen es la línea citada.

- **S1 · `G-GEO-07`** — «`ToolShape` cubre los siete `ToolKind`, o la generación rechaza nombrándolos los tipos que no puede barrer; simular una `ball-nose` de 6 mm deja una semiesfera de 3 mm de radio de punta y no un cilindro; el rechazo y la huella se verifican en la misma prueba.» (`07:494-509`)
- **S2 · `G-GEO-08`** — «La ficha guarda dos longitudes, con `tol_min <= tol_max` y `tol_min >= 0`; una ventana invertida se rechaza con su propia frase; exportar e importar la biblioteca reproduce la ventana.» (`07:494-509`)
- **S3 · `G-GEO-09`** — «La ficha guarda un destino de un conjunto cerrado; cambiar de destino no toca geometría ni avances; la biblioteca se agrupa u ordena por destino y una herramienta sin destino se informa como tal en vez de caer en un valor por defecto silencioso.» (`07:494-509`)
- **S4 · `G-GEO-13`** — «El paso es un número por eje que el snap respeta; cero desactiva esa clase de snap y el chip lo dice (`Grid —`); con el enlace activo, teclear X copia Y.» (`07:510-528`)
- **S5 · `G-GEO-15`** — «La shell muestra por entidad seleccionada: cerrado o hueco de apertura en mm, auto-intersecciones con coordenada y par de segmentos, y segmentos degenerados; los números coinciden con los de `cam-cli check` sobre el mismo documento.» (`07:510-528`)

## Tasks

- **T1 · O22, S1–S3** — La ficha de herramienta y su huella: `ToolShape` cubre los siete `ToolKind` (o
  la generación rechaza nombrando los que no puede barrer, con la huella de la `ball-nose` verificada en
  la misma prueba), la ventana de dos longitudes `tol_min <= tol_max` y `tol_min >= 0` con su rechazo y su
  round-trip por la biblioteca, y el destino de un conjunto cerrado con agrupado/ordenado y la ausencia
  informada. **Riesgo item 3** (`G-GEO-07` cambia la forma que el barrido produce). 2 slices.
  Route: writer. Commit: sí.
- **T2 · O23, S4–S5** — Paso de rejilla por eje que el snap respeta (cero desactiva esa clase y el chip lo
  dice; con enlace activo, teclear X copia Y) y el diagnóstico por entidad seleccionada (cerrado o hueco
  en mm, auto-intersecciones con coordenada y par de segmentos, degenerados) coincidiendo con `cam-cli
  check`. Depende de O12 (`gridX`/`gridY`/`snapMax`) y O9 (selección por entidad). Sin riesgo Task Size.
  1 slice. Route: writer. Commit: sí.

## Log

- **L1** — «vamos con el tramo 4» (2026-12-16), tras publicar y mergear el Tramo 3 en `master` (`8097016`)
  después de pagar DEBT-005/006/007 y cerrar el ciclo de O17 (#71, #72, #73).
- **L2** — **Riesgo**: S1 (`G-GEO-07`) es riesgo Task Size item 3 porque cambia la forma que el barrido
  produce (la `ball-nose` deja de ser un cilindro); S2–S5 no son de riesgo. Orden T1 → T2 (T2 depende de
  O12 y O9, ya en `master`).
- **L3** — Rama `feat/147-tramo4-herramienta-diagnostico` sobre `origin/master` (`8097016`); ficha 147
  y fila en `odd/tasks/INDEX.md`.

- **L4 — Cierre de O22 (`b759dbe`), S1–S3. Revisión nativa APROBADA en una ronda**
  (`review-acf63f1613d0c3a4`). S1: `ToolShape` gana `BallNose` y `CornerRadius` junto a `Cylinder` y `VBit` y
  `tool_shape` mapea los siete `ToolKind`; un kind sin su dato se rechaza nombrándolo en vez de barrerse como
  cilindro; la ball-nose de 6 mm deja una semiesfera de 3 mm, probado en el mismo test que el rechazo. S2:
  `tol_min`/`tol_max` opcionales en la ficha, columna SQLite con migración y `ToolEntry` del archivo, validados
  `tol_min <= tol_max` y `tol_min >= 0` con frase propia para la ventana invertida, y round-trip export/import.
  S3: `ToolDestination` de conjunto cerrado, opcional (ausente = ninguno, informado como tal); cambiarlo no
  toca geometría ni avances; la biblioteca ordena por destino con los sin-destino al final.
  **Nota de proceso**: el writer que lo implementó fue interrumpido antes de reportar; el árbol quedó completo y
  verde (`cargo check` limpio, `cargo test --workspace` 0 fallos) y lo verificó y commiteó el padre.
  **Avisos no bloqueantes de la revisión**: (a) la biblioteca ordena por el texto del slug y no por el orden
  declarado de `ToolDestination::ALL` (el test usa Isolation/Paint cuyos órdenes coinciden); (b) el test e2e de
  huella no prueba la huella de `CornerRadius` ni el rechazo de `Drill` sin ángulo incluido; (c) un slug de
  destino persistido que esta build no conoce se decodifica como `None` en silencio y un guardar lo escribe
  NULL — el import de archivo sí lo rechaza por nombre, la DB no.

- **L5 — Cierre de O23 (`cd31ae3`), S4–S5. TRAMO 4 COMPLETO: O22–O23.** S4: el bloque de unidades de
  la barra dice `Grid —` / `Rejilla —` cuando un paso de rejilla es cero (en vez de `Grid 0 mm`), y el
  diálogo de ajustes gana `Link grid axes`: con el enlace activo, teclear X copia el texto en Y; teclear
  Y sólo cambia Y. El enlace es ayuda de dibujo y **nunca se escribe** en el archivo de ajustes; el snap
  por eje no cambia (un X en cero ya desactivaba sólo X desde O12). S5: comando IPC nuevo `entity_check`
  que responde el diagnóstico de la entidad seleccionada calculado por **el mismo**
  `cam_geom::validate::inspect` con la misma tolerancia que imprime `cam-cli check` (así los números
  coinciden por construcción; nada se recalcula en TypeScript), y un organismo `EntityDiagnostics` que
  los muestra en el slot del inspector mientras hay entidad seleccionada, con el gap a 4 decimales, las
  intersecciones a 3 con su par de segmentos, los degenerados, limpio como `All vectors valid`, rechazo
  verbatim, y vuelta a `OperationInspector` al limpiar la selección; la petición se rehace al cambiar la
  revisión del tablero. La salida de `cam-cli check` no se tocó. Assess: riesgo `medium`,
  `reviewDue: false` (under budget). Suites: `cargo test --workspace` 143 objetivos ok; `pnpm vitest`
  615 en 50 archivos; lint y check limpios.

- **L6 — Cierre documental del Tramo 4.** Re-ancladas 116 citas de símbolo en 23 archivos de docs
  (moviendo sólo los números, localizando el contenido citado en el árbol actual). Documentado en
  `docs/api/tauri-ipc.md` el comando `entity_check` (petición, respuesta `cam-entity-check@1`, los tres
  códigos de rechazo, mismo `inspect` + tolerancia estándar que `cam-cli check`), el rechazo
  `tool_import_unknown_destination` y el recuento de comandos (44). `docs/features/tool-library` documenta
  la ventana de tolerancia, el destino de conjunto cerrado y la cobertura de `ToolShape` de los siete
  kinds; `data.md` la migración 4 y las 17 columnas. `01-documento-y-espacio.md` registra el chip
  `Grid —` con paso cero. Gates: citas strict 0 misses (365 matched), docs 259 archivos, deuda 7 filas.
  **Tramo 4 completo en código y documentado; sin publicar.**
