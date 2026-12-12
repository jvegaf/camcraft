---
page-id: 39
title: "Toolpaths y CNCJob: FlatCAM vs Camcraft"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Toolpaths y CNCJob: FlatCAM vs Camcraft

Compara cómo FlatCAM-Plus 1.3.6 convierte geometría y taladros en un programa de máquina
(operaciones, `CNCJob`, preprocesadores, orden de trabajo) con lo que Camcraft tiene hoy en `HEAD`, y
convierte cada distancia en un hueco priorizable. No cubre la biblioteca de herramientas como modelo de
datos (documento 03), la importación (02), la geometría/booleanos (03) ni los formatos de exportación y
la automatización (05).

## 1. Alcance y fuentes

Las citas de FlatCAM van como `flatcam:<ruta>:<línea>` (`flatcam:defaults.py:394`, por ejemplo): la
ruta es relativa a la raíz de su repositorio, `/home/th3g3ntl3man/Code/flatcam`, con la línea, el rango
`N-M` o la lista `N,M` detrás, y se comprueban a mano abriendo esa ruta en ese checkout. El gate de
citas de este repositorio no las juzga: sólo lee rutas de este árbol y una ruta con esquema no lo es.
Todo lo que se afirma de Camcraft se verificó contra su código en `HEAD` y se cita como `ruta:línea` de
este repositorio.

| Fuente | Qué se leyó |
|---|---|
| flatcam/docs/features/cncjob/README.md, data.md, flows.md, states.md | Objeto `CNCJob`, generación desde geometría, contrato del preprocesador, ensamblado del archivo, estadísticas, estados del job y del multi-herramienta |
| flatcam/docs/features/cam-tools/README.md, flows.md, data.md | Sólo la mitad de generación de operaciones (inventario de tools, aislamiento, NCC, paint, cutout, milling); la definición de la herramienta y su tabla de parámetros pertenece al documento 03 |
| flatcam/docs/architecture/c4-containers.md | Componentes de job y de preprocesadores, y la dependencia tools → preprocesadores |
| flatcam/docs/glossary.md | Vocabulario de toolpath: `CNC job`, `Isolation routing`, `Milling`, `Multi-depth`, `NCC`, `Paint`, `Preprocessor`, `Clearance` |
| FlatCAM, código (`camlib.py`, `appObjects/GeometryObject.py`, `appPlugins/ToolIsolation.py`, `appPlugins/ToolDrilling.py`, `defaults.py`) | Sólo para desambiguar una afirmación de su documentación: la ley de offset del aislamiento, el orden de paths, la fórmula de `new_tooldia`, `routing_time` y los valores `tools_*` |
| `docs/features/toolpath-generation-post/README.md`, `flows.md` | Intención de Camcraft sobre generación y post-proceso (evidencia de intención, nunca de hecho) |
| `docs/architecture/c4-containers.md`, `c4-context.md`, `nfr.md` | Contenedores, capas de crates y techos de performance declarados |
| `src-tauri/crates/cam-ops`, `cam-post`, `cam-sim`, `cam-model`, `cam-ui`, `cam-app`, `src-tauri/src` | Estado real de cada operación, del emisor, del job y de su simulación |
| [fixtures/baseline](../../../fixtures/baseline/), [flatcam-baseline.md](../../../odd/reports/flatcam-baseline.md), [f4-ncc-benchmark.md](../../../odd/reports/f4-ncc-benchmark.md), [ncc-regression.md](../../../odd/reports/ncc-regression.md), `scripts/baseline/flatcam_measure.py` | Números medidos (moves, cortes/viajes, mm de path, segundos) contra los que se puede medir la paridad |

## 2. Capacidades de FlatCAM en este dominio

**Objeto y generación.** Un `CNCJob` es un objeto del proyecto (`kind` `cncjob`) que guarda el texto
G-code, su geometría parseada por movimiento, los parámetros por herramienta y las estadísticas
(`flatcam:docs/features/cncjob/README.md:70-88`). Se produce desde un objeto `Geometry` (milling),
desde un `Excellon`
(taladrado) o abriendo un fichero G-code (`flatcam:docs/features/cncjob/README.md:36,37`).
`generate_from_geometry_2`
hace una única pasada con estas etapas fijas: validar parámetros, aplanar, offset opcional por
herramienta, ordenar los paths, resolver el preprocesador por nombre y emitir por path
(`flatcam:docs/features/cncjob/flows.md:23-88`).

**Herramienta de generación.** `milling` corta un `Geometry` con offset `in`/`out`/custom por
herramienta, `z_cut`, `z_move`, avances XY/Z/rápido, multidepth con `depthperpass`, extracut, dwell y
toolchange; el job multi-herramienta itera la tabla de herramientas en su orden de alta, asigna el
número de herramienta por iteración y emite `start_code` sólo para la primera
(`flatcam:appObjects/GeometryObject.py:707,800-830`). Las otras operaciones CAM **no** emiten G-code: producen
un `Geometry` derivado que después se muele con `milling` — aislamiento (`flatcam:docs/glossary.md:165-171`),
NCC (`flatcam:docs/glossary.md:190-196`), paint/pour (`flatcam:docs/glossary.md:216-220`), cutout con pestañas
(`flatcam:defaults.py:553-568`).

**Orden de trabajo.** Antes de emitir, los paths se reordenan con un optimizador seleccionable
(`flatcam:camlib.py:5642-5684`: metaheurístico OR-Tools, OR-Tools básico, TSP, RTree, sin orden); el taladrado
tiene su propio selector (`flatcam:appPlugins/ToolDrilling.py:2062`) y una opción de orden por herramienta
(`flatcam:defaults.py:409`).

**Preprocesadores.** Un preprocesador es una clase registrada por metaclass cuyo nombre es el contrato:
el comportamiento se elige por subcadena del nombre (`laser`, `Roland`, `hpgl`, `paste`, …), no por una
capacidad declarada (`flatcam:docs/features/cncjob/README.md:140-155`). La interfaz expone un método
por bloque
(`start_code`, `feedrate_code`, `lift_code`, `spindle_code`, `rapid_code`, `linear_code`, `end_code`,
`flatcam:docs/features/cncjob/README.md:86`) y se envían 27 módulos
(`flatcam:docs/features/cncjob/README.md:90-138`). El archivo final es
`header + start + prepend + body + append + footer` (`flatcam:docs/features/cncjob/flows.md:151-169`).

**Estadísticas y dibujo.** Cada job acumula `travel_distance` (distancia total, continua entre
herramientas) y `routing_time = total_cut / feedrate` en minutos (`flatcam:camlib.py:5814-5815`,
`flatcam:docs/features/cncjob/data.md:142-143`); el lienzo dibuja viaje y corte con colores distintos
(`flatcam:docs/features/cncjob/README.md:174-179`).

**Capacidades del job que no son del programa.** Compensación y nivelación de la cama (`seg_x`, `seg_y`,
`is_segmented_gcode`, `_bed_*`, `flatcam:docs/features/cncjob/data.md:134-136`) y variantes de
toolchange con sondeo
(preprocessors/Toolchange_Probe_MACH3, `flatcam:docs/features/cncjob/README.md:140-155`).

## 3. Estado de Camcraft, verificado contra código

**Cadena de generación.** `cam_app::generate` resuelve toolpath, geometría y herramienta y llama a una
entrada de `cam-ops` por variante (`src-tauri/crates/cam-app/src/generate.rs:246-250`): `Isolation` →
`unite_copper` + `isolation_moves`, `Cutout` → `cutout` + `mouse_bite_drills`, `Drilling` → `drill`,
`NonCopperClear` → `cam_app::ncc::clear_non_copper`. `Paint` y `Panelize` se rechazan por nombre
(`src-tauri/crates/cam-app/src/generate.rs:423-427`). El resultado es **un `MoveStream` de un solo
segmento** por toolpath (`crates/cam-app/src/generate.rs:400-412`), ruteado después alrededor de las
zonas de exclusión (`:413`). El host los une en orden documental, toolpath por toolpath
(`src-tauri/src/program.rs:148-160`), y `cam_post::emit` los convierte en texto
(`crates/cam-post/src/emit.rs:79`).

**Operaciones.** Aislamiento: pasadas con la ley `dia*((2i+1)/2) - i*overlap*dia`
(`crates/cam-ops/src/isolation.rs:582`), `kind` exterior/interior/full (`:306`), sentido por
`orient_contours` (`:659`), guardia anti-mordida contra el cobre protegido (`:684`), y por contorno:
rápido a Z seguro, plunge, corte, retract (`:731-780`). NCC: envolvente no-cobre con `margin` y
`copper_offset` (`crates/cam-app/src/ncc.rs:131-148`), relleno por anillos, líneas o seed
(`:150-160`), recorte del keep-out a radio de herramienta (`:165-186`) y moves (`:193`). Cutout: perfil
exterior por `margin` con pestañas y profundidad por pasada (`crates/cam-ops/src/follow.rs:50-96`);
mouse bites con ⌀0,8 mm y paso 1,6 mm como constantes (`:182-183`). Taladrado: tour de vecino más
cercano sembrado en el agujero de menor Y (`crates/cam-ops/src/peck.rs:237`) con pecks y retract a Z
seguro (`:75-120`); plan por herramienta con vecino más cercano + 2-opt y recuento de toolchanges
(`crates/cam-ops/src/excellon_drill.rs:85-96`).

**Profundidad y multidepth.** `pass_depths` parte de `start_depth` y avanza `step` hasta `cut_depth`
(`crates/cam-ops/src/shared.rs:425-439`); lo usan perfil (`crates/cam-ops/src/follow.rs:273-277`),
pocket (`crates/cam-ops/src/rings.rs:136-140`), taladro (`crates/cam-ops/src/peck.rs:106`) y la
trayectoria de slots (`crates/cam-ops/src/excellon_drill.rs:267`). `Isolation` y
`NonCopperClear` no tienen profundidad por pasada: sólo `cut_depth`
(`crates/cam-model/src/lib.rs:463-477`, `:481-498`).

**Z de seguridad y viajes.** El nivel de seguridad es la constante `DEFAULT_SAFE_Z_MM = 5.0`
(`crates/cam-model/src/lib.rs:169`), usada literalmente por cada estrategia
(`crates/cam-ops/src/isolation.rs:731`, `crates/cam-ops/src/ncc.rs:567`); el `MoveStream` lleva `safe_z`
y `home` (`crates/cam-move/src/lib.rs:227-234`). El viaje de exclusión se reescribe con
`route_stream_around_exc_areas` y `route_travel_around_exc_areas_with_tool`
(`crates/cam-ops/src/exc_travel.rs:13`, `:58`).

**Herramienta y post.** Cada `Segment` nombra herramienta, forma, `feed_rate`, `plunge_rate` y
`spindle_speed` (`crates/cam-move/src/lib.rs:204-223`). El emisor inserta un bloque `TOOLCHANGE` cuando
el número de herramienta cambia entre segmentos (`crates/cam-post/src/emit.rs:155-182`), con tres estilos
—estándar, Marlin M6 y Repetier pause— (`crates/cam-post/src/lib.rs:91-118`); el dialecto tiene 20
bloques y ninguna ranura para dwell (`crates/cam-post/src/lib.rs:192-213`). Los tres `.pp` incluidos son
datos del proyecto (`crates/cam-post/src/lib.rs:46-56`); el `TOOLCHANGE` de GRBL no lleva Z ni XY
(`crates/cam-post/posts/grbl.pp:64`) y el `FOOTER` sólo emite `M5`/`M30`
(`crates/cam-post/posts/grbl.pp:24`).

**Job, estadísticas y simulación.** Camcraft no tiene objeto job: el documento guarda `Toolpath`
—operación + parámetros + número de herramienta— y no el programa ni sus movimientos
(`crates/cam-model/src/lib.rs:582-624`). El programa se deriva al emitir; `cam_program` devuelve el texto
(`src-tauri/src/lib.rs:1286-1298`) pero la SPA sólo consume `cam_program_write`
(`src/routes/workbench/+page.svelte:237`). El tiempo de mecanizado se proyecta con `seconds_for`, que
suma cada move a su avance y trata rápidos y retracts al avance del segmento
(`crates/cam-ui/src/view3d/playback.rs:457-508`), y se muestra como reloj de reproducción
(`crates/cam-ui/src/view3d/shell.rs:494`). La simulación por altura existe en `cam-sim`
(`crates/cam-sim/src/lib.rs:1-13`, `crates/cam-sim/src/sweep.rs:57`) pero el host no la enlaza
(`src-tauri/Cargo.toml:29-36`, `docs/architecture/c4-containers.md:131`), y `cam_output` responde
`notAvailableInBuild` para simulación y export (`src-tauri/src/lib.rs:902-903`).

**Evidencia medida disponible.** El baseline comprometido mide aislamiento y taladrado por placa con
`CNCjob.gcode_parsed`: p. ej. `kicad-2l-simple` con herramienta ⌀0,2 mm, 2 pasadas y 15 % de solape da
**19 moves (9 corte / 10 viaje) y 586,41 mm** de path, y su taladrado **177 moves (87/90) y 993,72 mm**
(`fixtures/baseline/kicad-2l-simple.json`, agregado en
[flatcam-baseline.md](../../../odd/reports/flatcam-baseline.md)). En NCC, la placa grande del corpus con
herramienta de 1,0 mm da **222 paths** en FlatCAM frente a 2,09 s de Camcraft
([f4-ncc-benchmark.md](../../../odd/reports/f4-ncc-benchmark.md)). Ninguna de esas cifras se compara hoy
automáticamente con lo que Camcraft emite: el único consumidor de `fixtures/baseline` en tests es un área
de contorno de cobre (`src-tauri/crates/cam-ops/tests/isolation.rs:202`).

### Divergencias doc↔código

| Divergencia | Documentación (intención) | Código (hecho) |
|---|---|---|
| La tarjeta de herramienta promete una línea de tiempo estimado debajo de la tarjeta, y la función termina sin dibujarla | `crates/cam-ui/src/chrome/ribbon.rs:295-300` | `crates/cam-ui/src/chrome/ribbon.rs:428-431` (sólo `add_space` y `return`) |
| `cam-sim` declara que su entrada es el `MoveStream` que el emisor correría | `crates/cam-sim/src/lib.rs:5-7` | El único productor es el preview, que fija avances y husillo constantes (`crates/cam-ui/src/view3d/program.rs:9-11`, `:17`) y no rutea exclusiones ni pasa por `cam_app::generate` |
| El comentario de `CamOutputDto` dice que el build de escritorio no enlaza `cam-post` | `src-tauri/src/lib.rs:880-881` | `src-tauri/Cargo.toml:32` lo enlaza y de ahí sale `cam_program_write` |
| `cam_output` publica el export como no disponible en el build, mientras el comando de export escribe el archivo | `src-tauri/src/lib.rs:903` | `src-tauri/src/lib.rs:1301-1310` |
| `NonCopperClearParams` documenta `connect` y `contour` como comportamiento y la UI los ofrece como casillas | `crates/cam-model/src/lib.rs:488-491`, `crates/cam-ui/src/shell/panels.rs:561-562` | `crates/cam-app/src/ncc.rs:131-193` no lee ninguno de los dos: no cambian un solo move |
| `NonCopperClearParams.direction` existe y la UI lo edita | `crates/cam-model/src/lib.rs:494-495`, `crates/cam-ui/src/shell/panels.rs:575` | `crates/cam-app/src/ncc.rs:150-160` no lo usa; el relleno no orienta contornos |

## 4. Registro de capacidades

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-JOB-01 | Aislar el cobre con N pasadas y separación de herramienta | `flatcam:appPlugins/ToolIsolation.py:1849`, cam-tools/README.md:23 | `crates/cam-ops/src/isolation.rs:582`, `:306` | paridad | Misma ley de offset; FlatCAM expresa el solape en % (`flatcam:appPlugins/ToolIsolation.py:1843`) y Camcraft en fracción (`crates/cam-model/src/lib.rs:467`) |
| C-JOB-02 | Elegir el lado del aislamiento (exterior, interior, ambos) | `flatcam:defaults.py:394` | `crates/cam-model/src/lib.rs:427`, `crates/cam-ops/src/isolation.rs:306` | paridad | Tres valores en ambos |
| C-JOB-03 | Sentido de fresado del aislamiento | `flatcam:defaults.py:393` | `crates/cam-ops/src/isolation.rs:659` | paridad | Climb invierte cada contorno |
| C-JOB-04 | Aislar con punta en V ajustando el ancho a la profundidad | `flatcam:appPlugins/ToolIsolation.py:832`, `flatcam:defaults.py:387-388` | `crates/cam-ops/src/isolation.rs:602` | parcial | La ley existe y está probada; `crates/cam-app/src/generate.rs:309` aísla con el diámetro nominal, sólo `crates/cam-cli/src/commands/isolate.rs:219` deriva profundidad |
| C-JOB-05 | Rest machining del aislamiento | `flatcam:defaults.py:396`, `flatcam:appPlugins/ToolIsolation.py:3077` | `crates/cam-ops/src/ncc.rs:349` (sin llamador en producción) | ausente | G-JOB-11 |
| C-JOB-06 | Despejar el no-cobre por anillos, líneas o seed, con margen y offset de cobre | `flatcam:defaults.py:534-541` | `crates/cam-app/src/ncc.rs:131-160`, `crates/cam-ops/src/ncc.rs:115` | paridad | Los tres métodos del modelo (`crates/cam-model/src/lib.rs:414-422`) se usan |
| C-JOB-07 | NCC: conectar regiones y seguir el contorno | `flatcam:defaults.py:537-538` | `crates/cam-app/src/ncc.rs:131-193` | ausente | Los flags se guardan y se pintan (`crates/cam-ui/src/shell/panels.rs:561-562`) pero no cambian ningún move |
| C-JOB-08 | Cutout con margen, pestañas de retención y multidepth | `flatcam:defaults.py:553-558` | `crates/cam-ops/src/follow.rs:50-96`, `crates/cam-model/src/lib.rs:502-515` | paridad | Pestaña con posición/ancho/alto (`crates/cam-model/src/lib.rs:452-459`) frente a gap/gap_type de FlatCAM |
| C-JOB-09 | Mouse bites parametrizados | `flatcam:defaults.py:565-568` | `crates/cam-ops/src/follow.rs:182-183` | parcial | Diámetro y paso son constantes de compilación, no parámetros |
| C-JOB-10 | Bajar el corte en varias pasadas Z | cncjob/data.md:111-112 | `crates/cam-ops/src/shared.rs:425-439` | parcial | Perfil, pocket y taladro sí; aislamiento y NCC no aceptan profundidad por pasada (`crates/cam-model/src/lib.rs:463-477`, `:481-498`) |
| C-JOB-11 | Solapar el principio y el fin del contorno (extracut) | cncjob/data.md:128 | `crates/cam-ops/src/params.rs:93-110` | ausente | `ProfileParams` no tiene el campo; no hay otro op que lo cubra |
| C-JOB-12 | Z de viaje por trabajo y por herramienta | cncjob/data.md:110 | `crates/cam-model/src/lib.rs:169`, `crates/cam-ops/src/isolation.rs:731` | parcial | El nivel es una constante de 5,0 mm; el `MoveStream` lo lleva pero nadie lo parametriza (`crates/cam-move/src/lib.rs:227-234`) |
| C-JOB-13 | Entrar en plunge vertical y salir a Z seguro entre paths | cncjob/flows.md:79 | `crates/cam-ops/src/follow.rs:292-308`, `crates/cam-ops/src/isolation.rs:731-780` | paridad | Retract a Z seguro entre pasadas, por diseño documentado en `crates/cam-ops/src/follow.rs:225-230` |
| C-JOB-14 | Elegir plunge/retract por avance o por rápido | cncjob/data.md:129 | `crates/cam-ops/src/follow.rs:299` | ausente | El plunge es siempre `Feed`: no hay parámetro ni variante |
| C-JOB-15 | Ordenar los paths antes de emitir | `flatcam:camlib.py:5642-5684`, cncjob/flows.md:77 | `crates/cam-ops/src/isolation.rs:239-240` | ausente | El orden es el que produce el kernel; no hay optimizador ni opción |
| C-JOB-16 | Ordenar el taladrado por proximidad | `flatcam:appPlugins/ToolDrilling.py:2062`, `flatcam:defaults.py:409` | `crates/cam-ops/src/peck.rs:237`, `crates/cam-ops/src/excellon_drill.rs:85-96` | paridad | Vecino más cercano determinista; el plan añade 2-opt |
| C-JOB-17 | Agrupar el trabajo por herramienta y numerarla en el programa | cncjob/states.md:135-156, `flatcam:appObjects/GeometryObject.py:707` | `crates/cam-post/src/emit.rs:155-182`, `src-tauri/src/program.rs:148-160` | parcial | Un segmento por toolpath en orden documental: un T1–T2–T1 cambia dos veces y no hay número de herramienta asignado por trabajo |
| C-JOB-18 | Cambio de herramienta con posición Z/XY y estilos de máquina | cncjob/data.md:124-125, cncjob/README.md:140-155 | `crates/cam-post/src/lib.rs:91-118`, `crates/cam-post/posts/grbl.pp:64-67` | parcial | Tres estilos de toolchange, ninguno con aproximación en Z o XY |
| C-JOB-19 | Arranque, parada y velocidad de husillo | cncjob/data.md:120 | `crates/cam-post/posts/grbl.pp:20-22`, `crates/cam-move/src/lib.rs:220` | parcial | `M3 [S]` en cabecera y velocidad por segmento; falta el sentido de giro (CW/CCW), G-JOB-19 |
| C-JOB-20 | Dwell tras el arranque del husillo (G4 P) | cncjob/data.md:122 | `crates/cam-post/src/lib.rs:192-213`, `crates/cam-app/src/generate.rs:358-363` | ausente | El dialecto no tiene bloque de dwell y el generador lo rechaza por nombre |
| C-JOB-21 | Parque final y altura de arranque (startz, endz, endxy) | cncjob/data.md:126-127 | `crates/cam-post/posts/grbl.pp:24-26` | ausente | El `FOOTER` es texto del post; no hay parámetro de job para la posición final |
| C-JOB-22 | Job como objeto del proyecto con su G-code y sus movimientos parseados | cncjob/data.md:137-143 | `crates/cam-model/src/lib.rs:582-624` | sustituido | Camcraft persiste la definición (`Toolpath`) y deriva el programa; no guarda texto ni `gcode_parsed` |
| C-JOB-23 | Revisar el programa antes de exportarlo | cncjob/README.md:37 | `src-tauri/src/lib.rs:1286-1298` | parcial | `cam_program` devuelve el texto, pero la SPA sólo consume `cam_program_write` (`src/routes/workbench/+page.svelte:237`) |
| C-JOB-24 | Estimar el tiempo de mecanizado y mostrarlo | cncjob/README.md:179, cncjob/data.md:143 | `crates/cam-ui/src/view3d/playback.rs:457`, `crates/cam-ui/src/view3d/shell.rs:494` | divergente | La proyección existe y el reloj la muestra; la línea de estimación del shell está documentada y no dibujada (`crates/cam-ui/src/chrome/ribbon.rs:295` vs `:428`) |
| C-JOB-25 | Medir la distancia recorrida del trabajo | cncjob/data.md:142 | `crates/cam-ops/src/peck.rs:57` | ausente | `rapid_length`/`bank_travel` existen por taladro y ningún lector los usa fuera de tests |
| C-JOB-26 | Ver el recorrido del job, con viaje y corte distinguidos | cncjob/README.md:174-179 | `crates/cam-ui/src/view3d/scene.rs:284-288` | parcial | Sólo en el shell egui deprecated (`docs/architecture/c4-containers.md:55`) y sólo en 3D |
| C-JOB-27 | Panelizar para mecanizar una rejilla de copias | cam-tools/README.md:23 | `crates/cam-model/src/lib.rs:547-560`, `crates/cam-app/src/generate.rs:427-431` | ausente | El parámetro existe; el generador rechaza la operación |
| C-JOB-28 | Respetar zonas de exclusión en el desplazamiento | `flatcam:defaults.py:445`, `flatcam:camlib.py:4385-4392` | `crates/cam-ops/src/exc_travel.rs:47-58`, `crates/cam-app/src/generate.rs:413-418` | sustituido | FlatCAM rechaza el job si hay puntos dentro de la zona; Camcraft rodea la zona con el travel |
| C-JOB-29 | Mecanizar slots del Excellon (taladrados o en trayectoria) | `flatcam:defaults.py:430` | `crates/cam-ops/src/excellon_drill.rs:20-27` | parcial | El plan los soporta; la ruta del documento rechaza la entidad slot (`crates/cam-app/src/generate.rs:547`) |
| C-JOB-30 | Sellar pasta de soldar | cncjob/README.md:90-138 | `crates/cam-model/src/lib.rs:519-532` (la única pintura es de máscara) y ningún rol de pasta (`crates/cam-model/src/lib.rs:177`) | ausente | `Paint` es de máscara de soldar (`crates/cam-model/src/lib.rs:517`), no de pasta, y sin rol ni operación de pasta la capacidad pertenece a este documento y no a `02` ni a `05` (T11, §7 C-2 de `06`) |
| C-JOB-31 | Abrir un G-code existente como job | cncjob/README.md:36 | `crates/cam-post/src/parser.rs:1-10` | ausente | El único parser del árbol lee el dialecto `.pp` (`crates/cam-post/src/parser.rs:1`) y `05` no tiene fila de lectura de G-code: la capacidad es de este documento (T11, §7 C-2 de `06`) |
| C-JOB-32 | Rellenar la región de una capa con la herramienta (paint) | `flatcam:docs/glossary.md:216-220` | `PaintParams` completo en el modelo (`crates/cam-model/src/lib.rs:519`) y el generador lo rechaza por nombre porque `cam-ops` no tiene estrategia (`crates/cam-app/src/generate.rs:423-426`) | ausente | C-GEO-14 delega aquí; la guarda de autoría da la misma negativa (`crates/cam-app/src/authoring.rs:493`) |

## 5. Divergencias deliberadas

- **Un solo emisor, con el dialecto como dato.** FlatCAM selecciona comportamiento por subcadena del
  nombre del preprocesador (`flatcam:docs/features/cncjob/README.md:140-155`). Camcraft prohíbe esa
  clase de contrato
  implícito: el emisor es único (`crates/cam-post/src/emit.rs:79`), el post es texto con 20 bloques
  (`crates/cam-post/src/lib.rs:144-213`) y lo que el dialecto no puede expresar se rechaza por nombre en
  vez de aproximarse (`EmitError::ArcsUnsupported`, `::HelixUnsupported`,
  `crates/cam-post/src/emit.rs:35-77`). No es un hueco: es la razón por la que un `.pp` no puede mentir
  sobre una hélice.
- **El job no se materializa como objeto.** FlatCAM serializa `gcode`, `gcode_parsed` y las estadísticas
  dentro del `CNCJob` (`flatcam:docs/features/cncjob/data.md:137-143`). Camcraft guarda la intención
  (una operación con
  parámetros y herramienta) y deriva el programa al emitir (`crates/cam-model/src/lib.rs:582-598`), de
  modo que el texto no puede quedar obsoleto respecto de sus parámetros — el fallo que FlatCAM documenta
  en `flatcam:docs/features/cncjob/states.md:64-66`. El coste aceptado está en C-JOB-22.
- **Rechazar en vez de sustituir un dato que nadie midió.** Donde la biblioteca no tiene avance,
  penetración o velocidad de husillo medidos, el generador se niega nombrando el campo
  (`crates/cam-app/src/generate.rs:567-595`), y un `dwell` que el motor de movimiento no expresa también
  se rechaza (`:358-363`). FlatCAM sustituye con valores de preferencias
  (`flatcam:docs/features/cncjob/data.md:120-122`). C-JOB-20 se cuenta como hueco porque la
  capacidad -pausar- no
  existe, no porque el rechazo sea incorrecto.
- **Determinismo por encima de la optimización.** Camcraft exige que la misma entrada dé el mismo
  programa (`crates/cam-post/src/emit.rs:12-16`), y por eso el taladrado usa vecino más cercano con
  desempate explícito (`crates/cam-ops/src/peck.rs:234-237`). Un optimizador metaheurístico como el de
  FlatCAM (`flatcam:camlib.py:5642-5684`) entra en C-JOB-15 sólo si es determinista; el orden
  documental actual
  es una consecuencia de esa regla, no una decisión sobre calidad de recorrido.
- **Zonas de exclusión: rodear en vez de rechazar.** FlatCAM falla el job si un punto cae en una zona de
  exclusión (`flatcam:camlib.py:4385-4392`); Camcraft reescribe los rápidos para rodearla
  (`crates/cam-ops/src/exc_travel.rs:47`) y la simulación marca el cruce como crash
  (`crates/cam-sim/src/sweep.rs:83-102`). C-JOB-28 queda `sustituido`, no `ausente`.
- **Excedentes sin contraparte en FlatCAM.** `pocket` con estrategias anidada y raster
  (`crates/cam-ops/src/rings.rs:90`) no tiene lector en producción ni operación en el modelo; y la
  simulación de remoción por campo de alturas (`crates/cam-sim/src/lib.rs:1-13`) va más allá del dibujo
  de viaje/corte de FlatCAM (`flatcam:docs/features/cncjob/README.md:174`). Ninguno de los dos es
  paridad pendiente.

## 6. Gaps priorizables

Criterio de paridad verificable en todos los casos: misma capa de entrada, misma herramienta y mismos
parámetros ⇒ mismo programa en los conteos del baseline comprometido (`fixtures/baseline/*.json`:
`moves`, `cut_moves`, `travel_moves`, `path_mm`) y misma secuencia de profundidades, medido sobre
`MoveStream` y no sobre el texto.

| ID | Qué falta | Criterio de paridad verificable | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|---|
| G-JOB-01 | Ordenación de paths por proximidad antes de emitir, con desempate determinista | Con dos contornos separados y el optimizador activo, el segundo rápido sale más corto que en orden documental, el recuento de moves no cambia y dos corridas dan el mismo `MoveStream` | `cam-ops` isolation/ncc/cutout | M | Task Size item 3 |
| G-JOB-02 | Profundidad por pasada en aislamiento y NCC | Aislar con `cut_depth` 0,6 mm y `pass_depth` 0,2 mm produce tres bajadas a -0,2/-0,4/-0,6 por contorno, en ese orden, y el triple de moves cortantes que una pasada | `crates/cam-model/src/lib.rs:463-498` | M | Task Size item 3 |
| G-JOB-03 | Agrupar por herramienta y asignar número por trabajo, en vez de por orden documental | Un documento con toolpaths T1, T2 y T1 emite un solo bloque `TOOLCHANGE` (el del paso de T1 a T2) y los dos toolpaths de T1 caen en un único bloque de herramienta | `src-tauri/src/program.rs:148-160` | M | Task Size item 3 |
| G-JOB-04 | Z de seguridad configurable por trabajo y por herramienta | Un `safe_z` de 2 mm en el documento produce `Z2.000` en todos los rápidos y retracts del programa emitido, y el valor por defecto sigue siendo 5,0 mm | `crates/cam-model/src/lib.rs:169` | S | Task Size item 3 |
| G-JOB-05 | Plunge y retract en rápido o en avance, seleccionable | Con plunging en rápido, el bloque del plunge emite `G0` y con avance `G1[F]`; el resto del programa es idéntico | `crates/cam-move/src/lib.rs:57-120` | M | Task Size item 3 |
| G-JOB-06 | Dwell tras el arranque del husillo | Un `dwell` de 1 s emite una pausa `G4 P1` entre el arranque y el primer movimiento, y el recuento de bloques crece en uno | `crates/cam-post/src/lib.rs:192-213` | S | Task Size item 3 |
| G-JOB-07 | Posición de parque final y altura de arranque | Un `end_xy` de (10, 10) y `end_z` de 2 mm producen un último rápido a esa posición antes del `FOOTER` (`crates/cam-post/src/lib.rs:219`) | `crates/cam-move/src/lib.rs:227-234` | S | Task Size item 3 |
| G-JOB-08 | Extracut en el perfil y el cutout | Un `extracut_length` de 0,1 mm alarga el primer tramo cortante en 0,1 mm, el punto de cierre sigue existiendo y el recuento de moves no baja | `crates/cam-ops/src/params.rs:93` | S | Task Size item 3 |
| G-JOB-09 | Mouse bites con diámetro, paso y profundidad parametrizados | Un tab mouse-bite con ⌀0,4 mm y paso 1,0 mm produce exactamente max(2, round(span/1,0)) taladros en el span y cada plunge lleva el diámetro pedido, no el 0,8 mm de hoy | `crates/cam-ops/src/follow.rs:182` | S | Task Size item 3 |
| G-JOB-10 | `connect` y `contour` de NCC: implementarlos o retirarlos del modelo y de la UI | Con `contour` activo el programa contiene, además del relleno, un contorno del límite despejado; con `connect` el número de retracts entre islas baja y ningún move cortante cambia | `crates/cam-model/src/lib.rs:488-491` | S | Task Size item 3 |
| G-JOB-11 | Rest machining en aislamiento y NCC | Un segundo pase de rest sobre la misma capa no repite ningún move que el primero ya cubrió y su `path_mm` es menor que el del primero | `crates/cam-ops/src/ncc.rs:349` | L | Task Size item 3 |
| G-JOB-12 | Derivar la profundidad del aislamiento para una punta en V en el generador | Con ángulo incluido y punta declarados en la biblioteca, el aislamiento de ancho objetivo 0,3 mm baja a la profundidad que da `vbit_isolation_depth_mm` y no al diámetro nominal | `crates/cam-app/src/generate.rs:309` | S | Task Size item 3 |
| G-JOB-13 | Slots mecanizados desde el documento | Un slot del documento produce o un taladro en su punto medio o una trayectoria de su longitud a la profundidad pedida, según el modo, sin rechazo | `crates/cam-app/src/generate.rs:547` | M | Task Size item 3 |
| G-JOB-14 | Panelizar como operación mecanizable | Un `Panelize` de 2x2 con separación 2 mm emite cuatro copias del contorno a las posiciones de la rejilla y el recuento de moves es exactamente el cuádruple | `crates/cam-app/src/generate.rs:427` | L | Task Size item 3 |
| G-JOB-15 | Estadísticas del trabajo: tiempo y distancia, calculadas una vez y publicadas en el host | Un documento con un toolpath publica un tiempo total y una distancia de viaje y de corte; el tiempo coincide con `seconds_for` del mismo `MoveStream` dentro de 1 ms | `src-tauri/src/lib.rs:902-903` | M | none |
| G-JOB-16 | Simular el programa que el emisor escribiría, en el host | La simulación y `cam_program` parten del mismo `MoveStream`: cambiar un avance en el documento cambia el tiempo simulado y el texto emitido en la misma proporción | `crates/cam-ui/src/view3d/program.rs:9-17` | M | Task Size item 5 |
| G-JOB-17 | Revisar el programa en la ventana antes de exportar | El texto de `cam_program` se muestra y coincide carácter a carácter con el archivo que escribe `cam_program_write` para el mismo documento | `src-tauri/src/lib.rs:1301` | S | none |
| G-JOB-18 | Oráculo de paridad de operaciones contra el baseline | Los seis boards del corpus comparan `moves`, `cut_moves`, `travel_moves` y `path_mm` de aislamiento y taladrado contra `fixtures/baseline/*.json`, y una divergencia nombra board, operación y métrica | `fixtures/baseline`, `scripts/baseline/flatcam_measure.py` | M | Task Size item 6 |
| G-JOB-19 | Sentido de giro del husillo declarable por herramienta | Un husillo declarado CCW emite `M4 [S]` en la cabecera y CW emite `M3 [S]`; el resto del programa no cambia | `crates/cam-post/posts/grbl.pp:22` | S | Task Size item 3 |
| G-JOB-20 | Sentido de fresado del relleno de NCC: `NonCopperClearParams.direction` no lo lee nadie | Con `direction: Conventional` cada contorno del relleno de NCC sale con el sentido inverso al de `Climb` y el resto de moves y de bloques del programa no cambia; hoy los dos valores producen el mismo `MoveStream` (`crates/cam-move/src/lib.rs:227`) | `crates/cam-app/src/ncc.rs:150-160` | S | Task Size item 3 |
