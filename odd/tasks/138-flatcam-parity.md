# 138 — Paridad funcional con FlatCAM: comparativa C4 y roadmap

FlatCAM (Plus 1.3.6) tiene una documentación C4 completa en `/home/th3g3ntl3man/Code/flatcam/docs`
(`architecture/`, `features/{app-shell,cam-tools,cncjob,excellon,geometry,gerber,project-io,scripting}`,
`glossary.md`, `operations/`, `security/`) construida con la misma forma que la de Camcraft (`docs/`).
Esta ficha compara ambos conjuntos capacidad por capacidad, documenta el resultado y convierte la
distancia en un roadmap de paridad funcional.

## Surfaces

- `docs/planning/flatcam-parity/` (README + 01–08)
- `docs/README.md`, `odd/tasks/INDEX.md`
- correcciones del C4 que la comparativa falsificó: `docs/api/cli.md`, `docs/architecture/c4-containers.md`,
  `docs/features/document-workspace/data.md`, `odd/reports/flatcam-baseline.md`
- `odd/tasks/138-flatcam-parity.md`

## Specs

- **S1** — Leer la documentación C4 de FlatCAM y compararla con lo que Camcraft tiene hoy. Origen:
  «he generado la documentacion C4 de flatcam para que la leas y compares con lo que tenemos actualmente».
- **S2** — El resultado de la comparativa queda documentado en el repositorio. Origen: «El resultado de
  esa comparativa la documentas».
- **S3** — Existe un roadmap para conseguir similitud funcional con FlatCAM. Origen: «creas un roadmap
  para conseguir similitud funcional con flatcam».
- **S4** — Meticulosidad verificable: cobertura de todas las capacidades documentadas de FlatCAM, cada
  afirmación sobre Camcraft verificada contra el código (no contra la documentación propia), y cada
  afirmación sobre FlatCAM citando su documento. Origen: «Se meticuloso».
- **S5** — La **superficie de comandos** es parte de la paridad: los comandos de la topbar de FlatCAM
  que el humano quiera tener aparecen en la ribbon de Camcraft. Lo que queda fuera es la apariencia y
  la ubicación de los widgets (Qt vs ribbon), no el inventario de lo que se puede invocar. Origen: «hay
  comandos en su topbar que me gustaria tenerlos en nuestra ribbon».
- **S6** — Decisiones de producto del humano (L4), que acotan el alcance de la paridad y **mandan
  sobre la propuesta del inventario**: el banco de trabajo es **visor** — la geometría viene del CAD,
  la ribbon no lleva autoría (`autoria: visor`); el origen de trabajo **sale siempre del tablero**
  (`origen: tablero`); los comandos de viso-confort entran **en la misma ola** que el resto de la
  superficie de trabajo (`visoconfort: misma-ola`), que al caer la autoría pasan a ser la primera;
  la doble cara es **procedimiento de taller** (`doblecara: taller`); la calculadora de V-bit **entra**
  (`vbit: si`); «Informar de un fallo» y «Acerca de» **se construyen** (`distribucion: si`), porque el
  producto se distribuye fuera de este repositorio. Consecuencia: la mitad de autoría de `03` deja de
  ser un gap y pasa a ser alcance renunciado, con su razón escrita.

### Decisiones de alcance (tomadas por el orquestador, rebatibles)

- **D1 — Qué significa «similitud funcional».** Paridad de **capacidad observable** en el dominio de
  fabricación (importar, modelar, generar toolpaths, simular, exportar, automatizar), no paridad de
  presentación: la GUI Qt de FlatCAM, su sistema de plugins y su consola Tcl no se replican como
  tales; se comparan por la capacidad que habilitan y se marcan `sustituido` cuando Camcraft la cubre
  con otro mecanismo (p. ej. `cam-cli` en lugar de consola Tcl). **Enmienda (L2):** «presentación»
  excluye apariencia y disposición de widgets, **no** el inventario de comandos invocables — eso lo
  fija S5 y lo mide T9. Un comando de la topbar de FlatCAM ausente en nuestra ribbon sigue siendo un
  gap de paridad, no `fuera-de-alcance`.
- **D2 — Fuente de verdad de cada lado.** Para FlatCAM, sus documentos C4 (lo que declara hacer). Para
  Camcraft, su **código** en `HEAD`; la documentación propia se cita sólo para detectar divergencias
  doc↔código, que son en sí mismas hallazgo.
- **D3 — Idioma.** Los documentos entregables van en español (convención de `docs/`), con
  identificadores, tipos y nombres de archivo en inglés.

## Tasks

- **T1** — `docs/planning/flatcam-parity/01-documento-y-espacio.md`: shell/app-shell, ciclo de vida de
  documento, workspace, capas, visor 2D/3D y simulación. Route: writer. Commit: sí.
- **T2** — `02-importacion-de-fabricacion.md`: Gerber, Excellon, detección de roles y ensamblado de
  board. Route: writer. Commit: sí.
- **T3** — `03-geometria-y-autoria.md`: geometría, edición, primitivas, booleanos, y biblioteca de
  herramientas (tool DB). Route: writer. Commit: sí.
- **T4** — `04-toolpaths-y-cncjob.md`: operaciones de mecanizado, `CNCJob`, preprocesadores, orden de
  trabajo. Route: writer. Commit: sí.
- **T5** — `05-exportacion-y-automatizacion.md`: exportación/intercambio (G-code, SVG, DXF, PDF,
  proyectos) y automatización (Tcl en FlatCAM vs `cam-cli`). Route: writer. Commit: sí.
- **T6** — `06-matriz-de-paridad.md`: matriz consolidada de capacidades (agrega los registros de
  T1–T5) con veredicto por dominio y contadores. Route: writer. Commit: sí.
- **T7** — `07-roadmap-paridad.md`: roadmap ejecutable — olas con dependencias, criterios de salida
  medibles por gap (`G-*`), dimensionamiento y riesgos. Route: writer. Commit: sí.
- **T8** — Índices y verificación: `README.md` del set, alta en `docs/README.md`, fila en
  `odd/tasks/INDEX.md`, y `scripts/check-docs.sh` + `scripts/check-citations.sh` en verde. Route:
  writer. Commit: sí.
- **T9** — `08-superficie-de-comandos.md` (S5): inventario de los comandos que FlatCAM expone —menús,
  topbar, atajos, y su comando Tcl equivalente como identificador estable— contra las recetas de
  ribbon y comandos de Camcraft (`src/lib/components/**`, `src-tauri`, `cam-cli`), con una fila por
  comando y estado `paridad`/`ausente`/`sustituido`, y los gaps `G-UI-NN` que falten para tenerlos.
  Debe leer también la matriz de T6 para no duplicar los `G-*` de otros dominios: si un comando falta
  porque falta la capacidad de fondo, la fila apunta al gap de ese dominio en vez de crear otro.
  Route: writer. Commit: sí.
- **T10** — Corrección del C4 que la comparativa falsificó (autorizado por L2): las citas corridas, la
  superficie real de `export` en `docs/api/cli.md`, la lista de comandos de `cam-cli` en
  `c4-containers.md`, las cifras de `odd/reports/flatcam-baseline.md` contra los goldens, y el defecto
  de los extras del `.cmc` en `document-workspace/data.md` registrado como defecto abierto (nunca como
  comportamiento pretendido). Route: writer. Commit: sí.
- **T11** — Reconciliación de las colisiones que T6 encontró entre documentos (no visibles desde
  ningún dominio aislado): las 6 filas que delegan a un dueño inexistente, la contradicción del `.cmc`
  entre 01 y 05 (la evidencia sostiene la pérdida), el autoguardado contado dos veces, y el
  incumplimiento de `NonCopperClearParams.direction` que no tenía gap. Recalcula los contadores de 06 y
  prueba la equivalencia mecánica entre 06 y los cinco documentos. Route: writer. Commit: sí.

## Log

- **L1** — «he generado la documentacion C4 de flatcam para que la leas y compares con lo que tenemos
  actualmente. El resultado de esa comparativa la documentas y creas un roadmap para conseguir
  similitud funcional con flatcam. Se meticuloso» (2026-12-11). Seguido de: «se me ha olvidado decirte
  donde esta»; la ubicación se localizó en `/home/th3g3ntl3man/Code/flatcam/docs`.
- **L2** — «1. tienes razon, por eso dije funcional, porque la ui es diferente en los dos. Aunque si te
  digo, hay comandos en su topbar que me gustaria tenerlos en nuestra ribbon. 2. vale, te doy dos
  opciones, la primera es actualizar nuestra doc C4 y de ahi a hacer comparacion, o la segunda seria
  comparar codigo - codigo.....Escoge la que mas te guste. 3. Exacto. asi es.» (2026-12-11).
  Decisión: se conserva el método asimétrico en curso —docs de FlatCAM como índice de capacidad, con su
  código para desambiguar; código de Camcraft como única verdad de Camcraft— porque doc-contra-doc mide
  calidad de documentación (el propio C4 ya falló en un dominio: 4 citas corridas, la garantía falsa de
  los extras del `.cmc` y la contradicción sobre el shell) y código-contra-código es intratable del lado
  FlatCAM. La opción de actualizar el C4 entra como consecuencia: las correcciones del C4 se hacen con
  los hallazgos de esta comparativa en la mano, no antes de tenerlos.
- **L3** — Hallazgo de T1 con consecuencia de producto, fuera del alcance de esta ficha:
  `load_document` descarta las entradas desconocidas del `.cmc` y `save_document` escribe un map vacío,
  así que abrir y guardar borra lo que el schema no entiende — la garantía de
  `docs/features/document-workspace/data.md:43` es falsa en el camino que usa la app. Es pérdida de
  datos, no deuda de paridad: pide ficha propia (`G-DOC-10` guarda el criterio, no el arreglo).
- **L4** — Respuestas del humano al formulario de decisiones de producto (2026-12-12): «1. Visor: nada
  de autoría, la geometría viene del CAD; 2. Sale siempre del tablero; 3. Entran en la misma ola que la
  autoría; 4. Es procedimiento de taller; 5. Sí, entra; 6. Sí: el producto se distribuye fuera».
  Cambia el plan, no sólo el orden: la autoría geométrica se **renuncia** como objetivo de paridad (el
  origen de trabajo tampoco se escribe en la app, y la doble cara no se alinea en ella), mientras entran
  la calculadora de V-bit y las pantallas de distribución. El roadmap se reescribe contra estas
  respuestas; la columna `propuesta` del inventario deja de valer donde las contradiga.
- **L5** — Cierre del set (2026-12-12). El cambio total son 4.667 líneas autoradas en 10 commits sobre
  `docs/138-flatcam-parity`, muy por encima del slice de ~400: **la frontera de slice es un documento**
  (`odd/tasks/138`, 01, 02, 03, 04, 05, 06, 08, 07, correcciones del C4), no un recorte inventado a
  mitad de una comparación. El set no se parte más porque cada documento es la unidad que un revisor
  puede leer de una vez; publicarlo como un solo PR es la consecuencia y se decide al publicar, no acá.
  Método elegido en L2 y sostenido: docs de FlatCAM como índice, código de Camcraft como verdad —
  encontró 28 divergencias doc↔código (seis de ellas garantías que el código no cumple) y tres
  consecuencias de producto que la documentación propia ocultaba: el `.cmc` que pierde los extras, el
  reporte de baseline equivocado en bloque y las aperturas Gerber descartadas al importar.
- **L6** — Primer CI del PR #52 (2026-12-12): `policy` y `gate` fallan porque
  `bash scripts/check-citations.sh --symbols-strict` da 30 `symbol-miss`. El modo estricto exige que el
  símbolo nombrado aparezca en la línea citada y nunca había juzgado este set: se escribió sin
  trackear, así que el gate local no estricto pasaba. Corregido en la fuente en `4e5d204`: 27 citas
  apuntaban una línea al lado, dos nombraban el símbolo en el archivo equivocado (`MoveStream` citado
  en `cam-app/src/ncc.rs`, que no lo define; `FOOTER` donde no existe — su definición es
  `src-tauri/crates/cam-post/src/lib.rs:219`) y una fila emparejaba `save_tool` con un documento que no
  lo nombra. Final: `symbols: 298 matched, 0 not-in-line, 2499 no-symbol — strict: no miss(es)`. Ninguna
  cita se borró para poner el gate verde; el set quedó con cuatro citas más que antes (1577 → 1581). La
  negativa `01:222` (`ExitRequested` no aparece bajo `src-tauri/src`) conserva su identificador como
  prosa con `run()` de evidencia, porque ninguna cita puede cargar una ausencia. Lección, una vez y
  clara: **un set de documentación escrito antes de trackearse no lo juzga ningún gate estricto, y su
  precisión de citas queda sin verificar hasta el primer CI** — quien escriba el siguiente debe correr
  `--symbols-strict` antes de declarar los gates en verde, porque el gate no estricto en verde no
  prueba que una cita apunte a la línea correcta.
