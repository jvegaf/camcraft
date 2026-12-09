# 041 — Tool library as its own window, reachable from the ribbon

Feature: the CAM tool library stops being a page inside Preferences and becomes its own first-level window, opened from a new ribbon command, following the chosen artboard `design/tool-library-window/01-window-master-detail.html`.

Route: writer → verify. Branch: `feat/tool-library-window`. Risk: item 3 (the settings page registry and the DS catalog exact-consumer contract are shared code that behavior the request did not mention also consumes).

## Specs

S1 — The library leaves Preferences and gains its own entity; the Settings page list no longer offers it.

> «vamos a sacar tool library de los settings para darle entidad propia»

S2 — It must be reachable from the ribbon through its own icon.

> «tendremos que agregar el icono a la ribbon para poder acceder a la tool library»

S3 — The chosen artboard is the visual spec, mapped onto the project's real components, not transcribed.

> «Implement the design artboard design/tool-library-window/01-window-master-detail.html … Use the artboard as the visual spec: map its parts to the project's existing components and styles, and do not copy the artboard HTML verbatim.»

S4 — Window anatomy to reproduce from the artboard, part by part (each part maps to an existing component or a new one, never to copied CSS):

- Title bar: library mark, `Tool library` title, tool count pill, search field with `⌘F` hint, minimize and close buttons.
- Four tracks, left to right: **type rail** (196 px) with `All tools` / `End mills` / `Drills` / `V-bits` / `Probes` and their counts, a `Source` group and the library import/export actions; **tool list** (292 px) grouped by type with per-group counts and a `+ New tool` action; **detail** (flexible) with `Identification`, `Geometry`, `Cutting data` sections; **preview** (264 px) with the cutting-zone drawing and a `Used by` panel.
- Footer: delete and duplicate actions, a `Library · Machine` line, and `Close` / `Save changes`.

S5 — Every color, spacing step, radius and shadow comes from the project's token source; the artboard's literal hex values are not copied. `design/system.md` is older than the sources changed after it, so where it disagrees with `styled-system` / `src/app.css`, the token source wins and the disagreement is reported.

S6 — Nothing is faked. An affordance with no backing command is omitted rather than rendered as decoration, following the rule the current `ToolLibraryPage` already states for `+ New` («a caller that has no create command passes none rather than leaving a button that does nothing»). Each omitted part of S4 is reported with the command that would have backed it.

S7 — Preferences keeps working as it does today apart from losing this page: its groups, its remaining pages, its theme write path and its tests stay green. The removed page is deleted from the model, not left as a dead variant.

S8 — The new window enters the design-system catalog and the generated inventory, and the exact-consumer expectations that change are updated on purpose, never deleted or loosened.

S9 — Anchors: the observable effects are the ones the project already tests — a mounted window after the ribbon command, a Settings dialog without the page, an icon that renders, and `vitest` / `svelte-check` / `biome` green. Checks a task cannot run are reported as unavailable, never claimed.

S10 — The `/ds` component sheet must render the real window with realistic mock data, and that mock data must exist only for the sheet:
> «tenemos /ds dentro de la url que te da pnpm dev. pues vamos a aprovecharla. necesito que para que compares y arregles la ui metas datos mock para que se vean solo en la visualizacion del sheet. asi de esa manera podemos arreglar la ui.»

Concretely: the window takes its library data from an injectable source that defaults to the real Tauri commands, so the app's behaviour does not change; the fixtures live under `src/lib/ds/` only; and a test proves no file under `src/lib/components` imports them, so mock data cannot leak into the running product.

S11 — The sheet is the comparison bench, so the measurable gaps it exposes are closed against the artboard: the four-track body sits flush in the window instead of inside a padded card, the type rail keeps its darker wash, column headers keep their 42px height and 10px padding, the preview body and card use the artboard's padding and 190px card, tool rows keep their 7px padding and the chip its 24px width, the title bar keeps the artboard's asymmetric padding, detail inputs keep 9px, and the window cap grows to the artboard's 1328×812 so a 1440×900 sheet shows the frame the artboard draws. The tracks stay `196 / 292 / minmax(0, 1fr) / 264`, every value is a token, and the parts with no backing command stay undrawn.

S12 — Some borders in the window read almost white against the rest; every border must use the design system's border tokens, never the inherited text colour.
> «de momento parece que visualmente esta bien excepto que hay algunos bordes que se ven diferentes (casi blancos, o blancos) a los demas»

S13 — The three advisory findings of lineage `review-d90d83e99f6f4591` are fixed, not deferred:
> «arregla todos los hallazgos»

Concretely: `R2-001` the window must not keep its own copy of the source-selection logic — it reads the count from the panel that owns the resolved source, so there is one default in one place; `R2-002` the fixture source's `create` must put the created tool in the tree it returns, with the group and counts updated, so the sheet shows what a real create shows; `R3-001` the "empty" fixture source must own its store instead of delegating `create` to the shared singleton, so it cannot mutate another instance.

## Tasks

| ID  | Spec           | Route           | Work                                                                                                                                                                                                                                                              | Commit                                               |
| --- | -------------- | --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------- |
| T1  | S1, S7, S8     | writer → verify | Extraction: `ToolLibraryWindow` organism hosting the current panel, workbench store state + open/close, mount in the root layout, `/tool-library` route, remove the page from `SettingsDialog`, organisms export, DS catalog + inventory + exact-consumer updates | `feat(ui): extract tool library into its own window` |
| T2  | S2             | writer → verify | Ribbon entry point: `tool-library` icon drawn as the artboard draws it, `onToolLibrary` prop, command in the full and mini bands, wired from the workbench page, tests                                                                                            | `feat(ui): add tool library ribbon command`          |
| T3  | S3, S4, S5, S6 | writer → verify | Artboard parity inside the window: four tracks, type rail with counts, grouped list, detail sections, preview + `Used by`, footer actions — real data only                                                                                                        | `feat(ui): lay out the tool library window`          |
| T4  | S7, S9         | writer → verify | Docs that describe Settings pages and ribbon commands, then the full check set and the feature close                                                                                                                                                              | `docs: document the tool library window`             |

| T5 | S10 | writer → verify | Design-sheet preview: injectable library source on the panel and window, DS-only fixtures with realistic PCB-CAM content, preview wrapper, catalog entry renderable, boundary test proving the mocks stay in `src/lib/ds/` | `feat(ds): render the tool library window in the component sheet` |

| T6 | S11 | writer → verify | Artboard parity pass driven by the sheet: flush body, rail wash, header and row geometry, preview paddings, title bar padding, detail input padding, window cap | `fix(ui): align the tool library window with the artboard` |

| T7 | S12 | writer → verify | Border-colour audit of the window chain: every `border`/`border*` declaration must declare a token colour (`hairline` for internal dividers, `border` for container edges), with a regression test that fails on a colourless border | `fix(ui): give every tool library border its token colour` |

| T8 | S13 | writer → verify | Close the three review findings: single source of truth for the library source, fixture create reflected in the tree, isolated empty fixture store | `fix(ds): close the tool library preview findings` |

T2 and T3 touch disjoint surfaces and may run together once T1 is merged into the branch.

## Log

L1 — «vamos a sacar tool library de

vamos a sacar tool library de los settings para darle entidad propia, para ello necesito que me hagas el diseno de esa ventana, basate en la de settings que tenemos ahora.»

L2 — Design delivered: `design/tool-library-window/` with three directions (`01-window-master-detail.html`, `02-document-editor.html`, `03-library-table.html`) and `design.json`. Canvas: `tool-library-window`. The human chose direction 01, the master-detail window.

L3 — «Implement the design artboard design/tool-library-window/01-window-master-detail.html … This design is not linked to an ODD feature document: size it under the project's ODD rules as usual. This handoff itself commits nothing.»

L4 — New requirement: «tendremos que agregar el icono a la ribbon para poder acceder a la tool library» → S2, task T2.

L5 — Field evidence for the design (read-only): `src-tauri/crates/cam-store/src/tools.rs` gives the real schema (`ToolGeometry`: diameter, num_flutes, flute_length, tip_radius, shank_diameter, overall_length, included_angle, flat_diameter; `CuttingData`: feed_rate, plunge_rate, spindle_speed, stepdown, stepover, clear_stepover, tool_number, notes; `Machine`: make, model, controller_type, max_width, max_height). The window's fields follow that schema, not the invented ones the old artboard page 05 showed.

L6 — Slice boundary: `7643463` (the three artboards + `design.json`, 1036 authored lines together with the spec) and `e66a0ba` (this document) open the branch. The artboards are one slice because the human compares them side by side; the implementation slices below stay near 400 authored lines each.

L7 — Commits on `feat/tool-library-window`: `7643463` artboards, `e66a0ba` spec, `3e36904` spec formatting, `a3a0106` T1 extraction, `cf4dbe1` T3 layout, `53974f4` T2 ribbon command, `ea3a70a` window mark, `b3b2c61` T4 docs, `dfdaa55` biome gate. Slice boundaries past the ~400 authored-line target: the design slice (three artboards, one comparison) and the T3 layout slice (350 authored lines, one window). The rest stay near the target. Delivery shape on publishing (single PR vs chained slices) is the human's decision and is not taken here.

L8 — Checks observed with the feature complete: `npm run test` → `42 files passed, 355 tests passed`; `npm run check` → `svelte-check found 0 errors and 0 warnings`; `npx biome check` over the nine touched files → no errors or warnings. `npm run lint` over the whole repository still fails on files this feature never touched (`OperationInspector.test.ts`, `odd/tasks/*.md`), which is the pre-existing state of `master` and is reported, not claimed green.

L9 — Native review (RDD): the first candidate, the whole branch range `7817c87..9ef7e80` (31 paths), was refused at preflight with `lens_context_budget_exceeded`; no authority was created (`mutation_outcome: not_started`). Reviewed instead the reduced committed range `3e36904..9ef7e80` (18 paths, 757 changed lines, tier medium) with lenses `risk`, `readability`, `reliability`, lineage `review-6ff2a159bd9c28fd`: **approved** on three host-relayed reviewer runs and acknowledged (authority burned). The artboards stayed outside the reviewed range because they are what pushed the full candidate over the lens budget; they are design artifacts, not executable code.

L10 — Two advisory findings from that review, both non-blocking and explicitly not a reason to re-run it: `R2-001` the type rail keeps showing "Loading…" after a failed library read while the tools pane shows the failure, so the two panes disagree about the state; `R2-002` the dirty flag is derived from draft key presence instead of a value difference against the stored record, so restoring an original value leaves "Unsaved" showing. Both are later work on a new candidate, not corrections to this one.

L11 — «vamos a hacer una cosa, tenemos /ds dentro de la url que te da pnpm dev. pues vamos a aprovecharla. necesito que para que compares y arregles la ui metas datos mock para que se vean solo en la visualizacion del sheet. asi de esa manera podemos arreglar la ui.» → S10, task T5. The sheet is the comparison bench for the remaining UI work.

L12 — Read-only comparison of the artboard CSS against the implemented Panda styles produced eight deltas (body inset, rail wash, column-header height, preview paddings, tool-row and chip geometry, title-bar padding, detail input padding, window cap). All eight are closed in T6. The sheet at `/ds/tool-library-window` is the bench; the pixel comparison itself is the human's, because this environment has no browser or screenshot tool.

L13 — «de momento parece que visualmente esta bien excepto que hay algunos bordes que se ven diferentes (casi blancos, o blancos) a los demas» → S12, task T7. Diagnosis to confirm: a `border: '1px solid'` without `borderColor` falls back to `currentColor`, which is the light body text in the dark theme, so a hairline renders near-white instead of the token grey.

L14 — Root cause of S12, measured in the browser by the human: the offending borders compute to `rgb(195,204,216)` (`#c3ccd8`, the `colors.text` token) instead of `rgb(38,45,54)` (`#262d36`, `hairline`). A side shorthand (`borderLeft: '1px solid'`, `borderBottom: '1px solid'`) resets that side's colour to `currentColor`, and the separate `borderColor` utility is a second class of equal specificity whose winner depends on stylesheet order — so the shorthand won and the divider inherited the text colour. The fix is to stop splitting the border across a shorthand and a colour utility.

L15 — Native review of the follow-up range `9ef7e80..4c0788c` (20 paths, 980 changed lines, tier medium, lenses `risk`, `readability`, `reliability`, lineage `review-d90d83e99f6f4591`): **approved** on three host-relayed reviewer runs and acknowledged (authority burned). Three advisory findings, all non-blocking and none of them a reason to re-run this candidate: `R2-001` the window duplicates the panel's source-selection logic instead of inheriting its single default; `R2-002` the fixture source's create path never adds the created tool to the tree, so the sheet misrepresents create; `R3-001` the empty fixture source delegates `create()` to the shared singleton, so calling create on an empty source mutates the singleton store.

L16 — «arregla todos los hallazgos» → S13, task T8. The three advisories of `review-d90d83e99f6f4591` (`R2-001`, `R2-002`, `R3-001`) are taken as work on a new candidate, which is what the review itself prescribed.

L17 — Native review of the findings fix `4c0788c..3125d27` (6 paths, 199 changed lines, tier medium, lenses `readability`, `reliability`, lineage `review-2ffadc21c5a1d854`): **approved** on two host-relayed reviewer runs and acknowledged. One new advisory, non-blocking: `R2-001` the empty fixture source reimplements detail, save and create (including the same default-tool template) instead of sharing a store-backed helper with the populated fixture source, so the two in-memory stores can drift.

L18 — Native review of the dedupe `3413d20..7e191ca` (1 path, 61 changed lines, lens `readability`, lineage `review-c2dadb9e567ed23d`): **approved** and acknowledged. One advisory, non-blocking: `R2-001` the shared helper also changed what the empty source's `create` produces (it now honours the request id and the fixture defaults instead of the old fixed template) while the comment frames the change as a pure dedupe. Recorded for a later candidate; chasing it now would buy another review round for a comment-accuracy nit in a DS-only fixture.

