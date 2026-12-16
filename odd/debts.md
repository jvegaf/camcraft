# Deuda técnica — registro

Una fila por deuda, con su evidencia medida al lado y el momento en que se paga. Esta página **es** la
fuente de verdad: la política que decide la clase está en
[`../docs/operations/tech-debt.md`](../docs/operations/tech-debt.md), el resumen que un agente lee al
entrar en [`../AGENTS.md`](../AGENTS.md), y la ficha que las define y les pone un gate,
[`142`](tasks/142-debt-policy-gate.md).

## Forma

Una fila del registro es **una línea** que empieza por `| DEBT-` en la primera columna, sin sangría, y
tiene **siete** celdas separadas por `|`, ninguna vacía:

| celda            | contenido                                                                  | lo que un checker puede exigir                                                                              |
| ---------------- | -------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `id`             | `DEBT-` y tres dígitos, sin code span                                      | único en el archivo; se asigna en orden y no se reutiliza ni se renumera nunca, como el número de una ficha |
| `clase`          | `1`, `2`, `3` o `4`                                                        | uno de los cuatro valores, sin code span; es lo que decide el momento de pago                               |
| `qué la produce` | la causa, no el síntoma: qué archivo, qué comando o qué ausencia la genera | no vacía, y ningún guion de relleno                                                                         |
| `tamaño`         | estimación con la unidad dicha (líneas, artefactos, sesiones)              | no vacía, y ningún guion de relleno                                                                         |
| `evidencia`      | `path:line` o un comando reproducible, con el commit donde se midió        | no vacía, y ningún guion de relleno; cada cita entre backticks se resuelve desde la raíz del repositorio    |
| `se paga en`     | la ficha, la ola o la unidad concreta                                      | no vacía, y ningún guion de relleno: una deuda sin lugar de pago no está anotada                            |
| `estado`         | `abierta` o `pagada`, sin code span                                        | uno de los dos valores                                                                                      |

Ninguna de las siete celdas admite un guion por valor, y no sólo `se paga en`: `—`, `–` y `-` son lo
que alguien teclea cuando no tiene el dato, y un relleno no es un valor en ninguna celda. Donde la celda
nombra un conjunto cerrado la regla no cambia de sentido, pero tampoco se relaja: `clase` con `-`
incumple las dos cosas, y un guion en `id` o en `estado` incumple la suya.

Un checker consume esto sin leer prosa, y las decisiones que eso le obliga a tomar están dichas acá para
que no las tenga que inventar: parte por `|` las líneas que empiezan por `| DEBT-` y exige siete celdas
no vacías; un `|` dentro de una celda la parte en dos y la fila pasa a tener ocho, que también es
defecto. El prefijo **es** el filtro, y eso tiene una consecuencia que conviene decir: una línea que no
empieza exactamente por `| DEBT-` —con una sangría delante, con `debt-` en minúsculas, con el prefijo
roto— no es una fila, así que ningún checker puede reportarla como defecto; a quien reporta es al
marcador que la nombra, que queda sin fila y se lee como deuda no registrada. Una fila que se pierde no
avisa; el marcador sí. Un id que conserva el prefijo y no tiene la forma —`DEBT-02`, `DEBT-1`,
`DEBT-1234`— sí se lee como fila, y se reporta como `id` defectuoso. Las celdas se recortan de espacios
en los extremos, y `id`, `clase` y `estado` se comparan tal cual: un code span, un espacio interior o una
palabra de más los rompen. Un id repetido es un defecto en la segunda fila y no cambia lo que el id
significa —la primera fila es la que vale—. La tabla de arriba no se confunde con el registro porque
sus filas no empiezan por `| DEBT-`, y este archivo no lleva fila de ejemplo por la misma razón: un
ejemplo es una fila repetida para el checker.

La salida es la de sus hermanos: un defecto por línea en stderr como `<regla>  <dónde>  <detalle>`,
ordenados por archivo, línea y regla, más una línea de resumen; sin defectos, una línea en stdout con lo
que contó, y código 0. Sólo hay dos veredictos: un registro ilegible es un defecto, no una caída.

**Marcadores.** Un marcador de deuda en el código se escribe `TODO(DEBT-NNN): …` —el id entre
paréntesis es lo que lo ata a su fila— y también `FIXME`, `XXX` y `HACK`, como palabra entera: `DATABASE`
y `TODOX` no son marcadores. El id va **inmediatamente** después de la palabra, sin nada en medio —ni un
espacio—; un marcador sin id, o con un id que ninguna fila lleva, es una deuda que nadie escribió.

Un marcador vive en un comentario, y se lee sólo a partir de donde abre uno en esa línea: `#`, `//`,
`/*` o `<!--`. De ahí salen dos corolarios, y son la regla, no una excusa: una palabra dentro de un
literal de cadena es un dato que el programa compara o imprime, no una declaración sobre el código —por
eso los tests que escriben la palabra para negarla no son deuda—; y una palabra antes del abridor de
comentario es código, no un marcador. Para eso se rastrean las comillas: la doble abre literal siempre, y
dentro de ella la barra invierte el carácter siguiente, como en bash; la simple abre literal sólo cuando
cierra en la misma línea y no nombra un lifetime de Rust (`'a`), porque leer un lifetime como literal
escondería un comentario que sí está. Y una línea que contiene `debts-check: ignore` no se lee: es la
misma salida que `docs-check: ignore` y `citations-check: no-symbol` dan a una página que cita a
propósito, y este gate la necesita porque su propio código y sus propios tests tienen que nombrar las
palabras para definirlas.

**Qué archivos.** Sólo los versionados, según `git ls-files`: una deuda lo es desde que el archivo está
en el índice, no desde que se commitea —un marcador en un archivo preparado y sin commitear cuenta—, y un
borrador que git no ve no es de nadie. Y sólo los de código, por extensión: `*.rs`, `*.ts`, `*.js`,
`*.svelte`, `*.css`, `*.sh`, `*.yml`, `*.toml`. **La lista es exhaustiva, no ilustrativa**: un marcador
en `*.yaml`, `*.mjs`, `*.py` o `*.md` es prosa para el gate, y quien quiera que cuente tiene que ampliar
esta lista primero, porque el gate no adivina qué es código. La prosa que nombra un token tampoco declara
deuda, porque este registro y la política tienen que nombrarlos para definirlos. Una fila `pagada` no
puede conservar ningún marcador que la nombre.

**Evidencia.** El checker no juzga el commit donde se midió —CI hace un clon superficial, y un commit que
no resuelve ahí no dice nada del registro— ni la prosa de una celda, que necesita un lector. Lo que sí
juzga es la parte que ningún otro gate cubre: las citas `path:line` de la celda `evidencia`. Una cita es
un span entre backticks con la forma `path:line` o `path:line-line`, y nada más dentro del span; se
resuelve **desde la raíz del repositorio**, así que una ruta relativa a la página no resuelve; no puede
ser absoluta ni salir de la raíz con `..`; tiene que ser un archivo —un directorio es un defecto— y cada
línea citada tiene que existir en él, con la línea 0 y el rango invertido también fuera. Un span que no
tiene esa forma exacta no se lee como cita, ni para bien ni para mal, y una celda de evidencia que no
lleva ninguna cita no es un defecto: distinguir un comando de una prosa es trabajo de un lector. Lo que
el gate promete es cada cita que la celda sí lleva.

Un hecho medido que hay que digerir: el gate de citas excluye `odd/` por ser registro
(`scripts/check-citations.sh:174`), así que la evidencia de estas filas no la verifica
`check-citations.sh` —la verifica quien la reproduce, y el `path:line` de cada cita, el gate de la ficha
142—. Y el árbol no tiene hoy ningún marcador vivo: en los archivos que el gate lee, las apariciones
que hay son la palabra dentro de un literal, en tests que la escriben para negarla
(`scripts/tests/ui-review-svelte.sh:376-379`) o para probar el gate (`scripts/tests/debts.sh:102`), más
una línea del propio gate que se nombra con `debts-check: ignore` para definir las cuatro palabras
(`scripts/check-debts.sh:22`).

## Registro

| id       | clase | qué la produce                                                                                                                                                                                                                                                         | tamaño                                                                                                       | evidencia                                                                                                                                                                                                                                                                                                                                                                                           | se paga en                                                                                                                                                              | estado  |
| -------- | ----- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| DEBT-001 | 4     | el paso de Rust de `scripts/check.sh` corría `cargo test --manifest-path src-tauri/Cargo.toml`, sin `--workspace`: ejecutaba sólo los tests del crate host, así que el gate local nunca corre los de las crates miembro | una línea de `scripts/check.sh` más la frase de `docs/operations/local-setup.md` que describe el paso | medido en `08ee286`: `cargo test --manifest-path src-tauri/Cargo.toml` daba 2 binarios de test y 128 tests, todos del host; `cargo test --workspace --exclude cam-ui --exclude cam-desktop --no-run` daba 125 binarios. **Pagada** en la ficha 144, T1: `scripts/check.sh:57` corre `cargo test --workspace` y `scripts/tests/gate.sh:44` falla si el flag se cae —observado al escribir la aserción: el `cargo` del fixture registró `cargo test --manifest-path src-tauri/Cargo.toml` y la aserción falló—; `docs/operations/local-setup.md:124` cita la forma nueva. La forma correcta es `--workspace` a secas, no la del `justfile`: los dos `--exclude` nombran `cam-ui` y `cam-desktop`, retiradas en `d7568dc`, así que `cargo` sólo avisa que no están y sale 0 (`DEBT-005`). Medido en esta unidad: el paso pasó de 3 objetivos de test (2 binarios y 1 de doc) y 128 tests en 14,6 s a 141 objetivos (125 binarios y 16 de doc) y 1478 tests, exit 0, en 495 s la primera corrida y 449 s en caliente | ficha 144, T1 (`odd/tasks/144-pay-gate-debts.md`) | pagada |
| DEBT-002 | 4     | `pnpm lint` (`biome check .`) estaba rojo en `master` y CI no corría biome en ningún job: el formato no lo miraba nadie, así que un árbol rojo con 98 errores de formato era indistinguible de uno limpio para todo lo automático | un lote mecánico de formato en 8 archivos de código (7 con `biome check --write`, 1 a mano), una exclusión razonada en `biome.json` y un paso nuevo en el job `frontend` de `.github/workflows/ci.yml` | medido en `08ee286`: `pnpm lint` imprimía `Found 98 errors` (y 2 warnings), y `99` con la página del método que agrega esta ficha, que hereda el mismo defecto de frontmatter; `pnpm exec biome check docs/` imprimía `Found 62 errors` en 20 páginas, y `63` con esa página nueva; `grep -c biome .github/workflows/ci.yml` daba `0`. El script es `package.json:14` y lo invoca `scripts/check.sh:36`. **Pagada** en la ficha 144, T2, con lo medido en esta unidad sobre `5af0e39` más el árbol de trabajo: `pnpm lint` daba `Found 101 errors` en `Checked 392 files` —92 diagnósticos de markdown, todos `format` (63 en `docs/`, 29 en `odd/` y 1 en `src-tauri/crates/cam-geom/benches/README.md`, que realinea la tabla de los benches), 8 en `src/` y 1 en el artefacto generado `.gentle-graph/profile.json`—, y hoy da `Checked 139 files` con exit 0. Lo excluido y por qué: `!**/*.md` (`biome.json:14`), porque el formateador de markdown destruye el frontmatter YAML (`title/owner/sources/verified/status` pasa a lista suelta) y realinea las tablas, y la convención de esas páginas manda; es una regla de tipo de archivo y no de carpeta porque el tercer árbol con tablas es un README dentro de `src-tauri` y porque ninguno de los 92 diagnósticos era `lint`, así que la exclusión no esconde un defecto de código; y `!.gentle-graph` (`biome.json:21`), un artefacto generado que sólo ignoraba un gitignore global de una máquina, así que sólo podía estar rojo en local. Lo arreglado: el lote del formateador sobre 7 archivos de `src/` y un error real de linter a mano, una variable sin usar en `src/lib/components/organisms/ToolLibraryDetail.test.ts:378`. Donde CI lo mira hoy: el paso `Run the biome linter` de `.github/workflows/ci.yml:248-249`, en el job `frontend`, que corre `pnpm lint` —el mismo script del gate local, no un `biome check` escrito a mano— después del `pnpm install` que trae el binario, y `scripts/tests/ci-workflow.sh:1228-1241` falla si el paso desaparece, si se silencia con una alternativa que descarta su código de salida o si queda antes de la instalación | ficha 144, T2 (`odd/tasks/144-pay-gate-debts.md`) | pagada |
| DEBT-003 | 4     | dos tests de `cam-ui --test shell` reciben `actions: []`: `start::a_recent_row_opens_the_path_it_remembers` y `start::pressing_new_project_on_the_start_screen_starts_one`. Preexistentes, pero mientras estén rojos `cargo test --workspace` no se puede llamar verde | dos tests, causa sin diagnosticar: una sesión corta de diagnóstico antes de poder estimar el arreglo         | medido en `08ee286`: `cargo test -p cam-ui --test shell start::` da `7 passed; 2 failed`, con `actions: []` en los dos tests; ya fallaban en `ed02b4e` (`odd/tasks/141-tramo1-importacion.md:188`). Pagada en `d7568dc`: la crate `cam-ui` se retiró del workspace, así que los dos tests dejaron de existir sin repararse; el defecto que señalaban se encontró y se arregló antes en `225dd0a` (`cam-ui --test shell start::` pasó a 9 passed), y el hallazgo queda escrito en la ficha 143 L2                                                                                                         | ficha 143, T1: la crate se retiró (`odd/tasks/143-retire-egui-shell.md`); el defecto se arregló en `225dd0a`                              | pagada  |
| DEBT-004 | 3     | `fixtures/corpus/` no tiene ningún artefacto que declare `%ADD10P`, y es lo único que bloquea el tercer inciso de `G-IMP-01`: sin ese archivo la cláusula no se puede cerrar con el corpus que hay                                                                     | un artefacto Gerber nuevo y un baseline de FlatCAM medido en el host de referencia (no se puede generar acá) | criterio en `docs/planning/flatcam-parity/07-roadmap-paridad.md:213-215`; medido en `08ee286`: `find fixtures/corpus -name '*.gbr'` lista 48 archivos y `grep -rl '%ADD[0-9]*P' fixtures/corpus` no devuelve nada; el hallazgo y por qué no se agregó en su momento, en `odd/tasks/141-tramo1-importacion.md:88`                                                                                    | la unidad que cierre el tercer inciso de `G-IMP-01` (ficha 141, S3), cuando haya un host que pueda medir FlatCAM-Plus                                                   | abierta |
| DEBT-005 | 4     | el `justfile` sigue corriendo `cargo test --workspace --exclude cam-ui --exclude cam-desktop` (`justfile:84`), y las dos crates que excluye las retiró la ficha 143 (`d7568dc`): `cargo` avisa que no están en el workspace mientras el comando sale 0, así que la receta que un agente copia miente en silencio | una línea del `justfile` (quitar los dos `--exclude`) y la nota que `docs/operations/local-setup.md` ya corrigió | medido en `c2cc11a`: `cargo tree --workspace --exclude cam-ui` imprime ``warning: excluded package(s) `cam-ui` not found in workspace`` y sale 0; la receta está en `justfile:84` y la nota que la corrige, en `docs/operations/local-setup.md:138`; **Pagada** en la ficha 146, Tramo 3: la receta de `justfile:84` corre ahora `cargo test --workspace` —la misma forma de `scripts/check.sh:57`—, sin los dos `--exclude` de `cam-ui` y `cam-desktop`, retiradas en `d7568dc`; medido en esta unidad: `./scripts/check-debts.sh` pasa con `debts ok: 7 row(s), 0 marker(s), 17 evidence citation(s)` | ficha 146 (`odd/tasks/146-tramo3-programa-emitido.md`) | pagada |
| DEBT-006 | 3     | el gate de citas salta las referencias de línea que no llevan símbolo junto al número: en el modo estricto `--symbols-strict` las clases de salto son 243 peladas sin ancla, 284 ambiguas y 1 sin ancla legible, y todas cuentan como salto y no como defecto (la lógica del salto en `scripts/check-citations.sh:448-483`, el conteo que imprime en `scripts/check-citations.sh:503-505`), así que ~243 referencias peladas en el árbol de docs nunca se verifican: pueden apuntar a una línea movida y seguir verdes, que es exactamente la forma de clase 1 que se pagó a mano dos veces en el cierre del Tramo 2 | ~243 referencias peladas en el árbol de docs, más 284 ambiguas que el gate también salta; arreglarlo es redactar anclas (una palabra de símbolo junto a cada número) o ampliar el gate | medido en `b92562b`: `./scripts/check-citations.sh --symbols-strict` reporta `citations ok: 2624 verified, 528 skipped (243 bare with no anchor, 284 ambiguous, 1 unanchored), 64 file(s) judged` | una ola de documentación propia, no el cierre del Tramo 2, que ya está cerrando | abierta |
| DEBT-007 | 3     | dos avisos no bloqueantes de la revisión nativa de O18 sobre `optimize_order`: (a) el cableado no tiene test extremo a extremo —los tests de `ordering.rs` prueban el ordenador y su semilla sobre `MoveStream` construidos a mano, no que `cam-cli cutout` emita el programa reordenado cuando el documento pide `optimize_order`, ni que la frontera de drills quede primera en el artefacto real; (b) el ordenador de proximidad es cuadrático y clona cada `Segment` entero por colocación, así que un documento con miles de toolpaths puede estancar el programa del CLI y el camino de render de Tauri | un test e2e en `cam-cli` con dos toolpaths listados en orden caro que afirme el orden emitido, más reescribir el ordenador para ordenar índices sin clonar cada segmento por llamada; entre 100 y 200 líneas | medido en `9ec733a`: los tests que cubren el ordenador son `src-tauri/crates/cam-move/tests/ordering.rs:68-96` y `src-tauri/crates/cam-move/tests/ordering.rs:159` —construyen el stream a mano, ninguno pasa por el comando—; el cableado que ningún test cubre está en `src-tauri/crates/cam-cli/src/commands/cutout.rs:337-345`; el bucle cuadrático con clon por colocación está en `src-tauri/crates/cam-move/src/lib.rs:376-400` (`ordered.push(segments[index].clone())` dentro del recorrido del tour) | una ola posterior del Tramo 3, no la ola que cerró O18 | abierta |
