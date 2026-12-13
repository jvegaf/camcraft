---
page-id: 41
title: "Matriz de paridad: FlatCAM vs Camcraft"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Matriz de paridad: FlatCAM vs Camcraft

Consolida los cinco registros de capacidades de este set —`01-documento-y-espacio.md`,
`02-importacion-de-fabricacion.md`, `03-geometria-y-autoria.md`, `04-toolpaths-y-cncjob.md` y
`05-exportacion-y-automatizacion.md`— en una sola matriz, recuenta sus estados sin copiar ningún
contador y ordena el resultado en tres cosas que un lector necesita por separado: cuánta paridad hay
(§1–§3), qué filas la sostienen (§4), qué trabajo falta y en qué cadenas se encadena (§5), y qué
afirmaciones de la documentación de Camcraft no sostiene el código (§6–§7). El roadmap es
`07-roadmap-paridad.md` y no se propone aquí: esta matriz sólo nombra las dependencias que ya declararon
los cinco documentos. La superficie de comandos (S5) es `08-superficie-de-comandos.md` y no se cuenta
aquí (§8).

## 1. Veredicto

**Cuánto hay.** 190 filas de capacidad, **53 gaps vivos**, 11 que la decisión de producto S6 retiró y 7
que el Tramo 1 cumplió (§5). 57 filas en `paridad` (30,0 % de las 190; 35,4 % de las 161 que no son
`fuera-de-alcance`), 32 en `parcial`, 37 en `ausente`, 25 en `sustituido`, 10 en `divergente` y 29 en
`fuera-de-alcance`. En bruto: tres décimas de paridad, una quinta parte de ausencia y casi un tercio de
renuncia deliberada —que no es deuda, y que sube el porcentaje de paridad sobre lo evaluable en vez de
bajarlo—.

**El dominio más cerca.** `02-importacion-de-fabricacion.md`: 27 de sus 43 filas evaluables en
`paridad` (62,8 %), el registro más paritario del set, con los agujeros que quedan medidos contra
artefactos del corpus y no contra una impresión. El Tramo 1 le devuelve además el menor número de gaps por
fila, que S6 le había quitado: `02` tiene 3 en 46 filas (0,07) porque siete de sus diez `G-IMP-*` se
cumplieron —seis en las olas O3–O6 y `G-IMP-05` al componer el kernel las dos capas internas— y
`03-geometria-y-autoria.md` sigue al lado con 5 en 41 (0,12), porque diez de sus quince gaps quedaron
retirados —no resueltos— y la autoría geométrica está fuera del objetivo.

**El más lejos.** `04-toolpaths-y-cncjob.md`: 7 de sus 32 filas evaluables en `paridad` (21,9 %, la tasa
más baja del set) y 20 gaps en 32 filas (0,63 por fila, la más alta). Le sigue `01-documento-y-espacio.md`
con 25,8 % de paridad. `05-exportacion-y-automatizacion.md` tiene más filas `ausente` en absoluto (11 de
34 evaluables, 32,4 %) pero una tasa de paridad algo mejor (26,5 %); si se mide por ausencia pura, el
más lejano es `05`.

**Tres cosas que un lector asumiría mal.**

1. **Que `divergente` es un defecto.** No lo es en 6 de sus 10 filas: son deuda de documentación —
   líneas desplazadas, símbolos renombrados, una ayuda que enumera menos de lo que el código hace—, y
   la capacidad existe. Otras dos van al revés: en C-EXP-01 el documento promete una conservación que
   el código no cumple (DIV-DOC-1) y en C-JOB-24 la tarjeta de herramienta promete un tiempo estimado
   que el código nunca dibuja (DIV-JOB-1), así que en ésas el defecto está del lado del código. Las
   otras 2 (C-IMP-20, C-IMP-37) son divergencias **deliberadas** de comportamiento frente a FlatCAM, y
   ninguna arrastra ya gap: el de la tercera, C-IMP-35, era G-IMP-10 y quedó cumplido en el Tramo 1, que
   es lo que la devolvió a `paridad`. Los defectos de verdad —código que incumple una garantía que el
   producto promete— son 6 filas de §6, no las 10 de aquí, y dos de esas seis —C-EXP-01 (DIV-DOC-1) y
   C-JOB-24 (DIV-JOB-1)— están también entre las diez.
2. **Que `fuera-de-alcance` significa «capacidad rechazada».** Lo es en 24 de sus 29 filas —4 por D1 o
   una decisión anterior (C-DOC-07, C-DOC-11, C-DOC-19, C-EXP-20) y 20 por S6 (§2)—. Las otras 5
   **delegan** la fila a otro documento del set, y las cinco tienen ya fila correspondiente en el
   documento dueño (§7, C-2): antes de T11 eran diez delegaciones y seis apuntaban a un documento que no
   tenía la fila.
3. **Que `parcial` significa «media capacidad construida».** Varias filas `parcial` son la capacidad
   entera que existe donde el producto no está: C-DOC-29 y C-DOC-34 (3D y simulación, sólo en la shell
   egui), C-JOB-26 (el recorrido del job, también sólo ahí) y C-EXP-22 (un script desde el escritorio,
   sólo en esa shell), o que la capacidad está entera en el motor y no tiene quien la invoque (C-GEO-07,
   el diagnóstico de validez que sólo publica `cam-cli check`; C-JOB-23, revisar el programa). La
   distancia no es toda trabajo de motor: buena parte es la superficie que la invoca.

Y una que se lee al revés pero no compensa: Camcraft tiene cosas que FlatCAM no tiene —historial de
deshacer por instantáneas con tope 128, arcos de primera clase, emisión determinista, campo de alturas
para simular remoción— y **ninguna mueve una fila a `paridad`**, porque el conteo mide una sola
dirección. Dos de esas ventajas, además, no están en la ventana del producto (§5, G-DOC-11).

## 2. Método y tokens

**De dónde sale cada celda.** De los cinco registros de §4 de cada documento, tal cual. Esta página no
clasifica ninguna capacidad: agrega las clasificaciones de T1–T5 y las cuenta. Un cambio de estado en un
documento de dominio obliga a recontar aquí, y por eso los contadores se recalculan y nunca se copian.

**Cómo se citan las fuentes.** Las citas a FlatCAM van como `flatcam:<ruta>:<línea>`, con la ruta
relativa a la raíz de su repositorio, `/home/th3g3ntl3man/Code/flatcam`, y la línea, el rango `N-M` o la
lista `N,M` detrás, en la misma forma que las escribe el documento dueño de la fila; se comprueban a mano
abriendo esa ruta en ese checkout, y `scripts/check-citations.sh` no las juzga porque una ruta con
esquema no es una ruta de este árbol. Las citas a Camcraft son `path:line` de este repositorio y sí las
verifica.

**Los seis tokens, y a qué se comprometen.** Están definidos una sola vez en el set, en
`01-documento-y-espacio.md` §1 (`docs/planning/flatcam-parity/01-documento-y-espacio.md:49`); los
usan `02`–`05` sin redefinirlos.

| Token | A qué se compromete | Qué no dice |
|---|---|---|
| `paridad` | Existe código de Camcraft que hace lo mismo que el documento de FlatCAM declara | No dice que el camino, el formato o el contrato sean los mismos: C-IMP-16 conserva el arco donde FlatCAM lo aplana, y C-JOB-01 comparte la ley de offset con otro parámetro de entrada |
| `parcial` | Existe un ángulo o una parte de la capacidad, no la capacidad entera | Tampoco dice lo contrario: por convención de `01`, una capacidad completa que sólo vive en la shell egui también se marca `parcial`, porque el producto es el host Tauri |
| `ausente` | No hay código que la haga | No dice que sea difícil, ni que FlatCAM la haga bien |
| `divergente` | Los documentos de Camcraft dicen una cosa y el código otra | Que el código esté mal: en 6 de las 10 filas el que está desfasado es el documento; en C-EXP-01 y C-JOB-24 el que incumple la promesa es el código (§6, DIV-DOC-1 y DIV-JOB-1). `02` usa además el token para la divergencia deliberada de comportamiento (§5.2, §5.3); los dos sentidos y el reparto por fila están en §7 y en el párrafo siguiente |
| `sustituido` | Camcraft la cubre con otro mecanismo, por decisión D1 o D3 del set | Que sea equivalente byte a byte: C-DOC-18 y C-EXP-31 cubren el caso con otro contenedor y otro contrato |
| `fuera-de-alcance` | La capacidad se rechazó a propósito: por D1, por una decisión de `GAPS_CAMCRAFT.md` o por la decisión de producto S6 | Que no exista en el mundo: 5 de las 29 filas están delegadas a otro documento del set, no rechazadas, y las cinco tienen fila en su dueño (§7). Tampoco dice «no pudimos»: 20 de las 24 rechazadas se renunciaron con la razón escrita en su fila y `retirado (S6)` en el gap (§2) |

**`divergente` nombra dos cosas, y el contador no las separa.** (i) *docs↔código*: la documentación
de Camcraft afirma una cosa y el código hace otra —C-IMP-24, C-GEO-31, C-GEO-32, C-GEO-41, C-JOB-24,
C-EXP-01, C-EXP-05 y C-EXP-07—, y de ellas sólo dos tienen el defecto del lado del código —C-EXP-01
(DIV-DOC-1) y C-JOB-24 (DIV-JOB-1)—: las otras seis son deuda de documentación. (ii) *divergencia
deliberada frente a FlatCAM*: el comportamiento de Camcraft difiere a propósito y el §5 del documento
dueño lo razona —C-IMP-20 (§5.2 de `02`) y C-IMP-37 (§5.3 de `02`)—. El «divergente 10» de §3 suma los
dos sentidos: seis filas de deuda documental, dos garantías incumplidas y dos decisiones. El sentido (i) no
dice que el código esté mal; el (ii) no es deuda.

**S6 no es evidencia nueva sobre el código: es un objetivo nuevo.** Diecinueve filas de
`03-geometria-y-autoria.md` —dibujar, editar, transformar, unir, restar, fundir, explotar, simplificar,
buffer, texto, y crear un objeto de geometría vacío— pasaron de `paridad`, `parcial` y `ausente` a
`fuera-de-alcance`, y sus diez gaps quedaron `retirado (S6)` (§5). **No es un hallazgo y no debe leerse
como tal:** la columna `Camcraft` de esas filas sigue diciendo exactamente lo mismo que decía —`cam-geom`
sabe hacerlo y `cam-ui` lo ofrece (§4.3)—, ninguna cita se movió y ningún contador subió por código
nuevo. Lo que cambió es la decisión de producto S6 (L4 de `odd/tasks/138-flatcam-parity.md`): el banco de
trabajo es un **visor**, la geometría viene del CAD y la ribbon no lleva autoría. Por eso un lector
futuro no debe leer `fuera-de-alcance` en `03` como «no se pudo» ni como «falta quien lo exponga»: es
trabajo que se decidió no hacer, con la razón escrita. La convención de `01` que marca `parcial` una
capacidad que sólo vive en el shell egui heredado sigue valiendo para todo lo demás, y es la razón por la
que ocho de estas filas eran `paridad` antes de S6: el kernel sabe dibujar, mover, copiar, unir y
recortar, y `cam-ui` lo ofrece; el producto ya no lo quiere. Las otras once eran cinco `parcial`
(transformar, buffer, unir, restar, simplificar) y seis `ausente` (objeto vacío, texto, eraser,
explotar, fusión de objetos, intersección). Si S6 se revierte, el criterio verificable de cada gap retirado sigue en su fila, listo para
volver a contar.

**La vigésima fila renunciada vive en `05` (T13b).** C-EXP-25 —editar geometría desde un guion
(`mirror`, `scale`, `skew`, `align`, `offset`, `join`)— pasó a `fuera-de-alcance` y su gap `G-EXP-09` a
`retirado (S6)`. La razón es la misma cadena: el gap declaraba `Depende de: T3 (geometría)` y su
fundamento era la superficie de geometría que `G-GEO-02` ya no construye, así que un guion que editara
geometría habría sido una segunda puerta a lo renunciado. Su criterio también se conserva.

**Cómo se recontaron.** Una fila es una línea de tabla que empieza `| C-`; su estado es la quinta celda.
El recálculo completo, sobre los cinco archivos:

```sh
cd docs/planning/flatcam-parity
for f in 0[1-5]*.md; do
  awk -F'|' '/^\| C-/ { s = $6; gsub(/^[ \t]+|[ \t]+$/, "", s); print s }' "$f" | sort | uniq -c
  awk '/^\| G-/ && $0 !~ /retirado \(S6\)|cumplido \(Tramo 1/' "$f" | wc -l
done
```

El segundo comando cuenta los gaps **vivos**: los `retirado (S6)` y los `cumplido (Tramo 1…)` conservan su
línea en la tabla del documento dueño, para que la decisión y la medición se vean, y no se cuentan. El
enunciado de la ficha daba los cinco conteos de filas —34, 46, 41, 31, 37— como contraste; tras T11 son 34, 46, 41, 32 y 37, porque la
capacidad de `paint` ganó su fila en el documento dueño (C-JOB-32, §7 C-2), y el recálculo da exactamente
esos cinco. Ningún contador de esta página se copió de otro documento.

**Una advertencia sobre el riesgo.** La columna `Riesgo` de los gaps no es comparable entre dominios:
`01` escribe el número del ítem (`1`, `3`), `02` escribe `3` y `6`, `04` escribe `Task Size item 3` y
`05` escribe el número con su frase (`1 (escribe datos del usuario)`). Esta matriz copia el token tal
como está, sin traducirlo (§8).

## 3. Contadores

Recalculados con el comando de §2 sobre los cinco registros. `filas` cuenta líneas `| C-`; `gaps` cuenta
las líneas `| G-` que no están `retirado (S6)` ni `cumplido (Tramo 1…)`.

| Dominio | Documento | filas | paridad | parcial | ausente | divergente | sustituido | fuera-de-alcance | gaps |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Documento, shell y simulación | `01-documento-y-espacio.md` | 34 | 8 | 11 | 8 | 0 | 4 | 3 | 13 |
| Importación de fabricación | `02-importacion-de-fabricacion.md` | 46 | 27 | 2 | 5 | 3 | 6 | 3 | 3 |
| Geometría y autoría | `03-geometria-y-autoria.md` | 41 | 6 | 4 | 1 | 3 | 7 | 20 | 5 |
| Toolpaths y CNCJob | `04-toolpaths-y-cncjob.md` | 32 | 7 | 10 | 12 | 1 | 2 | 0 | 20 |
| Exportación y automatización | `05-exportacion-y-automatizacion.md` | 37 | 9 | 5 | 11 | 3 | 6 | 3 | 12 |
| **Total** | **los cinco** | **190** | **57** | **32** | **37** | **10** | **25** | **29** | **53** |

Las columnas de estado suman las filas de cada dominio y el total: 57 + 32 + 37 + 10 + 25 + 29 = 190.
Los gaps vivos son **53**; los once `retirado (S6)` —los diez de `03` y `G-EXP-09` de `05`— y los siete
`cumplido (Tramo 1)` de `02` siguen en la tabla de §5 con su id, su criterio y la medición que los cerró, y
no se cuentan.

Dos lecturas que la tabla no da y conviene tener a mano: la paridad sobre filas evaluables (las que no
son `fuera-de-alcance`) es 57/161 = 35,4 %, y los gaps por fila van de 0,07 en `02` (tres en 46 filas) a
0,63 en `04`, con `03` en 0,12 (cinco en 41, tras retirar diez). `03` no está más cerca que antes: tiene
menos trabajo pendiente porque renunció a la mitad de su alcance.

## 4. Matriz consolidada

Las 190 filas de los cinco registros, sin fusionar ni recortar: cada fila conserva su id, su capacidad,
sus dos citas de evidencia y su estado, y cada grupo nombra el documento del que sale. Las citas a
FlatCAM van en la forma única del set, `flatcam:<ruta>:<línea>` (§2), con la ruta relativa a
`/home/th3g3ntl3man/Code/flatcam` y la línea, el rango o la lista detrás, igual que en su documento
dueño. Los crates de Camcraft se citan abreviados (`cam-store/src/document.rs`) en `02`–`04` y completos
(`src-tauri/crates/…`) en `01` y `05`; la resolución de esa abreviatura está medida en §8.

El estado de cada fila es siempre el de su documento dueño: tras S6 las 41 filas de `03` se copiaron de
nuevo celda a celda después de reclasificarlas, y por eso 19 de ellas cambian de token (§2).

### 4.1 Documento, shell y simulación — 34 filas de `01-documento-y-espacio.md`

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-DOC-01 | Arrancar como aplicación de escritorio de un solo proceso y una sola ventana, sin servidor ni multiusuario | `flatcam:docs/architecture/c4-context.md:20` | `src-tauri/src/main.rs:5`, `src-tauri/src/lib.rs:2280`, `src-tauri/tauri.conf.json:13` | paridad | El host Tauri es el producto; el segundo shell está en C-DOC-29 |
| C-DOC-02 | Restaurar geometría y estado de la ventana entre ejecuciones | `flatcam:docs/operations/config.md:124` | `src-tauri/Cargo.toml:20-36` (sin plugin de estado de ventana), `src-tauri/src/lib.rs:2280` | ausente | La ventana abre con el tamaño del manifiesto en cada arranque |
| C-DOC-03 | Preferencias persistentes en archivo versionado, con migración entre versiones | `flatcam:docs/features/app-shell/data.md:88` | `src-tauri/src/lib.rs:101` (dos campos), `src-tauri/src/lib.rs:134` (escritura) | parcial | Hay archivo y escritura atómica; no hay etiqueta de versión ni migración |
| C-DOC-04 | Apariencia claro/oscuro/auto y lienzo oscuro, aplicados al reiniciar | `flatcam:docs/operations/config.md:119` | `src/lib/ds/theme.ts:13`, `src/lib/components/organisms/BoardCanvas.svelte:205` | parcial | Preferencia `dark`/`light`/`system` aplicada en caliente; el lienzo es siempre oscuro y no se elige |
| C-DOC-05 | Idioma de la interfaz con catálogo de traducciones y selector | `flatcam:docs/features/app-shell/README.md:75` | `src/lib/components/organisms/BoardEmptyState.svelte:104` (literales en inglés) | ausente | Sin gettext, sin archivos de locale, sin selector |
| C-DOC-06 | Ejecutar sin ventana desde la línea de comandos | `flatcam:docs/operations/config.md:147` | `src-tauri/crates/cam-cli/src/lib.rs:1` | sustituido | `cam-cli` cubre el caso; el detalle y sus códigos de salida están en `05` |
| C-DOC-07 | Bandeja del sistema y ejecución en segundo plano | `flatcam:docs/architecture/c4-context.md:70` | `src-tauri/src/lib.rs:2306` (sólo log, opener, dialog) | fuera-de-alcance | Presentación Qt rechazada por D1: no hay trabajo en segundo plano que atender |
| C-DOC-08 | Árbol de proyecto con docks, pestañas y cambio de layout | `flatcam:docs/architecture/c4-containers.md:99` | `src/lib/components/workbench/workbench.svelte.ts:33`, `:351` | parcial | Hay browser con secciones plegables y pestañas fijas; no hay docks ni layouts |
| C-DOC-09 | Vista de actividad con una entrada por operación larga | `flatcam:docs/architecture/c4-containers.md:112` | `src/lib/components/workbench/workbench.svelte.ts:147` (estados de carga de panel) | ausente | Sin registro de operaciones ni progreso |
| C-DOC-10 | Lista de proyectos recientes con tope | `flatcam:docs/operations/config.md:57` | `src-tauri/src/lib.rs:39`, `src-tauri/src/lib.rs:81`, `src/lib/components/organisms/BoardEmptyState.svelte:117` | paridad | Tope 10, recorte en lectura y escritura, `.tmp` + `rename`; `lastOpened` se escribe vacío |
| C-DOC-11 | Lista de archivos recientes sueltos (`recent.json`) | `flatcam:docs/operations/config.md:162` | `src/routes/workbench/+page.svelte:72` (sólo `.cmc`) | fuera-de-alcance | Camcraft abre proyectos, no archivos; su entrada es la carpeta de fabricación (`02`) |
| C-DOC-12 | Diagnóstico de fallos: log persistente y diálogo de error crítico | `flatcam:docs/features/app-shell/flows.md:56` | `src-tauri/src/lib.rs:2307` (nivel `Info`, sin destinos ni diálogo) | parcial | Hay log del plugin; no hay presentación del fallo ni ruta de reporte |
| C-DOC-13 | Consola de comandos embebida en la ventana | `flatcam:docs/architecture/c4-containers.md:108` | `src-tauri/crates/cam-cli/src/lib.rs:1` | sustituido | D1: la consola Tcl no se replica; el equivalente es `cam-cli script`, comparado en `05` |
| C-DOC-14 | Crear un proyecto nuevo vacío y empezar a añadir objetos | `flatcam:docs/features/project-io/README.md:79` | `src-tauri/src/lib.rs:944` (existe y está registrado), `src/routes/workbench/+page.svelte:177` (nadie lo invoca) | parcial | El comando existe y no tiene consumidor: `New` importa una carpeta |
| C-DOC-15 | Abrir un proyecto guardado y recuperar sus objetos con su estado | `flatcam:docs/features/project-io/flows.md:96` | `src-tauri/src/lib.rs:957`, `src-tauri/crates/cam-store/src/document.rs:171` | paridad | Capas, entidades, toolpaths, board y `postp` vuelven; ver §3.7.1 para los extras |
| C-DOC-16 | Recuperar los parámetros guardados con el proyecto | `flatcam:docs/operations/config.md:101` | `src-tauri/crates/cam-model/src/lib.rs:652` | parcial | El documento guarda stock y `postp`; no hay diccionario de opciones del proyecto que importar |
| C-DOC-17 | Guardar y guardar como, con verificación de la escritura | `flatcam:docs/features/project-io/flows.md:51` | `src-tauri/src/lib.rs:1061`, `src-tauri/crates/cam-store/src/document.rs:90` | paridad | Valida antes de escribir y escribe con temporal + `rename` |
| C-DOC-18 | Guardar comprimido con nivel de compresión configurable | `flatcam:docs/operations/config.md:50` | `src-tauri/crates/cam-store/src/document.rs:106` | sustituido | Contenedor propio (D3): ZIP `Deflated` siempre, sin nivel elegible |
| C-DOC-19 | Leer el proyecto `.FlatPrj` de FlatCAM (JSON plano o LZMA) | `flatcam:docs/features/project-io/data.md:86` | `src-tauri/crates/cam-model/src/lib.rs:27` (esquema propio), `src-tauri/crates/cam-store/tests/document.rs:280` | fuera-de-alcance | Diferido por D6 de `GAPS_CAMCRAFT.md`; el flujo de migración es importar la carpeta |
| C-DOC-20 | Autoguardado temporizado, bloqueado mientras se abre o se guarda | `flatcam:docs/features/project-io/states.md:42` | `src-tauri/src/lib.rs:101` (sin opción), `src-tauri/src/lib.rs:1061` (sólo a petición) | ausente | Sin temporizador, sin banderas de bloqueo |
| C-DOC-21 | Bandera de cambios sin guardar, publicada a la interfaz | `flatcam:docs/features/project-io/states.md:40` | `src-tauri/crates/cam-app/src/lib.rs:184`, `src-tauri/src/lib.rs:169`, `src/lib/components/workbench/workbench.svelte.ts:265` | paridad | Publicada y visible; ningún camino la consulta antes de sustituir el documento |
| C-DOC-22 | Detectar un proyecto de otra versión y migrarlo o confirmarlo | `flatcam:docs/features/project-io/data.md:82` | `src-tauri/crates/cam-model/src/lib.rs:1393`, `src-tauri/crates/cam-store/tests/document.rs:280` | sustituido | Política de D3: un esquema distinto se rechaza nombrando ambos; no hay migrador ni confirmación |
| C-DOC-23 | Cierre ordenado que persiste preferencias y estado de la ventana | `flatcam:docs/features/app-shell/states.md:50` | `src-tauri/src/lib.rs:2280` (sin gancho de salida) | ausente | Cerrar la ventana descarta el documento modificado sin escribir nada |
| C-DOC-24 | Colección de objetos tipados en árbol, con nombre editable | `flatcam:docs/architecture/c4-containers.md:102` | `src-tauri/src/lib.rs:212`, `src-tauri/crates/cam-model/src/lib.rs:369`, `src-tauri/src/lib.rs:2325` (sin comando de renombrado) | parcial | Se listan y agrupan por rol; el nombre no se puede cambiar desde la ventana |
| C-DOC-25 | Visibilidad por objeto, persistida con el proyecto | `flatcam:docs/glossary.md:209` | `src-tauri/crates/cam-model/src/lib.rs:332-346`, `src-tauri/src/lib.rs:1317` | paridad | `Layer.visible` es estado del documento y su cambio es un paso de historial |
| C-DOC-26 | Hover y selección de objetos sobre el lienzo | `flatcam:docs/architecture/c4-containers.md:126` | `src/lib/components/organisms/BoardCanvas.svelte:391` (sólo paneo y zoom) | ausente | La selección existe en los paneles; el lienzo no tiene picking (sí lo tiene `cam-view`, en el shell egui) |
| C-DOC-27 | Editor propio por tipo de objeto (propiedades, herramientas, geometría) | `flatcam:docs/architecture/c4-containers.md:105` | `src/lib/components/organisms/OperationInspector.svelte:1` | parcial | Hay inspector de toolpaths; una capa no tiene formulario de propiedades |
| C-DOC-28 | Lienzo 2D con paneo, zoom y encaje al tablero | `flatcam:docs/architecture/c4-containers.md:100` | `src/lib/components/organisms/boardView.ts:80`, `:135`, `:153` | paridad | Un `Path2D` por capa; encaje con 24 px y escala 0,05–500 px/mm |
| C-DOC-29 | Elegir motor de lienzo 2D/3D por preferencia, con repliegue al 2D | `flatcam:docs/operations/config.md:45` | `src-tauri/Cargo.toml:29`, `src-tauri/crates/cam-ui/src/view3d/mod.rs:199` | parcial | El 3D sólo existe en el shell egui; el host del producto no enlaza `cam-view` ni `cam-sim` |
| C-DOC-30 | Rejilla, ejes, página de trabajo y snapping configurables | `flatcam:docs/features/app-shell/data.md:71`, `flatcam:docs/glossary.md:327` | `src/lib/components/organisms/boardView.ts:63`, `src/lib/components/organisms/BoardCanvas.svelte:173`, `src-tauri/src/lib.rs:101` | parcial | Rejilla de 1 mm y ejes dibujados; sin snapping, sin página y sin claves de ajuste |
| C-DOC-31 | Unidades de trabajo mm/pulgada y precisión decimal | `flatcam:docs/operations/config.md:43` | `src-tauri/src/board_geometry.rs:107`, `src/lib/components/organisms/StatusBar.svelte:51` | ausente | Milímetros fijos en payload, HUD y barra de estado |
| C-DOC-32 | Lectura de coordenadas del cursor y de la escala del lienzo | `flatcam:docs/operations/config.md:123` | `src/lib/components/organisms/ViewportHud.svelte:50`, `src/lib/components/organisms/StatusBar.svelte:47-49` | paridad | Cursor y zoom en el HUD; X/Y/Z en la barra, con raya cuando no hay dato |
| C-DOC-33 | Redibujar y teselar sin bloquear la interfaz | `flatcam:docs/architecture/nfr.md:39` | `src-tauri/src/lib.rs:298`, `src/lib/components/organisms/BoardCanvas.svelte:199` | ausente | La geometría se recalcula en cada lectura bajo el cerrojo y se pinta en la página |
| C-DOC-34 | Ver el trabajo mecanizado en 3D sobre el tablero | `flatcam:docs/architecture/c4-containers.md:100` | `src-tauri/src/lib.rs:901`, `src-tauri/crates/cam-ui/src/view3d/mod.rs:199` | parcial | Existe en el shell egui con campo de alturas y reproducción; el host responde `NotAvailableInBuild` |

### 4.2 Importación de fabricación — 46 filas de `02-importacion-de-fabricacion.md`

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-IMP-01 | Abrir un Gerber suelto como objeto, por extensión del filtro (`.gbr .gtl .gbl .pho .art …`) | `flatcam:docs/features/gerber/README.md:34,105` | `import_artifact` (`cam-import/src/folder.rs:155`) lee el archivo suelto con el mismo `detect_role` y el mismo `parse_layer` que la carpeta, y `open_board_sources` despacha por lo que la ruta nombra (`src-tauri/src/lib.rs:1005-1025`) | sustituido | G-IMP-02 (T1); §5.1: la unidad es la capa de un documento, no un objeto suelto |
| C-IMP-02 | Abrir un Excellon suelto (`.drl .txt .xln .drd .tap .exc .ncd`) | `flatcam:docs/features/excellon/README.md:34,100` | El lector existe (`cam-excellon/src/lib.rs:194`) y un `.drl` suelto entra por `import_artifact` (`cam-import/src/folder.rs:155`), que publica la tabla de herramientas y los recuentos en `DrillTally` (`cam-import/src/folder.rs:108-116`) | sustituido | G-IMP-02 (T1); §5.1 |
| C-IMP-03 | Nombrar la capa desde el archivo y desambiguar colisiones | `flatcam:docs/features/gerber/data.md:76` | `file_stem_name` y `unique_layer_name` (`cam-import/src/naming.rs:8-24`) | paridad | |
| C-IMP-04 | `%FS` con supresión de ceros L, T y D | `flatcam:docs/features/gerber/data.md:82` | `parse_fs` lee la letra (`cam-gerber/src/lib.rs:2965`) y `parse_coordinate_number` aplica las tres: `L` y `D` dejan los dígitos escritos en su sitio y `T` rellena por la derecha antes de poner el punto (`cam-gerber/src/lib.rs:3251`) | paridad | G-IMP-08 (T1) |
| C-IMP-05 | Variantes de formato `%FS`: OrCAD y Allegro `%FS…MO` | `flatcam:docs/features/gerber/states.md:81` | `process_extended_statement` parte un bloque `%…%` en sus comandos —Allegro escribe formato y unidades en uno (`cam-gerber/src/lib.rs:2871`)— y `logical_lines` entrega el bloque que va detrás de G-codes —OrCAD `G75*%FSLAX24Y24*%`— (`cam-gerber/src/lib.rs:2748`) | paridad | G-IMP-08 (T1) |
| C-IMP-06 | Unidades `%MOMM`/`%MOIN` y códigos obsoletos `G70`/`G71` | `flatcam:docs/features/gerber/data.md:81` | `%MO` (`cam-gerber/src/lib.rs:2880`) y `G70`/`G71`, que declaran lo mismo (`cam-gerber/src/lib.rs:2550-2557`) | paridad | G-IMP-08 (T1) |
| C-IMP-07 | Aperturas `C`, `R` y `O` con sus medidas, en flash y en trazo | `flatcam:docs/features/gerber/data.md:88` | `parse_add` (`cam-gerber/src/lib.rs:3043`), plantillas estándar `C`/`O`/`R`/`P` (`cam-gerber/src/lib.rs:3086`) y ambas formas (`cam-gerber/src/lib.rs:661,1835`) | paridad | |
| C-IMP-08 | Apertura de polígono regular `P` | `flatcam:docs/features/gerber/data.md:88` | `P` es plantilla estándar (`cam-gerber/src/lib.rs:3086`) y el flash construye el polígono inscrito en el diámetro declarado, con su rotación (`cam-gerber/src/lib.rs:757-804`) | parcial | G-IMP-01 (T1); un trazo con `P` se rechaza por nombre, no se aproxima |
| C-IMP-09 | Macro `%AM`: cuerpo acumulado y evaluado cuando una apertura la usa | `flatcam:docs/features/gerber/data.md:95` | `parse_am` (`cam-gerber/src/lib.rs:3116,2844`) y `macro_region` (`cam-gerber/src/lib.rs:1647`) | paridad | |
| C-IMP-10 | Primitivas de macro 1 (círculo), 20 (línea), 21 (rectángulo) y 4 (contorno) | `flatcam:docs/features/gerber/README.md:93` | Implementadas en `cam-gerber/src/lib.rs:1737,1758,1767,1774` | paridad | |
| C-IMP-11 | Resto de primitivas de macro (2, 5, 6, 7) | `flatcam:docs/features/gerber/README.md:93` | Rechazadas por nombre (`cam-gerber/src/lib.rs:1820-1825`) | parcial | la fuente no enumera el conjunto de FlatCAM |
| C-IMP-12 | Macro rotada (rotación ≠ 0 en una primitiva) | `flatcam:docs/features/gerber/README.md:93` | Se aplica como un giro sobre el origen del macro, con los arcos conservados (`cam-gerber/src/lib.rs:1704-1735`, usado en `:1738,1759,1768,1791`), y el cuerpo `%AM` se lee por sentencias acabadas en `*` y no por líneas físicas, que es lo que truncaba `FreePoly0` (`cam-gerber/src/lib.rs:3116-3150`) | paridad | G-IMP-03 (T2): el lector ya no salta el flash; el tablero sigue rechazándose al componer, que es G-IMP-04 (T4) |
| C-IMP-13 | Polaridad `%LPD`/`%LPC`: materia y vaciado en orden de archivo | `flatcam:docs/glossary.md:221`, `flatcam:docs/features/gerber/data.md:83` | `Command::Polarity` (`cam-gerber/src/lib.rs:190,2916`) aplicada en la composición (`cam-gerber/src/lib.rs:402`) | paridad | |
| C-IMP-14 | Regiones rellenas `G36`/`G37`, con varias partes | `flatcam:docs/glossary.md:251`, `flatcam:docs/features/gerber/states.md:86` | `RegionBegin`/`RegionEnd` (`cam-gerber/src/lib.rs:2559-2566`) y cierre por contornos (`cam-gerber/src/lib.rs:432`) | paridad | |
| C-IMP-15 | Trazo `D01`, movimiento `D02` y flash `D03` con apertura seleccionada | `flatcam:docs/features/gerber/states.md:83`, `flatcam:docs/glossary.md:130` | `Line`/`Move`/`Flash` (`cam-gerber/src/lib.rs:162-186,661`) | paridad | |
| C-IMP-16 | Arcos `G02`/`G03` multi-cuadrante (`G75`) | `flatcam:docs/features/gerber/README.md:114` | Arco nativo, centro derivado de `I`/`J` (`cam-gerber/src/lib.rs:1438`); `G74` rechazado (`cam-gerber/src/lib.rs:2541`) | paridad | FlatCAM lo aplana; aquí se conserva |
| C-IMP-17 | Relleno por unión con buffer y simplificación configurables | `flatcam:docs/features/gerber/README.md:115-118` | Composición propia por lotes, sin opciones de usuario (`cam-gerber/src/lib.rs:358`, `cam-geom/src/boolean.rs:1256`) | sustituido | §5.4 |
| C-IMP-18 | Exponer la tabla de aperturas y no arrastrar las que no producen geometría | `flatcam:docs/features/gerber/README.md:36`, `flatcam:docs/features/gerber/README.md:119` | `Layer::apertures` guarda `code`, `template` y `parameters` (`cam-model/src/lib.rs:314,357`), y `produced_apertures` expone sólo las que un flash/trazo/arco fuera de región construyó y el lector no saltó (`cam-import/src/folder.rs:832`) | paridad | G-IMP-06 |
| C-IMP-19 | Geometría `solid`/`clear`/`follow` por apertura, con línea central de cada camino | `flatcam:docs/features/gerber/data.md:86,95` | El modelo tiene contorno, agujero y ranura (`cam-model/src/lib.rs:393-415`); no hay línea central | ausente | su consumidor es la operación Follow (04) |
| C-IMP-20 | Apertura `Dnn` indefinida: objeto creado con aviso «DAMAGED» | `flatcam:docs/features/gerber/flows.md:69`, `flatcam:docs/features/gerber/states.md:44` | `UnknownAperture` rechaza el archivo (`cam-gerber/src/lib.rs:2665`); la carpeta lo salta con aviso (`cam-import/src/folder.rs:292`) | divergente | §5.2 |
| C-IMP-21 | Rechazar un archivo que no es Gerber, diciendo en qué línea | `flatcam:docs/features/gerber/flows.md:56` | `GerberError` con línea (`cam-gerber/src/lib.rs:17`) y aviso por archivo (`cam-import/src/folder.rs:292-299`) | paridad | |
| C-IMP-22 | No producir objeto si no hay geometría | `flatcam:docs/features/gerber/flows.md:68` | `Ok(None)` produce aviso y queda fuera del documento (`cam-import/src/folder.rs:283-291`); sin nada → `NothingImported` (`cam-import/src/folder.rs:304`) | paridad | |
| C-IMP-23 | Unidades y ceros por defecto cuando el archivo no los declara | `flatcam:docs/features/gerber/README.md:112-113` | Exige la unidad —`%MO` o `G70`/`G71`— antes de la primera coordenada (`cam-gerber/src/lib.rs:2591-2595`), y `%FS` sólo cuando la coordenada no trae punto decimal: con punto, el número declara su propia escala (`cam-gerber/src/lib.rs:2602-2607`) | ausente | G-IMP-08 (T1) para el lado del `%FS`; la unidad no declarada sigue rechazándose, §5.3 |
| C-IMP-24 | `%TF.FileFunction` de taladro: convertir el Gerber en objeto Excellon | `flatcam:docs/features/gerber/flows.md:70` | Se detecta el rol de taladro (`cam-import/src/folder.rs:597`) y el archivo se entrega al lector Excellon, que no lo lee (`cam-import/src/folder.rs:700-706`) | divergente | G-IMP-07, §3 divergencia 3 |
| C-IMP-25 | Importar SVG y DXF como geometría de una capa | `flatcam:docs/features/gerber/README.md:106-107` | Lectores propios, sin pasar por el lector Gerber (`cam-import/src/lib.rs:152-183`) | sustituido | con rol y lado explícitos o heurística heredada |
| C-IMP-26 | Abrir varios archivos en una operación, con un solo redibujo | `flatcam:docs/architecture/nfr.md:38`, `flatcam:docs/features/gerber/README.md:90` | Un directorio entero por llamada (`cam-import/src/folder.rs:220`) | paridad | granularidad distinta: §5.1 |
| C-IMP-27 | Editor de aperturas, trazos, pads y regiones del objeto Gerber | `flatcam:docs/features/gerber/README.md:98` | El modelo no tiene objeto Gerber: las entidades son contorno, taladro y ranura (`cam-model/src/lib.rs:399-415`); la tabla de aperturas sí llega a la capa (C-IMP-18), pero no hay editor de aperturas, trazos ni pads | ausente | Ningún documento del set tiene editor de objetos importados; T11 lo reclasificó aquí (§7 C-2 de `06`) |
| C-IMP-28 | Exportar el objeto de vuelta a Gerber | `flatcam:docs/features/gerber/flows.md:80` | — | fuera-de-alcance | ficha 05 |
| C-IMP-29 | Tabla de herramientas `TnC<dia>` en cabecera `M48` | `flatcam:docs/features/excellon/data.md:90-91` | `tool_definition` (`cam-excellon/src/lib.rs:489`) | paridad | 6 de 6 taladros idénticos |
| C-IMP-30 | Agujeros `X..Y..` asignados a su herramienta | `flatcam:docs/features/excellon/data.md:92` | `Feature::Hole` (`cam-excellon/src/lib.rs:93-99`) | paridad | 6 de 6, mismas features |
| C-IMP-31 | Ranura `G85` | `flatcam:docs/features/excellon/data.md:93` | Rama `G85` (`cam-excellon/src/lib.rs:338`) | paridad | |
| C-IMP-32 | Ranura ruteada `G00`/`G01` desde el punto de bajada | `flatcam:docs/features/excellon/states.md:86-88` | `rapid_from` y `Command::Feed` (`cam-excellon/src/lib.rs:373-470`) | paridad | |
| C-IMP-33 | Repetición `R<n>` | `flatcam:docs/features/excellon/states.md:86` | El `X`/`Y` de una línea con `R<n>` es un paso desde la posición actual y produce `n` agujeros (`cam-excellon/src/lib.rs:396-420`; el sufijo lo parte `repeat_of`, `:522`) | paridad | G-IMP-09 (T2) |
| C-IMP-34 | Unidades `INCH`/`METRIC` en cabecera y `M71`/`M72` en cuerpo | `flatcam:docs/features/excellon/data.md:80` | `units_declaration` lee la unidad y sus modificadores en cabecera **y** en cuerpo (`cam-excellon/src/lib.rs:500`), y `M71`/`M72` (`:283-289`) | paridad | G-IMP-09 (T2) para el archivo sin cabecera |
| C-IMP-35 | Supresión de ceros `LZ`/`TZ` y dígitos de formato por preferencia | `flatcam:docs/features/excellon/README.md:109-111`, `flatcam:docs/features/excellon/data.md:83-84` | Con formato declarado —`;FILE_FORMAT=` o patrón de ceros— se aplica ése (`cam-excellon/src/lib.rs:531,544`); con sólo la supresión, el reparto sale del ancho estándar de la unidad, 2:4 en pulgadas y 3:3 en métrico, los mismos defaults de FlatCAM (`Zeros::decimals`, `cam-excellon/src/lib.rs:43-83`, aplicado en `:637-654`); sin ni una cosa ni la otra se rechaza (`:643-653`) | paridad | G-IMP-10 (T2), §5.3 |
| C-IMP-36 | Cabecera sin `M48` (*headerless*) con herramientas en el cuerpo | `flatcam:docs/features/excellon/states.md:69,85` | `in_header` sólo se abre con `M48` y se cierra con `%` (`cam-excellon/src/lib.rs:224-232`); fuera de la cabecera una línea `METRIC`/`INCH` declara unidades (`:260-273`) y un `TnC<dia>` define y selecciona la herramienta (`:309-322`) | paridad | G-IMP-09 (T2) |
| C-IMP-37 | Archivo sin diámetros: diámetros sintéticos con aviso | `flatcam:docs/features/excellon/flows.md:62` | Sin diámetro no hay herramienta: la entrada de cabecera se rechaza (`cam-excellon/src/lib.rs:253-257`) | divergente | §5.3 |
| C-IMP-38 | Probar `cp1252`, `cp850`, `utf-8` al decodificar | `flatcam:docs/features/excellon/README.md:101` | `from_utf8_lossy` sobre el archivo entero (`cam-import/src/folder.rs:698`) | sustituido | decodificación tolerante con pérdida, sin lista de codepages |
| C-IMP-39 | Detectar G-code (`G20`/`G21`) y rechazar el archivo | `flatcam:docs/features/excellon/flows.md:61` | `UnknownWord` con línea (`cam-excellon/src/lib.rs:382-386`) | paridad | rechaza limpio; FlatCAM avisa y sigue |
| C-IMP-40 | Rechazar cuando ninguna herramienta tiene geometría | `flatcam:docs/features/excellon/flows.md:64` | Aviso y capa fuera del documento (`cam-import/src/folder.rs:283`); sin nada → `NothingImported` (`cam-import/src/folder.rs:304`) | paridad | |
| C-IMP-41 | Materializar agujeros y ranuras como geometría del tablero | `flatcam:docs/features/excellon/README.md:112` | Entidades nativas con diámetro, mínimo 0,002 mm (`cam-import/src/folder.rs:893-930`) | sustituido | entidad, no polígono |
| C-IMP-42 | Unir dos archivos de taladro en un solo objeto | `flatcam:docs/features/excellon/README.md:124` | Automático: agrupa por `(role, side)`, dos `.drl` → una capa `drill` (`cam-import/src/folder.rs:878`) | paridad | |
| C-IMP-43 | Cargar la base de herramientas por diámetro al importar (`autoload_db`) | `flatcam:docs/features/excellon/README.md:94,104` | El import no consulta `tools.sqlite`: los diámetros salen del archivo (`cam-import/src/folder.rs:829`) y la biblioteca se ata al generar por `tool_id` (`cam-store/src/tools.rs:1008`) | ausente | La biblioteca es de `03` (C-GEO-29, C-GEO-37); la carga al importar es de este documento (T11, §7 C-2 de `06`) |
| C-IMP-44 | Editor Excellon: diámetros, arrays, copias, resize | `flatcam:docs/features/excellon/README.md:36` | Los agujeros son entidades con diámetro (`cam-model/src/lib.rs:399-409`) y ningún `Command` lo edita (`cam-app/src/command.rs:114`) | ausente | No hay editor de objeto Excellon en ninguna de las dos superficies (T11, §7 C-2 de `06`) |
| C-IMP-45 | Exportar el objeto a Excellon | `flatcam:docs/features/excellon/flows.md:72` | — | fuera-de-alcance | ficha 05 |
| C-IMP-46 | Generar el G-code de taladrado del objeto importado | `flatcam:docs/features/excellon/README.md:34` | — | fuera-de-alcance | ficha 04 |

### 4.3 Geometría y autoría — 41 filas de `03-geometria-y-autoria.md`

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-GEO-01 | Crear un objeto de geometría vacío para dibujar dentro | `flatcam:docs/features/geometry/README.md:116` | No hay comando que cree una capa: `cam-ui/src/actions/handle.rs:527`, `cam-import/src/folder.rs:1015` | fuera-de-alcance | S6: crear geometría dentro de la app es autoría; la capa nace de la importación (`G-GEO-03` retirado) |
| C-GEO-02 | Geometría agrupada por herramienta (`multigeo`) | `flatcam:docs/features/geometry/data.md:100` | Entidad en capa; la herramienta la ata el `Toolpath` (`cam-model/src/lib.rs:632`) | sustituido | §5.1 |
| C-GEO-03 | Unidades por objeto con conversión mm/in | `flatcam:docs/features/geometry/data.md:172` | Milímetros internos; conversión sólo en el borde (`cam-units/src/lib.rs:5`) | sustituido | §5.2 |
| C-GEO-04 | Transformar el objeto entero: mover, rotar, escalar, espejar, **inclinar** | `flatcam:docs/features/geometry/states.md:54` | `Transform` con trasladar, rotar, escalar y espejar (`cam-app/src/command.rs:27`); sin skew | fuera-de-alcance | S6: transformar la geometría es autoría; `Transform` sigue en el motor (`G-GEO-11` retirado) |
| C-GEO-05 | Fusionar dos objetos fundiendo las herramientas iguales | `flatcam:docs/features/geometry/data.md:163` | No hay comando de fusión de capas; `CombineEntities` une dos contornos en una región (`cam-app/src/command.rs:257`) | fuera-de-alcance | S6: fundir dos objetos es unir geometría de autor (`G-GEO-12` retirado) |
| C-GEO-06 | Editar la geometría de un objeto y devolverla al proyecto | `flatcam:docs/features/geometry/states.md:53` | El documento **es** la geometría: cada edición es un comando con un paso de deshacer (`cam-app/src/lib.rs:207`) | sustituido | §5.3 |
| C-GEO-07 | Diagnosticar un contorno: abierto, auto-intersectado, degenerado, sentido | no documentado; `flatcam:appEditors/appGeoEditor.py:442` | `validate::inspect` (`cam-geom/src/validate.rs:53`) sólo alcanzable por `cam-cli check` (`cam-cli/src/commands/check.rs:14`) | parcial | `G-GEO-15` |
| C-GEO-08 | Dibujar una línea y una polilínea | `flatcam:docs/features/geometry/README.md:82` | `line`/`polyline` (`cam-geom/src/primitive.rs:42`, `:52`); `DrawShape::Line`/`Polyline` (`cam-ui/src/shell/tool.rs:83`, `:90`) | fuera-de-alcance | S6: dibujar es autoría; `line`/`polyline` siguen en `cam-geom` y en `cam-ui` |
| C-GEO-09 | Dibujar un rectángulo | `flatcam:docs/features/geometry/README.md:82` | `cam-geom/src/primitive.rs:61`; `cam-ui/src/shell/tool.rs:75` | fuera-de-alcance | S6: dibujar es autoría; la primitiva sigue en `cam-geom/src/primitive.rs:61` |
| C-GEO-10 | Dibujar un círculo | `flatcam:docs/features/geometry/README.md:82` | Dos arcos de medio giro, arco nativo (`cam-geom/src/primitive.rs:86`; `cam-app/src/command.rs:137`) | fuera-de-alcance | S6: dibujar es autoría; el arco nativo sigue en `cam-geom` (§5.4) |
| C-GEO-11 | Dibujar un arco por tres puntos | `flatcam:appEditors/appGeoEditor.py:3298` | `arc_through(a, b, c)` (`cam-geom/src/primitive.rs:219`); `DrawShape::Arc` (`cam-ui/src/shell/tool.rs:98`) | fuera-de-alcance | S6: dibujar es autoría; `arc_through` sigue en `cam-geom` |
| C-GEO-12 | Dibujar un polígono regular | `flatcam:docs/features/geometry/README.md:81` | `primitive::polygon` (`cam-geom/src/primitive.rs:141`) | fuera-de-alcance | S6: dibujar es autoría; `primitive::polygon` sigue en `cam-geom` |
| C-GEO-13 | Insertar texto como geometría | `flatcam:docs/features/geometry/README.md:82` | No hay primitiva de texto (`cam-geom/src/primitive.rs:276` cierra el enum) | fuera-de-alcance | S6: insertar texto es crear geometría; el texto entra como contorno por SVG (T2) (`G-GEO-10` retirado) |
| C-GEO-14 | Rellenar una región con la herramienta (paint de autoría) | `flatcam:docs/features/geometry/README.md:82` | `Operation::Paint` existe y la guarda la rechaza por no haber estrategia (`cam-app/src/authoring.rs:493`) | fuera-de-alcance | Es generación de operación: `04`, C-JOB-32 (T11, §7 C-2 de `06`) |
| C-GEO-15 | Rejilla con paso por eje y enlace entre ejes | `flatcam:appEditors/appGeoEditor.py:308` | Paso derivado del zoom, no configurable (`cam-ui/src/shell/paint.rs:19`) | parcial | `G-GEO-13` |
| C-GEO-16 | Mover la selección | `flatcam:docs/features/geometry/README.md:81` | `TransformEntities` (`cam-app/src/command.rs:286`); `UiAction::Transform` (`cam-ui/src/actions/mod.rs:100`) | fuera-de-alcance | S6: mover la geometría es autoría; `TransformEntities` sigue en el motor |
| C-GEO-17 | Copiar la selección, también en matriz | `flatcam:docs/features/geometry/README.md:82` | `ArrayCopy` filas×columnas (`cam-app/src/command.rs:304`); `UiAction::Array` (`cam-ui/src/actions/mod.rs:102`) | fuera-de-alcance | S6: copiar y la matriz crean geometría; `ArrayCopy` sigue en el motor |
| C-GEO-18 | Buffer/offset de una forma | `flatcam:docs/features/geometry/README.md:82` | `offset_contour`, arcos conservados (`cam-geom/src/offset.rs:78`); comando y acción (`cam-app/src/command.rs:341`, `cam-ui/src/actions/mod.rs:115`) | fuera-de-alcance | S6: el buffer edita geometría; `offset_contour` sigue en el motor (`G-GEO-06` retirado) |
| C-GEO-19 | Borrar el área barrida por un trazo (eraser) | `flatcam:appEditors/appGeoEditor.py:5678` | No existe la herramienta ni el gesto (`cam-ui/src/shell/tool.rs:73` no la tiene) | fuera-de-alcance | S6: el eraser edita geometría (`G-GEO-04` retirado) |
| C-GEO-20 | Explotar una forma compuesta en sus piezas | `flatcam:appEditors/appGeoEditor.py:4438` | No existe; la unión ya reparte fronteras en entidades (`cam-app/src/command.rs:250`) | fuera-de-alcance | S6: explotar es cirugía de geometría (`G-GEO-05` retirado) |
| C-GEO-21 | Unir contornos abiertos en uno | `flatcam:docs/features/geometry/README.md:82` (módulo vacío) | `join` (`cam-geom/src/join.rs:27`); `JoinEntities` (`cam-app/src/command.rs:358`); `UiAction::Join` (`cam-ui/src/actions/mod.rs:120`) | fuera-de-alcance | S6: unir contornos es autoría; `join` sigue en el motor |
| C-GEO-22 | Simplificar una forma con una tolerancia | `flatcam:docs/features/geometry/README.md:82` | La política `Simplify` existe y ningún kernel la consume (`cam-geom/src/tolerance.rs:22`, `:66`); sólo hay suavizado al importar (`cam-ui/src/shell/action.rs:518`) | fuera-de-alcance | S6: simplificar edita geometría (`G-GEO-14` retirado) |
| C-GEO-23 | Unión de las formas seleccionadas | `flatcam:appEditors/appGeoEditor.py:1992` | `combine` (`cam-geom/src/boolean.rs:3045`) y `CombineEntities` (`cam-app/src/command.rs:257`), sin shell que lo ofrezca | fuera-de-alcance | S6: unir formas es autoría (`G-GEO-02` retirado) |
| C-GEO-24 | Intersección de dos regiones | `flatcam:appEditors/appGeoEditor.py:2082` | `BooleanOp::Intersection` existe (`cam-geom/src/boolean.rs:1714`) y ningún `Command` la usa (`cam-app/src/command.rs:114`) | fuera-de-alcance | S6: intersecar formas es autoría (`G-GEO-01` retirado) |
| C-GEO-25 | Restar una región de otra conservando las islas | `flatcam:appEditors/appGeoEditor.py:2145` | `Region::subtract` (`cam-geom/src/region.rs:156`) y `SubtractEntities` (`cam-app/src/command.rs:270`), sin shell que lo ofrezca | fuera-de-alcance | S6: restar es autoría (`G-GEO-02` retirado) |
| C-GEO-26 | Seleccionar por clic y por marquesina | `flatcam:docs/features/geometry/README.md:81` | `pick` (`cam-view/src/pick.rs:25`), `box_select` (`:69`), `SetSelection` (`cam-ui/src/actions/mod.rs:133`) | paridad | |
| C-GEO-27 | Snap a rejilla y a vértices con distancia máxima | `flatcam:appEditors/appGeoEditor.py:1757` | Cuatro clases: `Endpoint`, `Midpoint`, `Center`, `Grid` (`cam-view/src/pick.rs:150`, `:283`) | paridad | Camcraft tiene más clases; la distancia es fija en píxeles |
| C-GEO-28 | Fijar el sentido de fresado al dibujar | `flatcam:docs/features/geometry/data.md:169` | `MillingDirection` en el toolpath (`cam-model/src/lib.rs:453`) | sustituido | §5.5 |
| C-GEO-29 | Biblioteca de herramientas persistente fuera del proyecto | `flatcam:docs/architecture/c4-containers.md:43` | `tools.sqlite` con migraciones (`cam-store/src/tools.rs:378`, `:39`) | paridad | §5.6 para el formato |
| C-GEO-30 | Alta, edición y copia de una herramienta | `flatcam:appDatabase.py:1891`, `flatcam:appDatabase.py:2043` | `cam-ui/src/tool_library/shell.rs:67`, `:83` en `cam-ui`; IPC `create`/`duplicate`/`save` (`src-tauri/src/lib.rs:2029`, `:2037`, `:2021`) | paridad | |
| C-GEO-31 | Borrar una herramienta de la biblioteca | `flatcam:appDatabase.py:2076` | `remove_tool` (`cam-store/src/tool_edit.rs:265`) llamado desde `cam-ui/src/tool_library/shell.rs:100`; sin comando IPC | divergente | D5 |
| C-GEO-32 | Editar avances, pasadas y paso lateral de una herramienta | `flatcam:docs/features/cam-tools/data.md:22` | Formulario de `cam-ui` (`cam-ui/src/tool_library/form.rs:46`) y escritura en `cam-ui/src/tool_library/dialog.rs:1123`; el IPC de Tauri no acepta esas claves (`src-tauri/src/lib.rs:1765`) | divergente | D4 |
| C-GEO-33 | Importar y exportar la biblioteca como archivo | `flatcam:appDatabase.py:2110`, `flatcam:appDatabase.py:2168` | `cam-store/src/tool_file.rs:26`; `cam-ui/src/tool_library/shell.rs:213`, `:258`; IPC `src-tauri/src/lib.rs:2240`, `:2248` | paridad | |
| C-GEO-34 | Siete formas de herramienta, con punta en V de diámetro y ángulo | `flatcam:appDatabase.py:31`, `flatcam:appDatabase.py:1914` | `ToolKind::ALL` con siete (`cam-store/src/tools.rs:173`); campos por tipo (`cam-ui/src/tool_library/family.rs:70`); `included_angle`/`flat_diameter` (`cam-store/src/tools.rs:286-288`) | paridad | Vocabularios distintos: `C1..L` frente a `flat-end-mill…` |
| C-GEO-35 | Destino de la herramienta (para qué operación se propone) | `flatcam:appDatabase.py:30` | `ToolKind` codifica un uso (`cam-store/src/tools.rs:148`); no hay campo de destino | parcial | `G-GEO-09` |
| C-GEO-36 | Ventana de diámetro `tol_min`/`tol_max` de la ficha | `flatcam:appDatabase.py:2497` | Ningún campo equivalente (`cam-store/src/tools.rs:273`) | ausente | `G-GEO-08` |
| C-GEO-37 | Traer a la operación una herramienta que ya existe en la biblioteca | `flatcam:appDatabase.py:2631` | Referencia por `tool_id`/número en vez de copia (`cam-model/src/lib.rs:643-645`, `cam-store/src/tools.rs:1008`) | sustituido | §5.7 |
| C-GEO-38 | Tabla de herramientas por objeto, con parámetros por herramienta | `flatcam:docs/features/geometry/data.md:100` | Datos de corte por herramienta en la biblioteca; la operación lleva los suyos (`cam-model/src/lib.rs:570`) | sustituido | §5.8 |
| C-GEO-39 | Parámetros de mecanizado por herramienta: Z de corte, Z de seguridad, cambio, dwell, husillo | `flatcam:docs/features/geometry/data.md:109` | Son parámetros de la operación (`cam-model/src/lib.rs:570`, `:580`) y `MillingDirection` (`:453`) | sustituido | §5.8; la generación es `04` |
| C-GEO-40 | Huella de la herramienta en el barrido; con punta en V la profundidad depende del ángulo | `flatcam:appPlugins/ToolMilling.py:2362` | `ToolShape` con dos variantes (`cam-move/src/lib.rs:124`) derivadas del ángulo (`cam-app/src/generate.rs:597`) | parcial | `G-GEO-07` |
| C-GEO-41 | Editar la geometría del documento desde la interfaz | `flatcam:docs/features/geometry/README.md:81` | `cam-ui` la edita; la SPA no invoca ningún `geometry_*` (`src-tauri/src/lib.rs:2343`, sin llamadas en `src/`) | divergente | D1–D3 |

### 4.4 Toolpaths y CNCJob — 32 filas de `04-toolpaths-y-cncjob.md`

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-JOB-01 | Aislar el cobre con N pasadas y separación de herramienta | `flatcam:appPlugins/ToolIsolation.py:1849`, cam-tools/README.md:23 | `crates/cam-ops/src/isolation.rs:582`, `:306` | paridad | Misma ley de offset; FlatCAM expresa el solape en % (`flatcam:appPlugins/ToolIsolation.py:1843`) y Camcraft en fracción (`crates/cam-model/src/lib.rs:517`) |
| C-JOB-02 | Elegir el lado del aislamiento (exterior, interior, ambos) | `flatcam:defaults.py:394` | `crates/cam-model/src/lib.rs:477`, `crates/cam-ops/src/isolation.rs:306` | paridad | Tres valores en ambos |
| C-JOB-03 | Sentido de fresado del aislamiento | `flatcam:defaults.py:393` | `crates/cam-ops/src/isolation.rs:659` | paridad | Climb invierte cada contorno |
| C-JOB-04 | Aislar con punta en V ajustando el ancho a la profundidad | `flatcam:appPlugins/ToolIsolation.py:832`, `flatcam:defaults.py:387-388` | `crates/cam-ops/src/isolation.rs:602` | parcial | La ley existe y está probada; `crates/cam-app/src/generate.rs:309` aísla con el diámetro nominal, sólo `crates/cam-cli/src/commands/isolate.rs:219` deriva profundidad |
| C-JOB-05 | Rest machining del aislamiento | `flatcam:defaults.py:396`, `flatcam:appPlugins/ToolIsolation.py:3077` | `crates/cam-ops/src/ncc.rs:349` (sin llamador en producción) | ausente | G-JOB-11 |
| C-JOB-06 | Despejar el no-cobre por anillos, líneas o seed, con margen y offset de cobre | `flatcam:defaults.py:534-541` | `crates/cam-app/src/ncc.rs:131-160`, `crates/cam-ops/src/ncc.rs:115` | paridad | Los tres métodos del modelo (`crates/cam-model/src/lib.rs:464-472`) se usan |
| C-JOB-07 | NCC: conectar regiones y seguir el contorno | `flatcam:defaults.py:537-538` | `crates/cam-app/src/ncc.rs:131-193` | ausente | Los flags se guardan y se pintan (`crates/cam-ui/src/shell/panels.rs:561-562`) pero no cambian ningún move |
| C-JOB-08 | Cutout con margen, pestañas de retención y multidepth | `flatcam:defaults.py:553-558` | `crates/cam-ops/src/follow.rs:50-96`, `crates/cam-model/src/lib.rs:552-565` | paridad | Pestaña con posición/ancho/alto (`crates/cam-model/src/lib.rs:502-509`) frente a gap/gap_type de FlatCAM |
| C-JOB-09 | Mouse bites parametrizados | `flatcam:defaults.py:565-568` | `crates/cam-ops/src/follow.rs:182-183` | parcial | Diámetro y paso son constantes de compilación, no parámetros |
| C-JOB-10 | Bajar el corte en varias pasadas Z | cncjob/data.md:111-112 | `crates/cam-ops/src/shared.rs:425-439` | parcial | Perfil, pocket y taladro sí; aislamiento y NCC no aceptan profundidad por pasada (`crates/cam-model/src/lib.rs:513-527`, `:531-548`) |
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
| C-JOB-22 | Job como objeto del proyecto con su G-code y sus movimientos parseados | cncjob/data.md:137-143 | `crates/cam-model/src/lib.rs:632-674` | sustituido | Camcraft persiste la definición (`Toolpath`) y deriva el programa; no guarda texto ni `gcode_parsed` |
| C-JOB-23 | Revisar el programa antes de exportarlo | cncjob/README.md:37 | `src-tauri/src/lib.rs:1315-1327` | parcial | `cam_program` devuelve el texto, pero la SPA sólo consume `cam_program_write` (`src/routes/workbench/+page.svelte:237`) |
| C-JOB-24 | Estimar el tiempo de mecanizado y mostrarlo | cncjob/README.md:179, cncjob/data.md:143 | `crates/cam-ui/src/view3d/playback.rs:457`, `crates/cam-ui/src/view3d/shell.rs:494` | divergente | La proyección existe y el reloj la muestra; la línea de estimación del shell está documentada y no dibujada (`crates/cam-ui/src/chrome/ribbon.rs:295` vs `:428`) |
| C-JOB-25 | Medir la distancia recorrida del trabajo | cncjob/data.md:142 | `crates/cam-ops/src/peck.rs:57` | ausente | `rapid_length`/`bank_travel` existen por taladro y ningún lector los usa fuera de tests |
| C-JOB-26 | Ver el recorrido del job, con viaje y corte distinguidos | cncjob/README.md:174-179 | `crates/cam-ui/src/view3d/scene.rs:284-288` | parcial | Sólo en el shell egui deprecated (`docs/architecture/c4-containers.md:55`) y sólo en 3D |
| C-JOB-27 | Panelizar para mecanizar una rejilla de copias | cam-tools/README.md:23 | `crates/cam-model/src/lib.rs:597-610`, `crates/cam-app/src/generate.rs:427-431` | ausente | El parámetro existe; el generador rechaza la operación |
| C-JOB-28 | Respetar zonas de exclusión en el desplazamiento | `flatcam:defaults.py:445`, `flatcam:camlib.py:4385-4392` | `crates/cam-ops/src/exc_travel.rs:47-58`, `crates/cam-app/src/generate.rs:413-418` | sustituido | FlatCAM rechaza el job si hay puntos dentro de la zona; Camcraft rodea la zona con el travel |
| C-JOB-29 | Mecanizar slots del Excellon (taladrados o en trayectoria) | `flatcam:defaults.py:430` | `crates/cam-ops/src/excellon_drill.rs:20-27` | parcial | El plan los soporta; la ruta del documento rechaza la entidad slot (`crates/cam-app/src/generate.rs:547`) |
| C-JOB-30 | Sellar pasta de soldar | cncjob/README.md:90-138 | `crates/cam-model/src/lib.rs:569-582` (la única pintura es de máscara) y ningún rol de pasta (`crates/cam-model/src/lib.rs:177`) | ausente | `Paint` es de máscara de soldar (`crates/cam-model/src/lib.rs:567`), no de pasta, y sin rol ni operación de pasta la capacidad pertenece a este documento y no a `02` ni a `05` (T11, §7 C-2 de `06`) |
| C-JOB-31 | Abrir un G-code existente como job | cncjob/README.md:36 | `crates/cam-post/src/parser.rs:1-10` | ausente | El único parser del árbol lee el dialecto `.pp` (`crates/cam-post/src/parser.rs:1`) y `05` no tiene fila de lectura de G-code: la capacidad es de este documento (T11, §7 C-2 de `06`) |
| C-JOB-32 | Rellenar la región de una capa con la herramienta (paint) | `flatcam:docs/glossary.md:216-220` | `PaintParams` completo en el modelo (`crates/cam-model/src/lib.rs:569`) y el generador lo rechaza por nombre porque `cam-ops` no tiene estrategia (`crates/cam-app/src/generate.rs:423-426`) | ausente | C-GEO-14 delega aquí; la guarda de autoría da la misma negativa (`crates/cam-app/src/authoring.rs:493`) |

### 4.5 Exportación y automatización — 37 filas de `05-exportacion-y-automatizacion.md`

| ID | Capacidad | FlatCAM (fuente) | Camcraft (evidencia) | Estado | Nota |
|---|---|---|---|---|---|
| C-EXP-01 | Guardar el proyecto con sus objetos, sus opciones y la versión de la app | `flatcam:docs/features/project-io/README.md:74-79`, `flatcam:docs/features/project-io/data.md:59-67` | `cam-store/src/document.rs:13`, `:156`; `src-tauri/src/lib.rs:1157` | divergente | `.cmc` es ZIP+`document.json` con etiqueta de esquema; FlatCAM es JSON/LZMA con `options`. El documento no lleva opciones de app (C-EXP-31). **Corregido en T11:** esta fila decía `paridad` y citaba `cam-store/src/document.rs:24` como prueba de que el contenedor conserva byte a byte lo que no interpreta; es falso — `load_document` descarta los extras (`cam-store/src/document.rs:171`) y `save_document` los escribe con un mapa vacío (`cam-store/src/document.rs:156`). Abrir y guardar pierde lo que el build no entiende: DIV-DOC-1, gap G-DOC-10 en `01`. |
| C-EXP-02 | Abrir un proyecto tolerando archivo dañado o heredado, y decir qué pasó | `flatcam:docs/features/project-io/flows.md:55-92`, `flatcam:docs/features/project-io/data.md:79-86` | `cam-store/src/document.rs:29`; `cam-cli/src/lib.rs:183` | paridad | Camcraft no migra: rechaza por etiqueta de esquema con salida 3. FlatCAM detecta claves heredadas y pregunta. |
| C-EXP-03 | Autoguardar el proyecto mientras se trabaja | `flatcam:docs/features/project-io/flows.md:53`, `flatcam:docs/operations/config.md:51` | sin `autosave` en `src-tauri/` ni en `src/`; único escritor `src-tauri/src/lib.rs:1061` | ausente | Lo declara `01` con G-DOC-04, que cubre además el aviso antes de descartar; este documento no lo cuenta otra vez (T11, §7 C-4 de `06`) |
| C-EXP-04 | Exportar un Gerber desde una ventana | `flatcam:appHandlers/appIO.py:605,1715` | `src-tauri/Cargo.toml:28-36` (sin `cam-export`) | ausente | G-EXP-02 |
| C-EXP-05 | Exportar Gerber desde automatización | `flatcam:docs/features/scripting/README.md:92` | `cam-export/src/lib.rs:113`; observado `--format gerber` = 197 bytes | divergente | La doc de la CLI declara dos formatos y el código escribe cuatro (§3); además, el Gerber sale como regiones `G36`/`G37`, sin aperturas ni flashes (`cam-export/src/gerber.rs:12-20`), así que no re-emite el archivo original. G-EXP-14 |
| C-EXP-06 | Exportar un Excellon desde una ventana | `flatcam:appHandlers/appIO.py:560,1558` | `src-tauri/Cargo.toml:28-36` | ausente | G-EXP-02 |
| C-EXP-07 | Exportar Excellon (taladros y ranuras) desde automatización | `flatcam:docs/features/scripting/README.md:92` | `cam-export/src/excellon.rs:37`; observado `--format excellon` | divergente | La doc de la CLI declara dos formatos y el código escribe cuatro (§3). La escritura en sí es completa para lo que el modelo lleva: tabla por diámetro único, `G90`/`G05`, ranuras `M15`/`M16`. |
| C-EXP-08 | Exportar un DXF desde una ventana | `flatcam:appHandlers/appIO.py:650,1849` | `src-tauri/Cargo.toml:28-36` | ausente | G-EXP-02 |
| C-EXP-09 | Exportar DXF desde automatización | `flatcam:docs/features/scripting/README.md:92` | `cam-export/src/dxf.rs:59`; observado `--format dxf` | paridad | `LWPOLYLINE` con bulge, `$INSUNITS=4`; las capas con nombre que el lector alteraría se rechazan (`cam-export/src/dxf.rs:81`). |
| C-EXP-10 | Exportar la geometría a SVG desde una ventana | `flatcam:appHandlers/appIO.py:296,1418` | `src-tauri/Cargo.toml:28-36` | ausente | G-EXP-02 |
| C-EXP-11 | Exportar SVG desde automatización | `flatcam:docs/features/scripting/README.md:92` | `cam-export/src/svg.rs:96`; observado `--format svg` | paridad | Página en milímetros igual a los bounds; un documento sin geometría se rechaza (`cam-export/src/svg.rs:211`). La identidad de capa se pierde. |
| C-EXP-12 | Exportar la vista (encuadre en pantalla) a SVG o PNG | `flatcam:appHandlers/appIO.py:296,351` | sin escritor de vista: `cam-export` escribe geometría | ausente | G-EXP-03 (depende de T1) |
| C-EXP-13 | Imprimir el trabajo a PDF | `flatcam:appHandlers/appIO.py:1183-1416` | ninguna coincidencia de PDF como salida; `cam-ui/src/actions/mod.rs:176` sólo lo importa | ausente | G-EXP-04 |
| C-EXP-14 | Elegir el dialecto de la máquina de un catálogo por nombre | `flatcam:docs/glossary.md:232-244`, `flatcam:defaults.py:427-428` | `cam-post/src/lib.rs:46`, `:51`, `:56` | parcial | Tres incorporados y el resto por ruta de archivo; no hay catálogo ni selección por nombre. G-EXP-05 |
| C-EXP-15 | Añadir un post-procesador propio sin pasar la ruta en cada uso | `flatcam:appPreProcessor.py:148-160` | `src-tauri/src/program.rs:31-40` (la ruta la da el diálogo) | ausente | G-EXP-05 |
| C-EXP-16 | Escribir el programa G-code a un archivo desde la ventana | `flatcam:tclCommands/TclCommandWriteGCode.py:13-30` | `src-tauri/src/program.rs:96`; `src/lib/components/organisms/RibbonToolbar.svelte:239`; `cam-ui/src/shell/action.rs:375` | paridad | Escritura entera-o-nada (`src-tauri/src/program.rs:181`). |
| C-EXP-17 | Preámbulo y postámbulo arbitrarios al escribir el programa | `flatcam:tclCommands/TclCommandWriteGCode.py:26-30` | bloques `HEADER`/`FOOTER` del `.pp` (`cam-post/src/lib.rs:1-30`) | sustituido | Sin flag de texto libre: el texto viaja en el dialecto, no en la invocación. §5 D3. |
| C-EXP-18 | Obtener el programa como texto en la salida en vez de en un archivo | `flatcam:tclCommands/TclCommandExportGcode.py:19-26` | `cam-cli/src/commands/cutout.rs:551`; observado `--help` («Write the G-code to stdout») | paridad | Con `--post` y sin `--out` stdout lleva sólo el programa; el reporte va a stderr (`cam-cli/src/commands/cutout.rs:379`). |
| C-EXP-19 | Unir dos programas ya emitidos | `flatcam:tclCommands/TclCommandExportGcode.py:19-26` | `cam-cli/src/commands/cutout.rs:580` (una emisión, un documento) | sustituido | La unión es concatenación de archivos fuera de la herramienta; el `.pp` fija cabecera y pie. §5 D3. |
| C-EXP-20 | Consola interactiva de comandos | `flatcam:docs/features/scripting/README.md:26-54` | ningún REPL: el panel ejecuta un archivo (`cam-ui/src/script_panel.rs:1-27`) | fuera-de-alcance | D1: la consola Tcl no se replica; la capacidad que habilita se juzga en C-EXP-21 y C-EXP-22. |
| C-EXP-21 | Ejecutar un archivo de script contra el documento | `flatcam:appMain.py:7884-7949` | `cam-cli/src/script.rs:121`; observado en `--help` | sustituido | Un proceso, un documento, una transacción; el rechazo nombra línea y columna (`cam-cli/src/script.rs:20-28`). |
| C-EXP-22 | Ejecutar un script desde la aplicación de escritorio | `flatcam:docs/features/scripting/README.md:24`, `flatcam:appHandlers/appIO.py:997-1076` | `cam-ui/src/script_panel.rs:194` (shell egui) frente a `src-tauri/src/lib.rs:2325-2364` (host sin comando) | parcial | Sólo el shell egui lo tiene. G-EXP-06 |
| C-EXP-23 | Pasar parámetros a un script en la invocación | `flatcam:appMain.py:157-192,1440-1447` | `cam-cli/src/script.rs:121` (una sola ruta) | ausente | G-EXP-07 |
| C-EXP-24 | Variables, condicionales y bucles dentro de un script | `flatcam:docs/features/scripting/README.md:26-54` (intérprete Tcl) | `cam-cli/src/script.rs:1-13` (sin variables ni control de flujo) | ausente | G-EXP-08 |
| C-EXP-25 | Editar geometría desde un script (mirror, scale, skew, align, offset, join) | `flatcam:docs/features/scripting/README.md:93-96` | `cam-cli/src/script.rs:70-119` (siete comandos, ninguno de geometría) | fuera-de-alcance | S6: editar geometría es autoría y el visor no la lleva en ninguna superficie, tampoco desde un guion; `G-EXP-09` queda retirado. El lenguaje de `cam-cli` sigue con sus siete comandos (C-EXP-21). |
| C-EXP-26 | Importar y emitir dentro del mismo script | `flatcam:docs/features/scripting/README.md:90-92` | `cam-cli/src/script.rs:98` (`save` sí; `import`/`export`/`program` no) | parcial | G-EXP-10 |
| C-EXP-27 | Un fallo detiene el script y dice por qué | `flatcam:docs/features/scripting/flows.md:72-80` | `cam-cli/src/lib.rs:172-201`; `cam-cli/src/main.rs:12-13` | paridad | Camcraft añade código de proceso por clase de fallo; FlatCAM deja texto en el shell. |
| C-EXP-28 | Operar la herramienta completa sin GUI | `flatcam:docs/operations/config.md:135-151`, `flatcam:docs/architecture/c4-containers.md:148-156` | `cam-cli/src/main.rs:8-16` (binario sin ventana) | sustituido | El «headless» de FlatCAM construye la GUI igualmente; aquí no hay proceso gráfico. §5 D4. |
| C-EXP-29 | Persistir preferencias y recuperarlas al reabrir | `flatcam:docs/operations/config.md:30-94` | `src-tauri/src/lib.rs:101-119`, `src-tauri/src/lib.rs:125` | parcial | Dos claves (tema y último post) frente al diccionario completo de FlatCAM; el resto de números son flags por invocación. G-EXP-11 |
| C-EXP-30 | Intercambiar el archivo de preferencias entre instalaciones | `flatcam:docs/operations/config.md:106-108`, `flatcam:appHandlers/appIO.py:1483,1513` | no existe: `update_settings_impl` escribe sólo el archivo propio (`src-tauri/src/lib.rs:1108`) | ausente | G-EXP-12 |
| C-EXP-31 | Llevar las preferencias de la app dentro del proyecto y re-aplicarlas al abrir | `flatcam:docs/operations/config.md:96-104`, `flatcam:docs/features/project-io/flows.md:94-97` | el documento sólo lleva `postp` (`cam-model/src/lib.rs:666`) | sustituido | No hay opciones globales de mecanizado que transportar; lo del documento ya es del documento. §5 D5. |
| C-EXP-32 | Guardar idioma y geometría de ventana con el estado de escritorio | `flatcam:docs/operations/config.md:110-133` | sólo tema (`src-tauri/src/lib.rs:101-119`) | fuera-de-alcance | Idioma y geometría de ventana son de T1 (shell); el tema se verificó aquí porque su almacén es `settings.json`. |
| C-EXP-33 | Elegir el directorio de datos (modo portable) | `flatcam:docs/operations/config.md:135-151` | `cam-ui/src/tool_library/library.rs:9-12` frente a `src-tauri/src/lib.rs:2293` | parcial | El override mueve sólo los datos del shell egui. G-EXP-13 |
| C-EXP-34 | Recordar los proyectos recientes con un tope | `flatcam:docs/operations/config.md:57,162` | `src-tauri/src/lib.rs:39`, `:53` | paridad | Tope 10 en el host y 12 en el shell (`cam-ui/src/start_screen.rs:43`): dos listas. `lastOpened` se escribe vacío (`src-tauri/src/lib.rs:93`). |
| C-EXP-35 | Sobrevivir a un archivo de preferencias ilegible | `flatcam:docs/operations/config.md:85-89` | `src-tauri/src/lib.rs:125` | paridad | Default en vez de fallo; el archivo se reescribe en la siguiente escritura. |
| C-EXP-36 | Descubrir los comandos y su ayuda desde la herramienta | `flatcam:docs/features/scripting/README.md:24` | `cam-cli/src/lib.rs:57`; observado en `--help` | paridad | La ayuda de `parts` promete flags que su parser no acepta (§3 divergencias). |
| C-EXP-37 | Guardar un script dentro del proyecto, junto a los objetos | `flatcam:docs/features/project-io/data.md:68` (`kind` incluye `script` y `document`) | el script es un archivo con ruta: `cam-cli/src/script.rs:121`, `cam-ui/src/script_panel.rs:194` | sustituido | El `.cmc` no embebe scripts. No cuesta paridad: un job de CI ejecuta el archivo, y el documento guarda lo que el script produjo. §5 D1. |

## 5. Índice de gaps

Los 53 gaps vivos de los cinco documentos, más los 11 que S6 retiró y los 7 que el Tramo 1 cumplió y se
quedan a la vista, agrupados por **tema** y no por dominio, porque un mismo tema cruza fronteras: la
pérdida de datos vive en `01` y en `05`, y la falta de una superficie la declaran `01`, `03`, `04` y `05`
por separado. Cada fila conserva el id, resume en una línea el criterio verificable que su documento ya
escribió, y copia tal cual sus dependencias declaradas, su tamaño y su riesgo. Un gap `retirado (S6)`
mantiene su id, su sitio y su criterio, y su columna `Tamaño` dice que no es trabajo: su fila sigue aquí
para que el roadmap no lo programe y para que un lector futuro vea la decisión en vez de un hueco. Lo
mismo vale para un `cumplido (Tramo 1…)`, con el criterio y la ola que lo cerró en la fila: no es trabajo
pendiente, es la medida con la que se comprobó. El roadmap es `07`; aquí sólo se nombran las cadenas.

### 5.1 El documento no puede perder lo que no entiende

Dos gaps, y el que más pesa no es el más grande: la matriz puede copiar fielmente los cinco registros y
aun así no ver una pérdida de datos, porque hasta T11 C-DOC-15 y C-EXP-01 decían `paridad` y la pérdida
estaba en la prosa (§7, C-3).

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-DOC-04 | Con `dirty: true`, abrir, importar y el documento nuevo no sustituyen sin respuesta explícita; con autoguardado, un documento con ruta se escribe sin intervención y un fallo no trunca el archivo previo | G-DOC-03 | M | 1 |
| G-DOC-10 | Un `.cmc` con `assets/logo.png` añadido conserva esa entrada byte a byte tras abrirlo y guardarlo **por los comandos IPC** | — | S | 1 |

El autoguardado se cuenta una sola vez, aquí: `G-EXP-01` era un subconjunto estricto de `G-DOC-04`, el
dueño del comportamiento es `01` y `C-EXP-03` apunta a ese gap desde T11 (§7, C-4).

### 5.2 Lo que la app hace, no lo cuenta

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-DOC-02 | Importar `fixtures/corpus/kicad-2l-simple` no bloquea la UI: `document_status` responde durante el import y la barra muestra un progreso que cambia al menos una vez | — | L | none |
| G-DOC-12 | Un pánico en un comando deja su mensaje en el log del directorio de datos y la ventana muestra el texto con la ruta del log | — | S | none |
| G-GEO-15 | La shell muestra por entidad seleccionada cerrado o hueco en mm, auto-intersecciones con coordenada y par de segmentos, y degenerados, iguales a `cam-cli check` | — | S | none |
| G-JOB-15 | Un documento con un toolpath publica tiempo total y distancia de viaje y de corte; el tiempo coincide con `seconds_for` dentro de 1 ms | `src-tauri/src/lib.rs:911-912` | M | none |
| G-JOB-17 | El texto de `cam_program` se muestra y coincide carácter a carácter con el archivo que escribe `cam_program_write` | `src-tauri/src/lib.rs:1344` | S | none |

### 5.3 El kernel sabe más de lo que el producto deja invocar

Siete gaps vivos —y tres retirados por S6, que se quedan a la vista— donde el motor, el tipo o el
lector ya tienen el dato y falta quien lo publique, lo invoque o lo transporte. Es el tema que más
engaña al leer `parcial` como «media función»: aquí no falta cálculo, falta superficie. Los tres
retirados son la prueba de que eso también se puede decidir en contra: el kernel sabe intersectar, unir
y restar, y el producto decidió no exponerlo.

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-DOC-03 | Un comando instala un documento sin capas ni toolpaths con stock de dimensiones positivas; `document_status` da `dirty: false`, `path: null`, `layerCount: 0` y `board_geometry` da `layers: []` con `bounds: null` | — | S | none |
| G-DOC-05 | Un clic sobre un contorno selecciona su capa y su entidad, la fila del browser queda seleccionada y un clic en vacío limpia; un test de `boardView` da el id esperado en una coordenada conocida y ninguno en el hueco | — | M | none |
| G-DOC-06 | Renombrar cambia `Layer.name` como paso de historial; un nombre repetido devuelve `DuplicateLayerName` sin escribir y un deshacer restaura el anterior | — | S | none |
| G-DOC-07 | Seleccionar una capa abre un formulario con `role`, `side`, `color` y `visible` leídos de `cam_context`; cada campo escribible tiene su comando y su test de rechazo | G-DOC-06 | M | none |
| G-DOC-11 | El host enlaza `cam-view` y `cam-sim` y publica la malla de la superficie simulada; con un documento de `fixtures/` da más de cero triángulos y `cam_output` deja de responder `NotAvailableInBuild` | `04` (stream de movimiento), G-DOC-02 | L | none |
| G-GEO-01 | **Retirado (S6):** intersectar formas es autoría geométrica y el visor no la lleva; el kernel sigue teniendo la operación. Criterio original: Existe un comando que intersecta dos contornos; vacío se informa como `Combined::Empty` sin guardar, y dos que se tocan en un punto se rechazan nombrando el punto | — | retirado (S6) | — |
| G-GEO-02 | **Retirado (S6):** la unión y la resta desde una superficie existen para editar geometría de autor. Criterio original: Desde la shell, unir dos contornos cerrados da una entidad y un paso de deshacer; restar deja las islas separadas; un contorno citado por un toolpath se rechaza nombrando el toolpath | — | retirado (S6) | — |
| G-GEO-03 | **Retirado (S6):** crear una capa vacía y elegir dónde dibujar es autoría; las capas nacen de la importación. Criterio original: Un comando crea una capa vacía con id, nombre, rol y lado y el documento sigue validando; dibujar con capa seleccionada va a **esa** capa y sin selección se niega nombrándola; ambos deshacibles en un paso | — | retirado (S6) | — |
| G-IMP-06 | El documento importado de `kicad-2l-simple/top` expone sus aperturas con tipo y medidas, sin las que no produjeron geometría, y `Document::validate` lo acepta | `cam-model` | cumplido (Tramo 1, O5) | 3 |
| G-JOB-16 | Simulación y `cam_program` parten del mismo `MoveStream`: cambiar un avance cambia el tiempo simulado y el texto emitido en la misma proporción | `crates/cam-ui/src/view3d/program.rs:9-17` | M | Task Size item 5 |

### 5.4 Geometría y herramienta: lo que el kernel no puede construir

Cuatro gaps vivos y siete retirados por S6. Los vivos no son de primitiva ni de comando —la autoría de
geometría salió del alcance— sino de la **ficha de herramienta** (G-GEO-07, G-GEO-08, G-GEO-09), que
cualquier toolpath necesita, y de la **rejilla** (G-GEO-13), que el visor sigue dibujando. Los siete
retirados conservan su línea: eran los más autocontenidos del set y siguen siendo la definición de lo
que se renunció.

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-GEO-04 | **Retirado (S6):** el eraser es una resta de geometría de autor. Criterio original: Arrastrar sobre una región quita exactamente el área barrida, conserva las islas que el trazo no toca y es un paso de deshacer; si vaciaría la entidad se rechaza nombrándola | — | retirado (S6) | — |
| G-GEO-05 | **Retirado (S6):** explotar una forma es cirugía de geometría de autor. Criterio original: Explotar una entidad de dos fronteras da dos entidades sin área común, cada una con la procedencia del original, en un paso de deshacer | — | retirado (S6) | — |
| G-GEO-06 | **Retirado (S6):** el buffer edita geometría de autor. Criterio original: Un contorno abierto se engrosa a región cerrada, el estilo de unión es parámetro con defecto explícito, y un offset que se colapsa se rechaza nombrando la causa | — | retirado (S6) | — |
| G-GEO-07 | `ToolShape` cubre los siete `ToolKind` o la generación rechaza nombrándolos; simular una ball-nose de 6 mm deja una semiesfera de 3 mm de radio y no un cilindro | — | M | 3 |
| G-GEO-08 | La ficha guarda `tol_min <= tol_max` y `tol_min >= 0`; una ventana invertida se rechaza con su frase y exportar e importar la reproduce | — | S | none |
| G-GEO-09 | La ficha guarda un destino de conjunto cerrado; cambiarlo no toca geometría ni avances; la biblioteca se agrupa u ordena por destino y una herramienta sin destino se informa, no cae en un valor por defecto | — | S | none |
| G-GEO-10 | **Retirado (S6):** insertar texto es crear geometría; el texto entra como contorno del CAD por SVG. Criterio original: Un texto con fuente, tamaño y ángulo produce contornos cerrados en mm; sin fuente disponible se rechaza nombrándola; el error de aproximación se reporta como el de `AddEllipse` | — | retirado (S6) | — |
| G-GEO-11 | **Retirado (S6):** inclinar es transformar geometría de autor. Criterio original: Un factor de inclinación por eje en `Transform`; aplicarlo a una selección con arcos devuelve el número de arcos perdidos; un factor no finito se rechaza antes de tocar nada | — | retirado (S6) | — |
| G-GEO-12 | **Retirado (S6):** fundir dos objetos es unir geometría de autor. Criterio original: Fusionar dos capas conserva la unión de entidades, no duplica ids y deja una capa; los toolpaths que citaban la capa consumida siguen resolviendo o la fusión se rechaza nombrándolos | — | retirado (S6) | — |
| G-GEO-13 | El paso de rejilla es un número por eje que el snap respeta; cero desactiva esa clase y el chip lo dice; con el enlace activo, teclear X copia Y | — | S | none |
| G-GEO-14 | **Retirado (S6):** simplificar edita geometría de autor. Criterio original: Existe un comando de simplificación con tolerancia en milímetros alcanzable desde la shell, y una que cambie el área más que la tolerancia se rechaza | — | retirado (S6) | — |

### 5.5 El lector de fabricación no cubre el dialecto que el mundo escribe

Nueve gaps, y siete de ellos tienen ya el número medido: son artefactos concretos del corpus que cambian de
`status`. El Tramo 1 cumplió seis en las olas O3–O6 y el séptimo —`G-IMP-05`— al componer el kernel las dos
capas internas, así que quedan vivos `G-IMP-01`, `G-IMP-04` y `G-IMP-07`, con el motivo de cada uno debajo
de la tabla.

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-IMP-01 | Un archivo que declara `%ADD10P,…*%` y sólo hace flashes importa (`parsed`), no aparece en `warnings` y su `contour_area_mm2` cae dentro de 1e-3 relativo del de FlatCAM | — | S | 3 |
| G-IMP-02 | Un comando acepta `drill.drl` suelto y produce una capa `drill` con 3 herramientas y 88 agujeros, y `mask-top.gbr` suelto produce 126 contornos con rol `mask`/`top` | — | cumplido (Tramo 1, O3) | 3 |
| G-IMP-03 | `kicad-4l-pours/top` y `kicad-large-pours/bottom` dejan de estar `refused` y su área queda dentro de 1e-3 relativo de la que FlatCAM mide | — | cumplido (Tramo 1, O6) | 3 |
| G-IMP-04 | Los 16 artefactos pasan a `parsed` y las 25 capas Gerber que ya lo estaban no mueven un solo `points` | núcleo booleano (`cam-geom/src/boolean.rs`) | L | 3 |
| G-IMP-05 | `import_folder` sobre `kicad-4l-pours` produce una capa por artefacto con rol propio para `inner1` e `inner2` y `unrecognized` vacío | `LayerRole` (`cam-model/src/lib.rs:177`) | cumplido (Tramo 1, O5 y O6) | 3 |
| G-IMP-07 | Un Gerber de taladro importa con el mismo número de agujeros que su Excellon equivalente, o se rechaza nombrando el constructo —nunca «reconocido pero sin geometría» | G-IMP-02 | M | 6 |
| G-IMP-08 | Los cinco dialectos importan sin error de línea y sin `Skipped`; uno de ellos con geometría idéntica a la de FlatCAM (ε 1e-3) | — | cumplido (Tramo 1, O3) | 3 |
| G-IMP-09 | Un archivo sin cabecera con `T01C0.8` en el cuerpo importa 1 herramienta y sus agujeros, y un `R3` produce los 3 agujeros declarados en las posiciones del archivo | — | cumplido (Tramo 1, O4) | 6 |
| G-IMP-10 | Un archivo `INCH,LZ` con coordenadas enteras importa con la misma caja de taladro (mm, 4 decimales) que FlatCAM, sin mover ningún agujero | `cam-excellon` | cumplido (Tramo 1, O4) | 3 |

**Los tres que siguen vivos, y por qué.** `G-IMP-01` conserva abierto su tercer inciso: el artefacto del que
depende —un Gerber que declare `%ADD10P,…*%` y sólo haga flashes con `D10`— **no existe en el repositorio**,
y `fixtures/baseline/*.json` no mide ninguna apertura `P`, así que la comparación ε 1e-3 no tiene contra qué
hacerse; la primera mitad del criterio sí está cumplida (`parsed`, sin aviso) y lo que falta es el archivo,
no el lector (L5 de `odd/tasks/141-tramo1-importacion.md`). `G-IMP-04` va **10 de 16**: el corpus pasó de 38
a **48 de 54** artefactos `parsed` y ninguna de las capas que ya parseaban movió un punto
(`scripts/parity/README.md:208`); las seis negativas que quedan —`substitute-altium/{bottom,inner1,inner2}`,
`substitute-eagle/silk-bottom` y `substitute-easyeda/{bottom,top}`— son medidas y con nombre (L16): cuatro
llevan vértices de grado 3 y el reintento declina por diseño esos grafos, una de ellas tiene además su par
de extremos colgantes más cercano a 1,575 mm, y las otras dos fallan la banda de coincidencia por 43 pm y
0,83 nm —ensancharla a 3 es lo que la ficha 122 midió y rechazó—. `G-IMP-07` no se empezó: su dependencia
declarada, `G-IMP-02`, ya está cumplida, así que lo que resta no es la entrada sino la entrega —un Gerber
cuyo `%TF.FileFunction` dice taladro sigue yendo al lector Excellon y se pierde (DIV-IMP-3)—.

**`G-IMP-05` se retiró con la corrida delante, no con la instrucción.**
`cargo test -p cam-import --test folder a_four_layer_corpus_folder_leaves_no_fabrication_artefact_unrecognized
-- --nocapture` importa `fixtures/corpus/kicad-4l-pours` y la prueba imprime las diez capas del tablero:
`copper_inner1` (`CopperInner1`, `Both`, 840 entidades) y `copper_inner2` (`CopperInner2`, `Both`, 838)
están entre ellas, `unrecognized` queda en `["parity.json", "provenance.json"]` —los dos metadatos del
board, que no son capas— y `warnings` sale vacío. Antes del Tramo 1 el kernel rechazaba esas dos capas, así
que el criterio no podía sostenerse; hoy lo sostiene la corrida.

### 5.6 El programa emitido no es el que el documento describe

Dieciséis gaps. Es el tema más grande del set y el que concentra el dominio más lejano (`04`): casi todos
son parámetros que existen en FlatCAM y no tienen campo, bloque o llamador en Camcraft.

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-JOB-01 | Con dos contornos separados y el optimizador activo, el segundo rápido sale más corto que en orden documental, los moves no cambian y dos corridas dan el mismo `MoveStream` | `cam-ops` isolation/ncc/cutout | M | Task Size item 3 |
| G-JOB-02 | Aislar con `cut_depth` 0,6 mm y `pass_depth` 0,2 mm produce tres bajadas a -0,2/-0,4/-0,6 por contorno y el triple de moves cortantes | `crates/cam-model/src/lib.rs:513-548` | M | Task Size item 3 |
| G-JOB-03 | Toolpaths T1, T2 y T1 emiten un solo `TOOLCHANGE` (el del paso de T1 a T2) y los dos de T1 caen en un único bloque de herramienta | `src-tauri/src/program.rs:148-160` | M | Task Size item 3 |
| G-JOB-04 | Un `safe_z` de 2 mm produce `Z2.000` en todos los rápidos y retracts y el valor por defecto sigue siendo 5,0 mm | `crates/cam-model/src/lib.rs:169` | S | Task Size item 3 |
| G-JOB-05 | Con plunge en rápido el bloque emite `G0`, con avance `G1[F]`, y el resto del programa es idéntico | `crates/cam-move/src/lib.rs:57-120` | M | Task Size item 3 |
| G-JOB-06 | Un `dwell` de 1 s emite `G4 P1` entre el arranque y el primer movimiento, y el recuento de bloques crece en uno | `crates/cam-post/src/lib.rs:192-213` | S | Task Size item 3 |
| G-JOB-07 | Un `end_xy` de (10, 10) y `end_z` de 2 mm producen un último rápido a esa posición antes del `FOOTER` (`crates/cam-post/src/lib.rs:219`) | `crates/cam-move/src/lib.rs:227-234` | S | Task Size item 3 |
| G-JOB-08 | Un `extracut_length` de 0,1 mm alarga el primer tramo cortante en 0,1 mm, el punto de cierre sigue existiendo y los moves no bajan | `crates/cam-ops/src/params.rs:93` | S | Task Size item 3 |
| G-JOB-09 | Un mouse-bite de ⌀0,4 mm y paso 1,0 mm produce max(2, round(span/1,0)) taladros y cada plunge lleva el diámetro pedido | `crates/cam-ops/src/follow.rs:182` | S | Task Size item 3 |
| G-JOB-10 | Con `contour` activo el programa añade un contorno del límite despejado; con `connect` bajan los retracts entre islas y ningún move cortante cambia | `crates/cam-model/src/lib.rs:538-541` | S | Task Size item 3 |
| G-JOB-11 | Un segundo pase de rest no repite ningún move ya cubierto y su `path_mm` es menor que el del primero | `crates/cam-ops/src/ncc.rs:349` | L | Task Size item 3 |
| G-JOB-12 | Con ángulo incluido y punta declarados, el aislamiento de ancho 0,3 mm baja a la profundidad de `vbit_isolation_depth_mm` y no al diámetro nominal | `crates/cam-app/src/generate.rs:309` | S | Task Size item 3 |
| G-JOB-13 | Un slot del documento produce un taladro en su punto medio o una trayectoria de su longitud, según el modo, sin rechazo | `crates/cam-app/src/generate.rs:547` | M | Task Size item 3 |
| G-JOB-14 | Un `Panelize` de 2×2 con separación 2 mm emite cuatro copias del contorno y el recuento de moves es exactamente el cuádruple | `crates/cam-app/src/generate.rs:427` | L | Task Size item 3 |
| G-JOB-19 | Un husillo declarado CCW emite `M4 [S]` en la cabecera y CW emite `M3 [S]`; el resto del programa no cambia | `crates/cam-post/posts/grbl.pp:22` | S | Task Size item 3 |
| G-JOB-20 | Con `direction: Conventional` cada contorno del relleno de NCC sale con el sentido inverso al de `Climb` y el resto de moves y de bloques del programa no cambia; hoy los dos valores producen el mismo `MoveStream` (`crates/cam-move/src/lib.rs:227`) | `crates/cam-app/src/ncc.rs:150-160` | S | Task Size item 3 |

### 5.7 Lo que se exporta no coincide con lo que la doc anuncia, o no alcanza la ventana

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-EXP-02 | El diálogo escribe `out.dxf` y `cam-cli export --format dxf` sobre el mismo `.cmc` produce los mismos bytes; un documento que el formato no lleva no escribe archivo y nombra el motivo | — | M | 5 (añade una dependencia al binario entregado) |
| G-EXP-03 | Guardar la vista produce un archivo que se abre fuera y cuyo encuadre coincide con la pantalla en el momento de guardar | T1 (visor) | S | 5 (añade una dependencia al binario entregado) |
| G-EXP-04 | Imprimir a PDF un documento con dos objetos da un PDF de dos páginas cuya geometría coincide con los bounds dentro de 0,1 mm | — | M | 5 (añade una dependencia al binario entregado) |
| G-EXP-05 | Un `.pp` copiado al directorio de datos aparece en el selector sin escribir su ruta, se valida con `parse_post` antes de usarse y uno inválido se rechaza sin cambiar el post vigente | — | M | 2 (superficie de seguridad) |
| G-EXP-14 | Exportar a Gerber un documento con tres aperturas y doce flashes escribe tres `%ADD` y doce `D03`, y sus regiones imageadas coinciden con el original dentro de 1e-3 mm | T2 (modelo de importación) | L | none |

### 5.8 Automatizar sin ratón

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-EXP-06 | La ventana ejecuta un `.cam` sobre el documento abierto y muestra el mismo reporte y el mismo `line L:C` que `cam-cli script` | — | M | 1 (escribe datos del usuario) |
| G-EXP-07 | `cam-cli script` acepta un parámetro nombrado que el script lee, y una referencia no provista falla con código 2 nombrándolo | — | S | none |
| G-EXP-08 | Un script repite un bloque por cada fila de un archivo, el reporte nombra la iteración y el documento resultante iguala N invocaciones equivalentes | — | M | none |
| G-EXP-09 | **Retirado (S6):** editar geometría desde un guion es autoría y el visor no la lleva en ninguna superficie; su fundamento era la superficie que `G-GEO-02` ya no construye. Criterio original: Un script aplica offset y join sobre una capa y el documento guardado difiere del inicial sólo en esa capa, según `validate` e `inspect` | — | retirado (S6) | — |
| G-EXP-10 | Un solo `cam-cli script` ejecuta import, isolate y export y termina con el código del primer subcomando que falla, sin escribir el documento | — | M | none |

### 5.9 La configuración del escritorio no sobrevive ni viaja

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-DOC-01 | Cerrar y relanzar restaura tamaño, posición y tema; el archivo de preferencias lleva etiqueta de versión y un `version: 99` hace que `get_settings` responda el código de versión | — | S | 1 |
| G-DOC-08 | Los ajustes declaran `gridX`, `gridY`, `snapMax` y `workspace`; con `gridX: 0.5` la rejilla menor mide 0,5 mm, con `snapMax: 0.05` un punto a 0,03 mm se ajusta y uno a 0,07 mm no, y con `workspace: "A4"` se dibuja la página | G-DOC-01 | M | none |
| G-DOC-09 | Con `units: "in"` y `unitsPrecision: 3` el HUD y la barra muestran pulgadas mientras `board_geometry` sigue en milímetros, y un valor fuera de `mm`/`in` se rechaza con código propio | G-DOC-01 | M | none |
| G-DOC-13 | Con `language: "es"` el estado vacío, el HUD y la barra salen en español, y un catálogo ausente deja la interfaz en inglés sin error | G-DOC-01 | M | none |
| G-EXP-11 | Tras reiniciar, el diálogo de programa trae puestos el último diámetro, avance, plunge y husillo usados, y el valor escrito es el que `settings.json` guarda | — | S | 1 (escribe datos del usuario) |
| G-EXP-12 | Exportar las preferencias y reimportarlas en una instalación nueva reproduce los mismos valores sin editar JSON, y un archivo inválido se rechaza sin cambiar los vigentes | — | S | 1 (escribe datos del usuario) |
| G-EXP-13 | Arrancar el host con un directorio de datos alternativo escribe allí `settings.json`, `recents.json` y `tools.sqlite` y ninguno en el directorio por defecto | — | S | none |

### 5.10 Ninguna cifra del baseline se compara sola

| ID | Criterio verificable en una línea | Depende de | Tamaño | Riesgo |
|---|---|---|---|---|
| G-JOB-18 | Los seis boards del corpus comparan `moves`, `cut_moves`, `travel_moves` y `path_mm` de aislamiento y taladrado contra `fixtures/baseline/*.json`, y una divergencia nombra board, operación y métrica | `fixtures/baseline`, `scripts/baseline/flatcam_measure.py` | M | Task Size item 6 |

Es el único gap del set cuya ausencia debilita a todos los demás: los conteos de `04` están medidos y
comprometidos, y nada los compara en la suite (§8).

### 5.11 Cadenas de dependencia entre dominios

Las dependencias declaradas dentro de un mismo documento son la mayoría; estas cruzan de un dominio a
otro y por eso importan al ordenar el trabajo:

- **`G-DOC-11` ← dominio `04` y `G-DOC-02`.** La vista 3D del trabajo en la ventana del producto necesita
  el `MoveStream` que produce el dominio de toolpaths y el trabajo sin bloquear de `01`. Es la cadena
  más larga del set.
- **`G-DOC-01` → `G-DOC-08`, `G-DOC-09`, `G-DOC-13`.** Tres gaps de `01` esperan a que el archivo de
  preferencias tenga versión y migración: la rejilla, las unidades y el idioma no tienen dónde
  persistir hasta entonces.
- **`G-GEO-01` → `G-GEO-02` → `G-GEO-04`, `G-GEO-12` (retirada entera).** La cadena de la tabla de
  comandos de geometría —sin la intersección no hay unión ni resta en una superficie, y sin la resta no
  hay eraser ni fusión de capas— queda retirada por S6: los cinco gaps siguen en §5.3 y §5.4 con su id y
  su criterio, y ninguno se programa. Es la cadena que más trabajo saca del roadmap: cinco gaps y una
  tabla de comandos que ya no hay que construir.
- **`G-GEO-02` (retirado) → `G-EXP-09` (retirado, dominio `05`).** El lenguaje de script no podía editar
  geometría «mientras la superficie de geometría no exista», y esa superficie se renunció. En T13b `05`
  respondió la única pregunta que quedaba abierta: si el guion debe poder editar geometría de autor no es
  un tema de automatización, es la autoría otra vez, así que C-EXP-25 pasó a `fuera-de-alcance` y su gap
  a `retirado (S6)`. Ya no queda en el set ninguna dependencia que apunte a un gap retirado: la cadena
  entera —`G-GEO-01` → `G-GEO-02` → `G-GEO-04`, `G-GEO-12`, y de ahí a `G-EXP-09`— está renunciada y
  ninguna de sus piezas se programa.
- **`G-IMP-02` → `G-IMP-07`.** El taladro Gerber no tenía a quién entregarse mientras no hubiera entrada
  documental para un archivo suelto; `G-IMP-02` está cumplido (Tramo 1), así que la cadena ya no la bloquea
  la entrada y queda sólo la entrega (DIV-IMP-3).
- **`G-IMP-06` → `G-EXP-14` (dominio `05`).** El Gerber de salida con aperturas y flashes depende de que
  el modelo de importación transporte la tabla de aperturas; `G-IMP-06` está cumplido (Tramo 1, O5), así
  que la dependencia está satisfecha y `G-EXP-14` sigue vivo por su propio trabajo.
- **`G-EXP-03` ← T1 (visor).** Exportar la vista a SVG o PNG depende del visor del dominio `01`.
- **`G-JOB-16` ↔ `G-DOC-11`.** Son las dos mitades del mismo cable: simular el programa que el emisor
  escribiría es la precondición de publicar esa simulación en la ventana.
- **`G-DOC-04` es el único gap del autoguardado.** `C-EXP-03` (`05`) apunta a él; el antiguo `G-EXP-01`
  era su subconjunto estricto y dejó de contarse en T11 (§7, C-4).

## 6. Divergencias doc↔código

Las divergencias que los cinco documentos reportan, en una sola tabla y con un id estable. La
clasificación sigue una sola regla: **qué lado hay que corregir**.

- `doc-desfasada` — el documento se quedó atrás: deriva de número de línea, símbolo renombrado,
  subconjunto declarado de menos, o una decisión del código que la página no recoge.
- `codigo-incumple-garantia` — una garantía que el producto promete (en `docs/`, en la ayuda de la CLI o
  en el contrato escrito del propio módulo) y el código no cumple.
- `doc-contra-doc` — dos documentos del repositorio afirman cosas distintas del mismo hecho.
- `codigo-contra-codigo` — dos sitios del código se contradicen: un comentario contra su módulo, un
  módulo contra su consumidor.

| ID | Documento que lo afirma (cita) | Código que lo contradice (cita) | Tipo | Gap asignado |
|---|---|---|---|---|
| DIV-DOC-1 | `docs/features/document-workspace/data.md:43` (y el comentario del módulo, `src-tauri/crates/cam-store/src/document.rs:17-19`): los extras se cargan y «se reescribe byte a byte» | `src-tauri/crates/cam-store/src/document.rs:171` descarta los extras al cargar; `:156` los escribe con un mapa vacío | codigo-incumple-garantia | G-DOC-10 |
| DIV-DOC-2 | `docs/architecture/c4-containers.md:55`: el shell egui es «heredado, deprecated, no recibe trabajo nuevo» | `docs/features/simulation-preview/README.md` y `docs/planning/GAPS_CAMCRAFT.md:398` tratan `cam-ui` como la interfaz con el preview 3D; el código no decide: `src-tauri/crates/cam-ui/src/view3d/mod.rs:199` y `src-tauri/src/lib.rs:901` | doc-contra-doc | ninguno propio; decide el estado de C-DOC-29 y C-DOC-34, que cerraría G-DOC-11 |
| DIV-DOC-3a | `docs/features/document-workspace/states.md:113` cita `src-tauri/src/lib.rs:2213-2248` para la lista de comandos | La lista empieza hoy en `src-tauri/src/lib.rs:2311` | doc-desfasada | ninguno |
| DIV-DOC-3b | `docs/features/document-workspace/states.md:92` cita `src-tauri/src/lib.rs:1220-1227` para `layer_set_visible` | Hoy es `src-tauri/src/lib.rs:1303` | doc-desfasada | ninguno |
| DIV-DOC-3c | `docs/features/document-workspace/README.md:48` cita `workbench.svelte.ts:285` para `clearProject` | Hoy es `src/lib/components/workbench/workbench.svelte.ts:297` | doc-desfasada | ninguno |
| DIV-DOC-4 | El filtro del diálogo del shell egui es `c2d` (`src-tauri/crates/cam-desktop/src/main.rs:287`) | El contenedor es `.cmc` y esa misma interfaz lo llama `.cmc` (`src-tauri/crates/cam-ui/src/shell/mod.rs:658`) | codigo-contra-codigo | ninguno (afecta al shell heredado) |
| DIV-IMP-1 | `odd/reports/flatcam-baseline.md:35` (dos rechazos compartidos) y `:98` (seis `timeout`) | `scripts/parity/README.md:208`: los goldens re-pinados no dejan rechazo compartido ni timeout | doc-contra-doc | ninguno; se resuelve repinando el informe |
| DIV-IMP-2 | `docs/features/board-import/data.md:67` y `docs/features/board-import/README.md:83-92` describían los roles y el detector sin decir que el cobre interno se contaba `unrecognized` | **Resuelta (Tramo 1):** desde la ola O5 `inner1`/`inner2` tienen rol propio por nombre y por `%TF.FileFunction` y `docs/features/board-import/README.md:98-100` lo recoge; el kernel compone ya las dos capas, y lo único que sigue sin rol es una capa interna más allá de la segunda, donde el código devuelve `None` (`cam-import/src/folder.rs:709`) | doc-desfasada (resuelta) | G-IMP-05, cumplido |
| DIV-IMP-3 | `docs/features/board-import/README.md:86-89`: `%TF.FileFunction … plated/drill` mapea al rol de taladro | `cam-import/src/folder.rs:581-587,637` decide el lector por rol, así que ese Gerber se entrega al lector Excellon y se pierde | codigo-incumple-garantia | G-IMP-07 |
| DIV-IMP-4 | `docs/features/board-import/README.md:67` llama al lector «dialecto KiCad de RS-274X» | 48 de los 54 artefactos parsean, incluidos 22 de los 28 de los tableros sustitutos (Altium, Eagle y EasyEDA) | doc-desfasada (subconjunto declarado de menos) | ninguno |
| DIV-GEO-D1 | `docs/features/cam-authoring/flows.md:137`: los «cuatro comandos `geometry_*`» no tienen consumidor | `src-tauri/src/lib.rs:2329` registra seis, y dos no aparecen en el documento | doc-desfasada | ninguno |
| DIV-GEO-D2 | `docs/features/cam-authoring/README.md:12` documenta la autoría como la SPA de Tauri | La edición vive en `cam-ui`, que el host no depende (`src-tauri/crates/cam-desktop/Cargo.toml`, `src-tauri/Cargo.toml:20`) | doc-desfasada (omisión de superficie) | ninguno |
| DIV-GEO-D3 | `docs/features/cam-authoring/flows.md:140`: el camino de la persona es «el dibujo y el borrado por comando interno» | En la SPA no hay dibujo ni borrado invocable; en `cam-ui` hay nueve gestos y siete comandos (`cam-ui/src/actions/mod.rs:98`) | doc-desfasada | ninguno |
| DIV-GEO-D4 | `docs/features/tool-library/README.md:161`: los campos de *Cutting data* son de sólo lectura | `cam-ui/src/tool_library/form.rs:46` los edita y `cam-ui/src/tool_library/dialog.rs:1123` los escribe con `save_tool` | doc-desfasada | ninguno (C-GEO-32 queda `divergente` por esto, sin gap) |
| DIV-GEO-D5 | `docs/features/tool-library/README.md:210`: borrar una herramienta «ningún comando lo expone» | Cierto para el IPC; `cam-store/src/tool_edit.rs:265` la borra y `cam-ui/src/tool_library/shell.rs:100` la llama | doc-desfasada | ninguno (C-GEO-31 queda `divergente` por esto, sin gap) |
| DIV-JOB-1 | La tarjeta de herramienta promete una línea de tiempo estimado (`crates/cam-ui/src/chrome/ribbon.rs:295-300`) | La función termina sin dibujarla (`crates/cam-ui/src/chrome/ribbon.rs:428-431`: sólo `add_space` y `return`) | codigo-incumple-garantia | sin gap propio; C-JOB-24 está `divergente` por esta causa y lo toca G-JOB-15 |
| DIV-JOB-2 | `crates/cam-sim/src/lib.rs:5-7`: la entrada es el `MoveStream` que el emisor correría | El único productor es el preview, que fija avances y husillo constantes (`crates/cam-ui/src/view3d/program.rs:9-11`, `:17`) | codigo-contra-codigo | G-JOB-16 |
| DIV-JOB-3 | `src-tauri/src/lib.rs:889-890`: el build de escritorio no enlaza `cam-post` | `src-tauri/Cargo.toml:32` lo enlaza y de ahí sale `cam_program_write` | codigo-contra-codigo | ninguno |
| DIV-JOB-4 | `src-tauri/src/lib.rs:912`: `cam_output` publica el export como no disponible en el build | `src-tauri/src/lib.rs:1330-1339`: el comando de export escribe el archivo | codigo-contra-codigo | ninguno propio; lo citan G-JOB-15 y G-DOC-11 |
| DIV-JOB-5 | `crates/cam-model/src/lib.rs:538-541` documenta `connect` y `contour` como comportamiento y `crates/cam-ui/src/shell/panels.rs:561-562` los ofrece como casillas | `crates/cam-app/src/ncc.rs:131-193` no lee ninguno de los dos: no cambian un solo move | codigo-incumple-garantia | G-JOB-10 |
| DIV-JOB-6 | `crates/cam-model/src/lib.rs:544-545` declara `NonCopperClearParams.direction` y `crates/cam-ui/src/shell/panels.rs:575` lo edita | `crates/cam-app/src/ncc.rs:150-160` no lo usa; el relleno no orienta contornos | codigo-incumple-garantia | G-JOB-20 |
| DIV-EXP-1 | `docs/api/cli.md` §`export` y `docs/features/export-interchange/README.md` (Open questions) dicen «dxf or svg» | `cam-cli/src/commands/export.rs:27`, `:50` frente a `cam-export/src/lib.rs:72`: el parser acepta los cuatro y los cuatro escriben archivo | doc-desfasada | ninguno por el texto; C-EXP-05 y C-EXP-07 están `divergente` por esto |
| DIV-EXP-2 | `src-tauri/src/lib.rs:888` y `docs/api/tauri-ipc.md:160` afirman que el build «does not even link cam-export or cam-post» | `src-tauri/Cargo.toml:32` enlaza `cam-post` y `src-tauri/src/program.rs:121` lo usa | doc-desfasada | ninguno |
| DIV-EXP-3 | `docs/architecture/c4-context.md:73` presenta Gerber/Excellon/DXF/SVG como salida del producto sin decir por qué interfaz | `src-tauri/Cargo.toml:28-36` no enlaza `cam-export`; sólo lo alcanza `cam-cli/Cargo.toml:17` | doc-desfasada | G-EXP-02 |
| DIV-EXP-4 | `docs/architecture/c4-containers.md:54` enumera los comandos de `cam-cli` y omite `isolate` y `ncc` | `cam-cli/src/lib.rs:262`, `:263` los despacha | doc-desfasada | ninguno |
| DIV-EXP-5 | `src/lib/ds/theme.ts:8` cita `src-tauri/src/lib.rs:274-342` como ubicación de `get_settings`/`update_settings` | Ese rango es `cam_context`/`board_geometry`; las implementaciones están en `src-tauri/src/lib.rs:1100`, `:1108` | doc-desfasada | ninguno |
| DIV-EXP-6 | El doc de módulo de `cam-cli` promete un código de salida `7` (`cam-cli/src/lib.rs:129-130`) | Ningún constructor lo produce | doc-desfasada (o `codigo-contra-codigo` si el código 7 debía existir; `05` no decide) | ya registrado en `docs/api/cli.md#open-questions` |
| DIV-EXP-7 | El `--help` de `parts` anuncia flags (`cam-cli/src/lib.rs:129-130`) | Su parser no los acepta (`cam-cli/src/pieces.rs:59-87`) | codigo-incumple-garantia | ya registrado en `docs/api/cli.md#open-questions` |

**Las seis filas `codigo-incumple-garantia` son las que tienen consecuencia de producto**, y conviene
decirlo sin adorno:

- **DIV-DOC-1** — abrir y guardar un `.cmc` borra las entradas que este build no interpreta. Es pérdida
  de datos del usuario en el camino que usa la aplicación, no una errata del documento. Su gap
  (G-DOC-10) guarda el criterio; el arreglo pide ficha propia (L3 de `odd/tasks/138-flatcam-parity.md`).
- **DIV-IMP-3** — un archivo de taladro en Gerber se detecta como taladro y se descarta, así que un
  tablero llega a la máquina con agujeros de menos o con una capa menos. El gap es G-IMP-07.
- **DIV-JOB-5** y **DIV-JOB-6** — dos parámetros de NCC que la interfaz ofrece y ningún move refleja. El
  operador cree haber pedido un contorno, una conexión o una dirección que no existen; G-JOB-10 cubre
  `connect` y `contour`, y G-JOB-20 cubre `direction`, que hasta T11 no tenía gap en ninguno de los cinco
  documentos.
- **DIV-JOB-1** — la tarjeta de herramienta promete un tiempo estimado que no se dibuja.
- **DIV-EXP-7** — la ayuda de un subcomando anuncia flags que su parser rechaza.

De las seis, cinco tienen la promesa en `docs/`, en la ayuda de la CLI o en la propia UI —DIV-DOC-1,
DIV-IMP-3, DIV-EXP-7 y DIV-JOB-5/6, que el operador ve como casillas— y una sólo en un comentario del
código (DIV-JOB-1). Las 22 restantes no son garantías incumplidas: son deriva de documento, omisión de
superficie, o dos páginas o dos módulos que se contradicen sin una promesa al usuario de por medio.

## 7. Colisiones

Ocho sitios donde dos documentos del set clasifican lo mismo de forma distinta o se solapan. En cada uno
se registran las dos lecturas y cuál sostiene la evidencia.

**C-1 — `divergente` con dos sentidos.** `01` define el token como «los documentos de Camcraft dicen una
cosa y el código otra» (`docs/planning/flatcam-parity/01-documento-y-espacio.md:49`); `02` lo usa además
para la divergencia **deliberada** de comportamiento frente a FlatCAM. Reparto medido por las notas de
cada fila: 8 filas son doc↔código (C-IMP-24, C-GEO-31, C-GEO-32, C-GEO-41, C-JOB-24, C-EXP-01, C-EXP-05,
C-EXP-07) y 2 son deliberadas (C-IMP-20 §5.2 y C-IMP-37 §5.3). La evidencia está en la
columna `Nota` de
cada fila: las dos deliberadas remiten a las secciones de divergencia deliberada de `02`, no a su §3. El
contador «divergente 10» de §3 mezcla las dos cosas y no debe leerse como diez defectos. **Actualizado
(Tramo 1):** C-IMP-35 pasó a `paridad` al cumplirse G-IMP-10, así que la tercera deliberada ya no está en
el contador. **resuelto (T11):**
§2 gana un párrafo que define los dos sentidos y asigna las filas a cada uno; ninguna fila se reclasificó
por esta colisión.

**C-2 — `fuera-de-alcance` con dos sentidos, y seis filas que nadie cuenta.** Entonces (9 filas) cuatro eran rechazo
deliberado (C-DOC-07, C-DOC-11 y C-DOC-19 por decisión, C-EXP-20 por D1) y cinco eran **delegación** a otro
documento («ficha 03», «ficha 05», «`04`», «T1»…). Antes de T11 eran diez delegaciones y seis apuntaban a
un documento sin la fila correspondiente:

| Fila delegada | Delegaba a | Fila equivalente en el dueño | Resolución (T11) |
|---|---|---|---|
| C-IMP-27 (editor de aperturas, trazos, pads y regiones del Gerber) | ficha 03 | no existía: `03` no tiene fila de edición de aperturas | (b) token a `ausente` en `02`: el modelo no tiene objeto Gerber y la tabla de aperturas se descarta al importar |
| C-IMP-43 (cargar la base de herramientas por diámetro al importar, `autoload_db`) | ficha 03 | no existía: `03` no tiene fila de carga al importar | (b) token a `ausente` en `02`: el import no consulta `tools.sqlite`; la biblioteca es de `03` y se ata al generar |
| C-IMP-44 (editor Excellon: diámetros, arrays, copias, resize) | ficha 03 | no existía: `03` no menciona el editor Excellon | (b) token a `ausente` en `02`: ningún `Command` edita el diámetro de un agujero |
| C-GEO-14 (rellenar una región con la herramienta, `paint` de autoría) | `04` | no existía: `04` no tenía fila de `Paint`, sólo la rechazaba por nombre en §3 | (a) fila nueva **C-JOB-32** en `04`, `ausente`, con la cita del rechazo en `crates/cam-app/src/generate.rs:423-426` |
| C-JOB-30 (sellar pasta de soldar) | T2 | no existía: `02` no tiene fila de pasta ni de stencil | (b) token a `ausente` en el propio `04`: `Paint` es de máscara y no hay rol ni operación de pasta; la capacidad es de operaciones, no de importación |
| C-JOB-31 (abrir un G-code existente como job) | T5 | no existía: `05` no tiene fila de lectura de G-code | (b) token a `ausente` en el propio `04`: el único parser del árbol lee el dialecto `.pp` |

Una séptima, C-IMP-46 (generar el G-code de taladrado), sólo tiene cobertura indirecta en `04` (C-JOB-16
y C-JOB-17). **resuelto (T11):** las seis capacidades se cuentan ya en un documento del set —una como
fila nueva en `04` y cinco en el documento donde el código las sitúa—, así que la unión de los cinco
registros cubre todas las capacidades documentadas de FlatCAM que este set compara. Las cinco
delegaciones que quedan (C-IMP-28 y C-IMP-45 a `05`, C-IMP-46 a `04`, C-GEO-14 a C-JOB-32 y C-EXP-32 a
`01`) tienen todas fila en su dueño. Queda abierto para el humano el otro sentido del token —rechazo
frente a propiedad de otro—, que C-5 vuelve a mostrar.

**Actualizado (S6):** la renuncia de autoría añade un tercer motivo al token —la decisión de
producto, que no es D1 ni `GAPS_CAMCRAFT.md`— y cambia la proporción: de las 9 filas que tenía entonces
se pasó a 28, de las cuales 5 son delegaciones y 23 rechazos (4 por D1 o decisión previa y 19 por S6). El
token sigue sin separar los sentidos; lo que sí queda escrito, fila a fila, es la razón de cada rechazo.

**C-3 — El `.cmc` conserva o borra los extras, según qué página se lea.** `01` §3.7.1 lo declara pérdida
de datos con la cita del camino de producción —`src-tauri/crates/cam-store/src/document.rs:171` al
cargar y `src-tauri/crates/cam-store/src/document.rs:156` al guardar— y `05` §3.5 afirma que el
contenedor conserva «byte a byte las entradas que el build no interpreta» citando
`cam-store/src/document.rs:24`, que es la declaración del campo `DocumentFile.extras`. La evidencia
sostiene a `01`: el host usa las funciones libres `load_document` y `save_document`, que descartan y
escriben vacío, y `save_document` construye `extras: BTreeMap::new()` en la línea que `05` cita como
prueba de paridad (C-EXP-01). Las dos filas del registro decían `paridad`
(C-DOC-15 y C-EXP-01) y las dos son defendibles como «el documento vuelve con sus capas y toolpaths»;
lo que la matriz no puede esconder es que el token no ve la pérdida. Queda como defecto abierto con gap
(G-DOC-10) y ficha propia pendiente. **resuelto (T11):** `05` corrige su §3.5 y C-EXP-01 pasa de `paridad`
a `divergente` (DIV-DOC-1, gap G-DOC-10); `01` no se toca. La pérdida de datos sigue siendo el defecto que
era, con su ficha propia (L3).

**C-4 — El autoguardado está contado dos veces.** C-DOC-20 (`ausente`, gap G-DOC-04) y C-EXP-03
(`ausente`, entonces con gap G-EXP-01) son la misma capacidad de FlatCAM, declarada en los mismos
documentos de origen
(`flatcam:docs/features/project-io/states.md:42`, `flatcam:docs/features/project-io/flows.md:53`).
G-EXP-01 es un subconjunto estricto de G-DOC-04, que además cubre el aviso antes de descartar. La
evidencia sostiene a `01` como
dueño; el roadmap no debería programar los dos. **resuelto (T11):** `05` retiró `G-EXP-01` de su registro y
su C-EXP-03 apunta a `G-DOC-04`; el índice de §5.1 queda con un solo gap para el autoguardado.

**C-5 — El idioma es un gap en `01` y está fuera de alcance en `05`.** C-DOC-05 lo marca `ausente` con
gap (G-DOC-13); C-EXP-32 lo marca `fuera-de-alcance` remitiendo a T1 por la misma capacidad de FlatCAM
(`flatcam:docs/operations/config.md:110-133`). Las dos lecturas son compatibles —`05` declara que no
es su dominio—,
pero el token `fuera-de-alcance` de C-EXP-32 no significa «rechazado» sino «propiedad de otro»: es la
misma ambigüedad de C-2. La evidencia sostiene a `01` como dueño y a G-DOC-13 como el gap. **Sin cambio
en T11:** el dueño y el gap siguen siendo ésos y no hay fila que falte; el sentido de propiedad del token
queda abierto para el humano.

**C-6 — «Exportar desde la ventana» es `ausente` y `paridad` a la vez.** C-EXP-04, C-EXP-06, C-EXP-08 y
C-EXP-10 lo marcan `ausente` (el host no enlaza `cam-export`, G-EXP-02) mientras C-EXP-16 marca
`paridad` la escritura de G-code desde la ventana. No hay contradicción: la primera familia usa
`cam-export`, que no está en `src-tauri/Cargo.toml:28-36`; la segunda usa `cam-post`, que sí está en
`src-tauri/Cargo.toml:32`. La evidencia sostiene las dos, y el lector debe leer «exportar» como dos
caminos distintos. **Sin cambio en T11:** no hay contradicción que resolver; los dos tokens se sostienen
en sus dos caminos.

**C-7 — La configuración del escritorio aparece en dos dominios.** C-DOC-03 (`parcial`) y C-EXP-29
(`parcial`) describen el mismo `settings.json` desde ángulos distintos: `01` cuenta la versión y la
migración (G-DOC-01), `05` cuenta las claves de mecanizado que faltan (G-EXP-11). Son consistentes y no
se solapan en el criterio; se registran para que no se lean como dos gaps del mismo trabajo. **Sin cambio
en T11:** son dos criterios distintos sobre el mismo archivo y ninguno se reclasifica.

**C-8 — Los recientes tienen dos listas y sólo una está en `01`.** C-DOC-10 y C-EXP-34 dicen `paridad`
los dos, pero `05` añade un hecho que `01` no recoge: la shell egui mantiene su propia lista con tope 12
(`cam-ui/src/start_screen.rs:43`). No es colisión de estado, sí de alcance: «los recientes están
completos» es cierto para el host y no para el árbol. La evidencia sostiene a `05`. **Sin cambio en T11:**
la evidencia sigue sosteniendo a `05` y C-DOC-10 no cambia, porque el hecho que falta lo aporta `05`.

## 8. Lo que esta matriz no dice

- **Las mediciones no se repitieron.** Todos los números que el set cita de `fixtures/corpus/*/parity.json`,
  `fixtures/baseline/*.json`, `odd/reports/flatcam-baseline.md` y `scripts/parity/README.md` se copian de
  los cinco documentos. Esta página no ejecutó el arnés, ni el corpus, ni la CLI: los conteos de §3 son
  conteos de filas y de estados, no de artefactos importados.
- **Las citas a FlatCAM no están pinadas a un commit suyo.** `04` nombra FlatCAM-Plus 1.3.6; `01`, `02`,
  `03` y `05` citan una copia de su árbol de documentación en `/home/th3g3ntl3man/Code/flatcam/docs` sin
  fijar la revisión. Si ese árbol cambia, ninguna cita a FlatCAM de esta matriz se puede revalidar.
- **La superficie de comandos no está contada.** S5 y T9 son `08-superficie-de-comandos.md`: sus filas
  (`C-UI-*` o equivalentes) no están en las 190 de §4, y ningún contador de §3 las incluye. Una capacidad
  que falta porque falta un comando de la topbar de FlatCAM se verá aquí como `ausente` de su dominio, no
  como fila de superficie.
- **La clasificación es una lectura estática, no una ejecución.** Ninguna fila se reclasificó corriendo
  la aplicación en esta tarea: se agregaron las clasificaciones de T1–T5 y se recuentan sus tokens. Los
  casos que descansan en leer el código y no en correrlo están nombrados en su documento de origen —por
  ejemplo C-JOB-07 («los flags se guardan y se pintan pero no cambian ningún move») es una lectura de
  `crates/cam-app/src/ncc.rs:131-193`, y DIV-JOB-5/6 lo heredan.
- **Una mitad de §3 ya no mide lo mismo.** Tras S6, `03` clasifica contra el objetivo del producto
  —visor, sin autoría— y no sólo contra el código: 19 de sus filas pasaron a `fuera-de-alcance` sin que
  una sola cita cambiara (§2). El resto de la matriz sigue midiendo capacidad contra código. Quien sume
  las dos cosas sin mirar el token leerá la caída de `paridad` de 60 a 52 filas que hizo S6 —57 hoy, tras
  el Tramo 1— como una regresión del árbol, y no lo es: es un objetivo que se acotó.

- **Los criterios de §5 son promesas, no evidencia.** Cada criterio es el que su documento ya declaró
  verificable; ninguno se ejecutó aquí. Que sean comprobables sin juicio de valor no significa que estén
  comprobados.
- **§6 es una foto de lo que reportaron los cinco documentos, no del árbol del minuto siguiente.** Las
  divergencias se consolidaron contra `730f398` y contra lo que T1–T5 registraron; la corrección del lado
  del documento se hace con estos hallazgos en la mano (L2 de la ficha), así que una página del C4 citada
  aquí puede estar ya corregida cuando se lea esta fila. Cuando eso pasa, lo que sigue vigente es el lado
  del código, que es el que la fila nombra como contradictor.
- **La abreviatura de rutas de `02`–`04` se resolvió, no se verificó el contenido.** Esos documentos
  citan los crates sin el prefijo `src-tauri/` (`cam-store/src/document.rs`); el gate de citas resuelve
  por sufijo contra los archivos del árbol, y así se comprobaron. Que la ruta exista y la línea exista no
  dice que la línea diga lo que la frase dice: eso sigue siendo lectura de una persona.
