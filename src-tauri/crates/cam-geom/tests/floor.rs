//! The kernel at the tolerance floor: what one hundredth of a millimetre must not do.
//!
//! These are the two rules that turned a comparison tolerance into a minimum feature size — the
//! coincidence band that decides which of two boundaries owns an edge, and the sliver guard that decides
//! whether a crossing becomes a vertex — asked at the floor (`uniform(0.01)`) and against an analytic
//! answer rather than against a shape built to pass.
//!
//! Both were `epsilon`-scaled until task 118 T2, and both are the arrangement's computational resolution
//! now: 2 µm and 3 µm, which is below the finest feature this kernel has ever had to keep apart
//! (`4.7e-5` mm, task 115) and therefore no longer a feature size at all. The corpus witnesses of the
//! full refusal are in `arrangement_closure.rs`; these are the minimal cases, fast enough to run on
//! every edit.

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{Contour, Point2, Segment, TolerancePolicy};

/// The floor: one hundredth of a millimetre of comparison, the kernel's resolution.
const FLOOR: TolerancePolicy = TolerancePolicy::uniform(0.01);

/// The area a measurement may differ from the analytic answer by, in square millimetres.
///
/// One `epsilon` of the floor, which is the bound task 118 sets for material: a layer may not move by
/// more than the comparison tolerance.
const AREA_TOLERANCE: f64 = 0.01;

fn polygon(points: &[Point2]) -> Region {
  let contour = Contour::from_points(points, true).expect("a closed contour");
  Region::new(vec![contour]).expect("one boundary")
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
  polygon(&[
    Point2::new(x0, y0),
    Point2::new(x1, y0),
    Point2::new(x1, y1),
    Point2::new(x0, y1),
  ])
}

fn area(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .flat_map(|boundary| boundary.segments())
    .map(|segment: Segment| segment.area_contribution())
    .sum::<f64>()
    .abs()
}

fn union_area(a: &Region, b: &Region, tolerance: TolerancePolicy) -> f64 {
  match combine(a, b, BooleanOp::Union, tolerance) {
    Ok(Combined::Empty) => 0.0,
    Ok(Combined::Region { region, .. }) => area(&region),
    Err(error) => panic!("the union was refused: {error}"),
  }
}

/// A comb of `TEETH` fingers, each `TOOTH_WIDTH` wide and `TOOTH_LENGTH` tall, on a `BASE_HEIGHT`
/// base. The width is the copper this corpus is made of — a KiCad copper feature is 12–150 µm — and it
/// is far narrower than the comparison tolerance of the floor.
const TEETH: usize = 200;
const TOOTH_WIDTH: f64 = 0.02;
const TOOTH_LENGTH: f64 = 2.0;
const BASE_HEIGHT: f64 = 0.5;
const PITCH: f64 = 0.52;

fn comb_width() -> f64 {
  TEETH as f64 * PITCH
}

fn comb_area() -> f64 {
  comb_width() * BASE_HEIGHT + TEETH as f64 * TOOTH_WIDTH * TOOTH_LENGTH
}

fn comb() -> Region {
  let top = BASE_HEIGHT + TOOTH_LENGTH;
  let mut points = vec![
    Point2::new(0.0, 0.0),
    Point2::new(comb_width(), 0.0),
    Point2::new(comb_width(), BASE_HEIGHT),
  ];
  for tooth in (0..TEETH).rev() {
    let left = tooth as f64 * PITCH;
    let right = left + TOOTH_WIDTH;
    points.push(Point2::new(right, BASE_HEIGHT));
    points.push(Point2::new(right, top));
    points.push(Point2::new(left, top));
    points.push(Point2::new(left, BASE_HEIGHT));
  }
  polygon(&points)
}

#[test]
fn the_coincidence_band_does_not_swallow_copper_the_floor_calls_narrow() {
  // The teeth are 0.02 mm wide, which is exactly the `COINCIDENCE_BAND` the arrangement used to take
  // from the comparison tolerance: scaled from `epsilon` the band called each tooth's two sides one edge
  // and dropped it as a doubled edge, so a pour made of 20 µm copper lost its whole top-to-tip area
  // (task 117 L17 measured 61 % of a layer gone). The band is two resolutions now — two micrometres —
  // which is narrower than any copper anybody etches, so the teeth are teeth.
  let slab = rect(
    -1.0,
    BASE_HEIGHT + TOOTH_LENGTH - 0.1,
    comb_width() + 1.0,
    10.0,
  );
  let overlap = TEETH as f64 * TOOTH_WIDTH * 0.1;
  let expected = comb_area() + (comb_width() + 2.0) * 7.6 - overlap;
  let measured = union_area(&comb(), &slab, FLOOR);
  assert!(
    (measured - expected).abs() <= AREA_TOLERANCE,
    "the union must keep every tooth: measured {measured} against an analytic {expected}"
  );
}

#[test]
fn a_crossing_twenty_five_microns_from_a_piece_end_is_still_a_cut() {
  // Task 118 L5's decision, minimised: the split guard refuses a cut that would leave a piece shorter
  // than it allows, and it used to take that length from the comparison tolerance — `3 * epsilon` is
  // 30 µm at the floor — so every crossing within 30 µm of a piece's end was waved away as "at the end"
  // and left unsplit. The piece then stays too long, the geometry that would continue the contour is
  // classified interior and dropped, two vertices of degree 1 remain and the layer is refused with
  // `the arrangement revisits a piece`.
  //
  // The crossing here is 25 µm from the corner of the plate: above the guard's three resolutions
  // (3 µm), far below the old thirty micrometres, and the same distance as the crossing L5 measured on
  // `kicad-2l-simple/top`.
  let plate = rect(0.0, 0.0, 10.0, 10.0);
  let bar = rect(9.975, 5.0, 20.0, 15.0);
  let expected = 10.0 * 10.0 + 10.025 * 10.0 - 0.025 * 5.0;
  let measured = union_area(&plate, &bar, FLOOR);
  assert!(
    (measured - expected).abs() <= AREA_TOLERANCE,
    "a crossing 25 um from the plate's corner is a crossing: measured {measured}, expected {expected}"
  );
}
