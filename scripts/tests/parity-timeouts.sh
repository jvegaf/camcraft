#!/usr/bin/env bash
# Behaviour tests for the per-artefact timeout of the parity harness (task 122 S17, R3-001).
#
# The subject is `scripts/parity/collect.py`, not `run.sh`: `run.sh` builds the measurer and measures the
# committed corpus, so a check over it costs minutes and needs a release build. Here the corpus is a
# throwaway directory and the measurer is a stub that sleeps instead of parsing, so this file runs in
# seconds and never reads `fixtures/corpus/`. What it pins is the three things a per-artefact budget can
# regress into silently: the derivation at its boundaries, the budget a measurement is given and the one
# the document then carries, and the wider budget a re-pin has to measure under (R3-002).
#
# It is run by `scripts/test-worktree-tooling.sh`, which globs `scripts/tests/*.sh`, and so by `just
# check`.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

COLLECT="$REPO_ROOT/scripts/parity/collect.py"
MEASURER="$WORK/parity-measure-stub"
CORPUS="$WORK/corpus"
GOLDEN_HEADER=4

expect_eq() {
  local label=$1 actual=$2 expected=$3
  if [ "$actual" = "$expected" ]; then
    pass "$label"
  else
    fail "$label (expected «$expected», got «$actual»)"
  fi
}

echo "== the derivation: max(30, ceil(seconds * 1.5)) =="
if ! python3 - "$COLLECT" >"$WORK/derived" 2>"$WORK/err" <<'PY'
import importlib.util
import sys

spec = importlib.util.spec_from_file_location("parity_collect", sys.argv[1])
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
for seconds in ("0.2", "20.0", "20.1", "20.6", "74.0"):
    print(f"{seconds} {module.derived_budget(float(seconds))}")
PY
then
  fail "the derivation probe ran"
  sed 's/^/      /' "$WORK/err" >&2
fi
derived() {
  awk -v key="$1" '$1 == key { print $2 }' "$WORK/derived"
}

expect_eq "a fast artefact is held to the 30 s floor" "$(derived 0.2)" 30
expect_eq "a measurement exactly on the floor stays at 30 s" "$(derived 20.0)" 30
expect_eq "a measurement just above the floor rounds up" "$(derived 20.1)" 31
expect_eq "the 1.5 factor is applied before rounding, not after" "$(derived 20.6)" 31
expect_eq "the slow layer's 74 s derives 111, not the header" "$(derived 74.0)" 111

echo "== the budget handed to the measurer, and the one the document carries =="
cat >"$MEASURER" <<'STUB'
#!/usr/bin/env bash
# Stands in for `parity-measure`: an `inner-slow` artefact takes two seconds and then measures, an
# `inner-stuck` one takes five, every other artefact answers at once. Two seconds is longer than the
# one-second budgets the fixture pins and shorter than the four-second header, so the two budgets are
# told apart by the status alone; five is longer than the header, so an unbounded or global-90 s re-pin
# budget is told apart from the header's four.
case "$1" in
  */inner-slow.gbr) sleep 2 ;;
  */inner-stuck.gbr) sleep 5 ;;
esac
printf '{"status": "parsed", "polygons": 0, "contour_area_mm2": 0.0, "points": 0}\n'
STUB
chmod +x "$MEASURER"

golden_with_header() { # <board> <header> <artefacts-json> [artefact-file...]
  local board=$1 header=$2 artefacts=$3 name
  shift 3
  mkdir -p "$CORPUS/$board"
  printf 'stub\n' >"$CORPUS/$board/top.gbr"
  for name in "$@"; do printf 'stub\n' >"$CORPUS/$board/$name"; done
  printf '{"flatten_tolerance_mm": 0.01, "timeout_seconds": %d, "artefacts": %s}\n' \
    "$header" "$artefacts" >"$CORPUS/$board/parity.json"
}

golden() { # <board> <artefacts-json> [artefact-file...]
  local board=$1 artefacts=$2
  shift 2
  golden_with_header "$board" "$GOLDEN_HEADER" "$artefacts" "$@"
}

# The shape R3-002 names: an artefact whose golden pins a budget derived from a short failure clock (one
# second), in a board whose header is four. And a board whose entries carry no budget of their own, so
# the header is what they are measured under.
golden pinned '{"inner-slow": {"status": "refused", "polygons": 0, "contour_area_mm2": 0.0, "points": 0, "timeout_seconds": 1}, "top": {"status": "refused", "polygons": 0, "contour_area_mm2": 0.0, "points": 0, "timeout_seconds": 1}}' inner-slow.gbr
golden header '{"inner-slow": {"status": "parsed", "polygons": 0, "contour_area_mm2": 0.0, "points": 0}, "top": {"status": "parsed", "polygons": 0, "contour_area_mm2": 0.0, "points": 0}}' inner-slow.gbr
# A `skipped` artefact slower than the header: after a re-pin it must still be cut off, at four seconds.
golden stubborn '{"inner-stuck": {"status": "skipped", "polygons": 0, "contour_area_mm2": 0.0, "points": 0, "timeout_seconds": 1}, "top": {"status": "parsed", "polygons": 0, "contour_area_mm2": 0.0, "points": 0}}' inner-stuck.gbr
# An artefact the goldens never closed off, whose own one-second bound is shorter than the four-second
# header: a re-pin measures it under the header, and the header is below the 30 s floor.
golden floor '{"inner-stuck": {"status": "refused", "polygons": 0, "contour_area_mm2": 0.0, "points": 0, "timeout_seconds": 1}, "top": {"status": "parsed", "polygons": 0, "contour_area_mm2": 0.0, "points": 0}}' inner-stuck.gbr
# A fast artefact on a board whose header is ninety seconds. Its own measurement derives the 30 s floor,
# which sits *below* the default the corpus already tolerated, so the bound written into its golden is the
# header's ninety and not thirty (task 122 S17(b)).
golden_with_header wide 90 '{"top": {"status": "parsed", "polygons": 0, "contour_area_mm2": 0.0, "points": 0}}'

value_of() { # <board> <role> <key>
  python3 - "$WORK/out" "$1" "$2" "$3" <<'PY'
import json
import sys

document, board, role, key = sys.argv[1:5]
print(json.load(open(document, encoding="utf-8"))["boards"][board][role][key])
PY
}

expect_ok "a check run measures every artefact" python3 "$COLLECT" "$CORPUS" "$MEASURER"
expect_eq "the artefact's own one-second budget is the one enforced" \
  "$(value_of pinned inner-slow status)" timeout
expect_eq "and the document carries that budget, not the header or the global" \
  "$(value_of pinned inner-slow timeout_seconds)" 1
expect_eq "a fresh measurement derives the floor" "$(value_of pinned top timeout_seconds)" 30
expect_eq "an entry with no budget of its own is measured under the header default" \
  "$(value_of header inner-slow status)" parsed
expect_eq "a fast artefact under a 90 s header is pinned at 90, not at the derived 30" \
  "$(value_of wide top timeout_seconds)" 90

echo "== a re-pin measures under the greater of the artefact's budget and the header =="
# The header is used as written: `header_budget()` only ceils it. The 30 s floor belongs to the value a
# measurement derives (`derived_budget()`), never to the bound a run is measured under.
expect_ok "a re-pin measures every artefact" python3 "$COLLECT" --measure-skipped "$CORPUS" "$MEASURER"
expect_eq "a refused artefact pinned at 1 s is measured under the 4 s header" \
  "$(value_of pinned inner-slow status)" parsed
expect_eq "and its re-pinned budget is derived from what this run measured" \
  "$(value_of pinned inner-slow timeout_seconds)" 30
expect_eq "a still-hanging artefact stays skipped instead of being pinned as timeout" \
  "$(value_of stubborn inner-stuck status)" skipped
expect_contains "the re-pin budget is the header's 4 s, not the global constant and not unbounded" \
  "$WORK/err" "does not finish within 4s"
expect_eq "the bound enforced under a header below the floor is the header's own 4 s, not 30" \
  "$(value_of floor inner-stuck timeout_seconds)" 4

summary
