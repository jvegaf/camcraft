#!/usr/bin/env bash
# Static invariants for the cam-geom bench gate (task 128): proves the gate can still block
# (baselines exist, the corpus bench is >= 1 ms, the scale rule stays measured-not-named) and the
# re-pin recipe stays safe. Runs in seconds, no cargo bench.
set -euo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

KERNEL="$REPO_ROOT/src-tauri/crates/cam-geom/benches/kernel.rs"
CHECK="$REPO_ROOT/src-tauri/crates/cam-geom/benches/check_regression.sh"
README="$REPO_ROOT/src-tauri/crates/cam-geom/benches/README.md"
CI="$REPO_ROOT/.github/workflows/ci.yml"
BASELINES="$REPO_ROOT/src-tauri/crates/cam-geom/benches/baselines/criterion"
CORPUS_ID="geom/offset_contours_kicad_large_pours_top"

# S1: every bench_function id declared in kernel.rs has a committed estimates.json.
ids=()
while IFS= read -r id; do
  [ -n "$id" ] && ids+=("$id")
done < <(sed -n 's/.*bench_function("\([^"]*\)".*/\1/p' "$KERNEL")

if [ ${#ids[@]} -eq 0 ]; then
  fail "S1: derived at least one bench_function id from kernel.rs"
else
  pass "S1: derived ${#ids[@]} bench_function id(s) from kernel.rs"
  for id in "${ids[@]}"; do
    mapped=${id//\//_}
    estimates="$BASELINES/$mapped/committed/estimates.json"
    if [ -f "$estimates" ]; then
      pass "S1: $id has committed estimates.json"
    else
      fail "S1: $id is missing committed estimates.json ($estimates)"
    fi
  done
fi

# S2: the corpus bench the gate depends on must still be declared — `ids` is the list S1 derived from
# kernel.rs — and its committed mean must be >= 1.0 ms. The baseline path comes from the derived id, so
# after a rename a stale committed directory can no longer satisfy this check on its own.
corpus_declared=0
# Guarded like S1: under `set -u`, bash older than 4.4 treats an empty array expansion as unbound and
# would abort before S2's diagnostic and before S3-S5 ever run.
if [ "${#ids[@]}" -gt 0 ]; then
  for id in "${ids[@]}"; do
    [ "$id" = "$CORPUS_ID" ] && corpus_declared=1
  done
fi
CORPUS_MAPPED="${CORPUS_ID//\//_}"
CORPUS_ESTIMATES="$BASELINES/$CORPUS_MAPPED/committed/estimates.json"
if [ "$corpus_declared" -ne 1 ]; then
  fail "S2: $CORPUS_ID is not declared in kernel.rs any more, so no live bench is covered by the scale check"
elif [ -f "$CORPUS_ESTIMATES" ]; then
  if mean_ns=$(python3 -c "import json,sys; d=json.load(open(sys.argv[1])); print(d['mean']['point_estimate'])" "$CORPUS_ESTIMATES" 2>"$WORK/s2err"); then
    if python3 -c "import sys; sys.exit(0 if float(sys.argv[1]) >= 1_000_000.0 else 1)" "$mean_ns" 2>>"$WORK/s2err"; then
      pass "S2: corpus bench ($CORPUS_ID) committed mean is >= 1.0 ms (${mean_ns} ns)"
    else
      fail "S2: corpus bench ($CORPUS_ID) committed mean is < 1.0 ms (${mean_ns} ns); the scale gate would go dormant"
    fi
  else
    fail "S2: could not read corpus bench mean from $CORPUS_ESTIMATES"
    sed 's/^/      /' "$WORK/s2err" >&2 2>/dev/null || true
  fi
else
  fail "S2: corpus bench committed estimates.json is missing ($CORPUS_ESTIMATES)"
fi

# S3: the scale rule stays measured-not-named in check_regression.sh.
if s3_all=$(grep -E '^[[:space:]]*(export[[:space:]]+|readonly[[:space:]]+)?INFORMATIVE_MAX_MS=' "$CHECK") \
  && [ -z "$(printf '%s\n' "$s3_all" | grep -Ev '^[[:space:]]*(export[[:space:]]+|readonly[[:space:]]+)?INFORMATIVE_MAX_MS=1([[:space:]]+(#.*)?|[[:space:]]*)$' || true)" ]; then
  pass "S3: check_regression.sh has active INFORMATIVE_MAX_MS=1 (exact; no contradicting assignment)"
else
  fail "S3: check_regression.sh must have INFORMATIVE_MAX_MS=1 as every active assignment (no comment, no other value)"
fi

if s3_all=$(grep -E '^[[:space:]]*(export[[:space:]]+|readonly[[:space:]]+)?THRESHOLD_PCT=' "$CHECK") \
  && [ -z "$(printf '%s\n' "$s3_all" | grep -Ev '^[[:space:]]*(export[[:space:]]+|readonly[[:space:]]+)?THRESHOLD_PCT=10([[:space:]]+(#.*)?|[[:space:]]*)$' || true)" ]; then
  pass "S3: check_regression.sh has active THRESHOLD_PCT=10 (exact; no contradicting assignment)"
else
  fail "S3: check_regression.sh must have THRESHOLD_PCT=10 as every active assignment (no comment, no other value)"
fi

# S3: no bench-id special case (no kernel.rs bench id in non-comment lines).
ids_in_logic=0
for id in ${ids[@]+"${ids[@]}"}; do
  mapped=${id//\//_}
  if grep -v '^[[:space:]]*#' "$CHECK" | grep -Fq -- "$id"; then
    fail "S3: check_regression.sh contains bench id outside comments ($id) — scale rule must not become a name allowlist"
    ids_in_logic=1
  fi
  if grep -v '^[[:space:]]*#' "$CHECK" | grep -Fq -- "$mapped"; then
    fail "S3: check_regression.sh contains mapped bench name outside comments ($mapped) — scale rule must not become a name allowlist"
    ids_in_logic=1
  fi
done
if [ "$ids_in_logic" -eq 0 ] && [ ${#ids[@]} -gt 0 ]; then
  pass "S3: check_regression.sh contains no kernel.rs bench id outside comments (scale rule is not a name allowlist)"
elif [ ${#ids[@]} -eq 0 ]; then
  fail "S3: cannot verify name-allowlist absence because no bench ids were derived from kernel.rs"
fi

# S4: the README re-pin recipe creates committed/ before copying (inside the fenced bash block).
if python3 - "$README" >"$WORK/s4out" 2>"$WORK/s4err" <<'PY'
import sys
from pathlib import Path

readme = Path(sys.argv[1]).read_text(encoding='utf-8')

# Extract fenced bash blocks.
blocks = []
cur = []
in_block = False
is_bash = False
for line in readme.splitlines():
    if not in_block:
        if line.strip().startswith('```bash'):
            in_block = True
            is_bash = True
            cur = []
        continue
    if line.strip().startswith('```'):
        if is_bash:
            blocks.append('\n'.join(cur))
        in_block = False
        is_bash = False
        cur = []
        continue
    cur.append(line)

# Find the re-pin recipe block: contains the committed copy.
recipe = None
for b in blocks:
    if 'shutil.copyfile' in b and 'committed' in b:
        recipe = b
        break
if recipe is None:
    print('no fenced bash block containing the committed copy recipe found', file=sys.stderr)
    sys.exit(2)

mkdir_idx = recipe.find('.mkdir(')
copy_idx = recipe.find('shutil.copyfile')
if mkdir_idx == -1:
    print('recipe block has no mkdir for committed/', file=sys.stderr)
    sys.exit(3)
if copy_idx == -1:
    print('recipe block has no shutil.copyfile', file=sys.stderr)
    sys.exit(4)
if mkdir_idx > copy_idx:
    print('mkdir appears after copy in recipe block', file=sys.stderr)
    sys.exit(5)
# The mkdir target is the committed dir (appears before .mkdir on the same expression).
window = recipe[max(0, mkdir_idx - 120):mkdir_idx + 120]
if 'committed' not in window:
    print('mkdir does not target committed/', file=sys.stderr)
    sys.exit(6)
sys.exit(0)
PY
then
  pass "S4: README re-pin recipe creates committed/ before copying inside the fenced bash block"
else
  fail "S4: README re-pin recipe missing mkdir-before-copy in fenced bash block"
  sed 's/^/      /' "$WORK/s4err" >&2 2>/dev/null || true
fi

# S5: the workflow invokes this test.
if grep -Fq 'scripts/tests/bench-gate-invariants.sh' "$CI"; then
  pass "S5: .github/workflows/ci.yml invokes scripts/tests/bench-gate-invariants.sh"
else
  fail "S5: .github/workflows/ci.yml does not invoke scripts/tests/bench-gate-invariants.sh"
fi

summary
