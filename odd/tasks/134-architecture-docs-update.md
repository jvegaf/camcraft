# 134 — Actualización del árbol `docs/` contra el código acumulado desde `4b193bf`

Trae el árbol de `docs/` al día con los 72 commits que entraron desde que se verificó (`4b193bf`):
`docs-check.mjs` acusa 21 documentos `stale` con lista `changed`, cuatro que declaran un `verified`
(`7a02ad1`) que no es un commit de este repositorio, y un `sources` que nombra un archivo de código
ya borrado. El trabajo es del comando `update` de la skill `architecture-docs`.
Estado: **en curso**.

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
| T1  | `docs/architecture/` (contexto, contenedores, despliegue, NFR) y `docs/operations/{deploy-and-rollback,local-setup}.md`: ruta `/tool-library`, `board_geometry.rs`, `cam-store::tool_edit`, `StartScreen` borrado, y el `verified` inexistente. | S1-S10   | pendiente | —      |
| T2  | `docs/api/tauri-ipc.md`: los `#[tauri::command]` que entraron y cambiaron en `src-tauri/src/lib.rs`.                                                      | S1-S10   | pendiente | —      |
| T3  | `docs/features/tool-library/`: la ventana de librería, las acciones del detalle (tipo, duplicar, import/export) y la edición de geometría.                | S1-S10   | pendiente | —      |
| T4  | `docs/features/document-workspace/` y `docs/features/board-import/`: flujo import-first, vista 2D por capa, visibilidad de capa y la fuente inexistente.   | S1-S10   | pendiente | —      |
| T5  | `docs/features/{cam-authoring,simulation-preview,toolpath-generation-post}/` y `docs/operations/config.md`.                                                | S1-S10   | pendiente | —      |
| T6  | `docs/security/{data-classification,threat-model}.md`, `docs/glossary.md` y `docs/README.md`.                                                              | S1-S10   | pendiente | —      |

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
