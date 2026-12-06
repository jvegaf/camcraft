#!/usr/bin/env bash
# Visual review of the Svelte workbench in the real Tauri window (path C1) on a headless sway
# compositor, captured with grim. The catalog is `fixtures/ui/manifest.json`: this harness owns only
# the scenes whose `renderer` is `"tauri"`, and `scripts/ui-review-sway.sh` owns the `"egui"` ones.
#
#   scripts/ui-review-svelte.sh                         # list the tauri scenes; no build, no capture
#   scripts/ui-review-svelte.sh <scene>                 # capture one scene to target/ui-review-diffs/
#   scripts/ui-review-svelte.sh determinism <scene>     # two cold captures + the delta between them
#
# References in `fixtures/ui/` are never written here: a capture lands in `target/ui-review-diffs/`
# and is compared against the reference when one exists. Replacing a reference stays a reviewed,
# manual step (the manifest's `update_policy`).
#
# Measured on this machine: frontend build ~4 s, `cargo build -p camcraft` ~3 s incremental, each
# cold capture ~3.4 s (window at 0.38 s, first real paint ~1.3 s, 2 s settle, grim). Two cold
# captures of the same state differ by 89/1296000 px (0.007 %) and 133/1296000 px (0.010 %), well
# inside the tolerance `scripts/lib/ui-diff.py` declares (shared with scripts/ui-review-sway.sh, so
# the two gates cannot drift). The only region that varies is the live perf HUD (FPS avg/min/1% low)
# in the bottom-right of the workbench; everything else is pixel-identical. No scene freezes the HUD:
# it is not needed for a stable capture, and saying so here keeps a frozen-HUD workaround from
# entering the harness as folklore.
#
# Why the env vars that are here ARE here, and the ones that are missing:
#   - WLR_BACKENDS=headless + WLR_RENDERER=pixman: no GPU, no seat.
#   - GDK_BACKEND=wayland: without it GTK tries $DISPLAY.
#   - WEBKIT_DISABLE_COMPOSITING_MODE=1 and LIBGL_ALWAYS_SOFTWARE=1 are NOT set: with either one
#     the window alternated between a blank 2-colour surface (5958 B) and the real UI every ~1 s
#     (measured over a 20 s grim poll), so a fixed-sleep capture landed on grey about 4 times out of
#     5. Without them the first real paint happens at ~1.3 s and stays on screen.
#
# Why the window config lives in an overlay instead of src-tauri/:
#   `build.devUrl: null` forces the debug binary to serve the *embedded* asset bundle (../build)
#   instead of http://localhost:1420; a plain `cargo build` in debug mode otherwise loads devUrl and
#   shows "Could not connect to localhost". `app.windows[0].url` comes from the scene's `route`,
#   which is the deterministic route knob: tauri's asset resolver falls back to index.html for
#   unknown paths (tauri-2.12.7/src/manager/mod.rs:410-411) and the SvelteKit SPA router renders it.
#   tauri-build merges TAURI_CONFIG over tauri.conf.json (tauri-build-2.7.6/src/lib.rs:668,694), so
#   nothing under src-tauri/ changes.
#
# Why the window is 1440x900: the headless output is created at 1440x900 and sway tiles the single
# window to the full output, so the webview is 1440x900 (verified from `swaymsg -t get_tree` ->
# rect). The overlay also declares width/height 1440x900, but in tiling mode sway ignores it -- with
# a 1920x1200 output the window came up 1920x1200 while the config still said 1440x900. The output
# resolution is the real lever.
#
# Why XDG_DATA_HOME: cam-app data lives in app_data_dir()/camcraft (src-tauri/src/lib.rs:1236) =
# $XDG_DATA_HOME/<identifier>/camcraft on Linux, and recents come from recents.json there
# (src-tauri/src/lib.rs:45,49). Every capture below gets a fresh mktemp -d, so the recent-projects
# list is the scene's declared `seed.recents` (empty or a fixed list), never whatever the machine
# has. $HOME is irrelevant: a run with the real $HOME and a seeded XDG_DATA_HOME was byte-identical
# (0/1296000 px) to the same seed under a fake $HOME.
#
# Risk: item 5 -- this recipe is what CI would later depend on. A runner would additionally need:
#   webkit2gtk-4.1 + gtk3 + libsoup3 dev/runtime, sway, grim, imagemagick (`identify`), jq, python3,
#   pnpm + node, and a writable $XDG_RUNTIME_DIR (the harness refuses to run without one). It also
#   needs `pnpm build` to have a working panda codegen and a ~275 MB `target/debug/camcraft`; a cold
#   Rust build is minutes, not the 3 s measured here on a warm target/. Freshness is decided by
#   mtimes, so a checkout that restores sources without updating build/ gets a rebuild; and the
#   re-embed touches src-tauri/build.rs, so the tree has to be writable and every run pays the
#   ~3-4 s camcraft recompile instead of a 0.2 s no-op.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="$ROOT/fixtures/ui/manifest.json"
DIFF_DIR="$ROOT/target/ui-review-diffs"
W=${W:-1440}
H=${H:-900}
SETTLE=${SETTLE:-2}

usage() {
  cat <<'TXT'
uso:
  scripts/ui-review-svelte.sh                      lista las escenas tauri (no construye ni captura)
  scripts/ui-review-svelte.sh <escena>             captura una escena a target/ui-review-diffs/
  scripts/ui-review-svelte.sh determinism <escena> dos capturas frías y el delta entre ellas
TXT
}

list_scenes() {
  jq -r '.scenes[] | select(.renderer == "tauri") | "  \(.id)\t\(.route)\t\(.reference)"' "$MANIFEST"
}

trap 'rm -rf "${TMP_ROOT:-}"' EXIT

command -v jq >/dev/null || { echo "falta comando: jq" >&2; exit 1; }
[[ -f "$MANIFEST" ]] || { echo "falta manifest: $MANIFEST" >&2; exit 1; }

mode=""
scene=""
case "${1:-}" in
  ""|-h|--help)
    usage
    echo "escenas tauri:"
    list_scenes
    exit 0
    ;;
  determinism)
    mode=determinism
    scene="${2:-}"
    if [[ -z "$scene" ]]; then
      usage >&2
      echo "determinism necesita una escena" >&2
      exit 2
    fi
    ;;
  *)
    mode=capture
    scene="$1"
    ;;
esac

# Validate the scene against the catalog before requiring a compositor, a display or a build. An
# unknown id must fail here, not after a `pnpm build` and a `cargo build` that nobody asked for.
require_tauri_scene() {
  local id=$1 renderer
  renderer=$(jq -r --arg id "$id" '.scenes[] | select(.id == $id) | .renderer // empty' "$MANIFEST")
  if [[ -z "$renderer" ]]; then
    # A typo is not a scene of the other renderer: sending the operator to the egui harness would
    # only get the same id rejected there. Name the ids that do exist instead.
    echo "escena desconocida: $id (escenas tauri: $(jq -r '[.scenes[] | select(.renderer == "tauri") | .id] | join(", ")' "$MANIFEST"))" >&2
    exit 2
  fi
  if [[ "$renderer" != "tauri" ]]; then
    echo "escena $id tiene renderer=$renderer; usá scripts/ui-review-sway.sh" >&2
    exit 2
  fi
}

scene_value() { # id key
  jq -r --arg id "$1" --arg key "$2" '.scenes[] | select(.id == $id) | .[$key] // empty' "$MANIFEST"
}

scene_recents() { # id
  jq -c --arg id "$1" '.scenes[] | select(.id == $id) | .seed.recents // []' "$MANIFEST"
}

require_tauri_scene "$scene"

for cmd in sway swaymsg grim identify python3 pnpm cargo; do
  command -v "$cmd" >/dev/null || { echo "falta comando: $cmd" >&2; exit 1; }
done
[[ -n "${XDG_RUNTIME_DIR:-}" ]] || { echo "falta XDG_RUNTIME_DIR" >&2; exit 1; }

TMP_ROOT=$(mktemp -d)

# --- static frontend (adapter-static -> build/) ---------------------------
# A `build/` that exists is not a `build/` that matches the checkout. This used to rebuild only when
# index.html was missing, so a bundle left over from an earlier state was embedded and the capture
# showed UI the sources had already removed (task 125, S6). Freshness is an mtime question: if any
# source or build config is newer than the bundle, the bundle is stale and `pnpm build` runs (~4 s).
FRONTEND_CONFIGS=(svelte.config.js panda.config.ts package.json pnpm-lock.yaml)

frontend_newer_than_bundle() { # prints every source/config newer than build/index.html
  local bundle="$ROOT/build/index.html" config
  {
    find "$ROOT/src" -type f -newer "$bundle" -print || true
    for config in "${FRONTEND_CONFIGS[@]}"; do
      [[ -f "$ROOT/$config" && "$ROOT/$config" -nt "$bundle" ]] && printf '%s\n' "$ROOT/$config"
    done
  } 2>/dev/null
  return 0
}

frontend_step="no se reconstruyó: build/index.html ya era más nuevo que src/ y los configs"
if [[ ! -f "$ROOT/build/index.html" || ${REBUILD_FRONTEND:-0} == 1 ]] \
  || [[ -n "$(frontend_newer_than_bundle)" ]]; then
  ( cd "$ROOT" && pnpm build )
  frontend_step="pnpm build"
fi

# If the bundle is *still* older than its sources after the build attempt, refuse to capture. A gate
# that photographs old pixels and says OK is worse than no gate: name the culprit and what ran.
stale="$(frontend_newer_than_bundle)"
if [[ -n "$stale" ]]; then
  printf 'ui-review-svelte: bundle viejo, no se captura: %s es más nuevo que build/index.html (corrió: %s)\n' \
    "${stale%%$'\n'*}" "$frontend_step" >&2
  exit 1
fi

# --- Tauri debug binary serving the embedded build at the scene's route ---
BIN=""
build_binary() { # route
  local route=$1 scratch overlay
  scratch=$(mktemp -d "$TMP_ROOT/build.XXXXXX")
  overlay="$scratch/tauri-overlay.json"
  jq -n --arg route "$route" --argjson w "$W" --argjson h "$H" \
    '{build: {devUrl: null}, app: {windows: [{title: "camcraft", width: $w, height: $h, url: $route}]}}' \
    >"$overlay"
  # The bundle is embedded when `tauri::generate_context!` expands while `camcraft_lib` compiles,
  # not by `tauri_build::build()`: tauri-build 2.7.6's own docs say that with `generate_context!` the
  # code is only regenerated when the crate itself is recompiled. A `cargo build` right after
  # `pnpm build` is therefore a 0.2 s no-op that keeps the old bundle inside the binary. Touching
  # build.rs makes cargo re-run the build script, which makes it recompile `camcraft_lib` and
  # re-expand the macro over `../build`. Deleting the build-script artifact or `cargo clean -p`
  # would also force it, but the touch is cheaper and changes no source content; doing it here, right
  # before every build, is what guarantees the binary always embeds the bundle verified above.
  touch "$ROOT/src-tauri/build.rs"
  ( cd "$ROOT" && TAURI_CONFIG="$(cat "$overlay")" \
      cargo build -p camcraft --manifest-path src-tauri/Cargo.toml )
  BIN="$ROOT/target/debug/camcraft"
  [[ -x "$BIN" ]] || { echo "falta el binario $BIN" >&2; exit 1; }
}

# --- one cold capture ----------------------------------------------------
capture_scene() { # id output
  local id=$1 cap=$2
  (
    set -euo pipefail
    local run_dir data_home xdg_config sway_pid app_pid before_wl sock
    local colors t0 t_win t_paint t_cap recents

    run_dir=$(mktemp -d "$TMP_ROOT/capture.XXXXXX")
    data_home=$(mktemp -d "$TMP_ROOT/data.XXXXXX")
    xdg_config=$(mktemp -d "$TMP_ROOT/config.XXXXXX")
    mkdir -p "$(dirname "$cap")"

    # Declared state, not inherited: the scene's recents list is written before the app reads it.
    recents=$(scene_recents "$id")
    if [[ "$recents" != "[]" ]]; then
      mkdir -p "$data_home/me.jvegaf.camcraft/camcraft"
      printf '%s\n' "$recents" >"$data_home/me.jvegaf.camcraft/camcraft/recents.json"
    fi

    # Both pids are guarded: under `set -u` an unguarded expansion in the EXIT trap runs before the
    # variable is assigned and the unbound-variable error buries the failure that triggered the trap.
    # The explicit 0 keeps a false guard from turning into a nonzero exit status of its own.
    cleanup() {
      [[ -n "${app_pid:-}" ]] && { kill "$app_pid" 2>/dev/null || true; wait "$app_pid" 2>/dev/null || true; }
      [[ -n "${sway_pid:-}" ]] && { kill "$sway_pid" 2>/dev/null || true; wait "$sway_pid" 2>/dev/null || true; }
      return 0
    }
    trap cleanup EXIT

    export WLR_BACKENDS=headless WLR_RENDERER=pixman
    # sway binds its IPC socket from $SWAYSOCK when it is set: a second cold capture would inherit
    # the first one's (now dead) path and exit on bind. Each launch gets its own sockets.
    unset SWAYSOCK WAYLAND_DISPLAY
    before_wl="$(ls "$XDG_RUNTIME_DIR"/wayland-* 2>/dev/null | sort || true)"
    cat >"$run_dir/sway.conf" <<CONF
output HEADLESS-1 resolution ${W}x${H}
output HEADLESS-1 scale 1
xwayland disable
for_window [title="camcraft"] border none
CONF
    sway -c "$run_dir/sway.conf" >"$run_dir/sway.log" 2>&1 &
    sway_pid=$!

    local sway_sock="" wl_display=""
    for _ in $(seq 1 100); do
      sway_sock="$(ls "$XDG_RUNTIME_DIR"/sway-ipc.*."$sway_pid".sock 2>/dev/null | head -1 || true)"
      wl_display=""
      while IFS= read -r sock; do
        [[ -z "$sock" ]] && continue
        if ! grep -qx "$sock" <<<"$before_wl"; then wl_display="$(basename "$sock")"; break; fi
      done < <(ls "$XDG_RUNTIME_DIR"/wayland-* 2>/dev/null | grep -v '\.lock$' | sort || true)
      [[ -n "$sway_sock" && -n "$wl_display" ]] && break
      sleep 0.1
    done
    [[ -n "$sway_sock" && -n "$wl_display" ]] || { echo "sway no arrancó; ver $run_dir/sway.log" >&2; return 1; }
    export SWAYSOCK="$sway_sock" WAYLAND_DISPLAY="$wl_display"

    export XDG_DATA_HOME="$data_home" XDG_CONFIG_HOME="$xdg_config" GDK_BACKEND=wayland

    t0=$(python3 -c 'import time;print(f"{time.time():.3f}")')
    "$BIN" >"$run_dir/app.log" 2>&1 &
    app_pid=$!
    local launched=false
    for _ in $(seq 1 240); do
      if swaymsg -t get_tree 2>/dev/null | jq -e '.. | .name? // empty | select(.=="camcraft")' >/dev/null 2>&1; then
        launched=true; break
      fi
      sleep 0.25
    done
    [[ $launched == true ]] || { echo "la ventana no apareció; ver $run_dir/app.log" >&2; return 1; }
    t_win=$(python3 -c 'import time;print(f"{time.time():.3f}")')
    swaymsg -t get_tree | jq -c '.. | objects | select(.name?=="camcraft") | .rect' >"$run_dir/window.rect"

    # A window that exists is not a painted window: with the wrong env vars it stays a 2-colour grey
    # surface. Poll until unique colours say "real UI"; never replace this with a fixed sleep.
    t_paint=""
    colors=0
    for _ in $(seq 1 120); do
      grim "$run_dir/probe.png" 2>/dev/null || true
      colors=$(identify -format '%k' "$run_dir/probe.png" 2>/dev/null || echo 0)
      if [[ ${colors:-0} -gt 100 ]]; then
        t_paint=$(python3 -c 'import time;print(f"{time.time():.3f}")'); break
      fi
      sleep 0.25
    done
    [[ -n "$t_paint" ]] || { echo "la webview nunca pintó contenido (colores=$colors); ver $run_dir/app.log" >&2; return 1; }

    sleep "$SETTLE"
    grim "$cap"
    t_cap=$(python3 -c 'import time;print(f"{time.time():.3f}")')
    python3 - "$t0" "$t_win" "$t_paint" "$t_cap" "$(cat "$run_dir/window.rect")" \
      "$(identify -format '%wx%h' "$cap")" "$(identify -format '%k' "$cap")" "$cap" <<'PY'
import sys
t0, tw, tp, tc = map(float, sys.argv[1:5])
print(f"capture {sys.argv[8]}: window_wall={tw-t0:.2f}s paint_wall={tp-t0:.2f}s "
      f"settle={tc-tp:.2f}s total_wall={tc-t0:.2f}s rect={sys.argv[5]} "
      f"size={sys.argv[6]} colors={sys.argv[7]}")
PY
  )
}

# --- comparison against the reference (scripts/lib/ui-diff.py owns the tolerance) ---
compare() { # reference actual diff
  python3 "$ROOT/scripts/lib/ui-diff.py" --style svelte "$1" "$2" "$3"
}

run_capture() { # id
  local id=$1 route reference actual diff rc
  route=$(scene_value "$id" route)
  reference=$(scene_value "$id" reference)
  build_binary "$route"
  mkdir -p "$DIFF_DIR"
  actual="$DIFF_DIR/$id.actual.png"
  capture_scene "$id" "$actual"
  if [[ ! -f "$ROOT/fixtures/ui/$reference" ]]; then
    echo "ui-review-svelte: $id  CAPTURED  $actual (sin referencia fixtures/ui/$reference; no se compara)"
    return 0
  fi
  diff="$DIFF_DIR/$id.diff.png"
  rc=0
  compare "$ROOT/fixtures/ui/$reference" "$actual" "$diff" || rc=$?
  return "$rc"
}

run_determinism() { # id
  local id=$1 route a b
  route=$(scene_value "$id" route)
  build_binary "$route"
  mkdir -p "$DIFF_DIR"
  a="$DIFF_DIR/$id.cold-a.png"
  b="$DIFF_DIR/$id.cold-b.png"
  capture_scene "$id" "$a"
  capture_scene "$id" "$b"
  compare "$a" "$b" "$DIFF_DIR/$id.cold-ab.diff.png"
}

case "$mode" in
  capture)
    run_capture "$scene"
    ;;
  determinism)
    run_determinism "$scene"
    ;;
esac
