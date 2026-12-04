#!/usr/bin/env bash
# Behaviour tests for the board-composition gate's fail-closed half (task 122 S6, T22).
#
# `scripts/perf-board-compose.sh` is the only automatic tie between the board's release ceiling and a
# measurement, and `cargo test` exits 0 when its filter matches no test. So every way the gate can
# measure nothing gets its own case here: the layer instrument silent, the board import silent, the
# ceiling line absent (a debug-profile run, where the assertion in `folder.rs` compiles out), the
# filter matching nothing (a renamed test), and `cargo` itself failing. Task 122 T22 added the same
# three cases for the recovered layer's pin (`fallback_cost.rs`, `#[ignore]`d): its measurement line
# absent, its filter matching nothing, and its `cargo test` failing or absent. The instruments are stubs and
# the gate is the real script, copied into a throwaway tree: what is asserted is the operator's view —
# the exit code and the message naming what did not run — not the devices inside the gate.
#
# It is run by `scripts/test-worktree-tooling.sh`, which globs `scripts/tests/*.sh`, and so by `just
# check`.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

GATE="$WORK/repo/scripts/perf-board-compose.sh"
mkdir -p "$(dirname "$GATE")" "$WORK/bin"
cp "$REPO_ROOT/scripts/perf-board-compose.sh" "$GATE"

# `cargo` stands in for the three invocations the gate makes, keyed on the `--test` it is given. The
# fixture it cats is the output the corresponding instrument would print in a passing release run; the
# exit is per test, so a step later in the gate can fail on its own without the first one failing first.
cat >"$WORK/bin/cargo" <<'STUB'
#!/usr/bin/env bash
case "$*" in
  *"--test board_compose_time"*) cat "${CARGO_STUB_GEOM:?}"; exit "${CARGO_STUB_GEOM_EXIT:-${CARGO_STUB_EXIT:-0}}" ;;
  *"--test folder"*) cat "${CARGO_STUB_FOLDER:?}"; exit "${CARGO_STUB_FOLDER_EXIT:-${CARGO_STUB_EXIT:-0}}" ;;
  *"--test fallback_cost"*) cat "${CARGO_STUB_FALLBACK:?}"; exit "${CARGO_STUB_FALLBACK_EXIT:-${CARGO_STUB_EXIT:-0}}" ;;
  *) echo "cargo stub: unhandled: $*" >&2; exit 1 ;;
esac
STUB
chmod +x "$WORK/bin/cargo"

# The per-layer fixture satisfies both greps in the gate: `^top: compose N s,` and `^top: N s against
# a N s ceiling`, from `board_compose_time.rs`'s `compose` and `assert_within_gate`.
cat >"$WORK/geom-ok.txt" <<'OUT'
top: compose 2.22 s, 35 boundaries, 5104 vertices, 0 constructs skipped, 482.196871963207457 mm2, signature 0x032b86df93efed36
top: 2.22 s against a 2.78 s ceiling (2.22 s pinned in release on 2026-12-04 x 1.25)
bottom: compose 2.30 s, 64 boundaries, 5543 vertices, 1 constructs skipped, 901.413463803437935 mm2, signature 0x7e81120e7350162a
bottom: 2.30 s against a 2.88 s ceiling (2.30 s pinned in release on 2026-12-04 x 1.25)
OUT

# The board fixture satisfies `^kicad-2l-simple at tolerance N mm: N s of layer import` and
# `^board: N s against a N s ceiling`, plus the test-result line a real `cargo test` prints.
cat >"$WORK/folder-ok.txt" <<'OUT'
running 1 test
kicad-2l-simple at tolerance 0.0100 mm: 7.61 s of layer import across 8 files
board: 7.61 s against a 9.51 s ceiling (7.61 s measured in release on 2026-12-04 x 1.25)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out; finished in 7.61s
OUT

grep -v '^board: ' "$WORK/folder-ok.txt" >"$WORK/folder-no-ceiling.txt"
printf 'running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out\n' \
  >"$WORK/folder-nothing.txt"
grep -v '^top: compose' "$WORK/geom-ok.txt" >"$WORK/geom-silent.txt"

# The recovered-layer fixture satisfies the gate's single grep,
# `^substitute-altium/top: boundaries=N, points=N, trees=N (N batch / N halving), fnv1a=`, from
# `the_recovered_layer_is_the_region_the_abandoned_tree_pairs`'s `println!`.
cat >"$WORK/fallback-ok.txt" <<'OUT'
running 1 test
substitute-altium/top: boundaries=634, points=20472, trees=5 (3 batch / 2 halving), fnv1a=16523267919461142572 (0xe54e70a0f416d02c)
test the_recovered_layer_is_the_region_the_abandoned_tree_pairs ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 4.00s
OUT

grep -v '^substitute-altium/top: ' "$WORK/fallback-ok.txt" >"$WORK/fallback-silent.txt"
printf 'running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out\n' \
  >"$WORK/fallback-nothing.txt"

gate() { # $1 = geometry output, $2 = folder output, $3 = cargo exit, $4 = recovery output, $5 = recovery exit
  env PATH="$WORK/bin:$PATH" \
    CARGO_STUB_GEOM="$WORK/$1" CARGO_STUB_FOLDER="$WORK/$2" CARGO_STUB_EXIT="$3" \
    CARGO_STUB_FALLBACK="$WORK/${4:-fallback-ok.txt}" CARGO_STUB_FALLBACK_EXIT="${5:-}" \
    bash "$GATE"
}

echo "== the gate passes when both instruments measure =="
expect_ok "both measurements present and under their ceilings exits 0" gate geom-ok.txt folder-ok.txt 0

echo "== a missing board ceiling line (debug-profile run) fails =="
expect_fail "the gate fails when the ceiling line is missing" \
  gate geom-ok.txt folder-no-ceiling.txt 0
expect_contains "and names the missing ceiling line" "$WORK/err" \
  "no 'board: ... against a ... ceiling' line"

echo "== a filter that matches no test (a renamed test) fails =="
expect_fail "the gate fails when the filter matches no test" \
  gate geom-ok.txt folder-nothing.txt 0
expect_contains "and says the gate measured nothing" "$WORK/err" \
  "no 'kicad-2l-simple ... of layer import' measurement"

echo "== a silent layer instrument fails =="
expect_fail "the gate fails when the layer instrument prints no measurement" \
  gate geom-silent.txt folder-ok.txt 0
expect_contains "and names the missing layer line" "$WORK/err" "no 'top: compose' measurement"

echo "== a failing cargo fails =="
expect_fail "the gate propagates a failing cargo test" gate geom-ok.txt folder-ok.txt 101
expect_contains "and says the composition gate failed" "$WORK/err" \
  "the board composition gate failed (cargo test exit 101)"

echo "== a silent recovered-layer test fails =="
expect_fail "the gate fails when the recovered layer prints no measurement" \
  gate geom-ok.txt folder-ok.txt 0 fallback-silent.txt
expect_contains "and names the missing recovered-layer measurement" "$WORK/err" \
  "no 'substitute-altium/top: boundaries=...' measurement"

echo "== a recovered-layer filter that matches no test (a renamed test) fails =="
expect_fail "the gate fails when the recovered-layer filter matches no test" \
  gate geom-ok.txt folder-ok.txt 0 fallback-nothing.txt
expect_contains "and says the recovered layer measured nothing" "$WORK/err" \
  "no 'substitute-altium/top: boundaries=...' measurement"

echo "== a recovered-layer test that is absent or failing fails =="
expect_fail "the gate propagates a failing recovered-layer test" \
  gate geom-ok.txt folder-ok.txt 0 fallback-ok.txt 101
expect_contains "and says the recovered layer gate failed" "$WORK/err" \
  "the recovered layer gate failed (cargo test exit 101)"

summary
