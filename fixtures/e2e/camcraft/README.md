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

The current WebDriver run regenerates 13 PNGs (all 1440x900, distinct md5 within the run) plus
`03_clearing_top_reason.txt`. `board-loaded.png` stays as the earlier `ui-review-svelte.sh`
evidence, so the directory holds 14 PNGs in total. Four additional captures (`14_`–`17_`) document
the dialogs and console added after the previous capture run; they have no 1:1 golden and are
described under **Extra captures** below.

| Golden (`../goldens/`) | camcraft capture | What matches | What is missing / gap |
|---|---|---|---|
| `01_gerber_x11.png` | `01_gerber_x11.png` | Board geometry rendered in the 2D canvas; Browser with the 8 sources and entity counts; status/tool HUD. | FlatCAM's Project/Properties/TCL Shell panes and the green solder-mask look; camcraft draws the full KiCad copper/silk/mask stack on a dark canvas. |
| `step1-ncc.png` | `step1-ncc.png` | Browser `Toolpaths` tab selected and empty (`Toolpaths 0`). | No `top.gbl` / NCC geometry object exists (FlatCAM's `top_clear` with tool Ø0.135 mm, 60% overlap, standard method); camcraft has no GEOMETRY tree. The seeded board has no toolpaths, so `Generate plan` stays disabled (`— no toolpath to plan yet`) and no plan overlay is drawn. |
| `03_clearing_top.png` | `03_clearing_top.png`, `03_clearing_top_reason.txt` | Browser `Sources` with `top` selected and its layer form (Role `Copper Top`, Side `Top`, Color `#c87533`, File `.../top.gbr`, Format `gerber`); Home ribbon visible with `Layers` and `Origin` enabled and `Generate plan` disabled (the seeded board has no toolpaths). | `03_clearing_top_reason.txt` records `Generate plan: — no toolpath to plan yet`, `Layers: enabled`, `Origin: enabled`: the plan overlay and the Layers/Origin dialogs are wired in the UI, but this flow creates no toolpaths, so no plan is drawn. No red isolation/clearing toolpaths over the green copper, no Tools Table / Geometry Editor / Plugins / Transformations, no TCL Shell. WebKit does not paint the native `title` tooltip into a WebDriver screenshot, so the disabled reason is captured from the DOM attribute alongside the `enabled` markers. |
| `05_cncjob_top.png` | `05_cncjob_top.png` | `View → Code editor` (ProgramWindow) opens over the workbench; the `Sources` rows and the board outline are visible behind it. | FlatCAM shows a `CNC Job Object` panel (`top_cnc`, travelled distance 3275.3765 mm, estimated time 23.0 min, CNC Tools Table, G-Code Editor) plus the red toolpaths. Camcraft's editor has no G-code and reports `no toolpaths: the document holds no toolpath, so there is no program to emit` (the earlier `tool_library_unreadable` schema v3/v4 refusal is gone); feeding it G-code needs a document with a toolpath. |
| `07_top_cnc_3d.png` | `07_top_cnc_3d.png` | `View → 3D Area` (SimulationWindow) opens with the projected-surface canvas. | FlatCAM's step shows the blue 3D milling path with an estimated time; camcraft shows a flat blue mesh (270 triangles) with `0 moves · 0 crashes · 0.0 s` — no simulated toolpath exists. |
| `10_bottom_clearing.png` | `10_bottom_clearing.png` | Only the bottom copper / mask / drill stack is left visible (top copper, outline and silk-top turned off with the Browser eye buttons); Home ribbon visible with `2-Sided` present. | FlatCAM shows the reflected `bottom_clear` geometry and the four-hole alignment frame with rays to `(0, 0)`; this flow does not run `2-Sided` or author any geometry/frame drilling, so no reflected toolpaths appear. |
| `11_drills.png` | `11_drills.png` | Browser `Sources` with the `drill` layer visible (eye on) and selected, showing its form (Role `Drill`, Side `Both`, Color `#808080`, Format `excellon`, 88 ent.); Inspector reads `From layer drill` with Operation and Tool selectors (`Choose...`). | FlatCAM's `drill_04` Excellon/CNC Job with tool tables (`0.3 mm`, `0.5 mm`, `0.7 mm`, `1 mm`), tool-change programs and per-diameter drilling; camcraft's flow does not author a drill toolpath (the earlier `The tool list is not available: [object Object]` error is gone). |
| `12_flow2_complete.png` | `12_flow2_complete.png` | Final state of the walk: all 8 layers restored with `Show all layers`, board fitted with `Zoom fit`, `drill` still selected, Home ribbon with `Generate plan` disabled and `Layers`/`Origin`/`2-Sided` enabled. | FlatCAM's complete flow (`bottom_crc`, `drill_04` selected, TCL Shell log of the exported G-code and saved `flatcam_flow.FlatPrj`). Camcraft has no toolpaths, no G-code export from a generated plan and no Excellon drilling in this path; the native file dialogs (Save, Open) are outside WebDriver, so the status bar stays on `Unsaved changes`. |
| `menu-view.png` | `menu-view.png` | `View` ribbon tab open with Zoom, Jump, Measure, Edit, Layers (`Show all layers`, `Hide all layers`, `Toggle browser`, `Toggle inspector`), Panels, Code, Simulation, Display and Capture groups; bottom-copper-only layer state carried over. | FlatCAM's top menu + toolbar (`File Edit Options View Objects Plugins Help` and Gerber/Excellon/NCC/Cutout/2-Sided buttons) instead of a ribbon. |

> The three lines quoted in the `03_clearing_top.png` row above mirror
> [`03_clearing_top_reason.txt`](03_clearing_top_reason.txt), which `board-flow.sh` regenerates on
> every run by reading each button's `title` attribute (disabled reason) or marking it `enabled`
> when no `title` is present and the button is not disabled. Keep the reason file and the quoted
> copies in sync whenever those button states change.

## Extra captures (no 1:1 golden)

| Capture | md5 | What it shows |
|---|---|---|
| `14_layers_dialog.png` | `e0eac4d9c382dacd6c048ed5c278bb9d` | `Home → Layers` (`LayersDialog`) open over the board with the document layer list from `cam_context`: rows for `bottom` (64 ent.), `drill` (88 ent.), `mask-bottom` (169 ent.), `mask-top` (126 ent.), `outline` (2 ent.) and `silk-bottom` (347 ent.) visible, with Name, Role, Side, Visible, Color and Entities columns (scrollable to the remaining two). Nothing was edited; the dialog was closed with its Close button. |
| `15_origin_dialog.png` | `d909c734d0282b6f70adf1b20b6d3991` | `Home → Origin` (`OriginDialog`) showing `Current origin: Bottom left bottom_left` and the three machine XY origin corner buttons (`Bottom left` selected, `Top left`, `Center`). No corner was pressed; the dialog was closed with Close. |
| `16_two_sided_dialog.png` | `4cee55590a1f2e7dfa12ca73bfbf02d5` | `Home → 2-Sided` (`TwoSidedDialog`) showing the Alignment frame defaults `Frame X 25`, `Frame Y 20`, `Drill diameter 0.3` mm, the corner hint `(-25, 20), (25, 20), (-25, -20), (25, -20)`, `Create alignment frame`, and the `Reflect in X` section with its selector and button. Neither action was executed (both change the document); the dialog was closed with Close. |
| `17_console.png` | `d50c84433fbb51511a79569f59c929c6` | `View → Console` (`ConsoleDialog`) after confirming the empty help state (`cam-cli script commands`), typing `validate`, clicking Run and waiting for the report entry: `valid: 8 layer(s), 983 entity(ies), 0 toolpath(s)`. The same report appears in the Inspector status and status bar; the document was not changed. The dialog was closed with Close and the ribbon returned to `Home`. |

The md5 values above are from the run recorded on 2026-12-24; the live perf HUD can shift a few
pixels between runs, so byte-for-byte equality across runs is not asserted.

Goldens with no equivalent capture (`04_clearing_top_plotted.png`, `06_geometry_edited_top.png`,
`08_frame_excellon.png`, `09_frame_drill_cnc.png`, `13_flow_final_state.png`, `menu-alt.png`) all
depend on capabilities not exercised by this seeded board flow: no NCC geometry / toolpaths
authored, no geometry editor, no Excellon frame/drilling and no G-code export. `02_shelltest.png`
has only a partial counterpart in `17_console.png`: the console runs cam-cli script lines (`validate`
was used here, not FlatCAM's TCL `version`), and native file dialogs (Save, Open) stay outside
WebDriver. They are listed step by step in `../../odd/reports/e2e-camcraft-vs-flatcam.md`.

## Reproduce

```bash
XDG_RUNTIME_DIR=$(mktemp -d) \
  CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple \
  scripts/e2e-webdriver.sh run scripts/e2e-flows/board-flow.sh
```

Every capture is 1440x900 and each of the 13 new PNGs (14 PNGs including `board-loaded.png`) has a
distinct md5 within a run. The live perf HUD can shift a few pixels between runs, so byte-for-byte
equality across runs is not asserted.
