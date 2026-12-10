# 136 — La guarda de huella dice la verdad sobre lo que cierra

Cierra los cinco hallazgos no bloqueantes que la revisión nativa de la tarea 135 dejó abiertos: dos
son documentación que hoy afirma algo falso o dibuja algo imposible, uno es un modelo de amenaza que
exagera la protección, y dos son huecos de test. No cambia comportamiento.

Estado: **en curso**.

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
| T1  | Las tres correcciones de documentación (promesa de no escritura, corte del diagrama, alcance real de la guarda) y los dos tests que faltan, en una sola unidad.                                                                                            | S3, S4, S5, S6, S7 | worker | —      |
| T2  | Verificación del parent: `cargo test`, `pnpm test`, `pnpm check`, spot check de que ninguna línea ejecutable cambió, línea de riesgo y commit de la unidad.                                                                                                | S7, S8         | inline | —      |
| T3  | Revisión nativa: la 135 la debió por `high_risk` y esta toca las mismas páginas de seguridad; `assess` decide.                                                                                                                                             | S3, S6         | inline | —      |

## Log

- **L1 (pedido del humano, verbatim).** «me parece bien, dale».
- **L2 (origen).** Los cinco pendientes que la tarea 135 registró en su `## Pendiente` al cerrar
  (`odd/tasks/135-replace-fingerprint-required.md`, L12), con los identificadores de hallazgo
  R1-001, R2-001, R2-002, R3-001 y R4-001.
- **L3 (rama).** `fix/fingerprint-guard-record`, abierta desde `master` en `329202f`.
