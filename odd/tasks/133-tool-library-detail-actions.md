# 133 — Acciones del detalle de la tool library: tipo, duplicar, import/export

Cierra las tres ausencias del panel de librería del workbench Svelte: el selector de tipo de
geometría (hoy fila de solo lectura), la acción de duplicar una herramienta, y el import/export de
la librería. La librería egui (`crates/cam-ui`) ya tiene las tres; el port a Svelte/Tauri nunca se
hizo.

Estado: **entregado, sin publicar** — rama `feat/tool-library-detail-actions`, cinco work units en 13
commits (`d9bf27b` duplicar, `3e9ba41` tipo, `4de24aa` import/export/replace, `bb1a56d`+`67e109e` design
system, `03902d6`+`22ece63`+`d65b4b3` Geometry editable). Cada unidad pasó verificador independiente
antes de darse por cerrada; dos de ellas volvieron **fail** la primera vez. Push, PR y merge quedan como
decisión del humano.

Gate final sobre la rama entera: `pnpm test` → **406 tests en 45 archivos, verdes**;
`pnpm check` → **0 errores**; `cargo test --manifest-path src-tauri/Cargo.toml` → **108 tests, verdes**.

## Surfaces

- `src-tauri/src/lib.rs`
- `src-tauri/crates/cam-store/src/tool_edit.rs`, `src-tauri/crates/cam-store/src/tools.rs`
- `src/lib/components/organisms/ToolLibraryDetail.svelte`, `ToolLibraryPage.svelte`,
  `ToolLibraryPanel.svelte`, `ToolLibraryWindow.svelte`, `toolLibrary.ts`
- tests hermanos: `ToolLibraryDetail.test.ts`, `ToolLibraryPage.test.ts`, `ToolLibraryPanel.test.ts`,
  `ToolLibraryWindow.test.ts`
- `docs/api/tauri-ipc.md`
- `odd/tasks/133-tool-library-detail-actions.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (pedido original, verbatim de L1).** «en el detail de la library tool no tenemos el selector
  de tipo de geometria, y tampoco tenemos import ni export de la libreria, ni tampoco la opcion de
  duplicar una herramienta»

- **S2 (diagnóstico medido, funda S1).** Las tres ausencias son cable faltante, no features nuevas:
  - El backend **ya publica** el tipo: `ToolDetailDto.kind` (slug) y `kind_label`
    (`src-tauri/src/lib.rs:1450-1481`), derivados en `tool_detail_of` (`:1483-1508`), y el detalle
    Svelte lo muestra como texto (`ToolLibraryDetail.svelte`, fila `data-field="type"`).
  - Pero **no es escribible**: `ToolSaveRequest` declara `deny_unknown_fields` con exactamente
    `id`, `name`, `number`, `flutes` (`src-tauri/src/lib.rs:1585-1600`) y el save asigna sólo
    `geometry.name_format`, `cutting.tool_number` y `geometry.num_flutes` (`:1681-1685`). Un `kind`
    enviado desde el frontend hoy se rechaza.
  - Los tipos son siete, con código estable, slug y etiqueta: `FlatEndMill`=1 `flat-end-mill` «Flat
    end mill», `BallNose`=2 `ball-nose` «Ball nose», `CornerRadius`=3 `corner-radius` «Corner
    radius», `VBit`=4 `v-bit` «V-bit», `Engraving`=5 `engraving` «Engraving», `Drill`=6 `drill`
    «Drill», `IsolationMill`=7 `isolation-mill` «Isolation mill»
    (`src-tauri/crates/cam-store/src/tools.rs:148-195, 231-269`). `ToolKind::of` usa el código
    guardado si es conocido y **si no lo infiere de la forma** (`:205-229`): Drill, Engraving e
    IsolationMill sólo se alcanzan por código guardado. Sólo `VBit` y `Drill` tienen ángulo incluido
    (`:277-279`).
  - **Ningún comando Tauri** de import, export, duplicar ni borrar: el handler registra únicamente
    `tool_library_tree`, `tool_detail`, `tool_library_save`, `tool_library_create`
    (`src-tauri/src/lib.rs:1816-1819`).
  - Pero el **formato de archivo ya existe y está versionado**: `campilot-tool-library`, `version 1`,
    con `ToolFile`/`ToolEntry` y errores de validación propios
    (`src-tauri/crates/cam-store/src/tool_file.rs:1-120`).
  - Y la **semántica ya está resuelta en el egui**: importar con reemplazar o agregar salteando
    duplicados por id/nombre/número y exportar JSON sin cambios (032 S5/S6), duplicar con id nuevo y
    número libre (`crates/cam-ui/src/tool_library/shell.rs:83`), sobre las primitivas del store
    `new_tool` | `next_tool_number` | `duplicate_tool`
    (`src-tauri/crates/cam-store/src/tool_edit.rs:412-433, 751-767`).
  - El artboard **no dibuja ninguno de los tres controles**: la única acción es `+ New`
    (`design/camcraft-workbench-v2/05-settings-tool-library.html:137`) y `Type` es una fila `.ro`
    (`:167`). 032 y 033 figuran entregadas en `odd/tasks/INDEX.md:39-40`, pero su alcance fue
    `crates/cam-ui`; el workbench Svelte nunca las implementó.

- **S3 (contrato de duplicar).** Un comando Tauri `tool_library_duplicate` que recibe sólo
  `{ id }`, con la forma de `tool_library_create` (`:1745-1751`) y `deny_unknown_fields` como sus
  hermanos. Toma la herramienta original, la copia con `duplicate_tool` sobre un id fresco
  `tool-{n}` (primer `n` libre, misma regla de `fresh_tool_id`, `:1622-1632`) y el número libre
  `next_tool_number` (menor ≥ 1; `tool_edit.rs:751-764`), persiste y devuelve el `ToolDetailDto` de
  la copia. El nombre lo decide el store —`duplicate_tool` le agrega el sufijo ` (copy)` al nombre
  renderizado (`tool_edit.rs:767-774`)—: la UI no inventa nombres ni numeración. Un id inexistente
  devuelve `tool_not_found` sin escribir nada.

- **S4 (contrato del selector de tipo).** `ToolSaveRequest` suma una clave opcional `kind` con el slug
  de S2; **ausente significa no cambiar** el tipo, así el draft que hoy manda tres claves sigue
  funcionando igual. Un slug desconocido se rechaza con código de error propio en vez de degradarse a
  un tipo por defecto. El save escribe `geometry.tool_type` con el código `raw()` del slug y sigue sin
  tocar ningún otro campo de geometría: diámetro, largos, feeds y stepover continúan de solo lectura,
  como declara el artboard.

- **S5 (defaults dependientes, decidido en L2, calculados en el store y corregidos en L6).** Al
  cambiar de tipo, el store completa **sólo lo que el tipo destino exige** y el `ToolDetailDto`
  devuelto ya lo trae. Los campos dependientes no se eligen todos igual, y confundirlos corrompe
  datos en silencio:
  - **Determinado por la geometría.** El tip radius de `ball-nose` es exactamente la mitad del
    diámetro de la herramienta. No se copia del catálogo: se **deriva** del propio diámetro y se
    reescribe aunque hubiera otro valor, porque un `ball-nose` cuyo radio no es `diámetro/2` no es una
    fresa de punta esférica. Sin diámetro, el cambio se rechaza.
  - **Elegido por la persona.** El ángulo incluido de `v-bit`/`drill`, el flat diameter del `v-bit` y el
    tip radius del `corner-radius` son parámetros libres: si la herramienta ya los trae **se
    respetan** y si faltan se toman de la entrada de fábrica del mismo tipo. **Excepción declarada en
    S15**: al cambiar de tipo, el ángulo incluido se re-siembra desde el tipo destino en vez de
    arrastrarse; el resto de los dependientes libres sí se conservan entre tipos. `drill` no necesita flat diameter: ni `validate_tool` lo exige ni el catálogo lo
    trae (`tools.rs:277-279`, `tool_edit.rs:173`).
  - **Restringido por el diámetro.** Ningún valor puede violar la coherencia geométrica: tip radius
    `> 0` y `≤ diámetro/2`, flat diameter `< diámetro`. Si el valor disponible la viola, el cambio se
    rechaza con error y no se escribe nada.

  El frontend no envía esos valores ni los inventa: manda el slug y re-renderiza lo que el backend
  devolvió, así los defaults tienen un solo dueño donde vive `validate_tool`
  (`cam-store/src/tool_edit.rs:1-19`). Los campos que el detalle hoy oculta cuando son `null`
  (`included-angle`, `flat-diameter`) tienen que aparecer tras el cambio.

- **S6 (import: reemplazar o agregar, decidido en L2 y afinado en L7).** Importar es **agregar**: abre
  el selector de archivo nativo, lee y valida el archivo, suma las herramientas que no colisionan por
  id, nombre o número (la regla es `is_duplicate_import`, no una copia) e informa cuántas se agregaron
  y cuántas se saltearon. **Reemplazar es su propia acción explícita**, porque destruye la librería
  entera: pide confirmación nombrando cuántas herramientas se pierden y recién entonces escribe. El
  archivo se valida completo **antes** de escribir: un archivo inválido o de formato desconocido no
  deja la librería a medias ni vacía. Agregar y reemplazar escriben en una sola transacción del store
  (`replace_tools`), nunca herramienta por herramienta.

  *Por qué dos acciones y no una pregunta de tres vías:* el design system no tiene ningún componente
  de diálogo ni de confirmación (`src/lib/components/{atoms,molecules}` no ofrece ninguno), y el
  `ask` del plugin nativo da dos botones. Una sola acción `Import…` con tres salidas exigía inventar
  un modal nuevo en el medio de una tarea de librería. Dos botones dicen qué hacen sin preguntar, y
  el destructivo es el único que confirma.

- **S7 (export).** Exportar escribe el JSON `campilot-tool-library` v1 tal cual lo produce el store, sin
  transformar ni filtrar herramientas, en la ruta que elija el diálogo de guardado.

- **S8 (colocación, derivado de 033 S3/S10 y afinado en L7).** Las acciones viven en una fila al pie
  de la columna `Tools` —`Duplicate`, `Import…`, `Export…`, `Replace…`—, no en la cabecera de
  `Detail`, porque operan sobre la librería y no sobre la herramienta seleccionada. `Duplicate` se
  deshabilita sin selección; importar, exportar y reemplazar funcionan sin selección. Cada botón se
  deshabilita también cuando no hay handler cableado, para no ofrecer un click muerto.

- **S9 (tests que fijan el comportamiento, derivado de S3-S8).** Vitest: los botones invocan el
  comando con argumentos exactos, `Duplicate` sin selección no invoca nada, el selector de tipo manda
  el slug y renderiza el detalle devuelto, agregar informa los salteados y reemplazar pide
  confirmación, un archivo inválido no invoca el comando de reemplazo. Rust: duplicar crea una
  herramienta con id y número distintos del original y no altera el original; guardar un `kind`
  desconocido se rechaza; cambiar de tipo completa los campos exigidos; un import inválido no modifica
  la librería. RED observado antes de cada GREEN.

- **S10 (límites declarados).** No cambia el formato del documento ni migra datos: sólo agrega una
  clave opcional al request y campos ya serializados al guardar. **No** incluye `Delete` ni `Restore
  defaults`, que 033 lista pero este pedido no menciona. Los feeds y el stepover siguen de solo
  lectura.

- **S11 (combos y átomo, pedido en L9).** Un combo no es markup suelto dentro de un organism: es un
  **átomo `Select`** del design system, como `Button` o `IconButton`. Tiene que renderizar oscuro de
  verdad —un `<select>` nativo conserva el fondo y la flecha del navegador si no se los reemplaza—,
  tomar forma, borde, tipografía y foco de los mismos tokens que las filas de input para que un combo
  y un input convivan en la misma línea, y seguir siendo un `<select>` nativo por dentro (nunca un div
  que imita uno). Todos los combos del producto pasan por él.

- **S12 (Geometry editable, decidido en L9).** Todo el bloque `Geometry` del detalle pasa a ser
  editable y guardable: diámetro, cut length, shank, overall length, ángulo incluido, flat diameter y
  tip radius. `ToolSaveRequest` suma esas claves como opcionales (`diameterMm`, `cutLengthMm`,
  `shankMm`, `overallLengthMm`, `includedAngleDeg`, `flatDiameterMm`, `tipRadiusMm`), **ausentes
  significan no cambiar**, igual que `kind`, para que ningún otro llamador se rompa. Una caja vacía es
  una ausencia (`null`), nunca un cero, y `validate_tool` sigue siendo la última palabra: si el
  resultado no es un tool válido, el guardado se rechaza entero y no se escribe nada. Cutting data
  —spindle, cut feed, plunge feed, stepover— sigue de solo lectura.

- **S13 (precedencia y coherencia, derivado de S12 + S5 y corregido en L11).** Cuando el mismo guardado
  trae un `kind` nuevo y valores geométricos explícitos, el tipo se aplica primero, sus defaults
  completan sólo lo que falta (S5) y los valores explícitos se escriben encima: un default calculado
  nunca pisa lo que alguien tipeó en la misma operación. Pero **ganar precedencia no autoriza a violar
  las invariantes del tipo**. Sobre la herramienta **final**, y antes de escribir, se re-verifican las
  reglas que S5 ya exigía: esfera con radio `= diámetro/2`, radio de esquina `0 < r ≤ diámetro/2`, flat
  diameter del `v-bit` `0 < flat < diámetro`, y ángulo presente y en `(0°, 180°)` para los tipos que lo
  exigen. Un valor explícito que las rompa **se rechaza**; no se normaliza en silencio ni se escribe.
  `validate_tool` sigue siendo la última puerta, pero **no alcanza**: no conoce estas invariantes por
  tipo, así que el guardado las chequea por sí mismo después de aplicar los explícitos.

- **S14 (el preview dibuja la forma del tipo, pedido en L13).** La zona de corte se dibuja según el
  tipo que el payload publica, no siempre como fresa plana: `v-bit` como cono con el ángulo incluido que
  la herramienta declara terminando en su flat, `engraving` igual porque también es cónico cuando
  declara ángulo, `ball-nose` con cuerpo del diámetro publicado y punta esférica de su radio,
  `corner-radius` con su radio de esquina, `drill` con su punta. `flat-end-mill` e `isolation-mill`
  quedan rectos. La escala real y las cotas del payload no cambian, sólo la silueta. **Nada se inventa**:
  cuando el cono no entra en la zona, se mantiene la pendiente real y la etiqueta accesible dice que
  está truncado; cuando falta una dimensión, se dibuja lo que se puede y se dice qué no se dibujó.

- **S15 (el ángulo se re-siembra al cambiar de tipo, derivado de L6 y pedido en L13).** Al cambiar de
  tipo, un ángulo incluido heredado de otro tipo no se arrastra: se toma el default del tipo destino.
  Sólo cuando el tipo **cambia de verdad** —un guardado que no lo cambia conserva el ángulo de la
  persona—. Un ángulo enviado explícitamente en el mismo request sigue ganando (S13), y las invariantes
  se verifican igual sobre la herramienta final.

## Tasks

| ID  | Tarea                                                                                                                                                                                                                                                          | Specs          | Ruta   | Commit |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- | ------ | ------ |
| T1  | Comando `tool_library_duplicate` sobre `duplicate_tool`/`next_tool_number`, con fila de acciones al pie de la columna `Tools`, botón `Duplicate` deshabilitado sin selección, y sus tests en ambos lados.                                                          | S2, S3, S8, S9 | worker | `d9bf27b` |
| T2  | `kind` opcional en `ToolSaveRequest` con slug validado, escritura de `geometry.tool_type`, tabla de defaults dependientes por `ToolKind` en el store, y selector `Type` en el detalle que renderiza lo devuelto.                                                 | S2, S4, S5, S9 | worker | `3e9ba41` |
| T3  | Comandos `tool_library_import` (agregar con salteo por id/nombre/número) y `tool_library_export` sobre `tool_file` v1, más la acción explícita `Replace…`, con diálogos nativos, confirmación del reemplazo y validación previa del archivo.                    | S2, S6-S9      | worker | `4de24aa` |
| T4  | Átomo `Select` del design system, oscuro de verdad, con su test, exportado desde `atoms/index.ts`, registrado en el inventario del DS, y todo `<select>` del producto ruteado por él.                                                                          | S11            | worker | `bb1a56d`, `67e109e` |
| T5  | Las siete claves geométricas opcionales en `ToolSaveRequest` con precedencia explícita sobre los defaults de tipo, inputs editables en el bloque `Geometry`, y tests de contrato, de guardado y de rechazo.                                                      | S12, S13, S9   | worker | `03902d6`, `22ece63`, `d65b4b3` |
| T6  | El preview dibuja la silueta del tipo —cono del `v-bit` con su ángulo, esfera del `ball-nose`, radio del `corner-radius`, punta del `drill`— manteniendo la escala real y las cotas del payload. | S14 | worker | — |
| T7  | Al cambiar de tipo, el ángulo incluido se re-siembra desde el tipo destino en vez de arrastrarse; el explícito del mismo request sigue ganando. | S15, S13 | worker | — |

**Límite de slice y entrega.** La rama acumula **~5300 líneas autoradas en 15 commits**, muy por
encima del slice de ~400. No se parte lo commiteado: el límite se resuelve en la forma de entrega.
**Entrega propuesta: PRs encadenados por work unit** — duplicar, selector de tipo, import/export,
design system, Geometry editable, silueta por tipo. El diff de `lib.rs` concentra el volumen porque cada
tarea agrega comandos y sus tests; cada corte compila y testea por separado.

## Log

- **L1 (pedido original, verbatim).** «en el detail de la library tool no tenemos el selector de tipo
  de geometria, y tampoco tenemos import ni export de la libreria, ni tampoco la opcion de duplicar
  una herramienta»
- **L2 (decisiones del humano).** Selector de tipo: «Tipo + campos dependientes» — al cambiar de tipo
  se ajustan a valores por defecto válidos los campos que ese tipo exige. Importar: «Reemplazar o
  agregar (paridad egui)» — pregunta qué hacer y agregar saltea duplicados por id, nombre y número.
  Orden: «Duplicar → Tipo → Import/Export», tres work units separadas, cada una revisable sola.
- **L3 (evidencia).** Exploración read-only sobre contratos Rust/TS, artboard y tareas 032/033;
  las líneas citadas en S2 son las que sostienen el diagnóstico.
- **L4 (corrección de S3, medida).** S3 decía que duplicar conservaba el nombre; el store no hace eso:
  `duplicate_tool` escribe `format!("{} (copy)", rendered_name(tool))`
  (`cam-store/src/tool_edit.rs:767-774`). S3 se corrigió para reflejar la realidad en vez de
  contradecirla. También quedó medido que el store ya expone `is_duplicate_import`
  (`tool_edit.rs:791-810`), que compara id, nombre normalizado y número — T3 lo usa en vez de
  reimplementar la regla de salteo.
- **L5 (primer pase de T2 rechazado; S5 corregida).** La primera entrega de T2 pasaba sus tests y aun
  así se rechazó sin commitear: inventaba `90.0` de ángulo y un tip radius `diámetro × 0.1` cuando
  faltaba el default, dejaba una rama vacía con su propia deliberación adentro, pisaba `flutes` con el
  valor del catálogo y borraba `included_angle`/`flat_diameter` de todo tipo sin ángulo. La corrección
  dejó los defaults como catálogo puro, sólo completa lo que el tipo destino exige, valida sobre un
  clon antes de aplicar y devuelve `ToolProblem::MissingKindDefault` cuando no hay de dónde sacarlo.
  S5 se corrigió porque afirmaba que `drill` necesitaba flat diameter, cosa que ni `validate_tool` ni
  el catálogo sostienen.
- **L6 (verificador independiente: fail, después pass).** El primer verificador independiente de T2
  devolvió **fail** con tres MAJOR que ni el writer ni yo habíamos visto: el default dependiente se
  copiaba del catálogo sin mirar la geometría de la herramienta (una esfera de 1 mm recibía radio 3
  mm), un dependiente de un tipo viejo sobrevivía al nuevo tipo, y el test que decía probar el
  dependiente rellenado asertaba otros campos. S5 se reescribió con las tres clases (determinado por
  la geometría, elegido por la persona, restringido por el diámetro) y la corrección pasó la
  re-verificación con tres advisories menores. Cerré dos (rama de rechazo sin test, mensaje de
  diámetro ausente inconsistente en `v-bit`). Queda abierta, **por decisión de producto y no de
  código**, la tercera: un drill de 118° pasado a `v-bit` conserva los 118° en vez de tomar el default
  del tipo nuevo.
- **L7 (afinado de S6/S8, medido).** El design system no tiene componente de diálogo ni de
  confirmación y el `ask` del plugin nativo da dos botones, así que una sola acción `Import…` con tres
  salidas exigía inventar un modal. Se separó en `Import…` (agregar) y `Replace…` (destructivo, con
  confirmación que nombra cuántas herramientas se pierden). Los dos comportamientos que el humano
  eligió en L2 se conservan; cambia la agrupación, no lo que hacen.
- **L8 (verificador de T3: fail, después pass).** El verificador de T3 devolvió **fail** con dos MAJOR.
  El primero no era de código sino de método: el writer incluyó `ToolLibraryWindow.test.ts` entre sus
  archivos y **nunca lo corrió**; ese test fallaba porque el `tauriSource` ahora sí cablea las acciones
  y la premisa del test había quedado vieja. Se partió en dos casos que dicen la verdad (sin handlers
  → deshabilitadas; con el source real → habilitadas). El segundo era el que yo ya sospechaba: el
  `peek` contaba el archivo y el `import` lo releía, así que un archivo cambiado entre la confirmación
  y el clic escribía algo que nadie confirmó. Se cerró atando la confirmación a una huella FNV-1a del
  contenido, con rechazo `tool_import_changed_since_confirm` antes de cualquier escritura. La
  re-verificación pasó con una advisory menor (un stub con forma vieja), también cerrada. Lección
  operativa: **un GREEN que no cubre los archivos que se tocaron es peor que no tener GREEN**.
- **L9 (revisión del humano en la app, verbatim).** «he estado probandolo y hay varios problemas, por un
  lado, ya no solo a nivel de la tool library, sino en general, los combos no se ven bien, el fondo se
  ve claro en vez oscuro, estuve revisando el ds y no tiene atomo por ningun lado. Por otro lado, no se
  puede editar ningun campo porque son todos read only.»
  Decisión sobre la pregunta de alcance: **«Toda la sección Geometry»** — diámetro, cut length, shank,
  overall length, ángulo incluido, flat diameter y tip radius editables; feeds y stepover siguen de solo
  lectura. De ahí salen S11, S12 y T4/T5.
- **L10 (incidentes de infraestructura durante T4/T5).** La tanda de T4/T5 coincidió con inestabilidad del
  proveedor: **cuatro ETIMEDOUT** y dos stalls de arranque en subagentes. Uno de esos cortes dejó
  `src-tauri/src/lib.rs` sin compilar (campos declarados dos veces, `None` donde iba un tipo, 68 errores);
  se diagnosticó en vez de rescatarse y se revirtió el archivo a HEAD antes de relanzar la unidad. Ningún
  corte se contó como intento fallido de trabajo: se verificó el árbol antes de cada relanzamiento. La
  respuesta estructural fue **partir T5 en dos unidades con superficies disjuntas** (contrato de guardado
  por un lado, inputs del detalle por otro), porque un proceso que se cae no debe llevarse el pedido
  entero. Criterio para el futuro: ante un corte, primero estado del árbol; después reintentar; nunca
  reintentar a ciegas sobre un archivo que puede estar a medio escribir.
- **L11 (el verificador encontró un agujero de diseño en S13).** S12 decía «validate_tool es la puerta» y
  S13 «manda el valor de la persona»; juntas dejaban un hueco. Las invariantes por tipo vivían sólo en
  `apply_kind_change`, que corre **antes** del overlay de explícitos, y `validate_tool` no las conoce —
  sólo mira el rango del ángulo si el ángulo existe. Resultado medido sobre una fresa plana de 1 mm:
  `{"kind":"v-bit","flatDiameterMm":999.0}`, `{"kind":"v-bit","includedAngleDeg":null}` y
  `{"kind":"ball-nose","tipRadiusMm":99.0}` se guardaban como herramientas imposibles. S13 se reescribió:
  ganar precedencia no autoriza a violar las invariantes, y éstas se verifican sobre la herramienta
  **final**, después del overlay y antes de escribir. `check_kind_invariants` quedó como dueña única
  (verifica sin completar), llamada desde `apply_kind_change` y desde el guardado. Los tres casos se
  rechazan con la librería byte a byte intacta.
- **L12 (entrega).** La rama acumula **12 commits y ~4400 líneas autoradas**: cuatro work units de
  verdad — duplicar (`d9bf27b`), selector de tipo (`3e9ba41`), import/export/replace (`4de24aa`), y la
  tanda de design system + Geometry editable (`bb1a56d`, `03902d6`, `22ece63`, `67e109e`, `d65b4b3`).
  Entrega propuesta: **PRs encadenados por work unit**, en ese orden. Nota abierta y no bloqueante: el
  test que afirma precedencia no puede probar el orden interno (el end state es coherente por diseño),
  así que se reformula para afirmar sólo lo que prueba.
- **L13 (revisión del humano en la app, verbatim).** «he estado probandolo y el combo se ve bien, pero
  la visualizacion de las v-bit se siguen representando como una fresa flat en lugar de tener la forma de
  una v bit. arregla todas las evidencias que ha sacado el verificador y lo que te acabo de indicar»
  Salen S14 (el preview dibuja la forma que el tipo declara) y S15 (el ángulo se re-siembra al cambiar
  de tipo, que era la advisory de L6 que quedaba abierta).
- **L14 (verificador de la silueta: fail, y hallazgos de la misma familia).** Juzgó los commits `ec2ae67`
  y `7f0d505` y devolvió **fail** por el bloqueo del cono truncado: la etiqueta accesible afirmaba que se
  dibujaba el flat de la punta cuando el cono se había recortado por altura. También señaló que un
  `engraving` con ángulo —el del catálogo de fábrica es 30° con flat de 0.3— se dibujaba como bloque
  recto, o sea el pedido original del humano una familia al lado, y que ningún test detectaría un arco
  dibujado al revés porque jsdom no rasteriza. El truncado se corrigió para `v-bit` y para `drill`
  (aviso en la etiqueta, pendiente real, sin deformar la pendiente). De paso: un edit mío anterior había
  borrado el encabezado `## Tasks` del propio documento y S5 seguía contradiciendo a S15; ambos
  reparados.
- **L15 (tercera vuelta sobre la silueta, y por qué se corta el ciclo).** La verificación del ball-nose
  devolvió dos defectos de dibujo reales: el recorte **encogía** la esfera en vez de truncarla (una
  esfera de radio 2.5 en una zona de 2 mm se dibujaba como otra esfera más chica, no como el casquete de
  la real), y un ajuste exacto se anunciaba como recortado por falta de tolerancia. Corregidos en
  `86e9826`. El writer además **corrigió una instrucción mía equivocada**: el test que pedí afirmaba
  `2.0 mm` porque venía del comportamiento viejo; con el casquete real el radio dibujado es `2.5 mm`, y
  fijar 2.0 habría congelado el error. Se aceptó su versión.
  **Se corta acá el ciclo de verificación automática**: cinco defectos reales salieron de las vueltas,
  pero lo que queda es lo que ningún test puede juzgar —si el trapecio truncado se lee como V recortado,
  si el casquete se lee como punta esférica, si trazos y colores coinciden con el artboard—. Eso lo
  decide el ojo humano; seguir iterando sobre texto sería ceremonia.
  Gate final: `pnpm test` 424 tests en 45 archivos, `pnpm check` 0 errores, `cargo test` 111 tests.
- **L16 (cierre del humano).** «he estado probandolo, y todo guay, asi que cerramos». Aceptado por el
  humano en la app: combo oscuro, Geometry editable, V-bits con su forma. La rama queda **entregada y
  sin publicar**; push, PRs y merge son decisión suya.
  **Follow-up abierto, no bloqueante** (advisory de la última verificación): un `drill` que conserva un
  flat diameter heredado de un `v-bit` lo ignora al dibujarse como punta, sin avisar. Pre-existente y
  fuera del pedido; queda anotado para una tarea aparte, no para reabrir 133.
