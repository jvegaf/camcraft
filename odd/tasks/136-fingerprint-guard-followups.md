# 136 — La guarda de huella dice la verdad sobre lo que cierra

Cierra los cinco hallazgos no bloqueantes que la revisión nativa de la tarea 135 dejó abiertos: dos
son documentación que hoy afirma algo falso o dibuja algo imposible, uno es un modelo de amenaza que
exagera la protección, y dos son huecos de test. No cambia comportamiento.

Estado: **entregado y publicado** — en la rama `fix/fingerprint-guard-record`, unidad en `d9e8b18` más la corrección `ca4dc85`, revisión nativa **aprobada** (`review-d740787b0bbff79a`, lentes riesgo/legibilidad/confiabilidad, autoridad quemada) con dos hallazgos no bloqueantes corregidos en `ca4dc85` (L6, L7).

## Surfaces

- `docs/api/tauri-ipc.md`, `docs/features/tool-library/flows.md`, `docs/security/threat-model.md`
- `src-tauri/src/lib.rs` (comentario de la guarda y un test; ninguna línea ejecutable)
- `src/lib/components/organisms/ToolLibraryPanel.test.ts`
- `odd/tasks/136-fingerprint-guard-followups.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (pedido, de L1).** El humano aprobó abrir esta tarea para cerrar los cinco pendientes que
  dejó la 135, en el orden propuesto: primero el que afirma algo falso sobre seguridad.
- **S2 (los hallazgos, de la revisión `review-475f15f18f298a64`).** R2-002 / R3-001 / R4-001
  (`docs/api/tauri-ipc.md:303`, `src-tauri/src/lib.rs:2040-2041`): el texto nuevo promete que el
  rechazo no escribe nada, pero la guarda corre después de `open_tool_library_for_write`, así que una
  biblioteca con esquema viejo se migra antes de decidir. R2-001 (`flows.md:201-203`): el `opt` del
  diagrama no termina la rama válida, así que dibuja un reemplazo rechazado que igual llega a
  `replace_tools`. R1-001 (`lib.rs:2042-2049`): la guarda comprueba que la huella **esté presente**,
  no que una persona la haya confirmado; un llamante del IPC que puede nombrar el archivo pide
  `tool_library_import_peek`, se queda con la huella y reemplaza sin pasar por el `ask`.
- **S3 (qué cierra la guarda y qué no, funda S2).** La guarda cierra la **omisión accidental**: un
  llamante que se saltea el peek ya no destruye la biblioteca por olvido. No cierra al llamante
  deliberado que puede pedir el peek; ese camino es el mismo de antes y vive fuera del alcance de un
  comando sin estado de sesión. La documentación tiene que decir las dos cosas.
- **S4 (la promesa de no escritura se califica, de S2).** Donde `tauri-ipc.md` y el comentario de la
  guarda digan que el rechazo no escribe nada, se precisa: no toca ninguna herramienta ni el
  contenido de la biblioteca, y una biblioteca con esquema viejo puede migrarse antes de que la
  guarda decida (límite L8 de la tarea 135). Ni más ni menos que lo que el código hace.
- **S5 (el diagrama no dibuja lo imposible, de S2).** En `flows.md` el rechazo por huella ausente
  corta la rama: el mensaje `replace_tools` no queda incondicional después del `opt`.
- **S6 (el modelo de amenaza no exagera, de S2 y S3).** `threat-model.md` deja de presentar la guarda
  como prueba de confirmación humana y nombra el riesgo residual: quien pueda llamar el peek obtiene
  la huella. No se abre una pregunta abierta nueva: se declara el límite donde corresponde.
- **S7 (los dos huecos de test, de S2).** Rust: un test fija la exención de la biblioteca **existente
  y vacía** con `expected_fingerprint: None` —el caso que el verificador de la 135 sólo pudo probar
  en un clon—. Vitest: un test fija la reacción del panel a un `tool_import_fingerprint_required`
  enviado por el host: el mensaje del host llega a la línea de error y no se limpia la selección ni
  se recarga el árbol.
- **S8 (límites declarados).** No cambia comportamiento ejecutable: el único cambio en `lib.rs` fuera
  de los tests es un comentario. Si escribir los tests revelara que el comportamiento real no coincide
  con la documentación corregida, se para y se reporta: se corrige la doc hacia el código, nunca el
  código hacia la doc sin decisión explícita.

## Tasks

| ID  | Tarea                                                                                                                                                                                                                                                    | Specs          | Ruta   | Commit |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- | ------ | ------ |
| T1  | Las tres correcciones de documentación (promesa de no escritura, corte del diagrama, alcance real de la guarda) y los dos tests que faltan, en una sola unidad.                                                                                            | S3, S4, S5, S6, S7 | worker | `d9e8b18` + ca4dc85 |
| T2  | Verificación del parent: `cargo test`, `pnpm test`, `pnpm check`, spot check de que ninguna línea ejecutable cambió, línea de riesgo y commit de la unidad.                                                                                                | S7, S8         | inline | `d9e8b18` |
| T3  | Revisión nativa: la 135 la debió por `high_risk` y esta toca las mismas páginas de seguridad; `assess` decide.                                                                                                                                             | S3, S6         | inline | — (la revisión no escribe) |

## Log

- **L1 (pedido del humano, verbatim).** «me parece bien, dale».
- **L2 (origen).** Los cinco pendientes que la tarea 135 registró en su `## Pendiente` al cerrar
  (`odd/tasks/135-replace-fingerprint-required.md`, L12), con los identificadores de hallazgo
  R1-001, R2-001, R2-002, R3-001 y R4-001.
- **L3 (rama).** `fix/fingerprint-guard-record`, abierta desde `master` en `329202f`.
- **L4 (alcance extendido por el parent, medido).** El writer cerró los cinco puntos y, al auditar la página, nombró tres fall-through más de la misma clase: un pick cancelado y un `ask` rechazado que el diagrama seguía dibujando como enviados a `invoke` (import y export). Se plegaron a la unidad porque son la misma falsedad —un «no» humano dibujado como continuación— y porque el lector de esa página se molesta igual. Cap declarado: no se dibuja la rama faltante del peek que falla, que es una rama que el dibujo nunca tuvo y no una afirmación falsa; queda en `## Pendiente`.
- **L5 (verificación observada por el parent, no reportada).** `cargo test --manifest-path src-tauri/Cargo.toml` → **113 passed, 0 failed**, exit 0 (el test nuevo de la exención de biblioteca vacía suma uno sobre los 112 de la 135). `pnpm test` → 45 archivos, **427 tests**, exit 0. `pnpm check` → svelte-check 0 errores, 0 warnings, exit 0. Spot check del parent: en `src-tauri/src/lib.rs` sólo dos hunks, el comentario (`@@ -2036,5 +2036,5 @@`) y el test (`@@ -6983,0 +6984,46 @@`), así que no cambió ninguna línea ejecutable; y el test de Vitest no es vacío: afirma el mensaje exacto del host, `aria-current` conservado, el encabezado presente, `source.tree` llamado una vez y ningún aviso.
- **L6 (revisión nativa, observada).** Informe: **aprobada**. Linaje `review-d740787b0bbff79a`, tier `high`, lentes riesgo, legibilidad y confiabilidad, presupuesto de corrección 156, autoridad quemada. Dos hallazgos **no bloqueantes** que son el mismo: R2-001 (legibilidad) y R3-001 (confiabilidad) sobre `docs/features/tool-library/flows.md:208`, donde el rótulo del diagrama seguía diciendo «bajo el cerrojo, sin escribir». Es exactamente la afirmación que esta tarea vino a retirar, sobreviviendo en el dibujo después de corregir la prosa de tres páginas: la vista externa encontró lo que la verificación propia no.
- **L7 (corrección posterior al hallazgo, observada).** `ca4dc85` cambia el rótulo a «bajo el cerrojo, sin borrar ni modificar herramientas», que es lo que el código hace. El barrido de las dos páginas no dejó ninguna otra frase que afirme que el rechazo por huella ausente no escribe: `tauri-ipc.md:300` conserva su «sin escribir» porque ese rechazo es el de la huella desalineada, que ocurre antes de abrir la biblioteca para escritura, y por eso es verdadero. `assess` sobre esa corrección sola (`d9e8b18..ca4dc85`, 1 path, 2 líneas) → `passive`, `non_executable_only`, `reviewDue: false`: no corresponde una tercera revisión.
- **L8 (línea de riesgo).** `Risk: none` — el único cambio en un archivo de código es un comentario (`src-tauri/src/lib.rs:2036-2040`), y el resto es documentación y dos tests nuevos. Nada ejecutable cambia de comportamiento.
- **L9 (estado).** Los cinco hallazgos de la 135 quedaron cerrados y la revisión nativa aprobó el candidato. Entregado en la rama, sin publicar: push, PR y merge son decisiones del humano.
- **L10 (el pendiente de L4, cerrado y medido).** En la rama `docs/truth-sweep` el diagrama de
  import ya dibuja la rama del peek que falla —el panel lo lleva a su línea de error y **no** invoca
  `tool_library_import`— y la prosa de la sección la nombra. Balance del archivo: 18 aperturas / 18
  `end`, con los cinco bloques cerrando en profundidad 0. En el mismo barrido se corrigieron las
  filas 133 y 134 del índice y los `Estado:` de sus fichas, que decían «sin publicar» sobre commits
  presentes en `origin/master` (`d65b4b3`, `b29ff5e`): tercera vez que ese registro miente por la
  misma causa. Y una corrección del parent contra sí mismo: las 64 citas del tipo
  `src-tauri/src/lib.rs:<función>` que quedan en `docs/api/tauri-ipc.md` son la convención de esa
  página —citar la función por nombre para que no se pudra el número—, no una deuda; la nota que las
  llamó defecto estaba equivocada y no se convierten.

## Pendiente

_(vacío — el ítem anterior quedó cerrado en L10)_

- El diagrama de `docs/features/tool-library/flows.md` no dibuja la rama del peek que falla: está declarada en L4 como rama que el dibujo nunca tuvo, no como afirmación falsa. Tampoco lo menciona la prosa de la sección. **Cerrado en L10.**
