# 132 — Ocultar y mostrar capas desde el browser

Convierte el glifo de ojo del browser de objetos CAM —hoy decorativo— en el control real de
visibilidad de cada capa, y conecta ese control al modelo: la capa se oculta o se muestra con una
mutación de documento deshacible, y la vista 2D deja de dibujarla.

Estado: **entregado** — en la rama `feat/layer-visibility-toggle`, unidad en `9092da1`, **aprobada** por revisión nativa (`review-79baa59e3fb0f03a`, lentes riesgo/legibilidad/confiabilidad, autoridad quemada).

## Surfaces

- `src-tauri/src/lib.rs`
- `src/lib/components/workbench/workbench.svelte.ts`, `src/lib/components/workbench/workbench.svelte.test.ts`
- `src/lib/components/organisms/CamObjectBrowser.svelte`, `src/lib/components/organisms/CamObjectBrowser.test.ts`
- `src/lib/components/organisms/BoardCanvas.svelte`, `src/lib/components/organisms/BoardCanvas.test.ts`
- `docs/api/tauri-ipc.md`
- `odd/tasks/132-layer-visibility-toggle.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (pedido original, verbatim de L1).** «hay que immplementar la funcionalidad de poder
  ocultar/mostrar las capas mediante los botones que hay en cada fila del browser»
- **S2 (diagnóstico que funda S1, medido).** En cada fila de fuentes el «botón» de visibilidad no es
  un botón: es un `<svg aria-hidden="true">` sin handler dentro del `<button role="option">` que
  selecciona la fila, y sólo cambia de forma según `item.visible === false`
  (`src/lib/components/organisms/CamObjectBrowser.svelte:350-372`). El dato existe de punta a punta
  —`Layer.visible: bool` (`src-tauri/crates/cam-model/src/lib.rs:303`), `CamContextLayerDto.visible`
  (`src-tauri/src/lib.rs:200`), `BrowserSourceRow.visible` (`workbench.svelte.ts:115-124`)— y el
  comando deshacible ya está escrito y testeado
  (`Command::SetLayerVisible`, `src-tauri/crates/cam-app/src/command.rs:476-481`, aplicado en
  `:806-814`, test `crates/cam-app/tests/commands.rs:234`). Lo único que falta es el cable: no hay
  comando Tauri que lo aplique (`invoke_handler`, `src-tauri/src/lib.rs:1742-1771`) y el glifo no
  emite nada.
- **S3 (decisión de arquitectura, derivada de S2).** Ocultar una capa es una mutación del documento
  deshacible, no un estado de vista efímero: se aplica con el `Command::SetLayerVisible` que ya
  existe, entra en la pila de undo y se guarda con el documento. `Layer.visible` ya es parte del
  modelo persistido, así que la alternativa de vista efímera habría inventado un segundo dueño del
  mismo dato.
- **S4 (contrato del cable nuevo).** Un comando Tauri `layer_set_visible` con la forma de
  `geometry_edit_impl` (`src-tauri/src/lib.rs:546-568`): recibe la capa y el valor, devuelve
  `GeometryEditDto` con el documento, `can_undo`/`can_redo`/`history_depth`, y propaga un código de
  error propio `layer_unknown` para `CommandError::UnknownLayer` — hoy `geometry_error`
  (`src-tauri/src/lib.rs:532-544`) no tiene ese brazo y lo degradaría a `geometry_edit_refused`.
  Queda documentado en la tabla de `docs/api/tauri-ipc.md`.
- **S5 (comportamiento del control, derivado de S1).** Cada fila de capa de la pestaña Sources tiene
  un botón de visibilidad real, hermano —no anidado— del botón que selecciona la fila, porque un
  `<button>` dentro de otro `<button>` no es HTML válido. El botón refleja `visible`, tiene nombre
  accesible que nombra la capa y la acción, y activarlo **no** cambia la selección del browser. Las
  filas de toolpaths no llevan el control: no son capas.
- **S6 (la vista tiene que seguir el cambio, derivado de S1).** `BoardCanvas` ya saltea capas
  invisibles (`if (!paths.layer.visible) continue;`, `BoardCanvas.svelte:213`), pero sólo redibuja al
  recargar geometría, al hacer pan/zoom y al redimensionar; el recargado lo dispara el `$effect`
  sobre `document.path`/`document.layerCount`/`boardRevision` (`:297-313`). Alternar visibilidad
  tiene que refrescar la placa sin cambiar el encaje: los bounds globales incluyen las capas ocultas
  (`src-tauri/src/board_geometry.rs:414`), así que ocultar no puede producir un refit ni un salto de
  zoom.
- **S7 (tests que fijan el comportamiento, derivado de S5).** Vitest: el botón se renderiza en cada
  fila de capa con su estado, un clic invoca el comando con los argumentos exactos, la selección del
  browser no cambia y la placa se refresca; una capa oculta dibuja su estado oculto. Rust: el comando
  oculta y vuelve a mostrar, sube la profundidad de historia, y rechaza un id desconocido con
  `layer_unknown` sin tocar el documento.
- **S8 (límites declarados, no silenciosos).** No cambia el formato del documento ni migra nada
  (`visible` ya se serializa). Una capa oculta sigue contando para `hasGeometry` y para los bounds:
  ocultar no es borrar. Si la capa está oculta, su geometría no se dibuja, pero su fila sigue en el
  browser como seleccionable.

## Tasks

| ID  | Tarea                                                                                                                                                                                                                                                    | Specs                    | Ruta     | Commit |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------ | -------- | ------ |
| T1  | Comando `layer_set_visible` sobre `Command::SetLayerVisible` con un mapeo de error propio (`layer_visibility_error`) que da `layer_unknown` sólo a este comando, fila en `docs/api/tauri-ipc.md`, y tests de Rust que fijan ocultar/mostrar, undo, rechazo de capa desconocida y que las demás mutaciones de geometría conservan `geometry_edit_refused`. | S2, S3, S4, S7           | worker   | `9092da1` |
| T2  | Browser: botón de visibilidad real por fila de capa, hermano del botón de selección, con nombre accesible constante, estado en `aria-pressed` y sin tocar la selección; Sources pasa a `list`/`listitem` con `aria-current`; mutador en `workbench.svelte.ts` que invoca el comando, instala el documento y refresca la placa conservando el encaje. | S1, S5, S6, S8           | worker   | `9092da1` |
| T3  | Vitest de S5/S6 en `CamObjectBrowser.test.ts`, `workbench.svelte.test.ts`, `BoardCanvas.test.ts` y `src/routes/workbench/page.test.ts`: render del botón, argumentos exactos del invoke, selección intacta y placa refrescada. | S7                       | worker   | `9092da1` |
| T4  | Verificación del parent: `pnpm test`, `cargo test --manifest-path src-tauri/Cargo.toml`, `pnpm check` y spot check del cable completo; línea de riesgo y commit de la unidad.                                                                              | S7                       | inline   | `9092da1` |
| T5  | Verificación independiente (riesgo item 3: `geometry_edit_impl` es un helper compartido por los comandos de geometría). | S4                       | verify   | `9092da1` |

T1–T3 los ejecuta **un solo** writer: son una única unidad de comportamiento (el toggle) y su
contrato no se puede partir sin dejar el comando a medias. Se commitea como una sola rebanada.

## Log

- **L1 (pedido original, verbatim).** «hay que immplementar la funcionalidad de poder
  ocultar/mostrar las capas mediante los botones que hay en cada fila del browser»
- **L2 (evidencia que funda el alcance).** Mapeo read-only del browser y del cable de datos: el glifo
  de ojo es decorativo (`CamObjectBrowser.svelte:350-372`), el modelo y el comando deshacible ya
  existen (`cam-model/src/lib.rs:303`, `cam-app/src/command.rs:476-481`), falta el comando Tauri
  (`src-tauri/src/lib.rs:1742-1771`) y el brazo de error (`:532-544`). La vista 2D ya filtra por
  `visible` (`BoardCanvas.svelte:213`), pero no se redibuja ante el cambio.
- **L3 (alcance elegido).** «Los botones que hay en cada fila» son el glifo de ojo de la pestaña
  Sources: es la única afordancia por fila que existe para una capa. Las filas de toolpaths no
  reciben toggle (S5). No se toca el formato del documento: `visible` ya está serializado (S8).
- **L4 (dos defectos que la revisión del parent encontró, medidos).** (a) El primer intento mapeó
  `UnknownLayer` en el `geometry_error` compartido, y eso cambiaba en silencio el código de error de
  los comandos de geometría que crean entidades sin capa
  (`push_entity_kind_with_source`, `cam-app/src/command.rs:1748-1757`), contra lo que documenta
  `docs/features/cam-authoring/flows.md:91`. Ahora `geometry_edit_impl` delega en
  `geometry_edit_impl_with` con el mapeo viejo intacto, `layer_visibility_error` da `layer_unknown`
  sólo al comando nuevo, y un test fija que una edición de geometría con capa desconocida sigue
  respondiendo `geometry_edit_refused`. (b) La primera estructura de fila dejaba un `<div role="none">`
  dentro de un `role="listbox"`, así que el botón de visibilidad quedaba como hijo directo del
  listbox — ARIA inválido — y su nombre accesible cambiaba con el estado siendo además un botón de
  presión. Ahora Sources es `role="list"` con filas `listitem`, la selección se declara con
  `aria-current`, el toggle tiene nombre constante (`Visibility of layer <capa>`) con el estado en
  `aria-pressed` y la acción en `title`. Toolpaths conserva su `listbox`: no son capas.
- **L5 (el cambio de rol rompió una suite que el writer no corría, medido).** `pnpm test` falló en
  `src/routes/workbench/page.test.ts:430` (`findByRole('option', { name: /F\.Cu/ })`), un archivo que
  estaba fuera de las superficies permitidas. Se amplió la superficie a ese archivo y la aserción se
  reescribió contra el botón de selección de la fila, sin debilitar su intención. La suite completa
  quedó en 41 archivos / 341 tests verdes.
- **L6 (verificación observada por el parent, no reportada).** `pnpm test` → 41 archivos, 341 tests,
  exit 0. `cargo test --manifest-path src-tauri/Cargo.toml` → 81 passed, 0 failed, exit 0. `pnpm check`
  → svelte-check 0 errores, 0 warnings, exit 0. `cargo test -p cam-app` (writer) → 176 passed, 0
  failed. Límite declarado: un rechazo del toggle no tiene superficie de error en el browser; deja la
  fila como estaba (no miente) y devuelve `false`, y el comando sólo puede rechazar por capa
  desconocida, que el siguiente `cam_context` reconcilia.
- **L7 (línea de riesgo).** `Risk: item 3 (helpers compartidos)` — el cambio parte
  `geometry_edit_impl`, que usan todos los comandos de geometría que la tarea no menciona; su
  comportamiento queda fijado por un test y por la verificación independiente de T5.
- **L8 (frontera de la rebanada, medido).** La unidad entera es un solo commit (`9092da1`): 826
  líneas propias contando el documento de tarea y la documentación del contrato, por encima de las
  ~400 de una rebanada cómoda. No se parte: el comando, su mapeo de error, el mutador y el control de
  fila son un mismo comportamiento, y dejar el comando publicado sin su control (o el control sin su
  comando) rompería la app en el punto intermedio. La forma de entrega —una PR o una cadena— se
  decide al publicar.
- **L9 (verificación independiente, observada).** `gentle-ai-verify` sobre el candidato y sobre el
  baseline `250be5b` en un worktree aparte: pasó los seis puntos revisados (contrato de las
  mutaciones de geometría intacto, `layer_unknown` confinado, IPC real y contadores coincidentes,
  toggle que no miente, fila sin anidamiento interactivo, tests que fallarían ante la regresión). Sus
  cuatro avisos quedaron cerrados: dos referencias de línea y el conteo de la doc de IPC (`Las
  once`, `invoke_handler` en `:1788`, lista `:1790-1820`) y el invariante de bounds sin test, ahora
  fijado en `src-tauri/src/board_geometry.rs:613`. Queda como observación no bloqueante y
  preexistente que el encabezado de grupo es un `div` sin rol dentro del `list`, igual que en el
  baseline bajo `listbox`.
- **L10 (revisión nativa, observada).** Informe: **aprobado** con un hallazgo no bloqueante `R2-001`
  (legibilidad): el comentario del mutador prometía que un rechazo exponía la frase del comando al
  caller, cuando el código devuelve `false` y no la expone. Corregido después de la aprobación, como
  trabajo posterior separado (`docs(browser): ...`), sin reabrir la revisión de este candidato. Los
  cuatro avisos de la verificación independiente (L9) quedaron cerrados antes de la revisión.
