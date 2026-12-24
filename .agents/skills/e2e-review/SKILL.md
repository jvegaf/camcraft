---
name: e2e-review
description: "Trigger: e2e tests, end-to-end verification, drive the real app, compare against FlatCAM, sway headless captures, corroborar especificaciones. Run real use-case flows in camcraft and in FlatCAM side by side, capture each step and fix the discrepancies."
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

## Input automation (WebDriver, verified)

WebDriver is the input path. `WebKitWebDriver` (package webkitgtk-6.0, binary
`/bin/WebKitWebDriver`) works against the webkit2gtk-4.1 Tauri runtime, and `tauri-driver` bridges
it to the app:

```bash
tauri-driver --port 4444 --native-driver /usr/bin/WebKitWebDriver
# then POST /session
# {"capabilities":{"alwaysMatch":{"tauri:options":{"application":"<abs binary>"}}}}
```

Verified in this session: element lookup by CSS **and** XPath, a click with a visible effect (the
Browser switched to the Toolpaths tab), `POST /actions` accepted, and `GET /screenshot` returning
a base64 PNG. Session capabilities include `"browserName":"wry"`, and `GET /url` returns
`tauri://localhost/workbench`. Element endpoints need `Content-Type: application/json` even for an
empty body (`-d '{}'` alone fails with «Content-Type header not allowed»).

The reusable driver is `scripts/e2e-webdriver.sh`:

```bash
scripts/e2e-webdriver.sh run <flow.sh> [args...]
```

It starts headless sway and `tauri-driver`, creates one session for the app binary, sources the
flow with `wd_url`, `wd_find`, `wd_click`, `wd_type`, `wd_actions_tab`, `wd_source`,
`wd_screenshot` and `wd_delete` available, and always cleans up (session, driver, sway) in a
guarded EXIT trap. The app binary is `CAMCRAFT_E2E_APP` (default `target/debug/camcraft`) and is
not built by the driver: it must come from `just ui-review svelte-workbench`, which embeds the
`/workbench` route (a plain `cargo build` would load devUrl).

- `wtype` on sway's headless seat produced no observable effect, and the seat delivers no pointer
events either (`seat0` has `capabilities: 0`). Do not spend a flow on them; use WebDriver.
- The native GTK file dialog remains out of reach of WebDriver, so the debug-only seeds
  `CAMCRAFT_E2E_BOARD` / `CAMCRAFT_E2E_SCRIPT` stay the way to open files. Without them the window
  starts empty.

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

- The `svelte-workbench` scene has no reference PNG any more: a capture reports `CAPTURED` without
  comparing, and the visual comparison is done by hand against the FlatCAM goldens in
  `fixtures/e2e/goldens/`. Read the image before blaming a diff.
- The capture's live perf HUD varies between runs (~0.01% of pixels); everything else is stable.
- `WEBKIT_DISABLE_COMPOSITING_MODE=1` and `LIBGL_ALWAYS_SOFTWARE=1` make the window alternate between
  blank and real UI; the harness documents why they are deliberately absent.
- Do not run the full `scripts/check.sh` on a dirty primary tree; and inside the gate the FlatCAM
  baseline only runs when `FLATCAM_PYTHON` is an executable interpreter.
