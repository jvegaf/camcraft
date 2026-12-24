# camcraft side of the e2e run

Captures of camcraft reproducing the FlatCAM flow material in `../goldens/`, driven by the real
Tauri window through `scripts/e2e-webdriver.sh run scripts/e2e-flows/board-flow.sh` with
`CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple` (1440x900 PNGs).

- `board-loaded.png`: `fixtures/corpus/kicad-2l-simple` loaded through the debug seed
  (`CAMCRAFT_E2E_BOARD`) on a headless sway, captured with
  `CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple ./scripts/ui-review-svelte.sh svelte-workbench`.
  The Browser lists the same eight layers with the same entity counts as FlatCAM's tree
  (top 35, bottom 64, drill 88, mask-top 126, mask-bottom 169, outline 2, silk-top 152, silk-bottom 347).
  **Superseded by `01_gerber_x11.png`**, which comes from the repeatable WebDriver flow; kept only
  as the earlier `ui-review-svelte.sh` evidence (its md5 differs slightly from `01_gerber_x11.png`
  because the perf HUD varies between runs).

## Golden → camcraft capture map

| Golden (`../goldens/`) | camcraft capture | What matches | What is missing / gap |
|---|---|---|---|
| `01_gerber_x11.png` | `01_gerber_x11.png` | Board geometry rendered in the 2D canvas; Browser with the 8 sources and entity counts; status/tool HUD. | FlatCAM's Project/Properties/TCL Shell panes and the green solder-mask look; camcraft draws the full KiCad copper/silk/mask stack on a dark canvas. |
| `step1-ncc.png` | `step1-ncc.png` | Browser `Toolpaths` tab selected and empty (`Toolpaths 0`). | No `top.gbl` / NCC geometry object exists (FlatCAM's `top_clear` with tool Ø0.135 mm, 60% overlap, standard method); camcraft has no GEOMETRY tree. |
| `03_clearing_top.png` | `03_clearing_top.png`, `03_clearing_top_reason.txt` | Browser `Sources` with `top` selected and its layer form (Role `Copper Top`, Side `Top`, Color `#c87533`, File `.../top.gbr`, Format `gerber`); Home ribbon visible with `Layers` and `Origin` enabled and `Generate plan` disabled (the seeded board has no toolpaths). | `03_clearing_top_reason.txt` records `Generate plan: — no toolpath to plan yet`, `Layers: enabled`, `Origin: enabled`: the plan overlay and the Layers/Origin dialogs are wired in the UI, but this flow creates no toolpaths, so no plan is drawn. No red isolation/clearing toolpaths over the green copper, no Tools Table / Geometry Editor / Plugins / Transformations, no TCL Shell. WebKit does not paint the native `title` tooltip into a WebDriver screenshot, so the disabled reason is captured from the DOM attribute alongside the `enabled` markers. |
| `05_cncjob_top.png` | `05_cncjob_top.png` | `View → Code editor` (ProgramWindow) opens over the workbench; the `Sources` rows and the board outline are visible behind it. | FlatCAM shows a `CNC Job Object` panel (`top_cnc`, travelled distance 3275.3765 mm, estimated time 23.0 min, CNC Tools Table, G-Code Editor) plus the red toolpaths. Camcraft's editor has no G-code and reports `no toolpaths: the document holds no toolpath, so there is no program to emit` (the earlier `tool_library_unreadable` schema v3/v4 refusal is gone). |
| `07_top_cnc_3d.png` | `07_top_cnc_3d.png` | `View → 3D Area` (SimulationWindow) opens with the projected-surface canvas. | FlatCAM's step shows the blue 3D milling path with an estimated time; camcraft shows a flat blue mesh (270 triangles) with `0 moves · 0 crashes · 0.0 s` — no simulated toolpath exists. |
| `10_bottom_clearing.png` | `10_bottom_clearing.png` | Only the bottom copper / mask / drill stack is left visible (top copper, outline and silk-top turned off with the Browser eye buttons); Home ribbon visible with `2-Sided` present. | FlatCAM shows the reflected `bottom_clear` geometry and the four-hole alignment frame with rays to `(0, 0)`; this flow does not run `2-Sided` or author any geometry/frame drilling, so no reflected toolpaths appear. |
| `11_drills.png` | `11_drills.png` | Browser `Sources` with the `drill` layer visible (eye on) and selected, showing its form (Role `Drill`, Side `Both`, Color `#808080`, Format `excellon`, 88 ent.); Inspector reads `From layer drill` with Operation and Tool selectors (`Choose...`). | FlatCAM's `drill_04` Excellon/CNC Job with tool tables (`0.3 mm`, `0.5 mm`, `0.7 mm`, `1 mm`), tool-change programs and per-diameter drilling; camcraft's flow does not author a drill toolpath (the earlier `The tool list is not available: [object Object]` error is gone). |
| `12_flow2_complete.png` | `12_flow2_complete.png` | Final state of the walk: all 8 layers restored with `Show all layers`, board fitted with `Zoom fit`, `drill` still selected, Home ribbon with `Generate plan` disabled and `Layers`/`Origin` enabled. | FlatCAM's complete flow (`bottom_crc`, `drill_04` selected, TCL Shell log of the exported G-code and saved `flatcam_flow.FlatPrj`). Camcraft has no toolpaths, no G-code export from a generated plan, no Excellon drilling and no project save flow in this path. |
| `menu-view.png` | `menu-view.png` | `View` ribbon tab open with Zoom, Jump, Measure, Edit, Layers (`Show all layers`, `Hide all layers`, `Toggle browser`, `Toggle inspector`), Panels, Code, Simulation, Display and Capture groups; bottom-copper-only layer state carried over. | FlatCAM's top menu + toolbar (`File Edit Options View Objects Plugins Help` and Gerber/Excellon/NCC/Cutout/2-Sided buttons) instead of a ribbon. |

> The three lines quoted in the `03_clearing_top.png` row above mirror
> [`03_clearing_top_reason.txt`](03_clearing_top_reason.txt), which `board-flow.sh` regenerates on
> every run by reading each button's `title` attribute (disabled reason) or marking it `enabled`
> when no `title` is present and the button is not disabled. Keep the reason file and the quoted
> copies in sync whenever those button states change.

Goldens with no equivalent capture (`02_shelltest.png`, `04_clearing_top_plotted.png`,
`06_geometry_edited_top.png`, `08_frame_excellon.png`, `09_frame_drill_cnc.png`,
`13_flow_final_state.png`, `menu-alt.png`) all depend on capabilities not exercised by this seeded
board flow: no NCC geometry / toolpaths authored, no geometry editor, no Excellon frame/drilling
and no TCL shell.
They are listed step by step in `../../odd/reports/e2e-camcraft-vs-flatcam.md`.

## Reproduce

```bash
XDG_RUNTIME_DIR=$(mktemp -d) \
  CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple \
  scripts/e2e-webdriver.sh run scripts/e2e-flows/board-flow.sh
```

Every capture is 1440x900 and each of the nine new PNGs has a distinct md5 within a run. The live
perf HUD can shift a few pixels between runs, so byte-for-byte equality across runs is not asserted.
