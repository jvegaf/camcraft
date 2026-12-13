//! The regular-polygon aperture, `%ADDnnP,…*%` (`G-IMP-01`, task 141 T1, S3).
//!
//! The shape is not guessed: the reference implementation builds it from the flash point, the
//! aperture's diameter and its vertex count, placing vertex `i` at angle `2πi/n` and radius
//! `diameter/2`, then rotating it by the aperture's rotation in degrees
//! (`flatcam:appParsers/ParseGerber.py:1581-1594`, cited by
//! `docs/planning/flatcam-parity/02-importacion-de-fabricacion.md:230`). So the polygon is
//! *inscribed* in a circle of the declared diameter — the diameter is the circumscribed circle, not
//! an apothem — and its area is `(n/2)·r²·sin(2π/n)`, which is the number the tests below hold the
//! reader to instead of a sampled approximation.
//!
//! `P` is a **standard** aperture, like `C`, `R` and `O`: it is not a macro and needs none. Before
//! this, the closed template list refused the whole file over one polygon pad, which is what made
//! `G-IMP-01` a gap rather than an absence.

use cam_geom::region::Region;
use cam_geom::{Point2, TolerancePolicy};
use cam_gerber::Skipped;

const TOLERANCE: TolerancePolicy = TolerancePolicy::standard();

fn image(text: &str) -> (Region, Vec<Skipped>) {
  cam_gerber::parse(text)
    .expect("the fixture parses")
    .image_reporting(TOLERANCE)
    .expect("the fixture composes")
}

/// The area of a regular polygon inscribed in a circle of diameter `diameter`.
fn polygon_area(diameter: f64, sides: u32) -> f64 {
  let radius = diameter / 2.0;
  0.5 * f64::from(sides) * radius * radius * (std::f64::consts::TAU / f64::from(sides)).sin()
}

#[test]
fn a_p_polygon_aperture_flashes_as_a_regular_polygon() {
  // One hexagon of 2 mm diameter, flashed at the origin: six edges, and 3·√3/2 mm².
  let (image, skipped) = image(
    "%FSLAX24Y24*%\n%MOMM*%\n%ADD10P,2.0X6*%\nD10*\nX0Y0D03*\nM02*\n",
  );
  assert!(skipped.is_empty(), "nothing is skipped: {skipped:?}");
  assert_eq!(image.boundaries.len(), 1, "{:?}", image.boundaries);
  let boundary = &image.boundaries[0];
  assert_eq!(boundary.len(), 6, "a hexagon has six vertices");
  let area = boundary.signed_area().abs();
  let expected = polygon_area(2.0, 6);
  assert!(
    (area - expected).abs() < 1.0e-12,
    "area {area} is not the inscribed hexagon's {expected}"
  );
  // The declared diameter is the circumscribed circle, so every vertex is 1 mm from the centre and
  // the first one sits on the positive X axis when the aperture declares no rotation.
  for point in boundary.vertices().iter().map(|vertex| vertex.point) {
    let radius = point.distance_to(Point2::new(0.0, 0.0));
    assert!(
      (radius - 1.0).abs() < 1.0e-12,
      "vertex {point:?} is {radius} mm from the flash point and not 1"
    );
  }
  assert!(
    boundary
      .vertices()
      .iter()
      .map(|vertex| vertex.point)
      .any(|point| point.distance_to(Point2::new(1.0, 0.0)) < 1.0e-12),
    "an unrotated polygon starts on the positive X axis: {:?}",
    boundary.vertices()
  );
}

#[test]
fn a_p_polygon_aperture_rotates_its_vertices() {
  // The same square, turned by the aperture's rotation: 45° puts its corners on the axes, and the
  // area is the square's own (side √2) either way — the rotation moves the shape, it does not
  // resize it.
  let (image, skipped) = image(
    "%FSLAX24Y24*%\n%MOMM*%\n%ADD10P,2.0X4X45*%\nD10*\nX0Y0D03*\nM02*\n",
  );
  assert!(skipped.is_empty(), "nothing is skipped: {skipped:?}");
  let boundary = &image.boundaries[0];
  assert_eq!(boundary.len(), 4);
  let area = boundary.signed_area().abs();
  let expected = polygon_area(2.0, 4);
  assert!(
    (area - expected).abs() < 1.0e-12,
    "area {area} is not the rotated square's {expected}"
  );
  // The four corners are on the diagonals now: a 45° rotation turns the square whose corners sat on
  // the axes into one whose corners sit between them, and back again.
  for vertex in boundary.vertices() {
    let point = vertex.point;
    assert!(
      (point.x.abs() - point.y.abs()).abs() < 1.0e-12,
      "vertex {point:?} is not on a diagonal"
    );
    assert!(
      point.distance_to(Point2::new(1.0, 0.0)) > 0.1,
      "the rotation moved the corner off the X axis: {point:?}"
    );
  }
}

#[test]
fn the_p_aperture_table_entry_carries_its_type_and_measures() {
  let gerber = cam_gerber::parse(
    "%FSLAX24Y24*%\n%MOMM*%\n%ADD10P,2.0X6X30*%\nD10*\nX0Y0D03*\nM02*\n",
  )
  .expect("the fixture parses");
  let aperture = gerber
    .apertures
    .iter()
    .find(|aperture| aperture.code == 10)
    .expect("aperture 10 is in the table");
  assert_eq!(aperture.template, "P");
  assert_eq!(aperture.parameters, vec![2.0, 6.0, 30.0]);
}

#[test]
fn a_p_polygon_aperture_without_a_vertex_count_is_skipped_by_name() {
  // A polygon with no vertex count has no shape: the reader says which aperture and what is missing
  // instead of drawing a plausible polygon.
  let (image, skipped) = image("%FSLAX24Y24*%\n%MOMM*%\n%ADD10P,2.0*%\nD10*\nX0Y0D03*\nM02*\n");
  assert!(image.boundaries.is_empty(), "{:?}", image.boundaries);
  assert_eq!(skipped.len(), 1, "{skipped:?}");
  assert!(
    skipped[0].reason.contains("vertex count"),
    "the reason names what is missing: {}",
    skipped[0].reason
  );
}

#[test]
fn a_p_polygon_aperture_with_fewer_than_three_vertices_is_skipped_by_name() {
  let (image, skipped) = image("%FSLAX24Y24*%\n%MOMM*%\n%ADD10P,2.0X2*%\nD10*\nX0Y0D03*\nM02*\n");
  assert!(image.boundaries.is_empty(), "{:?}", image.boundaries);
  assert_eq!(skipped.len(), 1, "{skipped:?}");
  assert!(
    skipped[0].reason.contains("at least three sides"),
    "the reason names the rule: {}",
    skipped[0].reason
  );
}

#[test]
fn a_draw_with_a_p_polygon_aperture_is_skipped_by_name() {
  // A swept polygon is a different shape from the flash, and this reader does not build it: the
  // draw is reported whole rather than approximated, exactly as a rectangular sweep already is.
  let (image, skipped) = image(
    "%FSLAX24Y24*%\n%MOMM*%\n%ADD10P,2.0X6*%\nD10*\nX0Y0D02*\nX5Y0D01*\nM02*\n",
  );
  assert!(image.boundaries.is_empty(), "{:?}", image.boundaries);
  assert_eq!(skipped.len(), 1, "{skipped:?}");
  assert!(
    skipped[0].reason.contains("template P"),
    "the reason names the template: {}",
    skipped[0].reason
  );
}
