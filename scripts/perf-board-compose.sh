#!/usr/bin/env bash
# Task 119 S5: the board-composition regression gate, in release.
#
# Three measurements, all in release:
#
# 1. `cam-geom/tests/board_compose_time.rs`, the instrument task 119 T2 built to measure the indexed
#    near-miss retry: fails when a copper layer composes past the ceiling declared in that file
#    (pinned release time x `ALLOWED_FACTOR`). It reuses that instrument instead of carrying a second
#    one, and it runs in release because the release number is the product: the same code is ~4.3x
#    slower in a debug build (L8).
# 2. `cam-import/tests/folder.rs`'s board import (`kicad-2l-simple`), the other quantity and the
#    other ceiling: the sum of the folder's per-layer parse-plus-compose times against
#    `MEASURED_BOARD_SECONDS x ALLOWED_BOARD_FACTOR` there. Task 122 S6 registered that this test ran
#    nowhere automatically -- `just perf` and the `perf` job measured only the first instrument -- so
#    the ceiling travelled with a gate that never asked its question. It is asked here now.
# 3. `cam-gerber/tests/fallback_cost.rs`'s `the_recovered_layer_is_the_region_the_abandoned_tree_pairs`,
#    which pins the region `substitute-altium/top` recovers through (634 contours, 20 472 points, the
#    batch/halving tree split and one FNV-1a over the whole region). It is `#[ignore]`d -- it composes a
#    whole layer, 4.0 s in release against 32.4 s in debug -- so the same `cargo test` exit-0-with-no-
#    match property applied to it: it had a pin, a runnable command in its doc comment, and no gate.
#    Task 122 T22's ninth guard of that shape; it runs here.
#
# Why a script and not just `cargo test`, like `benches/check_regression.sh`: `cargo test` exits 0
# when a filter matches no test, so a gate whose tests were renamed or un-`#[ignore]`d would measure
# nothing and pass. This script reads the measurement lines the instruments print and fails when they
# are missing. The ceilings themselves are asserted by the tests, not recomputed here.
#
# It composes two whole copper layers, imports the board and recovers one whole layer (~35 s after the
# build; the recovered layer adds ~4 s of that), so it is not part of `just check`: `just perf`, and the
# dispatch-only `perf` job in `.github/workflows/ci.yml`. That job prints its host because both ceilings
# are quiet-host bounds over wall clocks.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORKSPACE_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
TEST="board_compose_time"
LAYERS=(top bottom)
FOLDER_TEST="folder"
FOLDER_BOARD="a_corpus_board_imports_through_the_folder_import_at_the_floor"
RECOVERY_TEST="fallback_cost"
RECOVERY_CASE="the_recovered_layer_is_the_region_the_abandoned_tree_pairs"

echo "Board composition gate (release), from $WORKSPACE_ROOT:"
echo "  instruments: src-tauri/crates/cam-geom/tests/board_compose_time.rs"
echo "               src-tauri/crates/cam-import/tests/folder.rs"
echo "               src-tauri/crates/cam-gerber/tests/fallback_cost.rs"
echo "  ceilings:    the pinned release time per layer x the factor declared in each file"
echo "  pins:        the recovered layer's contours, points, tree split and FNV-1a"

LOG="$(mktemp "${TMPDIR:-/tmp}/cam-geom-board-compose-gate.XXXXXX.log")"
trap 'rm -f "$LOG"' EXIT

cd "$WORKSPACE_ROOT"

# The per-layer compose gate. `tee` keeps its output in the log the checks below read; the status is
# the pipeline's, not `tee`'s.
set +e
cargo test -p cam-geom --release --test "$TEST" -- --ignored --nocapture 2>&1 | tee "$LOG"
status=${PIPESTATUS[0]}
set -e

if [ "$status" -ne 0 ]; then
  echo "" >&2
  echo "FAIL: the board composition gate failed (cargo test exit $status): a layer composed past its" >&2
  echo "      ceiling, or the instrument itself broke. The measurement and the ceiling are above." >&2
  exit "$status"
fi

missing=0
for layer in "${LAYERS[@]}"; do
  if ! grep -Eq "^${layer}: compose [0-9.]+ s," "$LOG"; then
    echo "FAIL: no '${layer}: compose' measurement in the output -- the gate ran nothing." >&2
    missing=1
  elif ! grep -Eq "^${layer}: [0-9.]+ s against a [0-9.]+ s ceiling" "$LOG"; then
    echo "FAIL: no '${layer}' measurement against its ceiling -- the ceiling check did not run." >&2
    missing=1
  fi
done
[ "$missing" -eq 0 ] || exit 1

# The board import ceiling. Same shape: run it, then require both the measurement and the ceiling line
# the test prints on its way through, so a renamed or `#[ignore]`d test fails here instead of passing
# with nothing measured.
echo ""
echo "Board import gate (release):"
set +e
cargo test -p cam-import --release --test "$FOLDER_TEST" "$FOLDER_BOARD" -- --nocapture 2>&1 \
  | tee -a "$LOG"
status=${PIPESTATUS[0]}
set -e

if [ "$status" -ne 0 ]; then
  echo "" >&2
  echo "FAIL: the board import gate failed (cargo test exit $status): the board imported past its" >&2
  echo "      ceiling, or the test itself broke. The measurement and the ceiling are above." >&2
  exit "$status"
fi

if ! grep -Eq "^kicad-2l-simple at tolerance [0-9.]+ mm: [0-9.]+ s of layer import" "$LOG"; then
  echo "FAIL: no 'kicad-2l-simple ... of layer import' measurement in the output -- the gate ran nothing." >&2
  missing=1
fi
if ! grep -Eq "^board: [0-9.]+ s against a [0-9.]+ s ceiling" "$LOG"; then
  echo "FAIL: no 'board: ... against a ... ceiling' line -- the board ceiling check did not run." >&2
  missing=1
fi
[ "$missing" -eq 0 ] || exit 1

# The recovered layer's pin. Same shape again: the test is `#[ignore]`d, so a renamed case or a filter
# that matches nothing leaves `cargo test` exiting 0 with nothing composed, and only the printed
# measurement says the pin was actually asked.
echo ""
echo "Recovered layer gate (release):"
set +e
cargo test -p cam-gerber --release --test "$RECOVERY_TEST" "$RECOVERY_CASE" -- --ignored --nocapture 2>&1 \
  | tee -a "$LOG"
status=${PIPESTATUS[0]}
set -e

if [ "$status" -ne 0 ]; then
  echo "" >&2
  echo "FAIL: the recovered layer gate failed (cargo test exit $status): the layer no longer recovers" >&2
  echo "      as the region pinned in fallback_cost.rs, or the test itself broke. The measurement and" >&2
  echo "      the pin are above." >&2
  exit "$status"
fi

if ! grep -Eq "^substitute-altium/top: boundaries=[0-9]+, points=[0-9]+, trees=[0-9]+ \([0-9]+ batch / [0-9]+ halving\), fnv1a=" "$LOG"; then
  echo "FAIL: no 'substitute-altium/top: boundaries=...' measurement in the output -- the gate ran nothing." >&2
  missing=1
fi
[ "$missing" -eq 0 ] || exit 1

echo ""
echo "OK: ${#LAYERS[@]} copper layers composed and measured against their declared ceiling, the"
echo "    board imported and measured against its own, and the recovered layer matched its pin."
