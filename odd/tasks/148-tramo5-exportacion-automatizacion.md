# 148 — Tramo 5: exportación y automatización (O24–O30)

Siete olas del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.6), **13 gaps
`G-EXP-*`/`G-UI-01`**, declaradas 1.720–3.240 líneas en 12 slices. El tramo lleva la exportación de
intercambio desde la ventana, el lenguaje de script con parámetros y control de flujo, las preferencias
exportables, el Gerber de salida con aperturas y flashes, y abrir un G-code existente como job.

## Surfaces

- `src-tauri/crates/cam-export/` — DXF/SVG/Gerber, la imagen de la vista y el PDF
- `src-tauri/crates/cam-post/` — el lector de G-code y el catálogo de `.pp`
- `src-tauri/crates/cam-app/`, `cam-cli/`, `cam-store/`, `cam-model/` — el script, las preferencias, el
  directorio de datos y lo que cada ola necesite
- `src-tauri/src/` — registro IPC y DTOs (exportación, script, preferencias, PDF, G-code)
- `src/` — diálogo de exportación, selector de post, ejecutor de script, preferencias, `Print (PDF)`,
  `Open G-Code`
- `fixtures/` — sólo lectura
- `docs/`, `odd/tasks/148-*.md`, `odd/tasks/INDEX.md`

## Specs

Cada criterio es **verbatim** del roadmap; el origen es la línea citada.

- **S1 · `G-EXP-02`** — «El diálogo de exportación del documento escribe `out.dxf` y `cam-cli export --format dxf` sobre el mismo `.cmc` produce los mismos bytes; con un documento que el formato no lleva, la ventana no escribe archivo y nombra el motivo.» (`07:526-541`)
- **S2 · `G-EXP-03`** — «Guardar la vista produce un archivo que se abre fuera y cuyo encuadre coincide con la pantalla en el momento de guardar.» (`07:526-541`)
- **S3 · `G-EXP-04`** — «Imprimir a PDF un documento con dos objetos produce un PDF de dos páginas cuya geometría coincide con los bounds de cada objeto dentro de 0,1 mm.» (`07:542-556`)
- **S4 · `G-EXP-05`** — «Un `.pp` copiado al directorio de datos de la app aparece en el selector sin escribir su ruta, el archivo elegido se valida con `parse_post` antes de usarse y un `.pp` inválido se rechaza nombrando el archivo y sin cambiar el post vigente.» (`07:542-556`)
- **S5 · `G-EXP-06`** — «La ventana ejecuta un `.cam` sobre el documento abierto y muestra el mismo reporte y el mismo diagnóstico `line L:C` que `cam-cli script` sobre el mismo archivo y documento.» (`07:557-570`)
- **S6 · `G-EXP-07`** — «`cam-cli script` acepta al menos un parámetro nombrado que el script lee, y una referencia a un parámetro no provisto falla con código 2 nombrando el parámetro.» (`07:557-570`)
- **S7 · `G-EXP-08`** — «Un script repite un bloque por cada fila de un archivo y el reporte nombra la iteración; el documento resultante es igual al de N invocaciones equivalentes.» (`07:571-584`)
- **S8 · `G-EXP-10`** — «Un solo `cam-cli script` ejecuta import, isolate y export sobre el mismo documento y termina con el código del primer subcomando que falla, sin escribir el documento.» (`07:571-584`)
- **S9 · `G-EXP-11`** — «Tras reiniciar, el diálogo de programa trae puestos el último diámetro, avance, plunge y husillo usados, y el valor escrito es el que `settings.json` guarda.» (`07:585-600`)
- **S10 · `G-EXP-12`** — «Exportar las preferencias a un archivo y reimportarlas en una instalación nueva reproduce los mismos valores sin editar JSON a mano, y un archivo inválido se rechaza sin cambiar los vigentes.» (`07:585-600`)
- **S11 · `G-EXP-13`** — «Arrancar el host con un directorio de datos alternativo escribe allí `settings.json`, `recents.json` y `tools.sqlite` y ninguno en el directorio por defecto.» (`07:585-600`)
- **S12 · `G-EXP-14`** — «Exportar al Gerber un documento importado de un archivo con tres aperturas y doce flashes produce un archivo cuyo texto declara tres `%ADD` y doce `D03`, y cuyas regiones, imageadas, coinciden con las del original dentro de 1e-3 mm.» (`07:601-613`)
- **S13 · `G-UI-01`** — «Abrir un `.gcode` de `fixtures/` produce un `MoveStream` del mismo número de movimientos y el mismo tiempo que su documento de origen; un archivo que el lector no entiende se rechaza nombrando la línea.» (`07:614-626`)

## Tasks

- **T1 · O24, S1–S2** — Exportación de intercambio desde la ventana (el mismo DXF que la CLI; el formato que
  no lleva se rechaza nombrando el motivo) y guardar la vista. **Riesgo item 5** (dependencia nueva en el
  binario). 2 slices. Route: writer. Commit: sí.
- **T2 · O25, S3–S4** — PDF de dos páginas con la geometría de cada objeto dentro de 0,1 mm, y catálogo de
  post-procesadores desde el directorio de datos (validado con `parse_post`, rechazo nombrando archivo sin
  cambiar el post vigente). **Riesgo item 5** (`G-EXP-04`) y **item 2** (`G-EXP-05`, superficie de
  seguridad). 2 slices. Route: writer. Commit: sí.
- **T3 · O26, S5–S6** — Script desde la ventana con el mismo reporte y `line L:C` que `cam-cli script`, y
  parámetros nombrados en la CLI (referencia no provista → código 2 nombrando el parámetro). **Riesgo
  item 1** (`G-EXP-06` escribe datos del usuario). 2 slices. Route: writer. Commit: sí.
- **T4 · O27, S7–S8** — Repetición de bloque por fila con reporte de iteración, y `script` que corre
  import+isolate+export en una invocación terminando con el código del primer subcomando que falla, sin
  escribir el documento. Depende de O3 (`import` en el lenguaje). Sin riesgo. 2 slices. Route: writer.
  Commit: sí.
- **T5 · O28, S9–S11** — Preferencias de mecanizado recordadas en el diálogo de programa, export/import de
  preferencias, y directorio de datos alternativo que escribe los tres archivos ahí y no en el de defecto.
  **Riesgo item 1** (`G-EXP-11`/`G-EXP-12` escriben datos). Depende de O10. 1 slice. Route: writer.
  Commit: sí.
- **T6 · O29, S12** — Gerber de salida que re-emite tabla de aperturas y flashes, con regiones imageadas
  dentro de 1e-3 mm. Depende de O5 (`G-IMP-06`). Sin riesgo. 2 slices. Route: writer. Commit: sí.
- **T7 · O30, S13** — Abrir un `.gcode` de `fixtures/` como job (mismo número de movimientos y tiempo que
  su documento de origen; rechazo nombrando la línea). Sin riesgo. 2 slices. Route: writer. Commit: sí.

## Log

- **L1** — «arranca tramo 5» (2026-12-16), tras publicar y mergear el Tramo 4 en `master` (`6145c82`).
  Autoriza ejecutar las olas O24–O30 del roadmap de paridad.
- **L2** — Riesgos por ola leídos de §3.6: O24 item 5 (dependencia nueva en el binario), O25 item 5 y
  item 2 (superficie de seguridad), O26 item 1 (escribe datos del usuario), O28 item 1 (escribe datos),
  el resto sin riesgo. Las dependencias ya están en `master`: O10 (preferencias con versión), O5
  (aperturas), O3 (`import` en el lenguaje). Se recorre en el orden de §3.6 (O24→O30).
- **L3** — Rama `feat/148-tramo5-exportacion-automatizacion` sobre `origin/master` (`6145c82`); ficha 148 y
  fila en `odd/tasks/INDEX.md`.

- **L4 — Cierre de O24 (`5448d02`), S1–S2. Revisión nativa APROBADA en una ronda**
  (`review-0fdf56928fcf20a9`). S1: la ribbon gana `Export DXF` (grupo File) y un comando IPC que llama al
  mismo `cam_export::export_bytes(&document, Format::Dxf)` que la CLI, así los bytes coinciden por
  construcción; un rechazo (`export_refused`, con la forma del mensaje de la CLI verbatim) se responde
  **antes de escribir** y la ventana no escribe archivo y muestra el motivo. S2: `Save view` (pestaña View,
  grupo `Capture`) captura los píxeles PNG del propio canvas montado (`toDataURL` por el canal de la
  superficie, sin re-render: el encuadre es el de la pantalla por construcción) y un comando del host valida
  la firma PNG y escribe atómicamente. `cam-export` (crate del workspace) queda enlazado en el binario de
  escritorio — el riesgo item 5; `write_whole` pasó a bytes y `cam_program_write` no cambió. RED observado,
  GREEN: `cargo test --workspace` verde, `pnpm vitest` 625, lint y check limpios.
  **Avisos no bloqueantes**: (a) la validación PNG es sólo la firma de 8 bytes — un payload truncado o
  firma+sólido se acepta y reemplaza el destino (R1-001 fue refutado; R3-001/R4-001 informativos del mismo
  punto); (b) el PNG se decodifica a un array de números por IPC sin tope de tamaño — una captura muy grande
  puede asignar cientos de MB en el hilo de UI (R4-002).

- **L5 — Cierre de O25 (`511453c`), S3–S4. Revisión nativa APROBADA** (`review-db745dc8b6cf849b`).
  S3: `Print (PDF)` escribe un PDF a mano (sin crate externa, lo que **retira** el riesgo item 5 que el
  roadmap preveía para `G-EXP-04`): una página por toolpath, con la geometría teselada del toolpath y el
  `MediaBox` igual a sus bounds en puntos (1 mm = 72/25,4 pt), dentro de 0,1 mm; PDF 1.4 completo,
  determinista, con rechazo que nombra toolpath/entidad/capa cuando no hay nada que dibujar. S4: un
  comando lista el catálogo de posts (los embebidos como ids `builtin:*` más todo `.pp` del directorio de
  datos, ordenados por nombre, los inválidos incluidos y nombrados); elegir uno lo valida con
  `parse_post` **antes** de guardarlo, y uno inválido o ilegible responde `post_invalid`/`post_unreadable`
  nombrando el archivo **sin** cambiar el post del runtime ni el archivo de ajustes. El selector vive en
  la ventana del editor de código y preselecciona el post guardado. RED **no observado**: la
  implementación ya estaba en el árbol al retomar la sesión (el writer anterior se cortó) y el writer lo
  dijo en vez de fabricarlo; lo que queda firme es el GREEN (`cargo test --workspace` verde, `pnpm vitest`
  634 en 50 archivos, lint y check limpios) con tests de criterio.
  **Avisos no bloqueantes de la revisión**: (a) `select_post` muta el runtime antes de escribir el archivo
  — si la persistencia falla, la sesión queda cambiada aunque el comando reporte error (R3-001; R4-001
  fue refutado); (b) `list_posts` descarta en silencio errores de `read_dir`, así que un `.pp` ilegible
  se omite sin señal (R3-002/R4-003); (c) la impresión PDF sostiene el mutex global durante toda la
  teselación (R4-002); (d) `select_post` acepta cualquier ruta que el caller mande y la parsea (R1-001, el
  baseline ya tenía el mismo patrón en el comando del programa).

- **L6 — Cierre de O26 (`c6d8fa8`), S5–S6. Revisión nativa APROBADA** (`review-474f3d217e71d033`).
  S6: `cam-cli script` acepta `--param NAME=VALUE` (repetible) y sustituye un token `$NAME` en **posición de
  argumento** (nunca la palabra de comando); una referencia sin proveer falla con **código 2** y diagnóstico
  localizado que **nombra el parámetro**; malformado/duplicado/desconocido también código 2; sin lecturas del
  entorno (el lenguaje sigue line-oriented). S5: la ventana corre el **mismo motor** que la CLI por un
  comando IPC nuevo: la entrada hosted trata el `open` como no-op sobre el documento ya abierto (y rechaza
  `save`, porque el host es dueño), así el mismo archivo y documento dan el mismo reporte y el mismo
  `line L:C`; un test lo compara byte a byte contra la CLI en éxito y en fallo. `Run script` vive en el
  grupo File de la ribbon. `cam-cli` se suma como dependencia del binario de escritorio (forma de item 5;
  sin crate externa nueva). GREEN: `cargo test --workspace` verde, `pnpm vitest` 634, lint y check limpios.
  **Avisos no bloqueantes**: (a) el camino del comando del host no tiene test en el borde Tauri/UI (sólo
  paridad a nivel motor); (b) el test de paridad hosted sólo afirma que el anidado existe después, no los
  valores mutados; (c) el handler puede reportar fallo después de que el backend ya commiteó el documento
  cambiado, lo que invita a reintentar un script que muta.

- **L7 — Regla de verificación acelerada (pedido del humano, 2026-12-16).** La suite completa del
  workspace tarda ~8 minutos caliente (15 crates, ~1.590 tests de Rust; `cam-app --test parity_operations`
  solo pesa ~300 s), y un writer que corre varios ciclos puede pasar 15–25 minutos sólo en tests. Regla
  para los próximos handoff: **mientras se itera, sólo los crates tocados** (`cargo test -p <crate>…`);
  **el workspace completo una única vez al final**, antes de reportar. Si una corrección sólo toca tests,
  cadenas o docs de un crate que ya estaba verde, **se vuelve a correr sólo ese crate**, no el workspace.
  El test de paridad no se corre aparte: viaja con la corrida del workspace.
  Los cuelgues de arranque observados en O22/O26/O27 eran del transporte del proveedor y el humano los
  resolvió cambiando de provider; no son latencia de tests.

- **L8 — Cierre de O27 (`885b061`), S7–S8.** S7: el lenguaje gana el único bloque `repeat <archivo>` …
  `end`: corre una vez por fila de datos de un CSV (la primera línea no vacía es la cabecera),
  `$COLUMNA` se resuelve desde ella (el scope de fila sombrea `--param`, el `repeat` más interno primero)
  y cada iteración imprime `iteration <n> of <N> (row <csv line>)` en el reporte antes de sus líneas; los
  bloques anidan. Un test afirma que el documento resultante es igual a ejecutar el bloque N veces a
  mano. S8: `import`, `isolate` y `export` son comandos del script que **comparten los parsers y las
  funciones de ejecución** de los subcomandos (sin segundo parser); actúan sobre el documento abierto y
  escriben archivos como sus subcomandos. Un fallo detiene la corrida con **el código de ese
  subcomando** (el test observa exit 4, el archivo exportado antes, y ningún documento guardado): el
  `save` posterior no corre y el documento no se commitea.
  Assess: riesgo `medium`, `reviewDue: false`. Suites: `cargo test --workspace` 1643, `pnpm vitest` 634,
  lint y check limpios. Semántica a tener en cuenta: el `import` del script **anexa** al documento abierto
  (camino de merge de cam-import), no lo reemplaza como el `--out` del subcomando; y los archivos que
  escriben `--out` de `isolate`/`export` **persisten** aunque una línea posterior falle (sólo el documento
  es transaccional), igual que los subcomandos.

- **L9 — O28 (`85ea09a`), S9–S11: revisión nativa ESCALONADA (`review-994a89a75158d5e4`), hallazgo corroborado corregido.**
  La revisión terminó en `escalated` (causalidad desconocida, R3-001) con **R4-001 corroborado** en
  `ProgramWindow.svelte:155-193` y `lib.rs:1844-1852`. Sin el texto del hallazgo, el padre lo leyó en el
  código y encontró los dos defectos reales: `persistMachining` mandaba el **`theme` del componente**
  (leído al abrir la ventana), así que guardar un valor de mecanizado podía **revertir** un tema cambiado
  en otro lado; y corría **sin guarda en cada tecla**, así que respuestas tardías de `update_settings` o
  el refetch del camino de fallo podían pisar lo que el operador escribía. Corregidos: el payload lee el
  tema **en el momento de escribir** (`readTheme()`) y las escrituras van serializadas en una cadena con
  **guardia de generación** (respuestas viejas descartadas, incluido el refetch). Tres tests de regresión
  con RED observado (`3 failed | 9 passed` → `12 passed`); `pnpm vitest` 641, lint y check limpios.
  El linaje quedó terminal para el mantenedor (contrato: inspección del mantenedor o desactivar el switch),
  así que la corrección no se validó por esa autoridad. Aviso del writer: `readTheme()` reporta la paleta
  aplicada, no la preferencia guardada, así que una preferencia `system` se reescribe como `dark`/`light`
  explícito en el próximo cambio de mecanizado (el tema visible no cambia).

- **L10 — Cierre de O29 (`2ec2958`), S12. Revisión nativa APROBADA** (`review-bf29a04f78fbbbf2`) tras
  dos caídas del proveedor (429 «inference service overloaded») que el humano pidió reintentar.
  `Aperture` gana `flashes: Vec<Point2>` (serde-defaulted, omitido vacío) en vez de un campo nuevo de
  `Layer`: la tabla de aperturas ya es el registro por archivo de la capa y un campo en `Layer` habría
  tocado ~108 literales en crates fuera de la unidad. `cam-import` registra cada `D03` no salteado bajo su
  apertura (traducido con el mismo offset que los contornos) y el writer re-emite la tabla `%ADD`
  deduplicada con códigos renumerados desde 10, y un `D<n>` + `X..Y..D03` por flash, además de las
  regiones. `cam-cli export --format gerber` queda pineado (el parser compartido ya lo nombraba; la ayuda
  y los mensajes ahora lo dicen). El test construye inline un Gerber de 3 aperturas y 12 flashes en un
  directorio temporal, lo importa, lo exporta y afirma 3 `%ADD`, 12 `D03` y regiones coincidentes a
  1e-3 mm. `cargo test --workspace` 1649. **Aviso no bloqueante**: los flashes importados de Gerber se
  exportan dos veces como imagen (el contorno imageado ya está en el documento y además sale el `D03`),
  lo que añade N comandos de imagen en tableros con muchos flashes.

- **L11 — Cierre de O30 (`96b8d7d`), S13. TRAMO 5 COMPLETO EN CÓDIGO: O24–O30. Revisión nativa APROBADA**
  (`review-e5f995f120ed8464`). No existía lector de G-code, ni `.gcode` en `fixtures/`, ni documento de
  origen pareado, y `MoveStream` no tenía constructor desde texto. Se construyó el lector en `cam-post`
  (`read_gcode`, el inverso del emisor para el dialecto propio: posición modal absoluta en mm,
  `G0/G1/G2/G3` con `X/Y/Z/I/J/F`, `Z` en un arco → `Helix`, `G0` con XY → `Rapid` y con sólo Z →
  `Retract`, plunge con su tasa, cambios de herramienta y el marcador de segmento del emisor delimitando
  segmentos, bloques que no son moves salteados). Responde el programa entero o nada, y una línea que no
  entiende se rechaza **por número y texto**. `open_gcode` es comando IPC y `Open G-Code` acción de la
  ribbon; la ventana del editor de código muestra el resumen (`path`, moves, seconds) del `MoveStream`
  devuelto sobre el programa del documento — **el documento nunca se reemplaza**. El test de round-trip
  prueba mismo `move_count()` y `seconds_for()` exactamente iguales sobre un stream emitido de dos
  segmentos, más un hélice y un rechazo nombrando la línea 3.
  **Sustitución deliberada**: el criterio dice «un `.gcode` de `fixtures/`», pero ese archivo y su
  documento de origen no existen en el árbol y `fixtures/` es de sólo lectura, así que el test genera el
  par inline y compara la lectura de vuelta contra el stream que lo emitió.
  `cargo test --workspace` **1655**. **Avisos**: (a) el round-trip vale desde el punto de entrada del
  lector (`home (0,0)`, `Z0`) porque el texto no lleva dónde estaba la máquina antes del primer move;
  (b) la igualdad exacta de tiempo vale cuando el post escribe los valores exactos (el test usa 3
  decimales); (c) R4-001 informativo: un segmento con varios plunge de tasas distintas registra sólo la
  última, así que `seconds` puede desviarse.

- **L12 — Cierre documental del Tramo 5.** 131 citas de símbolo re-ancladas en el árbol de docs (sólo los números; el gate estricto vuelve a 0 misses con 366 matched). Documentado en `docs/api/tauri-ipc.md` la superficie nueva del tramo (comandos IPC y DTOs, `SettingsDto.machining`, `CAMCRAFT_DATA_DIR`, recuento de comandos), en `docs/api/cli.md` el lenguaje de script (`--param`/`$NAME`, `repeat`…`end`, `import`/`isolate`/`export`), y en las páginas de features la `Aperture.flashes` con la re-emisión Gerber, la fila `machining` de `settings.json` y las construcciones nuevas del lenguaje. Gates: citas strict 0 misses, docs 260 archivos, deuda 7 filas. **Tramo 5 completo en código y documentado; sin publicar.**
