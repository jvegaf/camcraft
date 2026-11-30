# Parity harness (E0.4) and the corpus (E0.5)

`fixtures/corpus/` is a fixed set of real fabrication artefacts — six boards, each with `top`,
`bottom`, `mask-top`, `mask-bottom`, `silk-top`, `silk-bottom`, `outline` and `drill` (plus `innerN`
copper for the boards that have it). This directory is the instrument that measures what the tree makes
of them, and that fails when the answer changes.

```bash
scripts/parity/run.sh            # measure the corpus, compare against the goldens, non-zero on divergence
scripts/parity/run.sh --update   # re-pin the goldens to what the tree measures now (review the diff)
scripts/parity/export.sh         # regenerate fixtures/corpus/ from the KiCad demo boards
scripts/parity/export.sh --check # prove the committed corpus is what the plotter produces now
```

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
  `flatten_tolerance_mm` (`0.001`). The other is the policy's comparison tolerance, which
  `Contour::tessellate` hands to `dedup_near` (`crates/cam-geom/src/contour.rs`) as the band it drops
  samples within, and uses again for the closing-point check at the end of a contour. The harness
  builds the flatten policy as `TolerancePolicy::with_default_epsilon(flatten_tolerance_mm)`, so that
  band is `DEFAULT_EPSILON` — `0.01` mm since task 118 — and no golden carries it. `points` is
  therefore **not** a function of the one tolerance the golden records: at a fixed
  `flatten_tolerance_mm = 0.001`, a band of `0.01` mm keeps fewer samples than a band of `0.001` mm.
  That is not hypothetical — it is the move task 118 T3 re-pinned on four artefacts, `points` only,
  with the artefact-by-artefact detail in the doc comment on `IMAGE_TOLERANCE_MM` in
  `crates/cam-geom/tests/parity.rs`.

The comparison is: counts exactly, `contour_area_mm2` with a **relative epsilon of 1e-9**, `status` and
the tolerances exactly. That epsilon is E0.4's and it is relative because the area of a whole layer is a
sum of hundreds of terms — an absolute epsilon would be a different rule for a small board and a large
one.

### What a golden records, and what it does not

`fixtures/corpus/<slug>/parity.json` is one board's golden. It records exactly two header keys:

| key                    | value   | what it pins                                                  |
| ---------------------- | ------- | ------------------------------------------------------------- |
| `flatten_tolerance_mm` | `0.001` | the chord error `points` is flattened at                      |
| `timeout_seconds`      | `30`    | the bound an artefact gets before it is recorded as `timeout` |

and, under `artefacts`, one object per artefact: `status` always;
`polygons`/`contour_area_mm2`/`points` for a Gerber layer; `tools`/`features` for an Excellon file.

It does **not** record:

- **the comparison tolerance the layer's image is evaluated at** — `IMAGE_TOLERANCE_MM = 1e-6`, in
  `measure/src/main.rs` and again, as its own literal, in `crates/cam-geom/tests/parity.rs`. Both sit
  **below** the kernel's floor on purpose; the exception is declared at both constants, and the
  reason is that the corpus was measured there. No field of any golden pins it.
- **the rest of the flatten policy beyond its chord** — the dedup band (which is `DEFAULT_EPSILON`,
  see the `points` bullet above), the computational resolution (`DEFAULT_RESOLUTION`), the arc policy
  (preserved) and simplification (off). Those are code, not fixture.
- **the measurer's build** — except `scripts/parity/measure/Cargo.lock`, which is committed and used
  with `--locked`, so the dependency set is pinned but not written into any golden.
- **`folded`**, the count of boundary pieces the arrangement contracted into their neighbours: measured
  and printed on every run as a diagnostic, and stripped by `run.sh --update`, because a pinned
  number nobody compares goes stale silently.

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
measuring the 24 `parsed` artefacts through an unoptimised kernel took **71.8 s** here
(`cargo test -p cam-geom --test parity`, debug build).

`scripts/parity/measure` is the other half: a standalone cargo project (its own `[workspace]`, path
dependencies on `crates/cam-gerber`, `crates/cam-excellon` and `crates/cam-geom`) that measures **one
artefact per process** so the script can bound it with `timeout(1)`.

The reason is not taste. At the 2026-11-16 pin, 22 layers of the corpus were recorded as `timeout` in
the geometry kernel — they are pinned `skipped` today, so nothing measures them, but un-skipping one is
a one-line fixture change and the cost has to stay out of `cargo test --workspace`. A function call
cannot be interrupted from inside the process while a process can, which is also why a layer that
exceeds the bound is recorded as `status: "timeout"` with a zeroed measurement, and why
`timeout_seconds` is part of every golden.

(Until task 044/W1c landed, the obvious home — dev-dependencies in `crates/cam-geom/Cargo.toml` — was
not available either, that file belonging to another task of the same wave. Its owner has since added
`cam-gerber` and `cam-excellon` there, which is what lets the in-workspace half measure real layers; the
out-of-workspace half stays because of the timeouts above, not because of the file.)

### The invariant: both halves build the same flatten policy

A golden is one measurement compared against another, so it means nothing unless both halves produce
their numbers under the same policy. They do, and the reason is worth stating because it is derived
rather than enforced:

- **image**: `TolerancePolicy::uniform(IMAGE_TOLERANCE_MM)` on both sides — chord = epsilon = `1e-6`,
  resolution `DEFAULT_RESOLUTION`. Same construction, and the literal is written twice (`measure_gerber`
  in `measure/src/main.rs`, `measure_artefact` in `crates/cam-geom/tests/parity.rs`).
- **flatten**: `TolerancePolicy::with_default_epsilon(FLATTEN_TOLERANCE_MM)` in the measurer — chord
  `0.001`, epsilon `DEFAULT_EPSILON` — against
  `TolerancePolicy::standard().with_chord(flatten_tolerance_mm)` in the workspace test — chord taken
  from the golden, epsilon `DEFAULT_EPSILON`.

The two flatten constructions are different spellings of one policy, and they land on the same one
because both take the dedup band from the kernel rather than from a literal of their own:
`with_default_epsilon` sets `epsilon: DEFAULT_EPSILON`, and `standard()` sets
`epsilon: DEFAULT_EPSILON` while `with_chord` replaces only the chord (both `const fn`s in
`crates/cam-geom/src/tolerance.rs`). Both also leave `resolution` at `DEFAULT_RESOLUTION`, arcs
preserved and simplification off.

The agreement is **derived, not enforced**: `IMAGE_TOLERANCE_MM` is written twice with no shared
constant, and nothing fails if somebody edits `standard()`'s epsilon and not
`with_default_epsilon`'s. What catches a split is the cross-check the harness already runs — every
artefact a golden pins as `parsed` is measured again by the in-workspace half and compared field by
field against a golden the measurer wrote, so two different flatten policies show up as a `points`
mismatch there. To check the invariant rather than trust it, read the two constructions named above, or
run `cargo test -p cam-geom --test parity`: it is the same corpus measured by the other half, under the
policy the bullets above describe.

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
changed it again and they were re-pinned a second time. The committed goldens pin **54 artefacts**: 24
are `parsed` today and the other 30 are **`skipped`** — none is `refused` or `timeout`. The skip is
E1.4's budget closure (`957692c`): it turned 29 `timeout` records and one `parsed` one
(`substitute-altium/top`) into "not checked now", so the harness measures what it can and says out loud
what it is not checking. The historical state this history starts from — the 2026-11-16 pin
(`e63d8db`), 17 `parsed`, 15 `refused`, 22 `timeout` — is what the paragraphs below argue, because that
is where the 30 s bound and the E1.7 classification were decided: the bound is still what
`timeout_seconds` records, and the classification is still the rule a re-pin has to apply.

**What the E1.7 re-pin changed, and why it was not a regression.** The diff was classified with the
rules below, and nothing that was already `parsed` moved a single number. Five `outline` layers went
`refused` → `parsed` with real geometry (`kicad-2l-simple` 10.26 mm²/8 polygons, `kicad-4l-pours`
28.52 mm²/7, `kicad-large-pours` 35.82 mm²/1, `substitute-altium` 129.78 mm²/1, `substitute-eagle`
21.28 mm²/21), and four layers went `refused` → `timeout` (`kicad-2l-simple` bottom, mask-bottom and
silk-bottom, `substitute-eagle/bottom`). One cause explains both moves: a Gerber layer that used to be
refused whole over a construct it could not build (an arc whose centre cannot be derived, a region
that is not a valid region) now imports the rest, so the reader accepts the layer (`parsed`) or hands
it to a kernel that does not finish (`timeout`). The cost is honest and visible: four more 30 s bounds.

Those 22 (now pinned `skipped`) are the important line. They are not the layers the reader rejects:
they are layers the reader now _accepts_ and hands to the geometry kernel, which does not finish
evaluating them inside the harness' **30 s bound** (the `timeout_seconds` every golden records, set by
`collect.py`). Thirty, not twenty, and the reason is stability rather than patience: two
`substitute-easyeda` layers (mask-top, mask-bottom) terminate in roughly twenty seconds, so a
twenty-second bound flips them between `parsed` and `timeout` from run to run — the goldens then
disagree with the tree on a measurement nobody changed.
Ten seconds is faster still and loses those two outright. The eighteen that never terminate dominate the
run either way, so the honest saving is not a lower bound but not measuring when a push cannot move the
measurement — a scope step that lived in the `parity` job before it became the migration placeholder it
is today in `.github/workflows/ci.yml`, and that returns with the measurement. Before those waves the
same artefacts were `refused` — cheaply and instantly — so the pin moved from "the reader says no" to
"the kernel does not finish", and `timeout` is the harness recording that honestly instead of hanging
CI. Their measurement is zeroed and the status is compared, so the day one of them finishes, the
divergence says so in a single line.

Two consequences worth keeping in view:

- **A `timeout` in a golden is a performance debt, not a pass.** It is tracked here rather than hidden:
  the corpus cannot measure those layers' geometry until the kernel terminates on them.
- **The measurer is compiled by no gate.** It lives outside the workspace (navigation above), so
  `cargo clippy`/`cargo test --workspace` never touched it; a tolerance type change (`f64` →
  `TolerancePolicy`) compiled fine locally and failed only in the CI `parity` job. It used to be built
  by `scripts/check.sh`, and that step was dropped when the gate moved to the root `justfile`
  (`63bf811`); neither `just check` nor `scripts/check.sh` builds it today, and the CI `parity` job is
  the migration placeholder in `.github/workflows/ci.yml`, which only prints a message. The one build is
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

`skipped` is different: it is a deliberate "not checked now" record. An artefact pinned `skipped` is
carried through without being measured or compared, so CI and local hooks do not spend time on it. It
records a budget-closure or deferral decision, not a measurement. Changing one back to `timeout` or
`parsed` is the moment it is checked again.

The board set is fixed too. Both `compare.py` and the workspace test enumerate the six slugs E0.5 names
and fail if the corpus holds a different set, so a board directory that disappears is a divergence
instead of a quietly smaller comparison.

`run.sh --update` re-pins all of it. It is never part of a gate: CI runs `run.sh` and fails when the
goldens and the tree disagree.
