//! Regression: a coincident cap pair must not break the union.
//!
//! A layer draws one continuous path, so a stroke that leaves a shared Gerber point has its round
//! cap centred on that point with radius `aperture / 2` — the very same disc the stroke arriving
//! there carries. Two strokes of one layer therefore meet in *coincident* circles, not merely in
//! touching shapes, and the union of the two must still compose them.
//!
//! Both shapes are built here from `cam_geom` primitives, the way `cam-gerber` builds them (the arc
//! stroke of `arc_stroke`, the stadium of `capsule`), so the kernel is isolated from the reader.
//! `coincident_caps_unite` is the behaviour under test: it is expected to fail until the kernel
//! orders a coincident pair. `nearly_coincident_caps_unite` is the control: the capsule's aperture
//! is 0.1 % smaller, so its cap is no longer the same circle and the shapes merely touch — that
//! separates coincidence from tangency.

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{primitive, Arc, Contour, Point2, Segment, TolerancePolicy};

/// The corpus measures at `TolerancePolicy::standard()`, the kernel's floor, since `d92418e`
/// (`tests/parity.rs`); this test's `1e-6` is **stricter** than the corpus, not the tolerance the
/// corpus uses.
const TOLERANCE: TolerancePolicy = TolerancePolicy::uniform(1.0e-6);

/// Radius of the path the arc stroke follows; the aperture is 0.1 mm, so `R > r` holds.
const PATH_RADIUS: f64 = 0.25;
/// The stroke's aperture.
const APERTURE: f64 = 0.1;
/// The aperture of the capsule in the control, 0.1 % smaller.
const NEAR_APERTURE: f64 = 0.0999;
/// A quarter turn, starting on the positive X axis, so the stroke ends on the positive Y axis.
const SWEEP: f64 = std::f64::consts::FRAC_PI_2;
/// The capsule's length away from the shared point.
const RUN: f64 = 1.0;

fn disc(center: Point2, radius: f64) -> Region {
  Region::new(vec![primitive::circle(center, radius).expect("a disc")]).expect("one boundary")
}

/// The region swept by a circular aperture of `diameter` along an arc.
///
/// The boundary is the outer arc at `R + r`, the cap at the end point, the inner arc back at
/// `R - r` and the cap at the start point, traced counter-clockwise — the same construction
/// `cam_gerber::arc_stroke` makes.
fn arc_stroke(diameter: f64) -> Region {
  let radius = diameter / 2.0;
  let center = Point2::new(0.0, 0.0);
  let path = Arc::new(center, PATH_RADIUS, 0.0, SWEEP).expect("the path arc");
  let (start_angle, end_angle) = (path.start_angle(), path.start_angle() + path.sweep());
  // Each cap turns the same way as the arc, so it bulges away from the body instead of into it.
  let cap = std::f64::consts::PI;
  let boundary = |at: Point2, radius: f64, start_angle: f64, sweep: f64| {
    Segment::Arc(Arc::new(at, radius, start_angle, sweep).expect("a boundary arc"))
  };
  let segments = [
    boundary(center, PATH_RADIUS + radius, start_angle, path.sweep()),
    boundary(path.end_point(), radius, end_angle, cap),
    boundary(center, PATH_RADIUS - radius, end_angle, -path.sweep()),
    boundary(
      path.start_point(),
      radius,
      start_angle + std::f64::consts::PI,
      cap,
    ),
  ];
  Region::new(vec![
    Contour::from_segments(&segments, true).expect("a closed contour")
  ])
  .expect("one boundary")
}

/// The stadium of `diameter` dragged over the segment `from`–`to`: the body rectangle plus a cap
/// disc at each end, as `cam_gerber::capsule` builds it.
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
    Err(error) => panic!("the union was refused: {error}"),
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

fn expect_close(actual: f64, expected: f64, what: &str) {
  let scale = actual.abs().max(expected.abs()).max(1.0);
  assert!(
    (actual - expected).abs() <= 1.0e-9 * scale,
    "{what}: got {actual}, expected {expected}"
  );
}

/// The path arc's end point: on the positive Y axis, `PATH_RADIUS` from the origin.
fn shared_point() -> Point2 {
  Arc::new(Point2::new(0.0, 0.0), PATH_RADIUS, 0.0, SWEEP)
    .expect("the path arc")
    .end_point()
}

/// Where the path travels when it leaves the shared point: the arc's outgoing tangent, so the
/// capsule continues the path instead of doubling back over the swept body.
fn run_from(shared: Point2) -> Point2 {
  Point2::new(shared.x - RUN, shared.y)
}

#[test]
fn coincident_caps_unite() {
  let stroke = arc_stroke(APERTURE);
  let capsule = capsule(shared_point(), run_from(shared_point()), APERTURE);

  // Both blocks are the tube of radius r around a curve of length L: area = 2rL + pi r^2.
  let radius = APERTURE / 2.0;
  let cap = std::f64::consts::PI * radius * radius;
  let stroke_area = 2.0 * radius * (PATH_RADIUS * SWEEP) + cap;
  let capsule_area = RUN * APERTURE + cap;
  expect_close(area(&stroke), stroke_area, "the arc stroke");
  expect_close(area(&capsule), capsule_area, "the capsule");

  // The capsules's start cap is the same disc as the stroke's end cap, and the capsule's body runs
  // away from the swept body, so the two shapes share that disc and nothing else.
  let union = union(&stroke, &capsule);
  expect_close(area(&union), stroke_area + capsule_area - cap, "the union");
}

#[test]
fn nearly_coincident_caps_unite() {
  let stroke = arc_stroke(APERTURE);
  let capsule = capsule(shared_point(), run_from(shared_point()), NEAR_APERTURE);

  let radius = APERTURE / 2.0;
  let near = NEAR_APERTURE / 2.0;
  let cap = std::f64::consts::PI * radius * radius;
  let stroke_area = 2.0 * radius * (PATH_RADIUS * SWEEP) + cap;
  let capsule_area = RUN * NEAR_APERTURE + std::f64::consts::PI * near * near;

  // The capsule's cap (radius `near`) now sits inside the stroke's (radius `radius`), so the
  // overlap is that smaller disc plus the sliver of the stroke's cap the capsule's body covers
  // beyond it: over the body's half-width the body spans `sqrt(radius^2 - h^2)` of the cap.
  let overlap = std::f64::consts::PI * near * near / 2.0
    + near * (radius * radius - near * near).sqrt()
    + radius * radius * (near / radius).asin();

  let union = union(&stroke, &capsule);
  expect_close(
    area(&union),
    stroke_area + capsule_area - overlap,
    "the union",
  );
}
