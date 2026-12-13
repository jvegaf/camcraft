# Deuda técnica — registro

Una fila por deuda, con su evidencia medida al lado y el momento en que se paga. Esta página **es** la
fuente de verdad: la política que decide la clase está en
[`../docs/operations/tech-debt.md`](../docs/operations/tech-debt.md), el resumen que un agente lee al
entrar en [`../AGENTS.md`](../AGENTS.md), y la ficha que las define y les pone un gate,
[`142`](tasks/142-debt-policy-gate.md).

## Forma

Una fila del registro empieza por `| DEBT-` y tiene **siete** celdas, ninguna vacía:

| celda            | contenido                                                                  | lo que un checker puede exigir                                                                              |
| ---------------- | -------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `id`             | `DEBT-` y tres dígitos, sin code span                                      | único en el archivo; se asigna en orden y no se reutiliza ni se renumera nunca, como el número de una ficha |
| `clase`          | `1`, `2`, `3` o `4`                                                        | uno de los cuatro valores, sin code span; es lo que decide el momento de pago                               |
| `qué la produce` | la causa, no el síntoma: qué archivo, qué comando o qué ausencia la genera | no vacía                                                                                                    |
| `tamaño`         | estimación con la unidad dicha (líneas, artefactos, sesiones)              | no vacía                                                                                                    |
| `evidencia`      | `path:line` o un comando reproducible, con el commit donde se midió        | no vacía; lleva al menos un `path:line` o un comando, y el commit de la medición                            |
| `se paga en`     | la ficha, la ola o la unidad concreta                                      | no vacía y distinta de `—`: una deuda sin lugar de pago no está anotada                                     |
| `estado`         | `abierta` o `pagada`, sin code span                                        | uno de los dos valores                                                                                      |

Un checker consume esto sin leer prosa: parte por `|` las líneas que empiezan por `| DEBT-` y exige
siete celdas no vacías, ninguna `—`, `clase` en 1–4, `estado` en `abierta`/`pagada` e `id` único. La
tabla de arriba no se confunde con el registro porque sus filas no empiezan por `| DEBT-`, y este
archivo no lleva ninguna fila de ejemplo por la misma razón: un ejemplo es una fila repetida para el
checker.

**Marcadores.** Un marcador de deuda en el código se escribe `TODO(DEBT-NNN): …` —el id entre
paréntesis es lo que lo ata a su fila— y también `FIXME`, `XXX` y `HACK`. Vale para los archivos de
código (`*.rs`, `*.ts`, `*.js`, `*.svelte`, `*.css`, `*.sh`, `*.yml`, `*.toml`); la prosa que nombra un
token no declara deuda, porque este registro y la política tienen que nombrarlos para definirlos. Una
fila `pagada` no puede conservar ningún marcador que la nombre.

Dos hechos medidos que el gate de la ficha 142 va a tener que digerir, dichos acá para que no los
descubra como sorpresa: el gate de citas excluye `odd/` por ser registro
(`scripts/check-citations.sh:174`), así que la evidencia de estas filas no la verifica
`check-citations.sh` —la verifica quien la reproduce—; y el árbol no tiene hoy ningún marcador de
deuda, salvo dos literales de test que escriben la palabra para negarla
(`scripts/tests/ui-review-svelte.sh:438-441`).

## Registro

| id       | clase | qué la produce                                                                                                                                                                                                                                                         | tamaño                                                                                                       | evidencia                                                                                                                                                                                                                                                                                                                                                                                           | se paga en                                                                                                                                                              | estado  |
| -------- | ----- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| DEBT-001 | 4     | el paso de Rust de `scripts/check.sh` corre `cargo test --manifest-path src-tauri/Cargo.toml`, sin `--workspace`: ejecuta sólo los tests del crate host, así que el gate local nunca corre los de las crates miembro                                                   | una línea de `scripts/check.sh` más la frase de `docs/operations/local-setup.md` que describe el paso        | medido en `08ee286`: `cargo test --manifest-path src-tauri/Cargo.toml` da 2 binarios de test y 128 tests, todos del host; `cargo test --workspace --exclude cam-ui --exclude cam-desktop --no-run` da 125 binarios. El comando del gate está en `scripts/check.sh:54`, la forma completa en `justfile:83-84`                                                                                        | la unidad que toque `scripts/check.sh` (la 142 T2 abre la superficie) y con la forma de `justfile:83-84`; **desbloqueada** desde `d7568dc`, porque DEBT-003 quedó pagada y `--workspace` a secas ya no choca con ningún test rojo | abierta |
| DEBT-002 | 4     | `pnpm lint` (`biome check .`) está rojo en `master` y CI no corre biome en ningún job: el formato no lo mira nadie, así que un árbol rojo con 99 errores de formato es indistinguible de uno limpio para todo lo automático                                            | un lote mecánico (99 arreglos automáticos) y un paso nuevo en `.github/workflows/ci.yml`                     | medido en `08ee286`: `pnpm lint` imprime `Found 98 errors` (y 2 warnings), y `99` con la página del método que agrega esta ficha, que hereda el mismo defecto de frontmatter; `pnpm exec biome check docs/` imprime `Found 62 errors` en 20 páginas, y `63` con esa página nueva; `grep -c biome .github/workflows/ci.yml` da `0`. El script es `package.json:14` y lo invoca `scripts/check.sh:33` | unidad propia, en dos pasos ordenados: primero el lote mecánico, después el paso de CI (al revés, CI nace rojo)                                                         | abierta |
| DEBT-003 | 4     | dos tests de `cam-ui --test shell` reciben `actions: []`: `start::a_recent_row_opens_the_path_it_remembers` y `start::pressing_new_project_on_the_start_screen_starts_one`. Preexistentes, pero mientras estén rojos `cargo test --workspace` no se puede llamar verde | dos tests, causa sin diagnosticar: una sesión corta de diagnóstico antes de poder estimar el arreglo         | medido en `08ee286`: `cargo test -p cam-ui --test shell start::` da `7 passed; 2 failed`, con `actions: []` en los dos tests; ya fallaban en `ed02b4e` (`odd/tasks/141-tramo1-importacion.md:188`). Pagada en `d7568dc`: la crate `cam-ui` se retiró del workspace, así que los dos tests dejaron de existir sin repararse; el defecto que señalaban se encontró y se arregló antes en `225dd0a` (`cam-ui --test shell start::` pasó a 9 passed), y el hallazgo queda escrito en la ficha 143 L2                                                                                                         | ficha 143, T1: la crate se retiró (`odd/tasks/143-retire-egui-shell.md`); el defecto se arregló en `225dd0a`                              | pagada  |
| DEBT-004 | 3     | `fixtures/corpus/` no tiene ningún artefacto que declare `%ADD10P`, y es lo único que bloquea el tercer inciso de `G-IMP-01`: sin ese archivo la cláusula no se puede cerrar con el corpus que hay                                                                     | un artefacto Gerber nuevo y un baseline de FlatCAM medido en el host de referencia (no se puede generar acá) | criterio en `docs/planning/flatcam-parity/07-roadmap-paridad.md:213-215`; medido en `08ee286`: `find fixtures/corpus -name '*.gbr'` lista 48 archivos y `grep -rl '%ADD[0-9]*P' fixtures/corpus` no devuelve nada; el hallazgo y por qué no se agregó en su momento, en `odd/tasks/141-tramo1-importacion.md:88`                                                                                    | la unidad que cierre el tercer inciso de `G-IMP-01` (ficha 141, S3), cuando haya un host que pueda medir FlatCAM-Plus                                                   | abierta |
