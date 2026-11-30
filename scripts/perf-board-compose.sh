#!/usr/bin/env bash
# Task 119 S5: the board-composition regression gate, in release.
#
# Runs the two `#[ignore]`d measurements in `cam-geom/tests/board_compose_time.rs` -- the instrument
# task 119 T2 built to measure the indexed near-miss retry -- and fails when a copper layer composes
# past the ceiling declared in that file (pinned release time x `ALLOWED_FACTOR`). It reuses that
# instrument instead of carrying a second one, and it runs in release because the release number is
# the product: the same code is ~4.3x slower in a debug build (L8).
#
# Why a script and not just `cargo test`, like `benches/check_regression.sh`: `cargo test` exits 0
# when a filter matches no test, so a gate whose tests were renamed or un-`#[ignore]`d would measure
# nothing and pass. This script reads the measurement lines the instrument prints and fails when they
# are missing. The ceiling itself is asserted by the test, not recomputed here.
#
# It composes two whole copper layers (~30 s after the build), so it is not part of `just check`:
# `just perf`, and the dispatch-only `perf` job in `.github/workflows/ci.yml`.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORKSPACE_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
TEST="board_compose_time"
LAYERS=(top bottom)

echo "Board composition gate (release), from $WORKSPACE_ROOT:"
echo "  instrument: src-tauri/crates/cam-geom/tests/board_compose_time.rs"
echo "  ceiling:    the pinned release time per layer x the factor declared in that file"

LOG="$(mktemp "${TMPDIR:-/tmp}/cam-geom-board-compose-gate.XXXXXX.log")"
trap 'rm -f "$LOG"' EXIT

cd "$WORKSPACE_ROOT"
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

echo ""
echo "OK: ${#LAYERS[@]} copper layers composed and measured against their declared ceiling."
