#!/usr/bin/env bash
# Structural tests for the Svelte/Tauri visual-review harness (task 125 T3+T4, S4+S6).
#
# This test must run without a display and without building anything: it reads the harness, the
# manifest and the justfile, and it runs the harness only far enough to prove that an unknown scene
# is refused before a compositor, a frontend build or a Rust build is touched. The integration path
# (an actual capture) is opt-in through `just ui-review <scene>` / `just ui-review-determinism` and
# is not run here.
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
