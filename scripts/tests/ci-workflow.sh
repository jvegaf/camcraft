#!/usr/bin/env bash
# The workflow has one trunk: push and pull requests target `master`, and `parity`/`bench`/`perf`
# only run when a human dispatches them. The job names stay because a job name is the status context:
# renaming one would silently drop any future requirement built on it. No check is required today, and
# `parity`/`bench`/`perf` cannot be required while they are dispatch-only.
#
# Since task 126, `gate` is the umbrella: it waits for `policy`, `changes`, `frontend` and the two
# Rust shards and fails when one of them failed, when a job that had to run was skipped, or when the
# cheap checks it runs itself (this file, the GAPS states gate, the live-docs citations gates) fail.
# A skipped job is only acceptable when the `changes` decision said that work was not needed — a skip
# is not a green.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

CI="$REPO_ROOT/.github/workflows/ci.yml"
PARSED="$WORK/ci.txt"

if [ ! -f "$CI" ]; then
  echo "FAIL  the workflow is missing: $CI" >&2
  echo
  echo "0 passed, 1 failed"
  exit 1
fi

# The workflow is parsed by indentation rather than with PyYAML: this test has to run on a bare shell
# with `grep`/`awk`/`sed`/`python3`, and only a few things are read — the triggers, their branch
# lists, and each job's `name:`/`if:`/`needs:`. Both the flow list (`branches: [master]`,
# `needs: [ changes, rust-a ]`) and the block list (`branches:` plus `- master`) are understood and
# normalized to one token per entry, so the whitespace a formatter puts inside the brackets is not
# something an assertion can trip on.
cat >"$WORK/parse.py" <<'PY'
import re
import sys
from pathlib import Path

items = []
for line in Path(sys.argv[1]).read_text(encoding="utf-8").splitlines():
    text = line.strip()
    if not text or text.startswith("#"):
        continue
    items.append((len(line) - len(line.lstrip(" ")), text))

KEY = re.compile(r"^([A-Za-z0-9_.\"'-]+)\s*:\s*(.*)$")


def key_of(text):
    match = KEY.match(text)
    if not match:
        return None, None
    return match.group(1).strip("\"'"), match.group(2).strip()


def top_index(name):
    for i, (indent, text) in enumerate(items):
        if indent == 0:
            key, _ = key_of(text)
            if key == name:
                return i
    return None


def nested(start):
    base = items[start][0]
    out = []
    for i in range(start + 1, len(items)):
        if items[i][0] <= base:
            break
        out.append(i)
    return out


def immediate(index):
    children = nested(index)
    if not children:
        return []
    indent = items[children[0]][0]
    return [i for i in children if items[i][0] == indent]


def child(index, name):
    for i in immediate(index):
        key, value = key_of(items[i][1])
        if key == name:
            return i, value
    return None


def flow_list(value):
    if not (value.startswith("[") and value.endswith("]")):
        return None
    return [part.strip().strip("\"'") for part in value[1:-1].split(",") if part.strip()]


def sequence(index, value):
    """An ordered list, whatever form it is written in: `[a, b]`, a bare `a`, or `a:` plus `- a`."""
    if value:
        parsed = flow_list(value)
        if parsed is not None:
            return parsed
        if value.startswith(("[", "{")):
            raise SystemExit(f"ERROR: unsupported list form: {value!r}")
        # YAML reads a bare scalar as a one-entry list: `needs: changes` means `needs: [changes]`.
        return [value.strip().strip("\"'")]
    out = []
    for i in nested(index):
        text = items[i][1]
        if not text.startswith("- "):
            raise SystemExit(f"ERROR: unsupported list entry: {text!r}")
        out.append(text[2:].strip().strip("\"'"))
    return out


on_index = top_index("on")
if on_index is None:
    raise SystemExit("ERROR: no top-level `on:` block")

for i in immediate(on_index):
    key, value = key_of(items[i][1])
    if key is None:
        continue
    print(f"trigger_{key}={key}")
    if key in ("push", "pull_request"):
        found = child(i, "branches")
        if found is None:
            continue
        branches_index, branches_value = found
        print(f"{key}_branches=" + " ".join(sequence(branches_index, branches_value)))

jobs_index = top_index("jobs")
if jobs_index is None:
    raise SystemExit("ERROR: no top-level `jobs:` block")

for i in immediate(jobs_index):
    key, value = key_of(items[i][1])
    if key is None or value:
        continue
    print(f"job={key}")
    for j in immediate(i):
        field, field_value = key_of(items[j][1])
        if field in ("name", "if"):
            print(f"{key}_{field}={field_value}")
        elif field == "needs":
            # An ordered list, normalized to one token per job: `[ changes, rust-a ]`, `[changes,
            # rust-a]` and the `- changes` block form all read the same. Which whitespace a
            # formatter chose around the brackets and commas is not something the contract asserts;
            # which jobs the umbrella waits for, and in what order, is.
            print(f"{key}_needs=" + " ".join(sequence(j, field_value)))
PY

if ! python3 "$WORK/parse.py" "$CI" >"$PARSED" 2>"$WORK/parse-err"; then
  fail "the workflow could not be parsed"
  sed 's/^/      /' "$WORK/parse-err" >&2
  summary
  exit 1
fi

value() {
  sed -n "s/^$1=//p" "$PARSED"
}

expect_equal() {
  local label=$1 want=$2 got=$3
  if [ "$want" = "$got" ]; then
    pass "$label"
  else
    fail "$label (expected «$want», got «$got»)"
  fi
}

expect_contains() {
  local label=$1 file=$2 needle=$3
  if grep -Fq -- "$needle" "$file" 2>/dev/null; then
    pass "$label"
  else
    fail "$label (no «$needle» in $file)"
  fi
}

expect_missing() {
  local label=$1 file=$2 needle=$3
  if grep -Fq -- "$needle" "$file" 2>/dev/null; then
    fail "$label (found «$needle» in $file)"
  else
    pass "$label"
  fi
}

# A gate line may not swallow its own failure. `|| true` elsewhere (e.g. a best-effort `lscpu` in the
# host-identity step) is not the gate, so only the lines that invoke a harness are checked.
expect_no_swallow_on() {
  local label=$1 file=$2 needle=$3
  if grep -F -- "$needle" "$file" | grep -Fq -- "||"; then
    fail "$label (the «$needle» line contains a «||» swallow)"
  else
    pass "$label"
  fi
}

expect_no_dead_branch() {
  local trigger=$1 branch dead=""
  for branch in $(value "${trigger}_branches"); do
    case "$branch" in
      dev | feat/*) dead="$dead $branch" ;;
    esac
  done
  if [ -n "$dead" ]; then
    fail "$trigger must not name a dead branch, found:$dead"
  else
    pass "$trigger names no dead branch"
  fi
}

echo "== un solo tronco: push y PR apuntan a master =="
expect_equal "the push trigger targets master" "master" "$(value push_branches)"
expect_equal "the pull_request trigger targets master" "master" "$(value pull_request_branches)"

echo "== ninguna rama muerta recibe trabajo =="
expect_no_dead_branch push
expect_no_dead_branch pull_request

echo "== los nombres de job son status contexts: un rename rompería un requisito futuro =="
for job in gate parity bench perf; do
  if grep -Fxq "job=$job" "$PARSED"; then
    pass "job $job exists"
  else
    fail "job $job is missing from the workflow"
  fi
  expect_equal "job $job keeps its name" "$job" "$(value "${job}_name")"
done

echo "== parity, bench y perf sólo a pedido =="
expect_equal "the workflow can be dispatched by hand" "workflow_dispatch" \
  "$(value trigger_workflow_dispatch)"
for job in parity bench perf; do
  expect_equal "job $job runs only on workflow_dispatch" "github.event_name == 'workflow_dispatch'" \
    "$(value "${job}_if")"
done

# El job `bench` ya no es un placeholder que imprime y sale 0: corre los dos arneses de regresión de
# T2 y la medición de T1, y falla con la regresión (sin `continue-on-error`, sin `|| true`). Se lee
# el bloque del job por indentación, igual que el resto: desde `  bench:` hasta el próximo job.
echo "== el job bench mide de verdad y falla con la regresión =="
awk '
  /^  [A-Za-z0-9_.-]+:[[:space:]]*$/ {
    if ($0 == "  bench:") { inside = 1; next }
    if (inside) { exit }
  }
  inside { print }
' "$CI" >"$WORK/bench-job.txt"

if [ ! -s "$WORK/bench-job.txt" ]; then
  fail "the bench job could not be read from the workflow"
else
  expect_contains "bench runs the cam-geom regression harness" "$WORK/bench-job.txt" \
    "bash src-tauri/crates/cam-geom/benches/check_regression.sh"
  expect_contains "bench runs the cam-ops regression harness" "$WORK/bench-job.txt" \
    "bash src-tauri/crates/cam-ops/benches/check_regression.sh"
  expect_contains "bench publishes the reproducible NCC large-plate measurement" "$WORK/bench-job.txt" \
    "measure_ncc_large_plate_kicad_large_pours"
  expect_missing "bench does not swallow a regression with continue-on-error" "$WORK/bench-job.txt" \
    "continue-on-error"
  expect_no_swallow_on "the cam-geom harness line does not swallow its failure" "$WORK/bench-job.txt" \
    "cam-geom/benches/check_regression.sh"
  expect_no_swallow_on "the cam-ops harness line does not swallow its failure" "$WORK/bench-job.txt" \
    "cam-ops/benches/check_regression.sh"
  expect_missing "bench is no longer the migration placeholder" "$WORK/bench-job.txt" \
    "deshabilitados durante"
  expect_missing "bench does not run the GAPS states gate" "$WORK/bench-job.txt" \
    "check-gaps-states.sh"
  # El baseline es un tiempo absoluto de un i7-10875H de 16 CPUs: el job tiene que negarse a comparar
  # en otro host, no imprimir un número que parezca una regresión de código. El guard vive en el
  # arnés (`--check-host`), así que un host distinto falla con el modelo esperado y el encontrado.
  expect_contains "bench refuses to compare on a host that is not the reference for cam-geom" \
    "$WORK/bench-job.txt" "src-tauri/crates/cam-geom/benches/check_regression.sh --check-host"
  expect_contains "bench refuses to compare on a host that is not the reference for cam-ops" \
    "$WORK/bench-job.txt" "src-tauri/crates/cam-ops/benches/check_regression.sh --check-host"
  expect_no_swallow_on "the cam-geom host guard line does not swallow its failure" \
    "$WORK/bench-job.txt" "cam-geom/benches/check_regression.sh --check-host"
  expect_no_swallow_on "the cam-ops host guard line does not swallow its failure" \
    "$WORK/bench-job.txt" "cam-ops/benches/check_regression.sh --check-host"
fi

# La verdad medida reemplaza el anuncio viejo: los baselines estaban pinneados en la era de la
# regresión de NCC y esa regresión ya no existe. Un comentario que siga anunciando +422 % manda a
# buscar un problema que no está.
echo "== el workflow ya no anuncia la regresión de NCC que no existe =="
expect_missing "the workflow no longer announces the T1 NCC regression" "$CI" "+422 %"
expect_contains "the workflow names the measured NCC change" "$CI" "−55,0 %"
expect_contains "the workflow documents the re-pin mode of the harness" "$CI" "--bless"

# La decisión que hoy toma el gate es por escala, y está pinneada: un bench de microsegundos se mide,
# se imprime y no decide el rojo; uno de 1 ms o más sigue con el 10 % y bloquea. Los números de la
# evidencia (tres corridas del mismo binario) y la corrección del comentario viejo —que un rojo
# concentrado en un bench bloquea «en cualquier host»— también se fijan acá, porque es justo la frase
# que la medición desmintió para los de microsegundos.
echo "== el gate de rendimiento decide por escala, no por una lista de benches =="
for CRATE in cam-ops cam-geom; do
  HARNESS="$REPO_ROOT/src-tauri/crates/$CRATE/benches/check_regression.sh"
  expect_contains "the $CRATE harness declares the 1 ms scale boundary" "$HARNESS" \
    "INFORMATIVE_MAX_MS=1"
  expect_contains "the $CRATE harness reads the measured time from Criterion's interval" "$HARNESS" \
    "time: [low mid high]"
  expect_contains "the $CRATE harness prints an informational bench's change line" "$HARNESS" \
    "[informational]"
  expect_contains "the $CRATE harness exposes the host guard to CI" "$HARNESS" "--check-host"
  expect_contains "the $CRATE harness has an in-place --bless" "$HARNESS" "--bless"
done
expect_contains "the workflow documents the 1 ms scale boundary" "$CI" "es menor a 1 ms"
expect_contains "the workflow cites the microsecond variance as evidence" "$CI" "+16,3 %"

# La receta de re-pin del crate también está pinneada: el procedimiento manual viejo
# (`--save-baseline committed` más un bucle de copia, una sola corrida) es justo el que horneó el
# ruido de una corrida en el baseline e hizo flapear el gate al revés. Lo que se usa hoy es `--bless`
# —copia en el lugar, con git como rollback— y, para un re-pin serio, la mediana de N=3 corridas en
# el host de referencia. El README no puede volver a documentar el procedimiento que falló.
echo "== el README de los benches documenta la receta de re-pin que se usa =="
for CRATE in cam-ops cam-geom; do
  BENCH_README="$REPO_ROOT/src-tauri/crates/$CRATE/benches/README.md"
  expect_missing "the $CRATE bench README drops the removed single-run save-baseline procedure" \
    "$BENCH_README" "--save-baseline committed"
  expect_contains "the $CRATE bench README documents --bless as the in-place write" \
    "$BENCH_README" "check_regression.sh --bless"
  expect_contains "the $CRATE bench README names git as the rollback" "$BENCH_README" \
    "git checkout -- src-tauri/crates/$CRATE/benches/baselines"
  expect_contains "the $CRATE bench README requires the median of N=3 runs for a serious re-pin" \
    "$BENCH_README" "mediana de N=3 corridas"
done
CAM_OPS_README="$REPO_ROOT/src-tauri/crates/cam-ops/benches/README.md"
expect_contains "the cam-ops bench README cites the measured microsecond dispersion" \
  "$CAM_OPS_README" "±18 %"
CAM_GEOM_README="$REPO_ROOT/src-tauri/crates/cam-geom/benches/README.md"
# One measured dispersion row per declared bench, and no pinned value: an honest re-pin changes the
# numbers, never the count, and a README that lost a row fails here.
CAM_GEOM_KERNEL="$REPO_ROOT/src-tauri/crates/cam-geom/benches/kernel.rs"
geom_declared_benches="$(grep -oE 'bench_function\("[^"]+"' "$CAM_GEOM_KERNEL" 2>/dev/null | wc -l | tr -d ' ')"
geom_dispersion_rows="$(grep -c ' % mín→máx' "$CAM_GEOM_README" 2>/dev/null || true)"
[ -n "$geom_dispersion_rows" ] || geom_dispersion_rows=0
if [ -z "$geom_declared_benches" ] || [ "$geom_declared_benches" = "0" ]; then
  fail "no bench_function declarations found in $CAM_GEOM_KERNEL (the dispersion row count would be vacuous)"
else
  expect_equal "the cam-geom bench README carries one measured dispersion row per declared bench" \
    "$geom_declared_benches" "$geom_dispersion_rows"
fi
expect_contains "the cam-geom bench README names the corpus bench as the one that decides the gate" \
  "$CAM_GEOM_README" "mide ~15 ms y es el que decide"
expect_contains "the workflow keeps the stable 509 ms bench blocking" "$CI" "±1 %"
expect_missing "the workflow no longer claims any single-bench red blocks on any host" "$CI" \
  "es real en cualquier host y bloquea."

# El comportamiento se prueba, no se lee del comentario: se corre el arnés real contra un fixture de
# Criterion que no necesita cargo, red ni display. El fixture reproduce la forma de la salida
# (`bench_function` en la fuente, un `time:` con su `change:` por bench) y stubea `cargo` para que
# imprima lo que Criterion imprimiría. El host se stubbea al de referencia para que el guard no tape
# la rama que se quiere medir; el directorio de trabajo es el `mktemp -d` del test, nunca el repo.
echo "== el arnés no falla por un bench de microsegundos ni deja pasar uno de 509 ms =="
for BENCH_SPEC in cam-ops:toolpaths:ops cam-geom:kernel:geom; do
  IFS=: read -r CRATE BENCH BENCH_PREFIX <<<"$BENCH_SPEC"
  HARNESS="$REPO_ROOT/src-tauri/crates/$CRATE/benches/check_regression.sh"
  BENCH_FIXTURE="$WORK/bench-fixture-$CRATE"
  BENCHES_DIR="$BENCH_FIXTURE/src-tauri/crates/$CRATE/benches"
  ID_MICRO="$BENCH_PREFIX/micro"
  ID_LARGE="$BENCH_PREFIX/large"
  DIR_MICRO="${BENCH_PREFIX}_micro"
  DIR_LARGE="${BENCH_PREFIX}_large"
  mkdir -p "$BENCHES_DIR/baselines/criterion/$DIR_MICRO/committed" \
    "$BENCHES_DIR/baselines/criterion/$DIR_LARGE/committed" \
    "$BENCH_FIXTURE/bin" "$WORK/bench-tmp"
  cp "$HARNESS" "$BENCHES_DIR/check_regression.sh"
  printf 'bench_function("%s", micro);\nbench_function("%s", large);\n' "$ID_MICRO" "$ID_LARGE" \
    >"$BENCHES_DIR/$BENCH.rs"
  : >"$BENCHES_DIR/baselines/criterion/$DIR_MICRO/committed/estimates.json"
  : >"$BENCHES_DIR/baselines/criterion/$DIR_LARGE/committed/estimates.json"

  cat >"$BENCH_FIXTURE/bin/cargo" <<'STUB'
#!/usr/bin/env bash
cat "$CRITERION_FIXTURE_OUTPUT"
# Criterion writes `new/` when it actually measures a bench; the stub copies a fresh tree at run
# time so a `--bless` can tell this run's measurements from files left by an earlier one.
if [ -n "${CRITERION_FIXTURE_FRESH:-}" ]; then
  cp -R "$CRITERION_FIXTURE_FRESH"/. "$CRITERION_FIXTURE_NEW"/
fi
STUB
  cat >"$BENCH_FIXTURE/bin/lscpu" <<'STUB'
#!/usr/bin/env bash
echo "Model name:          Intel(R) Core(TM) i7-10875H CPU @ 2.30GHz"
STUB
  cat >"$BENCH_FIXTURE/bin/nproc" <<'STUB'
#!/usr/bin/env bash
echo 16
STUB
  chmod +x "$BENCH_FIXTURE"/bin/*

  run_bench_fixture() { # criterion-output out-file err-file
    env PATH="$BENCH_FIXTURE/bin:$PATH" CRITERION_FIXTURE_OUTPUT="$1" TMPDIR="$WORK/bench-tmp" \
      bash "$BENCHES_DIR/check_regression.sh" >"$2" 2>"$3"
  }

  cat >"$WORK/criterion-micro-regressed-$CRATE.txt" <<OUT
$ID_MICRO                time:   [0.6900 µs 0.7000 µs 0.7100 µs]
                         change: [+16.3000% +16.3000% +16.3000%] (p = 0.00 < 0.05)
                         Performance has regressed.
$ID_LARGE                time:   [509.100 ms 509.400 ms 509.700 ms]
                         change: [-55.0000% -55.0000% -55.0000%] (p = 0.00 < 0.05)
                         Performance has improved.
OUT
  run_bench_fixture "$WORK/criterion-micro-regressed-$CRATE.txt" \
    "$WORK/bench-micro-$CRATE.out" "$WORK/bench-micro-$CRATE.err"
  micro_status=$?
  expect_equal "[$CRATE] a sub-millisecond bench above the threshold does not fail the gate" "0" \
    "$micro_status"
  expect_contains "[$CRATE] the sub-millisecond bench still prints its change line" \
    "$WORK/bench-micro-$CRATE.out" "[informational] $ID_MICRO"
  expect_contains "[$CRATE] the sub-millisecond bench keeps the measured change visible" \
    "$WORK/bench-micro-$CRATE.out" "+16.3000%"

  cat >"$WORK/criterion-large-regressed-$CRATE.txt" <<OUT
$ID_MICRO                time:   [0.6900 µs 0.7000 µs 0.7100 µs]
                         change: [-4.1000% -4.1000% -4.1000%] (p = 0.00 < 0.05)
                         Performance has improved.
$ID_LARGE                time:   [509.100 ms 509.400 ms 509.700 ms]
                         change: [+18.0000% +18.0000% +18.0000%] (p = 0.00 < 0.05)
                         Performance has regressed.
OUT
  run_bench_fixture "$WORK/criterion-large-regressed-$CRATE.txt" \
    "$WORK/bench-large-$CRATE.out" "$WORK/bench-large-$CRATE.err"
  large_status=$?
  expect_equal "[$CRATE] a bench at 509 ms above the threshold still blocks" "1" "$large_status"
  expect_contains "[$CRATE] the blocking bench is reported as blocking" \
    "$WORK/bench-large-$CRATE.err" "[blocking] $ID_LARGE"
  expect_missing "[$CRATE] the sub-millisecond bench is never reported as blocking" \
    "$WORK/bench-large-$CRATE.err" "[blocking] $ID_MICRO"

# Un guard que aborta bajo `set -euo pipefail` antes de imprimir su rechazo no dice por qué: el peor
# caso tiene que ser «no pude leer el host» y aun así el rechazo documentado, no un error seco del
# shell. Se prueba con shims que existen y fallan, en el scratch del test, nunca en el repo. El host
# de este test es el de referencia, así que cada caso fuerza además un conteo de CPUs distinto: el
# rechazo es determinista aunque el modelo real coincida.
echo "== el guard del host rechaza con su mensaje aunque el sondeo del host falle =="
HOST_FAIL_BIN="$WORK/bench-bin-host-fail"
mkdir -p "$HOST_FAIL_BIN"
cat >"$HOST_FAIL_BIN/lscpu" <<'STUB'
#!/usr/bin/env bash
echo "lscpu: cannot read /sys/devices/system/cpu" >&2
exit 1
STUB
cat >"$HOST_FAIL_BIN/nproc" <<'STUB'
#!/usr/bin/env bash
exit 1
STUB
cat >"$HOST_FAIL_BIN/getconf" <<'STUB'
#!/usr/bin/env bash
exit 1
STUB
chmod +x "$HOST_FAIL_BIN"/*
env PATH="$HOST_FAIL_BIN:$BENCH_FIXTURE/bin:$PATH" \
  bash "$BENCHES_DIR/check_regression.sh" --check-host \
  >"$WORK/host-fail.out" 2>"$WORK/host-fail.err"
host_fail_status=$?
expect_equal "a failing host probe still exits with the guard's refusal" "1" "$host_fail_status"
expect_contains "a failing host probe still prints the documented refusal" "$WORK/host-fail.err" \
  "REFUSING TO COMPARE ON THIS HOST"
expect_contains "the refusal still names the expected reference host" "$WORK/host-fail.err" \
  "expected: Intel(R) Core(TM) i7-10875H CPU @ 2.30GHz with 16 CPUs"
expect_contains "the refusal says the CPU count could not be read, not nothing" \
  "$WORK/host-fail.err" "with unknown CPUs"

# El otro caso del mismo hallazgo: `lscpu` existe y sale 0 pero no imprime modelo. Una salida vacía no
# es un match: el rechazo tiene que seguir saliendo y nombrando el conteo que sí pudo leer.
HOST_EMPTY_BIN="$WORK/bench-bin-host-empty"
mkdir -p "$HOST_EMPTY_BIN"
cat >"$HOST_EMPTY_BIN/lscpu" <<'STUB'
#!/usr/bin/env bash
exit 0
STUB
cat >"$HOST_EMPTY_BIN/nproc" <<'STUB'
#!/usr/bin/env bash
echo 8
STUB
chmod +x "$HOST_EMPTY_BIN"/*
env PATH="$HOST_EMPTY_BIN:$BENCH_FIXTURE/bin:$PATH" \
  bash "$BENCHES_DIR/check_regression.sh" --check-host \
  >"$WORK/host-empty.out" 2>"$WORK/host-empty.err"
host_empty_status=$?
expect_equal "an empty probe output still exits with the guard's refusal" "1" \
  "$host_empty_status"
expect_contains "an empty probe output still prints the documented refusal" \
  "$WORK/host-empty.err" "REFUSING TO COMPARE ON THIS HOST"
expect_contains "the refusal reports the count it did read" "$WORK/host-empty.err" "with 8 CPUs"

# El diseño es «copiar en su lugar y dejar que git sea el backup»: sin backup, sin rename y sin
# staging, porque las tres rondas de hallazgos anteriores fueron justamente los modos de falla de esa
# maquinaria (un backup viejo que anidaba el baseline vivo, un `rm -rf` que salía en rojo después de
# instalar bien, permisos 0700 heredados del staging). Se extrae la rama `--bless` del propio arnés y
# se pinea la ausencia de cada pieza, para que no vuelva por la puerta de atrás.
echo "== el --bless no tiene backup, rename ni staging: git es el backup =="
BLESS_BRANCH="$WORK/bless-branch.sh"
awk '/^if \[ "\$MODE" = "bless" \]; then$/ { inside = 1 } inside { print } inside && /^fi$/ { exit }' \
  "$HARNESS" >"$BLESS_BRANCH"
if [ -s "$BLESS_BRANCH" ] && grep -Fq 'cargo bench' "$BLESS_BRANCH"; then
  pass "the --bless branch was found in the harness"
else
  fail "the --bless branch was not found in the harness"
fi
expect_missing "a --bless does not create a staging tree" "$BLESS_BRANCH" "mktemp"
expect_missing "a --bless does not keep a backup copy of the baseline" "$BLESS_BRANCH" "previous"
expect_missing "a --bless does not build an incoming tree" "$BLESS_BRANCH" "incoming"
expect_missing "a --bless does not rename the committed tree away" "$BLESS_BRANCH" 'mv "$BASE_SRC"'
expect_missing "the --bless branch installs no cleanup trap" "$BLESS_BRANCH" "trap "
expect_contains "the --bless branch copies in place, into the committed tree" "$BLESS_BRANCH" \
  'cp -a "$BASE_DST/$dir/new/." "$BASE_SRC/$dir/committed/"'

# Un `--bless` que falla a mitad sigue saliendo en rojo y dice qué falló, pero ya no hay rollback
# propio: como la copia es en su lugar, el mensaje tiene que imprimir la recuperación exacta, que es
# el comando de git. Se fuerza el fallo con un `cp` shim que rechaza sólo la copia de `ops_large`, la
# segunda del bucle, así que `ops_micro` ya está copiado cuando el script corta.
echo "== un --bless que falla a mitad dice cómo revertirlo con git =="
BASELINES="$BENCHES_DIR/baselines/criterion"
BENCH_TARGET="$BENCH_FIXTURE/target/criterion"
FRESH_TREE="$BENCH_FIXTURE/fresh"
mkdir -p "$BASELINES/$DIR_MICRO/committed" "$BASELINES/$DIR_LARGE/committed" \
  "$BENCH_TARGET/$DIR_MICRO/new" "$BENCH_TARGET/$DIR_LARGE/new" \
  "$FRESH_TREE/$DIR_MICRO/new" "$FRESH_TREE/$DIR_LARGE/new"
printf '{\n  "mean": {\n    "point_estimate": 1000.0\n  }\n}\n' \
  >"$BASELINES/$DIR_MICRO/committed/estimates.json"
printf '{\n  "mean": {\n    "point_estimate": 2000000.0\n  }\n}\n' \
  >"$BASELINES/$DIR_LARGE/committed/estimates.json"
printf '{\n  "mean": {\n    "point_estimate": 3000.0\n  }\n}\n' \
  >"$FRESH_TREE/$DIR_MICRO/new/estimates.json"
printf '{\n  "mean": {\n    "point_estimate": 4000000.0\n  }\n}\n' \
  >"$FRESH_TREE/$DIR_LARGE/new/estimates.json"

BLESS_FAIL_BIN="$WORK/bench-bin-bless-fail"
mkdir -p "$BLESS_FAIL_BIN"
REAL_CP="$(command -v cp)"
cat >"$BLESS_FAIL_BIN/cp" <<STUB
#!/usr/bin/env bash
for arg in "\$@"; do
  case "\$arg" in
    *$DIR_LARGE*) echo "cp: injected failure" >&2; exit 1 ;;
  esac
done
exec $REAL_CP "\$@"
STUB
chmod +x "$BLESS_FAIL_BIN/cp"
env PATH="$BLESS_FAIL_BIN:$BENCH_FIXTURE/bin:$PATH" TMPDIR="$WORK/bench-tmp" \
  CRITERION_FIXTURE_OUTPUT="$WORK/criterion-micro-regressed-$CRATE.txt" \
  CRITERION_FIXTURE_FRESH="$FRESH_TREE" CRITERION_FIXTURE_NEW="$BENCH_TARGET" \
  bash "$BENCHES_DIR/check_regression.sh" --bless \
  >"$WORK/bless-fail.out" 2>"$WORK/bless-fail.err"
bless_fail_status=$?
expect_equal "[$CRATE] a half-way --bless fails with a non-zero exit" "1" "$bless_fail_status"
expect_contains "[$CRATE] the failed --bless names the bench whose copy failed" \
  "$WORK/bless-fail.err" "for '$ID_LARGE'"
expect_contains "[$CRATE] the failed --bless prints the exact git recovery command" \
  "$WORK/bless-fail.err" "git checkout -- src-tauri/crates/$CRATE/benches/baselines"
expect_missing "[$CRATE] the failed --bless claims nothing was touched" "$WORK/bless-fail.err" \
  "Nothing was swapped"
expect_contains "[$CRATE] the bench copied before the failure already holds the new measurement" \
  "$BASELINES/$DIR_MICRO/committed/estimates.json" "3000.0"
expect_contains "[$CRATE] the bench that failed to copy is still the old baseline" \
  "$BASELINES/$DIR_LARGE/committed/estimates.json" "2000000.0"

# El camino exitoso: copia en su lugar, sale 0, reporta qué bench movió con su número, dice que el
# cambio está sin commitear e imprime los dos comandos que reemplazan al rollback propio:
# `git diff` para revisarlo y `git checkout -- <baselines>` para revertirlo.
env PATH="$BENCH_FIXTURE/bin:$PATH" TMPDIR="$WORK/bench-tmp" \
  CRITERION_FIXTURE_OUTPUT="$WORK/criterion-micro-regressed-$CRATE.txt" \
  CRITERION_FIXTURE_FRESH="$FRESH_TREE" CRITERION_FIXTURE_NEW="$BENCH_TARGET" \
  bash "$BENCHES_DIR/check_regression.sh" --bless \
  >"$WORK/bless-ok.out" 2>"$WORK/bless-ok.err"
bless_ok_status=$?
expect_equal "[$CRATE] a --bless whose copies all succeed exits 0" "0" "$bless_ok_status"
expect_contains "[$CRATE] the successful --bless installs the fresh measurement" \
  "$BASELINES/$DIR_MICRO/committed/estimates.json" "3000.0"
expect_contains "[$CRATE] the successful --bless installs every fresh measurement" \
  "$BASELINES/$DIR_LARGE/committed/estimates.json" "4000000.0"
expect_contains "[$CRATE] the successful --bless reports each bench it updated with its number" \
  "$WORK/bless-ok.out" "$ID_MICRO: 0.003 ms"
expect_contains "[$CRATE] the successful --bless says the change is not committed" \
  "$WORK/bless-ok.out" "NOT committed"
expect_contains "[$CRATE] the successful --bless prints the review command" "$WORK/bless-ok.out" \
  "git diff"
expect_contains "[$CRATE] the successful --bless prints the revert command" "$WORK/bless-ok.out" \
  "git checkout -- src-tauri/crates/$CRATE/benches/baselines"
expect_equal "a successful --bless leaves no scratch tree beside the baseline" "1" \
  "$(find "$BENCHES_DIR/baselines" -maxdepth 1 -mindepth 1 -name 'criterion*' | wc -l)"
expect_equal "the installed tree keeps the per-bench layout it had" "2" \
  "$(find "$BASELINES" -maxdepth 1 -mindepth 1 -type d | wc -l)"

# Una corrida de Cargo filtrada o interrumpida deja sólo algunos `new/estimates.json`. Copiar ésos y
# recién fallar en el primero que falta dejaría el baseline parcialmente re-pinneado, así que el
# prechequeo exige el conjunto completo: con una medición presente y otra ausente no se copia nada.
# Se usa un fixture propio para no depender del estado que dejaron los casos anteriores.
echo "== un --bless con mediciones incompletas no toca ningún baseline =="
PARTIAL_BENCHES="$WORK/bench-partial-$CRATE/src-tauri/crates/$CRATE/benches"
PARTIAL_BASELINES="$PARTIAL_BENCHES/baselines/criterion"
PARTIAL_TARGET="$WORK/bench-partial-$CRATE/target/criterion"
PARTIAL_FRESH="$WORK/bench-partial-fresh-$CRATE"
mkdir -p "$PARTIAL_BASELINES/$DIR_MICRO/committed" "$PARTIAL_BASELINES/$DIR_LARGE/committed" \
  "$PARTIAL_TARGET/$DIR_MICRO/new" "$PARTIAL_FRESH/$DIR_MICRO/new"
cp "$HARNESS" "$PARTIAL_BENCHES/check_regression.sh"
printf 'bench_function("%s", micro);\nbench_function("%s", large);\n' "$ID_MICRO" "$ID_LARGE" \
  >"$PARTIAL_BENCHES/$BENCH.rs"
printf '{\n  "mean": {\n    "point_estimate": 1000.0\n  }\n}\n' \
  >"$PARTIAL_BASELINES/$DIR_MICRO/committed/estimates.json"
printf '{\n  "mean": {\n    "point_estimate": 2000000.0\n  }\n}\n' \
  >"$PARTIAL_BASELINES/$DIR_LARGE/committed/estimates.json"
printf '{\n  "mean": {\n    "point_estimate": 3000.0\n  }\n}\n' \
  >"$PARTIAL_FRESH/$DIR_MICRO/new/estimates.json"

env PATH="$BENCH_FIXTURE/bin:$PATH" TMPDIR="$WORK/bench-tmp" \
  CRITERION_FIXTURE_OUTPUT="$WORK/criterion-micro-regressed-$CRATE.txt" \
  CRITERION_FIXTURE_FRESH="$PARTIAL_FRESH" CRITERION_FIXTURE_NEW="$PARTIAL_TARGET" \
  bash "$PARTIAL_BENCHES/check_regression.sh" --bless \
  >"$WORK/bless-partial.out" 2>"$WORK/bless-partial.err"
partial_status=$?
expect_equal "[$CRATE] an incomplete --bless fails with a non-zero exit" "1" "$partial_status"
expect_contains "[$CRATE] the refused --bless names the bench with no fresh measurement" \
  "$WORK/bless-partial.err" "Missing fresh measurement for '$ID_LARGE'"
expect_contains "[$CRATE] the refused --bless says the committed baseline is unchanged" \
  "$WORK/bless-partial.err" "Nothing was copied: the committed baseline is unchanged."
expect_contains "[$CRATE] the bench that had a fresh measurement keeps its committed baseline" \
  "$PARTIAL_BASELINES/$DIR_MICRO/committed/estimates.json" "1000.0"
expect_missing "[$CRATE] the refused --bless does not copy the measurement it did find" \
  "$PARTIAL_BASELINES/$DIR_MICRO/committed/estimates.json" "3000.0"
expect_contains "[$CRATE] the bench with no fresh measurement keeps its committed baseline" \
  "$PARTIAL_BASELINES/$DIR_LARGE/committed/estimates.json" "2000000.0"

# Un `change:` sin `time:` parseado no puede caer del lado informativo: el peor caso es el fallo
# seguro que nombra la línea faltante, no asumir «mide menos de 1 ms». Si la escala se leyera como 0
# por defecto, una regresión real por encima del umbral pasaría el gate en verde.
echo "== un change sin time parseado falla cerrado, no se vuelve informativo =="
NOTIME_BENCHES="$WORK/bench-notime-$CRATE/src-tauri/crates/$CRATE/benches"
NOTIME_BASELINES="$NOTIME_BENCHES/baselines/criterion"
mkdir -p "$NOTIME_BASELINES/$DIR_MICRO/committed" "$NOTIME_BASELINES/$DIR_LARGE/committed"
cp "$HARNESS" "$NOTIME_BENCHES/check_regression.sh"
printf 'bench_function("%s", micro);\nbench_function("%s", large);\n' "$ID_MICRO" "$ID_LARGE" \
  >"$NOTIME_BENCHES/$BENCH.rs"
: >"$NOTIME_BASELINES/$DIR_MICRO/committed/estimates.json"
: >"$NOTIME_BASELINES/$DIR_LARGE/committed/estimates.json"
cat >"$WORK/criterion-no-time-$CRATE.txt" <<'OUT'
                         change: [+580.0000% +580.0000% +580.0000%] (p = 0.00 < 0.05)
                         Performance has regressed.
OUT
env PATH="$BENCH_FIXTURE/bin:$PATH" TMPDIR="$WORK/bench-tmp" \
  CRITERION_FIXTURE_OUTPUT="$WORK/criterion-no-time-$CRATE.txt" \
  bash "$NOTIME_BENCHES/check_regression.sh" \
  >"$WORK/bench-notime-$CRATE.out" 2>"$WORK/bench-notime-$CRATE.err"
notime_status=$?
expect_equal "[$CRATE] a change line with no parsed time fails the gate" "1" "$notime_status"
expect_contains "[$CRATE] the missing time is reported as blocking" \
  "$WORK/bench-notime-$CRATE.err" "[blocking]"
expect_contains "[$CRATE] the failure names the missing time line" \
  "$WORK/bench-notime-$CRATE.err" "no \`time:\` line to read the scale from"
expect_missing "[$CRATE] a change line with no parsed time is never informational" \
  "$WORK/bench-notime-$CRATE.out" "[informational]"

# La familia entera de fail-open se cierra con un invariante, no con un caso más: el arnés cuenta los
# resultados completos y los compara con los `bench_function` declarados. Un `change:` vacío, uno no
# numérico o un bench que no aparece en la salida son todos «no pude comparar este bench» y fallan
# nombrando el bench, nunca «no hay regresión» por no haber podido leer.
echo "== el parser exige un resultado completo por bench declarado =="
cat >"$WORK/criterion-empty-mid-$CRATE.txt" <<OUT
$ID_MICRO                time:   [1.1000 ms 1.1000 ms 1.1000 ms]
                         change: []
$ID_LARGE                time:   [509.100 ms 509.400 ms 509.700 ms]
                         change: [-55.0000% -55.0000% -55.0000%] (p = 0.00 < 0.05)
                         Performance has improved.
OUT
env PATH="$BENCH_FIXTURE/bin:$PATH" TMPDIR="$WORK/bench-tmp" \
  CRITERION_FIXTURE_OUTPUT="$WORK/criterion-empty-mid-$CRATE.txt" \
  bash "$NOTIME_BENCHES/check_regression.sh" \
  >"$WORK/bench-empty-mid-$CRATE.out" 2>"$WORK/bench-empty-mid-$CRATE.err"
empty_mid_status=$?
expect_equal "[$CRATE] an empty change value fails the gate" "1" "$empty_mid_status"
expect_contains "[$CRATE] the empty change value is reported as unreadable" \
  "$WORK/bench-empty-mid-$CRATE.err" "[unreadable] $ID_MICRO"
expect_contains "[$CRATE] the empty change failure names the bench" \
  "$WORK/bench-empty-mid-$CRATE.err" "$ID_MICRO change: []"
expect_contains "[$CRATE] the empty change failure says the value is not a number" \
  "$WORK/bench-empty-mid-$CRATE.err" "change value is not a number"

cat >"$WORK/criterion-non-numeric-mid-$CRATE.txt" <<OUT
$ID_MICRO                time:   [1.1000 ms 1.1000 ms 1.1000 ms]
                         change: [+abc% +xyz% +abc%] (p = 0.00 < 0.05)
$ID_LARGE                time:   [509.100 ms 509.400 ms 509.700 ms]
                         change: [-55.0000% -55.0000% -55.0000%] (p = 0.00 < 0.05)
                         Performance has improved.
OUT
env PATH="$BENCH_FIXTURE/bin:$PATH" TMPDIR="$WORK/bench-tmp" \
  CRITERION_FIXTURE_OUTPUT="$WORK/criterion-non-numeric-mid-$CRATE.txt" \
  bash "$NOTIME_BENCHES/check_regression.sh" \
  >"$WORK/bench-non-numeric-mid-$CRATE.out" 2>"$WORK/bench-non-numeric-mid-$CRATE.err"
non_numeric_mid_status=$?
expect_equal "[$CRATE] a non-numeric change value fails the gate" "1" \
  "$non_numeric_mid_status"
expect_contains "[$CRATE] the non-numeric change value is reported as unreadable" \
  "$WORK/bench-non-numeric-mid-$CRATE.err" "[unreadable] $ID_MICRO"
expect_contains "[$CRATE] the non-numeric failure names the bench" \
  "$WORK/bench-non-numeric-mid-$CRATE.err" "$ID_MICRO change: [+abc% +xyz% +abc%]"

cat >"$WORK/criterion-missing-bench-$CRATE.txt" <<OUT
$ID_MICRO                time:   [0.6900 µs 0.7000 µs 0.7100 µs]
                         change: [+16.3000% +16.3000% +16.3000%] (p = 0.00 < 0.05)
                         Performance has regressed.
OUT
env PATH="$BENCH_FIXTURE/bin:$PATH" TMPDIR="$WORK/bench-tmp" \
  CRITERION_FIXTURE_OUTPUT="$WORK/criterion-missing-bench-$CRATE.txt" \
  bash "$NOTIME_BENCHES/check_regression.sh" \
  >"$WORK/bench-missing-$CRATE.out" 2>"$WORK/bench-missing-$CRATE.err"
missing_bench_status=$?
expect_equal "[$CRATE] a declared bench with no result fails the gate" "1" \
  "$missing_bench_status"
expect_contains "[$CRATE] the missing bench is named" \
  "$WORK/bench-missing-$CRATE.err" "[missing] no result for '$ID_LARGE'"
expect_missing "[$CRATE] an incomplete run never prints OK" \
  "$WORK/bench-missing-$CRATE.out" "OK:"

# `--bless` no puede conformarse con que `new/estimates.json` exista: un filtro de Criterion pasado
# como argumento deja benches declarados sin re-medir y el archivo viejo esperando. La medición tiene
# que ser de esta corrida; una anterior cuenta como faltante y no se copia nada.
echo "== un --bless no copia mediciones viejas aunque el archivo exista =="
STALE_BENCHES="$WORK/bench-stale-$CRATE/src-tauri/crates/$CRATE/benches"
STALE_BASELINES="$STALE_BENCHES/baselines/criterion"
STALE_TARGET="$WORK/bench-stale-$CRATE/target/criterion"
mkdir -p "$STALE_BASELINES/$DIR_MICRO/committed" "$STALE_BASELINES/$DIR_LARGE/committed" \
  "$STALE_TARGET/$DIR_MICRO/new" "$STALE_TARGET/$DIR_LARGE/new"
cp "$HARNESS" "$STALE_BENCHES/check_regression.sh"
printf 'bench_function("%s", micro);\nbench_function("%s", large);\n' "$ID_MICRO" "$ID_LARGE" \
  >"$STALE_BENCHES/$BENCH.rs"
printf '{\n  "mean": {\n    "point_estimate": 1000.0\n  }\n}\n' \
  >"$STALE_BASELINES/$DIR_MICRO/committed/estimates.json"
printf '{\n  "mean": {\n    "point_estimate": 2000000.0\n  }\n}\n' \
  >"$STALE_BASELINES/$DIR_LARGE/committed/estimates.json"
# Los archivos existen, pero son de una corrida anterior: no se regeneran durante el `cargo bench`.
printf '{\n  "mean": {\n    "point_estimate": 3000.0\n  }\n}\n' \
  >"$STALE_TARGET/$DIR_MICRO/new/estimates.json"
printf '{\n  "mean": {\n    "point_estimate": 4000000.0\n  }\n}\n' \
  >"$STALE_TARGET/$DIR_LARGE/new/estimates.json"
sleep 1
env PATH="$BENCH_FIXTURE/bin:$PATH" TMPDIR="$WORK/bench-tmp" \
  CRITERION_FIXTURE_OUTPUT="$WORK/criterion-micro-regressed-$CRATE.txt" \
  bash "$STALE_BENCHES/check_regression.sh" --bless \
  >"$WORK/bless-stale-$CRATE.out" 2>"$WORK/bless-stale-$CRATE.err"
stale_status=$?
expect_equal "[$CRATE] a --bless with stale measurements fails" "1" "$stale_status"
expect_contains "[$CRATE] the stale bench is treated as missing" \
  "$WORK/bless-stale-$CRATE.err" "Missing fresh measurement for '$ID_MICRO'"
expect_contains "[$CRATE] the refused stale --bless keeps the committed baseline" \
  "$WORK/bless-stale-$CRATE.err" "Nothing was copied: the committed baseline is unchanged."
expect_contains "[$CRATE] the stale bench keeps its old committed baseline" \
  "$STALE_BASELINES/$DIR_MICRO/committed/estimates.json" "1000.0"
expect_missing "[$CRATE] the stale measurement is not copied over the baseline" \
  "$STALE_BASELINES/$DIR_MICRO/committed/estimates.json" "3000.0"
expect_contains "[$CRATE] the second stale bench keeps its old committed baseline" \
  "$STALE_BASELINES/$DIR_LARGE/committed/estimates.json" "2000000.0"

done


echo "== el job perf corre el gate de la placa en release y falla con la regresión =="
awk '
  /^  [A-Za-z0-9_.-]+:[[:space:]]*$/ {
    if ($0 == "  perf:") { inside = 1; next }
    if (inside) { exit }
  }
  inside { print }
' "$CI" >"$WORK/perf-job.txt"

if [ ! -s "$WORK/perf-job.txt" ]; then
  fail "the perf job could not be read from the workflow"
else
  expect_contains "perf runs the board composition gate" "$WORK/perf-job.txt" \
    "bash scripts/perf-board-compose.sh"
  expect_missing "perf does not swallow a regression with continue-on-error" "$WORK/perf-job.txt" \
    "continue-on-error"
  expect_no_swallow_on "the board composition gate line does not swallow its failure" \
    "$WORK/perf-job.txt" "scripts/perf-board-compose.sh"
fi

# The block of one job, read by indentation: from `  <job>:` to the next job. The shape of every
# section below is the same, and the repetition that was here once per job is what made adding a
# fifth one a copy-paste exercise.
job_block() { # job
  awk -v want="  $1:" '
    /^  [A-Za-z0-9_.-]+:[[:space:]]*$/ {
      if ($0 == want) { inside = 1; next }
      if (inside) { exit }
    }
    inside { print }
  ' "$CI"
}

# The whole step that carries <needle>, from its `- name:` to the line before the next step (or the end
# of the job block). It buffers the step and keeps going after the match, because the key that matters —
# `continue-on-error: true` — may be written below the line that was matched. A `continue-on-error` on
# any *other* step is none of that step's business, so the assertion about a gate's own step is made
# against this excerpt and not against the whole job.
step_block() { # file needle
  awk -v needle="$2" '
    /^      - name: / {
      if (matched) { printf "%s", buffer; matched = 0; exit }
      buffer = $0 "\n"; matched = 0; next
    }
    { buffer = buffer $0 "\n" }
    index($0, needle) { matched = 1 }
    END { if (matched) printf "%s", buffer }
  ' "$1"
}

# El job `gate` corre los chequeos baratos del repositorio, entre ellos el gate de estados de los
# hallazgos de `docs/planning/GAPS_CAMCRAFT.md` §3 y el de citas de la documentación viva: tienen que estar y
# tienen que bloquear. Igual que `bench`, se lee el bloque por indentación: desde `  gate:` hasta el
# próximo job.
echo "== el job gate corre los gates baratos y no los silencia =="
job_block gate >"$WORK/gate-job.txt"

if [ ! -s "$WORK/gate-job.txt" ]; then
  fail "the gate job could not be read from the workflow"
else
  expect_contains "gate runs the GAPS states harness" "$WORK/gate-job.txt" \
    "bash scripts/check-gaps-states.sh"
  expect_missing "gate does not swallow the GAPS states gate with continue-on-error" \
    "$WORK/gate-job.txt" "continue-on-error"
  expect_no_swallow_on "the GAPS states harness line does not swallow its failure" \
    "$WORK/gate-job.txt" "check-gaps-states.sh"
  expect_contains "gate runs the live-docs citations gate" "$WORK/gate-job.txt" \
    "bash scripts/check-citations.sh"
  expect_no_swallow_on "the citations gate line does not swallow its failure" \
    "$WORK/gate-job.txt" "check-citations.sh"
  # El pase estricto de símbolos es otro gate, no una bandera del mismo paso: si se cae del job, la cita
  # que nombra un símbolo que su línea no lleva deja de fallar y nada lo nota.
  expect_contains "gate runs the strict symbol citations gate" "$WORK/gate-job.txt" \
    "bash scripts/check-citations.sh --symbols-strict"
  expect_no_swallow_on "the strict symbol citations line does not swallow its failure" \
    "$WORK/gate-job.txt" "check-citations.sh --symbols-strict"
fi

# `policy` corre los mismos chequeos baratos que `gate`, adelantándolos: es lo que el comentario del
# workflow declara y lo que hace que el rojo barato no espere a nadie. Antes no se leía su bloque, así
# que el gate de citas podía quedar sólo en el paraguas sin que nada lo notara.
echo "== el job policy corre los gates baratos y no los silencia =="
job_block policy >"$WORK/policy-job.txt"

if [ ! -s "$WORK/policy-job.txt" ]; then
  fail "the policy job could not be read from the workflow"
else
  expect_contains "policy runs the GAPS states harness" "$WORK/policy-job.txt" \
    "bash scripts/check-gaps-states.sh"
  expect_contains "policy runs the live-docs citations gate" "$WORK/policy-job.txt" \
    "bash scripts/check-citations.sh"
  step_block "$WORK/policy-job.txt" "check-citations.sh" >"$WORK/policy-citations-step.txt"
  if [ ! -s "$WORK/policy-citations-step.txt" ]; then
    fail "the citations step could not be read from the policy job"
  else
    expect_missing "policy's citations step does not swallow its failure with continue-on-error" \
      "$WORK/policy-citations-step.txt" "continue-on-error"
    expect_no_swallow_on "policy's citations step does not swallow its failure" \
      "$WORK/policy-citations-step.txt" "check-citations.sh"
    expect_missing "the citations step excerpt is that step and not the whole job" \
      "$WORK/policy-citations-step.txt" "check-gaps-states.sh"
  fi
  expect_contains "policy runs the strict symbol citations gate" "$WORK/policy-job.txt" \
    "bash scripts/check-citations.sh --symbols-strict"
  step_block "$WORK/policy-job.txt" "check-citations.sh --symbols-strict" \
    >"$WORK/policy-symbols-step.txt"
  if [ ! -s "$WORK/policy-symbols-step.txt" ]; then
    fail "the strict symbol citations step could not be read from the policy job"
  else
    expect_missing "policy's strict symbol step does not swallow its failure with continue-on-error" \
      "$WORK/policy-symbols-step.txt" "continue-on-error"
    expect_no_swallow_on "policy's strict symbol step does not swallow its failure" \
      "$WORK/policy-symbols-step.txt" "check-citations.sh --symbols-strict"
    expect_missing "the strict symbol step excerpt is that step and not the plain one" \
      "$WORK/policy-symbols-step.txt" "Check live docs citations resolve"
  fi
  # El registro de deuda: si el paso se cae de `policy`, un marcador de deuda sin fila deja de fallar en
  # el lugar donde el rojo barato llega primero, y nada lo nota.
  expect_contains "policy runs the debt registry gate" "$WORK/policy-job.txt" \
    "bash scripts/check-debts.sh"
  step_block "$WORK/policy-job.txt" "check-debts.sh" >"$WORK/policy-debts-step.txt"
  if [ ! -s "$WORK/policy-debts-step.txt" ]; then
    fail "the debt registry step could not be read from the policy job"
  else
    expect_missing "policy's debt step does not swallow its failure with continue-on-error" \
      "$WORK/policy-debts-step.txt" "continue-on-error"
    expect_no_swallow_on "policy's debt step does not swallow its failure" \
      "$WORK/policy-debts-step.txt" "check-debts.sh"
  fi
fi

# `step_block` is only worth having if it yields the whole step. A key written *after* the line it
# matched is exactly the one that matters — `continue-on-error: true` under the run line is the gate
# swallowing its own failure — so an excerpt that stopped at the needle would hide it while the
# assertion above kept passing.
echo "== step_block yields the step's text past the line it matched =="
cat >"$WORK/synthetic-job.txt" <<'JOB'
      - name: Check live docs citations resolve
        run: bash scripts/check-citations.sh
        continue-on-error: true
      - name: Check something else
        run: bash scripts/check-gaps-states.sh
JOB
step_block "$WORK/synthetic-job.txt" "check-citations.sh" >"$WORK/synthetic-step.txt"
expect_contains "the step keeps the key written after the run line" \
  "$WORK/synthetic-step.txt" "continue-on-error: true"
expect_missing "the step stops before the next step" "$WORK/synthetic-step.txt" "Check something else"

# `parity` y `bench` son dispatch-only y no son el lugar de un chequeo barato: el paso no se cuela ahí.
#
# Tarea 126 T7 (S8): los cuatro tests de integridad del corpus dejaron de correr en cada push y ahora
# sólo los corre este job, a pedido. El contrato fija las dos mitades: que estén `#[ignore]`d en la
# suite por defecto y que este job —y sólo este— los invoque con `--ignored`.
echo "== parity corre a pedido los cuatro tests de corpus que la suite ya no corre =="
job_block parity >"$WORK/parity-job.txt"

if [ ! -s "$WORK/parity-job.txt" ]; then
  fail "the parity job could not be read from the workflow"
else
  expect_missing "parity does not run the GAPS states gate" "$WORK/parity-job.txt" \
    "check-gaps-states.sh"
  expect_contains "parity runs the corpus-integrity tests the default suite ignores" \
    "$WORK/parity-job.txt" "cargo test -p cam-geom --test parity -- --ignored"
  expect_missing "parity is no longer a migration placeholder that prints and exits" \
    "$WORK/parity-job.txt" "Parity gate (migration placeholder)"
  expect_missing "parity no longer claims the corpus gate is disabled" \
    "$WORK/parity-job.txt" "deshabilitado durante"
  expect_no_swallow_on "the parity test line does not swallow its failure" \
    "$WORK/parity-job.txt" "cargo test -p cam-geom --test parity"
fi

# La otra mitad de la misma decisión: los cuatro tests tienen que estar ignorados por defecto, o la
# suite seguiría pagando sus 696 s en cada push aunque el job exista. Se cuentan en la fuente porque
# ahí es donde vive el atributo.
PARITY_TESTS="$REPO_ROOT/src-tauri/crates/cam-geom/tests/parity.rs"
if [ ! -f "$PARITY_TESTS" ]; then
  fail "the corpus-integrity tests are missing: $PARITY_TESTS"
else
  expect_equal "parity.rs declares four corpus-integrity tests" "4" \
    "$(grep -c '^#\[test\]$' "$PARITY_TESTS")"
  expect_equal "all four corpus-integrity tests are ignored by default" "4" \
    "$(grep -c '^#\[ignore = ' "$PARITY_TESTS")"
  expect_contains "the ignore reason names the measured cost" "$PARITY_TESTS" "696 s"
  expect_contains "the ignore reason names the dispatch-only parity job" "$PARITY_TESTS" \
    "parity job"
fi

# --- tarea 126: la forma nueva del gate -------------------------------------
#
# `gate` deja de ser donde se prueba y pasa a ser donde se decide: cuelga de los jobs que sí prueban
# y emite un veredicto. Los invariantes que lo hacen honesto son cuatro: que espere a todos, que corra
# siempre (`if: always()`), que distinga `skipped` de `failure`, y que su veredicto falle cuando un
# shard que tenía que correr no corrió. Un job salteado que se ve igual que un job verde es la forma
# silenciosa de no verificar nada.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_COMMON_DIR GIT_PREFIX
DECISION="$REPO_ROOT/scripts/ci-changed-paths.sh"

echo "== el paraguas gate espera a todos y falla por ellos =="
job_block gate >"$WORK/gate-job.txt"
expect_equal "gate waits for the decision, the frontend, both Rust shards and policy" \
  "changes frontend rust-a rust-b policy" "$(value gate_needs)"
expect_equal "gate runs even when a needed job failed" "always()" "$(value gate_if)"
expect_contains "gate still runs the workflow shape check" "$WORK/gate-job.txt" \
  "bash scripts/tests/ci-workflow.sh"
for needed in changes frontend rust-a rust-b policy; do
  expect_contains "the gate verdict reads needs.$needed.result" "$WORK/gate-job.txt" \
    "needs.$needed.result"
done
expect_contains "the gate verdict distinguishes a skipped job from a failed one" \
  "$WORK/gate-job.txt" 'skipped)'
expect_missing "gate no longer runs the Rust suite itself: it aggregates" \
  "$WORK/gate-job.txt" "cargo test"

# El veredicto no se juzga leyendo el bloque: se extrae el `run:` del paso y se corre con resultados
# simulados. Un `skipped` aceptado cuando el shard tenía que correr es exactamente el verde silencioso
# que la tarea 126 prohíbe, y un grep por la palabra «skipped» no lo distingue.
python3 - "$CI" "$WORK/gate-verdict.sh" <<'PY'
import sys
from pathlib import Path

lines = Path(sys.argv[1]).read_text(encoding="utf-8").splitlines()
step = next(i for i, line in enumerate(lines) if "Umbrella verdict" in line)
run_at = next(i for i in range(step, len(lines)) if lines[i].strip() == "run: |")
indent = len(lines[run_at]) - len(lines[run_at].lstrip()) + 2
block = []
for line in lines[run_at + 1:]:
    if line.strip() and (len(line) - len(line.lstrip())) < indent:
        break
    block.append(line[indent:] if line.strip() else "")
Path(sys.argv[2]).write_text("\n".join(block) + "\n", encoding="utf-8")
PY

if [ ! -s "$WORK/gate-verdict.sh" ]; then
  fail "the gate verdict step could not be extracted from the workflow"
elif ! bash -n "$WORK/gate-verdict.sh"; then
  fail "the gate verdict step is not valid shell"
else
  # The happy path supplies a `success` for every job the umbrella reads, `policy` included; a case
  # that wants a different state passes it as an override.
  verdict_status() { # env...
    env POLICY_RESULT=success CHANGES_RESULT=success FRONTEND_RESULT=success \
      RUST_A_RESULT=success RUST_B_RESULT=success RUST_CHANGED=false "$@" \
      bash "$WORK/gate-verdict.sh" >"$WORK/verdict.out" 2>&1
    echo $?
  }

  expect_equal "a change with no Rust input lets both shards be skipped" "0" \
    "$(verdict_status RUST_A_RESULT=skipped RUST_B_RESULT=skipped)"
  expect_equal "a shard that had to run and was skipped fails the umbrella" "1" \
    "$(verdict_status RUST_A_RESULT=skipped RUST_CHANGED=true)"
  expect_contains "the umbrella says a required shard was skipped, not merely missing" \
    "$WORK/verdict.out" "was skipped, but this change set needed it"
  expect_equal "a red shard fails the umbrella" "1" \
    "$(verdict_status RUST_A_RESULT=failure RUST_CHANGED=true)"
  expect_equal "a red frontend fails the umbrella" "1" \
    "$(verdict_status FRONTEND_RESULT=failure)"
  expect_equal "a failed change decision fails the umbrella, even if the shards skipped" "1" \
    "$(verdict_status CHANGES_RESULT=failure RUST_CHANGED= RUST_A_RESULT=skipped RUST_B_RESULT=skipped)"
  # `policy` has no condition either: the cheap checks always run, so a skip is not a green.
  expect_equal "a red policy job fails the umbrella" "1" \
    "$(verdict_status POLICY_RESULT=failure)"
  expect_equal "a cancelled policy job fails the umbrella" "1" \
    "$(verdict_status POLICY_RESULT=cancelled)"
  expect_equal "a skipped policy job fails the umbrella: the cheap checks always run" "1" \
    "$(verdict_status POLICY_RESULT=skipped)"
  expect_contains "the umbrella names the skipped policy job as needed" \
    "$WORK/verdict.out" "FAIL policy was skipped, but this change set needed it"
  expect_equal "a cancelled Rust shard fails the umbrella, not just a red one" "1" \
    "$(verdict_status RUST_A_RESULT=cancelled RUST_CHANGED=true)"
fi

# El job que decide tiene que ser barato y tiene que fallar abierto. Las dos cosas se prueban: que
# exista y corra la decisión, y que la decisión, sin base, conteste «corre todo».
echo "== el job changes decide, es barato y falla abierto =="
job_block changes >"$WORK/changes-job.txt"
if [ ! -s "$WORK/changes-job.txt" ]; then
  fail "the changes decision job could not be read from the workflow"
else
  expect_contains "changes runs the changed-paths decision" "$WORK/changes-job.txt" \
    "bash scripts/ci-changed-paths.sh"
  expect_contains "changes exposes the rust verdict as a job output" "$WORK/changes-job.txt" \
    'rust: ${{ steps.'
  expect_contains "changes exposes the reason as a job output" "$WORK/changes-job.txt" \
    'reason: ${{ steps.'
  expect_contains "changes fetches full history so the base commit is reachable" \
    "$WORK/changes-job.txt" "fetch-depth: 0"
  expect_missing "changes does not swallow the decision with continue-on-error" \
    "$WORK/changes-job.txt" "continue-on-error"
fi

if [ ! -f "$DECISION" ]; then
  fail "the changed-paths decision is missing: $DECISION"
else
  SCRATCH="$WORK/changes-scratch"
  mkdir -p "$SCRATCH"
  git -C "$SCRATCH" init -q
  git -C "$SCRATCH" -c user.email=t@t -c user.name=t commit -q --allow-empty -m init
  # Sin `--base` ni `BASE_SHA`: el caso de `workflow_dispatch` y de un evento sin `before`.
  ( cd "$SCRATCH" && env -u BASE_SHA -u HEAD_SHA -u GITHUB_OUTPUT bash "$DECISION" ) \
    >"$WORK/changes-failopen.txt" 2>&1
  echo $? >"$WORK/changes-failopen-status"
  expect_equal "with no base the decision still exits 0 (it decides, it does not crash)" "0" \
    "$(cat "$WORK/changes-failopen-status")"
  expect_contains "with no base the decision runs the Rust suite" \
    "$WORK/changes-failopen.txt" "rust=true"
  expect_contains "with no base the decision says it is running everything" \
    "$WORK/changes-failopen.txt" "run everything"
  expect_contains "with no base the decision names the reason" \
    "$WORK/changes-failopen.txt" "reason=no-base"
fi

# La lista de paths que dispara Rust no puede quedar como convención oral: si alguien la achica, la
# suite deja de correr para ese path y nadie se entera. Se lee del script, no de un comentario.
echo "== la lista de paths que dispara Rust es explícita =="
if [ ! -f "$DECISION" ]; then
  fail "the changed-paths decision is missing: $DECISION"
else
  awk '/^RUST_PATHS=\(/{inside=1; next} inside && /^\)/{exit} inside{print}' "$DECISION" \
    | sed 's/^ *//' >"$WORK/rust-paths.txt"
  for entry in Cargo.toml Cargo.lock src-tauri fixtures scripts .github justfile; do
    expect_contains "the Rust trigger list names «$entry»" "$WORK/rust-paths.txt" "$entry"
  done
  if grep -Fxq "src" "$WORK/rust-paths.txt"; then
    fail "the Rust trigger list must not carry a bare «src»: the Svelte app lives there"
  else
    pass "the Rust trigger list does not swallow the frontend source tree"
  fi
fi

# S6: el reparto en shards no puede dejar un crate sin correr. La lista de crates se lee del workflow
# y se compara contra `cargo metadata`, así que un crate nuevo que nadie asigna falla acá en vez de
# dormir para siempre. Hoy ninguna crate queda fuera del conjunto esperado: el workspace entero tiene
# que estar asignado.
echo "== los shards de Rust cubren el workspace entero y no se solapan =="
shard_count=$(grep -cE '^[[:space:]]*RUST_CRATES:' "$CI" || true)
expect_equal "the workflow declares exactly two Rust crate lists" "2" "$shard_count"
expect_missing "the unsharded workspace run is gone" "$CI" "cargo test --workspace"
sed -n 's/^[[:space:]]*RUST_CRATES:[[:space:]]*"\([^"]*\)"[[:space:]]*$/\1/p' "$CI" >"$WORK/shards.txt"

if ! command -v cargo >/dev/null 2>&1; then
  fail "cargo is not available: the shard coverage guard cannot compare against cargo metadata"
elif ! cargo metadata --no-deps --format-version 1 --offline >"$WORK/metadata.json" \
  2>"$WORK/metadata.err"; then
  fail "cargo metadata could not be read: the shard coverage guard cannot run"
  sed 's/^/      /' "$WORK/metadata.err" >&2
else
  python3 - "$WORK/metadata.json" "$WORK/shards.txt" >"$WORK/shards-verdict.txt" 2>&1 <<'PY'
import json
import sys
from pathlib import Path

metadata = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
lists = [line.split() for line in Path(sys.argv[2]).read_text(encoding="utf-8").splitlines()
         if line.strip()]

# No crate is excluded today: the two that needed a display were retired (odd/tasks/143-retire-egui-shell.md).
EXCLUDED = set()

if len(lists) != 2:
    print(f"fail the workflow must declare exactly two shard crate lists (found {len(lists)})")
    sys.exit(0)

members = {package["name"] for package in metadata["packages"]}
expected = members - EXCLUDED
first, second = set(lists[0]), set(lists[1])
assigned = first | second

missing = sorted(expected - assigned)
extra = sorted(assigned - expected)
overlap = sorted(first & second)

if missing:
    print("fail a workspace crate has no shard: " + ", ".join(missing))
else:
    print("ok the shards cover every workspace member")

if extra:
    print("fail a shard names a crate that is excluded or not a workspace member: "
          + ", ".join(extra))
else:
    print("ok no shard names an excluded or foreign crate")

if overlap:
    print("fail the two shards are not disjoint: " + ", ".join(overlap))
else:
    print("ok the two shards are disjoint")
PY
  while IFS= read -r line; do
    case "$line" in
      ok\ *) pass "${line#ok }" ;;
      fail\ *) fail "${line#fail }" ;;
      *) printf '      %s\n' "$line" >&2 ;;
    esac
  done <"$WORK/shards-verdict.txt"
fi

# L1 dentro de cada shard: construir y correr son dos pasos, para que el log diga cuánto es compilar y
# cuánto es correr. Y S6: los doctests corren explícitamente, porque el paso de los tests usa
# `--lib --bins --tests` y no los incluye.
echo "== cada shard mide el build aparte y corre sus doctests =="
for shard in rust-a rust-b; do
  job_block "$shard" >"$WORK/$shard-job.txt"
  if [ ! -s "$WORK/$shard-job.txt" ]; then
    fail "the $shard job could not be read from the workflow"
    continue
  fi
  expect_equal "shard $shard waits for the change decision" \
    "needs.changes.outputs.rust == 'true'" "$(value "${shard}_if")"
  expect_equal "shard $shard keeps its job name" "$shard" "$(value "${shard}_name")"
  expect_contains "shard $shard declares its crate list" "$WORK/$shard-job.txt" "RUST_CRATES:"
  expect_contains "shard $shard builds the test binaries as its own step (L1)" \
    "$WORK/$shard-job.txt" "run: cargo test --no-run"
  expect_contains "shard $shard runs the tests in a second step (L1)" \
    "$WORK/$shard-job.txt" "run: cargo test --lib --bins --tests"
  expect_contains "shard $shard runs the doctests explicitly (S6)" \
    "$WORK/$shard-job.txt" "run: cargo test --doc"
  expect_contains "shard $shard remembers a red run in the cache (L4)" \
    "$WORK/$shard-job.txt" "cache-on-failure: true"
  # La clave del cache tiene que nombrar el perfil de compilación: `Swatinem/rust-cache` no lo incluye
  # por su cuenta, y una clave compartida entre perfiles restaura artefactos que cargo descarta y
  # recompila enteros. Nombrar la clave no es cosmético: es lo que separa los dos namespaces.
  cache_key=$(sed -n 's/^[[:space:]]*shared-key:[[:space:]]*\([^[:space:]]*\).*$/\1/p' \
    "$WORK/$shard-job.txt" | head -1)
  if [ -n "$cache_key" ]; then
    pass "shard $shard names its cache key explicitly (L4)"
  else
    fail "shard $shard names its cache key explicitly (L4) (no «shared-key:» in $WORK/$shard-job.txt)"
  fi
  case "$cache_key" in
    *tests-opt2*)
      pass "shard $shard names the test profile in its cache key (L4)"
      ;;
    *)
      fail "shard $shard names the test profile in its cache key (L4): «$cache_key» does not name the test profile, so it would restore the artifacts of another profile"
      ;;
  esac
  expect_missing "shard $shard does not swallow a failure" \
    "$WORK/$shard-job.txt" "continue-on-error"
  expect_no_swallow_on "the $shard test step does not swallow its failure" \
    "$WORK/$shard-job.txt" "run: cargo test --lib --bins --tests"
  build_line=$(grep -n 'run: cargo test --no-run' "$WORK/$shard-job.txt" | head -1 | cut -d: -f1)
  test_line=$(grep -n 'run: cargo test --lib --bins --tests' "$WORK/$shard-job.txt" | head -1 | cut -d: -f1)
  doc_line=$(grep -n 'run: cargo test --doc' "$WORK/$shard-job.txt" | head -1 | cut -d: -f1)
  if [ -n "$build_line" ] && [ -n "$test_line" ] && [ "$build_line" -lt "$test_line" ] \
    && [ -n "$doc_line" ] && [ "$test_line" -lt "$doc_line" ]; then
    pass "shard $shard builds, then tests, then doctests, in that order"
  else
    fail "shard $shard does not order build < tests < doctests"
  fi
done

# El frontend sale de `gate` para dejar de pagar el reloj de Rust, pero no se va del workflow: los
# tests de vitest siguen corriendo en cada push y cada PR.
echo "== el frontend tiene su propio job y sigue corriendo siempre =="
job_block frontend >"$WORK/frontend-job.txt"
if [ ! -s "$WORK/frontend-job.txt" ]; then
  fail "the frontend job could not be read from the workflow"
else
  expect_contains "frontend runs the vitest suite" "$WORK/frontend-job.txt" "pnpm test"
  expect_contains "frontend generates the Panda CSS the tests import" "$WORK/frontend-job.txt" \
    "pnpm codegen"

  # El linter de biome entra acá (ficha 144, S2) porque éste es el único job que instala pnpm: hasta
  # esa ficha, `pnpm lint` daba 98 errores en `master` y ningún job lo miraba, así que un árbol sucio
  # de formato era indistinguible de uno limpio para todo lo automático. Se lee `run: pnpm lint`, el
  # mismo script que corre el gate local, no un `biome check` escrito a mano: una copia divergiría.
  expect_contains "frontend runs the biome linter through the script the local gate runs" \
    "$WORK/frontend-job.txt" "run: pnpm lint"
  expect_no_swallow_on "the frontend lint step does not swallow its failure" \
    "$WORK/frontend-job.txt" "run: pnpm lint"

  # Un paso de lint antes de `pnpm install` no lintea nada: el binario de biome es una
  # devDependency, así que el orden es parte del gate y no un detalle de estilo.
  lint_line=$(grep -n 'run: pnpm lint' "$WORK/frontend-job.txt" | head -1 | cut -d: -f1)
  install_line=$(grep -n 'run: pnpm install' "$WORK/frontend-job.txt" | head -1 | cut -d: -f1)
  if [ -n "$lint_line" ] && [ -n "$install_line" ] && [ "$install_line" -lt "$lint_line" ]; then
    pass "frontend lints after it installs the biome binary"
  else
    fail "frontend does not order install < lint (install «$install_line», lint «$lint_line»)"
  fi

  expect_missing "frontend does not swallow a failure" "$WORK/frontend-job.txt" "continue-on-error"
  expect_no_swallow_on "the frontend test step does not swallow its failure" \
    "$WORK/frontend-job.txt" "pnpm test"
  if grep -Fq "if:" "$WORK/frontend-job.txt"; then
    fail "frontend must not be skipped: the frontend suite is cheap and always relevant"
  else
    pass "frontend has no condition that could skip it"
  fi
fi

summary

