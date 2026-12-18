---
name: e2e-review
description: Trigger: e2e tests, end-to-end verification, drive the real app, compare against FlatCAM, sway headless captures, corroborar especificaciones. Run real use-case flows in camcraft and in FlatCAM side by side, capture each step and fix the discrepancies.
---

# e2e-review

## Activation contract

Load this when the question is "¿estamos cumpliendo la especificación?" and the answer needs the
**real product driven like a user** (window, clicks, folder dialogs, FlatCAM beside it), not a unit or
component test. Unit tests (`cargo test`, `pnpm vitest`) stay the first line; this is the second.

## What e2e means here

Drive a **use case end to end** and compare against the reference:

1. Pick one flow from the ficha's `S#` (e.g. «abrir sources con los Gerber de `fixtures/corpus/<board>`»).
2. Run it in **camcraft** (the Tauri window) and in **FlatCAM** with the same input.
3. **Capture every step** in both (grim under sway) and record the numbers the app reports.
4. Compare: first the **numbers** (layer count, contours, area, moves, time), then the pixels.
5. Fix what disagrees (a writer unit per fix), re-run the flow.

## The working harness (verified)

`scripts/ui-review-svelte.sh <scene>` already launches the real Tauri window on a headless sway and
captures it with grim (`just ui-review` lists the scenes). Its environment recipe is the one that works:

```bash
export XDG_RUNTIME_DIR=$(mktemp -d)
unset SWAYSOCK WAYLAND_DISPLAY                 # a stale socket from a previous run breaks sway
export WLR_BACKENDS=headless WLR_RENDERER=pixman
# sway.conf: output HEADLESS-1 resolution 1440x900 / scale 1 / xwayland disable
# wait for  $XDG_RUNTIME_DIR/sway-ipc.*.<pid>.sock  and  $XDG_RUNTIME_DIR/wayland-*
export SWAYSOCK=... WAYLAND_DISPLAY=wayland-N
```

Captures land in `target/ui-review-diffs/`; references in `fixtures/ui/` are **never written** by the
tooling.

## Input automation (what exists today)

- **Pointer: commands accepted, events NOT delivered.** With `SWAYSOCK` set, `swaymsg seat - cursor
  set X Y`, `... cursor press button1` and `... cursor release button1` answer `{"success": true}`,
  but `swaymsg -t get_seats` shows `seat0` with `capabilities: 0` and no devices on the headless
  backend, so the webview never receives hover or click: a click on a ribbon button changes nothing
  and no dialog opens (verified by clicking `Open board sources` and `Open board folder` and
  diffing the captures). A seat needs a real or virtual pointer device for events to flow.
- **Keyboard: no.** `wtype`/`ydotool`/`wlrctl` are not installed, and installing them needs the
  human's sudo password. Ask the human to install `wtype` when a flow needs typing; drive dialogs
  with pointer clicks meanwhile (the GTK folder chooser can be navigated by clicking folders).
- **WebDriver: not installed** (`tauri-driver`, `WebKitWebDriver`). Do not assume it.

## FlatCAM beside it

- Exact golden environment (matches `fixtures/baseline`): `/tmp/flatcam-3144/bin/python` —
  FlatCAM-Plus 1.3.6, Python 3.14.4, shapely 2.2.0, PyQt6 6.11.0, built with
  `uv python install 3.14.4` + `UV_PROJECT_ENVIRONMENT=/tmp/flatcam-3144 uv sync --python 3.14.4` in
  `~/Code/FlatCAM-Plus`.
- `~/Code/FlatCAM-Plus/.venv` is the human's own sync (Python 3.14.10) — fine for exploring, **not**
  for pinning baselines.
- `~/Code/flatcam` is classic FlatCAM (`dwrobel/flatcam`, module `flatcam`), **not** Plus
  (`flatcam_plus`). The baseline scripts refuse it.
- Headless measurement: `scripts/baseline/flatcam_measure.py <artifact>` with `QT_QPA_PLATFORM=offscreen`
  and `HOME`/`XDG_*` pointed at a scratch dir. For a GUI capture, launch FlatCAM under the same sway
  session (Qt on Wayland) and grim the window.

## Hard rules

- `fixtures/` is the oracle: read, measure, **never** rewrite a reference or a baseline to make a
  comparison pass. A stale reference is re-pinned only by the human (`fixtures/ui/manifest.json` says
  the same for the visual ones).
- A capture that differs is **evidence**, not a failure to silence: look at both images before
  touching code.
- Record every step's numbers with the command that produced them.
- One writer unit per fix; the orchestrator captures, compares and commits.

## Known traps

- `fixtures/ui/svelte-workbench.png` predates the egui retirement: it shows a 3D viewport and a
  seven-command ribbon that no longer exist, so the scene fails by ~75% of pixels for reasons older
  than any current change. Read the image before blaming a diff.
- The capture's live perf HUD varies between runs (~0.01% of pixels); everything else is stable.
- `WEBKIT_DISABLE_COMPOSITING_MODE=1` and `LIBGL_ALWAYS_SOFTWARE=1` make the window alternate between
  blank and real UI; the harness documents why they are deliberately absent.
- Do not run the full `scripts/check.sh` on a dirty primary tree; and inside the gate the FlatCAM
  baseline only runs when `FLATCAM_PYTHON` is an executable interpreter.
