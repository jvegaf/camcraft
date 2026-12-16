//! The machining move vocabulary and move streams.
//!
//! This crate is the contract between the toolpath engine and the post-processor emitter: the
//! toolpath produces a [`MoveStream`], the emitter turns it into machine text. Keeping the
//! vocabulary here means neither side depends on the other, and each can be tested alone.
//!
//! Must not depend on `cam-post`, `cam-toolpath`, `cam-store` or any UI crate.

#![warn(missing_docs)]

use cam_geom::Point2;
use cam_units::{Angle, Length};

/// A position in machine space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point3 {
  /// X position, in millimetres.
  pub x: Length,
  /// Y position, in millimetres.
  pub y: Length,
  /// Z position, in millimetres. Positive is up; cutting depths are positive magnitudes.
  pub z: Length,
}

impl Point3 {
  /// The machine origin.
  pub const ORIGIN: Self = Self {
    x: Length::ZERO,
    y: Length::ZERO,
    z: Length::ZERO,
  };

  /// Build a position from millimetre components.
  pub const fn new(x: f64, y: f64, z: f64) -> Self {
    Self {
      x: Length::from_mm(x),
      y: Length::from_mm(y),
      z: Length::from_mm(z),
    }
  }

  /// The XY projection.
  pub fn xy(self) -> Point2 {
    Point2::new(self.x.mm(), self.y.mm())
  }
}

/// One machine movement.
///
/// The kinds are explicit rather than inferred from coordinates: "the Z went up, so this must be a
/// retract" is exactly the kind of guessing that produces a crash move in a real program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
  /// Positioning move at rapid rate, usually at clearance height.
  Rapid {
    /// Destination.
    to: Point3,
  },
  /// Cutting move at feed rate.
  Feed {
    /// Destination.
    to: Point3,
  },
  /// Circular cutting move in the XY plane at constant Z.
  ///
  /// Constant-Z is the contract, not a habit: a post-processor's arc blocks carry `[X][Y][I][J]` and no
  /// `[Z]`, so an arc that also descended would be emitted at one depth whatever its destination said.
  /// A curved move that descends is [`Move::Helix`].
  Arc {
    /// Destination.
    to: Point3,
    /// Arc centre in XY.
    center: Point2,
    /// True for counter-clockwise.
    ccw: bool,
  },
  /// A circular cutting move that **also descends**: the XY path is an arc about `center`, and its Z
  /// runs from where the move started to `to.z`.
  ///
  /// It is [`Move::Arc`]'s helical sibling, and it exists because a thread is one continuous descent
  /// around a circle: `Arc` is constant-Z by contract, so a helix cannot ride on it, and cutting one as
  /// a chord would put the vocabulary's limit into the program the machine runs (A7, D-M6-8).
  ///
  /// One helical move covers **at most one turn**. A move whose start and end XY are the same point is
  /// exactly one full revolution, which is the same reading [`Move::Arc`] already has — so a descent of
  /// several turns is several helical moves, one per revolution, and the last one carries the fraction
  /// of a turn that reaches the depth.
  Helix {
    /// Destination.
    to: Point3,
    /// Arc centre in XY.
    center: Point2,
    /// True for counter-clockwise.
    ccw: bool,
  },
  /// Lift to clearance. Distinct from a rapid so the emitter can use the retract block.
  Retract {
    /// Destination.
    to: Point3,
  },
}

impl Move {
  /// The position this move ends at.
  pub fn destination(self) -> Point3 {
    match self {
      Self::Rapid { to }
      | Self::Feed { to }
      | Self::Arc { to, .. }
      | Self::Helix { to, .. }
      | Self::Retract { to } => to,
    }
  }
}

/// The shape of a tool's cutting end, which decides the footprint a move sweeps.
///
/// A move's footprint is not a property of the move: a cylinder sweeps the same width at every depth,
/// while a V-bit's radius grows with depth below its tip. Carrying the shape next to the moves keeps the
/// tool joined to the geometry that uses it (M5 S2) and lets the simulation sweep the shape a program
/// would really cut (M6 A8). The emitter ignores it: a post-processor has no block that states a tool's
/// shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToolShape {
  /// A cylindrical cutter: one radius at every depth.
  Cylinder {
    /// Cutting diameter.
    diameter: Length,
  },
  /// A V-bit: a cone whose radius grows with depth below the tip.
  VBit {
    /// Full included angle of the cone, measured across the tip.
    included_angle: Angle,
    /// Width of the flat at the tip; zero for a sharp point.
    flat_diameter: Length,
  },
  /// A ball-nose cutter: a hemisphere whose radius is half the cutting diameter, so the footprint
  /// grows with depth below the tip until it reaches the full radius at the hemisphere's equator.
  BallNose {
    /// Cutting diameter, whose half is the hemisphere's radius.
    diameter: Length,
  },
  /// A corner-radius (bull-nose) cutter: a flat bottom with a rounded corner of `tip_radius`.
  ///
  /// The footprint is flat out to `diameter/2 − tip_radius`, then rounds along the fillet up to
  /// the full radius; a `tip_radius` of zero degenerates to the cylinder it is.
  CornerRadius {
    /// Cutting diameter.
    diameter: Length,
    /// The fillet's radius, never wider than half the diameter.
    tip_radius: Length,
  },
}

impl ToolShape {
  /// A cylindrical cutter of `diameter`.
  pub const fn cylinder(diameter: Length) -> Self {
    Self::Cylinder { diameter }
  }

  /// A V-bit with an `included_angle` and a `flat_diameter` tip.
  pub const fn v_bit(included_angle: Angle, flat_diameter: Length) -> Self {
    Self::VBit {
      included_angle,
      flat_diameter,
    }
  }

  /// A ball-nose cutter of `diameter`, whose hemisphere's radius is `diameter/2`.
  pub const fn ball_nose(diameter: Length) -> Self {
    Self::BallNose { diameter }
  }

  /// A corner-radius cutter of `diameter` with a `tip_radius` fillet.
  pub const fn corner_radius(diameter: Length, tip_radius: Length) -> Self {
    Self::CornerRadius {
      diameter,
      tip_radius,
    }
  }

  /// Half the included angle of a cone, in radians. Zero for a cutter whose radius never grows
  /// with a cone's slope — a cylinder, a ball nose and a corner radius all answer zero, because
  /// none of them is a cone; their footprints are their own arms of [`ToolShape::radius_at`].
  pub fn half_angle(self) -> f64 {
    match self {
      Self::Cylinder { .. } | Self::BallNose { .. } | Self::CornerRadius { .. } => 0.0,
      Self::VBit { included_angle, .. } => (included_angle.radians() / 2.0).max(0.0),
    }
  }

  /// The radius of the footprint `depth_below_tip` millimetres below the tip.
  ///
  /// A negative or non-finite depth is read as zero: the tool cannot be above its own tip, and the
  /// answer must stay finite where a caller hands in a surface it did not clamp.
  pub fn radius_at(self, depth_below_tip: f64) -> f64 {
    let depth = if depth_below_tip.is_finite() {
      depth_below_tip.max(0.0)
    } else {
      0.0
    };
    match self {
      Self::Cylinder { diameter } => (diameter.mm() / 2.0).max(0.0),
      Self::VBit { flat_diameter, .. } => {
        (flat_diameter.mm() / 2.0).max(0.0) + depth * self.half_angle().tan()
      }
      Self::BallNose { diameter } => {
        // A sphere of radius r: the cross-section at depth d below the tip is a circle of
        // radius sqrt(r² − (r−d)²), growing until it reaches r at the equator (d = r) and
        // staying there, because above the hemisphere the tool's shank is the cylinder of the
        // same radius.
        let radius = (diameter.mm() / 2.0).max(0.0);
        if depth >= radius {
          radius
        } else {
          (radius * radius - (radius - depth) * (radius - depth))
            .max(0.0)
            .sqrt()
        }
      }
      Self::CornerRadius {
        diameter,
        tip_radius,
      } => {
        // Flat out to the fillet's shoulder, then the fillet's own circle up to the full radius.
        let radius = (diameter.mm() / 2.0).max(0.0);
        let fillet = tip_radius.mm().min(radius).max(0.0);
        let flat = radius - fillet;
        if depth >= fillet {
          radius
        } else {
          flat + (fillet * fillet - (fillet - depth) * (fillet - depth))
            .max(0.0)
            .sqrt()
        }
      }
    }
  }

  /// How far above its tip the tool's own surface first reaches `radius`.
  ///
  /// This is the quantity a sweep needs. A cone at tip depth `d` removes material at horizontal
  /// distance `x` down to `d − rise(x)`, and reaches nothing at all where `rise(x) ≥ d`; a cylinder is
  /// vertical, so it reaches its own radius at the tip itself and removes the full depth everywhere
  /// inside its footprint.
  pub fn rise_at_radius(self, radius: f64) -> f64 {
    if !radius.is_finite() {
      return f64::INFINITY;
    }
    match self {
      Self::Cylinder { .. } => 0.0,
      Self::VBit { flat_diameter, .. } => {
        let slope = self.half_angle().tan();
        if slope <= 0.0 {
          return f64::INFINITY;
        }
        ((radius - (flat_diameter.mm() / 2.0).max(0.0)) / slope).max(0.0)
      }
      Self::BallNose { diameter } => {
        // The sphere's own inverse: the surface first reaches `radius` at
        // d = r − sqrt(r² − radius²); beyond the full radius it reaches nothing at all.
        let sphere = (diameter.mm() / 2.0).max(0.0);
        if radius <= 0.0 {
          0.0
        } else if radius >= sphere {
          f64::INFINITY
        } else {
          sphere - (sphere * sphere - radius * radius).max(0.0).sqrt()
        }
      }
      Self::CornerRadius {
        diameter,
        tip_radius,
      } => {
        // Flat across the bottom (rise zero), then the fillet's inverse, and nothing at all
        // reaches past the full radius.
        let full = (diameter.mm() / 2.0).max(0.0);
        let fillet = tip_radius.mm().min(full).max(0.0);
        let flat = full - fillet;
        if radius <= flat {
          0.0
        } else if radius >= full {
          f64::INFINITY
        } else {
          fillet - (fillet * fillet - (radius - flat) * (radius - flat))
            .max(0.0)
            .sqrt()
        }
      }
    }
  }
}

/// One toolpath: a run of moves with a single tool and feed rates.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
  /// Name, emitted as a comment and used in reports.
  pub name: String,
  /// Tool number.
  pub tool_number: u32,
  /// The shape of the tool that cuts these moves.
  ///
  /// The emitter ignores it — a post-processor has no block that states a tool's shape — but the
  /// simulation needs the footprint a move sweeps, and taking it from the segment keeps the tool
  /// joined to the moves that use it (M5 S2). It was a bare diameter until M6 needed a V-bit's cone.
  pub tool: ToolShape,
  /// Cutting feed rate in millimetres per minute: the unit the program's `F` word carries.
  pub feed_rate: f64,
  /// Plunge feed rate in millimetres per minute.
  pub plunge_rate: f64,
  /// Spindle speed in rpm.
  pub spindle_speed: u32,
  /// The moves, in order.
  pub moves: Vec<Move>,
}

/// A whole program: the segments to emit, plus the machine's clearance references.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoveStream {
  /// Segments, emitted in order.
  pub segments: Vec<Segment>,
  /// Safe Z height.
  pub safe_z: Length,
  /// Machine home position in XY, used by the header and footer blocks.
  pub home: Point2,
}

impl MoveStream {
  /// An empty stream for a machine whose clearance height is `safe_z`.
  pub fn new(safe_z: Length, home: Point2) -> Self {
    Self {
      segments: Vec::new(),
      safe_z,
      home,
    }
  }

  /// Number of moves across every segment.
  pub fn move_count(&self) -> usize {
    self
      .segments
      .iter()
      .map(|segment| segment.moves.len())
      .sum()
  }

  /// True when there is nothing to emit.
  pub fn is_empty(&self) -> bool {
    self.move_count() == 0
  }

  /// The same program with its segments stably grouped by tool (O18, S9).
  ///
  /// The emitter's only tool key is [`Segment::tool_number`]: it fires a `TOOLCHANGE` when the
  /// number changes and nothing else. A composer that lists T1, T2 and T1 again therefore emits
  /// two changes and splits the T1 work across two tool blocks, which is a change the machine
  /// stops for and a block the operator sees twice. Grouping keeps the groups in the order each
  /// tool **first appears** and the segments of a group in their listing order, so the cut order
  /// the composer chose between different tools is never changed: `[T2, T1]` stays T2 then T1
  /// (R1-001, R3-001), a drills-then-cutout program stays drills-then-cutout whatever the
  /// numbers, and a stream that is already grouped comes back unchanged.
  pub fn grouped_by_tool(&self) -> MoveStream {
    // First appearance order of each tool, then a stable partition onto it.
    let mut tool_order: Vec<u32> = Vec::new();
    for segment in &self.segments {
      if !tool_order.contains(&segment.tool_number) {
        tool_order.push(segment.tool_number);
      }
    }
    let mut segments: Vec<&Segment> = self.segments.iter().collect();
    // `sort_by_key` is stable: segments that share a tool keep the order the composer listed
    // them in, and the key is the tool's first-appearance position, never the number itself,
    // so a falling numeric order is not reordered into a rising one.
    segments.sort_by_key(|segment| {
      tool_order
        .iter()
        .position(|tool| *tool == segment.tool_number)
        .expect("every tool number was collected from these segments")
    });
    MoveStream {
      segments: segments.into_iter().cloned().collect(),
      safe_z: self.safe_z,
      home: self.home,
    }
  }

  /// Total cutting length in XY, ignoring rapids and retracts.
  ///
  /// A helix is measured **along its own circle** rather than by its chord, which is the one place this
  /// number is not a chord: a full revolution's destination is its start point, so a chord would report
  /// a thread — nothing but full revolutions — as zero millimetres of cutting. An arc keeps the chord it
  /// has always been measured as, because that number is pinned by every report written before helixes
  /// existed.
  pub fn cut_length(&self) -> Length {
    let mut total = 0.0;
    for segment in &self.segments {
      let mut previous: Option<Point3> = None;
      for movement in &segment.moves {
        let destination = movement.destination();
        if let Some(from) = previous {
          match movement {
            Move::Feed { .. } | Move::Arc { .. } => {
              total += from.xy().distance_to(destination.xy());
            }
            Move::Helix { center, ccw, .. } => {
              let radius = center.distance_to(destination.xy());
              total += radius * sweep_of(from.xy(), destination.xy(), *center, *ccw).abs();
            }
            Move::Rapid { .. } | Move::Retract { .. } => {}
          }
        }
        previous = Some(destination);
      }
    }
    Length::from_mm(total)
  }

  /// Total travel length of the rapids and retracts, in millimetres, in three dimensions (O20,
  /// S16).
  ///
  /// The cutting half of the distance story is [`MoveStream::cut_length`]; this is the other half:
  /// every `Rapid` and `Retract`, measured as the straight three-dimensional distance from where the
  /// move starts to where it ends, so a retract 6 mm above the cut counts 6 mm and not nothing. The
  /// walk starts at the stream's home at its clearance height, so the entry rapid the composer did
  /// not record — the one that reaches the first move from home — is counted too, the same figure
  /// the segment ordering computes by hand.
  pub fn travel_length(&self) -> Length {
    let mut total = 0.0;
    let mut previous: Option<Point3> = Some(self.entry_point());
    for segment in &self.segments {
      for movement in &segment.moves {
        let destination = movement.destination();
        if let Some(from) = previous {
          match movement {
            Move::Rapid { .. } | Move::Retract { .. } => {
              total += distance3_mm(from, destination);
            }
            Move::Feed { .. } | Move::Arc { .. } | Move::Helix { .. } => {}
          }
        }
        previous = Some(destination);
      }
    }
    Length::from_mm(total)
  }

  /// The machine time the stream costs, in seconds (O20, S16).
  ///
  /// Every move is measured along the path the tool follows and divided by the rate that drives it:
  /// a cutting `Feed` and every `Arc` at the segment's feed rate, a `Feed` that also descends (a
  /// plunge) at the plunge rate, a `Helix` along its own helix at the feed rate, and every `Rapid`
  /// and `Retract` — which carry no rate of their own — also at the feed rate. No rapid rate is
  /// recorded anywhere in the model, and inventing one would publish a number nobody measured, so
  /// the feed rate stands in as the conservative, slowest reading of the machine's rapid.
  ///
  /// The walk starts at the stream's home at its clearance height, so the entry rapid the composer
  /// did not record is timed too, the same figure [`MoveStream::travel_length`] measures.
  ///
  /// A move whose driving rate is missing or unusable (zero, negative, not finite) adds no time: the
  /// tool library is what records the rates and the generator refuses a tool without them, so a
  /// stream that reaches here with one was not produced by that path and has no honest duration —
  /// its length still counts in [`MoveStream::cut_length`] and [`MoveStream::travel_length`].
  pub fn seconds_for(&self) -> f64 {
    let mut seconds = 0.0;
    let mut previous: Option<Point3> = Some(self.entry_point());
    for segment in &self.segments {
      let feed = usable_rate(segment.feed_rate);
      let plunge = usable_rate(segment.plunge_rate);
      for movement in &segment.moves {
        let destination = movement.destination();
        if let Some(from) = previous {
          let cost = match movement {
            Move::Rapid { .. } | Move::Retract { .. } => {
              move_seconds(distance3_mm(from, destination), feed)
            }
            Move::Feed { to, .. } => {
              let length = distance3_mm(from, *to);
              let descends = (to.z.mm() - from.z.mm()).abs() > Z_CHANGE_EPSILON;
              move_seconds(length, if descends { plunge } else { feed })
            }
            Move::Arc { to, center, ccw } => {
              // The arc is priced along its own circle, the way `cut_length` measures it (R3-002):
              // its chord is not the path the tool follows, and a full revolution's chord is zero.
              let radius = center.distance_to(to.xy());
              let arc = radius * sweep_of(from.xy(), to.xy(), *center, *ccw).abs();
              move_seconds(arc, feed)
            }
            Move::Helix { center, ccw, .. } => {
              let radius = center.distance_to(destination.xy());
              let arc = radius * sweep_of(from.xy(), destination.xy(), *center, *ccw).abs();
              let rise = (destination.z.mm() - from.z.mm()).abs();
              move_seconds((arc * arc + rise * rise).sqrt(), feed)
            }
          };
          seconds += cost;
        }
        previous = Some(destination);
      }
    }
    seconds
  }
}

/// Distances closer than this are a tie, resolved by input order so the tour never depends on
/// anything but the segments themselves. The same figure the peck ordering uses.
const ORDERING_TIE: f64 = 1.0e-9;

impl MoveStream {
  /// Where the walk over this stream's moves starts: home, at the clearance height.
  fn entry_point(&self) -> Point3 {
    Point3::new(self.home.x, self.home.y, self.safe_z.mm())
  }
}

/// Two Z values this far apart are a descent, not rounding noise on a constant-Z move.
const Z_CHANGE_EPSILON: f64 = 1.0e-9;

/// A rate the time arithmetic may divide by: `None` when the segment carries no usable one.
fn usable_rate(rate: f64) -> Option<f64> {
  if rate.is_finite() && rate > 0.0 {
    Some(rate)
  } else {
    None
  }
}

/// The seconds a move of `length_mm` costs at `rate`, or none when there is no usable rate.
fn move_seconds(length_mm: f64, rate: Option<f64>) -> f64 {
  match rate {
    Some(rate) if length_mm.is_finite() => length_mm / rate * 60.0,
    _ => 0.0,
  }
}

/// The straight three-dimensional distance between two machine points, in millimetres.
fn distance3_mm(from: Point3, to: Point3) -> f64 {
  let dx = to.x.mm() - from.x.mm();
  let dy = to.y.mm() - from.y.mm();
  let dz = to.z.mm() - from.z.mm();
  (dx * dx + dy * dy + dz * dz).sqrt()
}

/// The XY a segment's run of moves starts at: where the tool travels to enter it.
fn segment_start(segment: &Segment) -> Option<Point2> {
  segment.moves.first().map(|move_| move_.destination().xy())
}

/// The XY it ends at: where the tool sits before travelling to the next segment.
fn segment_end(segment: &Segment) -> Option<Point2> {
  segment.moves.last().map(|move_| move_.destination().xy())
}

/// The segments reordered nearest-neighbour, seeded at the lowest-Y-then-lowest-X start point
/// (O18, S8).
///
/// Ordering is decided on the planned geometry — the first move's destination is where the tool
/// travels to enter a segment, the last move's destination is where it sits before travelling
/// on — the way the peck ordering decides on the document centre the user drew. The seed is a
/// property of that geometry, not of the listing order, and every tie is resolved by input
/// index, so identical input produces an identical order (E2.2). Reordering never touches a
/// segment's moves: the move count is a property of the segments, not of the order they are cut
/// in. A segment with no moves has no geometry to order by: it costs no travel, so it keeps its
/// listing place at the front, in input order.
pub fn ordered_by_proximity(segments: Vec<Segment>) -> Vec<Segment> {
  if segments.len() < 2 {
    return segments;
  }
  let starts: Vec<Option<Point2>> = segments.iter().map(segment_start).collect();
  let ends: Vec<Option<Point2>> = segments.iter().map(segment_end).collect();

  // The order is decided entirely on indices: no `Segment` is cloned, moved or touched while the
  // tour is walked, whatever its length.
  let mut order: Vec<usize> = Vec::with_capacity(segments.len());
  let mut visited = vec![false; segments.len()];

  // Segments without moves are placed first, in input order, and never enter the tour.
  let mut tour: Vec<usize> = Vec::new();
  for (index, start) in starts.iter().enumerate() {
    if start.is_none() {
      order.push(index);
    } else {
      tour.push(index);
    }
  }
  if !tour.is_empty() {
    // Seed: the lowest-Y-then-lowest-X start point among the tour, ties by input index.
    let mut current = tour[0];
    for &index in &tour {
      let candidate = starts[index].expect("a tour segment has a start");
      let best = starts[current].expect("a tour segment has a start");
      let lower_y = candidate.y < best.y - ORDERING_TIE;
      let same_y = (candidate.y - best.y).abs() <= ORDERING_TIE;
      let lower_x = candidate.x < best.x - ORDERING_TIE;
      let same_x = (candidate.x - best.x).abs() <= ORDERING_TIE;
      if lower_y || (same_y && lower_x) || (same_y && same_x && index < current) {
        current = index;
      }
    }
    visited[current] = true;
    order.push(current);

    for _ in 1..tour.len() {
      let from = ends[current].expect("a tour segment has an end");
      let mut nearest: Option<usize> = None;
      let mut distance = f64::INFINITY;
      for &index in &tour {
        if visited[index] {
          continue;
        }
        let candidate = from.distance_to(starts[index].expect("a tour segment has a start"));
        let replace = match nearest {
          None => true,
          Some(existing) => {
            candidate < distance - ORDERING_TIE
              || ((candidate - distance).abs() <= ORDERING_TIE && index < existing)
          }
        };
        if replace {
          nearest = Some(index);
          distance = candidate;
        }
      }
      current = nearest.expect("the tour is left to visit inside the loop");
      visited[current] = true;
      order.push(current);
    }
  }

  // The permutation is applied once, at the end, by moving each segment out of its slot: no
  // `Segment` is cloned, whatever the tour's length.
  let mut slots: Vec<Option<Segment>> = segments.into_iter().map(Some).collect();
  order
    .into_iter()
    .map(|index| slots[index].take().expect("every index is placed exactly once"))
    .collect()
}

/// The signed angle a circular move sweeps from `from` to `to` about `center`.
///
/// The ends of an arc the move does not state are read the one way an arc can be read: a move whose
/// destination is its start point is **one** full turn in the direction it is going, which is the same
/// reading the sweep and the preview take.
fn sweep_of(from: Point2, to: Point2, center: Point2, ccw: bool) -> f64 {
  let start = (from.y - center.y).atan2(from.x - center.x);
  let end = (to.y - center.y).atan2(to.x - center.x);
  let mut delta = end - start;
  if ccw {
    while delta <= 0.0 {
      delta += std::f64::consts::TAU;
    }
  } else {
    while delta >= 0.0 {
      delta -= std::f64::consts::TAU;
    }
  }
  delta
}
