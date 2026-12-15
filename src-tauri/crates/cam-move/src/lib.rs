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

  /// Half the included angle of a cone, in radians. Zero for a cylinder, whose radius never grows.
  pub fn half_angle(self) -> f64 {
    match self {
      Self::Cylinder { .. } => 0.0,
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
}

/// Distances closer than this are a tie, resolved by input order so the tour never depends on
/// anything but the segments themselves. The same figure the peck ordering uses.
const ORDERING_TIE: f64 = 1.0e-9;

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
pub fn ordered_by_proximity(segments: &[Segment]) -> Vec<Segment> {
  if segments.len() < 2 {
    return segments.to_vec();
  }
  let starts: Vec<Option<Point2>> = segments.iter().map(segment_start).collect();
  let ends: Vec<Option<Point2>> = segments.iter().map(segment_end).collect();
  let mut ordered: Vec<Segment> = Vec::with_capacity(segments.len());
  let mut visited = vec![false; segments.len()];

  // Segments without moves are placed first, in input order, and never enter the tour.
  let mut tour: Vec<usize> = Vec::new();
  for (index, start) in starts.iter().enumerate() {
    if start.is_none() {
      visited[index] = true;
      ordered.push(segments[index].clone());
    } else {
      tour.push(index);
    }
  }
  if tour.is_empty() {
    return ordered;
  }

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
  ordered.push(segments[current].clone());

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
    ordered.push(segments[current].clone());
  }
  ordered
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
