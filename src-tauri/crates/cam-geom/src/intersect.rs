//! Segment intersections, including the cases a naive solver drops.
//!
//! Trim is the first consumer, and trim is only correct if the caller can tell a crossing from a
//! tangency and a coincidence from a miss: a tangent point is not a place where a contour can be cut
//! in two, and two nearly-equal roots of a tangent are not two cut points.
//!
//! Everything here is tolerance-driven, because "do these two curves meet" is a modelling question,
//! not an exact-arithmetic one. The band that decides it is
//! [`TolerancePolicy::numerical`](crate::TolerancePolicy::numerical) — the granularity of the
//! arithmetic, never the caller's comparison tolerance: whether two descriptions of one boundary are
//! the same *edge* is a different question, asked by the consumers that keep one copy of a doubled edge
//! (`drop_doubled_edges`, `dedup_pieces`), and answering *this* one at the comparison tolerance is what
//! leaves an arrangement with a crossing it never split. Measured: at the `0.01` mm floor the band
//! moved a corpus layer's cut set from 925 pieces to 938 and left two vertices of degree 1, so
//! `kicad-2l-simple/silk-top` was refused with `the arrangement revisits a piece` (task 118).

use crate::arc::Arc;
use crate::point::{Point2, Vec2};
use crate::segment::{LineSeg, Segment};

use std::f64::consts::{PI, TAU};

/// How two segments meet.
#[derive(Clone, Debug, PartialEq)]
pub enum Intersections {
  /// The segments do not meet within the tolerance.
  None,
  /// They cross at exactly one point: a transverse crossing, including a T-junction.
  Point(Point2),
  /// They cross at two distinct points, ordered along the **first** argument.
  Points(Point2, Point2),
  /// They touch at one point without crossing: a tangent line on a circle, or two tangent circles.
  Tangent(Point2),
  /// They overlap along a non-zero length, so there is no single intersection to speak of.
  Coincident,
}

impl Intersections {
  /// The intersection points, in order. Empty for [`Intersections::None`] and for a coincidence,
  /// which is a whole segment rather than a point.
  pub fn points(&self) -> Vec<Point2> {
    match self {
      Self::None | Self::Coincident => Vec::new(),
      Self::Point(point) | Self::Tangent(point) => vec![*point],
      Self::Points(first, second) => vec![*first, *second],
    }
  }

  /// True when the segments do not meet at all.
  pub fn is_empty(&self) -> bool {
    matches!(self, Self::None)
  }

  /// True when the two segments share more than a point.
  pub fn is_coincident(&self) -> bool {
    matches!(self, Self::Coincident)
  }

  /// True when the meeting point is a touch rather than a crossing, which cannot divide a contour.
  pub fn is_tangent(&self) -> bool {
    matches!(self, Self::Tangent(_))
  }
}

/// The band these answers are measured in: the kernel's numerical granularity.
///
/// See the module documentation for why it is not the comparison tolerance.
fn eps_of(tolerance: crate::TolerancePolicy) -> f64 {
  tolerance.numerical()
}

/// Intersect two segments within `tolerance` millimetres.
pub fn intersect(
  first: Segment,
  second: Segment,
  tolerance: crate::TolerancePolicy,
) -> Intersections {
  match (first, second) {
    (Segment::Line(first), Segment::Line(second)) => line_line(first, second, tolerance),
    (Segment::Line(line), Segment::Arc(arc)) => line_arc(line, arc, tolerance),
    (Segment::Arc(arc), Segment::Line(line)) => {
      // The arc/line case is solved with the line first; the result does not depend on order.
      line_arc(line, arc, tolerance)
    }
    (Segment::Arc(first), Segment::Arc(second)) => arc_arc(first, second, tolerance),
  }
}

fn line_line(first: LineSeg, second: LineSeg, tolerance: crate::TolerancePolicy) -> Intersections {
  let direction = second.end - second.start;
  let own = first.end - first.start;
  let own_length = own.length();
  let direction_length = direction.length();
  if own_length == 0.0 || direction_length == 0.0 {
    return degenerate_line(first, second, tolerance);
  }

  let denominator = own.cross(direction);
  let base = second.start - first.start;

  // Parallel when the perpendicular distance between the lines is within tolerance, so the test has
  // the units of a distance rather than of a cross product.
  let eps = eps_of(tolerance);
  if denominator.abs() <= eps * own_length {
    if direction.cross(base).abs() > eps * direction_length {
      return Intersections::None;
    }
    return collinear_overlap(first, second, tolerance);
  }

  let t = base.cross(direction) / denominator;
  let u = base.cross(own) / denominator;
  let slack_t = eps / own_length;
  let slack_u = eps / direction_length;
  let inside = |parameter: f64, slack: f64| parameter >= -slack && parameter <= 1.0 + slack;
  if inside(t, slack_t) && inside(u, slack_u) {
    return Intersections::Point(first.start + own * t);
  }
  Intersections::None
}

/// Two collinear segments: overlap, touch at an endpoint, or miss.
fn collinear_overlap(
  first: LineSeg,
  second: LineSeg,
  tolerance: crate::TolerancePolicy,
) -> Intersections {
  let direction = first.end - first.start;
  let length = direction.length();
  if length == 0.0 {
    return degenerate_line(first, second, tolerance);
  }
  let unit = direction * (1.0 / length);
  let project = |point: Point2| (point - first.start).dot(unit);
  let (a0, a1): (f64, f64) = (0.0, length);
  let (b0, b1) = {
    let start = project(second.start);
    let end = project(second.end);
    if start <= end {
      (start, end)
    } else {
      (end, start)
    }
  };
  let eps = eps_of(tolerance);
  let overlap = a1.min(b1) - a0.max(b0);
  if overlap > eps {
    Intersections::Coincident
  } else if overlap.abs() <= eps {
    let meeting = first.start + unit * a0.max(b0);
    if meeting.distance_to(second.start) <= eps
      || meeting.distance_to(second.end) <= eps
      || meeting.distance_to(first.start) <= eps
      || meeting.distance_to(first.end) <= eps
    {
      Intersections::Point(meeting)
    } else {
      Intersections::None
    }
  } else {
    Intersections::None
  }
}

fn degenerate_line(
  line: LineSeg,
  other: LineSeg,
  tolerance: crate::TolerancePolicy,
) -> Intersections {
  let point = line.start;
  if other.distance_to_point(point) <= eps_of(tolerance) {
    Intersections::Point(point)
  } else {
    Intersections::None
  }
}

fn line_arc(line: LineSeg, arc: Arc, tolerance: crate::TolerancePolicy) -> Intersections {
  let direction = line.end - line.start;
  let length = direction.length();
  if length == 0.0 {
    let distance = arc.distance_to_point(line.start);
    return if distance <= eps_of(tolerance) {
      Intersections::Point(line.start)
    } else {
      Intersections::None
    };
  }
  let unit = direction * (1.0 / length);
  let to_center = arc.center() - line.start;
  let along = to_center.dot(unit);
  let closest = line.start + unit * along;
  let distance = closest.distance_to(arc.center());
  let radius = arc.radius();

  // Whether this is a tangency is a question about the two roots, not about the gap between the
  // line and the circle: a large circle whose rim passes within the tolerance of the line still
  // crosses it at two points far more than a tolerance apart, and collapsing those into one tangent
  // point drops the piece between them.
  if distance > radius + eps_of(tolerance) {
    return Intersections::None;
  }
  let half = (radius * radius - distance * distance).max(0.0).sqrt();
  if half <= eps_of(tolerance) {
    return if param_inside(along, length, tolerance) && arc_contains_angle(arc, closest, tolerance)
    {
      Intersections::Tangent(closest)
    } else {
      Intersections::None
    };
  }

  let mut candidates: Vec<(f64, Point2)> = Vec::with_capacity(2);
  for offset in [-half, half] {
    let parameter = along + offset;
    if !param_inside(parameter, length, tolerance) {
      continue;
    }
    let point = line.start + unit * parameter;
    if arc_contains_angle(arc, point, tolerance) {
      candidates.push((parameter, point));
    }
  }
  candidates.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

  match candidates.len() {
    0 => Intersections::None,
    1 => Intersections::Point(candidates[0].1),
    _ => {
      let (first, second) = (candidates[0].1, candidates[1].1);
      if first.distance_to(second) <= eps_of(tolerance) {
        Intersections::Point(first)
      } else {
        Intersections::Points(first, second)
      }
    }
  }
}

fn arc_arc(first: Arc, second: Arc, tolerance: crate::TolerancePolicy) -> Intersections {
  let (r1, r2) = (first.radius(), second.radius());
  let between = second.center() - first.center();
  let distance = between.length();
  let eps = eps_of(tolerance);
  // Whether the pair is tangent, whether it is one circle at all, and whether its two roots are the
  // same root are all *numerical* questions, answered at [`eps_of`]'s band and never at the comparison
  // tolerance. Deciding the tangency at `epsilon` is what the floor would make fatal: two circles
  // genuinely `5e-5` mm apart would collapse to `Tangent` and lose the near-tangent geometry the
  // arrangement then has to weld (task 115). `near` is the resolution itself, the one band the
  // tangency has always been decided at, and never coarser than `eps`.
  let near = tolerance.resolution;

  // Two centres this close are one centre, and this comparison must not lose to its own rounding: a
  // difference of two coordinates near `100` carries a few units in the last place of absolute noise
  // (`f64::EPSILON * 100` is `2.2e-14`), so a pair separated by exactly the band can compute a whisker
  // more than it and be read as two crossing circles instead of one. That is not hypothetical: two
  // caps `0.5e-6` mm apart at `uniform(1e-6)` did it by `2.9e-14` mm, so `arc_arc` answered `Points`
  // with the two **seam** points `0.15` mm apart, no cut set was ever reconciled, and the layer was
  // refused with `the arrangement revisits a piece` (task 120 L5). The other band tests here do not
  // need the slack: a tangency that slips past `near` by a rounding error comes back as two roots
  // within the band, which the `a.distance_to(b) <= eps` collapse below folds back into one point,
  // while the one-circle misanswer comes back as two points a diameter apart.
  let slack = 16.0
    * f64::EPSILON
    * first
      .center()
      .x
      .abs()
      .max(first.center().y.abs())
      .max(second.center().x.abs())
      .max(second.center().y.abs())
      .max(1.0);
  if distance <= eps + slack {
    if (r1 - r2).abs() > eps + slack {
      return Intersections::None;
    }
    // One circle: the answer is entirely a question about the two sweeps.
    return one_circle(first, second, tolerance);
  }
  let unit: Vec2 = between * (1.0 / distance);

  let external = (distance - (r1 + r2)).abs() <= near;
  let internal = (distance - (r1 - r2).abs()).abs() <= near;
  if external || internal {
    let sign = if external || r1 > r2 { 1.0 } else { -1.0 };
    let point = first.center() + unit * (r1 * sign);
    return if arc_contains_angle(first, point, tolerance)
      && arc_contains_angle(second, point, tolerance)
    {
      Intersections::Tangent(point)
    } else {
      Intersections::None
    };
  }
  if distance > r1 + r2 || distance < (r1 - r2).abs() {
    return Intersections::None;
  }

  let along = (distance * distance + r1 * r1 - r2 * r2) / (2.0 * distance);
  let height = (r1 * r1 - along * along).max(0.0).sqrt();
  let base = first.center() + unit * along;
  let perpendicular = unit.perp_ccw();
  let candidates = [base + perpendicular * height, base - perpendicular * height];

  let mut points: Vec<Point2> = candidates
    .into_iter()
    .filter(|point| {
      arc_contains_angle(first, *point, tolerance) && arc_contains_angle(second, *point, tolerance)
    })
    .collect();
  match points.len() {
    0 => Intersections::None,
    1 => Intersections::Point(points[0]),
    _ => {
      let (a, b) = (points[0], points[1]);
      if a.distance_to(b) <= eps_of(tolerance) {
        Intersections::Point(a)
      } else {
        // Ordered along the first arc's sweep, so callers can walk it consistently.
        points.sort_by(|a, b| {
          arc_fraction(first, *a)
            .partial_cmp(&arc_fraction(first, *b))
            .unwrap_or(std::cmp::Ordering::Equal)
        });
        Intersections::Points(points[0], points[1])
      }
    }
  }
}

/// Two arcs whose supporting circles coincide, decided by their sweeps.
///
/// The pair meets exactly where the sweeps do, so [`Intersections::Coincident`] is the answer only
/// when they share a length of curve: a pair that touches at a single angle meets at one point, and
/// a pair that shares no angle does not meet at all. Deciding this from the two centres and radii
/// answers for the *circles*, which is not the question an arc asks.
///
/// The tolerance decides how much of a shared length counts as a length rather than a point, never
/// whether the pair meets. A shared length below it still collapses to a point, because the
/// alternative would be a `None` that the distance between the same arcs denies.
fn one_circle(first: Arc, second: Arc, tolerance: crate::TolerancePolicy) -> Intersections {
  let radius = first.radius();
  let angular = if radius > 0.0 {
    eps_of(tolerance) / radius + 1.0e-12
  } else {
    1.0e-12
  };
  let mut shared = 0.0;
  let mut touch: Option<f64> = None;
  for (first_start, first_end) in coverage(first) {
    for (second_start, second_end) in coverage(second) {
      let overlap = first_end.min(second_end) - first_start.max(second_start);
      if overlap > angular {
        shared += overlap;
      } else if angle_apart(first_end, second_start) <= angular {
        touch = touch.or(Some(first_end));
      } else if angle_apart(second_end, first_start) <= angular {
        touch = touch.or(Some(second_end));
      } else if overlap > 0.0 {
        // An overlap shorter than the tolerance is still an overlap: one arc's sweep sits inside the
        // other's, end to end inside it. It is indistinguishable from a point, so it is reported as
        // one — the midpoint of the shared interval lies on both by construction. Falling through to
        // `None` here would contradict the distance between the same two arcs, which is zero.
        //
        // Averaging is safe across the seam because `coverage` splits a sweep that crosses `0`/`TAU`
        // into two intervals before this loop ever sees it: both ends of a shared interval are always
        // clipped from the same side, so their midpoint is a real shared angle and not the middle of
        // the circle. Splitting is what makes the average meaningful; it is not an optimization.
        touch = touch.or(Some(
          0.5 * (first_start.max(second_start) + first_end.min(second_end)),
        ));
      }
    }
  }
  if shared > angular {
    return Intersections::Coincident;
  }
  match touch {
    Some(angle) => Intersections::Point(Point2::new(
      first.center().x + radius * angle.cos(),
      first.center().y + radius * angle.sin(),
    )),
    None => Intersections::None,
  }
}

/// An arc's sweep as intervals of absolute angle in `[0, TAU]`, split where it crosses the seam. A
/// full turn is the whole circle and needs no split.
fn coverage(arc: Arc) -> Vec<(f64, f64)> {
  let sweep = arc.sweep();
  if sweep.abs() >= TAU {
    return vec![(0.0, TAU)];
  }
  let start = arc.start_angle().rem_euclid(TAU);
  // A negative sweep runs *backwards* from the start angle, so the angles it covers are the interval
  // that ends there rather than the one that begins there. Reading it as positive would answer for a
  // quarter of the circle the arc never visits.
  let (low, high) = if sweep >= 0.0 {
    (start, start + sweep)
  } else {
    (start + sweep, start)
  };
  if low < 0.0 {
    vec![(0.0, high), (low + TAU, TAU)]
  } else if high > TAU {
    vec![(low, TAU), (0.0, high - TAU)]
  } else {
    vec![(low, high)]
  }
}

/// The shortest unsigned angle between two angles, in radians, in `[0, PI]`.
fn angle_apart(first: f64, second: f64) -> f64 {
  ((second - first + PI).rem_euclid(TAU) - PI).abs()
}

/// Whether a parameter along a line lies within that line's own length.
///
/// `parameter` is a distance from the line's start, in millimetres, along its unit direction, and
/// `length` is the line's length, in millimetres — so the slack that forgives a parameter just past an
/// end is a **distance** too: the kernel's numerical band, the same number [`line_arc`] compares the
/// line-to-circle gap against.
///
/// It is deliberately not `band / length`. That is a fraction, and comparing a distance in millimetres
/// against it makes the forgiveness depend on the segment's length: at the shipped policy
/// (`TolerancePolicy::uniform(0.01)`, numerical band `1e-6` mm) a 2 µm segment is read as spanning
/// `0.45` mm of its own extension, so a circle `0.4` mm away is reported as crossing it. Task 119 T2
/// measured eight such pairs in `kicad-2l-simple`'s copper — two-to-four-micrometre segments of doubled
/// strokes against 0.25 mm cap circles — and those only ever surfaced through a caller that scanned
/// far enough to ask; the same defect produced closer false crossings too, which is why fixing this
/// comparison removes four vertices from `top` and eighteen from `bottom`.
///
/// The other end test in this file, [`line_line`]'s, was already in the right units: its parameters are
/// fractions of the two segments and so is its slack, `band / length`, a fraction against a fraction.
fn param_inside(parameter: f64, length: f64, tolerance: crate::TolerancePolicy) -> bool {
  let slack = if length > 0.0 { eps_of(tolerance) } else { 0.0 };
  parameter >= -slack && parameter <= length + slack
}

/// Whether `point` lies on `arc`'s own sweep, within `tolerance` millimetres of its radius.
fn arc_contains_angle(arc: Arc, point: Point2, tolerance: crate::TolerancePolicy) -> bool {
  let radius = arc.radius();
  let eps = eps_of(tolerance);
  if (point.distance_to(arc.center()) - radius).abs() > eps {
    return false;
  }
  let angular = if radius > 0.0 {
    eps / radius + 1.0e-12
  } else {
    1.0e-12
  };
  let angle = (point - arc.center()).angle();
  let sweep = arc.sweep();
  let (start, span) = if sweep >= 0.0 {
    (arc.start_angle(), sweep)
  } else {
    (arc.start_angle(), -sweep)
  };
  let forward = if sweep >= 0.0 {
    (angle - start).rem_euclid(TAU)
  } else {
    (start - angle).rem_euclid(TAU)
  };
  forward <= span + angular || (TAU - forward) <= angular
}

/// Where `point` falls along `arc`, as a fraction of its sweep, for deterministic ordering.
fn arc_fraction(arc: Arc, point: Point2) -> f64 {
  let angle = (point - arc.center()).angle();
  let sweep = arc.sweep();
  let travelled = if sweep >= 0.0 {
    (angle - arc.start_angle()).rem_euclid(TAU)
  } else {
    (arc.start_angle() - angle).rem_euclid(TAU)
  };
  if sweep == 0.0 {
    0.0
  } else {
    travelled / sweep.abs()
  }
}
