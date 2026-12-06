//! Regression: a stroke that joins the accumulated boundary on a shared cap whose arc path is
//! offset by a few nanometres must still compose.
//!
//! `fixtures/corpus/substitute-eagle/outline.gbr` command 175 draws a quarter-turn arc from
//! `(104.263553, -50.82)` with `I47J-500000`: its centre is 47 nm off the Gerber start point, so the
//! stroke's inner boundary is *almost* tangent to the cap circle it shares with the accumulated
//! image, and the cap runs along that circle. The two boundaries cross 4.7 nm apart, which is more
//! than one tolerance and far below what a side probe can resolve, so the arrangement used to refuse
//! the layer with «the arrangement is finer than the tolerance can resolve».
//!
//! Both shapes are built from `cam_geom` primitives the way `cam-gerber` builds them, so the kernel
//! is isolated from the reader.
//!
//! **This was an ignored witness and it is a solved case now.** Task 120's last mechanism — a piece no
//! probe can be placed beside, which `decide_indexed` refused before the contraction could fold it —
//! is the same refusal this case produced: the two boundaries cross 4.7 nm apart, every probe the
//! piece has room for lands inside one of their bands, and the layer went with it. With that answer
//! made a decision instead of an error (`odd/tasks/120-bottom-layers-refused.md`, T2 continued) the
//! union composes and this test asserts its area. It is no longer ignored, so the suite fails if the
//! refusal ever comes back. The *reader* is no longer parked either: `80768c5` restored the arc
//! stroke, so `substitute-eagle/outline` parses today with arcs live and measures exactly its pin —
//! two polygons, 358 points, 13410.711935235562 mm²
//! (`fixtures/corpus/substitute-eagle/parity.json`) — and what used to be
//! `odd/tasks/115-kernel-tangent-composition.md` T6/L8 closed as already delivered, not as a reader
//! question still open (its L-T6).

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{Arc, Contour, Point2, Segment, TolerancePolicy};

/// The corpus measures at `TolerancePolicy::standard()`, the kernel's floor, since `d92418e`
/// (`tests/parity.rs`); this test's `1e-6` is **stricter** than the corpus, not the tolerance the
/// corpus uses.
const TOLERANCE: TolerancePolicy = TolerancePolicy::uniform(1.0e-6);

/// The shared Gerber point: the stroke's start and the centre of the cap already in the image.
const SHARED: Point2 = Point2 {
  x: 104.263553,
  y: -50.82,
};

/// The arc path's centre, 47 nm to the right of and 0.5 mm below the shared point.
const PATH_CENTRE: Point2 = Point2 {
  x: 104.263600,
  y: -51.320000,
};

/// The stroke's aperture: a 0.05 mm radius cap.
const APERTURE: f64 = 0.1;

/// The accumulated image's local boundary at the join: a rounded tab whose right-hand cap is the
/// shared circle the stroke's own start cap covers.
fn accumulated() -> Region {
  let apex = Point2::new(104.06, -50.87);
  let top = Point2::new(104.06, -50.77);
  let left = Point2::new(102.01, -52.82);
  let bottom = Point2::new(102.01, -55.82);
  let right = Point2::new(102.11, -55.82);
  let low = Point2::new(102.11, -52.82);
  let cap = |start: f64, sweep: f64| {
    Segment::Arc(Arc::new(SHARED, APERTURE / 2.0, start, sweep).expect("a cap arc"))
  };
  let segments = [
    Segment::Arc(
      Arc::new(
        Point2::new(102.06, -55.82),
        0.05,
        std::f64::consts::PI,
        std::f64::consts::PI,
      )
      .expect("a corner"),
    ),
    Segment::Line(cam_geom::LineSeg::new(right, low)),
    Segment::Arc(
      Arc::new(
        Point2::new(104.06, -52.82),
        1.95,
        -std::f64::consts::PI,
        -std::f64::consts::FRAC_PI_2,
      )
      .expect("an outer arc"),
    ),
    Segment::Line(cam_geom::LineSeg::new(apex, SHARED)),
    cap(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2),
    cap(0.0, std::f64::consts::FRAC_PI_2),
    Segment::Line(cam_geom::LineSeg::new(
      Point2::new(SHARED.x, SHARED.y + 0.05),
      top,
    )),
    Segment::Arc(
      Arc::new(
        Point2::new(104.06, -52.82),
        2.05,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::FRAC_PI_2,
      )
      .expect("an inner arc"),
    ),
    Segment::Line(cam_geom::LineSeg::new(left, bottom)),
  ];
  Region::new(vec![
    Contour::from_segments(&segments, true).expect("a closed contour")
  ])
  .expect("one boundary")
}

/// The region swept by a circular aperture along the command's quarter turn, as
/// `cam_gerber::arc_stroke` builds it: the outer arc at `R + r`, the cap at the end point, the inner
/// arc back at `R - r`, and the cap at the start point, traced counter-clockwise.
fn arc_stroke() -> Region {
  let radius = APERTURE / 2.0;
  let offset = SHARED - PATH_CENTRE;
  let path_radius = offset.length();
  let start_angle = (SHARED - PATH_CENTRE).angle();
  let sweep = std::f64::consts::FRAC_PI_2;
  let path = Arc::new(PATH_CENTRE, path_radius, start_angle, sweep).expect("the path arc");
  let end = path.end_point();
  let end_angle = start_angle + sweep;
  let cap = std::f64::consts::PI;
  let boundary = |at: Point2, radius: f64, start_angle: f64, sweep: f64| {
    Segment::Arc(Arc::new(at, radius, start_angle, sweep).expect("a boundary arc"))
  };
  let segments = [
    boundary(PATH_CENTRE, path_radius + radius, start_angle, sweep),
    boundary(end, radius, end_angle, cap),
    boundary(PATH_CENTRE, path_radius - radius, end_angle, -sweep),
    boundary(SHARED, radius, start_angle + cap, cap),
  ];
  Region::new(vec![
    Contour::from_segments(&segments, true).expect("a closed contour")
  ])
  .expect("one boundary")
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

#[test]
fn a_stroke_joining_a_shared_cap_off_its_centre_still_composes() {
  let cap = accumulated();
  let stroke = arc_stroke();

  // The stroke's start cap is the same disc as the accumulated cap; the stroke's inner arc is
  // almost tangent to it, so the two boundaries cross a few nanometres apart.
  let union = match combine(&cap, &stroke, BooleanOp::Union, TOLERANCE) {
    Ok(Combined::Region { region, .. }) => region,
    Ok(Combined::Empty) => panic!("a stroke on a shared cap unites in nothing"),
    Err(error) => panic!("a stroke on a shared cap was refused: {error}"),
  };

  assert_eq!(
    union.boundaries.len(),
    1,
    "the shared cap and the stroke must be one region, not a region and a hairpin"
  );
  let union_area = area(&union);
  let cap_area = area(&cap);
  let stroke_area = area(&stroke);
  assert!(
    union_area > cap_area && union_area < cap_area + stroke_area,
    "the union must add the stroke without losing the accumulated region: got {union_area}, \
     accumulated {cap_area}, stroke {stroke_area}"
  );
}
