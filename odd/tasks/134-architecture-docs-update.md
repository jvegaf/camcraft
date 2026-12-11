# 134 — Actualización del árbol `docs/` contra el código acumulado desde `4b193bf`

Trae el árbol de `docs/` al día con los 72 commits que entraron desde que se verificó (`4b193bf`):
`docs-check.mjs` acusa 21 documentos `stale` con lista `changed`, cuatro que declaran un `verified`
(`7a02ad1`) que no es un commit de este repositorio, y un `sources` que nombra un archivo de código
ya borrado. El trabajo es del comando `update` de la skill `architecture-docs`.
Estado: **entregado y publicado** — rama `docs/134-architecture-docs-update`, diez commits:
`f9ab1c7` (esta tarea), `a9c3ae3` (T1), `12eabe1` (T2), `e75dbfa` (T3), `4e7c5f9` (T4),
`6540cee` (T5), `5b287ac` (T6), `11d48ea` (cierre), `6d1d17e` (corrección del verificador) y
`b29ff5e` (registro de esa ronda). Gate final: `docs-check.mjs` cierra con **13 hallazgos, los 13
`stale / Marked stale.` de `docs/old/`**, exit 0, sobre 53 documentos; `scripts/check-docs.sh`
reporta `markdown links ok: 234 files`. La revisión nativa aprobó la unidad de seguridad
(`review-6b75aa2958954e3e`); el candidato completo no cabe en su presupuesto de contexto. Push, PR y
merge quedan como decisión del humano.

## Surfaces

- `docs/architecture/{c4-context,c4-containers,deployment,nfr}.md`
- `docs/api/{tauri-ipc,cli}.md`
- `docs/operations/{config,deploy-and-rollback,local-setup,errors}.md`
- `docs/security/{data-classification,threat-model}.md`
- `docs/features/{board-import,cam-authoring,document-workspace,simulation-preview,tool-library,toolpath-generation-post}/*.md`
- `docs/glossary.md`, `docs/README.md`
- `odd/tasks/134-architecture-docs-update.md`, `odd/tasks/INDEX.md`

Fuera de alcance: todo `docs/old/**` y `docs/planning/**`, que no describen código actual.

## Specs

- **S1 (alcance, derivado del comando `update` de la skill).** El alcance es exactamente lo que
  reporta el checker sobre `docs/`: los 21 documentos con hallazgo `stale` que trae lista `changed`,
  los 4 con `verified: 7a02ad1` (`docs/architecture/deployment.md`, `docs/architecture/nfr.md`,
  `docs/operations/deploy-and-rollback.md`, `docs/operations/local-setup.md`) y el hallazgo `source`
  de `docs/features/document-workspace/README.md`. Los 13 hallazgos `stale / Marked stale.` sobre
  `docs/old/` son la obsolescencia deliberada que fijó la tarea 130 (S8/S11): `docs/old/` no se
  toca.
- **S2 (releer el código, derivado de la skill).** Para cada documento se lee el código que cambió
  desde su `verified` (`git diff 4b193bf..HEAD -- <sus sources>`) y el estado actual de esos
  archivos, y se corrige toda afirmación que ya no se sostenga. Lo que sigue siendo cierto no se
  reescribe.
- **S3 (marca de verificación, derivado de la skill).** `verified` pasa a ser un commit que existe en
  este repositorio (`git rev-parse --short HEAD` en el momento de la lectura) y `status` queda en
  `current`. `7a02ad1` no es un commit de este repositorio y no puede sobrevivir en ningún documento.
- **S4 (idioma y fuentes, derivado de 130 S1, «Español, como los docs actuales»).** Todo el contenido
  se escribe en español; no se traducen identificadores, rutas, comandos ni tokens de respuesta. Cada
  afirmación nombra el archivo y, cuando aporta, el símbolo o la línea.
- **S5 (nada inventado, derivado de la skill).** Números, límites de escala, owners y políticas salen
  del código, la configuración o el owner; si ninguna fuente lo dice, el documento declara
  `TBD (owner: …)` y lo registra bajo **Open questions**. Lo deducido y no leído se marca
  `> Inferred: …`.
- **S6 (diagramas, derivado de la skill).** Mermaid en bloques cercados y solo `flowchart`,
  `sequenceDiagram`, `stateDiagram-v2`, `erDiagram` o `classDiagram`; C4 se dibuja con `flowchart` y
  subgrafos; un diagrama, una idea, por debajo de ~25 nodos y sin emoji.
- **S7 (nada humano se borra, derivado de la skill).** Una sección escrita a mano no se borra nunca;
  si quedó obsoleta se marca `stale`.
- **S8 (fuente inexistente, derivado del hallazgo `source`).**
  `src/lib/components/organisms/StartScreen.svelte` lo borró la tarea 131; el `sources` de
  `docs/features/document-workspace/README.md` nombra el archivo que hoy hace ese trabajo y el
  documento cuenta el flujo import-first que lo reemplazó.
- **S9 (gate, derivado de la skill).** `node
  /home/th3g3ntl3man/.gentle-shell/agent/git/github.com/ismaelosuna7824/gentle-architecture-docs/skills/architecture-docs/scripts/docs-check.mjs`
  cierra con cero hallazgos de tipo `stale` que traigan lista `changed`, y cero `unverified`,
  `source`, `front-matter`, `link` y `mermaid`. Los únicos hallazgos que quedan son los 13
  `stale / Marked stale.` de `docs/old/`.
- **S10 (una unidad, un commit).** Cada T1-T6 es su propio commit en la rama de esta tarea, con
  mensaje Conventional Commits; ninguna unidad se mezcla con otra.
- **S11 (sin documentos ni carpetas nuevas).** No se crea ningún documento ni carpeta nuevos: las
  capacidades que cambiaron ya tienen carpeta. Si aparece una capacidad realmente indocumentada se
  reporta al padre en vez de inventar estructura.

## Tasks

| ID  | Tarea                                                                                                                                                    | Specs    | Ruta      | Commit |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- | --------- | ------ |
| T1  | `docs/architecture/` (contexto, contenedores, despliegue, NFR) y `docs/operations/{deploy-and-rollback,local-setup}.md`: ruta `/tool-library`, `board_geometry.rs`, `cam-store::tool_edit`, `StartScreen` borrado, y el `verified` inexistente. | S1-S10   | entregado | `a9c3ae3` |
| T2  | `docs/api/tauri-ipc.md`: los `#[tauri::command]` que entraron y cambiaron en `src-tauri/src/lib.rs`.                                                      | S1-S10   | entregado | `12eabe1` |
| T3  | `docs/features/tool-library/`: la ventana de librería, las acciones del detalle (tipo, duplicar, import/export) y la edición de geometría.                | S1-S10   | entregado | `e75dbfa` |
| T4  | `docs/features/document-workspace/` y `docs/features/board-import/`: flujo import-first, vista 2D por capa, visibilidad de capa y la fuente inexistente.   | S1-S10   | entregado | `4e7c5f9` |
| T5  | `docs/features/{cam-authoring,simulation-preview,toolpath-generation-post}/` y `docs/operations/config.md`.                                                | S1-S10   | entregado | `6540cee` |
| T6  | `docs/security/{data-classification,threat-model}.md`, `docs/glossary.md` y `docs/README.md`.                                                              | S1-S10   | entregado | `5b287ac` |

## Log

- **L1 (pedido original, verbatim).** El cuerpo del mensaje era el `SKILL.md` de la skill
  `architecture-docs` —sus comandos `init`, `adr`, `feature`, `update` y `check`, sus ocho reglas y
  el árbol de `references/structure.md`— seguido de la palabra «update», que selecciona el comando
  `update`: encontrar qué cambió, correr `docs-check.mjs --json`, actualizar cada documento
  afectado, poner `verified` y `status: current`, crear lo que falte y reportar lo que queda para el
  humano.
- **L2 (evidencia medida).** `docs-check.mjs --json` sobre `HEAD` `0c19419`: 53 documentos y 39
  hallazgos —34 `stale`, 4 `unverified`, 1 `source`—. De los 34 `stale`, 13 son
  `stale / Marked stale.` sobre `docs/old/` (marca deliberada de 130) y 21 traen lista `changed`; 23
  archivos de código distintos los disparan, entre ellos `src-tauri/src/lib.rs`,
  `src-tauri/src/board_geometry.rs`, `src-tauri/crates/cam-store/src/tool_edit.rs`,
  `src/routes/tool-library/+page.svelte` y los seis componentes `ToolLibrary*`.
- **L3 (evidencia medida).** El rango a releer es `git diff 4b193bf..HEAD`: 72 commits, 192 archivos,
  17.626 inserciones y 2.329 borrados. `verified: 7a02ad1` no existe como commit
  (`git rev-parse 7a02ad1` falla): sale de una lectura hecha sobre un árbol que nunca se commiteó.
- **L4 (reparto, decidido antes de escribir).** Seis unidades con superficies disjuntas por carpeta
  de `docs/`, una por fila de `## Tasks`, cada una en un `gentle-ai-worker` propio. Ninguna unidad
  toca `docs/old/`, `docs/planning/` ni el código.
- **L5 (resultado medido, cierre de T1-T6).** `git diff --shortstat master..HEAD -- docs` da 29
  archivos, 1.605 inserciones y 601 borrados, repartidos en siete commits (el de esta tarea más uno
  por unidad). `docs-check.mjs` pasa de 39 hallazgos (34 `stale`, 4 `unverified`, 1 `source`) a 13,
  todos `stale / Marked stale.` sobre `docs/old/`, con exit 0. Por unidad, medido por cada writer en
  su propia entrega: T1 seis documentos a cero hallazgos, T2 un documento a cero con auditoría de
  los 34 comandos del `invoke_handler` (faltantes: ninguno), T3 tres documentos a cero, T4 siete a
  cero, T5 siete a cero, T6 cuatro a cero.
- **L6 (contradicción detectada y corregida antes del commit).** T6 documentó que `/tool-library` no
  abre una ventana del sistema y que `ToolLibraryWindow` es una capa `position: fixed` dentro de la
  ventana `main`; T3 había escrito lo contrario («ventana de primer nivel») y lo repetía en la tabla
  de componentes. Verificado en el código (`src/routes/tool-library/+page.svelte` abre el estado y
  redirige a `/`, `src/routes/+layout.svelte:24` monta el componente una vez,
  `ToolLibraryWindow.svelte` dibuja un overlay con `role="dialog"`, `src-tauri/capabilities/default.json`
  declara solo `windows: ["main"]`), T3 volvió sobre su propio README y flows y unificó el encuadre a
  «modal». `grep -rn "primer nivel" docs` ya no encuentra la afirmación en `docs/features/tool-library/`.
- **L7 (hallazgo revisado dos veces, y la segunda lo refutó).** La primera lectura del modelo de
  amenaza anotó una discrepancia: `ToolLibraryPanel.svelte:156` llama a `ask()` de
  `@tauri-apps/plugin-dialog` y `dialog:default` no lista `allow-ask`. El verificador independiente
  encontró además que la cita de esa afirmación (`src-tauri/gen/schemas/acl-manifests.json`) es un
  artefacto de `tauri-build` ignorado por git (`src-tauri/.gitignore:7`), así que no se puede abrir
  en un clon limpio. Al ir a la fuente fijada, `tauri-plugin-dialog` 2.8.4, su `permissions/ask.toml`
  dice que `allow-ask` es un alias **deprecado** de `allow-message` y que `ask` ejecuta el comando
  `message`, que `dialog:default` sí concede: **no hay defecto de ACL**. La afirmación falsa se
  retiró y el modelo de amenaza cita ahora la dependencia fijada y la capability en lugar del
  manifiesto generado. Queda el hueco real, que era otro: `tool_library_import` acepta
  `mode: "replace"` sin `expected_fingerprint` (`src-tauri/src/lib.rs:2031-2036`, `:2085`), así que
  la confirmación del reemplazo vive solo en la interfaz.
- **L8 (forma de entrega).** Los siete commits de contenido suman 2.331 líneas cambiadas sobre
  `origin/master`, por encima del corte de ~400 que usa el repositorio para revisar; el corte por
  unidad deja el mayor (`docs/api/tauri-ipc.md`, 350 líneas) en su propio commit y los demás entre
  60 y 250. Empujar la rama o partirla en PRs encadenadas queda como decisión del humano.
- **L9 (ronda de corrección tras el verificador independiente).** Un `gentle-ai-verify` muestreó 43
  citas en los 29 documentos. Resultado: una afirmación falsa (el diagrama de
  `docs/features/simulation-preview/flows.md` atribuía `buildLayerPaths` a `boardView.ts`, donde no
  existe: vive en `BoardCanvas.svelte:90`, `:277`), cuatro citas desalineadas por una línea y las
  tres del manifiesto generado. Las tres unidades implicadas volvieron sobre sus archivos y el
  commit de corrección arregla 20 citas más que el barrido encontró por el camino. Gate tras la
  ronda: `docs-check.mjs` 13 hallazgos, los 13 de `docs/old/`, y `scripts/check-docs.sh` →
  `markdown links ok: 234 files`.
- **L10 (revisión nativa: dos candidatos rechazados, dos unidades medidas y una aprobada).**
  `assess` sobre la rama entera devolvió `reviewDue: true` (`high_risk`, por
  `docs/security/data-classification.md` como `hot_path` con señal `security`). El START del
  candidato completo se detuvo en preflight con `lens_context_budget_exceeded` (30 rutas, 2.403
  líneas; linaje `review-38f7079c4efb33bf`, `mutation_outcome: not_started`, sin autoridad). Se
  reintentó con `base-ref` en `a9c3ae3` para aislar el contrato IPC: la proyección siguió siendo
  `base-ref..HEAD`, 24 rutas, y volvió a detenerse (linaje `review-3e374bbbb66dfbe1`). El camino que
  sí funciona es el que nombra el propio proveedor: dejar el candidato reducido en el árbol. Con
  `12eabe1` en `HEAD` detachado y `base-ref a9c3ae3`, `assess` da `risk: passive`,
  `reviewDue: false`, `non_executable_only`: un commit que solo toca Markdown no debe revisión
  nativa. Con `5b287ac` detachado y `base-ref 6540cee`, la revisión corrió completa y **aprobó**
  (`review-6b75aa2958954e3e`, lentes riesgo y legibilidad, dos corridas de revisor, autoridad
  quemada, `delivery: ordinary-repository-policy`) con dos hallazgos **no bloqueantes**: R2-001
  (`threat-model.md:88-92`, la confirmación del import destructivo se describe a la vez como
  frontera existente y como no impuesta) y R2-002 (`threat-model.md:106`, la fila nueva de B2 mete
  en la tabla un comando sin argumentos cuando la regla de selección de esa tabla es comandos que
  aceptan una ruta o un id del frontend). Quedan como trabajo posterior, no como corrección de este
  candidato. El árbol volvió a la rama después de cada corrida.
- **L11 (los dos hallazgos R2 de L10: uno era corrección real, el otro ya estaba cerrado).** R2-002
  era real: el intro de B2 decía que la tabla lista «los que aceptan una ruta o un id del frontend»
  y la misma tabla incluye `board_geometry`, cuyo argumento de confianza es «ninguno: lee el
  documento del host». La frase ahora enuncia la regla que cumplen las doce filas —recibe algo del
  frontend (una ruta, un id, un valor) o, sin argumento, lee el estado del host y lo publica— y
  nombra los comandos que la tabla no desarrolla, para que la lista no pretenda ser el registro
  entero. Se comprobó fila por fila contra `src-tauri/src/lib.rs:2266`–`:2303`: las once que reciben
  algo lo declaran en la firma (`open_document` `path`, `open_board_sources` `path`,
  `save_document` `path: Option<String>`, `cam_program` `post_path`, `cam_program_write`
  `post_path`/`out_path`, `layer_set_visible` `layer_id`/`visible`, `tool_detail` `id`,
  `tool_library_save`/`_create`/`_duplicate` `id` y campos, `tool_library_import`
  `path`/`mode`/`expected_fingerprint`, `tool_library_import_peek` `path`, `tool_library_export`
  `path`) y `board_geometry` (`lib.rs:286`) no recibe nada y lee el documento bajo el `AppState`.
  Ninguna fila sobra.
  R2-001 no era corrección pendiente: la cerró la tarea 136 en `d9e8b18`, que reescribió a la vez
  el párrafo de B1, la conclusión de B5 y el hueco 5. Aquel árbol describía el `ask` como «frontera
  de B1» y acto seguido como garantía superada («pero ya no es la única garantía»; «el host ya no
  confía en ella»); hoy B1, B5, el resumen de huecos y la pregunta abierta dicen lo mismo —el `ask`
  es una frontera de la interfaz y la huella cierra la omisión accidental, no acredita que una
  persona haya confirmado—, así que no se toca ni una línea de esa zona. `ca4dc85`, el otro commit
  de 136, solo toca `docs/features/tool-library/flows.md`. La corrección de R2-002 queda en el
  árbol, sin commit.
- **L12 (revisión nativa del cierre de R2, observada).** Informe: **aprobada**. Linaje
  `review-259d0b5561f2c92e`, tier `high`, lentes riesgo y legibilidad sobre 2 archivos y 137
  líneas, dos corridas de revisor, autoridad quemada. Un hallazgo **no bloqueante** de legibilidad
  (R2-001, `docs/security/threat-model.md:97-103`): la regla de selección de la tabla B2 no declara
  de forma reproducible por qué `toolpath_*` y `geometry_*` quedan fuera aunque reciban ids y
  valores; la frase da la razón —solo mueven estado en memoria— pero no la enuncia como criterio.
  Queda como trabajo posterior: corregirlo exige reabrir la página de seguridad y su revisión por un
  matiz de redacción, y el parent decidió no hacerlo en esta unidad. Se registra aquí en vez de
  perderse.
- **L13 (R2-001 de L12 cerrado, por la regla).** `docs/security/threat-model.md` ya no enumera ramas
  de argumento: enuncia el criterio de la tabla B2 por lo que el argumento alcanza. Entra la fila
  cuyo argumento nombra algo que está fuera del documento abierto —una ruta del sistema de archivos,
  un `.pp`, un id de la biblioteca de herramientas, que vive en `tools.sqlite`— o la del comando
  que, sin argumento, publica la geometría del documento en primitivas 2D (`board_geometry`).
  `toolpath_*` y `geometry_*` quedan fuera porque un id de entidad, de capa o de toolpath direcciona
  algo que ya está dentro del documento que la página tiene abierto: su peor caso es un documento
  inválido, que `Document::validate` rechaza al cargar y antes de guardar, y eso es integridad del
  documento. `layer_set_visible` entra por lo que envía, no por lo que nombra: un id de capa que el
  host publicó y la bandera `visible` que él mismo publica, sin contenido escrito por la página,
  mientras `geometry_*` manda desplazamientos, tolerancias y el número desde el que se acuñan ids
  nuevos (`src-tauri/src/lib.rs:511`). Comprobado fila por fila contra
  `src-tauri/src/lib.rs:2266`–`:2303` y contra las familias excluidas: las doce filas quedan
  justificadas, y `update_settings` —que la frase anterior metía por «un valor» sin nombrarlo nunca—
  queda declarado de B7, que es donde se documenta `settings.json`. El ítem de `## Pendiente` se
  retira: un mantenedor ya puede decidir si un comando nuevo pertenece.
- **L14 (la desviación aceptada: la fila de `layer_set_visible` sale de B2).** La revisión nativa del
  criterio (`review-2c20563a4864dd3c`) lo aprobó con un aviso correcto: la tercera razón que admitía
  `layer_set_visible` —«solo envía valores que el host publicó»— obligaba a re-derivar una excepción
  por cada comando nuevo, así que la regla no decidía la pertenencia. El parent decidió que gana la
  regla: la fila sale de la tabla porque un id de capa y un booleano que el propio host publicó,
  escritos sobre un flag del documento abierto, no cruzan ninguna frontera que las mutaciones
  `geometry_*` excluidas no crucen ya, y la tercera cláusula desaparece del criterio sin explicar la
  ausencia. Corregidos con ella los dos conteos que dependían del número de filas —«once de las doce»
  pasa a «diez de las once», en el arranque del paseo y en su cierre— y retirada del paseo la mención
  de `layer_set_visible`; el comando sigue documentado donde le corresponde, en `docs/api/tauri-ipc.md`
  y en `docs/features/document-workspace/`. Es la aceptación de la desviación que la entrega de L13
  marcó, no un hallazgo nuevo de la revisión.

## Pendiente

- _(R2-001 de L12 cerrado en L13: el criterio de inclusión de la tabla B2 está enunciado por lo que el
  argumento alcanza y comprobado fila por fila contra el `invoke_handler`.)_
