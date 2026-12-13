# 142 — Deuda técnica por clase: registro, política y gate

El humano propuso «ir saldando las deudas según van saliendo, porque luego acumularlas todas es
peor». El fondo es correcto y el tramo 1 midió su límite: pagar todo en el momento también cuesta —
perseguir las citas `path:line` por tarea costó tres turnos de writer para reescribirlas al día
siguiente. Esta ficha convierte la política acordada (**cuatro clases, cada una con su momento de
pago**) en algo que un agente futuro no pueda ignorar por olvido: un registro con forma, una política
escrita donde se lee primero, y un gate mecánico que falla cuando aparece una deuda que nadie anotó.

## Surfaces

- `AGENTS.md`
- `odd/debts.md` (nuevo: el registro)
- `docs/` (la política, en la página que corresponda al método)
- `scripts/check-debts.sh` (nuevo), `scripts/check.sh`, `scripts/tests/`
- `.github/workflows/ci.yml`

## Specs

- **S1 · Las cuatro clases.** La política publicada define las cuatro clases con su momento de pago y
  su criterio de desempate. Origen: decisión del humano del 2026-12-13 y la medición del tramo 1
  (ficha 141, L10/L14). Clase 1: lo que el cambio deja falso y **ningún gate ve** — se paga en la
  misma unidad. Clase 2: lo mecánico y regenerable que un gate detecta — se paga en lote, en una
  frontera natural. Clase 3: lo más grande que la unidad — se anota al instante y se paga cuando se
  pueda. Clase 4: lo que **rompe el instrumento** — se paga primero, aunque sea ajeno. Desempate: lo
  que no encaja en 1–4 no es deuda, es alcance, y merece su ficha antes de tocar código.
- **S2 · Donde un agente lo lee primero.** `AGENTS.md` lleva la política en forma resumida y apunta al
  registro, porque es el archivo que cualquier agente lee al entrar. Origen: «que guíe / exija a los
  futuros agentes que toquen el código».
- **S3 · Un registro con forma, no una lista de deseos.** `odd/debts.md` tiene una fila por deuda con:
  id estable, clase (1–4), qué la produce, tamaño estimado, evidencia (`path:line` o comando), dónde
  se paga (ficha/ola) y estado. Una deuda sin esos campos no está anotada.
- **S4 · El gate.** `scripts/check-debts.sh` corre desde `scripts/check.sh` y desde CI, y falla
  cuando: (a) aparece un marcador de deuda (`TODO`, `FIXME`, `XXX`, `HACK`) en un archivo rastreado
  sin una fila en el registro que lo nombre por id; (b) una fila del registro no tiene los campos de
  S3 o repite id; (c) una fila marcada `pagada` sigue teniendo su marcador en el árbol. El gate nace
  **verde**: el árbol actual no tiene marcadores sin registrar, y si tuviera alguno, entra al registro
  en el mismo cambio.
- **S5 · El registro arranca con las deudas reales de hoy.** `check.sh` sin `--workspace` (clase 4),
  `biome check .` rojo en `master` mientras CI no corre biome (clase 4), los dos tests de
  `cam-ui --test shell` que fallan desde `ed02b4e` (clase 4), y el fixture `%ADD10P` que falta en
  `fixtures/corpus/` y bloquea la tercera cláusula de `G-IMP-01` (clase 3). Cada una con su evidencia
  medida, no con una impresión.
- **S6 · El gate se prueba a sí mismo.** `scripts/tests/` gana casos que demuestran que
  `check-debts.sh` falla ante un marcador sin fila, ante una fila incompleta, ante un id repetido y
  ante una fila `pagada` cuyo marcador sigue vivo — y que pasa sobre el árbol real. Un gate sin
  prueba es una opinión con `exit 1`.

## Tasks

- **T1 · S2, S3, S5** — política en `AGENTS.md` y `docs/`, y el registro con las cuatro deudas de hoy,
  cada una con la evidencia que ya está medida en la ficha 141. Route: writer. Commit: sí.
- **T2 · S4, S6** — `scripts/check-debts.sh`, su cableado en `check.sh` y en CI, y los casos de
  `scripts/tests/`. Route: writer. Commit: sí (Riesgo item 5: toca el gate de todos).

## Log

- **L1** — «Vamos a llevar una metodología de ir saldando las deudas según van saliendo, porque luego
  acumularlas todas. Creo que es peor. Tú qué opinas.» seguido de «me parece genial esas tres clases,
  guardalo en memoria y crea algun gate trigger o lo que sea que guie / exija a los futuros agentes
  que toquen el codigo» (2026-12-13).
- **L2** — El orquestador respondió con la distinción que el tramo 1 había medido: la deuda es barata
  cuando el instrumento la detecta y cara cuando es muda. De ahí las cuatro clases (S1) y el desempate.
  La clase 4 existe por un caso concreto de esta sesión: `check.sh` corría `cargo test` sin
  `--workspace`, así que el gate local nunca ejecutó los tests de las crates miembro y varios verdes
  salieron de una suite incompleta.
- **L3** — Guardado en Engram como `camcraft/debt-policy` antes de escribir una línea, para que la
  política sobreviva a la sesión aunque el gate tarde en aterrizar.
- **L4** — Las deudas de clase 4 no son independientes: **la 1 depende de la 3.** Agregar `--workspace` al
  paso de Rust de `check.sh` hace que el gate corra también `cam-ui`, y hoy eso son dos tests rojos — o sea
  que pagar la 1 sin la 3 deja el gate rojo para todo el mundo, que es exactamente lo que un gate nuevo no
  puede permitirse. Orden de pago: primero los dos tests de `cam-ui`, después el `--workspace`, y recién
  entonces la decisión sobre biome (de la que todavía no sé si el pago es arreglarlo o sacarlo del gate
  local con una razón escrita). Queda así también como evidencia de por qué el registro necesita el campo
  «dónde se paga»: sin él, estas tres parecen tres tareas sueltas cuando son una cadena.
- **L5 — entregada (2026-12-13).** T1 aterrizó en `c4f98bc` (la política en `AGENTS.md`, la versión larga
  en `docs/operations/tech-debt.md` y el registro con las cuatro deudas de hoy) y T2 en `fef1d65`: el gate
  es `scripts/check-debts.sh`, corre desde `scripts/check.sh:20` y desde el job `policy` de CI
  (`.github/workflows/ci.yml:183`), y `scripts/tests/debts.sh` demuestra que falla por cada razón que
  declara. La política pagó lo que su propia cadena (L4) permitía: `DEBT-003` quedó **pagada** al retirarse
  `cam-ui` en la ficha 143 (`d7568dc`) y `DEBT-001` quedó **desbloqueada**, aunque todavía no pagada
  porque `scripts/check.sh` sigue sin `--workspace`. Y produjo una deuda nueva, `DEBT-005`: el `justfile`
  excluye dos crates que ya no existen. De las cinco filas, una sola está `pagada` (`DEBT-003`); la otra
  que se movió, `DEBT-001`, quedó `abierta` con su bloqueo nombrado como resuelto.
