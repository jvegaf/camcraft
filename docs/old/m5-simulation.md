---
title: "Simulation and the 3D preview (M5)"
owner: TBD
sources: []
verified: 4b193bf
status: stale
---

# Simulation and the 3D preview (M5)

M4 shipped three strategies whose proof was a green suite and a byte-for-byte golden program. That says
the toolpath satisfies its rules; it does not say the part comes out right. M5 adds the missing half — the
stock itself. A new `cam-sim` crate sweeps the emitted program over a heightfield of the material, derives
from the document what each cell was **authorised** to lose, and reports the two ways a program can
disagree with it. `cam-cli simulate` is that report, and the shell can show the same program in 3D and
play it.

```console
$ cam-cli simulate part.c2d --library tools.sqlite
simulate: 200.000 x 100.000 x 18.000 mm, 1 x 1 mm cells (200 x 100), 1 toolpath(s)
program: 200 move(s), 4900.000 mm cutting length
removed: 60000.000 mm3 of 360000.000 mm3, 0 through cell(s)
gouge: 0.000 mm3 over 0 cell(s)
uncut: 0.000 mm3 over 0 cell(s)
crash: none
```

The document above is a 100 mm square cleared by a raster pocket — a 2 mm tool, a 2 mm stepover, 6 mm
deep — on the fixture's 200 x 100 x 18 mm stock: 50 rows of 4 moves, 50 x 98 mm of cutting, and
100 x 100 x 6 mm³ of material gone. The report is the contract, so it is printed in one order with one
decimal count and pinned byte for byte.

| Piece                                                         | Where                                  |
| ------------------------------------------------------------- | -------------------------------------- |
| The grid, its cell size and its hard cap                      | `cam-sim::grid`                        |
| The stock as remaining surface heights, and its volumes       | `cam-sim::heightfield`                 |
| Swept removal over a `MoveStream`, and the rapid that rams it | `cam-sim::sweep`                       |
| The authorised depth per cell, and the two deviations         | `cam-sim::target`                      |
| `simulate`, its report and its exit code                      | `cam-cli`                              |
| The orbit camera and the projected surface mesh               | `cam-view::camera3d`, `cam-view::mesh` |
| The 3D panel, its gestures and playback                       | `cam-ui::view3d`                       |

The contract rows for `simulate` and exit `6` are in [format.md](format.md); the decisions are
D-M5-1 … D-M5-11 and the log is L1 … L9 in the
[feature document](../../odd/tasks/006-m5-simulation.md); the milestone's evidence is §4.8 of the
[roadmap](../../odd/roadmap/index.md), and the project-level summary is in the [README](../../README.md). The
simulation consumes the same `MoveStream` `cam-cli emit` hands the post-processor, never a strategy's
intentions (D-M5-1): an oracle that re-reads the intent it is meant to check is not one. A defect the
strategies share with the emitter is therefore simulated faithfully, which is the point.

## The heightfield

The stock is one surface height per cell, in machine Z. The stock's top is `0` and its bottom is
`-thickness`, because the strategies emit their cutting moves at negative Z and a cutting depth is
written as a positive magnitude. A cell is never raised and never pushed below the bottom, so every value
in the field is a height a real tool could leave behind.

The grid covers the job in **whole cells**: `columns = ceil(width / cell)` and `rows = ceil(height / cell)`,
with cell `(i, j)` centred at `origin + (i + 0.5) · cell`. Its area can therefore exceed the job's by less
than one cell in each direction, and every volume is measured on the grid rather than on the nominal
rectangle — which is what makes `removed + remaining` exactly the grid's volume instead of approximately
the stock's.

| Number         | Value                  | Why                                                                                                                                                                                                                                                                                                                                                  |
| -------------- | ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Default cell   | `1` mm                 | Keeps the default 1219 x 2438 mm sheet at 2,971,922 cells, under the cap, and is the resolution the oracle's error bound is written for                                                                                                                                                                                                              |
| Cell cap       | `4,000,000` cells      | 32 MB of `f64` surface heights: enough for the default sheet at a millimetre, small enough that a mistyped resolution is refused instead of attempted                                                                                                                                                                                                |
| Coverage bound | `perimeter × cell / 2` | A cell is cut when its **centre** is inside the swept disc, so a boundary is wrong by at most half a cell; times the perimeter is the area the report can be off by, and times the depth the volume. A graded move adds no term of its own: the sampler takes enough samples to resolve its Z to half the deviation tolerance, `cell / 16` (D-M6-12) |

A request over the cap fails **before any allocation**, with exit `2`, and the error carries all three
numbers a reader needs — the cell asked for, the grid it implies and the cap. On the default
1219 x 2438 mm sheet a `0.1` mm request is refused as `12190 x 24380 = 297192200 cells, over the
4000000 cell cap`, followed by the one thing to do about it: `use a coarser --resolution`.

The cap is a documented cell count, not a time limit, and the coverage bound is published rather than
tuned: refining the resolution never grows the error on a fixed fixture, which is the assertion A6 asks
for. The alternatives D-M5-3 rejected are exact analytic area coverage (a kernel of its own, and arc
integral arithmetic at every boundary) and supersampling (a hidden tolerance knob).

## The sweep

A cutting move — `Feed` or `Arc` — removes, at each point sampled along it, the depth **interpolated**
between the `z` it started at and the `z` it ends at, for every cell whose centre lies inside the disc
the tool sweeps there:

- **Arc moves are swept as arcs.** The circle comes from the move's own centre and radius, so a full circle
  leaves the middle of the circle standing. A chord sweep would cut the hole solid, and the test that
  proves it is a full-circle arc whose centre cell is still at `0`.
- **A helical move is swept by the same code**, because it is an arc that descends: the footprint is the
  arc's, and only the Z differs — interpolated by angle, which is what makes a thread's floor the spiral
  the descent leaves instead of a step. A full turn's destination is its own start point, so one
  revolution is one move.
- **A `Rapid` never cuts.** A rapid or a retract at or above the surface removes nothing and is not a
  crash. A rapid that ends **below** the surface at its destination cell is a crash: it is reported with
  its toolpath, its move index and its position, and it does not cut. M4's conservative linking retracts
  to `safe_z` precisely so that no rapid crosses material (D-M4-6), so a program that does has a defect,
  and D-M5-4 refuses to hide that defect inside a plausible volume number.
- **A feed above the surface cuts air.** Lowering a cell to a height above its current one is not a
  raise, so an approach that clears the stock leaves it untouched.
- **The vertical ramp is interpolated** (D-M6-12, which amends D-M5-3). M5 removed a move's _destination_
  depth across its whole travel, and that bullet used to say so: the error then ran in the one direction
  that keeps a report honest, no material claimed to be standing that the tool did not leave standing.
  That argument holds while every cutting move holds one depth, and fails the moment a strategy ramps —
  a linear ramp simulated at its destination depth cuts _full_ depth along the whole of its travel, which
  is not conservative in any direction, it is simply wrong. A cutting move therefore removes, at each
  sampled point, the depth it has reached there: a constant-depth move removes one depth over its
  footprint (bit for bit what M5 measured, which the differential against the pre-change build shows),
  and a ramping move leaves a graded floor. A graded floor is then known only at the samples, and two
  neighbouring samples differ in depth by `grade × step`: a cell's footprint reaches past the last sample
  inside it, so up to a whole interval of Z can be missing from its floor. That is not left to a
  tolerance. The number of samples a cutting move takes follows the `z` it covers as well as the travel it
  makes, holding that interval to an eighth of a cell, so the judgement stays at M5's eighth of a cell —
  `cam-sim::sweep`'s `sample_steps` carries the derivation, and it is the only place the two numbers
  meet.

Sampling is deterministic and a function of the move's own numbers:

| Move  | Sampling                                                                                                                                                    |
| ----- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Line  | A step of `cell / 2` along its length, a disc of the tool radius at each sample, of the depth it has reached there                                          |
| Arc   | An angular step of `cell / (2 · r)` radians, `r` being the arc's own radius, a disc at each sample, of the depth the angle has reached                      |
| Helix | The same angular step as an arc's, at the arc's own radius: a full turn is one revolution and its Z is read at the angle, exactly as an arc's constant Z is |

Either count is then raised, if the move's `z` asks for it, to `16 · |Δz| / cell` samples: two neighbouring
samples differ in depth by `grade · step`, and a cell's footprint reaches past the last sample inside it,
so a whole interval of Z can be missing from its floor. At `16 · |Δz| / cell` that interval is at most
`cell / 16` — half the tolerance a simulation is judged at, so the bound is met with headroom instead of
grazing it — and it is the _smallest_ such count. The factor of two is not free: it doubles the samples of
every graded move, which is the price of a residual that another platform's rounding cannot push over the
judgement. The count follows
the Z a move covers — bounded by the cut depth — and not how steep it is, which is unbounded as a ramp
shortens; a move whose `z` does not change, and a plunge, take exactly the count they always took, which is
why every constant-depth result is bit-identical to M5's.

Sampling at half a cell is what makes the union of discs cover the swept capsule within one cell, which is
inside the coverage bound above. The stream carries no explicit start position, so a segment's first move
starts where it ends: a plunge is a single disc rather than an approach the program never declared. The
tool's footprint comes from the `Segment`'s own `tool` shape — a cylinder's diameter or a V-bit's cone —
which M5 added to the move vocabulary because the stream carried the tool's number but not its size, and
which M6 widened to a shape once a chamfer needed a cone (`ToolShape::radius_at` and `rise_at_radius`).
The emitter ignores it, and its tests are unchanged.

## The target surface

One rule, derived from the document alone: **the depth each cell is authorised to lose**, and zero
everywhere the document claims nothing. Each operation's form of it:

| Operation            | Cells it claims                                                                                                                                                         | Authorised depth                                                                                                                                                                                                                                                                                                                                                                                          |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pocket`             | Its region — boundaries minus islands — inset by `allowance`                                                                                                            | `cut_depth`                                                                                                                                                                                                                                                                                                                                                                                               |
| `drilling`           | Each selected hole's circle                                                                                                                                             | `cut_depth`                                                                                                                                                                                                                                                                                                                                                                                               |
| `profile`            | The band the tool **sweeps**: `allowance … 2·radius + allowance` outside the vector, the same band inwards for `inside`, and `±radius` for `on`                         | `cut_depth`, less a tab's `height` inside the tab's span                                                                                                                                                                                                                                                                                                                                                  |
| `chamfer`            | The vector's band out to the cone's own reach at its depth                                                                                                              | `depth − rise(distance)`, capped at the chamfer's derived depth (M6 A8)                                                                                                                                                                                                                                                                                                                                   |
| `engrave`, `texture` | The tool's footprint band **along** each vector or groove                                                                                                               | `cut_depth − rise(distance)`, clamped at zero                                                                                                                                                                                                                                                                                                                                                             |
| `fluting`            | That same band along the vector                                                                                                                                         | The ramp's law along the path: `min(depth, depth·s/ramp, depth·(L − s)/ramp)`, less the tool's rise, and the maximum of it anywhere the footprint could have removed the cell                                                                                                                                                                                                                             |
| `inlay`              | The female's region grown by the allowance, and the male's job rectangle with the region standing                                                                       | `cut_depth`                                                                                                                                                                                                                                                                                                                                                                                               |
| `thread`             | The **annulus the helix sweeps**: `D/2 − t … D/2` for an internal thread and `D/2 … D/2 + t` for an external one, `D` the selected circle's diameter and `t` the tool's | The **spiral the descent leaves**, cell by cell: `cut_depth − pitch · ((θ_end − θ) mod 2π) / 2π`, deepened to the last pass the tool's own footprint reaches that cell at — see the paragraph below the table                                                                                                                                                                                             |
| `v_carve`            | The toolpath's whole region, and the depth is graded across it                                                                                                          | The **distance field**: `d(centre) / tan(included_angle / 2)`, with `d` the exact distance from the cell's centre to the region's boundary, clamped to the stock (M7 A6, D-M7-7). A tip set inside the region can never cut deeper than this (the field is 1-Lipschitz), so a correct V-carve gouges **exactly zero** and a missing tip costs `uncut` and nothing else — see [m7-vcarve.md](m7-vcarve.md) |
| Anything else        | —                                                                                                                                                                       | `0`                                                                                                                                                                                                                                                                                                                                                                                                       |

The `thread` row is the one law in that table that is not a depth at a distance but a depth **at an
angle**: the descent is a helix, so the material a cell is authorised to lose depends on where the descent
has reached when it passes that cell's own angle. With `turns = cut_depth / pitch` revolutions from the
seam — the orbit's `+x` point, where the strategy starts and where every revolution turns over — the depth
at unwrapped angle `Φ` is `pitch · Φ / 2π`, and a cell at angle `θ` is authorised the deepest pass that
covers it, which is the last one within the tool's angular footprint window (or `cut_depth` itself when
the seam covers the cell, which is what makes the seam's own cell the deepest in the annulus). Two
consequences worth stating: a descent of **less than one revolution** sweeps only the sector it travels
and leaves the rest of the annulus unauthorised, and a **tool as wide as the hole** has no orbit at all and
is refused by name rather than clamped.

Three of those rows are decisions rather than arithmetic:

- **The band is the material the tool sweeps, not the distance its centre travels** (D-M5-5, amended by
  evidence). The emitter offsets the tool _centre_ by `radius + allowance`, so a clean profile removes
  from `allowance` to `2·radius + allowance` outside the vector. Authorising only `0 … radius + allowance`
  reported the outer half of every perfect kerf as gouge — measured as `gouge: 1632.0 mm3 over 272
  cell(s)` on a clean 100 mm `Outside` cut before the amendment. An allowance is material the emitter
  keeps, so the target does not authorise it (D-M5-10): a pocket's region is inset by it in one
  whole-region `Region::offset`, which grows the islands in the same call. With the default allowance of
  zero the target is the region itself, cell for cell.
- **`start_depth` is where the passes begin, not what they add.** The emitter's `pass_depths` walks from
  `start_depth` to `cut_depth` and lands on it, so the deepest cut is `cut_depth` itself. Adding the two
  authorised material no program cuts.
- **A cell claimed twice is authorised the deeper claim**, never the sum: two toolpaths that both cut a
  cell remove it once.

Gouge and uncut are then one subtraction with two signs (D-M5-2): with `removed = -surface`,

- **gouge** where `removed > authorised + tolerance` — material removed deeper than the document asked;
- **uncut** where `authorised > removed + tolerance` — material standing above what a toolpath claimed.

Each is reported as a volume and a cell count, from the same cell set in one deterministic order, and a
test that proves one sign proves the arithmetic of the other. Per-toolpath attribution is that same
comparison over a toolpath's own moves rather than a second rule; the CLI report prints the whole-stock
totals. A field and a target on different lattices are refused by name, naming both grids, because a cell
comparison across two resolutions is meaningless.

## `cam-cli simulate`

```text
cam-cli simulate <document> [--library <path>] [--resolution <mm>]
```

The tool library resolves exactly as `emit`'s does — `--library`, else the document's `tools_ref` relative
to the document — and the segments are built by the same function the emitter uses. `--resolution` is the
cell size in millimetres and defaults to `1`.

The report is six lines, in this order: the job, the grid and the toolpath count; the program's move count
and cutting length; removed volume against the grid's volume with the through-cut cell count; gouge; uncut;
and the crashes, one line per crash in program order, or `crash: none`.

```text
simulate: <w> x <h> x <thickness> mm, <cell> x <cell> mm cells (<columns> x <rows>), <n> toolpath(s)
program: <n> move(s), <mm> cutting length
removed: <mm3> of <mm3>, <n> through cell(s)
gouge: <mm3> over <n> cell(s)
uncut: <mm3> over <n> cell(s)
crash: <toolpath> move <index> at (<x>, <y>, <z>)
```

Volumes and coordinates carry three decimals through `cam-units`' locale-free formatting, and the cell size
is trimmed (`1` and `0.5`, not `1.000` and `0.500`), so two runs of the same document print identical
bytes. `program:` counts the stream's moves, which is two fewer than the G-code's move lines because the
post's footer is not a stream move.

**The deviation tolerance is `cell / 8`.** The sweep samples at half a cell, so its own boundary error is
`cell² / (32 · radius)` — a hundredth of a millimetre for a 1 mm cell and a 3 mm tool — while the defects
the tolerance exists to catch are a whole millimetre deep. An eighth of a cell is above the sampling noise
and below the defect, at the resolution the bound is written for.

| Exit | Meaning                                                                                                                                                           |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `0`  | The program cut what the document authorised: no gouge, no uncut material, no crash                                                                               |
| `6`  | The simulation found defects, and stderr names which: gouge, uncut volume, or a crash count                                                                       |
| `2`  | Invalid input: an unknown option or a bad argument, an unreadable document or library, missing tool data, a grid over the cell cap, a target the geometry refuses |
| `3`  | An unsupported document schema, through the same document load every command uses                                                                                 |

**Nothing is written.** A simulation is a question about the document, not a change to it: no document, no
program, no cache, and the file on disk is compared before and after by the tests that pin the report.

## Known limits, each a decision

- **The tool was a flat cylinder, and M6 replaced that with a shape** (A13, closed by D-M6-3). When
  M5 shipped, `ToolSpec` carried a number, a diameter, a feed rate, a plunge rate and a spindle speed and
  no shape, so the sweep was a disc of the tool's diameter and nothing else — a recorded limit rather
  than an omission, because the target model is depth-based. M6 is the milestone
  that needed the tip geometry: a segment now carries `ToolShape::Cylinder { diameter }` or
  `ToolShape::VBit { included_angle, flat_diameter }`, the sweep grows the footprint radius with depth
  below the tip, and a chamfer's bevel is simulated as the cone it is rather than as a cylinder that
  would report a correct chamfer as a gouge. A cylinder tool is unchanged cell for cell; the model, the
  laws and the recorded numbers are in [m6-toolpaths.md](m6-toolpaths.md).
- **A convex corner over-authorises, by a bound that is written down** (D-M5-11). The profile band comes
  from `offset_contour`, whose joins are mitered (`miter_limit: 4.0`), while the removal is a union of
  discs of the tool radius along that path. Along a straight or smooth vector the two agree. At a convex
  corner the mitered band claims material the disc never touches, at most `4(r² − πr²/4)` per right-angled
  corner — about `7.73 mm² × depth` at a 6 mm tool — so a perfect square profile reports 24 mm³ over 4
  cells at a 1 mm cell, converging to that limit as the grid refines. The case where the statement is
  exact is the **circular contour**, which has no convex corner for the miter to over-claim: the oracle's
  circular `Outside` profile reports `Deviation::default()`, zero on both signs. A round-join offset would
  remove the disagreement and is a kernel feature this milestone does not add; a tolerance tuned to
  corners would be exactly the resolution knob D-M5-3 refuses.
- **A stepover of two radii is tangent, and tangency is a resolution question.** A 2 mm stepover under a
  2 mm tool leaves adjacent rows exactly tangent, so the same raster program at `--resolution 0.5` reports
  `uncut: 300.000 mm3 over 200 cell(s)`: the cell centres between two tangent rows are past the radius.
  The raster fixture pins the row lattice at 1 mm cells, which is the resolution the coverage bound is
  written for. It is not a resolution-independent claim, and it is stated rather than implied.
- **A thread's claim is the spiral its helix leaves — this entry was a limit, and is now a resolved one.**
  (M6 A7.) A helical descent leaves the material between two revolutions standing, and that material _is_
  the thread, so its floor is one pitch per revolution rather than flat. The first version of the claim
  authorised `cut_depth` across the whole annulus, on the argument that every point of it is passed by
  every revolution and the last pass is the deepest one: true, but the last revolution passes each point
  at that point's own angle, so the claim was an **upper bound** short by up to one pitch, and a correct
  thread with a pitch coarser than a cell's eighth was reported as **uncut** and exited `6` — which no
  real pitch escapes. The claim is now the floor itself, computed per cell as the deepest pass that covers
  it (`cam-sim::target`'s `claim_helix` carries the derivation, its footprint window and its two
  degenerate cases), so a coarse thread is clean on both signs and the entry above this one is history
  rather than a limit. What remains is the sampling: the claim is the continuous maximum over the tool's
  footprint and the sweep is a set of samples, so the claim can be a fraction of a cell's eighth generous
  — the same one-sided, harmless residue every other graded claim here has.
- **A cut deeper than the stock reports as uncut** (L6). A document whose `cut_depth` exceeds the stock's
  thickness authorises more than the field can remove, so the difference is reported as uncut — the honest
  reading of "the program does not reach the declared depth". The field itself stops at `-thickness` and
  never goes through it.
- **No parallel or tiled removal** (D-M5-8). The removal loop is single-threaded and untiled, and `rayon`
  is not a dependency. M5's job sizes are bounded by the cell cap, and a parallel loop would need its own
  determinism argument for the volume sums. Recorded trigger: parallel or tiled removal lands when a
  measured simulation of a default sheet at the default resolution exceeds one second.
- **Linking stays conservative** (D-M4-6, unchanged). M4 retracts to `safe_z` between rings, rows, spans
  and holes because staying down needs a gouge-free proof. M5 supplies the proof — a stay-down link can
  now be simulated instead of argued about — and adds no linking optimisation of its own, so the cost M4
  recorded (more rapids than a hand-written program) still stands.

## The 3D preview

The picture is data first and paint second: the projection and the surface live in `cam-view`, are pure
functions of their inputs, and are tested headless. The shell only turns them into `egui::Mesh` triangles
and lines on the existing painter, which is why the 3D view needs no new dependency (D-M5-7). A `wgpu`
backend would consume the same mesh when D-M1-2's trigger fires; nothing below `cam-ui` would change.

### The camera

Four numbers: `yaw` around the vertical, `pitch` above the horizontal plane, `distance` from the target,
and the `target` itself — plus the viewport it projects into. The eye sits on a sphere around the target
and a perspective projection is built from the resulting basis; screen space has its origin at the top
left with Y growing downwards, as the 2D camera does.

| Number                 | Value                                                       | Why                                                                                                                             |
| ---------------------- | ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Pitch clamp            | `±(π/2 − 1e-3)` rad, about 0.06° short of vertical          | The basis comes from world +Z, so there is no up vector to invent at the pole; the clamp keeps the right vector from collapsing |
| Distance range         | 1 mm … 100 m                                                | The near end is a camera inside the stock, the far end covers the largest sheet in millimetres                                  |
| Vertical field of view | 45°                                                         | A standard perspective: wide enough to frame a stock, narrow enough not to warp a straight edge at the border                   |
| Defaults               | yaw 0.75 rad (≈43°), pitch 0.55 rad (≈31°), distance 600 mm | The three-quarter view an operator expects, at a starting distance the caller reframes                                          |

`orbit` holds the pitch inside the clamp whatever delta it is given, and `zoom` holds the distance inside
its range and ignores a factor that is zero, negative or not finite, so a drag or a wheel event cannot
invert or destroy the camera. `project` returns `None` behind the eye, at the eye's own plane, for input
that is not finite, and for a viewport with no area — a screen coordinate computed there would appear in
front of the camera and be wrong.

### The mesh, the ramp and the paint order

`build_surface` samples every `stride`-th grid line and always the last one, so a stock is never cut short
of its far edge. The sampled lattice is `ceil((columns − 1) / stride) + 1` by the same in rows — exactly
the field when `stride` is `1`, which is what makes the mesh the field's own geometry rather than an
approximation of it — with two triangles per sampled cell pair. A stride of `0` is read as `1`, never as a
divisor. The triangle count is therefore bounded by the stride rather than by the job's cell count
(D-M5-7), and the panel picks a stride that keeps both sides within 200 sampled lines.

Each vertex carries a **depth fraction**, `-height / thickness` clamped to `0.0 … 1.0`: `0.0` at the
untouched top and `1.0` at the stock's bottom, exactly at both ends. It is the colour ramp's coordinate,
not a distance in millimetres, so the same palette says the same thing about an 18 mm sheet and a 6 mm
one.

Triangles are handed to the painter **back to front**, sorted by their mean projected depth with a stable
sort so ties stay in lattice order. That is not a style choice: `egui::Mesh` has no depth buffer, so the
order the triangles arrive in is the only depth ordering it can be given. The stock's twelve edges are
painted next and the program's moves last, on top of a picture that is already correct. A triangle with a
vertex the camera cannot project is skipped rather than clamped; drawing it would mean inventing a screen
position. Arcs are flattened at half a pixel, and only by the painter — every earlier stage keeps the arc
as an arc.

### Playback

The time model is the program's own. A move takes its length over the segment's rate: `plunge_rate` for a
move that travels in Z alone, `feed_rate` otherwise, and an arc measured along its own circle rather than
its chord. A rapid and a retract are timed at the segment's feed rate, because `Segment` carries no rapid
rate and the clock does not invent a machine number. `advance(dt)` consumes `dt × speed` seconds of that
program time, the panel's default speed being 60x, and a move is applied to the field only when the cursor
crosses it **whole**: a half-played move has removed nothing, so the cut is always a state the machine
really reaches. `step` advances exactly one move and pauses; `reset` puts the untouched stock back;
playback stops at the end and never loops.

Time enters as an injected delta. `Shell::show_in` is the one place in the shell that reads a clock — one
`stable_dt` per frame — and `Preview3d::advance` reads none, so a test drives a frame sequence and asserts
the same cursor, the same volumes and the same field a window would show. The field at the end of a
program is cell-for-cell the field a whole-program sweep produces, which is what keeps the animation and
the report from disagreeing.

`set_preview` takes the stock **before** the first move, not a finished simulation: playback cuts it, and
`reset` needs a pristine field because nothing can un-cut one. Handing in an already-simulated field would
leave the picture and the program disagreeing about where the first move starts.

The panel shows a program; it never authors one and never touches the document (D-M5-9). It adds no
application command and no path from the picture back into the geometry, and the 2D canvas keeps painting
its items and its grid while the panel is open. There is still no toolpath form in the window: a preview
is a `MoveStream` a caller hands in, authored through `cam-cli` — the native window's sample is built the
way `cam-cli toolpath` builds one, a strategy and its `ToolSpec` turned into a stream — and the authoring
surface stays where M4 left it (D-M4-8).
