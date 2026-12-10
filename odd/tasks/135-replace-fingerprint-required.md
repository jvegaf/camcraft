# 135 — Reemplazar la biblioteca de herramientas exige la huella confirmada

Hace obligatoria la huella del archivo importado cuando un reemplazo destruiría herramientas, y
cierra el agujero que la revisión de la tarea 134 dejó abierto: hoy la confirmación del reemplazo
vive sólo en la interfaz y un llamante del IPC la saltea.

Estado: **entregado sin publicar** — en la rama `feat/replace-fingerprint-required`, unidad en `4507b05`, revisión nativa **aprobada** (`review-475f15f18f298a64`, lentes riesgo/resiliencia/legibilidad/confiabilidad, autoridad quemada) con cinco hallazgos no bloqueantes registrados como trabajo posterior (L12).

## Surfaces

- `src-tauri/src/lib.rs`
- `src/lib/components/organisms/ToolLibraryPanel.svelte`, `src/lib/components/organisms/ToolLibraryPanel.test.ts`
- `docs/api/tauri-ipc.md`, `docs/security/threat-model.md`, `docs/features/tool-library/flows.md`
- `docs/features/tool-library/README.md`, `docs/features/cam-authoring/README.md`,
  `docs/security/data-classification.md` (citas de línea desplazadas por el propio diff, ver L7)
- `odd/tasks/135-replace-fingerprint-required.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (pedido, de L1).** El humano eligió la opción «134: cerrar el hueco de expected_fingerprint»
  sobre la propuesta del parent, cuyo texto era: «El único pendiente de seguridad: exigir la huella
  en mode replace del lado del comando, con tests de rechazo».
- **S2 (diagnóstico medido, funda S1).** El mecanismo existe y funciona: `ToolImportRequest` lleva
  `expected_fingerprint: Option<String>` con el comentario «When set (replace confirmation), the
  import refuses if the file no longer matches» (`src-tauri/src/lib.rs:1921`), y
  `tool_import_impl` compara la huella del texto leído ahora contra la confirmada antes de parsear
  (`:2013-2027`), rechazando con `tool_import_changed_since_confirm` sin escribir. Lo que falta es
  que **su ausencia** refusa. Hoy `mode: "replace"` sin huella reemplaza la biblioteca entera, y hay
  tres tests que lo fijan como comportamiento correcto: `:6871` (replace con
  `expected_fingerprint: None` sobre una biblioteca con herramientas), `:6912` (archivo inválido,
  replace con `None`) y `:7067` (export→import a una biblioteca que no existía, replace con
  `None`). La interfaz tampoco lo garantiza: `replaceLibrary` no incluye `source.peekFile` en su
  guarda (`ToolLibraryPanel.svelte:350-357`) ni en la del botón (`:566`), y omite el campo en
  silencio cuando no hay huella (`:371-375` sobre el spread condicional `:125-134`).
- **S3 (decisión de contrato, derivada de S2).** La huella se exige **sólo cuando el reemplazo
  destruiría herramientas**: si la biblioteca destino ya tiene al menos una herramienta, `replace`
  sin `expected_fingerprint` se rechaza; si está vacía o no existe, sigue sin exigirse. La guarda
  protege contra pérdida de datos, no contra la falta de un sello: exigirla siempre rompería el flujo
  documentado de exportar e importar en una instalación nueva (`lib.rs:7067`,
  `docs/features/tool-library/flows.md:218-221`) sin ganar nada, porque ahí no hay nada que perder.
- **S4 (código de error propio, derivado de S3).** El rechazo por ausencia usa un código nuevo,
  `tool_import_fingerprint_required`, distinto de `tool_import_changed_since_confirm` (que sigue
  significando «la huella no coincide»). Un llamante tiene que poder distinguir «no confirmaste» de
  «el archivo cambió después de confirmarlo». Queda en la tabla de códigos de
  `docs/api/tauri-ipc.md`.
- **S5 (la interfaz no puede omitir la huella, derivado de S1).** `replaceLibrary` deja de tener un
  camino que mande `mode: 'replace'` sin huella: `source.peekFile` entra en la guarda de la acción y
  en la del botón, y si el peek no devuelve huella la acción aborta con el mensaje de error de la
  interfaz en vez de importar sin confirmación. El spread condicional de
  `ToolLibraryPanel.svelte:125-134` sigue siendo válido sólo porque ahora es inalcanzable sin huella.
- **S6 (tests que fijan las tres ramas, derivado de S3 y S5).** Rust: replace sin huella sobre una
  biblioteca con herramientas → `tool_import_fingerprint_required` y biblioteca byte-idéntica;
  replace sin huella sobre una biblioteca vacía sigue funcionando; la huella desalineada sigue dando
  `tool_import_changed_since_confirm`. Vitest: con `confirmReplace` pero sin `peekFile` el botón de
  reemplazo no se ofrece y la acción no invoca `import`; un peek sin huella aborta sin invocar
  `import`.
- **S7 (la documentación deja de declarar el agujero, derivado de S3).** `threat-model.md` retira la
  afirmación de que la ausencia no refusa (`:196-200`), la entrada `:243` y la pregunta abierta
  `:270-271`; `tauri-ipc.md` documenta el código nuevo junto a sus vecinos (`:245`, `:298-301`); el
  diagrama de `flows.md` dibuja el rechazo por ausencia además del de desalineado (`:188-194`).
- **S8 (límites declarados, no silenciosos).** No cambia el formato del archivo de biblioteca ni
  migra nada. No toca `mode: "add"`, donde una huella presente se sigue comparando como hasta hoy.
  El diálogo de importación de `cam-ui` llama a `replace_tools` por fuera de este comando y queda
  fuera de alcance: esta tarea fija la frontera del IPC, no la de ese shell.

## Tasks

| ID  | Tarea                                                                                                                                                                                                                                                                                                            | Specs          | Ruta   | Commit |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- | ------ | ------ |
| T1  | Guarda en `tool_import_impl` (rechazo por huella ausente sólo cuando la biblioteca destino tiene herramientas, con el código nuevo), guarda en `replaceLibrary`, tests de Rust y Vitest de las tres ramas, y las tres páginas de documentación.                                                                   | S2, S3, S4, S5, S6, S7 | worker | 4507b05 |
| T2  | Verificación del parent: `cargo test --manifest-path src-tauri/Cargo.toml`, `pnpm test`, `pnpm check`, spot check del rechazo por IPC, línea de riesgo y commit de la unidad.                                                                                                                                       | S6             | inline | 4507b05 |
| T3  | Verificación independiente (riesgo item 2: la guarda es de seguridad; item 3: agrega un rechazo a un comando IPC que el frontend ya consume).                                                                                                                                                                      | S3, S4, S6     | verify | — (no commit propio: no escribió nada) |

T1 es una sola unidad de comportamiento —guarda, control y tests— y no se parte: publicar el rechazo
sin la guarda de la interfaz dejaría la app rompiendo importaciones legítimas.

## Log

- **L1 (pedido del humano, verbatim).** Sobre el informe de pendientes, eligió la opción «134: cerrar
  el hueco de expected_fingerprint», cuya descripción era «El único pendiente de seguridad: exigir la
  huella en mode replace del lado del comando, con tests de rechazo. Riesgo item 2 y 3.»
- **L2 (origen del hueco).** Lo registró la revisión nativa de la tarea 134
  (`odd/tasks/134-architecture-docs-update.md:127`): «Queda el hueco real, que era otro:
  `tool_library_import` acepta `mode: "replace"` sin `expected_fingerprint` (`lib.rs:2031-2036`,
  `:2085`), así que la confirmación del reemplazo vive solo en la interfaz.»
- **L3 (mapeo read-only del contrato).** El comando y su peek (`lib.rs:2084-2090`, `:2117-2121`), el
  DTO (`:1949-1954`), la huella FNV-1a-64 del texto (`:1956-1965`) y sus cinco tests (`:6823-7109`);
  la interfaz (`ToolLibraryPanel.svelte:125-140`, `:335-381`, `:566`) y sus tests
  (`ToolLibraryPanel.test.ts:1275`, `:1294-1298`, `:1311`, `:1322`, `:1376`, `:1391-1395`); y lo que
  prometen las tres páginas (`tauri-ipc.md:245`, `:260`, `:298-301`, `threat-model.md:196-200`,
  `:243`, `:270-271`, `flows.md:188-194`, `:218-221`). Medido: en producción ningún camino manda
  `replace` sin huella porque `tauriSource.peekFile` siempre existe y un peek que falla aborta antes
  (`:358-380`); el camino sin huella es alcanzable sólo por la costura de `source`, y está sin
  asertar.
- **L4 (decisión de contrato, del parent).** Se elige la guarda condicional de S3 y no la exigencia
  incondicional: el único caso que la exigencia total agregaría es el reemplazo de una biblioteca
  vacía, que no destruye nada y es justamente el flujo `7067` de export→import en instalación nueva.
- **L5 (rama).** `feat/replace-fingerprint-required`, abierta desde `master` en `99e729c`.
- **L6 (verificación observada por el parent, no reportada).** `cargo test --manifest-path
  src-tauri/Cargo.toml` → 112 passed, 0 failed, exit 0. `pnpm test` → 45 archivos, 426 tests, exit 0.
  `pnpm check` → svelte-check 0 errores, 0 warnings, exit 0. Spot check del cable:
  `src-tauri/src/lib.rs:2033-2051` —la guarda lee el conteo dentro del mismo lock, decide antes de
  `replace_tools` y el rechazo no escribe— y `ToolLibraryPanel.svelte:350-383` —ningún camino manda
  `mode: 'replace'` sin huella, y la huella ausente aborta por la línea de error que el panel ya
  tenía—. La reconciliación de los tres pines viejos quedó como el writer la declaró: `:6871` pasó a
  pecar de huella para fijar el reemplazo confirmado, `:6912` y `:7067` no cambian porque el parseo y
  la biblioteca vacía siguen exentos.
- **L7 (dieciséis citas de línea que el propio diff desplazó, barridas).** El cambio movió números
  dentro de `lib.rs` y de `ToolLibraryPanel.svelte`, y con ellos quedaron mintiendo citas en páginas
  fuera de las superficies declaradas: `docs/features/tool-library/README.md`,
  `docs/features/cam-authoring/README.md` y `docs/security/data-classification.md`. Cada número se
  resolvió abriendo la línea destino y confirmando que dice lo que la prosa afirma, nunca por
  aritmética del desplazamiento; el parent verificó por muestreo `lib.rs:2100`, `:2050`, `:2092` y
  `ToolLibraryPanel.svelte:390`, `:595`. No se tocó prosa ni citas a otros archivos.
- **L8 (límite declarado: la migración ocurre antes de la guarda).** El rechazo vive dentro de
  `with_tool_library_write`, después de `open_tool_library_for_write`, así que una biblioteca con
  esquema viejo se migra antes de que la guarda decida. Contar las herramientas sin abrir para
  escritura obligaría a rechazar bibliotecas que hoy se reemplazan, y el store migra en cualquier
  lectura: se acepta el límite en vez de inventar una lectura que el store no ofrece. Para una
  biblioteca con el esquema al día —el caso que fija el test— la biblioteca queda byte-idéntica.
  Ocultarlo habría sido peor que declararlo.
- **L9 (línea de riesgo).** `Risk: item 2 (la guarda es de seguridad) y item 3 (agrega un rechazo a
  un comando IPC que el frontend ya consume)` — por eso T3 corre verificador independiente antes de
  la revisión nativa.
- **L10 (frontera de la rebanada, medida).** La rama acumula 477 líneas autoradas en 2 commits desde
  `master` (`99e729c`), por encima de las ~400 de una rebanada cómoda. No se parte: la guarda del
  comando, la de la interfaz y los tests son un mismo comportamiento, y publicar el rechazo sin la
  guarda de la interfaz rompería importaciones legítimas en el punto intermedio. La forma de
  entrega —una PR o una cadena— se decide al publicar.
- **L11 (verificación independiente, observada).** `gentle-ai-verify` sobre `4507b05` contra el
  baseline `a5c571a`: los seis puntos revisados pasaron —contrato viejo intacto (`add` y los rechazos
  de parseo sin cambios, `lib.rs:2019-2028`, `:2058-2079`), código nuevo confinado
  (`tool_import_fingerprint_required` en un solo sitio de código, `lib.rs:2043`), sin ventana entre el
  chequeo y `replace_tools` (ambos bajo el mismo `with_tool_library_write`, `:2033-2056`), la exención
  se apoya en la ausencia de herramientas y no en la del archivo (probado con una biblioteca existente
  y vacía: reemplaza y da `added=1`, `replaced=0`), la interfaz no puede mentir (sin `peekFile` no hay
  botón ni import, y una huella ausente aborta por la línea de error existente), y los tests nuevos
  fallarían con la guarda borrada—. Declaró **honesto** el límite de L8: la migración de esquema
  ocurre antes de la guarda, no toca filas de herramientas, y no hay API del store que permita
  contarlas sin migrar. Cuatro avisos, ninguno bloqueante: el test de rechazo no afirma contadores (un
  `Err` no los tiene por construcción), no hay test de Vitest para el código de error enviado por el
  host, no hay test de Rust para la biblioteca existente y vacía, y el modelo de amenaza no dice que
  la guarda no achica lo que un XSS puede hacer dentro de un reemplazo legítimamente confirmado.
- **L12 (revisión nativa, observada).** Informe: **aprobada**. Linaje `review-475f15f18f298a64`,
  tier `high`, lentes riesgo, resiliencia, legibilidad y confiabilidad, cuatro corridas de revisor,
  autoridad quemada (`gentle-ai.review-acknowledged/v1`). Cinco hallazgos **no bloqueantes**, ninguno
  reabre el candidato: R1-001, R2-001, R2-002, R3-001 y R4-001. Tres de ellos (R2-002, R3-001, R4-001)
  nombran el mismo defecto real: el texto nuevo de la API y el comentario de la guarda prometen que el
  rechazo no escribe nada, y una biblioteca con esquema viejo se migra dentro de
  `open_tool_library_for_write` antes de que la guarda decida; el límite está declarado en L8, pero la
  documentación de cara al usuario lo niega. R2-001: el diagrama de `flows.md` deja el `replace_tools`
  incondicional, así que dibuja un reemplazo rechazado que igual reemplaza. R1-001: la guarda comprueba
  que la huella esté presente, no que un humano la haya confirmado, y un llamante del IPC puede pedir
  el peek y reemplazar con esa huella, así que el modelo de amenaza exagera la protección. Quedan como
  trabajo posterior, no como corrección de este candidato.
- **L13 (estado).** `cargo test` 112 passed, `pnpm test` 45 archivos / 426 tests, `pnpm check` 0
  errores, verificador independiente seis de seis, revisión nativa aprobada. Entregada en la rama, sin
  publicar: push, PR y merge son decisiones del humano.

## Pendiente

- R2-002, R3-001, R4-001: calificar la promesa de «no escribe nada» en `docs/api/tauri-ipc.md` y en el
  comentario de la guarda (`src-tauri/src/lib.rs:2040-2041`): la migración de esquema de L8 la
  contradice.
- R2-001: cerrar el `opt` del diagrama en `docs/features/tool-library/flows.md:201-203` para que el
  reemplazo rechazado no siga a `replace_tools`.
- R1-001: el modelo de amenaza no debe presentar la guarda como prueba de confirmación humana; un
  llamante del IPC puede pedir el peek y reemplazar con la huella devuelta.
- Falta un test de Rust para la exención de la biblioteca existente y vacía (sólo probada en un clon de
  trabajo por el verificador).
- Falta un test de Vitest para el código `tool_import_fingerprint_required` enviado por el host: la
  reacción de la interfaz está verificada leyendo el código, no ejecutando.
