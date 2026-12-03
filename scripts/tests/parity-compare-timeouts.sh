#!/usr/bin/env bash
# Behaviour tests for what `scripts/parity/compare.py` does with `timeout_seconds` (task 122 S17(d)).
#
# The property has two halves and they pull in opposite directions: the per-artefact budget is a policy
# value, not a measurement, so comparing it would fail on every re-measure and the goldens would go
# stale for a reason nobody changed; the header budget *is* the committed default the corpus tolerates,
# so it has to keep being compared exactly or a retune could land in a golden without a diff to review.
#
# The corpus here is a throwaway directory built by this file and the measurement is written by hand,
# so the check runs in seconds and never reads `fixtures/corpus/`. The board list is not copied: it is
# read out of `compare.py`, because that list is the one `compare.py` enforces and a second copy would
# only agree until one of them moved.
#
# It is run by `scripts/test-worktree-tooling.sh`, which globs `scripts/tests/*.sh`, and so by `just
# check`.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

COMPARE="$REPO_ROOT/scripts/parity/compare.py"

# One artefact per board is enough: the assertions are about a field the comparison walks per entry,
# and the board enumeration is compare.py's own fixed list, which the builder reads from there.
build() { # <corpus> <measured> <golden-header> <golden-entry-budget> <measured-header> <measured-entry-budget>
  python3 - "$COMPARE" "$@" <<'PY'
import importlib.util
import json
import sys
from pathlib import Path

spec = importlib.util.spec_from_file_location("parity_compare", sys.argv[1])
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

corpus = Path(sys.argv[2])
measured = Path(sys.argv[3])
golden_header, golden_entry, measured_header, measured_entry = (int(a) for a in sys.argv[4:8])


def entry(budget):
    return {
        "status": "parsed",
        "polygons": 5,
        "contour_area_mm2": 1.0,
        "points": 4,
        "timeout_seconds": budget,
    }


corpus.mkdir(parents=True, exist_ok=True)
for slug in module.EXPECTED_BOARDS:
    board = corpus / slug
    board.mkdir(exist_ok=True)
    (board / "parity.json").write_text(
        json.dumps(
            {
                "flatten_tolerance_mm": 0.01,
                "timeout_seconds": golden_header,
                "artefacts": {"top": entry(golden_entry)},
            },
            indent=2,
            sort_keys=True,
        )
        + "\n",
        encoding="utf-8",
    )
measured.write_text(
    json.dumps(
        {
            "flatten_tolerance_mm": 0.01,
            "timeout_seconds": measured_header,
            "boards": {slug: {"top": entry(measured_entry)} for slug in module.EXPECTED_BOARDS},
        },
        indent=2,
        sort_keys=True,
    )
    + "\n",
    encoding="utf-8",
)
PY
}

echo "== an identical corpus and measurement compare clean =="
build "$WORK/identical" "$WORK/identical.json" 90 30 90 30
expect_ok "a corpus that matches its goldens on every compared field passes" \
  python3 "$COMPARE" "$WORK/identical" "$WORK/identical.json"
expect_contains "and reports the match instead of a divergence" \
  "$WORK/out" "the corpus matches its goldens"

echo "== a per-entry budget is a policy value, not a measurement =="
# Every golden pins 999 s where the measurement carries the 30 s the derivation gave it. A comparison
# that walked the entry would diverge on all six boards; S17(d) says it must not.
build "$WORK/budgets" "$WORK/budgets.json" 90 999 90 30
expect_ok "per-artefact budgets differing from the measurement do not diverge" \
  python3 "$COMPARE" "$WORK/budgets" "$WORK/budgets.json"
expect_contains "and the run still reports a clean comparison" \
  "$WORK/out" "the corpus matches its goldens"

echo "== the header budget is still compared exactly =="
build "$WORK/header" "$WORK/header.json" 7 30 90 30
expect_fail "a golden header that disagrees with the tree fails the comparison" \
  python3 "$COMPARE" "$WORK/header" "$WORK/header.json"
expect_contains "the divergence names the field, both values and the board" \
  "$WORK/err" "kicad-2l-simple: timeout_seconds is 90 in the tree and 7 in the golden"

summary
