---
title: Catálogo de errores
owner: TBD
sources:
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/crates/cam-app/src/command.rs
  - src-tauri/crates/cam-app/src/authoring.rs
  - src-tauri/crates/cam-app/src/generate.rs
  - src-tauri/crates/cam-app/src/ncc.rs
  - src-tauri/crates/cam-cli/src/lib.rs
  - src-tauri/crates/cam-cli/src/main.rs
  - src-tauri/crates/cam-store/src/tool_file.rs
verified: 4b193bf
status: current
---

# Catálogo de errores

Tres capas de error, cada una con su tabla. El mensaje que ve la persona es el `Display` de la
variante (`thiserror::Error` en todas), y en la CLI se imprime como `error: {mensaje}` en stderr con
el código de salida de la capa (`src-tauri/crates/cam-cli/src/main.rs:10-14`). "Reintentar" significa
volver a ejecutar la misma operación sin cambiar nada.

## Capa de dominio — `cam_model::ModelError`

Por qué un documento fue rechazado (`src-tauri/crates/cam-model/src/lib.rs:744-1218`). Se valida al
cargar y después de cada comando, así que estos errores significan que el documento no se guardó ni
se aplicó el cambio.

| Variante | Qué significa | Qué ve la persona | ¿Reintentar? |
|---|---|---|---|
| `UnsupportedSchema` (:747) | La etiqueta de esquema no es la que este build escribe y lee | `unsupported document schema "…"; this build supports "camcraft/document@1"` | No: el archivo es de otro build. Abrirlo con el build que lo escribió |
| `DuplicateLayerName` (:755) | Dos capas con el mismo nombre visible | `two layers share the name "…"; layer names must be unique` | No: renombrar una capa |
| `DrillLayerHasAreaEntity` (:763) | Una capa de taladro contiene geometría de área | `drill layer "…" contains area entity "…"; …` | No: mover la entidad a otra capa |
| `DuplicateId` (:771) | Dos registros comparten identificador | `duplicate {kind} id "…"` | No: el documento está corrupto para este build |
| `UnknownEntity` (:779) | Una herramienta de corte cita geometría inexistente | `toolpath "…" references unknown entity "…"` | No: re-apuntar o borrar la herramienta |
| `NonPositiveJobDimension` (:787) | Una dimensión del trabajo es cero o negativa | `job {campo} must be positive, got … mm` | No: corregir la medida |
| `InvalidGeometry` (:795) | La geometría del documento no pasa la validación del kernel | `invalid geometry: …` (mensaje del kernel) | No: la geometría hay que rehacerla |
| `InvalidExcArea` (:798) | Un área de exclusión está mal formada | `exc_areas[i] boundary j is invalid: …` | No: corregir el contorno |
| `OpenContourNotCuttable` (:808) | Se asignó un contorno abierto a una herramienta que corta | `… needs closed geometry, entity "…" is open` | No: cerrar el contorno |
| `DrillNotCuttable` (:825) | A una herramienta de taladro se le dio geometría de la que no sale un agujero; desde el tramo 146 (O21 S17) una ranura sí es aceptada —se taladra en su punto medio o se recorre según `DrillingParams::slot_mode`— y queda el contorno abierto | mensaje que nombra la entidad, lo encontrado y lo que el taladro necesita | No: elegir un taladro, un círculo o una ranura |
| `IsolationPassesTooSmall` (:835) | `passes` de aislamiento < 1 | `… isolation passes must be at least 1, got …` | No |
| `IsolationOverlapOutOfRange` (:845) | `overlap` fuera de [0, 1] o no finito | `… isolation overlap must be a finite number between 0 and 1, got …` | No |
| `IsolationCutDepthNotPositive` (:853) | Profundidad de aislamiento ≤ 0 | `… isolation cut depth must be positive, got … mm` | No |
| `NonCopperClearOverlapOutOfRange` (:863) | `overlap` del despeje fuera de [0, 1] | `… non-copper clear overlap must be a finite number between 0 and 1, got …` | No |
| `NonCopperClearMarginNegative` (:871) | Margen del despeje negativo | `… non-copper clear margin must not be negative, got … mm` | No |
| `NonCopperClearCutDepthNotPositive` (:879) | Profundidad del despeje ≤ 0 | `… non-copper clear cut depth must be positive, got … mm` | No |
| `NonCopperClearCopperOffsetNegative` (:889) | Offset de cobre negativo | `… non-copper clear copper offset must not be negative, got … mm` | No |
| `CutoutCutDepthNotPositive` (:897) | Profundidad de corte del contorno ≤ 0 | `… cutout cut depth must be positive, got … mm` | No |
| `CutoutPassDepthNegative` (:905) | Profundidad de pasada negativa | `… cutout pass depth must not be negative, got … mm` | No |
| `CutoutTabWidthNotPositive` (:913) | Ancho de pestaña ≤ 0 | `… cutout tab width must be positive, got … mm` | No |
| `CutoutTabOutsideContour` (:923) | Una pestaña cae fuera del contorno del que se corta | `… cutout tab at position … is not inside a closed contour it is cut from` | No: mover la pestaña |
| `PaintOverlapOutOfRange` (:933) | `overlap` de paint fuera de [0, 1] | `… paint overlap must be a finite number between 0 and 1, got …` | No |
| `PaintCutDepthNotPositive` (:941) | Profundidad de paint ≤ 0 | `… paint cut depth must be positive, got … mm` | No |
| `DrillingCutDepthNotPositive` (:949) | Profundidad de taladro ≤ 0 | `… drilling cut depth must be positive, got … mm` | No |
| `DrillingPeckDepthNegative` (:957) | Peck negativo | `… drilling peck depth must not be negative, got … mm` | No |
| `DrillingDwellNegative` (:965) | Dwell negativo | `… drilling dwell must not be negative, got … s` | No |
| `PanelizeRowsTooSmall` (:973) | Filas de panelizado < 1 | `… panelize rows must be at least 1, got …` | No |
| `PanelizeColumnsTooSmall` (:981) | Columnas de panelizado < 1 | `… panelize columns must be at least 1, got …` | No |
| `PanelizeSpacingXNegative` (:989) | Separación horizontal negativa | `… panelize spacing_x must not be negative, got … mm` | No |
| `PanelizeSpacingYNegative` (:997) | Separación vertical negativa | `… panelize spacing_y must not be negative, got … mm` | No |

Ninguna variante de esta capa es transitoria: todas describen el contenido del documento, no el
entorno, así que reintentar la misma operación sobre el mismo documento vuelve a fallar.

## Capa de aplicación — `cam-app`

Cuatro enums: lo que la interfaz rechaza antes de tocar el documento (`CommandError`), lo que se
rechaza al crear una herramienta de corte (`AuthoringError`), lo que se rechaza al generar su
movimiento (`GenerateError`) y lo que se rechaza al derivar el despeje de cobre (`NccError`).

| Enum y variante | Qué significa | Qué ve la persona | ¿Reintentar? |
|---|---|---|---|
| `CommandError::Invalid` (`command.rs:946`) | El documento quedaría inválido, así que el comando no se aplicó; envuelve un `ModelError` | `the command was refused: {mensaje de la capa de dominio}` | No: corregir lo que el mensaje de dominio nombra |
| `CommandError::UnknownLayer` (:854) | La capa destino no existe | `layer "…" does not exist` | No |
| `CommandError::UnknownEntity` (:857) | La entidad destino no existe | `entity "…" does not exist` | No |
| `CommandError::EntityCitedByToolpath` (:862) | Borrar la entidad dejaría una herramienta colgando | `entity "…" is cited by toolpath […]; re-point or delete the toolpath first` | Sí, después de re-apuntar o borrar la herramienta |
| `CommandError::OpenContour` (:870) | El comando necesita geometría cerrada y recibió un contorno abierto | `entity "…" is open; a closed contour is required` | No |
| `CommandError::UnknownToolpath` (:873) | La herramienta no existe | `toolpath "…" does not exist` | No |
| `CommandError::DuplicateToolpath` (:876) | Ya hay una herramienta con ese id | `toolpath "…" already exists` | No: elegir otro id |
| `CommandError::EmptySelection` (:879) | El comando necesita al menos una entidad y no recibió ninguna | `no entities were selected` | Sí, tras seleccionar |
| `CommandError::DuplicateEntity` (:882) | Ya hay una entidad con ese id | `entity "…" already exists` | No: elegir otro id |
| `CommandError::NonPositiveSize` (:885) | Un tamaño es cero, negativo o no finito | `{parámetro} must be a positive finite number, got …` | No |
| `CommandError::EmptyToolpathName` (:896) | El nombre nuevo de la herramienta está vacío; no se registra paso de undo porque nada cambió | `a toolpath's name must not be empty` | No |
| `CommandError::TooFew` (:899) | Un conteo está por debajo del mínimo de la forma | `{parámetro} must be at least {mínimo}, got …` | No |
| `CommandError::OutOfRange` (:909) | Un parámetro cae fuera del rango de la forma | `{parámetro} must be {requisito}, got …` | No |
| `CommandError::Geometry` (:919) | La construcción de geometría falló | `invalid geometry: …` | No |
| `AuthoringError::UnknownToolpath` (`authoring.rs:97`) | El documento no tiene esa herramienta | `toolpath "…" is not in the document` | No |
| `AuthoringError::EmptySelection` (:103) | La petición no nombra ninguna entidad | `… was given nothing to cut: the selection is empty` | Sí, tras seleccionar |
| `AuthoringError::UnknownEntity` (:109) | Un id de la selección no está en el documento | `… cites entity "…", which is not in the document` | No |
| `AuthoringError::WrongEntityKind` (:117) | La entidad no es del tipo que la operación consume | `… cites entity "…", which is a {encontrado}, not a {esperado}` | No |
| `AuthoringError::OpenContourNotCuttable` (:132) | Operación de corte sobre un contorno abierto | `… cannot cut entity "…": it is an open contour, and cutting needs a closed contour` | No |
| `AuthoringError::UnmachinableLayer` (:143) | La geometría está en una capa cuyo rol el modelo prohíbe mecanizar | `… cannot machine entity "…": it is on layer "…", whose role {rol} the tool must not enter` | No: mover la geometría de capa |
| `AuthoringError::AmbiguousSelection` (:157) | Se nombró capa **y** entidades a la vez | `… was given both a layer and explicit entities: name one, not both` | No |
| `AuthoringError::MissingSelection` (:163) | No se nombró ni capa ni entidades | `… was given no selection: name a layer or explicit entities` | No |
| `AuthoringError::UnknownLayer` (:169) | La capa de la petición no está en el documento | `… cites layer "…", which is not in the document` | No |
| `AuthoringError::UnsupportedOperation` (:179) | La operación no tiene estrategia con la que crear la herramienta | `… uses {operación}, which cannot be authored here: {razón}` | No: la operación no existe todavía |
| `AuthoringError::Command` (:189) | El comando que aplica la mutación la rechazó; no se escribió nada | el mensaje del `CommandError` | depende del `CommandError` envuelto |
| `GenerateError::UnknownToolpath` (`generate.rs:69`) | El documento no tiene esa herramienta | `toolpath "…" is not in the document` | No |
| `GenerateError::UnknownEntity` (:75) | La herramienta cita una entidad inexistente | `… cites entity "…", which is not in the document` | No |
| `GenerateError::WrongEntityKind` (:83) | La entidad no es del tipo que la operación corta | `… cites entity "…", which is a {…}, not a {…}` | No |
| `GenerateError::NoToolLibrary` (:95) | No hay biblioteca abierta, así que no hay herramienta que resolver | `no tool library is open, so toolpath "…" cannot resolve its tool` | Sí, tras abrir la biblioteca |
| `GenerateError::UnknownTool` (:101) | La herramienta está atada a un id que la biblioteca no tiene | `… is bound to tool "…", which is not in the tool library` | Sí, tras importar o crear la herramienta |
| `GenerateError::UnknownToolNumber` (:109) | El número de herramienta no lo lleva ninguna herramienta de la biblioteca | `… names tool number N, and no tool in the library carries it` | Sí, tras añadir la herramienta |
| `GenerateError::AmbiguousToolNumber` (:121) | Varias herramientas comparten el número, y el documento no dice cuál es | mensaje que lista las herramientas que lo llevan y termina `… is refused rather than resolved to whichever the library lists first` | No: renumerar en la biblioteca |
| `GenerateError::DrillContourNotCircular` (:134) | Un taladro cita un contorno cerrado que no es un círculo | `… a closed contour that is not a circle: a legacy hole is drilled at a circle's centre, and this contour has no one centre to drill` | No |
| `GenerateError::DrillDiameterMismatch` (:146) | El diámetro registrado del agujero no es el que corta la herramienta | mensaje con los dos diámetros | No: usar la herramienta del diámetro correcto |
| `GenerateError::MissingCuttingData` (:163) | La biblioteca no registra un campo que la herramienta necesita (diámetro, avance, plunge o husillo) | `tool "…" has no {campo} in the tool library, and toolpath "…" cannot run without one: a substitute the generator invented would be a number nobody measured` | Sí, tras medir y guardar el dato en la biblioteca |
| `GenerateError::DwellUnsupported` (:176) | La herramienta declara un dwell que el motor de movimiento no sabe expresar | `… declares a dwell of … s at the bottom of each hole, and the motion engine cannot express a dwell: the value would be dropped, so the toolpath is refused` | Sí, poniendo dwell en 0 |
| `GenerateError::UnsupportedOperation` (:184) | La operación no tiene estrategia que este servicio alcance; desde el tramo 146 la única es `Paint` (`generate.rs:595-599`) | `… uses {operación}, which this generator does not compute: {razón}` | No: la estrategia no existe |
| `GenerateError::Operation` (:194) | Una estrategia de `cam-ops` rechazó los parámetros de la herramienta | `… cannot be generated: {error de la estrategia}` | No |
| `GenerateError::Clearing` (:203) | La derivación del despeje de cobre rechazó la herramienta | `… cannot be cleared: {error}` | No |
| `GenerateError::Geometry` (:212) | El kernel rechazó la geometría de la herramienta | `… has unusable geometry: {error}` | No |
| `GenerateError::PanelizeConstraintExceeded` (`generate.rs:229-239`) | La rejilla de un `Panelize` pasa un tope que el documento declaró (`constrain_x`/`constrain_y`), medido antes de emitir un solo move | `… declares a maximum panel {eje} of {tope} mm, and its grid spans {pedido} mm: the copies are not shrunk or dropped…` | No: ensanchar el tope o reducir la rejilla |
| `NccError::UnknownEntity` (`ncc.rs:42`) | La herramienta cita una entidad que el documento no tiene | `toolpath "…" references unknown entity "…"` | No |
| `NccError::NotAContour` (:50) | La entidad citada no es un contorno | `toolpath "…" entity "…" is not a contour` | No |
| `NccError::Geometry` (:58) | El kernel rechazó la derivación del despeje | `toolpath "…" cannot be cleared: {error}` | No |

## Capa de línea de comandos — `cam-cli`

El contrato está en la constante `HELP` (`src-tauri/crates/cam-cli/src/lib.rs:60-155`): salida de <!-- citations-check: no-symbol -->
máquina (informe, documento, G-code, CSV, HTML) por **stdout**, diagnósticos humanos por **stderr**.

| Código | Significado | Qué va a stdout | Qué va a stderr | ¿Reintentar? |
|---|---|---|---|---|
| `0` | Éxito | el informe, el documento o el programa pedido | nada | — |
| `2` | Entrada inválida o un documento que el comando no puede leer (`lib.rs:176-181`) | nada | `error: {mensaje}` | Solo tras corregir la entrada |
| `3` | Esquema de documento no soportado (`lib.rs:183-187`); es el `ModelError::UnsupportedSchema` mapeado (`lib.rs:287-293`) | nada | `error: unsupported document schema …` | No: el archivo es de otro build |
| `4` | Error del post-procesador: un `.pp` que no parsea o que no puede emitir (`lib.rs:190-194`) | nada | `error: {mensaje del parser o del emisor}` | Solo tras corregir el `.pp` |
| `5` | Problemas de vectores encontrados por `check` (`lib.rs:197-201`) | el informe de vectores | el mismo informe como error | No cambia sin editar la geometría |

En un script (`cam-cli script <archivo.cam>`) un fallo conserva el código de su subcomando y antepone
la posición: `line {línea}:{columna}: {mensaje}` (`lib.rs:204-216`), así que un `4` sigue siendo un `4`.

El comentario de cabecera del crate menciona un séptimo código, `7`, para un anidado que no colocó
todas las instancias (`lib.rs:7-9`), pero `Failure` no tiene constructor con ese código —solo
`input`, `schema`, `post` y `vectors`— y `HELP` no lo lista. Hoy un anidado incompleto sale por el
camino de entrada inválida.

## Negativas deliberadas

El repositorio prefiere rechazar antes que inventar un valor, y lo dice en el código:

- **Nunca se inventa un avance.** `GenerateError::MissingCuttingData` existe porque
  `cam_store::tools::CuttingData` guarda avance, plunge y husillo como `Option` a propósito: "a feed
  the library invented would be a number nobody measured" (`generate.rs:8-13`). La brecha se cierra
  rechazando, no sustituyendo: `tool_spec` construye el `ToolSpec` "only from measured library data"
  y devuelve la variante nombrando el campo que falta (`generate.rs:566-586`).
- **Nunca se cae un dwell en silencio.** `DwellUnsupported` se lanza cuando el valor solo podría
  descartarse (`generate.rs:171-176`).
- **Nunca se adivina la herramienta.** `AmbiguousToolNumber` rechaza en vez de resolver a la primera
  de la lista (`generate.rs:115-121`).
- **Nunca se adivina un diámetro de agujero.** Un agujero que la herramienta atada no puede cortar se
  rechaza nombrando los dos diámetros (`generate.rs:28-31`).
- **Nunca se adivina un tipo de herramienta.** Un slug de tipo desconocido en un archivo de
  biblioteca es "a refusal that names it, never a silent fallback to a flat end mill"
  (`cam-store/src/tool_file.rs:12-14`).
- **Nunca se adivina un centro.** Un contorno cerrado que no es un círculo se rechaza porque "has no
  one centre to drill" (`cam-model/src/lib.rs:813-823`).
- **Nunca se inventa la ruta de un log.** `bug_report_info` publica `logPath` sólo cuando el archivo
  existe: `written_log_path` filtra con `is_file` y devuelve `null` mientras el pánico no haya
  escrito nada, así que el informe de un fallo dice que no hay log en vez de enseñar una ruta que no
  lleva a nada (`src-tauri/src/lib.rs:written_log_path`).

## Preguntas abiertas

- Código de salida del anidado incompleto: `TBD (owner: TBD)`. El comentario de `cam-cli` promete `7`
  (`lib.rs:9`); el código no lo implementa.
- Cómo se muestran estos errores en la ventana cuando no pasan por la CLI: `TBD (owner: TBD)`.
  `src-tauri/src/lib.rs` publica `CommandErrorDto { code, message }` por IPC, y este documento cubre
  los enums de dominio y aplicación, no el catálogo de `code` de esa DTO.
