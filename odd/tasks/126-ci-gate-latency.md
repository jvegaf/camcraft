# 126 — el `gate` tarda 17 minutos y 696 s son un solo paso

El `gate` de CI tarda ~760 s, de los cuales **696 s son `cargo test --workspace`**; todo lo demás junto suma
~75 s. Un PR que solo toca `src/**` —como el #6— o solo markdown —como el #7— paga los mismos 12 minutos de
suite Rust. Estado: `delivered`.

- `.github/workflows/ci.yml`
- `scripts/tests/ci-workflow.sh`
- `scripts/ci-changed-paths.sh`
- `scripts/tests/ci-changed-paths.sh`
- `scripts/test-worktree-tooling.sh`
- `odd/tasks/126-ci-gate-latency.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `.github/workflows/ci.yml` — la forma del `gate`
- `scripts/tests/ci-workflow.sh` — el contrato del workflow, que hoy es un test
- `scripts/ci-changed-paths.sh` y su test — detección de cambios para L2
- `scripts/test-worktree-tooling.sh` — solo si hay que registrar el test nuevo
- `odd/tasks/126-ci-gate-latency.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (la medición).** Run `47594341770`, job `gate`, 760 s totales: **`Run Rust tests` 696 s**,
  `Install Linux dependencies` 21 s, `Cache Cargo` 15 s, `Run frontend tests` 12 s, el resto ~16 s. Dentro
  del paso: **122 binarios de test** y 130 líneas `test result`. El cache de Cargo **acierta**
  (`Cache hit for: v0-rust-gate-Linux-x64-…`, restaurado en 13 s) y el paso igual tarda 12 minutos.
  **Lo que no está medido: cuánto es compilar y cuánto es correr.** Esa es la primera cosa que hay que poder
  leer.
- **S2 (la premisa, corregida).** El repo es **público**: los minutos de Actions en runners estándar son
  gratis e ilimitados, así que no hay cuota mensual que gastar mientras siga así. Si pasara a privado, la
  cuenta es 2 000 min/mes ÷ ~12,6 min por corrida ≈ **158 corridas por mes**. El objetivo de esta ficha es
  **latencia y concurrencia**, no plata: 17 minutos de feedback cuestan más que los minutos.
- **S3 (lo elegido por el owner, verbatim).** «Todo · L1+L2+L3+L4» — las cuatro palancas juntas:
  **L1** partir el paso en build y run para medir; **L2** no correr Rust cuando no cambió Rust;
  **L3** repartir la suite en jobs paralelos; **L4** cache y linker baratos.
- **S4 (los invariantes del workflow no se rompen).** `scripts/tests/ci-workflow.sh` es el contrato y sigue
  verde: un solo tronco (`push` y `pull_request` sobre `master`), `parity`/`bench`/`perf` sólo por
  `workflow_dispatch`, los nombres `gate`, `parity`, `bench`, `perf` intactos porque **un job es un status
  context**, el `gate` corre el gate de estados de GAPS sin silenciarlo, y nada se traga un fallo con
  `continue-on-error` ni `|| true`. Los comentarios del workflow son la evidencia escrita de esas reglas: se
  actualizan, no se borran.
- **S5 (L2 falla abierto: ante la duda, corre).** El salteo de Rust se decide por los paths cambiados. Si el
  diff no se puede determinar —push forzado, rama nueva, base ausente, `before` no alcanzable— **se corre
  Rust igual**. Nunca se saltea por no saber. La lista de paths que dispara Rust es generosa y explícita
  (`Cargo.toml`, `Cargo.lock`, `.cargo/**`, `rust-toolchain.toml`, `src-tauri/**`, `fixtures/**`, `scripts/**`, `.github/**`, `justfile`), y un
  assert en `ci-workflow.sh` fija que exista, en vez de quedar como convención oral.
- **S6 (L3 no deja huecos).** Si la suite se reparte por crate, **un crate nuevo sin shard falla el gate**, no
  duerme para siempre: un guard compara los crates de los shards contra `cargo metadata` (members menos las
  exclusiones ya decididas: `cam-ui` y `cam-desktop`) y exige **cobertura completa y disjunta**, con su test
  local en `scripts/tests/`. Un doctest roto también tiene que seguir fallando: si el runner de tests no
  corre doctests, hay un paso que los corre.
- **S8 (decisión del owner sobre `parity`, verbatim).** «Mover `parity` al job dispatch-only». Los cuatro
  tests de `src-tauri/crates/cam-geom/tests/parity.rs` —integridad del corpus: 6 boards, 8 roles por board,
  provenance y goldens— medidos en **696 s de los 945 s** de ejecución del shard `rust-a`, dejan de correr en
  cada push y pasan al job `parity`, que hoy sólo imprime un placeholder de migración y se dispara a mano.
  El costo es explícito y no se disimula: **un corpus roto ya no se detecta en cada PR**, sólo cuando un
  humano despacha `parity`. Los comentarios del test y del workflow tienen que decir eso con esas palabras,
  no dejar la impresión de que nada cambió.
- **S7 (cierre con evidencia).** `just test-tooling` verde; el `gate` del PR verde; **y una medición real del run del PR**
  (tiempos por job y por binario de test, sacados de la API de Actions) con el resultado en este documento.
  Un cambio de CI no se declara exitoso con verde local. **Corrección: un `pull_request` corre el `ci.yml`
  del propio PR** (el merge ref), no el de la rama base, así que la medición existe ya en el run del PR —
  no hay que esperar al merge.

## Tasks

| ID  | Tarea                                                                                                           | Specs  | Ruta   | Commit |
| --- | --------------------------------------------------------------------------------------------------------------- | ------ | ------ | ------ |
| T1  | Medición legible: partir build y run, y dejar los tiempos por paso en el log                                    | S1, S3 | worker | —      |
| T2  | L2: detectar paths cambiados, fail-open ante la duda, con su test local                                         | S5     | worker | —      |
| T3  | L3: repartir la suite con guard de cobertura contra `cargo metadata` y paso explícito de doctests               | S6     | worker | —      |
| T4  | L4: `CACHE_ON_FAILURE`, `shared-key` y linker rápido                                                            | S3     | worker | —      |
| T5  | Extender `ci-workflow.sh` a los invariantes nuevos y actualizar los comentarios de política del workflow        | S4     | worker | —      |
| T6  | Cierre: `just test-tooling`, gate verde, medición real post-merge, verificador independiente                    | S7     | parent | —      |
| T7  | Mover `parity` al job dispatch-only: `#[ignore]` en sus 4 tests, job `parity` que los corre, comentarios al día | S8     | worker | —      |

## Log

- **L1 (pedido del owner, verbatim).** «nene los CI llevan 17 min,si no los optimizamos vamos a gastar la
  cuota gratuita mensual». Y ante el menú de alcance, eligió **«Todo · L1+L2+L3+L4»**.
- **L2 (la medición que abrió la ficha).** `gh api .../jobs` sobre el run del `gate`: 760 s, y `Run Rust
  tests` = 696 s. `gh run view --log --job`: 122 binarios de test, cache de Cargo **restaurado con éxito**
  (`Cache hit for: v0-rust-gate-Linux-x64-…`) y el paso igual en 12 minutos. La conclusión que falta —
  compilar vs correr— es justamente lo que L1 tiene que volver medible.
- **L3 (la corrección de la premisa).** El repo es público (`gh repo view` → `visibility=PUBLIC`), así que los
  minutos son gratis e ilimitados en runners estándar; la cuota de 2 000 min/mes aplica si pasa a privado
  (≈158 corridas). Se dejó escrito porque cambia el criterio: acá se optimiza latencia, no gasto.
- **L4 (por qué no se toca `gate`'s name).** `ci-workflow.sh` y los comentarios del workflow coinciden: el
  nombre de un job **es** su status context, y renombrarlo borra en silencio cualquier requisito futuro
  construido sobre él. `gate` sobrevive como paraguas; los jobs nuevos (frontend, shards de Rust, changes)
  cuelgan de él vía `needs`.
- **L6 (verificación independiente: cuatro hallazgos, uno bloqueante).** El verificador reprodujo la matriz de
  fail-open entera (13 casos, incluidos force push, `before` inalcanzable, clon shallow y directorio sin git),
  comparó los shards contra `cargo metadata` (16 crates esperados, unión exacta, disjuntos, y un crate nuevo
  de prueba que efectivamente rompe el gate), comprobó que el `--doc` es load-bearing (un doctest roto falla
  con `--doc` y pasa con `--lib --bins --tests`) y que la equivalencia de targets con el comando viejo es
  113 == 113. Sobre el contrato: **cero aserciones previas debilitadas o borradas** (las 34 etiquetas de
  baseline están entre las 88 actuales, y 10 mutaciones negativas dan rojo cada una).
  Lo que falló fue la **política escrita**: el comentario de `gate` afirmaba que el fallo barato «sigue
  llegando en segundos», y con `needs:` eso dejó de ser cierto — `gate` arranca después del job más lento.
- **L7 (la reparación devolvió la propiedad en vez de retocar la prosa).** Se agregó un job **`policy`** sin
  `needs` ni instalaciones (checkout + chequeo de forma + gate de GAPS, lo mismo que `gate` corre adentro)
  para que un fallo barato vuelva a llegar en segundos; `gate` lo espera y su veredicto lo juzga con
  `must_run=yes`. Se restauró la frase de política que había quedado borrada (el gate documental completo
  vive en `scripts/check.sh`), se sumaron a `RUST_PATHS` los dos inputs que faltaban (`.cargo`,
  `rust-toolchain.toml`: un cambio en cualquiera contestaba `rust=false`) y se pinearon los probes que el
  verificador dejó sin commitear: shard cancelado, borrado de un fuente Rust, y prefijo que no debe disparar.
  **Regresión reparada de paso:** al mergear #7 después de #6, el índice volvió la fila 124 a `in_progress`
  pisando el `delivered` que había puesto `194f088`, y la fila 126 se perdió en el rebase. Las dos quedaron
  bien acá. Es el daño que el cruce de dos PRs sobre la misma tabla produce sin conflicto visible.
- **L8 (proceso).** El primer intento de esta unidad —cuatro arreglos en tres archivos— se colgó sin tocar
  nada: unidad demasiado grande para un payload. Partida en dos (`policy` + paths, después contrato + índice)
  cerró sin drama. El árbol estaba limpio tras el cuelgue, verificado antes de relanzar.
- **L5 (riesgo declarado).** `Risk: item 5` — es entrega/entorno: se cambia cómo se decide qué corre en CI, y
  un path list corto o un shard incompleto produce verdes que no verifican nada. Por eso S5 (fail-open),
  S6 (guard de cobertura) y T6 (verificador independiente + medición post-merge).
- **L9 (revisión nativa: `approved`, y un hallazgo real que el refuter acertó en descartar).** Linaje
  `review-caedc730d744e057`, lentes `risk`/`resilience`/`reliability` + refuter: `approved` y ack consumido.
  Hallazgo `CRITICAL` de reliability: el guard de cobertura corre `cargo metadata` en `policy` y `gate`, que
  no instalan toolchain, así que «en un runner sin Cargo el gate rompe todo». **Refutado con razón**, y lo
  verifiqué contra la fuente: los runner images de GitHub traen Rust y Cargo preinstalados (las notas de
  image listan `Rust Tools / Cargo`), y si alguna vez dejaran de traerlos el guard falla **en voz alta**
  (`fail "cargo is not available: …"`, exit distinto de cero), nunca aceptando una lista de shards vacía.
  Queda como dependencia documentada del runner, no como riesgo abierto.
  Los otros dos —`R3-002` y `R4-001`, los dos lentes coincidiendo— eran **reales y del mismo defecto**: el
  script probaba el diff una vez y lo **volvía a leer** sin mirar el estado de esa segunda lectura, así que
  un fallo transitorio dejaba la lista de paths vacía y contestaba `rust=false no-changes`: verde silencioso
  sobre un cambio que tocaba Rust, justo lo que S5 prohíbe. Se arregló leyendo el diff **una sola vez** a un
  archivo temporal con su estado chequeado; el fail-open existente se mantiene igual.
  Se pineó con un stub de `git` que cuenta invocaciones: un solo `diff`, y si esa única lectura falla, la
  respuesta es `rust=true diff-failed`. Dato que salió de acá: el caso `diff-failed` existía en el script
  pero **ningún test lo cubría**.
  \n- **L10 (medición real del run, y el hallazgo que cambia el plan).** Run `47603772484` del PR #8, todo verde:
  `policy` **7 s**, `changes` 4 s, `frontend` **39 s**, `rust-b` **138 s**, `gate` **13 s** (era 760 s), y
  **`rust-a` 1 106 s** — total 1 134 s, o sea **prácticamente igual que los 1 116 s de antes**. El reparto
  por crate no balancea nada, y la medición por binario de test dice por qué:
  `parity` **696 s con 4 tests** (62 % del gate), `region_offset` **193 s con 18**, y el resto del workspace
  entre 0 y 21 s. `cam-geom` sola es 930 s de los 944 s atribuidos.
  **Compilar contra correr, medido por primera vez:** el build de shard es 114 s y la ejecución 945 s, así que
  el costo está en correr tests, no en compilar. Y el primer dato mata mi hipótesis de sharding: partir el
  workspace 9/7 por cantidad de crates no acerca nada al objetivo, porque el peso no está en la cantidad de
  crates sino en dos binarios de test de `cam-geom`.
  **El hallazgo de fondo:** `parity` es un test **estructural del corpus** —6 boards, 8 roles por board,
  provenance y goldens— que corre en cada push, mientras el job `parity` del workflow sigue siendo un
  placeholder de migración que sólo se dispara a mano. O sea que el gate que el repo cree deshabilitado corre
  igual, adentro de otro job, y es el 62 % del tiempo de CI. `region_offset` (193 s) es el segundo.
  Lo que este cambio **sí** entregó, medido: el paraguas pasó de 760 s a 13 s, el fallo barato vuelve a
  llegar en 7 s, el frontend corre en paralelo, y la decisión de qué corre tiene fail-open con guard de
  cobertura. Lo que **no** entregó es latencia, y la razón está medida.
- **L11 (decisión del owner: `parity` afuera, foco en UX).** «de momento vamos a dejar parity fuera, porque nos
  vamos a centrar en UX». Se deja como está: los cuatro tests fuera del gate de PR, corriendo sólo por
  dispatch. **No se agrega cron ni `push` a `master` filtrado por paths de corpus**: la red de integridad no
  depende de un recordatorio automático mientras el foco esté en UX, y eso quedó escrito acá para que no se
  descubra por sorpresa el día que un corpus entre roto. Es reversible cuando el foco vuelva al pipeline CAM.

- **L12 (cierre, con los números finales).** Mergeado en `a8ba029` (PR #8) y el arnés visual en `f5e1b57`.
  Medición sobre runs reales, no proyecciones:
  |                                                                                                            | antes            | después                                    |
  | ---------------------------------------------------------------------------------------------------------- | ---------------- | ------------------------------------------ |
  | `gate` como job                                                                                            | 760 s            | **5–13 s** (paraguas)                      |
  | run completo del PR                                                                                        | 1 116 s (18m36s) | **390 s** (#8) y **415 s** (#10, con Rust) |
  | `rust-a`                                                                                                   | 1 106 s          | 345–396 s                                  |
  | `frontend`                                                                                                 | dentro del gate  | 32–40 s, en paralelo                       |
  | `policy` (fallo barato)                                                                                    | —                | 5–7 s                                      |
  | Lo que se entregó: paraguas con nombres intactos y veredicto que distingue salteado-debido de rojo;        |
  | decisión de qué corre con fail-open de 7 formas; shards con guard de cobertura contra `cargo metadata`;    |
  | doctests en paso propio; `cache-on-failure`; `lld`; y `parity` fuera del gate de PR por decisión del owner |
  | (L11), corriendo por dispatch —probado: 820 s y **verde** donde ahora vive—.                               |
  | **Lo que sigue pendiente y es de otro foco:** `region_offset` (193 s) es el próximo costo real; el `bench` |
  | despachado falla por la regresión de NCC que el propio workflow documenta; y la latencia de `rust-a` sigue |
  | dominada por dos binarios de test de `cam-geom`, no por la cantidad de crates.                             |
