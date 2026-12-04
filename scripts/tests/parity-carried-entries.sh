#!/usr/bin/env bash
# Behaviour tests for the two traps that let a green parity gate lie (task 122 T14, S15).
#
# The subject is the whole gate as a person runs it — `scripts/parity/run.sh`, which drives
# `collect.py` and then `compare.py` — so the assertions are about what an operator sees: the exit
# status, the artefact's name, the two ways out and the `(N compared)` count. It is the whole gate
# because the first trap is a division of labour: `collect.py` carries a golden's pinned `skipped`
# without running the measurer and `compare.py` then finds `skipped` == `skipped`, so neither half can
# prove the gate is lying on its own.
#
# Two ways out of a carried entry are pinned here. A plain check must fail and name the artefact
# (`--update` re-pins it, `--measure-skipped` measures it). The opt-in local speedup
# (`CAMCRAFT_PARITY_SKIP_KNOWN_TIMEOUTS=1`) may stay green, but only while saying in one line that the
# gate is degraded — and it may not describe a carried `timeout` as a pinned `skipped`, which is a
# different record.
#
# The corpus is a throwaway root built by this file: the gate's scripts are copied into it and a stub
# `cargo` leaves a stub `parity-measure` in place, so this check never compiles the measurer and never
# reads `fixtures/corpus/` (minutes). The six board slugs come out of `compare.py`, because that list
# is the one the comparison enforces and a second copy would only agree until one of them moved.
#
# It is run by `scripts/test-worktree-tooling.sh`, which globs `scripts/tests/*.sh`, and so by `just
# check`.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

unset CAMCRAFT_PARITY_TIMEOUT_SECONDS CAMCRAFT_PARITY_SKIP_KNOWN_TIMEOUTS

ROOT="$WORK/root"
PARITY="$ROOT/scripts/parity"
CORPUS="$ROOT/fixtures/corpus"
STUB_BIN="$WORK/bin"

expect_lacks() {
  local label=$1 file=$2 needle=$3
  if grep -Fq -- "$needle" "$file" 2>/dev/null; then
    fail "$label (unexpected «$needle» in $file)"
    sed 's/^/      /' "$file" >&2
  else pass "$label"; fi
}

# The gate as `run.sh` runs it from a checkout: the scripts are the real ones, and only the measurer is
# a stub (it answers every artefact `parsed` at once). `run.sh` derives its root from its own path and
# looks for the measurer under `$ROOT/target/parity`, so both are placed where the real gate expects
# them instead of the script being edited for the test.
mkdir -p "$PARITY" "$ROOT/target/parity/release" "$CORPUS" "$STUB_BIN"
cp "$REPO_ROOT/scripts/parity/run.sh" "$REPO_ROOT/scripts/parity/collect.py" \
  "$REPO_ROOT/scripts/parity/compare.py" "$REPO_ROOT/scripts/parity/guard_errors.py" "$PARITY/"
cat >"$ROOT/target/parity/release/parity-measure" <<'STUB'
#!/usr/bin/env bash
printf '{"status": "parsed", "polygons": 1, "contour_area_mm2": 1.0, "points": 4}\n'
STUB
chmod +x "$ROOT/target/parity/release/parity-measure"
cat >"$STUB_BIN/cargo" <<'STUB'
#!/usr/bin/env bash
# `run.sh` builds the measurer here; the test has already placed the stub it will run.
exit 0
STUB
chmod +x "$STUB_BIN/cargo"

# `parsed` pins what the stub measures, `skipped` and `timeout` pin the carried record on one artefact
# of `kicad-2l-simple`, and every board carries two artefacts, so a full comparison is twelve entries.
build_goldens() { # <parsed|skipped|timeout>
  python3 - "$REPO_ROOT/scripts/parity/compare.py" "$REPO_ROOT/scripts/parity/collect.py" \
    "$CORPUS" "$1" <<'PY'
import importlib.util
import json
import sys
from pathlib import Path


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


compare = load("parity_compare", sys.argv[1])
collect = load("parity_collect", sys.argv[2])
corpus, mode = Path(sys.argv[3]), sys.argv[4]

header = {
    "flatten_tolerance_mm": collect.FLATTEN_TOLERANCE_MM,
    "timeout_seconds": collect.TIMEOUT_SECONDS,
}
measured = {"status": "parsed", "polygons": 1, "contour_area_mm2": 1.0, "points": 4}
zero = {"polygons": 0, "contour_area_mm2": 0.0, "points": 0}
carried = {"skipped": {"status": "skipped", **zero}, "timeout": {"status": "timeout", **zero}}
carried["diverged"] = {**measured, "polygons": 2}

for slug in compare.EXPECTED_BOARDS:
    board = corpus / slug
    board.mkdir(parents=True, exist_ok=True)
    artefacts = {}
    for role in ("top", "bottom"):
        (board / f"{role}.gbr").write_text("stub\n", encoding="utf-8")
        pin = carried[mode] if mode != "parsed" and (slug, role) == ("kicad-2l-simple", "top") else measured
        artefacts[role] = dict(pin)
    (board / "parity.json").write_text(
        json.dumps({**header, "artefacts": artefacts}, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
PY
}

run_gate() { # [run.sh args...]
  PATH="$STUB_BIN:$PATH" bash "$PARITY/run.sh" "$@"
}
run_degraded_gate() { # the documented local speedup: CAMCRAFT_PARITY_SKIP_KNOWN_TIMEOUTS=1
  PATH="$STUB_BIN:$PATH" CAMCRAFT_PARITY_SKIP_KNOWN_TIMEOUTS=1 bash "$PARITY/run.sh"
}

echo "== a measured corpus is green, and the counter says how much was compared =="
build_goldens parsed
expect_ok "a check whose every artefact is measured passes" run_gate
expect_contains "and reports the match" "$WORK/out" "the corpus matches its goldens"
# Twelve entries, all measured. A zero here would be the dead counter of T14; the point is that it
# counts measurements, so the number equals the entries that went through the comparison.
expect_contains "the summary counts the twelve entries it compared" "$WORK/out" "(12 compared)"

echo "== a pinned skip the check carries through fails the gate =="
build_goldens skipped
expect_fail "a plain check does not stay green while an artefact is carried unmeasured" run_gate
expect_contains "the failure names the carried artefact" "$WORK/err" "kicad-2l-simple/top"
expect_contains "and names --update as the re-pin route" "$WORK/err" "run.sh --update"
expect_contains "and names --measure-skipped as the measuring route" "$WORK/err" "--measure-skipped"
expect_lacks "the run does not also claim the corpus matches its goldens" \
  "$WORK/out" "the corpus matches its goldens"
# Eleven of twelve: the carried entry was not compared, so it is not counted, and a green number that
# counted it would be the same lie in a smaller font.
expect_contains "and the counter excludes the carried entry" "$WORK/out" "(11 compared)"

echo "== a real divergence from a measured golden is also summarised by the counter =="
build_goldens diverged
expect_fail "a measured artefact whose number disagrees with its golden fails the gate" run_gate
expect_contains "and the run that failed still says how many entries it compared" "$WORK/out" "(12 compared)"

echo "== the deliberate speedup stays usable, but says it is degraded =="
build_goldens timeout
expect_ok "the pinned-timeout speedup still exits 0 (it is an explicit opt-in)" run_degraded_gate
expect_contains "and announces that the gate is degraded" "$WORK/err" "PARITY GATE DEGRADED"
expect_contains "naming the reason: the pinned timeouts are not measured" \
  "$WORK/err" "does not measure artefacts the goldens pin \`timeout\`"
expect_contains "the per-entry advisory calls the carried entry an assumed timeout" \
  "$WORK/err" "assumed timeout (pinned in the golden as \`timeout\`"
expect_lacks "and never calls it a pinned skip, which is a different record" \
  "$WORK/err" "are pinned \`skipped\`"
# The carried timeout was not measured either, so it is not evidence of a comparison.
expect_contains "the counter excludes the carried timeout as well" "$WORK/out" "(11 compared)"

summary
