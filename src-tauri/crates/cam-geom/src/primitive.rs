//! Authoring builders: the shapes a user draws.
//!
//! Every builder here returns a [`Contour`] and **pre-tessellates nothing**. A circle is two half-turn
//! arcs, a polygon is straight segments, and an arc drawn through three points stays one arc, so what
//! the user draws is what reaches the post-processor as `G2`/`G3`.
//!
//! Closed builders emit counter-clockwise geometry: winding is part of the shape's contract, not an
//! accident of the order the vertices were computed in.

use crate::arc::Arc;
use crate::contour::{Contour, Vertex};
use crate::point::Point2;
use crate::GeomError;
use crate::TolerancePolicy;

use std::f64::consts::TAU;

/// The bulge of a half turn: `tan(PI / 4)`.
///
/// A full turn is not representable as one arc, which is why a circle needs two vertices.
const HALF_TURN_BULGE: f64 = 1.0;

fn require_positive(what: &'static str, value: f64) -> Result<(), GeomError> {
  if !value.is_finite() || value <= 0.0 {
    return Err(GeomError::InvalidPrimitive { reason: what });
  }
  Ok(())
}

fn require_at_least(what: &'static str, value: usize, minimum: usize) -> Result<(), GeomError> {
  if value < minimum {
    return Err(GeomError::InvalidPrimitive { reason: what });
  }
  Ok(())
}

/// A straight line from `from` to `to`, as an open contour.
///
/// # Errors
///
/// [`GeomError::DegenerateArc`] when both endpoints coincide: a zero-length line is not geometry.
pub fn line(from: Point2, to: Point2) -> Result<Contour, GeomError> {
  Contour::new(vec![Vertex::corner(from), Vertex::corner(to)], false)
}

/// A chain of straight segments through `points`.
///
/// # Errors
///
/// [`GeomError::ContourTooShort`] with fewer than two points, and
/// [`GeomError::DegenerateArc`] when two consecutive points coincide.
pub fn polyline(points: &[Point2], closed: bool) -> Result<Contour, GeomError> {
  Contour::from_points(points, closed)
}

/// A counter-clockwise rectangle whose lower-left corner is at `at`.
///
/// # Errors
///
/// [`GeomError::InvalidPrimitive`] when either side is zero, negative or not finite.
pub fn rectangle(at: Point2, width: f64, height: f64) -> Result<Contour, GeomError> {
  require_positive(
    "the rectangle width must be a positive finite number",
    width,
  )?;
  require_positive(
    "the rectangle height must be a positive finite number",
    height,
  )?;
  polyline(
    &[
      at,
      Point2::new(at.x + width, at.y),
      Point2::new(at.x + width, at.y + height),
      Point2::new(at.x, at.y + height),
    ],
    true,
  )
}

/// A counter-clockwise circle, expressed as two half-turn arcs.
///
/// # Errors
///
/// [`GeomError::InvalidPrimitive`] when the radius is zero, negative or not finite.
pub fn circle(center: Point2, radius: f64) -> Result<Contour, GeomError> {
  require_positive("the circle radius must be a positive finite number", radius)?;
  // An arc may never be a full turn, so the two vertices carry a half turn each.
  Contour::new(
    vec![
      Vertex::new(Point2::new(center.x + radius, center.y), HALF_TURN_BULGE),
      Vertex::new(Point2::new(center.x - radius, center.y), HALF_TURN_BULGE),
    ],
    true,
  )
}

/// The one circle a closed contour is, as its centre and radius in millimetres.
///
/// The inverse of [`circle`]: a contour whose every segment is an arc sharing one centre and one
/// radius describes one circle, and this answers where it is and how big. `None` for anything else —
/// an open contour, a straight-sided shape, or arcs that do not share one centre and one radius.
///
/// This is detection, not measurement: it answers a yes/no question about a closed contour, and the
/// caller decides what a circle means for its operation (a legacy drill hole is drilled at this
/// centre, with this diameter).
///
/// The comparison is [`TolerancePolicy::epsilon`], the kernel's canonical comparison tolerance: the
/// distance at which two descriptions of one boundary are one edge (`0.01` mm, 5–20× finer than the
/// desktop routers these toolpaths are for). Applied to the arc centres and radii it answers exactly
/// that question, so this is not a new tolerance and not a precision target. A full circle built by
/// [`circle`] is two half-turn arcs, whose centres and radii are exact, so the value only decides
/// drawings where arcs were recomputed.
pub fn as_circle(contour: &Contour, tolerance: TolerancePolicy) -> Option<(Point2, f64)> {
  if !contour.is_closed() {
    return None;
  }
  let segments = contour.segments();
  let first = segments.first()?.as_arc()?;
  let centre = first.center();
  let radius = first.radius();
  if !radius.is_finite() || radius <= 0.0 {
    return None;
  }
  let one_circle = segments.iter().all(|segment| {
    segment.as_arc().is_some_and(|arc| {
      arc.center().distance_to(centre) <= tolerance.epsilon
        && (arc.radius() - radius).abs() <= tolerance.epsilon
    })
  });
  one_circle.then_some((centre, radius))
}

/// A counter-clockwise regular polygon with `sides` straight segments.
///
/// `rotation` is the angle of the first vertex, in radians from the positive X axis.
///
/// # Errors
///
/// [`GeomError::InvalidPrimitive`] with fewer than three sides, or a radius that is not positive.
pub fn polygon(
  center: Point2,
  radius: f64,
  sides: usize,
  rotation: f64,
) -> Result<Contour, GeomError> {
  require_at_least("a polygon needs at least three sides", sides, 3)?;
  require_positive(
    "the polygon radius must be a positive finite number",
    radius,
  )?;
  let step = TAU / sides as f64;
  let points: Vec<Point2> = (0..sides)
    .map(|index| {
      let angle = rotation + step * index as f64;
      Point2::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
      )
    })
    .collect();
  polyline(&points, true)
}

/// A counter-clockwise star alternating `points` outer tips and `points` inner valleys.
///
/// `rotation` is the angle of the first outer tip, in radians from the positive X axis.
///
/// # Errors
///
/// [`GeomError::InvalidPrimitive`] with fewer than three points, or when
/// `0 < inner_radius < outer_radius` does not hold. An inner radius equal to the outer one is a
/// polygon, not a star, and is refused rather than silently producing a degenerate shape.
pub fn star(
  center: Point2,
  outer_radius: f64,
  inner_radius: f64,
  points: usize,
  rotation: f64,
) -> Result<Contour, GeomError> {
  require_at_least("a star needs at least three points", points, 3)?;
  require_positive(
    "the star outer radius must be a positive finite number",
    outer_radius,
  )?;
  require_positive(
    "the star inner radius must be a positive finite number",
    inner_radius,
  )?;
  if inner_radius >= outer_radius {
    return Err(GeomError::InvalidPrimitive {
      reason: "the star inner radius must be smaller than the outer one",
    });
  }
  let step = TAU / (points * 2) as f64;
  let vertices: Vec<Point2> = (0..points * 2)
    .map(|index| {
      let radius = if index % 2 == 0 {
        outer_radius
      } else {
        inner_radius
      };
      let angle = rotation + step * index as f64;
      Point2::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
      )
    })
    .collect();
  polyline(&vertices, true)
}

/// A single arc through the ordered points `a`, `b` and `c`, as an open contour.
///
/// # Errors
///
/// [`GeomError::DegenerateArc`] when the three points are collinear or two of them coincide: three
/// points on a straight line do not define a circle.
pub fn arc_through(a: Point2, b: Point2, c: Point2) -> Result<Contour, GeomError> {
  let arc = Arc::from_three_points(a, b, c)?;
  Contour::new(
    vec![
      Vertex::new(arc.start_point(), arc.bulge()),
      Vertex::corner(arc.end_point()),
    ],
    false,
  )
}

/// How many pieces the ellipse approximation may be split into before it gives up.
///
/// Well under [`crate::MAX_TESSELLATION_STEPS`]: an approximation is an approximation, and a
/// sliver-thin ellipse at a micrometre tolerance must stop somewhere rather than allocate without
/// limit.
const MAX_ELLIPSE_ARCS: usize = 2048;

/// How many interior samples each approximation piece is measured at.
///
/// The error is estimated, not proved, so the builder hands the estimate back to the caller instead
/// of pretending the tolerance was met.
const ELLIPSE_SAMPLES: usize = 16;

/// The smallest number of pieces an ellipse is split into.
///
/// Four keeps every axis extreme an exact vertex, so the approximated contour touches the analytic
/// bounding box instead of drifting inside it.
const MIN_ELLIPSE_ARCS: usize = 4;

/// An approximated ellipse: the contour, and the largest radial error it actually achieved.
#[derive(Clone, Debug, PartialEq)]
pub struct EllipseApproximation {
  /// The closed, counter-clockwise contour.
  pub contour: Contour,
  /// The largest measured radial error, in millimetres. Zero means the request was a circle.
  pub max_radial_error: f64,
}

impl EllipseApproximation {
  /// Number of arcs the approximation needed.
  pub fn arc_count(&self) -> usize {
    self.contour.len()
  }
}

/// A counter-clockwise ellipse, approximated by circular arcs within the policy's chord tolerance.
///
/// An ellipse is not representable by circular arcs, so this is an approximation whose achieved
/// error is returned rather than hidden (M2 A3). The piece count starts at four — which puts a
/// vertex on each axis extreme — and doubles until the measured error meets `tolerance.chord` or
/// [`MAX_ELLIPSE_ARCS`] is reached, in which case the best attempt and its real error come back.
///
/// # Errors
///
/// [`GeomError::InvalidPrimitive`] when either radius is not positive, or when the chord tolerance
/// is not positive.
pub fn ellipse(
  center: Point2,
  rx: f64,
  ry: f64,
  tolerance: TolerancePolicy,
) -> Result<EllipseApproximation, GeomError> {
  let chord = tolerance.chord;
  require_positive("the ellipse X radius must be a positive finite number", rx)?;
  require_positive("the ellipse Y radius must be a positive finite number", ry)?;
  require_positive(
    "the ellipse tolerance must be a positive finite number",
    chord,
  )?;

  if rx == ry {
    return Ok(EllipseApproximation {
      contour: circle(center, rx)?,
      max_radial_error: 0.0,
    });
  }

  let mut pieces = MIN_ELLIPSE_ARCS;
  let mut best = ellipse_pieces(center, rx, ry, pieces)?;
  while best.max_radial_error > chord && pieces < MAX_ELLIPSE_ARCS {
    pieces *= 2;
    let attempt = ellipse_pieces(center, rx, ry, pieces)?;
    let improved = attempt.max_radial_error <= best.max_radial_error;
    if improved {
      best = attempt;
    }
    if best.max_radial_error <= chord {
      break;
    }
  }
  Ok(best)
}

/// Build one approximation level and measure it.
fn ellipse_pieces(
  center: Point2,
  rx: f64,
  ry: f64,
  pieces: usize,
) -> Result<EllipseApproximation, GeomError> {
  let step = TAU / pieces as f64;
  let point_at = |angle: f64| Point2::new(center.x + rx * angle.cos(), center.y + ry * angle.sin());

  let mut vertices = Vec::with_capacity(pieces);
  let mut worst: f64 = 0.0;
  for index in 0..pieces {
    let start_angle = step * index as f64;
    let end_angle = start_angle + step;
    let middle_angle = (start_angle + end_angle) / 2.0;
    let arc = Arc::from_three_points(
      point_at(start_angle),
      point_at(middle_angle),
      point_at(end_angle),
    )?;
    vertices.push(Vertex::new(arc.start_point(), arc.bulge()));

    for sample in 1..ELLIPSE_SAMPLES {
      let angle = start_angle + step * sample as f64 / ELLIPSE_SAMPLES as f64;
      let radial = arc.center().distance_to(point_at(angle)) - arc.radius();
      worst = worst.max(radial.abs());
    }
  }

  Ok(EllipseApproximation {
    contour: Contour::new(vertices, true)?,
    max_radial_error: worst,
  })
}
