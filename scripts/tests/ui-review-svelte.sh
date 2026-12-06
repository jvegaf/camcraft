#!/usr/bin/env bash
# Tests for the Svelte/Tauri visual-review harness (task 125 T3+T4, S4+S6).
#
# This test must run without a display and without building anything: it reads the harness, the
# manifest and the justfile, it runs both harnesses only far enough to prove that an unknown scene
# is refused before a compositor, a frontend build or a Rust build is touched, and it drives
# `scripts/lib/ui-diff.py` directly over synthetic PNGs. The integration path (an actual capture)
# is opt-in through `just ui-review <scene>` / `just ui-review-determinism` and is not run here.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

HARNESS="$REPO_ROOT/scripts/ui-review-svelte.sh"
SWAY="$REPO_ROOT/scripts/ui-review-sway.sh"
MANIFEST="$REPO_ROOT/fixtures/ui/manifest.json"
JUSTFILE="$REPO_ROOT/justfile"

for path in "$HARNESS" "$SWAY" "$MANIFEST" "$JUSTFILE"; do
  if [ ! -f "$path" ]; then
    fail "missing file: $path"
    summary
    exit 1
  fi
done

# The recipe body of a `just` target: lines after `target:` (optionally parameterized) until the
# next unindented target. The space after the target name keeps `ui-review` from matching
# `ui-review-sway`.
recipe() { # target
  awk -v target="$1" '
    $0 ~ "^" target "([[:space:]].*)?:[[:space:]]*$" { inside = 1; next }
    inside && /^[^[:space:]#][^:]*:/ { exit }
    inside { print }
  ' "$JUSTFILE"
}

echo "== an unknown scene is refused before anything is launched =="
if ( cd "$REPO_ROOT" && bash "$HARNESS" definitely-not-a-scene ) >"$WORK/out" 2>"$WORK/err"; then
  fail "the harness accepted an unknown scene"
else
  pass "the harness refuses an unknown scene"
fi
if grep -Fq "escena desconocida" "$WORK/err"; then
  pass "the refusal names the unknown scene"
else
  fail "the refusal does not say «escena desconocida»"
  sed 's/^/      /' "$WORK/err" >&2
fi
if grep -Eq "pnpm build|cargo build|sway -c|grim " "$WORK/out" "$WORK/err"; then
  fail "the unknown scene was rejected only after a build or a compositor launch"
  sed 's/^/      /' "$WORK/out" >&2
  sed 's/^/      /' "$WORK/err" >&2
else
  pass "no build or compositor is started for an unknown scene"
fi
# A typo and a scene of the other renderer are different mistakes: the first has to name the ids
# that do exist, the second may point at the other harness.
if grep -Fq "svelte-workbench" "$WORK/err"; then
  pass "the unknown-scene refusal lists the tauri ids that exist"
else
  fail "the unknown-scene refusal does not list the tauri ids that exist"
  sed 's/^/      /' "$WORK/err" >&2
fi

echo "== every tauri scene declares the fields the harness reads =="
missing=$(jq -r '
  .scenes[] | select(.renderer == "tauri")
  | select(
      (.id | type) != "string"
      or (.reference | type) != "string"
      or (.artboard | type) != "string"
      or (.covers | type) != "array"
      or (.covers | length) == 0
      or (.route | type) != "string"
      or (.seed | type) != "object"
      or (.seed.recents | type) != "array"
    )
  | (.id // "<sin id>")
' "$MANIFEST")
if [ -z "$missing" ]; then
  pass "every tauri scene has id, reference, artboard, covers, route and seed.recents"
else
  fail "tauri scenes missing harness fields: $missing"
fi

for id in svelte-start-empty svelte-start-recents svelte-workbench; do
  if jq -e --arg id "$id" '.scenes[] | select(.id == $id and .renderer == "tauri")' \
    "$MANIFEST" >/dev/null; then
    pass "declared tauri scene: $id"
  else
    fail "missing tauri scene: $id"
  fi
done

for id in start-screen floating-shell settings; do
  if jq -e --arg id "$id" '.scenes[] | select(.id == $id and .renderer == "egui")' \
    "$MANIFEST" >/dev/null; then
    pass "existing egui scene keeps its renderer: $id"
  else
    fail "egui scene lost its renderer: $id"
  fi
done

if jq -e '.scenes[] | select(.id == "svelte-workbench")
  | select(.artboard == "design/ribbon-toolbar/02-tabbed-ribbon.html")' "$MANIFEST" >/dev/null; then
  pass "svelte-workbench points at the ribbon artboard"
else
  fail "svelte-workbench does not point at design/ribbon-toolbar/02-tabbed-ribbon.html"
fi

workbench_covers=$(jq -r '.scenes[] | select(.id == "svelte-workbench") | .covers | join(" ")' "$MANIFEST")
for part in ribbon browser inspector "status bar"; do
  if grep -Fqi -- "$part" <<<"$workbench_covers"; then
    pass "svelte-workbench covers names the $part"
  else
    fail "svelte-workbench covers does not name the $part"
  fi
done

recents_count=$(jq -r '.scenes[] | select(.id == "svelte-start-recents") | .seed.recents | length' "$MANIFEST")
if [ "${recents_count:-0}" -gt 0 ]; then
  pass "svelte-start-recents declares a seeded recents list ($recents_count entries)"
else
  fail "svelte-start-recents does not declare any seeded recents"
fi
empty_count=$(jq -r '.scenes[] | select(.id == "svelte-start-empty") | .seed.recents | length' "$MANIFEST")
if [ "${empty_count:-x}" = "0" ]; then
  pass "svelte-start-empty declares an empty recents list"
else
  fail "svelte-start-empty does not declare an empty recents list"
fi

echo "== the harness does not set the two variables that break WebKit paint =="
for var in WEBKIT_DISABLE_COMPOSITING_MODE LIBGL_ALWAYS_SOFTWARE; do
  if grep -Eq "^[[:space:]]*(export[[:space:]]+)?${var}=" "$HARNESS"; then
    fail "the harness sets $var"
  else
    pass "the harness does not set $var"
  fi
done

echo "== the frontend bundle is fresh by source mtimes, not by its existence =="
# A `build/` that exists is not a `build/` that matches the checkout: the harness used to skip
# `pnpm build` whenever index.html was present, so the capture showed UI the sources had already
# removed (task 125, S6). These assertions pin the decision and its refusal branch; the real rebuild
# path is exercised by `just ui-review <scene>`.
if grep -Fq 'frontend_newer_than_bundle' "$HARNESS" \
  && grep -Fq 'build/index.html' "$HARNESS" \
  && grep -Eq -- '-newer' "$HARNESS"; then
  pass "the harness compares source mtimes against build/index.html"
else
  fail "the harness does not decide freshness from source mtimes vs build/index.html"
fi
if grep -Fq 'find "$ROOT/src" -type f -newer' "$HARNESS"; then
  pass "the freshness check walks src/"
else
  fail "the freshness check does not walk src/"
fi
for config in svelte.config.js panda.config.ts package.json pnpm-lock.yaml; do
  if grep -Fq "$config" "$HARNESS"; then
    pass "the freshness check considers $config"
  else
    fail "the freshness check ignores $config"
  fi
done
if grep -Eq 'REBUILD_FRONTEND:-0.*== 1' "$HARNESS"; then
  pass "REBUILD_FRONTEND=1 still forces a frontend build"
else
  fail "REBUILD_FRONTEND=1 no longer forces a frontend build"
fi
if grep -Fq 'bundle viejo, no se captura' "$HARNESS" \
  && grep -Fq 'es más nuevo que build/index.html' "$HARNESS" \
  && grep -Eq 'stale%' "$HARNESS"; then
  pass "a still-stale bundle is refused and names the culprit file"
else
  fail "a still-stale bundle is not refused with the culprit file named"
fi
stale_line=$(grep -n 'bundle viejo, no se captura' "$HARNESS" | head -1 | cut -d: -f1)
capture_line=$(grep -n '^run_capture()' "$HARNESS" | head -1 | cut -d: -f1)
if [ -n "$stale_line" ] && [ -n "$capture_line" ] && [ "$stale_line" -lt "$capture_line" ]; then
  pass "the stale check runs before any capture"
else
  fail "the stale check does not run before the capture path"
fi
# The build script is the only lever that makes cargo re-expand `tauri::generate_context!` without
# editing a source file: touching build.rs re-runs it, which recompiles the crate that embeds ../build.
if grep -Eq 'touch[[:space:]]+"\$ROOT/src-tauri/build\.rs"' "$HARNESS" \
  && grep -Fq 'generate_context' "$HARNESS"; then
  pass "the harness touches src-tauri/build.rs and explains the re-embed"
else
  fail "the harness does not force cargo to re-embed the bundle via src-tauri/build.rs"
fi

echo "== paint is detected by content, not by a fixed sleep =="
if grep -Fq "identify -format '%k'" "$HARNESS"; then
  pass "the harness counts unique colours with identify"
else
  fail "the harness does not count unique colours with identify"
fi
if grep -Eq 'colors[^|]*-gt 100|\[\[[^]]*colors[^]]*-gt 100' "$HARNESS"; then
  pass "the paint wait requires more than 100 unique colours"
else
  fail "the paint wait does not require more than 100 unique colours"
fi

echo "== sway sockets are unset before each launch =="
if grep -Eq '^[[:space:]]*unset[[:space:]].*SWAYSOCK.*WAYLAND_DISPLAY' "$HARNESS"; then
  pass "the harness unsets SWAYSOCK and WAYLAND_DISPLAY before launching sway"
else
  fail "the harness does not unset SWAYSOCK and WAYLAND_DISPLAY before launching sway"
fi

# The greps below pin the wording; this block runs the branch for real. sway, grim and
# cargo are stubs so the test does not need them installed and so a launch, if one happened, is
# observable: refusing an unknown scene is exactly the guarantee that no build or compositor starts.
echo "== ui-review-sway refuses an unknown scene before any launch =="
STUB_BIN="$WORK/sway-stub-bin"
STUB_LOG="$WORK/sway-stub.log"
mkdir -p "$STUB_BIN"
: >"$STUB_LOG"
for cmd in sway grim cargo; do
  cat >"$STUB_BIN/$cmd" <<'STUB'
#!/usr/bin/env bash
printf '%s %s\n' "$(basename "$0")" "$*" >>"${SWAY_STUB_LOG:?}"
exit 0
STUB
  chmod +x "$STUB_BIN/$cmd"
done
sway_rc=0
( cd "$REPO_ROOT" && PATH="$STUB_BIN:$PATH" SWAY_STUB_LOG="$STUB_LOG" \
  bash "$SWAY" definitely-not-a-scene ) >"$WORK/out" 2>"$WORK/err" || sway_rc=$?
if [ "$sway_rc" -eq 2 ]; then
  pass "ui-review-sway exits 2 for an unknown scene"
else
  fail "ui-review-sway did not exit 2 for an unknown scene (got $sway_rc)"
  sed 's/^/      /' "$WORK/err" >&2
fi
if grep -Fq "escena desconocida: definitely-not-a-scene" "$WORK/err"; then
  pass "ui-review-sway names the unknown scene"
else
  fail "ui-review-sway does not name the unknown scene in its refusal"
  sed 's/^/      /' "$WORK/err" >&2
fi
egui_ids=$(jq -r '[.scenes[] | select(.renderer == "egui") | .id] | join(", ")' "$MANIFEST")
if grep -Fq "escenas egui: $egui_ids" "$WORK/err"; then
  pass "ui-review-sway lists the egui ids that do exist"
else
  fail "ui-review-sway does not list the egui ids that do exist (expected «escenas egui: $egui_ids»)"
  sed 's/^/      /' "$WORK/err" >&2
fi
if [ -s "$STUB_LOG" ]; then
  fail "an unknown scene reached a build or a compositor: $(tr '\n' ';' <"$STUB_LOG")"
else
  pass "no sway, grim or cargo runs for an unknown scene"
fi

echo "== each harness takes only its own scenes =="
if grep -Fq '.renderer == "egui"' "$SWAY"; then
  pass "ui-review-sway filters the manifest to egui scenes"
else
  fail "ui-review-sway does not filter the manifest to egui scenes"
fi
if grep -Fq "escena desconocida" "$SWAY"; then
  pass "ui-review-sway distinguishes an unknown scene from the other renderer"
else
  fail "ui-review-sway reports an unknown scene as the other renderer"
fi
if grep -Fq "escenas egui:" "$SWAY"; then
  pass "ui-review-sway lists the egui ids an unknown scene could be"
else
  fail "ui-review-sway does not list the egui ids for an unknown scene"
fi

# Under `set -u` an EXIT trap that runs before the variable is assigned replaces the real failure
# with an unbound-variable error, so every pid the trap touches has to be guarded.
if grep -Eq '\$\{sway_pid:-\}' "$HARNESS"; then
  pass "the svelte capture trap guards an unset sway_pid"
else
  fail "the svelte capture trap expands sway_pid unguarded"
fi

echo "== the comparison lives in one shared script =="
DIFF_LIB="$REPO_ROOT/scripts/lib/ui-diff.py"
if [ -f "$DIFF_LIB" ]; then
  pass "scripts/lib/ui-diff.py exists"
else
  fail "missing shared comparison script: $DIFF_LIB"
fi
if grep -Fq "MAX_PCT" "$DIFF_LIB" 2>/dev/null \
  && grep -Fq "UI_REVIEW_PIXEL_THRESHOLD" "$DIFF_LIB" 2>/dev/null; then
  pass "the shared script owns the tolerance constants"
else
  fail "the shared script does not own the tolerance constants"
fi
for harness in "$HARNESS" "$SWAY"; do
  name=$(basename "$harness")
  if grep -Fq "scripts/lib/ui-diff.py" "$harness"; then
    pass "$name calls the shared comparison"
  else
    fail "$name does not call scripts/lib/ui-diff.py"
  fi
  # Two copies of the tolerance drift silently: the constants belong to the shared script only.
  if grep -Eq 'max_pct|max_channel|UI_REVIEW_PIXEL_THRESHOLD|pix_threshold' "$harness"; then
    fail "$name still carries its own copy of the comparison"
  else
    pass "$name carries no copy of the tolerance constants"
  fi
done

# Existence and greps do not prove the comparator works: a wrong exit code, a swapped argument or a
# missing zero-diff cleanup would still pass them. These assertions pin the behaviour both gates
# rely on, over 2x2 PNGs written by the comparator's own writer (no PIL, no fixture, no display).
echo "== the shared comparator behaves as both gates rely on =="
PNG="$WORK/png"
mkdir -p "$PNG"
python3 - "$DIFF_LIB" "$PNG" <<'PY'
import importlib.util
import sys

# Do not leave a `scripts/lib/__pycache__` behind: the test only borrows the PNG writer.
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("ui_diff", sys.argv[1])
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
out = sys.argv[2]

base = bytes([10, 20, 30, 255])
near = bytes([14, 24, 34, 255])  # 12 points of channel delta: under the per-pixel floor of 16
above = bytes([40, 50, 60, 255])  # 90 points: above it on every channel

def write(name, w, h, pixels):
    mod.write_png(f"{out}/{name}", w, h, bytearray(pixels))

write("base.png", 2, 2, base * 4)
write("same-svelte.png", 2, 2, base * 4)
write("same-sway.png", 2, 2, base * 4)
write("same-exact-sway.png", 2, 2, base * 4)
write("cleanup.actual.png", 2, 2, base * 4)
write("keep.actual.png", 2, 2, base * 4)
write("near-one.png", 2, 2, near + base * 3)     # 1 px under the floor, 12 total channel delta
write("near-all.png", 2, 2, near * 4)            # 0 px above the floor, 48 total channel delta
write("near-all-sway.png", 2, 2, near * 4)       # the sway style deletes its actual on a match
write("above.png", 2, 2, above * 4)              # 4/4 px above the floor
write("wide.png", 3, 2, base * 6)                # different size, same pixels
PY

# Sets `diff_rc` and leaves stdout/stderr in $WORK/out and $WORK/err. `threshold` is the literal
# `default`, so the comparator's own default stays under test, or an exact UI_REVIEW_PIXEL_THRESHOLD.
run_diff() { # threshold style name ref actual diff
  local threshold=$1 style=$2 name=$3 ref=$4 actual=$5 diff=$6
  local args=(--style "$style") saved=${UI_REVIEW_PIXEL_THRESHOLD-__unset__}
  [ -n "$name" ] && args+=(--name "$name")
  if [ "$threshold" = default ]; then unset UI_REVIEW_PIXEL_THRESHOLD; else export UI_REVIEW_PIXEL_THRESHOLD="$threshold"; fi
  diff_rc=0
  python3 "$DIFF_LIB" "${args[@]}" "$ref" "$actual" "$diff" >"$WORK/out" 2>"$WORK/err" || diff_rc=$?
  if [ "$saved" = __unset__ ]; then unset UI_REVIEW_PIXEL_THRESHOLD; else export UI_REVIEW_PIXEL_THRESHOLD="$saved"; fi
}

expect_rc() { # label expected
  if [ "$diff_rc" -eq "$2" ]; then pass "$1"; else
    fail "$1 (expected exit $2, got $diff_rc)"
    sed 's/^/      /' "$WORK/out" >&2
    sed 's/^/      /' "$WORK/err" >&2
  fi
}

expect_stdout() { # label needle
  if grep -Fq -- "$2" "$WORK/out"; then pass "$1"; else
    fail "$1 (no «$2» in stdout)"
    sed 's/^/      /' "$WORK/out" >&2
  fi
}

expect_exists() { # label path
  if [ -e "$2" ]; then pass "$1"; else fail "$1 ($2 is missing)"; fi
}

expect_gone() { # label path
  if [ -e "$2" ]; then fail "$1 ($2 still exists)"; else pass "$1"; fi
}

# An identical pair passes both styles, and each reports it in its own words.
run_diff default svelte "" "$PNG/base.png" "$PNG/same-svelte.png" "$PNG/same-svelte.diff.png"
expect_rc "svelte: an identical pair passes" 0
expect_stdout "svelte: reports 0/4 px (0.000%)" "0/4 px (0.000%)"
run_diff default sway demo "$PNG/base.png" "$PNG/same-sway.png" "$PNG/same-sway.diff.png"
expect_rc "sway: an identical pair passes" 0
expect_stdout "sway: reports the zero-pixel match" "0/4 px por encima del umbral por pixel"

# A pair above the per-pixel floor fails both styles, at the pct the difference implies.
run_diff default svelte "" "$PNG/base.png" "$PNG/above.png" "$PNG/above-svelte.diff.png"
expect_rc "svelte: a pair above the per-pixel floor fails" 1
expect_stdout "svelte: reports 4/4 px (100.000%)" "4/4 px (100.000%)"
run_diff default sway demo "$PNG/base.png" "$PNG/above.png" "$PNG/above-sway.diff.png"
expect_rc "sway: a pair above the per-pixel floor fails" 1
expect_stdout "sway: names the scene and the same pct" "ui-review: demo  DIFF  4/4 px ("

# A pair under the floor is a pass by default and a failure with the floor removed.
run_diff default svelte "" "$PNG/base.png" "$PNG/near-one.png" "$PNG/near-one.diff.png"
expect_rc "svelte: a pair under the per-pixel floor passes" 0
expect_stdout "svelte: reports it as 0/4 px" "0/4 px (0.000%)"
run_diff 0 svelte "" "$PNG/base.png" "$PNG/near-one.png" "$PNG/near-one-exact.diff.png"
expect_rc "svelte: threshold 0 turns that pair into a failure" 1
expect_stdout "svelte: threshold 0 counts the pixel (25.000%)" "1/4 px (25.000%)"
run_diff 0 sway demo "$PNG/base.png" "$PNG/same-exact-sway.png" "$PNG/exact.diff.png"
expect_rc "sway: threshold 0 keeps an identical pair passing" 0
expect_stdout "sway: threshold 0 reports the byte-exact path" "match byte a byte"

# The two styles are not the same gate: with every pixel under the floor, sway ignores the channel
# budget and svelte enforces it (48 > 4 px * 4 channels * 2). Documented in ui-diff.py's header.
run_diff default sway demo "$PNG/base.png" "$PNG/near-all-sway.png" "$PNG/budget-sway.diff.png"
expect_rc "sway: ignores the channel budget on a zero-pixel match" 0
expect_stdout "sway: says such a match is not byte exact" "no es un match byte a byte"
run_diff default svelte "" "$PNG/base.png" "$PNG/near-all.png" "$PNG/budget-svelte.diff.png"
expect_rc "svelte: fails the same pair on the channel budget" 1
expect_stdout "svelte: reports channel_diff=48" "channel_diff=48"

# A size mismatch is its own exit code, not a difference to review.
run_diff default svelte "" "$PNG/base.png" "$PNG/wide.png" "$PNG/wide-svelte.diff.png"
expect_rc "svelte: a size mismatch exits 2" 2
expect_stdout "svelte: names both sizes" "SIZE_MISMATCH ref=2x2 actual=3x2"
run_diff default sway demo "$PNG/base.png" "$PNG/wide.png" "$PNG/wide-sway.diff.png"
expect_rc "sway: a size mismatch exits 2" 2
expect_stdout "sway: names the scene and both sizes" "ui-review: demo  SIZE_MISMATCH ref=2x2 actual=3x2"

# On a zero-pixel match sway cleans up and svelte leaves both images for inspection.
run_diff default sway demo "$PNG/base.png" "$PNG/cleanup.actual.png" "$PNG/cleanup.diff.png"
expect_rc "sway: a zero-pixel match passes" 0
expect_gone "sway: removes the actual image on a zero-pixel match" "$PNG/cleanup.actual.png"
expect_gone "sway: removes the diff image on a zero-pixel match" "$PNG/cleanup.diff.png"
run_diff default svelte "" "$PNG/base.png" "$PNG/keep.actual.png" "$PNG/keep.diff.png"
expect_rc "svelte: a zero-pixel match passes" 0
expect_exists "svelte: keeps the actual image" "$PNG/keep.actual.png"
expect_exists "svelte: always writes the diff image" "$PNG/keep.diff.png"

echo "== justfile targets =="
ui_recipe=$(recipe ui-review)
if grep -Fq "TODO" <<<"$ui_recipe"; then
  fail "just ui-review still prints the TODO stub"
else
  pass "just ui-review no longer prints a TODO"
fi
if grep -Fq "scripts/ui-review-svelte.sh" <<<"$ui_recipe"; then
  pass "just ui-review runs the Svelte harness"
else
  fail "just ui-review does not run the Svelte harness"
fi
det_recipe=$(recipe ui-review-determinism)
if grep -Fq "scripts/ui-review-svelte.sh" <<<"$det_recipe" \
  && grep -Fq "determinism" <<<"$det_recipe"; then
  pass "just ui-review-determinism runs the determinism check"
else
  fail "just ui-review-determinism does not run the determinism check"
fi
sway_recipe=$(recipe ui-review-sway)
if grep -Fq "scripts/ui-review-sway.sh" <<<"$sway_recipe"; then
  pass "just ui-review-sway still runs the egui harness"
else
  fail "just ui-review-sway no longer runs the egui harness"
fi

summary
