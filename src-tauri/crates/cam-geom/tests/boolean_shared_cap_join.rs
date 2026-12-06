//! Regression: two strokes of one layer that meet on a shared cap must union into one region.
//!
//! `fixtures/corpus/kicad-4l-pours/outline.gbr` draws its outline with a 0.08 mm aperture: command 28
//! is the straight stroke that ends on `(80.93, -60.1)` and command 36 is the quarter-turn arc stroke
//! whose end cap lands 1.1 µm away — a couple of the 1 µm the measurement tolerates — so both blocks
//! carry the same 0.04 mm cap disc, with their bodies parting at ~6°. The layer is refused today with
//! «the arrangement revisits a piece, so its pieces cannot be chained closed».
//!
//! This is the smallest pair of strokes that reproduces that refusal: a search over every pair of the
//! layer's twenty strokes leaves exactly `(28, 36)` and `(28, 38)` failing, in both orders. The only
//! shortening applied here is the straight stroke (7.64 mm in the file, `RUN` below), which keeps it
//! reproducing; the arc keeps its numbers verbatim, so the reproduction is the file's own geometry and
//! not an approximation of it (S5).
//!
//! Both shapes are built from `cam_geom` primitives the way `cam-gerber` builds them, so the kernel is
//! isolated from the reader.

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{primitive, Arc, Contour, Point2, Segment, TolerancePolicy};

/// The corpus measures at `TolerancePolicy::standard()`, the kernel's floor, since `d92418e`
/// (`tests/parity.rs`); this test's `1e-6` is **stricter** than the corpus, not the tolerance the
/// corpus uses.
const TOLERANCE: TolerancePolicy = TolerancePolicy::uniform(1.0e-6);
/// The aperture both strokes are drawn with (D11 in the file).
const APERTURE: f64 = 0.08;
/// The straight stroke's length: the file's command 28 runs 7.64 mm.
const RUN: f64 = 0.2;
/// Where the straight stroke ends: the file's command 28 destination.
const STRAIGHT_END: Point2 = Point2 { x: 80.93, y: -60.1 };
/// Where the arc stroke ends: the file's command 36 destination, one micrometre below it.
const ARC_END: Point2 = Point2 {
  x: 80.93,
  y: -60.100001,
};

/// The arc of the file's command 36: `I134999J-14999`, clockwise, from `(80.780001, -60.220001)`.
fn path_arc() -> Arc {
  let start = Point2::new(80.780001, -60.220001);
  let offset = (0.134999, -0.014999);
  let center = Point2::new(start.x + offset.0, start.y + offset.1);
  let radius = (offset.0 * offset.0 + offset.1 * offset.1).sqrt();
  let start_angle = (start - center).angle();
  let end_angle = (ARC_END - center).angle();
  let tau = std::f64::consts::TAU;
  // Clockwise: the sweep is the other way round, and a whole turn when the ends coincide.
  let delta = (start_angle - end_angle).rem_euclid(tau);
  let delta = if delta.abs() < 1.0e-12 { tau } else { delta };
  Arc::new(center, radius, start_angle, -delta).expect("the path arc")
}

fn disc(center: Point2, radius: f64) -> Region {
  Region::new(vec![primitive::circle(center, radius).expect("a disc")]).expect("one boundary")
}

/// The region swept by a circular aperture of `diameter` along `path`, as `cam_gerber::arc_stroke`
/// builds it: the outer arc at `R + r`, the cap at the end point, the inner arc back at `R - r`, and
/// the cap at the start point, traced counter-clockwise (a clockwise arc is walked from its far end).
fn arc_stroke(path: Arc, diameter: f64) -> Region {
  let radius = diameter / 2.0;
  let path = if path.sweep() < 0.0 {
    path.reversed()
  } else {
    path
  };
  let (start_angle, sweep) = (path.start_angle(), path.sweep());
  let end_angle = start_angle + sweep;
  let cap = std::f64::consts::PI;
  let boundary = |at: Point2, radius: f64, start_angle: f64, sweep: f64| {
    Segment::Arc(Arc::new(at, radius, start_angle, sweep).expect("a boundary arc"))
  };
  let segments = [
    boundary(path.center(), path.radius() + radius, start_angle, sweep),
    boundary(path.end_point(), radius, end_angle, cap),
    boundary(path.center(), path.radius() - radius, end_angle, -sweep),
    boundary(path.start_point(), radius, start_angle + cap, cap),
  ];
  Region::new(vec![
    Contour::from_segments(&segments, true).expect("a closed contour")
  ])
  .expect("one boundary")
}

/// The stadium of `diameter` dragged over the segment `from`–`to`: the body rectangle plus a cap disc
/// at each end, as `cam_gerber::capsule` builds it.
fn capsule(from: Point2, to: Point2, diameter: f64) -> Region {
  let radius = diameter / 2.0;
  let dx = to.x - from.x;
  let dy = to.y - from.y;
  let length = (dx * dx + dy * dy).sqrt();
  // The body's axis is the segment, so its half-width is the segment's normal at the radius.
  let (nx, ny) = (-dy / length * radius, dx / length * radius);
  let corners = [
    Point2::new(from.x + nx, from.y + ny),
    Point2::new(to.x + nx, to.y + ny),
    Point2::new(to.x - nx, to.y - ny),
    Point2::new(from.x - nx, from.y - ny),
  ];
  let body = Region::new(vec![
    Contour::from_points(&corners, true).expect("a closed contour")
  ])
  .expect("one boundary");
  union(&union(&disc(from, radius), &body), &disc(to, radius))
}

fn union(a: &Region, b: &Region) -> Region {
  match combine(a, b, BooleanOp::Union, TOLERANCE) {
    Ok(Combined::Region { region, .. }) => region,
    Ok(Combined::Empty) => panic!("two overlapping strokes unite in nothing"),
    Err(error) => panic!("the stroke's own body was refused: {error}"),
  }
}

/// A region's area as its boundaries' signed contributions.
fn area(region: &Region) -> f64 {
  let signed: f64 = region
    .boundaries
    .iter()
    .flat_map(|boundary| boundary.segments())
    .map(|segment| segment.area_contribution())
    .sum();
  signed.abs()
}

/// The two blocks overlap in the shared cap alone, so their sum less that cap is the union's area to
/// within 1e-7 mm² — measured against a neighbouring cap offset the kernel accepts. With the scale
/// floor below, this asserts an absolute 1e-6 mm²: a returned shape that loses a boundary or keeps the
/// shared cap as a hole is off by 1e-2 mm² or more, four orders of magnitude above it.
const RELATIVE_TOLERANCE: f64 = 1.0e-6;

fn expect_close(actual: f64, expected: f64, what: &str) {
  let scale = actual.abs().max(expected.abs()).max(1.0);
  assert!(
    (actual - expected).abs() <= RELATIVE_TOLERANCE * scale,
    "{what}: got {actual}, expected {expected}"
  );
}

#[test]
fn two_strokes_joined_at_a_shared_cap_unite_into_one_region() {
  let path = path_arc();
  let stroke = arc_stroke(path, APERTURE);
  let straight = capsule(
    Point2::new(STRAIGHT_END.x + RUN, STRAIGHT_END.y),
    STRAIGHT_END,
    APERTURE,
  );

  // Why this pair is a join and not two shapes that merely touch: both blocks end in a disc of the
  // same radius, and the two centres sit 1.1 µm apart — the 40 µm cap to well within what the
  // measurement resolves, which is what makes the two boundaries the same circle.
  let radius = APERTURE / 2.0;
  let centres = (path.end_point() - STRAIGHT_END).length();
  assert!(
    centres > 0.0 && centres <= 2.0 * TOLERANCE.epsilon,
    "the two cap centres must be within a couple of tolerances, they are {centres} apart"
  );

  // A layer is one path, so its strokes compose: the joined pair is one region, never a refusal.
  let union = match combine(&straight, &stroke, BooleanOp::Union, TOLERANCE) {
    Ok(Combined::Region { region, .. }) => region,
    Ok(Combined::Empty) => panic!("two strokes that share a cap unite in nothing"),
    Err(error) => panic!(
      "a closed path of joined strokes must union into one region, the kernel refused it: {error}"
    ),
  };
  assert_eq!(
    union.boundaries.len(),
    1,
    "the joined strokes must be one region, not a region and a hole"
  );

  // Analytic area: the tube of radius r around the straight stroke, plus the tube around the arc, less
  // the one cap the two share. Nothing else overlaps measurably: the two bodies leave the shared disc
  // at 6°, and the wedge between them is three orders of magnitude below the floor asserted here.
  let straight_area = RUN * APERTURE + std::f64::consts::PI * radius * radius;
  let stroke_area =
    2.0 * radius * path.radius() * path.sweep().abs() + std::f64::consts::PI * radius * radius;
  let shared_cap = std::f64::consts::PI * radius * radius;
  expect_close(
    area(&union),
    straight_area + stroke_area - shared_cap,
    "the union of the two joined strokes",
  );
}
