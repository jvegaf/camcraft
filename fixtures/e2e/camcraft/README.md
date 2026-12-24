# camcraft side of the e2e run

Captures of camcraft reproducing the FlatCAM flow material in `../goldens/`, driven by the real
Tauri window through `scripts/e2e-webdriver.sh run scripts/e2e-flows/board-flow.sh` with
`CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple` (1440x900 PNGs). The harness runs the app
with `CAMCRAFT_DATA_DIR` pointed at `$TMP_ROOT/data` (isolated from the user's real
`~/.local/share/me.jvegaf.camcraft/camcraft/tools.sqlite`), exported to the flow as
`CAMCRAFT_E2E_DATA_DIR`; `board-flow.sh` seeds that library with `cam-cli tools add` before creating
a toolpath, only when `e2e-cutout-135` is absent from `tools.sqlite` (so a second run against the same
`CAMCRAFT_DATA_DIR`, or one with caller tools already present, skips seeding and leaves caller tools
untouched while still adding the required id if it is missing).

- `board-loaded.png`: `fixtures/corpus/kicad-2l-simple` loaded through the debug seed
  (`CAMCRAFT_E2E_BOARD`) on a headless sway, captured with
  `CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple ./scripts/ui-review-svelte.sh svelte-workbench`.
  The Browser lists the same eight layers with the same entity counts as FlatCAM's tree
  (top 35, bottom 64, drill 88, mask-top 126, mask-bottom 169, outline 2, silk-top 152, silk-bottom 347).
  **Superseded by `01_gerber_x11.png`**, which comes from the repeatable WebDriver flow; kept only
  as the earlier `ui-review-svelte.sh` evidence (its md5 differs slightly from `01_gerber_x11.png`
  because the perf HUD varies between runs).

## Golden → camcraft capture map

The current WebDriver run regenerates 16 PNGs (all 1440x900, distinct md5 within the run) plus
`03_clearing_top_reason.txt` and `18_plan_overlay_reason.txt`. `board-loaded.png` stays as the earlier
`ui-review-svelte.sh` evidence, so the directory holds 17 PNGs in total (all 17 md5 distinct). Four
captures (`14_`–`17_`) document the dialogs and console added after the earlier capture run, and three
(`18_`–`20_`) document B4: a real generated plan overlay, a real GRBL program and a real 3D simulation
with non-zero moves; all seven have no 1:1 golden and are described under **Extra captures** below.

| Golden (`../goldens/`) | camcraft capture | What matches | What is missing / gap |
|---|---|---|---|
| `01_gerber_x11.png` | `01_gerber_x11.png` | Board geometry rendered in the 2D canvas; Browser with the 8 sources and entity counts; status/tool HUD. | FlatCAM's Project/Properties/TCL Shell panes and the green solder-mask look; camcraft draws the full KiCad copper/silk/mask stack on a dark canvas. |
| `step1-ncc.png` | `step1-ncc.png` | Browser `Toolpaths` tab selected and empty (`Toolpaths 0`), captured before the B4 toolpath authoring at the end of the flow. | No `top.gbl` / NCC geometry object exists (FlatCAM's `top_clear` with tool Ø0.135 mm, 60% overlap, standard method); camcraft has no GEOMETRY tree. At this point the seeded board has no toolpaths, so `Generate plan` stays disabled (`— no toolpath to plan yet`) and no plan overlay is drawn. |
| `03_clearing_top.png` | `03_clearing_top.png`, `03_clearing_top_reason.txt` | Browser `Sources` with `top` selected and its layer form (Role `Copper Top`, Side `Top`, Color `#c87533`, File `.../top.gbr`, Format `gerber`); Home ribbon visible with `Layers` and `Origin` enabled and `Generate plan` disabled (the seeded board has no toolpaths). | `03_clearing_top_reason.txt` records `Generate plan: — no toolpath to plan yet`, `Layers: enabled`, `Origin: enabled`: the plan overlay and the Layers/Origin dialogs are wired in the UI, but at this point in the flow no toolpath exists yet, so no plan is drawn (toolpath authoring happens at the end, in `18_plan_overlay.png`). No red isolation/clearing toolpaths over the green copper, no Tools Table / Geometry Editor / Plugins / Transformations, no TCL Shell. WebKit does not paint the native `title` tooltip into a WebDriver screenshot, so the disabled reason is captured from the DOM attribute alongside the `enabled` markers. |
| `05_cncjob_top.png` | `05_cncjob_top.png` | `View → Code editor` (ProgramWindow) opens over the workbench; the `Sources` rows and the board outline are visible behind it. | FlatCAM shows a `CNC Job Object` panel (`top_cnc`, travelled distance 3275.3765 mm, estimated time 23.0 min, CNC Tools Table, G-Code Editor) plus the red toolpaths. At this earlier point camcraft has no toolpath and reports `no toolpaths: the document holds no toolpath, so there is no program to emit`; the later `19_code_editor.png` emits a real 204-line GRBL program after the B4 toolpath is created. |
| `07_top_cnc_3d.png` | `07_top_cnc_3d.png` | `View → 3D Area` (SimulationWindow) opens with the projected-surface canvas. | At this earlier point camcraft has no toolpath and shows a flat blue mesh (270 triangles) with `0 moves · 0 crashes · 0.0 s`. The later `20_simulation_3d.png` opens 3D after authoring the B4 toolpath and reports `200 moves · 0 crashes · 605.3 s` on the same stock mesh. |
| `10_bottom_clearing.png` | `10_bottom_clearing.png` | Only the bottom copper / mask / drill stack is left visible (top copper, outline and silk-top turned off with the Browser eye buttons); Home ribbon visible with `2-Sided` present. | FlatCAM shows the reflected `bottom_clear` geometry and the four-hole alignment frame with rays to `(0, 0)`; this flow does not run `2-Sided` or author any geometry/frame drilling, so no reflected toolpaths appear. |
| `11_drills.png` | `11_drills.png` | Browser `Sources` with the `drill` layer visible (eye on) and selected, showing its form (Role `Drill`, Side `Both`, Color `#808080`, Format `excellon`, 88 ent.); Inspector reads `From layer drill` with Operation and Tool selectors (`Choose...`). | FlatCAM's `drill_04` Excellon/CNC Job with tool tables (`0.3 mm`, `0.5 mm`, `0.7 mm`, `1 mm`), tool-change programs and per-diameter drilling; camcraft's flow does not author a drill toolpath (the earlier `The tool list is not available: [object Object]` error is gone). |
| `12_flow2_complete.png` | `12_flow2_complete.png` | State before the B4 block: all 8 layers restored with `Show all layers`, board fitted with `Zoom fit`, `drill` still selected, Home ribbon with `Generate plan` disabled and `Layers`/`Origin`/`2-Sided` enabled. | FlatCAM's complete flow (`bottom_crc`, `drill_04` selected, TCL Shell log of the exported G-code and saved `flatcam_flow.FlatPrj`). Camcraft has no toolpaths yet at this point, no G-code export from a generated plan and no Excellon drilling in this path; the native file dialogs (Save, Open) are outside WebDriver, so the status bar stays on `Unsaved changes`. |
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
| `15_origin_dialog.png` | `f9603aa5cd5c729c89497ff19a395698` | `Home → Origin` (`OriginDialog`) showing `Current origin: Bottom left bottom_left` and the three machine XY origin corner buttons (`Bottom left` selected, `Top left`, `Center`). No corner was pressed; the dialog was closed with Close. |
| `18_plan_overlay.png` | `3ef1e1c6c0216b2ffa46d97e7ef06e7d` | B4 after authoring `board_outline` (`cutout` on `outline`, tool `e2e-cutout-135` Ø0.135 mm, margin `-0.0675` mm = −tool radius so the tool centre rides the vector) and clicking `Generate plan`: Home ribbon with `Generate plan` enabled, Browser `Sources` with `Toolpaths 1`, Inspector showing `board_outline` (`cutout`, Z cut 1.6 mm) and the **cyan plan overlay drawn along the board outline** on the 2D canvas, status bar `valid: 8 layer(s), 983 entity(ies), 1 toolpath(s)`, `No errors`. [`18_plan_overlay_reason.txt`](18_plan_overlay_reason.txt) records the generated plan status, G-code lines and 3D moves/time. |
| `16_two_sided_dialog.png` | `4cee55590a1f2e7dfa12ca73bfbf02d5` | `Home → 2-Sided` (`TwoSidedDialog`) showing the Alignment frame defaults `Frame X 25`, `Frame Y 20`, `Drill diameter 0.3` mm, the corner hint `(-25, 20), (25, 20), (-25, -20), (25, -20)`, `Create alignment frame`, and the `Reflect in X` section with its selector and button. Neither action was executed (both change the document); the dialog was closed with Close. |
| `17_console.png` | `d50c84433fbb51511a79569f59c929c6` | `View → Console` (`ConsoleDialog`) after confirming the empty help state (`cam-cli script commands`), typing `validate`, clicking Run and waiting for the report entry: `valid: 8 layer(s), 983 entity(ies), 0 toolpath(s)`. The same report appears in the Inspector status and status bar; the document was not changed. The dialog was closed with Close and the ribbon returned to `Home`. |
| `19_code_editor.png` | `998e3867bfcfe1b568562ac003ce8059` | `View → Code editor` with the built-in post `GRBL (mm) (*.nc)` (`builtin:grbl`) selected in `#post-selector` and Refresh pressed: **204 lines / 202 blocks of real G-code** in `pre[data-testid="program-text"]`, starting `G21 G90 G94 G17`, `M3 S1000`, `G0X12.150Y10.050Z5.000`, plunge `G12-0.500F25` and feed `F120.0` (the cutting data seeded via `cam-cli tools add`), footer `Time 605.3 s · Travel 77.2 mm · Cut 889.1 mm`. |
| `20_simulation_3d.png` | `41fa10da28ead5e364350dd92dd238c1` | `View → 3D Area` after the generated plan: `3D simulation · 270 triangles · 605.3 s`, stats `200 moves · 0 crashes · 605.3 s` and the projected stock surface with the cut centreline drawn on it. |

The md5 values above are from the final verification run recorded on 2026-12-24 and match
`md5sum fixtures/e2e/camcraft/*`; the live perf HUD can shift a few pixels between runs, so
byte-for-byte equality across runs is not asserted.

Goldens with no equivalent capture (`04_clearing_top_plotted.png`, `06_geometry_edited_top.png`,
`08_frame_excellon.png`, `09_frame_drill_cnc.png`, `13_flow_final_state.png`, `menu-alt.png`) all
depend on capabilities not exercised by this seeded board flow: no geometry editor, no Excellon
frame/drilling and no saved project / G-code export through native file dialogs. The closest captures
to `04_clearing_top_plotted.png`, `05_cncjob_top.png` and `07_top_cnc_3d.png` are now `18_`, `19_`
and `20_`: they show a real plan overlay, real G-code and a real 3D simulation with 200 moves, but
for a **board-outline cutout** rather than FlatCAM's top-copper non-copper clearing. `02_shelltest.png`
has only a partial counterpart in `17_console.png`: the console runs cam-cli script lines (`validate`
was used here, not FlatCAM's TCL `version`), and native file dialogs (Save, Open) stay outside
WebDriver. They are listed step by step in `../../odd/reports/e2e-camcraft-vs-flatcam.md`.

### How B4 captured real moves (and what still differs)

The app now runs against `$CAMCRAFT_DATA_DIR` (`$TMP_ROOT/data` created by the harness), never the
user's `~/.local/share/me.jvegaf.camcraft/camcraft/tools.sqlite`. `board-flow.sh` seeds that
isolated directory with one tool via `cam-cli tools add`, with explicit cutting data
(`--feed 120 --plunge 25 --spindle 1000`): `e2e-cutout-135` (Ø0.135 mm, T1, the diameter of the
FlatCAM golden and the corpus `cam-cli ncc` test), used by the B4 `cutout` on `outline`. Because
`OperationInspector` calls `tool_library_tree` once in `onMount`, the flow seeds before issuing one
WebDriver page refresh so the Inspector's `#new-toolpath-tool` lists it. Seeding is guarded by the
presence of the `e2e-cutout-135` id in the library: a second run against the same
`CAMCRAFT_DATA_DIR` skips it instead of inserting duplicates or overwriting caller state, while a
library that exists without that id (for example one with caller tools) still gets it added.

With cutting data present, the earlier `toolpath_generate_failed: tool "tool-2" has no feed rate in
the tool library, and toolpath "TP-TOP-ISO" cannot run without one: a substitute the generator
invented would be a number nobody measured` refusal is gone. Generation on this board still hit
kernel geometry refusals for the operations closer to the FlatCAM golden, recorded verbatim during
this work:

- `isolation` on `copper_top` with a Ø1.0 mm tool: `toolpath_generate_failed: toolpath "TP-TOP-ISO" cannot be generated: the tool does not fit; edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed`.
- `non_copper_clear` (`top_clear`, Ø0.135 mm, overlap 0.6, standard) on `copper_top`: `toolpath_generate_failed: toolpath "TP-TOP-CLEAR" cannot be cleared: toolpath "top_clear" cannot be cleared: edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed`. The creation form submits `layerId` only (35 top-copper entities), whereas the corpus `cam-cli ncc` test composes because it cites `copper_top` **and** `outline` (37 entities); the UI cannot cite both layers at once.
- `cutout` on `outline` with margin `0` (Ø1.0 mm and Ø0.135 mm): `toolpath_generate_failed: toolpath "TP-BOARD-OUTLINE" cannot be generated: the tool does not fit: offset collapsed the contour: an arc radius would collapse`.

The flow therefore authors `board_outline` (`cutout` on the `outline` layer) with `e2e-cutout-135`
and `#param-margin -0.0675` (computed in the flow as half the seeded diameter, so the tool centre
rides the board vector with zero lateral offset). That produces a real `cam-plan@1` overlay, 204
lines of GRBL G-code and a 3D simulation of `200 moves · 0 crashes · 605.3 s`. The flow fails
closed only on an `Error:` / `toolpath_generate_failed` status from `Generate plan` and when the
post emits no G-code (both exit 1 instead of being reported as a green capture). In the 3D
dialog, stats `N moves · …` — including `0 moves` — are accepted as a rendered surface and
recorded verbatim in [`18_plan_overlay_reason.txt`](18_plan_overlay_reason.txt) as
`simulation: <text>`; a literal backend rejection in place of stats is recorded there as
`simulation: refused: <text>` and the flow continues. Running `validate` in the Console
refreshes `document_status` (the UI does not refresh `toolpathCount` on `toolpath_add`), which is why
`Generate plan` is enabled in `18_plan_overlay.png`; the status line remains
`valid: 8 layer(s), 983 entity(ies), 1 toolpath(s)` because a successful `refreshPlan` writes no status
message of its own.

**What stays different from the FlatCAM goldens (`05_cncjob_top.png`, `07_top_cnc_3d.png`):** FlatCAM
clears the top copper with a Ø0.135 mm tool at 60% overlap (`top_cnc`, travelled 3275.3765 mm,
estimated 23.0 min, dense red clearing paths inside the copper, CNC Tools Table + G-Code Editor),
while camcraft cuts the board outline once (`cut 889.1 mm`, `travel 77.2 mm`, 605.3 s ≈ 10.1 min,
204 G-code lines, no dense copper-clearing paths). The camcraft 3D dialog shows the projected stock
mesh with a faint cut centreline and the `200 moves` statistics, not FlatCAM's dense blue 3D milling
trajectory over the green copper; `Hits` and `Time` in the Inspector stay `—` because they are read
from `cam_operations` rather than from the generated plan/program.

## Reproduce

```bash
XDG_RUNTIME_DIR=$(mktemp -d) \
  CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple \
  scripts/e2e-webdriver.sh run scripts/e2e-flows/board-flow.sh
```

The harness sets `CAMCRAFT_DATA_DIR` to `$TMP_ROOT/data` and exports it as
`CAMCRAFT_E2E_DATA_DIR` unless the caller already set `CAMCRAFT_DATA_DIR` (in which case that path is
respected; seeding happens only when its `tools.sqlite` lacks `e2e-cutout-135`).
`WD_CURL_MAX_TIME` defaults to 180 s because generation on this board can block the UI thread; it
can be overridden by the caller.

Every capture is 1440x900 and all 17 PNGs in the directory (16 regenerated plus `board-loaded.png`)
have distinct md5 within the recorded run. The live perf HUD can shift a few pixels between runs, so
byte-for-byte equality across runs is not asserted.
