# Parity harness (E0.4) and the corpus (E0.5)

`fixtures/corpus/` is a fixed set of real fabrication artefacts — six boards, each with `top`,
`bottom`, `mask-top`, `mask-bottom`, `silk-top`, `silk-bottom`, `outline` and `drill` (plus `innerN`
copper for the boards that have it). This directory is the instrument that measures what the tree makes
of them, and that fails when the answer changes.

```bash
scripts/parity/run.sh            # measure the corpus, compare against the goldens, non-zero on divergence
scripts/parity/run.sh --update   # re-pin the goldens to what the tree measures now (review the diff)
scripts/parity/run.sh --update <board>...   # re-pin only those boards' goldens
scripts/parity/run.sh --assume-known-timeouts   # local speedup: do not measure pinned `timeout`s; says it is degraded
scripts/parity/export.sh         # regenerate fixtures/corpus/ from the KiCad demo boards
scripts/parity/export.sh --check # prove the committed corpus is what the plotter produces now
```

`--update` is the only path that moves a golden, and it is the only one that measures artefacts a
golden pins `skipped`: a plain run carries those through without running the measurer, so it can never
discover that one of them works now. That blind spot is why 23 working artefacts of this corpus stayed
invisible until task 114 L-cierre. A re-pin cannot turn a `skipped` artefact into `timeout` either —
one that still does not finish keeps its skip and the run names it (see "What the corpus measures
today"). Board names narrow an update because the bound is per artefact: a whole-corpus pass can be as
long as the slowest board times six.

`cargo test -p cam-geom --test parity` runs the part that needs no parser: the corpus is whole (six
roles, provenance, a golden that pins exactly the files the board carries, refusals pinned without
geometry). That test is what `cargo test --workspace` sees; the measurement itself is the script.

## What is measured, and against what

Per artefact: `status` (`parsed`, `refused`, `timeout`, `skipped` or `error`), `polygons`,
`contour_area_mm2` and `points` for a Gerber layer; `tools` and `features` for an Excellon file.

- `polygons` is the number of boundaries of the layer's image.
- `contour_area_mm2` is the **sum of the absolute contour areas**, which is the same rule this
  repository's boolean corpus already uses. It is deliberately not called "material area": a region
  with a hole contributes both boundaries, so a board outline reads as roughly twice the area it
  encloses. Subtracting holes needs the parity depth of each boundary, which is a question of D2 and
  G0.2; when it is answered it gets its own field instead of silently changing this one.
- `points` is the length of every boundary after flattening — the sum of
  `Contour::tessellate(flatten_tolerance_mm)` over the boundaries — and it is decided by **two**
  numbers, only one of which the golden records. The chord error is the recorded
  `flatten_tolerance_mm` (`0.01`, the kernel's `DEFAULT_CHORD`). The other is the policy's comparison
  tolerance, which `Contour::tessellate` hands to `dedup_near` (`crates/cam-geom/src/contour.rs`) as
  the band it drops samples within, and uses again for the closing-point check at the end of a contour.
  The harness evaluates the image and flattens the contours with `TolerancePolicy::standard()`, so that
  band is `DEFAULT_EPSILON` — `0.01` mm since task 118 — and no golden carries it. `points` is
  therefore **not** a function of the one tolerance the golden records: at a fixed
  `flatten_tolerance_mm`, a coarser band keeps fewer samples. That is not hypothetical — it is the move
  task 118 T3 re-pinned on four artefacts, `points` only. Until task 114's re-pin landed the harness ran
  below the floor by a declared exception (task 121 S5); the note on the measured policy in
  `crates/cam-geom/tests/parity.rs` is where that exception and its retirement are written down.

The comparison is: counts exactly, `contour_area_mm2` with a **relative epsilon of 1e-9**, `status` and
the tolerances exactly. That epsilon is E0.4's and it is relative because the area of a whole layer is a
sum of hundreds of terms — an absolute epsilon would be a different rule for a small board and a large
one.

### What a golden records, and what it does not

`fixtures/corpus/<slug>/parity.json` is one board's golden. It records exactly two header keys:

| key                    | value  | what it pins                                                                  |
| ---------------------- | ------ | ----------------------------------------------------------------------------- |
| `flatten_tolerance_mm` | `0.01` | the chord error `points` is flattened at (`DEFAULT_CHORD`)                    |
| `timeout_seconds`      | `90`   | the **default** bound, for an artefact entry that carries no bound of its own |

and, under `artefacts`, one object per artefact: `status` and `timeout_seconds` always;
`polygons`/`contour_area_mm2`/`points` for a Gerber layer; `tools`/`features` for an Excellon file.

**The bound belongs to the artefact, not to the board** (task 122 S17). `collect.py` times each
artefact on its own — the transient `seconds` described below — and derives that entry's
`timeout_seconds` as `max(30, ceil(seconds * 1.5))`, so a layer that measures 74 s stops sharing a
budget with one that measures 3 s. The header's `90` is the **default**: it is the bound an entry
written before this field has, and what `artefact_budget()` falls back to for a golden that does not
name the role at all. Because a bound is a budget and not a measurement, `compare.py` deliberately does
**not** compare the per-entry value — it would diverge on every re-measurement — while it still
compares the header's default exactly; `crates/cam-geom/tests/parity.rs` requires every entry to carry
it, as a positive integer.

It does **not** record:

- **the comparison tolerance the layer's image is evaluated at** — it is not a number of the harness'
  own any more: both halves build `TolerancePolicy::standard()`, so it is `cam_geom::DEFAULT_EPSILON`
  (`0.01` mm), the kernel's floor, and it moves only when the kernel does. It used to be `1e-6`, a
  declared exception below the floor (task 121 S5), retired by task 114's owner decision; no field of
  any golden pins either value.
- **the rest of the flatten policy beyond its chord** — the dedup band (which is `DEFAULT_EPSILON`,
  see the `points` bullet above), the computational resolution (`DEFAULT_RESOLUTION`), the arc policy
  (preserved) and simplification (off). Those are code, not fixture.
- **the measurer's build** — except `scripts/parity/measure/Cargo.lock`, which is committed and used
  with `--locked`, so the dependency set is pinned but not written into any golden.
- **`folded`**, the count of boundary pieces the arrangement contracted into their neighbours: measured
  and printed on every run as a diagnostic, and stripped by `run.sh --update`, because a pinned
  number nobody compares goes stale silently.
- **`seconds`**, that artefact's wall clock in the run that wrote the golden: it is the measurement the
  entry's `timeout_seconds` is derived from, and `run.sh --update` drops it for the same reason it drops
  `folded` — a golden pins the budget, never the run that produced it.

That is enough to **compare** a fresh measurement with an old one: a comparison needs both sides
measured the same way, not a way to rebuild the number from the fixture. It is not enough to
**recompute** `points` from a golden alone, and the difference matters when a golden has to be
re-pinned.

**If a future re-pin needs a number the golden lacks, it has to be added to the fixture first**, and
that is a schema change to review together with the re-pin, never a field slipped in during one. The
concrete case is the band above: task 118 T3 moved `DEFAULT_EPSILON` from `1e-6` to `0.01`, the band
moved with it, and four goldens' `points` moved. Nothing in the fixture says which band produced those
counts, so the pre-task-118 numbers survive only in git history and in the table on that doc comment. Doing the same again — with the
kernel's default, or with a future `DEFAULT_CHORD` — would produce a `points` diff nobody can attribute
to a recorded number unless `flatten_epsilon_mm` (or the policy itself) becomes a golden header, carried
through `collect.py`, `compare.py`, `run.sh`'s header block and the field list in
`crates/cam-geom/tests/parity.rs`.

### Comparing against FlatCAM

`scripts/parity/compare-flatcam.py` reads the two committed JSON files — this tree's goldens and
`fixtures/baseline/`, which task 059 pinned from a real FlatCAM-Plus run — and reports, per artefact,
where the two disagree. It measures nothing, so it needs no FlatCAM environment.

Its rules: `status` compares exactly; `polygons` is reported and never failed, because FlatCAM flattens
every arc in Shapely while this tree keeps arcs native and the two therefore count different things; an
artefact measured on only one side is listed as not comparable and never as agreement.

`contour_area_mm2` is the one field where the comparison has to be read with care, and the reason is in
the section above: the field is the **sum of absolute contour areas**, so a boundary with a hole inside
it contributes twice, while FlatCAM reports the material area. Where the two metrics coincide the areas
agree to about `1e-4`; where a layer is drawn as a closed ring the tree's number is a different
quantity and the comparison is not meaningful. The script uses a relative `1e-3`, which is loose enough
to absorb arc flattening (observed `<= 9e-5`) and tight enough to still fail every genuine geometric
divergence in the corpus (`>= 2.2e-3`), but a divergence it reports on an `outline` should be read as
"these are different quantities" until a hole-aware material area exists (D2 / G0.2).

**What this is not.** It is not parity against FlatCAM. D5 asks for an external oracle and that is a
different instrument with its own cost; what this harness compares against is the tree's own recorded
output over a fixed corpus, which is what "runs in CI over the minimum corpus and fails on divergence"
means in E0.4's exit criterion. Calling a golden an oracle would be the kind of claim this repository
writes down instead of making.

## Two halves, and why the measurement lives outside the workspace

`cargo test` runs the half it can bound: every artefact the goldens pin as _parsed_ is measured again in
`crates/cam-geom/tests/parity.rs` and compared with the same rules, plus the corpus-integrity assertions.
That half needs no external process, but it is not cheap: the three integrity tests are instant, and
measuring the `parsed` artefacts — 36 of them when that was timed, 48 today — through an unoptimised
kernel took **262–281 s** here (two runs, `cargo test -p cam-geom --test parity`, debug build, 16
cores).

`scripts/parity/measure` is the other half: a standalone cargo project (its own `[workspace]`, path
dependencies on `crates/cam-gerber`, `crates/cam-excellon` and `crates/cam-geom`) that measures **one
artefact per process** so the script can bound it with `timeout(1)`.

The reason is not taste. At the 2026-11-16 pin, 22 layers of the corpus were recorded as `timeout` in
the geometry kernel — they were pinned `skipped` afterwards, and no golden pins one today (see "What
the corpus measures today"), but re-measuring one is a one-line fixture change and the cost has to
stay out of `cargo test --workspace`. A function call cannot be interrupted from inside the process
while a process can, which is also why a layer that exceeds the bound is recorded as
`status: "timeout"` with a zeroed measurement, and why `timeout_seconds` is part of every golden —
once per artefact entry, and once as the header's default.

(Until task 044/W1c landed, the obvious home — dev-dependencies in `crates/cam-geom/Cargo.toml` — was
not available either, that file belonging to another task of the same wave. Its owner has since added
`cam-gerber` and `cam-excellon` there, which is what lets the in-workspace half measure real layers; the
out-of-workspace half stays because of the timeouts above, not because of the file.)

### The invariant: both halves build the same flatten policy

A golden is one measurement compared against another, so it means nothing unless both halves produce
their numbers under the same policy. They do, and the reason is worth stating because it is derived
rather than enforced:

- **image**: `TolerancePolicy::standard()` on both sides — chord and epsilon both `DEFAULT_EPSILON` /
  `DEFAULT_CHORD` (`0.01` mm), resolution `DEFAULT_RESOLUTION`.
- **flatten**: `TolerancePolicy::standard()` in both — chord `DEFAULT_CHORD` (`0.01` mm), epsilon
  `DEFAULT_EPSILON`.

The two constructions are now the _same expression_ in both halves, so the invariant is enforced by the
kernel rather than by two literals agreeing. It was not always that way: until task 114 the measurer
built `with_default_epsilon(FLATTEN_TOLERANCE_MM)` against the workspace test's
`standard().with_chord(flatten_tolerance_mm)`, two spellings of one policy that had to be read to be
believed, and the image was evaluated at a `1e-6` literal written twice (task 121 S5). What catches a
split is still the cross-check the harness runs — every artefact a golden pins as `parsed` is measured
again by the in-workspace half and compared field by field against a golden the measurer wrote — but
there is nothing left to split: `standard()` is one place.

`flatten_tolerance_mm` stays in the golden because it records the policy the numbers were taken under;
`collect.py` carries the literal `0.01` for it, so a move of `DEFAULT_CHORD` still has to be repeated
there by hand, in the same commit, or the recorded header lies about the measurement.

### The measurer's own lock file

`scripts/parity/measure/Cargo.lock` is committed, and `run.sh` builds the measurer with `--locked`: the
lock file is what decides which versions the corpus is measured with, so resolving a newer one silently
would change the measurement without changing the corpus. The consequence is deliberate: when a
dependency of the workspace moves (a `serde_json` bump, or a new dev-dependency in `cam-geom`), the
build **fails with a lock error before measuring anything** instead of quietly resolving. The remedy is
to regenerate the measurer's lock file and commit the diff:

```bash
cargo update --manifest-path scripts/parity/measure/Cargo.toml
```

## What the corpus measures today

The W2 importers changed what the tree makes of the corpus, so the goldens were re-pinned; E1.7 then
changed it again and they were re-pinned a second time, task 122 re-pinned what the bound and the
recovered geometry moved, and task 141 T4 re-pinned the ten layers the kernel's repair made parseable.
The committed goldens pin **54 artefacts**, counted in the six `fixtures/corpus/*/parity.json`:
**48 are `parsed` and 6 are `refused`**, and **none is `timeout`, `skipped` or `error`**. Per board:
`kicad-2l-simple` 8 `parsed`; `kicad-4l-pours` 10 `parsed`; `kicad-large-pours` 8;
`substitute-altium` 7 and 3; `substitute-eagle` 9 and 1; `substitute-easyeda` 6 and 2. The `refused`
six are measurements, not decisions: the reader terminates and says no, which is why the goldens pin
them instead of hiding them behind a skip.

The seven `skipped` records the 2026-12-01 re-pin left are gone, and each came back the way the
`--update` rules ask: two pinned `parsed` when a re-pin made them measurable (`aaa68fe`),
`kicad-4l-pours/silk-top` re-pinned `parsed` at the 90 s bound by task 122 T10, and the last four
pinned `refused` with the kernel's reason by T12 (`b4dc1b4`). Task 122 names the defects that kept
them there (L5 and L-clasificación attribute the four shapes), and that is where the reason lives, not
in the golden. The bound is not one number either: every entry carries its own `timeout_seconds`, and
the header's default is `90` in all six goldens (see "What a golden records"). All 54 entries pin `90`
today, and that is the derivation rather than one shared ceiling: `derived_budget` floors an entry at
the header default, the slowest layer of the corpus (`kicad-4l-pours/silk-top`, ~53 s of measurer wall
clock) derives `max(90, 30, ceil(53 × 1,5)) = 90` from itself, and the one entry that had sat above the
default — its own `105`, derived when the default was `60` — came back to `90` in this re-pin.

**The 23 artefacts that were invisible until task 114 L-cierre.** The skip was E1.4's budget closure
(`957692c`): it turned 29 `timeout` records and one `parsed` one (`substitute-altium/top`) into "not
checked now", so the harness measured what it could and said out loud what it was not checking. What
it could not say was the other half of the same defect: because a `skipped` artefact was never
measured again, nothing in the harness could discover that one of them had started to work. `--update`
now measures them, and the 2026-12-01 re-pin found 23 of the 30 to be measurable — 12 `parsed` with
real geometry and 11 `refused` — and 7 still hanging. Those 23 are the whole diff of that re-pin: no
artefact that was already `parsed` moved a single number, and the seven skips are byte-identical.

The historical state this history starts from — the 2026-11-16 pin (`e63d8db`), 17 `parsed`, 15
`refused`, 22 `timeout` — is what the paragraphs below argue, because that is where the bound and the
E1.7 classification were decided: the classification is still the rule a re-pin has to apply.

**What the E1.7 re-pin changed, and why it was not a regression.** The diff was classified with the
rules below, and nothing that was already `parsed` moved a single number. Five `outline` layers went
`refused` → `parsed` with real geometry (`kicad-2l-simple` 10.26 mm²/8 polygons, `kicad-4l-pours`
28.52 mm²/7, `kicad-large-pours` 35.82 mm²/1, `substitute-altium` 129.78 mm²/1, `substitute-eagle`
21.28 mm²/21), and four layers went `refused` → `timeout` (`kicad-2l-simple` bottom, mask-bottom and
silk-bottom, `substitute-eagle/bottom`). One cause explains both moves: a Gerber layer that used to be
refused whole over a construct it could not build (an arc whose centre cannot be derived, a region
that is not a valid region) now imports the rest, so the reader accepts the layer (`parsed`) or hands
it to a kernel that does not finish (`timeout`). The cost is honest and visible: four more 30 s bounds.

Those 22 (pinned `skipped` at that pin) are the important line. They are not the layers the reader
rejects:
they are layers the reader now _accepts_ and hands to the geometry kernel, which at that pin did not
finish evaluating them inside the harness' bound (the `timeout_seconds` every golden records, which
`collect.py` sets and now enforces per artefact). The reason is stability rather than patience: two
`substitute-easyeda` layers (mask-top, mask-bottom) terminated in roughly twenty seconds, so a
twenty-second bound flipped them between `parsed` and `timeout` from run to run — the goldens then
disagreed with the tree on a measurement nobody changed. The honest saving was not a lower bound but
not measuring when a push could not move the measurement.

**The header's default bound is 90 s since task 122 T10, and it is about stability for the same
reason.** It was 60 from the 2026-12-01 re-pin until then, and 60 was the double of the slowest layer
that does terminate: `kicad-4l-pours/bottom` and `substitute-altium/inner1` **refuse** only after the whole
arrangement fallback has drained, in 40,5 s and 27,8 s of parity-measurer wall clock, and at a
thirty-second bound they landed on either side of the line from run to run — which would record two
measurements as hangs, nailing down a bound over exactly the defect task 122 S1 is about. That rule
stopped being enough when `kicad-4l-pours/silk-top` was measured: the parity measurer took **74 s** on
it, past sixty, so the harness recorded a bound where there was a measurement and the layer's geometry
was never checked. The owner raised the ceiling to 90 and re-pinned the layer `parsed` (task 122 S13),
paying the ~34 s it adds to a full run of the measurer.

**One ceiling for every artefact was the wrong shape, and task 122 S17 replaced it with a bound per
artefact (T16–T18).** The 90 s was set for one layer measuring 74 s and it was paid by all 54 entries,
which is the residual that ceiling left open: a layer that measures 3 s and one that measures 74 s
shared a budget, so a slower or busier host pushed the slow one back over it and recorded a bound
where there had been a measurement. `collect.py` now records each artefact's own wall clock and derives that
artefact's own bound from it (`max(30, ceil(seconds * 1.5))`), `run.sh` writes the bound into the entry
and drops the clock, the header's `90` stays as the default for an entry without one, `compare.py`
ignores the per-entry value because it is a budget and not a measurement, and `parity.rs` requires it
in every entry.

**Every one of those figures is one instrument's wall clock, and it says which instrument** (task 122
S16). The three are the **parity measurer**: `scripts/parity/measure`, built `--release` by `run.sh:76`
and run one artefact per process so `collect.py` can bound it. It reads the file, parses it, composes
the image through `image_folding`, and then sums each boundary's absolute area and tessellates it for
the golden's `points` (`scripts/parity/measure/src/main.rs:72-125`) — more work than the image alone.
The fold count `image_folding` returns adds none of it: `compose` counts folds, applies and trees as it
goes and hands them back (`crates/cam-gerber/src/lib.rs:367-373`, `:904`), so `image`, `image_folding`
and `image_trees_by_side` run the same pass. Task 122's own instruments therefore report a **smaller**
number for the same layer, and are not contradicting the 74 s:
`crates/cam-gerber/tests/fallback_cost.rs:749-752` times `Gerber::image_trees_by_side` around
`compose`, with the parse outside the stopwatch, and prints **67.395 s** (release, this host, task 122
L21), while the replica of that same pass in `crates/cam-gerber/tests/union_tree_cost.rs` books
**66.262 s** end to end — 55.931 s of merges and 10.096 s of applies (L21).
74 > 67 > 66 is the ordering those three paths produce, and the gap between the measurer and the
composition is not attributed here to any one of the steps it adds. Ninety is set against the
measurer's 74 s because the measurer is the process the bound bounds: `collect.py` hands one artefact
to `parity-measure` under `timeout(1)`, and a margin computed from the 67 s composition would be a
margin over work the timeout never covers. Since task 122 T16 that call is bounded by the artefact's
own budget rather than by the header's default, and the clock around it is the per-artefact wall clock
(`seconds`) the entry's bound is derived from.

Ninety is **1,21×** the measurer's 74 s, not the double the earlier rule asked for, so what the margin
buys has to be stated rather than assumed. It buys sixteen seconds of headroom over that figure, on the
host and in the build it was taken in — release, one artefact per process. It buys no more than
sixteen: `collect.py` hands up to four artefacts to four measurers at once by default (`worker_count()`,
capped at eight when `CAMCRAFT_PARITY_JOBS` raises it, handed to a `ThreadPoolExecutor` sized by it) and
records each artefact's own clock, so a run that measures this layer beside three others spends part of
the margin on contention, and neither the 74 s nor that clock records how many slots were busy when it was
taken. It buys no immunity either: 1,5× is headroom, not immunity — a layer whose cost outgrows it is
recorded as a bound again, a `timeout` keeps the budget it was given instead of growing by half on
every re-pin, and a slower or busier host moves the line.
It buys no accuracy either. The bound is the harness' patience, not the product's tolerance, so nothing
here shortens geometry, lowers a tolerance or skips a layer to fit inside it (task 122 S5); and it is
not the board-composition ceiling of task 119, a different number in a different gate (task 122 S6).
Every golden records it, so a retune is a diff to review and never a silent one: the header's default is
compared exactly, and the per-entry bound is the value a re-pin is expected to re-derive.

Two consequences worth keeping in view:

- **A `timeout` in a golden is a performance debt, not a pass.** It is tracked here rather than hidden:
  the corpus cannot measure those layers' geometry until the kernel terminates on them.
- **The measurer is compiled by no gate.** It lives outside the workspace (navigation above), so
  `cargo clippy`/`cargo test --workspace` never touched it; a tolerance type change (`f64` →
  `TolerancePolicy`) compiled fine locally and failed only in the CI `parity` job. It used to be built
  by `scripts/check.sh`, and that step was dropped when the gate moved to the root `justfile`
  (`63bf811`); it is back today: `scripts/check.sh` runs `scripts/parity/run.sh` (`scripts/check.sh:79`),
  because the corpus measurement is part of the gate and not optional, and `just check` is that same
  script (`justfile:11-12`). The CI `parity` job is still the migration placeholder in
  `.github/workflows/ci.yml`, which only prints a message. The one build remains
  `scripts/parity/run.sh` (`cargo build --locked --release`), so run it before landing a change to
  `cam-geom`'s public tolerance API.

## The corpus, and why four of its six boards are substitutes

S1 of the task names six sources: KiCad 2 layers simple, KiCad 4 layers with pours, EasyEDA, Eagle,
Altium, and a board larger than 100×100 mm with pours. Only KiCad's own demo boards were available, so
four entries fill those slots with KiCad stand-ins, and each one says so in its `provenance.json`
(`is_substitute: true`, and `fills` naming the slot). That is not satisfaction of S1 and is not presented
as such: an Eagle export reads differently from a KiCad one, and a corpus that relabelled one as the
other would hide exactly the difference it exists to find.

Each `provenance.json` records the source board, the SHA-256 of that board, and the `kicad-cli` version
that plotted it. `export.sh` strips the creation timestamps and generator comments the plotter embeds,
so a replay lands on the same bytes — which is what makes the corpus a fixture instead of a snapshot of
some afternoon.

## The measurement of 2026-11-13, and what it says

`5 parsed, 49 not parsed, of 54 artefacts`. That is not parity; it is the distance, quantified:

| Artefacts              | State                    | Why                                                                                                                                                                                                                                                   |
| ---------------------- | ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 42 Gerber layers       | 38 refused, 4 timeout    | three constructs stand between this reader and a real board: an aperture macro (`RoundRect`) with a non-zero rotation, an arc `D01` outside a `G36`/`G37` region, and the boolean engine refusing real copper with "the arrangement revisits a piece" |
| 6 drill files          | 2 parsed, 4 refused      | routed slots written as `X…Y…G85X…Y…`, which the Excellon reader does not accept                                                                                                                                                                      |
| 3 Gerber layers parsed | 1 with geometry, 2 empty | `substitute-easyeda/outline` (2 polygons, 16 114.898 739 518 914 mm² of contour area), and two layers whose source file is legitimately empty of material                                                                                             |

Each refused artefact maps to an item the roadmap already names — `RoundRect` and the aperture macros to
E3b, the arc stroke and the region re-entry to E1.4, the arrangement refusal to G0.1/G0.2, the slots to
E1.6 — so the harness did not discover new work: it made the size of the existing work a number that
moves. The six timeouts are the same class of finding and the most expensive one to ignore, because a
kernel that does not terminate on a 234×140 mm board is not a slow kernel, it is a stopped one.

## When a golden moves

A divergence is either progress or a regression, and the diff decides which:

- a layer that was `refused` becomes `parsed` with geometry: progress, and the new numbers are the
  evidence for whatever item of the roadmap made it possible;
- a layer that was `parsed` becomes `refused`, or its area or point count moves: a regression until
  somebody explains why the geometry should be different;
- a `timeout` becomes `parsed`: a fix, and worth naming in the commit message;
- the artefact list changes: the corpus changed, which means `export.sh` ran, which deserves its own
  commit and its own provenance diff.

`error` is the measurer itself failing — a panic, an allocation failure — and it is deliberately not
`refused`: `run.sh` stops on it before comparing or re-pinning (see `guard_errors.py`), and a golden may
never hold it. A crash is not a measurement, so there is nothing for it to match.

`skipped` is different: it is a deliberate "not checked now" record. A plain run carries it through
without measuring or comparing it, so CI and local hooks do not spend time on it — and that carry is
never silent: `compare.py` **fails** the check and names the artefact, because `skipped` matching
`skipped` is not a check. The two ways out are the ones the failure prints: `--update` re-pins it, and
`collect.py --measure-skipped` (the flag `run.sh --update` passes) measures it. `run.sh --update`
measures it, which is the only way one comes back — and that is deliberate, because a skip that is
never re-measured makes a working artefact invisible (task 114 L-cierre). Two rules bound the re-pin:
an artefact that still does not finish inside its own bound stays `skipped` instead of becoming
`timeout` (a bound is not a measurement, and pinning one hid a kernel refusal as slowness for three
tasks), and a `skipped` artefact names its defect in `odd/tasks/122-arrangement-fallback-cost.md`
rather than in the golden, which has no field for a reason and would go stale behind it. No golden
carries a `skipped` today: task 122 T12 pinned the last four `refused`.

The one deliberately degraded gate is the local speedup: `--assume-known-timeouts` (or
`CAMCRAFT_PARITY_SKIP_KNOWN_TIMEOUTS=1`) does not measure artefacts the goldens already pin `timeout`.
It is allowed to exit 0, and it says so on stderr in one line beginning `PARITY GATE DEGRADED`, because
a layer that now terminates stays invisible and the run is not a full check. Its carried entries are
counted as compared by neither half: `collect.py` marks them `measured: false`, `compare.py` does not
count them, and the `(N compared)` in the summary is the number of entries actually compared.

The board set is fixed too. Both `compare.py` and the workspace test enumerate the six slugs E0.5 names
and fail if the corpus holds a different set, so a board directory that disappears is a divergence
instead of a quietly smaller comparison.

`run.sh --update` re-pins all of it. It is never part of a gate: CI runs `run.sh` and fails when the
goldens and the tree disagree.
