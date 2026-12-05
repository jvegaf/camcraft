//! The two refusals the reader answers *below* the floor, reproduced where they cost seconds.
//!
//! Task [118](../../../../../odd/tasks/118-arrangement-closure.md) L25 recorded two measured facts and
//! claimed no unit for them: `substitute-eagle/outline.gbr` is refused at a comparison tolerance at or
//! below about `4.68e-6` mm (L24, `command 109`, the batch refusing the merge of commands 67 and 99),
//! and `kicad-2l-simple/top.gbr` loses a stroke at `1e-6` (L9, `command 704`, aperture 28, "a stroke
//! could not be assembled"). The owner's decision reverted that row — the two facts are owed now — so
//! this file is the fast reproduction both of them need, and the record of what the reproduction
//! found: **one decision, asked in two places, and both of its sizes are corpus-visible**.
//!
//! # What is reproduced
//!
//! * `substitute-eagle/outline.gbr` is 118 commands and 40 ms, so it is measured whole.
//! * `kicad-2l-simple/top.gbr` is not: the refusal is at command 704 and the layer is 4 921 commands, so
//!   the case is its first 705 commands — a prefix of the layer with its apertures intact, the same
//!   slicing task 118 L5 used for command 313. The slice is 0.5 s, and the reader stops at the first
//!   stroke it cannot assemble, so the four thousand commands behind it are the only thing the slice
//!   drops.
//!
//! Both are run at `TolerancePolicy::standard().with_epsilon(1e-6)` — the policy the product builds,
//! with its comparison tolerance turned down to the kernel's own resolution — and against `standard()`
//! itself, which is the floor.
//!
//! # The decision that drops the piece
//!
//! `boolean.rs:727` (`let sliver = numerical.epsilon * SLIVER_GUARD`, with `SLIVER_GUARD = 3.0` at
//! `boolean.rs:119`) vetoes any cut that would leave a piece of three resolutions or less. Both facts
//! are that veto:
//!
//! * **`top.gbr` command 704** is a stroke of length `7.52e-4` mm with a `0.2` mm circular aperture,
//!   drawn onto an accumulated image whose two sides are already there, `2.827560e-6` mm from the
//!   stroke's own. The cut that would split the stroke's top edge at the image's top-corner vertices is
//!   vetoed — it leaves `2.827560e-6` mm, under the guard's `3e-6` mm — so the coincident-overlap split
//!   never happens, the longer copy of that edge is classified `Drop` as interior, `2.827560e-6` mm of
//!   copper is erased at each top corner, and the two side pieces are left that far short of the
//!   junction they belong to. Measured with the guard at one resolution: the two cuts appear, degree-1
//!   falls to zero, and the harness stops losing the stroke's *edges* and starts answering the second
//!   question below.
//! * **`outline.gbr` at `1e-6`** is the same veto at another cut. With `SLIVER_GUARD = 1.0` and nothing
//!   else changed, this whole file composes at `1e-6` — 2 boundaries, `13410.7119` mm², the floor's
//!   own answer — in 30 ms. With the guard at three resolutions it is refused with exactly two
//!   degree-1 ends left, `4.700000e-6` mm apart at `(104.263553,-50.77)` and `(104.263548300,-50.77)`;
//!   the retry repair's window (`boolean.rs:2807`, `max(epsilon, 4 * numerical)` = `4e-6` mm at
//!   `epsilon = 1e-6`) misses that pair by `0.7e-6` mm, which is the cliff L24 measured at `4.68e-6`.
//!   **Every one of those numbers is a nanometre**: `1e-6` mm is `1` nm, so the resolution is `1` nm,
//!   the guard is `3` nm and the two gaps are `2.83` nm and `4.7` nm. The comments in `boolean.rs` call
//!   `1e-6` mm "one micrometre", which is the three-decade error `tolerance.rs:84` already records for
//!   the old `DEFAULT_EPSILON`; the sizes here are quoted in mm and in nm and never in µm.
//!   So the cliff is not the join window's own defect: the join window is where a vetoed cut becomes
//!   visible once the caller's comparison tolerance falls below the gap the cut would have closed.
//!
//! A third decision sits underneath the first and is why the floor *looks* clean:
//! `cam-gerber/src/lib.rs:1956` (`if length > tolerance.epsilon`) drops the body of any stroke shorter
//! than the comparison tolerance. Command 704's stroke is `7.52e-4` mm long against a floor of `0.01`,
//! so at the floor its body is never built — the two caps alone are unioned — and with the body forced
//! present the floor refuses command 704 with the same message as `1e-6` — measured, by asking
//! `capsule` to build the body whenever the stroke has a length at all. That guard is not a fine
//! tolerance defect; it is the reader erasing the body of every stroke shorter than the caller's
//! comparison tolerance, at every tolerance.
//!
//! # Why these two are `#[ignore]`d
//!
//! Both fixes are corpus-visible and neither is this unit's to make (task 118 S4 forbids moving a
//! tolerance to make a case pass, and the owner's limits forbid moving a golden):
//!
//! * `SLIVER_GUARD` three resolutions to one — the outline's fix — moves the corpus. Measured with
//!   `./scripts/parity/run.sh --assume-known-timeouts`: `kicad-2l-simple/top` goes from `folded` 0 to
//!   **85** (`482.1968717340907` → `482.1968719766621` mm²) and `bottom` from 0 to **88**
//!   (`901.4134638034379` → `901.4134637868395` mm²): five divergences. The lower guard lets cuts create
//!   pieces of one to three resolutions, and the contraction folds them, which is real geometry the
//!   guard was keeping whole.
//! * `COINCIDENCE_BAND` two resolutions to three — what `top` needs on top of that, because at one
//!   resolution the accumulated image's side and the stroke's side are still two edges at `2.8276e-6`
//!   mm apart — moves it much more: with the guard also at one, both files compose at *both*
//!   tolerances (138 boundaries, 0 skipped), and the corpus answers with fifteen divergences:
//!   `kicad-2l-simple/top` loses `482.1968717340907` mm² and `bottom` is refused at command 5100 with
//!   "a surviving piece begins and ends at the same point", losing `901.4134638034379` mm². That is
//!   task 122's refutation of the band at three, measured again on this tree.
//!
//! So the two facts are reproduced and named, and closing them is a corpus-visible decision above this
//! unit. The green tests beside the witnesses pin the half that must not move while that decision is
//! taken: at the floor both artefacts still compose, and `top`'s slice still composes with the whole
//! stroke.

use std::path::Path;

use cam_geom::TolerancePolicy;

/// The first command of `top.gbr` after the one whose stroke cannot be assembled.
const TOP_SLICE: usize = 705;

/// The comparison tolerance the product does not ship and the kernel still has to answer.
///
/// `1e-6` mm, the kernel's own computational resolution, so this is the expression of "compare as finely
/// as the arithmetic goes". It is the value the two facts were measured at (task 118 L9, L24) and it is
/// the value both fixes are judged at; `TolerancePolicy::standard().with_epsilon` is used rather than
/// `uniform` so the chord stays the shipped one, which L24 measured to be irrelevant to the refusal.
const STRICT_EPSILON: f64 = 1.0e-6;

/// How far two images' material may differ before they are two different answers, in square millimetres.
///
/// One square micrometre of material (`1e-9` mm²): the same bound `arrangement_closure.rs` uses, and far
/// tighter than any stroke or boundary piece this corpus carries, so it cannot hide a dropped piece.
const AREA_TOLERANCE_MM2: f64 = 1.0e-9;

fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn strict() -> TolerancePolicy {
  TolerancePolicy::standard().with_epsilon(STRICT_EPSILON)
}

fn floor() -> TolerancePolicy {
  TolerancePolicy::standard()
}

fn area(region: &cam_geom::region::Region) -> f64 {
  region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum()
}

/// The first `count` commands of a layer, with its apertures and macros intact.
fn slice(gerber: &cam_gerber::Gerber, count: usize) -> cam_gerber::Gerber {
  assert!(
    gerber.commands.len() > count,
    "the slice is a prefix of the layer, not the layer: {} commands",
    gerber.commands.len()
  );
  let mut sliced = gerber.clone();
  sliced.commands.truncate(count);
  sliced
}

#[test]
fn the_floor_composes_both_artefacts() {
  // PRESERVE. The floor is the answer the corpus pins, and the two witnesses below may not change it:
  // this is the tree's answer at `standard()` for the same two files, asserted so a fix for the strict
  // tolerance cannot arrive by making the floor refuse.
  let outline =
    cam_gerber::parse(&corpus("substitute-eagle/outline.gbr")).expect("the layer parses");
  let (outline_region, skipped) = outline
    .image_reporting(floor())
    .expect("the floor composes substitute-eagle/outline");
  assert!(skipped.is_empty(), "nothing of the outline is skipped");
  assert_eq!(
    outline_region.boundaries.len(),
    2,
    "the outline is two boundaries"
  );
  assert!(
    (area(&outline_region) - 13410.711935235562).abs() <= 1.0e-6,
    "the outline's material is the corpus' own: {}",
    area(&outline_region)
  );

  let top = cam_gerber::parse(&corpus("kicad-2l-simple/top.gbr")).expect("the layer parses");
  let (top_region, skipped) = slice(&top, TOP_SLICE)
    .image_reporting(floor())
    .expect("the floor composes the slice of top");
  assert!(
    skipped.is_empty(),
    "the floor assembles every stroke of the slice: {skipped:#?}"
  );
  assert_eq!(
    top_region.boundaries.len(),
    138,
    "the slice of top is 138 boundaries at the floor"
  );
}

#[test]
#[ignore = "task 118 L26: closing this is a corpus-visible decision on SLIVER_GUARD, above the unit"]
fn the_strict_tolerance_loses_the_stroke_at_command_704() {
  // Task 118 L9's fact, sliced to 0.5 s: at `1e-6` the reader answers
  //   `a draw with aperture 28 at command 704: command 704: a stroke could not be assembled: edit
  //    refused: the arrangement revisits a piece, so its pieces cannot be chained closed`
  // and the slice carries 137 boundaries instead of 138. The decision is `boolean.rs:727`: the sliver
  // guard is three resolutions (3 nm) and the cut that would split the stroke's top edge at the
  // accumulated image's corner is 2.827560e-6 mm (2.83 nm) from that edge's end.
  let gerber = cam_gerber::parse(&corpus("kicad-2l-simple/top.gbr")).expect("the layer parses");
  let (region, skipped) = slice(&gerber, TOP_SLICE)
    .image_reporting(strict())
    .expect("the strict tolerance assembles the slice's strokes");
  assert!(
    skipped.is_empty(),
    "no stroke of the slice may be lost: {skipped:#?}"
  );
  assert_eq!(region.boundaries.len(), 138, "the slice is 138 boundaries");
  let reference = slice(&gerber, TOP_SLICE)
    .image_reporting(floor())
    .expect("the floor composes the slice");
  assert!(
    (area(&region) - area(&reference.0)).abs() <= AREA_TOLERANCE_MM2,
    "the strict tolerance may not move the slice's material: {} against {}",
    area(&region),
    area(&reference.0)
  );
}

#[test]
#[ignore = "task 118 L26: closing this is a corpus-visible decision on SLIVER_GUARD and COINCIDENCE_BAND, above the unit"]
fn the_strict_tolerance_composes_substitute_eagles_outline() {
  // Task 118 L24's fact, at 40 ms: at `1e-6` the file answers
  //   `command 109: polarity could not be applied: edit refused: the arrangement revisits a piece, so
  //    its pieces cannot be chained closed; the batch refused the merge of commands 67 and 99`
  // and composes from `4.7e-6` upwards, which is exactly the gap its two degree-1 ends are left with.
  // The decision is the same `boolean.rs:727`; the cliff is `boolean.rs:2807`'s window becoming wide
  // enough to repair what the veto left.
  let gerber =
    cam_gerber::parse(&corpus("substitute-eagle/outline.gbr")).expect("the layer parses");
  let (region, skipped) = gerber
    .image_reporting(strict())
    .expect("the strict tolerance composes the outline");
  assert!(skipped.is_empty(), "nothing of the outline is skipped");
  let reference = gerber
    .image_reporting(floor())
    .expect("the floor composes the outline");
  assert_eq!(
    region.boundaries.len(),
    reference.0.boundaries.len(),
    "the strict tolerance composes the outline's boundaries"
  );
  assert!(
    (area(&region) - area(&reference.0)).abs() <= AREA_TOLERANCE_MM2,
    "the strict tolerance may not move the outline's material: {} against {}",
    area(&region),
    area(&reference.0)
  );
}
