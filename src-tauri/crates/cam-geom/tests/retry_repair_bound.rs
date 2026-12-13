//! Task 141 T4: the degree-1 bound the retry repair is gated by, measured on both sides of it.
//!
//! `193ee09` dropped the piece-count gate (`segments.len() <= 6000`) from the retry repair and left
//! `RETRY_REPAIR_MAX_DEGREE1 = 4,096` as the only bound on it (`boolean.rs`, `combine_with_indexed`).
//! The corpus' largest census is **1,624** (`kicad-4l-pours/inner1`), so the number that gates every
//! repair was never exercised at its own boundary: nothing measured what an arrangement just above
//! 4,096 dangling ends does, and the answer that matters is that the repair is **skipped** — promptly,
//! and with the refusal the arrangement always gave — instead of stalling in a `d1²` pairing or
//! composing a wrong image.
//!
//! # The construction
//!
//! One unit is a 10 mm plate and a bar overlapping its top edge by **3 nm**: 6 mm × 3 nm of shared
//! edge, which the arrangement does not cut (the cut veto is `SLIVER_GUARD × numerical_band`, 3 nm at
//! this policy) and whose ends stay as four **degree-1 ends**. The kernel's own census, printed by its
//! `CAMCRAFT_TRACE_FAIL` instrumentation, counts `d1 = 4,100` on the arrangement below — four per unit,
//! with `d3 = d4p = 0`. The unit's first pass refuses with «the arrangement revisits a piece»; the retry's
//! repair pairs those four ends, which are inside one unit and inside the 4 nm pairing window, and the
//! unit composes to one boundary with the plate's area plus the bar's.
//!
//! `n` units far apart are `n` independent copies of that junction, so the census is `d1 = 4n` and the
//! gate is crossed exactly at `n = 1,024` (4,096, the bound itself, which an inclusive bound admits) and
//! at `n = 1,025` (4,100, four above it). That is the whole content of this file: one arrangement at the
//! bound and one just above it differ in one unit, and their answers are opposite. Anything that moves
//! the bound, reopens the piece-count gate, or makes the repair run on an arrangement it was told to
//! skip moves one of the two.
//!
//! Both counts are measured at `TolerancePolicy::uniform(1.0e-6)`, where the bands are readable as
//! themselves: the numerical band is 1 nm, the coincidence band 2 nm, the cut veto 3 nm and the pairing
//! window 4 nm.
//!
//! # What these tests cost
//!
//! The unit is two rectangles and the count in the bound is the point: the repair at the bound pairs
//! 4,096 ends and does the 16.7 M pairwise distances the gate exists to bound, and the arrangement above
//! it refuses without them. Measured in the default (optimised, debug-built) test profile over two runs:
//! **0.49 s to 0.88 s** at the bound and **0.21 s to 0.40 s** above it, so the pair costs under 1.5 s.
//! Both times are printed, never asserted: a machine slower than this one is not a wrong arrangement,
//! and the finding that asked for this test says so.
//!
//! # Why no wall clock is asserted
//!
//! "Not a hang" is proven by the test finishing at all — a repair that stalls never returns and the
//! suite fails on the timeout — and not by a limit this file picks. The number above the bound is also
//! the observation that the skip is what saves the time, which is why it is printed.

use std::time::Instant;

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{Contour, Point2, TolerancePolicy};

/// The retry repair's degree-1 bound: `RETRY_REPAIR_MAX_DEGREE1` in `boolean.rs`.
///
/// It is not public, so it is transcribed here. That is deliberate: the number gates every repair the
/// kernel performs, and a change to it has to move the two counts below with it, in a diff somebody
/// reads.
const RETRY_REPAIR_MAX_DEGREE1: usize = 4096;

/// How many degree-1 ends one unit leaves, as the kernel's census counts them.
const DEGREE1_PER_UNIT: usize = 4;

/// The units whose census is exactly the bound: 1,024 × 4 = 4,096, and an inclusive bound admits it.
const UNITS_AT_THE_BOUND: usize = RETRY_REPAIR_MAX_DEGREE1 / DEGREE1_PER_UNIT;

/// How far one unit's far edge sits from the next unit's near edge, which keeps the units independent:
/// 2 mm, a million times the 2 nm coincidence band and far outside every window either pass uses.
const UNIT_PITCH_MM: f64 = 12.0;

/// The unit's plate, and how far the bar overlaps its top edge.
const PLATE_MM: f64 = 10.0;

/// The overlap that makes the unit a junction: three nanometres, `SLIVER_GUARD × numerical_band`.
const OVERLAP_MM: f64 = 3.0e-6;

/// The bar's footprint on the plate: 2 mm to 8 mm along the top edge, 10 mm tall.
const BAR_INSET_MM: f64 = 2.0;

/// The policy every number in this file is measured at: one nanometre of comparison, the kernel's own
/// resolution, so the bands read as themselves (1 nm weld, 2 nm edge band, 3 nm cut veto, 4 nm pairing).
fn fine() -> TolerancePolicy {
  TolerancePolicy::uniform(1.0e-6)
}

/// A closed, counter-clockwise rectangle, as a region of one boundary.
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

/// One region holding every boundary of `regions`, which is how the units are tiled.
fn gather(regions: Vec<Region>) -> Region {
  Region::new(
    regions
      .into_iter()
      .flat_map(|region| region.boundaries)
      .collect::<Vec<_>>(),
  )
  .expect("the boundaries of disjoint rectangles do not cross")
}

/// `n` units: `n` plates in a row, and `n` bars each overlapping its plate's top edge by 3 nm.
///
/// The second region is the bars and nothing else, so the shared 3 nm strip is what the arrangement has
/// to reconcile and no unit touches another.
fn units(n: usize) -> (Region, Region) {
  let mut plates = Vec::with_capacity(n);
  let mut bars = Vec::with_capacity(n);
  for index in 0..n {
    let x = index as f64 * UNIT_PITCH_MM;
    plates.push(rect(x, 0.0, x + PLATE_MM, PLATE_MM));
    bars.push(rect(
      x + BAR_INSET_MM,
      PLATE_MM - OVERLAP_MM,
      x + PLATE_MM - BAR_INSET_MM,
      PLATE_MM + PLATE_MM,
    ));
  }
  (gather(plates), gather(bars))
}

/// A region's material area: the sum of its boundaries' absolute signed areas.
fn area(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum()
}

/// The refusal every unchainable arrangement answers with, and the one this file asserts is unchanged:
/// an arrangement the repair is skipped on is refused by the walk, not by a new message and not by an
/// image.
const UNCHAINABLE: &str =
  "edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed";

/// The analytic area of one unit's union: the plate plus the bar's footprint above it, the shared 3 nm
/// strip counted once.
fn unit_area_mm2() -> f64 {
  let footprint = PLATE_MM - 2.0 * BAR_INSET_MM;
  PLATE_MM * PLATE_MM + footprint * (PLATE_MM - OVERLAP_MM)
}

#[test]
fn an_arrangement_at_the_degree_bound_is_repaired_and_composes_the_unit_image() {
  // The unit on its own: one boundary, the area the geometry asks for. This is the half the count at
  // the bound repeats, and it is measured here so the tiled area below is compared against the unit
  // and not against a number transcribed from an earlier run.
  let (plates, bars) = units(1);
  let single = match combine(&plates, &bars, BooleanOp::Union, fine()) {
    Ok(Combined::Region { region, .. }) => region,
    Ok(Combined::Empty) => panic!("one unit of a plate and an overlapping bar is not empty"),
    Err(refusal) => panic!("one unit must compose through the repair: {refusal}"),
  };
  assert_eq!(
    single.boundaries.len(),
    1,
    "the plate and its bar compose to one boundary once the repair pairs the four dangling ends"
  );
  let single_area = area(&single);
  let analytic = unit_area_mm2();
  assert!(
    (single_area - analytic).abs() <= 1.0e-6 * analytic.abs(),
    "the unit's area is the plate plus the bar's footprint: {single_area} against {analytic}"
  );

  // `n` units at the census the bound admits: d1 = 4n = 4,096, so the repair runs on all of them.
  let (plates, bars) = units(UNITS_AT_THE_BOUND);
  let started = Instant::now();
  let image = match combine(&plates, &bars, BooleanOp::Union, fine()) {
    Ok(Combined::Region { region, .. }) => region,
    Ok(Combined::Empty) => panic!("{UNITS_AT_THE_BOUND} units of material are not empty"),
    Err(refusal) => panic!(
      "{UNITS_AT_THE_BOUND} units carry d1 = {} — the bound itself, which the gate admits — and must \
       be repaired, not refused: {refusal}",
      UNITS_AT_THE_BOUND * DEGREE1_PER_UNIT
    ),
  };
  let elapsed = started.elapsed();
  println!(
    "d1={} (the bound): repaired in {elapsed:?}",
    UNITS_AT_THE_BOUND * DEGREE1_PER_UNIT
  );

  assert_eq!(
    image.boundaries.len(),
    UNITS_AT_THE_BOUND,
    "every unit composes its own boundary, so the repaired image is {UNITS_AT_THE_BOUND} of them"
  );
  // The image is the unit repeated: not a wrong image, and not one boundary swallowed into another.
  let measured = area(&image);
  let expected = single_area * UNITS_AT_THE_BOUND as f64;
  assert!(
    (measured - expected).abs() <= 1.0e-9 * expected.abs(),
    "{UNITS_AT_THE_BOUND} repaired units are the unit's area repeated: {measured} against {expected}"
  );
}

#[test]
fn an_arrangement_above_the_degree_bound_is_skipped_and_refused_with_the_same_message() {
  // One more unit than the bound admits: d1 = 4,100, so the repair is not allowed to run. The answer is
  // the refusal the arrangement gave before the repair existed and the one it gives on every layer the
  // repair cannot close — never an image built from a junction nobody paired.
  //
  // That the repair **did not run** is not read off the message, which would be the same if it had run
  // and failed: the identical units compose one test over, so a repair that ran here would have paired
  // the same four ends of every unit and composed too. The two arrangements differ by one unit, so the
  // refusal is the repair not having run and nothing else.
  let units_above = UNITS_AT_THE_BOUND + 1;
  let (plates, bars) = units(units_above);
  let started = Instant::now();
  let refusal = match combine(&plates, &bars, BooleanOp::Union, fine()) {
    Err(refusal) => refusal.to_string(),
    Ok(Combined::Region { region, .. }) => panic!(
      "d1 = {} is above the bound, so the repair is skipped and the walk refuses; instead it \
       composed {} boundaries",
      units_above * DEGREE1_PER_UNIT,
      region.boundaries.len()
    ),
    Ok(Combined::Empty) => panic!(
      "d1 = {} is above the bound and the arrangement refuses; it answered with nothing",
      units_above * DEGREE1_PER_UNIT
    ),
  };
  let elapsed = started.elapsed();
  println!(
    "d1={} (four above the bound): refused in {elapsed:?}",
    units_above * DEGREE1_PER_UNIT
  );

  assert_eq!(
    refusal, UNCHAINABLE,
    "skipping the repair leaves the walk's own refusal unchanged, not a new message and not a stall"
  );
}
