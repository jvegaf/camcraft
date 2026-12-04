//! Regression: two boundaries that run within the tolerance of each other are one edge, not two.
//!
//! `fixtures/corpus/kicad-4l-pours/outline.gbr` joins two strokes whose cap centres sit 1.1 epsilon
//! apart, and the corpus kernel refuses the layer because of the residue: one boundary's arc runs
//! less than epsilon from another boundary's line over a short stretch, and the arrangement keeps
//! both copies. The two pieces then meet the rest of the arrangement at vertices of degree one and
//! three, which no walk can chain.
//!
//! The RED that pins the residue itself is `boolean_shared_cap_join.rs`. This file pins the other
//! half of the arrangement's coincidence rule: a disc whose bottom dips 0.8 epsilon below a
//! rectangle's top edge crosses it at two points 1800 epsilon apart. Those are two cut points and not
//! a tangency; treating them as one keeps the whole rectangle and the whole disc, which
//! double-counts the strip between them.

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{primitive, Contour, Point2, TolerancePolicy};

/// The corpus measures at `TolerancePolicy::standard()`, the kernel's floor, since `d92418e`
/// (`tests/parity.rs`); this test's `1e-6` is **stricter** than the corpus, not the tolerance the
/// corpus uses.
const TOLERANCE: TolerancePolicy = TolerancePolicy::uniform(1.0e-6);

/// The disc's radius.
const RADIUS: f64 = 0.5;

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

fn rectangle(min: Point2, max: Point2) -> Region {
  Region::new(vec![
    Contour::from_points(
      &[
        min,
        Point2::new(max.x, min.y),
        max,
        Point2::new(min.x, max.y),
      ],
      true,
    )
    .expect("a closed contour"),
  ])
  .expect("one boundary")
}

fn disc(center: Point2) -> Region {
  Region::new(vec![primitive::circle(center, RADIUS).expect("a disc")]).expect("one boundary")
}

fn union(a: &Region, b: &Region) -> Region {
  match combine(a, b, BooleanOp::Union, TOLERANCE) {
    Ok(Combined::Region { region, .. }) => region,
    Ok(Combined::Empty) => panic!("two overlapping regions unite in nothing"),
    Err(error) => panic!("the union of two nearly touching regions was refused: {error}"),
  }
}

fn expect_close(actual: f64, expected: f64, what: &str) {
  let scale = actual.abs().max(expected.abs()).max(1.0);
  assert!(
    (actual - expected).abs() <= 1.0e-9 * scale,
    "{what}: got {actual}, expected {expected}"
  );
}

/// A disc's bottom dips 0.8 epsilon below a rectangle's top edge. The two crossings are 1800 epsilon
/// apart, so they are two cut points and not a tangency: the edge's middle piece and the disc's
/// sub-arc between them are both interior, and the union is still one region.
#[test]
fn two_crossings_far_apart_are_not_a_tangency() {
  let shape = rectangle(Point2::new(-1.0, 0.0), Point2::new(1.0, 1.0));
  let circle = disc(Point2::new(0.0, 1.0 + RADIUS - 0.8 * 1.0e-6));

  let union = union(&shape, &circle);
  assert_eq!(
    union.boundaries.len(),
    1,
    "the union must be one region, not a region and a hairpin loop"
  );
  // The strip inside the rectangle is a circular segment of height `0.8 epsilon` and half-chord
  // `sqrt(2 * RADIUS * 0.8 epsilon)`; its area is below the 1e-9 allowed here.
  let shape_area = 2.0;
  let circle_area = std::f64::consts::PI * RADIUS * RADIUS;
  expect_close(area(&shape), shape_area, "the rectangle");
  expect_close(area(&circle), circle_area, "the disc");
  expect_close(
    area(&union),
    shape_area + circle_area,
    "the union of the rectangle and the disc",
  );
}
