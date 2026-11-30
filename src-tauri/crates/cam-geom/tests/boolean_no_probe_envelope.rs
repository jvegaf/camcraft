//! Task 120 L9: what a piece no probe can be placed beside is allowed to do.
//!
//! `af3de1e` turned "no probe fits beside this piece" from a refusal into a decision: `decide_indexed`
//! answers `Ok(None)` and `combine_with_indexed` contributes the piece as it arrived, letting the rules
//! downstream decide. That is what makes `kicad-2l-simple/top.gbr` import at the shipped policy at all
//! (`top_sliver_window.rs`). The independent verifier of task 120 then measured two cases of its own and
//! reported that the contract "contribute the piece unchanged" is weaker than the spec claims: the
//! downstream does not always refuse.
//!
//! # What is measured here
//!
//! Every case is two axis-aligned rectangles at `TolerancePolicy::uniform(1.0e-6)`, so each runs in
//! milliseconds and none of them needs the corpus. At that policy the arrangement's own numbers are
//! `numerical_band = 1.0e-6` mm (1 nm), the welding distance `coincidence_band = 2 nm`, the cut veto of
//! `interior_fraction` `SLIVER_GUARD = 3 nm`, and the degree-1 repair window `JOIN_LIMIT = 4 nm`.
//!
//! ## The union case the verifier reported
//!
//! `A = 1 µm × 1 µm` at the origin and `B = 1000 nm × 20 nm` starting 0.5 nm to its right. The verifier
//! read this as "a 20 nm piece with no probe fits, longer than the weld, not covered, bridging a 0.5 nm
//! gap". Measured, that is not what happens: the far probe of the 20 nm piece (`4.096e-6` mm, the fourth
//! rung of the ladder) escapes the 1 nm band and lands inside `B`, so the piece *is* classified — as
//! `Drop`, which is the right answer for a union: on both sides of it there is material. The union of
//! the two rectangles at that distance *is* one region, because 0.5 nm is half the band: the band has
//! already decided that these are one edge. The control confirms the threshold is the band and not the
//! missing probe: the same geometry with a 1.5 nm gap gives **two** boundaries, and with a 1 nm gap
//! **one**.
//!
//! ## The intersection case the verifier reported: silent material loss, and not this code path
//!
//! `A = 1 µm × 1 µm` and `B = 1000 nm × 1 µm` overlapping along 3 nm. The correct answer is a strip
//! `3 nm × 1 µm = 3e-9 mm²`; the arrangement returns a closed contour of half that area, and at smaller
//! overlaps it returns nothing at all:
//!
//! | overlap | before | after | correct |
//! | ------- | ------ | ----- | ------- |
//! | 0.5 nm  | empty  | empty | 5e-10   |
//! | 1 nm    | empty  | empty | 1e-9    |
//! | 1.5 nm  | empty  | empty | 1.5e-9  |
//! | 2 nm    | a zero-area contour | a zero-area contour | 2e-9 |
//! | 2.5 nm  | a zero-area contour | a zero-area contour | 2.5e-9 |
//! | 3 nm    | half the strip | **refused** | 3e-9 |
//! | 3.5 nm  | correct | correct | 3.5e-9 |
//! | 4 nm and up | correct | correct | — |
//!
//! The threshold is `SLIVER_GUARD × numerical_band = 3 nm`, and it is **not** the no-probe path: the
//! same loss reproduces with the rectangles' corners offset so that no piece can lie on another
//! boundary, and at 2 nm the arrangement contains no unclassifiable piece at all. The mechanism is
//! `interior_fraction`: a cut that would leave a piece shorter than three welding bands is *not made*,
//! so the strip's two short edges are never split out of `A`'s top and bottom edges; the strip's two
//! long edges are then left with their ends 2–3 nm apart, and the retry repair (`JOIN_LIMIT`, 4 nm)
//! pairs those degree-1 ends and moves each to the midpoint, so the walk closes over a gap three times
//! the welding distance. Making the strip appear — or refusing every overlap it cannot represent —
//! needs `SLIVER_GUARD` or `JOIN_LIMIT` moved, which task 120 forbids; see the log of
//! `odd/tasks/120-bottom-layers-refused.md`. What the envelope in this file does is refuse the overlap
//! the *no-probe* path is responsible for, and the table above keeps the rest visible instead of
//! papering over it.
//!
//! ## What is enforced here
//!
//! The invariant this file pins is the one the verifier asked for: **a piece that no probe can classify
//! may be folded, or contributed as an edge the arrangement already carries, but it may never turn a
//! resolvable overlap into a silently smaller answer.**
//! [`a_resolvable_piece_nobody_can_classify_is_never_silently_wrong`] and
//! [`the_three_nanometre_overlap_refuses_instead_of_losing_the_strip`] fail before the envelope in
//! `combine_with_indexed` and pass after it.

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{Contour, Point2, TolerancePolicy};

/// The tolerance the verifier's cases use: one nanometre of comparison, the kernel's resolution.
fn fine() -> TolerancePolicy {
  TolerancePolicy::uniform(1.0e-6)
}

/// A closed, counter-clockwise rectangle.
fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
  let contour = Contour::from_points(
    &[
      Point2::new(x0, y0),
      Point2::new(x1, y0),
      Point2::new(x1, y1),
      Point2::new(x0, y1),
    ],
    true,
  )
  .expect("a rectangle is a contour");
  Region::new(vec![contour]).expect("a rectangle is one boundary")
}

/// The region's material area: the boundaries' signed contributions, since the walk orients every
/// survivor with material on its left.
fn area(region: &Region) -> f64 {
  let signed: f64 = region
    .boundaries
    .iter()
    .flat_map(|boundary| boundary.segments().into_iter())
    .map(|segment| segment.area_contribution())
    .sum();
  signed.abs()
}

/// How many boundaries the result has and how much material it encloses.
///
/// `Err` is a refusal, `Ok(None)` an empty result, `Ok(Some(..))` a region.
fn outcome(a: &Region, b: &Region, op: BooleanOp) -> Result<Option<(usize, f64)>, String> {
  match combine(a, b, op, fine()) {
    Ok(Combined::Empty) => Ok(None),
    Ok(Combined::Region { region, .. }) => Ok(Some((region.boundaries.len(), area(&region)))),
    Err(error) => Err(error.to_string()),
  }
}

fn assert_area_close(actual: f64, expected: f64, what: &str) {
  let scale = actual.abs().max(expected.abs()).max(1.0e-12);
  assert!(
    (actual - expected).abs() <= 2.0e-2 * scale,
    "{what}: area {actual:e}, expected {expected:e}"
  );
}

/// The verifier's union case: one micrometre square, and a 20 nm tall bar 0.5 nm to its right.
///
/// The result is one closed boundary covering both, because 0.5 nm is half the numerical band and the
/// band has already declared the two edges one. Measured, the 20 nm piece of `A`'s right edge is
/// classified `Drop` (a far probe escapes the band and lands inside `B`); the merge is the band's
/// decision and not a missing probe. The controls below move the gap across the band: 1 nm still one
/// boundary, 1.5 nm two.
#[test]
fn the_half_nanometre_gap_union_is_one_boundary_and_the_band_decides_that() {
  let a = rect(0.0, 0.0, 0.001, 0.001);
  let expected = 1.0e-6 + 1.0e-3 * 2.0e-5;

  let half_nanometre = rect(0.0010005, 0.00049, 0.002, 0.00051);
  let joined = outcome(&a, &half_nanometre, BooleanOp::Union).expect("0.5 nm is inside the band");
  let (boundaries, joined_area) = joined.expect("the union has material");
  assert_eq!(
    boundaries, 1,
    "0.5 nm apart is one edge at a 1 nm band, so one boundary"
  );
  assert_area_close(joined_area, expected, "0.5 nm gap union");

  let one_nanometre = rect(0.001001, 0.00049, 0.002, 0.00051);
  let (one_nm_boundaries, one_nm_area) = outcome(&a, &one_nanometre, BooleanOp::Union)
    .expect("1 nm is inside the band")
    .expect("the union has material");
  assert_eq!(
    one_nm_boundaries, 1,
    "a gap of exactly one band is still one edge"
  );
  assert_area_close(one_nm_area, expected, "1 nm gap union");

  let wider = rect(0.0010015, 0.00049, 0.002, 0.00051);
  let (wider_boundaries, wider_area) = outcome(&a, &wider, BooleanOp::Union)
    .expect("1.5 nm apart composes")
    .expect("the union has material");
  assert_eq!(
    wider_boundaries, 2,
    "one and a half bands apart is two edges, so two boundaries"
  );
  assert_area_close(wider_area, expected, "1.5 nm gap union");
}

/// The verifier's intersection case: a resolvable 3 nm overlap used to come back with half the strip and
/// no message, and now refuses.
///
/// It is the overlap whose strip edge is a piece **no probe can classify and nothing carries**: the
/// 3 nm short edges lie within the band of the neighbouring boundary along their whole length, they are
/// longer than the welding distance so the contraction will not fold them, and the copy that would have
/// owned the edge was classified away as interior. Contributing that piece left the walk to close the
/// arrangement through the degree-1 repair, which paired ends 3 nm apart — a junction the arrangement
/// had said was resolvable. The refusal is the same layer-level answer the corpus already carries for
/// this condition, and it names the condition instead of returning `1.5e-9` instead of `3e-9`.
#[test]
fn the_three_nanometre_overlap_refuses_instead_of_losing_the_strip() {
  let a = rect(0.0, 0.0, 0.001, 0.001);
  let b = rect(0.001 - 3.0e-6, 0.0, 0.002, 0.001);
  let refusal = match outcome(&a, &b, BooleanOp::Intersection) {
    Err(refusal) => refusal,
    Ok(Some((_, observed))) => {
      panic!("answered {observed:e} mm² where the strip is 3e-9 mm² instead of refusing")
    }
    Ok(None) => panic!("answered with nothing instead of refusing: the strip is 3e-9 mm²"),
  };
  assert_eq!(
    refusal, "edit refused: the arrangement is finer than the tolerance can resolve",
    "the refusal names the condition it is about"
  );
}

/// The invariant: a piece nobody can classify is never allowed to make a resolvable answer silently
/// wrong. Either the arrangement refuses, or it answers with the strip it can see.
#[test]
fn a_resolvable_piece_nobody_can_classify_is_never_silently_wrong() {
  let a = rect(0.0, 0.0, 0.001, 0.001);
  let strip = 3.0e-6 * 1.0e-3;
  let b = rect(0.001 - 3.0e-6, 0.0, 0.002, 0.001);
  match outcome(&a, &b, BooleanOp::Intersection) {
    Err(_refusal) => {}
    Ok(Some((_, observed))) => assert_area_close(observed, strip, "3 nm overlap"),
    Ok(None) => panic!("answered with nothing instead of refusing: the strip is {strip:e} mm²"),
  }
}

/// The same overlap one band wider, where the cut veto does not bite: the strip is there, correctly.
///
/// This is what keeps the refusal above from being read as "the arrangement cannot intersect two
/// rectangles" — one nanometre of extra overlap and half a nanometre of extra height would be wrong.
#[test]
fn the_same_overlap_above_the_cut_veto_is_the_strip_the_arrangement_can_see() {
  let a = rect(0.0, 0.0, 0.001, 0.001);
  for overlap_nm in [3.5, 4.0, 10.0, 100.0] {
    let width = overlap_nm * 1.0e-6;
    let b = rect(0.001 - width, 0.0, 0.002, 0.001);
    let (boundaries, observed) = outcome(&a, &b, BooleanOp::Intersection)
      .expect("a resolvable overlap composes")
      .expect("a resolvable overlap has material");
    assert_eq!(boundaries, 1, "{overlap_nm} nm overlap is one strip");
    assert_area_close(
      observed,
      width * 1.0e-3,
      &format!("{overlap_nm} nm overlap"),
    );
  }
}

/// A piece no probe can classify whose edge another surviving piece already carries is contributed as
/// usual: the arrangement owns that edge, so the tile is not refused and nothing is invented.
///
/// The two regions overlap by 3 nm here, so the strip's short edges are contributed twice — once by
/// each region — and the copies lie exactly on each other. Measured, both are unclassifiable, and the
/// union composes to the correct 2e-6 mm².
#[test]
fn a_piece_nobody_can_classify_that_another_boundary_carries_is_still_contributed() {
  let a = rect(0.0, 0.0, 0.001, 0.001);
  for overlap_nm in [3.0, 4.0, 10.0] {
    let width = overlap_nm * 1.0e-6;
    let b = rect(0.001 - width, 0.0, 0.002, 0.001);
    let (boundaries, observed) = outcome(&a, &b, BooleanOp::Union)
      .expect("a carried edge is not a reason to refuse the tile")
      .expect("the union has material");
    assert_eq!(
      boundaries, 1,
      "{overlap_nm} nm overlap union is one boundary"
    );
    assert_area_close(observed, 2.0e-6, &format!("{overlap_nm} nm overlap union"));
  }
}

/// The range of unclassifiable pieces, and what each one is allowed to cost.
///
/// A piece shorter than the welding distance has no representable length and folds; a piece of a few
/// bands that the arrangement cannot classify either refuses or answers correctly; a piece of many
/// bands in the same place is classified by a far probe and the result is right. The heights below are
/// the ones that separate the three behaviours.
#[test]
fn the_range_of_unclassifiable_pieces_folds_refuses_or_answers_correctly() {
  let a = rect(0.0, 0.0, 0.001, 0.001);
  for height_nm in [2.0, 3.0, 4.0, 6.0] {
    let half = height_nm * 1.0e-6 / 2.0;
    let b = rect(0.0010005, 0.0005 - half, 0.002, 0.0005 + half);
    match outcome(&a, &b, BooleanOp::Union) {
      // A piece of a few bands in a sub-band gap is the one case where the arrangement has no answer:
      // it refuses, loudly, and that is admissible.
      Err(_refusal) => {}
      Ok(Some((boundaries, observed))) => {
        assert_eq!(boundaries, 1, "{height_nm} nm bar: one boundary");
        assert_area_close(
          observed,
          1.0e-6 + 1.0e-3 * height_nm * 1.0e-6,
          &format!("{height_nm} nm bar union"),
        );
      }
      Ok(None) => panic!("{height_nm} nm bar: answered with nothing"),
    }
  }
  // Many bands: the far probe escapes the band, the piece is classified, the gap is still sub-band,
  // and the union is one boundary with the right area.
  for height_nm in [20.0, 100.0] {
    let half = height_nm * 1.0e-6 / 2.0;
    let b = rect(0.0010005, 0.0005 - half, 0.002, 0.0005 + half);
    let (boundaries, observed) = outcome(&a, &b, BooleanOp::Union)
      .expect("a resolvable piece is classified")
      .expect("the union has material");
    assert_eq!(boundaries, 1, "{height_nm} nm bar: one boundary");
    assert_area_close(
      observed,
      1.0e-6 + 1.0e-3 * height_nm * 1.0e-6,
      &format!("{height_nm} nm bar union"),
    );
  }
}
