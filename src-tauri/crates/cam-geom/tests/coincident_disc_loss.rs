//! Witness: two discs flashed 142 nm apart were composed into two slivers, losing 99.6 % of their copper.
//!
//! A Gerber flash of a `C` aperture is a disc (`cam-gerber` builds it with `primitive::circle`, two
//! half-turn arcs), so two flashes of the same 0.1 mm aperture whose centres are 142 nm apart are two
//! nearly coincident discs. Their union is one boundary carrying `2πr² − lens(d)`, and the floor must
//! carry it. Measured before this file was written, at `TolerancePolicy::standard()`:
//!
//! ```text
//! union:        2 boundaries, 1.419999523e-5 mm² each (total 2.839999046e-5), no refusal
//! intersection: 2 boundaries, 1.419999523e-5 mm² each, no refusal
//! truth:        union 7.868181629e-3, intersection 7.839781639e-3, difference 1.419999523e-5
//! ```
//!
//! That is **99.64 % of the material gone, silently**: `combine` answers `Ok`, the image carries two
//! crescents, and a board would open without its copper and say nothing. Task 123 S3 is the property
//! this file pins: **either the composed area is right or the operation refuses by name** — never a
//! plausible-looking wrong area.
//!
//! # The mechanism, measured
//!
//! The two circles cross at two points, so the arrangement cuts each circle into four arcs and
//! classifies every piece by probing a short distance to each side of it. The first probe steps
//! `max(length · 1e-5, 1 nm)` away and each retry steps 16× farther, so for these 78.5 µm arcs the
//! probes sit at **0.786 nm, 12.6 nm, 201 nm and 3.2 µm**. The discs are 100–142 nm apart, so the
//! 201 nm and 3.2 µm probes **stepped over the other disc's boundary** and answered for its far side:
//! the quarter arc that lies *inside* the other disc was classified `Keep` instead of `Drop`. The sample
//! set was then 2 `Drop` / 2 `Keep`, and the tie-break (`Keep` outranks `Drop`) kept it.
//!
//! Nothing downstream repaired it. `drop_doubled_edges` answers "are these the same edge" with
//! `coincidence_band`, which is `2 · resolution` — **2 nm at every shipped policy** — and the gap is
//! 71 bands wide, so both copies survived. `assemble` then had four ends at each crossing and paired
//! them by tangent angle, which mixed the two copies into **two crescents** instead of pairing each
//! copy with its own continuation. Union and intersection both came back as those crescents;
//! difference happened to be right.
//!
//! # Why the near-miss retry did not see it
//!
//! It is never reached: the arrangement chains closed, so there is no unchainable refusal to retry on,
//! and the near-miss rule rejects a 142 nm miss anyway — `near_miss_fraction` treats every gap within
//! `epsilon` (10 µm at the floor) as already handled, while the weld is the numerical band (1 nm). That
//! is the `(1 nm, 10 µm]` interval task 122 L7 named: this file is the measurement of what lives in it,
//! and the fix closes it at the **probe** (a probe whose way to its sample point crosses a boundary is
//! not an answer about the piece; see `RegionIndex::crossed_between` and `probes_cross_a_boundary` in
//! `boolean.rs`) rather than at the edge band, because the band is a product decision whose widening
//! task 122 measured at 1 383 mm² of copper on `kicad-2l-simple/{top,bottom}`.
//!
//! # The window
//!
//! Swept at the floor, before and after the fix. Below `2.0e-6` mm the pair is inside the coincidence
//! band and the arrangement composes one disc (a band-scale answer: `2 · r · d`, `0.003 %` of the area at
//! `d = 2e-6`). From `2.8e-6` mm up every probe stays on its own side of the other disc and the union is
//! exact — before the fix that held only from `4.0e-4` mm up, and **every distance in between, over two
//! decades, answered with the two crescents**. The one regime the fix does not change is the band edge
//! itself: for `2.0e-6 < d ≲ 2.6e-6` mm the pair is no longer one edge at the coincidence band and no probe
//! can yet be placed clear of the other boundary, so the old answer stands. That is the interval under a
//! decision, and it is recorded with its two sides in `odd/tasks/123`: refusing there is right by S3 and
//! costs `kicad-large-pours/silk-top` — 395 boundaries, `8662.348502` mm² — which is why it was not taken
//! in the same change as the fix.
//!
//! Every policy the kernel ships took the loss in the middle of that window — `uniform(1e-9)`,
//! `uniform(1e-6)`, `uniform(1e-4)` and the `0.01` mm floor — because the probe distance is a fraction
//! of the *piece*, not of the policy, so no tolerance choice could step around it.

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{primitive, Point2, TolerancePolicy};

/// The aperture both discs are flashed with: `0.1` mm diameter, so a `0.05` mm radius.
const RADIUS: f64 = 0.05;

/// The flash offset this file is about, in millimetres: 142 nm.
const FLASH: f64 = 1.42e-4;

/// The relative error the analytic areas are asserted to: the composed area is exact for arcs, so this
/// is the rounding of the `f64` sum and nothing else.
const ROUNDING: f64 = 1.0e-9;

/// The refusal the kernel owes a pair it cannot resolve: the arrangement's own name for it, not a
/// paragraph invented here.
const UNRESOLVABLE: &str = "edit refused: the arrangement is finer than the tolerance can resolve";

/// The floor the corpus is measured at and the kernel ships.
fn floor() -> TolerancePolicy {
  TolerancePolicy::standard()
}

/// One flashed disc, built exactly as `cam-gerber` builds a `C` aperture flash.
fn disc(center: Point2) -> Region {
  Region::new(vec![
    primitive::circle(center, RADIUS).expect("a disc of radius 0.05")
  ])
  .expect("one boundary")
}

/// `first op second` for two flashed discs whose centres are `flash` apart.
///
/// Returns the composed region or the refusal's text: the two outcomes this file distinguishes.
fn compose(
  first_op_second: BooleanOp,
  flash: f64,
  policy: TolerancePolicy,
) -> Result<Region, String> {
  let first = disc(Point2::new(0.0, 0.0));
  let second = disc(Point2::new(flash, 0.0));
  match combine(&first, &second, first_op_second, policy) {
    Ok(Combined::Region { region, .. }) => Ok(region),
    Ok(Combined::Empty) => Err("composed nothing at all".to_string()),
    Err(error) => Err(error.to_string()),
  }
}

/// A region's area as its boundaries' signed contributions, absolute.
fn area(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .flat_map(|boundary| boundary.segments())
    .map(|segment| segment.area_contribution())
    .sum::<f64>()
    .abs()
}

/// The lens two equal discs `flash` apart share, which is their intersection's area.
fn analytic_lens(flash: f64) -> f64 {
  2.0 * RADIUS * RADIUS * (flash / (2.0 * RADIUS)).acos()
    - (flash / 2.0) * (4.0 * RADIUS * RADIUS - flash * flash).sqrt()
}

/// The area of the union of two equal discs `flash` apart, which is `2πr²` minus the lens they share.
fn analytic_union(flash: f64) -> f64 {
  2.0 * std::f64::consts::PI * RADIUS * RADIUS - analytic_lens(flash)
}

/// The area of the crescent one disc keeps when the other is subtracted: a disc minus the lens.
fn analytic_crescent(flash: f64) -> f64 {
  std::f64::consts::PI * RADIUS * RADIUS - analytic_lens(flash)
}

/// One measured outcome, as the failure messages report it.
fn describe(op: BooleanOp, flash: f64, result: &Result<Region, String>) -> String {
  match result {
    Ok(region) => {
      let areas: Vec<String> = region
        .boundaries
        .iter()
        .map(|boundary| {
          format!(
            "{:.9e}",
            area(&Region::new(vec![boundary.clone()]).expect("one boundary"))
          )
        })
        .collect();
      format!(
        "{op:?} at flash {flash:.3e}: {} boundary(ies), areas {areas:?}, total {:.9e}",
        region.boundaries.len(),
        area(region)
      )
    }
    Err(refusal) => format!("{op:?} at flash {flash:.3e}: refused ({refusal})"),
  }
}

/// The property: two flashes 142 nm apart compose **one** boundary carrying the union's material.
///
/// Before the fix this measured two boundaries of `1.419999523e-5` mm² each — the two crescents of the
/// symmetric difference — with no refusal. A wrong area that is a refusal is a different outcome from a
/// wrong area that is silent, so the refusal is reported first and the area asserted second.
#[test]
fn two_flashes_one_hundred_and_forty_two_nanometres_apart_carry_the_union_at_the_floor() {
  let result = compose(BooleanOp::Union, FLASH, floor());
  println!("{}", describe(BooleanOp::Union, FLASH, &result));
  let region = result.unwrap_or_else(|refusal| {
    panic!("the floor must compose this pair or name the refusal it cannot: {refusal}")
  });
  assert!(
    region.boundaries.len() == 1,
    "two nearly coincident discs share one boundary — the union is one disc — and the arrangement \
     composed {}: the material the crescents leave behind is lost without a word",
    region.boundaries.len()
  );
  let composed = area(&region);
  let expected = analytic_union(FLASH);
  assert!(
    (composed - expected).abs() <= ROUNDING * expected,
    "the union carries `2πr² − lens(142 nm)` = {expected} mm², measured {composed}"
  );
}

/// The same pair through the other two set operations, which the same classification decides.
///
/// Intersection was wrong in exactly the same way before the fix — it also answered with the two
/// crescents (`2.839999046e-5` mm²) instead of the lens — while difference happened to be right. Both
/// are asserted here: one as the fix's effect, one as a behaviour that must survive it.
#[test]
fn the_intersection_is_the_lens_and_the_difference_is_the_crescent() {
  let lens = compose(BooleanOp::Intersection, FLASH, floor()).expect("the pair intersects");
  assert_eq!(
    lens.boundaries.len(),
    1,
    "{}",
    describe(BooleanOp::Intersection, FLASH, &Ok(lens.clone()))
  );
  let expected = analytic_lens(FLASH);
  assert!(
    (area(&lens) - expected).abs() <= ROUNDING * expected,
    "the intersection is the lens, {expected} mm², measured {}",
    area(&lens)
  );

  let crescent = compose(BooleanOp::Difference, FLASH, floor()).expect("the pair subtracts");
  assert_eq!(
    crescent.boundaries.len(),
    1,
    "{}",
    describe(BooleanOp::Difference, FLASH, &Ok(crescent.clone()))
  );
  let expected = analytic_crescent(FLASH);
  assert!(
    (area(&crescent) - expected).abs() <= ROUNDING * expected,
    "the difference is one crescent, {expected} mm², measured {}",
    area(&crescent)
  );
}

/// The window in flash distance the loss was measured over: no distance in it may answer with slivers.
///
/// Every distance here was answered with the two crescents before the fix, and every one of them is far
/// enough apart that the closest probe — `max(length · 1e-5, 1 nm)`, so `0.786 nm` for these arcs — stays
/// on its piece's own side. Below `3.98e-6` the pair is inside a few coincidence bands and the answer is
/// the band's own edge; see the module documentation and the numbers in `odd/tasks/123`.
#[test]
fn no_flash_distance_inside_the_measured_window_answers_with_slivers() {
  for flash in [
    3.98e-6, 6.31e-6, 1.0e-5, 2.51e-5, 6.31e-5, 1.0e-4, 1.42e-4, 2.51e-4,
  ] {
    let result = compose(BooleanOp::Union, flash, floor());
    let expected = analytic_union(flash);
    match result {
      Ok(region) => {
        assert_eq!(
          region.boundaries.len(),
          1,
          "{}: the union of two overlapping discs is one boundary",
          describe(BooleanOp::Union, flash, &Ok(region.clone()))
        );
        assert!(
          (area(&region) - expected).abs() <= ROUNDING * expected,
          "{}: the union carries {expected} mm²",
          describe(BooleanOp::Union, flash, &Ok(region.clone()))
        );
      }
      // The other outcome S3 allows, and it has to name the condition rather than answer.
      Err(refusal) => assert_eq!(
        refusal, UNRESOLVABLE,
        "flash {flash:.3e} refuses, and a refusal must name the condition rather than answer with \
         slivers: {refusal}"
      ),
    }
  }

  // The edges of the window, which the fix must not move: below the weld the pair is one disc, and a
  // millimetre apart the arrangement resolves both crossings and composes the union exactly.
  let fused = compose(BooleanOp::Union, 1.0e-6, floor()).expect("the pair welds into one disc");
  assert_eq!(
    fused.boundaries.len(),
    1,
    "{}: a flash pair inside the weld is one disc",
    describe(BooleanOp::Union, 1.0e-6, &Ok(fused.clone()))
  );
  let resolved =
    compose(BooleanOp::Union, 1.0e-3, floor()).expect("the pair resolves into one union");
  assert_eq!(
    resolved.boundaries.len(),
    1,
    "{}",
    describe(BooleanOp::Union, 1.0e-3, &Ok(resolved.clone()))
  );
  let expected = analytic_union(1.0e-3);
  assert!(
    (area(&resolved) - expected).abs() <= ROUNDING * expected,
    "a millimetre apart the union carries {expected} mm², measured {}",
    area(&resolved)
  );
}

/// The policy axis: the loss was not a tolerance choice, so no tolerance choice may bring it back.
///
/// Every shipped policy was measured taking the loss at 142 nm before the fix — the probe distance is a
/// fraction of the *piece*, so `uniform(1e-9)`, `uniform(1e-6)`, `uniform(1e-4)` and the `0.01` mm floor
/// stepped over the other disc's boundary in the same way.
#[test]
fn every_shipped_policy_composes_the_pair_at_one_hundred_and_forty_two_nanometres() {
  for (name, policy) in [
    ("standard", TolerancePolicy::standard()),
    ("uniform(1e-9)", TolerancePolicy::uniform(1.0e-9)),
    ("uniform(1e-6)", TolerancePolicy::uniform(1.0e-6)),
    ("uniform(1e-4)", TolerancePolicy::uniform(1.0e-4)),
  ] {
    let result = compose(BooleanOp::Union, FLASH, policy);
    let region = result.unwrap_or_else(|refusal| {
      panic!("{name}: the policy must compose the pair or name the refusal: {refusal}")
    });
    assert_eq!(
      region.boundaries.len(),
      1,
      "{name}: {}",
      describe(BooleanOp::Union, FLASH, &Ok(region.clone()))
    );
    let expected = analytic_union(FLASH);
    assert!(
      (area(&region) - expected).abs() <= ROUNDING * expected,
      "{name}: the union carries {expected} mm², measured {}",
      area(&region)
    );
  }
}

/// Preserved: the answers the floor already gave, which the probe fix must not disturb.
///
/// Two discs a millimetre apart overlap by a lens the arrangement resolves, and two discs a fifth of a
/// millimetre apart do not meet at all; both were correct before the fix and are asserted as they were.
#[test]
fn the_floor_still_composes_the_pairs_it_composed_before() {
  let overlapping =
    compose(BooleanOp::Union, 1.0e-3, floor()).expect("two discs 1 µm apart compose");
  assert_eq!(overlapping.boundaries.len(), 1);
  let expected = analytic_union(1.0e-3);
  assert!(
    (area(&overlapping) - expected).abs() <= ROUNDING * expected,
    "the overlapping union carries {expected} mm², measured {}",
    area(&overlapping)
  );

  let disjoint = compose(BooleanOp::Union, 0.2, floor()).expect("two discs 0.2 mm apart compose");
  assert_eq!(
    disjoint.boundaries.len(),
    2,
    "two discs that do not touch stay two boundaries"
  );
  let expected = 2.0 * std::f64::consts::PI * RADIUS * RADIUS;
  assert!(
    (area(&disjoint) - expected).abs() <= ROUNDING * expected,
    "two separate discs carry {expected} mm², measured {}",
    area(&disjoint)
  );
}
