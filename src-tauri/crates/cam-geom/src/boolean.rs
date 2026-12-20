//! The arrangement behind [`crate::region::Region::normalize`].
//!
//! Normalization is what makes a boundary list honest again: the boundaries are split at every
//! transversal crossing, the pieces are classified by the parity of the material beside them, and the
//! survivors are chained back into closed contours that no longer cross.
//!
//! # Why the walk is not [`crate::chain`]
//!
//! [`crate::chain`] matches one piece's end to the next piece's start within a tolerance and takes the
//! first piece that matches. That is right for loose segments and wrong here: every crossing produces
//! a point where four pieces meet, and the greedy match happily joins a piece to its own boundary's
//! continuation, reproducing the input — a region *with* crossings, which is the one thing
//! normalization exists to remove. The survivors are therefore chained by walking the arrangement:
//! each piece is oriented with the material on its left, and at a shared point the walk continues with
//! the piece that comes next clockwise, which keeps the material on that side and turns at the
//! crossing instead of passing through it.
//!
//! # What is kept exact
//!
//! A piece of an arc is an arc (A8): splitting only changes an arc's start angle and sweep, never its
//! centre or radius, and a reversal only negates the sweep. Flattening happens in exactly one place —
//! a piece whose arc the contour model's bulge cannot hold — and it is reported, never hidden.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::f64::consts::TAU;

use crate::arc::Arc;
use crate::contour::Contour;
use crate::intersect::{intersect, Intersections};
use crate::point::{Bounds, Point2, Vec2};
use crate::region::{Normalized, Region};
use crate::segment::{LineSeg, Segment};
use crate::winding::{classify, winding_number, Membership};
use crate::GeomError;

/// How close to a segment's own end an intersection may sit before it stops counting as a split.
const FRACTION_EPSILON: f64 = 1.0e-9;

/// How far a bend shifts its end's direction, in radians. Small enough to leave genuine angular
/// differences alone, large enough to separate the two ends of a tangency, whose directions agree
/// exactly and would otherwise be ordered by nothing but their index.
const ANGLE_TIE_BREAK: f64 = 1.0e-12;

/// The first distance a side probe steps away from a piece, as a fraction of the piece's length.
///
/// Relative on purpose: a long piece has to be probed far from its own ends before the answer means
/// anything.
const PROBE_STEP: f64 = 1.0e-5;

/// The smallest distance a side probe may step away from a piece, in millimetres.
///
/// This is an *arithmetic* floor, not a tolerance: `f64` carries about 1e-13 mm of absolute noise at
/// job-scale coordinates, so a probe a nanometre out is still a real measurement and a probe a picometre
/// out is noise. It is deliberately **not** the policy's resolution. A resolution of, say, one
/// micrometre says the arrangement will not distinguish two pieces that close; it says nothing about how
/// finely a probe may look, and flooring the probe at the resolution makes the first probe skip a gap
/// the arrangement can see perfectly well — measured on the two-squares-a-gap-and-a-half-epsilon fixture,
/// which turns from "two contours" into "gap filled".
const PROBE_FLOOR: f64 = 1.0e-9;

/// How close a probe must be to its own boundary before the skipped-boundary winding falls back to the
/// angle sum. This is arithmetic, not the membership band: at job-scale coordinates the angle sum is
/// conditioned far beyond a picometre, so only a point essentially on the boundary (where there is no
/// side to count) needs the original walk. It is deliberately far below the numerical band, because
/// probes sit a fraction of a piece from the piece and are routinely inside that micrometre.
const WINDING_FALLBACK_BAND: f64 = 1.0e-12;

/// How much farther each retry steps, when the first probe landed inside some boundary's band.
const PROBE_GROWTH: f64 = 16.0;

/// How many probe distances are tried before the arrangement is declared unresolvable.
const PROBE_TRIES: usize = 5;

/// How far apart two boundaries may be and still be the same edge of the arrangement, in resolutions.
///
/// A cap contributed twice and two boundaries that meet at a shallow angle are within a couple of
/// resolutions of each other by construction (the corpus' joined strokes land 0.24 to 1.1 resolutions
/// apart), and at that scale the two curves are indistinguishable. Treating them as two boundaries
/// leaves a strip no probe can resolve and vertices no walk can chain, so the band decides which
/// piece owns the edge.
///
/// # Measured at three, kept at two (task 122)
///
/// **The case for three, measured.** `kicad-4l-pours/silk-top.gbr` commands 50422/50423 are two
/// consecutive strokes on a 5 µm cap radius whose bend is **1.63°**: by `2 · r · sin(θ/2)` their two cap
/// corners are **142.328 nm** apart, and the sliver between their bodies' side lines is
/// `r · θ/2 · sin θ` = **2.026 nm** wide — against a **2.000 nm** band. Every route the kernel has for
/// that sliver is closed: `drop_doubled_edges` cannot call it the same edge as the other stroke's side
/// (2.026 > 2.000) and `unclassified_nobody_carries` cannot carry it, so the two 71 nm tails stay, the
/// two cap corners remain two degree-1 ends, and the walk refuses with «the arrangement revisits a
/// piece». The band misses the case by **26 pm**. `silk-bottom` commands 36765/36766 are the same shape
/// at 1.626° / 141.894 nm / 2.013 nm.
///
/// **The cost of three, measured — and it is why this constant is still two.** The band is global to
/// every boolean operation, so task 122 ran it at 3 and re-measured all 54 corpus artefacts, one board
/// at a time. The witness pair composes (1 boundary, 9 vertices, 0.001181266 and 0.002377660 mm²) and
/// **two copper layers of `kicad-2l-simple` stop composing**: `top` refuses at command 842 and loses
/// **482.19687196320746 mm²**, `bottom` refuses at command 5100 and loses **901.4134638034379 mm²** —
/// both parse today and both refuse at 3, which is a strictly worse answer for the smallest board in
/// the corpus. At the kernel level `boolean_no_probe_envelope` fails too: an intersection strip exactly
/// one band wide is **erased** (an empty result for 3e-9 mm²) instead of refused with «the arrangement
/// is finer than the tolerance can resolve». And **not one** of the seven layers that never finish was
/// unblocked by it — `kicad-4l-pours/silk-top`, the witness's own layer, still answers nothing in 118 s.
///
/// So the 2.026 nm wedge is the right question answered at the wrong scope: a number that decides every
/// edge identity in every operation cannot be widened to rescue one pair whose layer does not compose
/// anyway. The decision is recorded in `odd/tasks/122-arrangement-fallback-cost.md`; the witness that
/// fails below it is `tests/near_miss_cap_pair.rs`, `#[ignore]`d with this measurement as its reason.
const COINCIDENCE_BAND: f64 = 2.0;

/// How long a piece a cut must leave on each side of itself, in resolutions.
///
/// [`assemble`] welds two piece ends into one vertex when they are within the resolution, so a cut that
/// leaves a piece shorter than the weld band does not produce a piece at all: its two ends are one
/// vertex and the walk refuses with "a surviving piece begins and ends at the same point". Three weld
/// bands leaves the shorter piece three times clear of that collapse, which is where it stops being a
/// numerical question and starts being geometry.
const SLIVER_GUARD: f64 = 3.0;

/// The narrowest the retry repair's window for a degree-1 pair may be, in resolutions.
///
/// Four weld bands: a repair that may only close what the welder already closed repairs nothing. The
/// window itself is the comparison tolerance — see [`combine_with_indexed`] — and this is the floor
/// under it.
const JOIN_LIMIT: f64 = 4.0;

/// The fractions of a piece at which the coincidence test samples it.
const COINCIDENCE_SAMPLES: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// The refusal a side probe makes when it cannot escape a coincidence band.
///
/// It is a *decision* the arrangement can answer — a piece the band swallows is one edge, not an
/// unresolvable layer — so it is named here and handled by folding, never propagated as fatal.
const UNRESOLVABLE: &str = "the arrangement is finer than the tolerance can resolve";

/// The farthest a near miss may be from the segment it is a miss for, in comparison tolerances.
///
/// [`near_miss_fraction`] rejects a miss beyond this, so it is also the absolute bound of what the
/// near-miss rule can reach. It is not a tuning knob: it is the number the rule compares against, and
/// [`near_miss_radius`] derives the index query's window from it.
const NEAR_MISS_MAX: f64 = 1.0e4;

/// How close a miss must be to the segment's *own* geometry, as a fraction of the distance from its
/// projection to the nearer end.
///
/// A junction is where two boundaries genuinely meet, so the miss is a thousandth of the piece on each
/// side of it: that is what tells "trying to meet in the middle" apart from "a distant point that
/// happens to project here". The projection splits the segment, so those two distances sum to its
/// length — each chord never exceeds the part of the arc it spans — and the smaller is at most half of
/// it. That is what turns this ratio into the length-dependent window of [`near_miss_radius`].
const NEAR_MISS_RATIO: f64 = 1.0e-3;

/// The distance within which an endpoint and a segment *end* are the same junction, in comparison
/// tolerances.
///
/// [`push_fractions`] records a tip-to-tip snap at this distance: farther than a crossing, which the
/// intersection logic has already handled, and no farther than this. It is the floor under
/// [`near_miss_radius`].
const NEAR_MISS_TOUCH: f64 = 2.0;

/// The distance within which two boundaries of the arrangement are the same edge.
///
/// It is `COINCIDENCE_BAND` times the arrangement's **numerical band** — `numerical_band`, the finer
/// of the computational resolution and the comparison tolerance — and the resolution is the right
/// scale on purpose. The band answers "can this arrangement tell these two boundaries apart at all"
/// — a question about the arithmetic it just did — and not "is the caller willing to call these one
/// edge", which is what the comparison tolerance answers. At the kernel's `1.0e-6` mm resolution the
/// band is **2 nm** (`2 * 1.0e-6` mm), four decades below the finest copper the corpus is made of
/// (12 µm) and seven above the `~1.0e-13` mm of `f64` noise at job-scale coordinates, so it is
/// neither geometry nor rounding. Scaled from `epsilon` instead it would be a minimum feature size:
/// 20 µm at the `0.01` mm floor — the arithmetic of the same factor, not the band this function
/// returns — which swallows the 12–150 µm copper the corpus is made of and drops the pieces as
/// doubled edges (task 117 L17 measured 61 % of one layer gone). Because it is taken from the
/// numerical band it is 2 nm at every tolerance the kernel ships, and no caller's comparison
/// tolerance can move it.
///
/// Exposed so the witness in `tests/near_miss_cap_pair.rs` asserts against the band this function
/// returns rather than a copy of its factors (task 122 review, R3-001/R2-002).
pub fn coincidence_band(tolerance: crate::TolerancePolicy) -> f64 {
  numerical_band(tolerance) * COINCIDENCE_BAND
}

/// The policy the arrangement answers its *numerical* questions under.
///
/// The arrangement asks two different questions, and ["numerical_band"] is the line between them:
///
/// * "Are these two descriptions of one boundary the same **edge**?" — a product decision, answered by
///   [`TolerancePolicy::epsilon`], which may be as coarse as the machine can hold a feature. It is the
///   number the caller chose and it stays the number the caller chose.
/// * "Is this crossing the **same crossing**, is this piece end the **same junction**, can a probe be
///   placed on this side at all, may this piece be cut here?" — questions about the arithmetic the
///   arrangement just performed. They are answered at [`TolerancePolicy::resolution`], the granularity
///   at which [`assemble`] welds two piece ends into one vertex, and never at `epsilon`.
///
/// The second family has to agree with that welding, because the walk is what turns the answers into
/// contours: a cut vetoed or coalesced by a coarser band than the weld leaves pieces the walk cannot
/// pair, and the layer is refused with `the arrangement revisits a piece`. That is measured, not
/// supposed — at `epsilon = 0.01` mm the old `3 * epsilon` sliver guard vetoed a crossing `25.106` µm
/// from a piece end, the piece stayed that much too long, the arc that would have continued the contour
/// was classified interior and dropped, two vertices of degree 1 remained and `top` refused (task 118
/// L5).
///
/// It is the **finer** of the two, because the ordering between them only holds one way: the resolution
/// may never be coarser than the comparison tolerance (see [`TolerancePolicy::resolution`]), so a caller
/// who compares at one nanometre gets a band no coarser than one nanometre, while a caller at the floor
/// gets the kernel's own micrometre. Folding the two into one number in either direction is the defect
/// this pair of names exists to remove.
fn numerical_band(tolerance: crate::TolerancePolicy) -> f64 {
  tolerance.numerical()
}

/// [`numerical_band`] as a policy, for the helpers that take one.
fn numerical(tolerance: crate::TolerancePolicy) -> crate::TolerancePolicy {
  tolerance.with_epsilon(numerical_band(tolerance))
}

/// A piece of a boundary, before it is classified.
#[derive(Clone, Copy, Debug)]
struct Cut {
  /// Index of the boundary the piece came from, in the region's own order.
  path: usize,
  /// The piece itself.
  segment: Segment,
}

/// Which side of a piece holds material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
  /// Material on the piece's left.
  Left,
  /// Material on the piece's right.
  Right,
  /// The same answer on both sides: the piece is an interior seam, not a boundary.
  Both,
  /// Nothing on either side: the piece bounds a slot of no material.
  Neither,
}

/// Which end of a piece an end refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EndAt {
  /// The piece's start.
  Start,
  /// The piece's end.
  End,
}

impl EndAt {
  /// A tie-break rank, so equal directions still sort deterministically.
  fn rank(self) -> u8 {
    match self {
      Self::Start => 0,
      Self::End => 1,
    }
  }
}

/// A vertex of the arrangement: a point, and the piece ends that meet there.
struct Vertex {
  point: Point2,
  ends: Vec<(usize, EndAt)>,
}

fn is_unchainable_error(err: &GeomError) -> bool {
  matches!(
    err,
    GeomError::EditRefused { reason }
      if *reason == "the arrangement revisits a piece, so its pieces cannot be chained closed"
        || *reason == "the arrangement does not close, so its pieces cannot be chained closed"
  )
}

/// The vertices of `pieces` with an odd number of ends, as [`assemble`] would count them.
///
/// Two ends are one vertex when the weld would merge them — the computational resolution — and never
/// when the caller's comparison tolerance would: a census taken at `epsilon` reports degree 2 where the
/// walk sees two degree-1 ends, and every repair keyed on this census then declines to run on a graph it
/// has just described wrongly (task 118 L5).
fn odd_degree_points(pieces: &[Segment], tolerance: crate::TolerancePolicy) -> Vec<Point2> {
  vertex_census(pieces, numerical(tolerance))
    .into_iter()
    .filter(|(_, degree)| degree % 2 == 1)
    .map(|(point, _)| point)
    .collect()
}

/// The vertices of `pieces` with how many piece ends each carries, welded the way [`assemble`] welds
/// them: two ends are one vertex when the weld band cannot tell them apart.
///
/// Both callers ask this of every piece end, so the lookup is a grid of that same band rather than a
/// scan of everything recorded so far. The scan it replaces was O(pieces²) and ran on the retry path
/// of every refused arrangement that found a near miss: **1.4 billion comparisons in 1.19 s** on a
/// 19,746-piece retry (task 122 L10), which is a per-merge cost and not the union tree's.
///
/// The answer is the one the scan gave. A vertex is stored in the cell of the point that created it,
/// and a query checks the three-by-three neighbourhood: a point within the band is at most one cell
/// away in each axis, because the cell *is* the band, so the grid cannot miss one. Where several
/// vertices are near, the scan returned the first inserted, which is the smallest index; the grid
/// takes the smallest index among its candidates for the same reason. Which point names a vertex, and
/// therefore the order of the census, is unchanged.
fn vertex_census(pieces: &[Segment], welding: crate::TolerancePolicy) -> Vec<(Point2, usize)> {
  let cell = welding.epsilon.max(1.0e-12);
  let mut vertices: Vec<(Point2, usize)> = Vec::new();
  let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
  for piece in pieces {
    for point in [piece.start_point(), piece.end_point()] {
      let cx = (point.x / cell).floor() as i64;
      let cy = (point.y / cell).floor() as i64;
      let mut found: Option<usize> = None;
      for dx in -1..=1 {
        for dy in -1..=1 {
          if let Some(bucket) = grid.get(&(cx + dx, cy + dy)) {
            for &index in bucket {
              if vertices[index].0.is_near(point, welding) {
                found = Some(match found {
                  Some(previous) if previous < index => previous,
                  _ => index,
                });
              }
            }
          }
        }
      }
      match found {
        Some(index) => vertices[index].1 += 1,
        None => {
          let index = vertices.len();
          vertices.push((point, 1));
          grid.entry((cx, cy)).or_default().push(index);
        }
      }
    }
  }
  vertices
}

fn snap_relevant_to_odd_degree(
  snap: (Point2, Point2),
  odd_points: &[Point2],
  tolerance: crate::TolerancePolicy,
) -> bool {
  let (endpoint, projection) = snap;
  odd_points.iter().any(|point| {
    endpoint.is_near(*point, tolerance)
      || projection.is_near(*point, tolerance)
      || endpoint == *point
      || projection == *point
  })
}

fn normalize_with(
  region: &Region,
  tolerance: crate::TolerancePolicy,
  detect_near_misses: bool,
) -> Result<Normalized, GeomError> {
  let mut cuts: Vec<Cut> = Vec::new();
  let mut re_cut = false;
  let mut near_miss_snaps: Vec<(Point2, Point2)> = Vec::new();
  for (path, boundary) in region.boundaries.iter().enumerate() {
    for (index, segment) in boundary.segments().into_iter().enumerate() {
      let fractions = cut_fractions(
        segment,
        region,
        path,
        index,
        tolerance,
        &mut re_cut,
        &mut near_miss_snaps,
        detect_near_misses,
      )?;
      for piece in split_at(segment, &fractions)? {
        cuts.push(Cut {
          path,
          segment: piece,
        });
      }
    }
  }

  // Nothing crossed, so nothing needs re-making: the input comes back in its own vertex order and
  // arc-exact (A4). Near-miss detection may still be needed even without geometric crossings.
  if !re_cut {
    return Ok(Normalized {
      region: region.clone(),
      flattened: false,
    });
  }

  let mut survivors: Vec<Segment> = Vec::with_capacity(cuts.len());
  for cut in cuts {
    match material_side(cut.segment, cut.path, region, tolerance, &near_miss_snaps)? {
      Side::Left => survivors.push(cut.segment),
      Side::Right => survivors.push(cut.segment.reversed()),
      Side::Both | Side::Neither => {}
    }
  }
  if survivors.is_empty() {
    return Err(GeomError::EditRefused {
      reason: "normalization leaves no material: the boundaries enclose none",
    });
  }

  // On near-miss retry, keep only snaps relevant to vertices that remain odd-degree without snaps,
  // so unrelated legitimate gaps are not welded. No odd-degree vertices means retain none.
  if detect_near_misses && !near_miss_snaps.is_empty() {
    let odd_points = odd_degree_points(&survivors, tolerance);
    if odd_points.is_empty() {
      near_miss_snaps.clear();
    } else {
      near_miss_snaps.retain(|snap| snap_relevant_to_odd_degree(*snap, &odd_points, tolerance));
    }
  }

  // A normalization walks one region, so every survivor belongs to the same side of the arrangement.
  let owners = vec![true; survivors.len()];
  let mut flattened = false;
  let valid_snaps = filter_valid_snaps(&survivors, &near_miss_snaps);
  let boundaries = assemble(&survivors, &owners, tolerance, &mut flattened, &valid_snaps)?;
  Ok(Normalized {
    region: Region { boundaries },
    flattened,
  })
}

/// Split every boundary at its crossings, keep the pieces that border material and chain them closed.
pub fn normalize(
  region: &Region,
  tolerance: crate::TolerancePolicy,
) -> Result<Normalized, GeomError> {
  if !tolerance.epsilon.is_finite()
    || tolerance.epsilon <= 0.0
    || !tolerance.resolution.is_finite()
    || tolerance.resolution <= 0.0
  {
    return Err(GeomError::EditRefused {
      reason: "normalization needs a positive, finite tolerance",
    });
  }

  match normalize_with(region, tolerance, false) {
    Ok(result) => Ok(result),
    Err(err) if is_unchainable_error(&err) => normalize_with(region, tolerance, true),
    Err(err) => Err(err),
  }
}

/// The fractional positions at which `segment` must be split, including both of its ends.
#[allow(clippy::too_many_arguments)]
fn cut_fractions(
  segment: Segment,
  region: &Region,
  skip_path: usize,
  skip_index: usize,
  tolerance: crate::TolerancePolicy,
  re_cut: &mut bool,
  near_miss_snaps: &mut Vec<(Point2, Point2)>,
  detect_near_misses: bool,
) -> Result<Vec<f64>, GeomError> {
  let mut fractions = vec![0.0_f64, 1.0];
  // A boundary is cut against itself as well. A contour that crosses itself is two loops wearing one
  // contour, and the parity rule cannot classify a piece until that crossing is a vertex; passing it
  // through as it arrived leaves a boundary whose signed area and whose material disagree. Including
  // the piece's own segments costs nothing: a segment meets itself only along its whole length, and a
  // meeting at an end is not a split.
  for (other_path, boundary) in region.boundaries.iter().enumerate() {
    // The piece itself is excluded *by identity*: compared with itself a segment is `Coincident`,
    // which would mark every region as crossed. Excluding by equality instead would also drop a
    // genuine doubled edge — the other contour's segments carry the same coordinates — and then an
    // untouched input would come back with both copies still in it.
    let others = boundary
      .segments()
      .into_iter()
      .enumerate()
      .filter(|(index, _)| !(other_path == skip_path && *index == skip_index))
      .map(|(_, segment)| segment);
    push_fractions(
      &mut fractions,
      segment,
      others,
      tolerance,
      re_cut,
      near_miss_snaps,
      detect_near_misses,
    );
  }
  Ok(dedup(&mut fractions, segment, tolerance))
}

/// Add the fractions where `segment` meets any of `others`.
///
/// Split out of [`cut_fractions`] so a set operation cuts one region's segments against another
/// region's boundaries as well as against its own, under the same crossing rules.
fn push_fractions(
  fractions: &mut Vec<f64>,
  segment: Segment,
  others: impl IntoIterator<Item = Segment>,
  tolerance: crate::TolerancePolicy,
  re_cut: &mut bool,
  near_miss_snaps: &mut Vec<(Point2, Point2)>,
  detect_near_misses: bool,
) {
  for other in others {
    {
      match intersect(segment, other, tolerance) {
        Intersections::None => {}
        // A tangent touch does not cross, but it is still a contact point in the arrangement: when two
        // boundaries meet without crossing (e.g. a disc tangent inside a rectangle edge), the shared
        // point must become a vertex so the pieces can be chained and classified correctly.
        Intersections::Tangent(point) => {
          if let Some(fraction) = interior_fraction(segment, point, tolerance) {
            *re_cut = true;
            fractions.push(fraction);
          }
        }
        // Two boundaries that overlap along a length are a doubled edge: neither the overlap's ends
        // nor its interior is an intersection *point*, so the split points are the other boundary's
        // own ends where they land inside this segment.
        Intersections::Coincident => {
          *re_cut = true;
          for point in [other.start_point(), other.end_point()] {
            if let Some(fraction) = interior_fraction(segment, point, tolerance) {
              fractions.push(fraction);
            }
          }
        }
        Intersections::Point(point) => {
          if let Some(fraction) = interior_fraction(segment, point, tolerance) {
            *re_cut = true;
            fractions.push(fraction);
          }
        }
        Intersections::Points(first, second) => {
          for point in [first, second] {
            if let Some(fraction) = interior_fraction(segment, point, tolerance) {
              *re_cut = true;
              fractions.push(fraction);
            }
          }
        }
      }
    }
    if !detect_near_misses {
      continue;
    }
    // An endpoint of the other boundary that passes very close to this segment, but not within
    // `tolerance`, is a near-miss junction: the arrangement has no vertex there, yet the pieces
    // around it cannot be chained consistently. Split at the projection and record the snap so the
    // endpoint and the projection become one vertex. Near-miss detection is only enabled when the
    // arrangement is otherwise unchainable, so legitimate gaps in well-formed arrangements are
    // never snapped.
    let endpoints = [
      (other.start_point(), other.end_point()),
      (other.end_point(), other.start_point()),
    ];
    for (endpoint, other_end) in endpoints {
      let projection_distance = match fraction_along(segment, endpoint) {
        Some(f) => endpoint.distance_to(point_at(segment, f)),
        None => continue,
      };
      let own_len = endpoint.distance_to(other_end);
      // Endpoint-to-endpoint near-miss: the endpoint is close to an endpoint of `segment`
      // (beyond epsilon but within a small multiple), forming a tip-to-tip junction that
      // vertex welding missed. Record a direct snap between the two endpoints.
      let eps = tolerance.epsilon;
      if projection_distance > eps && projection_distance <= eps * NEAR_MISS_TOUCH {
        for seg_end in [segment.start_point(), segment.end_point()] {
          let d = endpoint.distance_to(seg_end);
          if d > eps && d <= eps * NEAR_MISS_TOUCH {
            near_miss_snaps.push((endpoint, seg_end));
          }
        }
      }
      // A near-miss junction arises from a micro-edge perturbation: the endpoint's own adjacent
      // segment must be short relative to the projection gap. Normal vertices of separate closed
      // contours have adjacent edges much longer than a small gap and must not be snapped.
      if own_len > projection_distance * 10.0 {
        continue;
      }
      // If the endpoint is much closer to its own neighbor than to the projection, snapping would
      // collapse that segment rather than resolve a near-miss junction.
      if own_len * 10.0 < projection_distance {
        continue;
      }
      // Reject near-miss if the endpoint's segment (other) and the target segment are roughly
      // parallel: that indicates separate parallel contours with a consistent gap, not a genuine
      // near-miss junction. The original micro-edge case has a vertical micro-edge meeting a
      // horizontal edge (perpendicular), so it passes this check.
      let other_dir = other_end - endpoint;
      let segment_dir = segment.end_point() - segment.start_point();
      if other_dir.length_squared() > 0.0 && segment_dir.length_squared() > 0.0 {
        let dot = other_dir.dot(segment_dir);
        let other_len = other_dir.length();
        let segment_len = segment_dir.length();
        let cos_angle = (dot / (other_len * segment_len)).abs();
        if cos_angle > 0.9998 {
          // ~1 degree threshold
          continue;
        }
      }
      if let Some((fraction, projection)) = near_miss_fraction(segment, endpoint, tolerance) {
        *re_cut = true;
        fractions.push(fraction);
        near_miss_snaps.push((endpoint, projection));
      }
    }
  }
}

/// The projection of `point` onto `segment` as a near-miss junction, if it is one.
///
/// A near-miss is an endpoint that lies outside the coincidence band of the segment yet projects
/// into its interior, closer to that projection than the projection is to either end of the segment
/// and not within the band of the segment. That means the endpoint and the segment are trying to meet in
/// the middle, and the arrangement must connect them. Points already within `tolerance` are not
/// near-misses: the intersection logic and vertex welding handle them. The caller must also reject
/// snaps that would collapse the endpoint's own adjacent segments.
fn near_miss_fraction(
  segment: Segment,
  point: Point2,
  tolerance: crate::TolerancePolicy,
) -> Option<(f64, Point2)> {
  let fraction = fraction_along(segment, point)?;
  if fraction <= FRACTION_EPSILON || fraction >= 1.0 - FRACTION_EPSILON {
    return None;
  }
  let projection = point_at(segment, fraction);
  let distance = point.distance_to(projection);
  // The window is a *comparison* question — how far apart is a miss worth connecting — so it is stated
  // against `epsilon` and not against the arrangement's band. The band answers "are these one edge",
  // which is a different question with a different number.
  let eps = tolerance.epsilon;
  if distance <= eps {
    return None;
  }
  // Absolute cap: avoid welding legitimate clearances far above tolerance on long edges.
  if distance > eps * NEAR_MISS_MAX {
    return None;
  }
  if projection.is_near(segment.start_point(), tolerance)
    || projection.is_near(segment.end_point(), tolerance)
  {
    return None;
  }
  // Much closer to the projection than the projection is to either end of this segment.
  // A true near-miss junction in the interior, not a distant point whose projection happens to
  // fall inside.
  let to_start = projection.distance_to(segment.start_point());
  let to_end = projection.distance_to(segment.end_point());
  if distance < to_start * NEAR_MISS_RATIO && distance < to_end * NEAR_MISS_RATIO {
    Some((fraction, projection))
  } else {
    None
  }
}

/// The distance within which another segment can still be a near miss for `segment`.
///
/// This is the window the indexed query uses where the linear scan used "every sibling": a candidate
/// contributes nothing at all unless one of *its* ends is close enough to `segment` for
/// [`near_miss_fraction`] to take it, and that rule has three bounds, all of them here:
///
/// * the miss is no more than `epsilon * NEAR_MISS_MAX`;
/// * the miss is under `NEAR_MISS_RATIO` of the distance from its projection to *each* end, and those
///   two distances sum to the segment's length (each chord never exceeds the part of the arc it
///   spans), so the smaller is at most half of it and the miss is under
///   `length * NEAR_MISS_RATIO / 2`;
/// * the tip-to-tip branch of [`push_fractions`] needs the other end within `epsilon * NEAR_MISS_TOUCH`
///   of one of this segment's ends, which is the floor under both.
///
/// So the window is `min(epsilon * NEAR_MISS_MAX, length * NEAR_MISS_RATIO / 2)`, floored at
/// `epsilon * NEAR_MISS_TOUCH`. Every term is a number the rule itself compares against, which is what
/// makes this a superset of the linear scan rather than a guess: a candidate outside the window cannot
/// be acted on by the rule, and one inside it that the rule rejects — parallel, too far from the
/// projection, too near an end — is returned and filtered exactly as it was before.
fn near_miss_radius(segment: Segment, tolerance: crate::TolerancePolicy) -> f64 {
  let eps = tolerance.epsilon;
  (eps * NEAR_MISS_MAX)
    .min(segment.length() * NEAR_MISS_RATIO / 2.0)
    .max(eps * NEAR_MISS_TOUCH)
}

/// Where along `segment` a point sits, if it sits *on* it and away from both of its ends.
///
/// A meeting point at an end is not a split: the contour already changes vertex there, and cutting it
/// would leave a zero-length piece at the end of every shared corner.
fn interior_fraction(
  segment: Segment,
  point: Point2,
  tolerance: crate::TolerancePolicy,
) -> Option<f64> {
  let fraction = fraction_along(segment, point)?;
  if !(0.0..=1.0).contains(&fraction) {
    return None;
  }
  if fraction <= FRACTION_EPSILON || fraction >= 1.0 - FRACTION_EPSILON {
    return None;
  }
  // Whether an intersection lands on its segment, and whether it lands on one of its *ends*, are
  // numerical questions: they decide whether a crossing becomes a vertex at all. They are answered at
  // the computational resolution, never at the comparison tolerance — at `epsilon` a crossing five
  // micrometres from an end would be waved away as "at the end" and the two boundaries would pass
  // through each other unsplit, which leaves a junction no walk can pair.
  let numerical = numerical(tolerance);
  let at = point_at(segment, fraction);
  if point.distance_to(at) > numerical.epsilon {
    return None;
  }
  if point.is_near(segment.start_point(), numerical)
    || point.is_near(segment.end_point(), numerical)
  {
    return None;
  }
  // Avoid creating sliver pieces no walk can represent: a cut that leaves a piece shorter than
  // `SLIVER_GUARD` weld bands does not produce a piece, it produces a vertex whose two ends the walk
  // merges. The band is a multiple of the resolution and not of the comparison tolerance, so it is
  // three micrometres at the floor instead of thirty — below the finest feature this kernel has ever
  // had to keep apart (`4.7e-5` mm, task 115), and therefore not a minimum feature size.
  let sliver = numerical.epsilon * SLIVER_GUARD;
  if at.distance_to(segment.start_point()) <= sliver
    || at.distance_to(segment.end_point()) <= sliver
  {
    return None;
  }
  Some(fraction)
}

/// Sort the cut fractions and drop the ones that are the same crossing.
///
/// "The same crossing" is a numerical question — the same intersection computed twice — so it is
/// answered at the computational resolution and not at the comparison tolerance. At `epsilon` two
/// genuine crossings ten micrometres apart would collapse into one, leaving the arrangement with a
/// crossing that was never split.
fn dedup(fractions: &mut [f64], segment: Segment, tolerance: crate::TolerancePolicy) -> Vec<f64> {
  let numerical = numerical(tolerance);
  fractions.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
  let mut kept: Vec<f64> = Vec::with_capacity(fractions.len());
  for fraction in fractions.iter().copied() {
    let repeated = kept.last().is_some_and(|previous: &f64| {
      point_at(segment, *previous).is_near(point_at(segment, fraction), numerical)
    });
    if !repeated {
      kept.push(fraction);
    }
  }
  kept
}

/// The pieces of `segment` between consecutive cut fractions.
fn split_at(segment: Segment, fractions: &[f64]) -> Result<Vec<Segment>, GeomError> {
  let mut pieces = Vec::with_capacity(fractions.len().saturating_sub(1));
  for window in fractions.windows(2) {
    let (from, to) = (window[0], window[1]);
    if to <= from {
      continue;
    }
    pieces.push(sub_segment(segment, from, to)?);
  }
  Ok(pieces)
}

/// The part of `segment` between two fractional positions, as the same kind of segment.
fn sub_segment(segment: Segment, from: f64, to: f64) -> Result<Segment, GeomError> {
  match segment {
    Segment::Line(line) => Ok(Segment::Line(LineSeg::new(
      line.point_at(from),
      line.point_at(to),
    ))),
    Segment::Arc(arc) => Arc::new(
      arc.center(),
      arc.radius(),
      arc.start_angle() + arc.sweep() * from,
      arc.sweep() * (to - from),
    )
    .map(Segment::Arc)
    .map_err(|_| GeomError::EditRefused {
      reason: "a boundary could not be split at an intersection",
    }),
  }
}

/// Where along a segment a point projects, as a fraction of its length or sweep.
fn fraction_along(segment: Segment, point: Point2) -> Option<f64> {
  match segment {
    Segment::Line(line) => {
      let span = line.end - line.start;
      let length_squared = span.length_squared();
      if length_squared <= 0.0 {
        None
      } else {
        Some((point - line.start).dot(span) / length_squared)
      }
    }
    Segment::Arc(arc) => {
      let sweep = arc.sweep();
      if sweep == 0.0 {
        return None;
      }
      let angle = (point - arc.center()).angle();
      let travelled = if sweep >= 0.0 {
        (angle - arc.start_angle()).rem_euclid(TAU)
      } else {
        (arc.start_angle() - angle).rem_euclid(TAU)
      };
      Some(travelled / sweep.abs())
    }
  }
}

/// The point at a fractional position along a segment.
fn point_at(segment: Segment, fraction: f64) -> Point2 {
  match segment {
    Segment::Line(line) => line.point_at(fraction),
    Segment::Arc(arc) => arc.point_at_fraction(fraction),
  }
}

/// Which side of a piece holds material, decided by probing a short distance to each side.
fn material_side(
  segment: Segment,
  path: usize,
  region: &Region,
  tolerance: crate::TolerancePolicy,
  near_miss_snaps: &[(Point2, Point2)],
) -> Result<Side, GeomError> {
  let length = segment.length();
  if length <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a zero-length piece cannot be classified",
    });
  }
  // A probe closer to the piece than the computational resolution measures nothing, and a fraction of
  // the length keeps it away from the piece's own ends. It is deliberately not floored by `epsilon`:
  // the probe has to resolve finer than the comparison band, or raising `epsilon` can only lose the
  // layer. A piece no probe can leave is folded rather than refused (see [`combine_with_indexed`]).
  let base = (length * PROBE_STEP).max(PROBE_FLOOR);
  let mut samples: Vec<(Side, usize)> = Vec::with_capacity(PROBE_TRIES);
  for attempt in 0..PROBE_TRIES {
    let distance = base * PROBE_GROWTH.powi(attempt as i32);
    if distance * 2.0 > length {
      break;
    }
    let Some((left_point, right_point)) = probe_points(segment, distance) else {
      break;
    };
    let left = material_beside(region, path, left_point, tolerance);
    let right = material_beside(region, path, right_point, tolerance);
    let side = match (left, right) {
      (Some(true), Some(false)) => Some(Side::Left),
      (Some(false), Some(true)) => Some(Side::Right),
      (Some(true), Some(true)) => Some(Side::Both),
      (Some(false), Some(false)) => Some(Side::Neither),
      _ => None,
    };
    if let Some(side) = side {
      samples.push((side, attempt));
    }
  }
  let first_definitive = if samples.is_empty() {
    None
  } else {
    let counts_for = |samples: &[(Side, usize)]| {
      let mut c = [0_u32; 4];
      for (s, _) in samples {
        let idx = match s {
          Side::Left => 0,
          Side::Right => 1,
          Side::Both => 2,
          Side::Neither => 3,
        };
        c[idx] += 1;
      }
      c
    };
    let total = samples.len();
    let filtered: Vec<(Side, usize)> = if total <= 2 {
      samples.clone()
    } else {
      let counts = counts_for(&samples);
      let kept: Vec<(Side, usize)> = samples
        .iter()
        .copied()
        .filter(|(s, _)| {
          let idx = match s {
            Side::Left => 0,
            Side::Right => 1,
            Side::Both => 2,
            Side::Neither => 3,
          };
          counts[idx] > 1
        })
        .collect();
      if kept.is_empty() {
        samples.clone()
      } else {
        kept
      }
    };
    let counts = counts_for(&filtered);
    let mut best = filtered[0].0;
    let mut best_count = 0_u32;
    let mut best_attempt = usize::MAX;
    for (s, attempt) in &filtered {
      let idx = match s {
        Side::Left => 0,
        Side::Right => 1,
        Side::Both => 2,
        Side::Neither => 3,
      };
      let count = counts[idx];
      let priority = |s: Side| match s {
        // On a genuine tie prefer a boundary classification over dropping a piece.
        Side::Left | Side::Right => 1_u8,
        Side::Both | Side::Neither => 0,
      };
      let better = if count != best_count {
        count > best_count
      } else if priority(*s) != priority(best) {
        priority(*s) > priority(best)
      } else {
        *attempt < best_attempt
      };
      if better {
        best = *s;
        best_count = count;
        best_attempt = *attempt;
      }
    }
    Some(best)
  };
  if let Some(side) = first_definitive {
    // A boundary at normal scale may straddle a thin sliver created by a near-miss junction;
    // a close probe detects it (both sides the same locally). Only run this guard on pieces
    // adjacent to a near-miss snap (one endpoint matches a snap endpoint or projection).
    let is_adjacent_to_snap = near_miss_snaps.iter().any(|(endpoint, projection)| {
      segment.start_point() == *endpoint
        || segment.end_point() == *endpoint
        || segment.start_point() == *projection
        || segment.end_point() == *projection
    });
    if is_adjacent_to_snap && matches!(side, Side::Left | Side::Right) {
      // Probe close to detect a thin sliver. Try smaller distances if a close probe suggests a
      // sliver, to avoid misclassifying a narrow valid feature that the probe stepped past.
      //
      // `min_probe` is `max(2 * PROBE_FLOOR, epsilon)` — the floor at every shipped policy — and its
      // start is the numeric constant `PROBE_FLOOR * PROBE_GROWTH^2`, 2.56e-7 mm, deliberately left
      // below it (task 121, row B16). The floor is the `epsilon` term, which stays. Raising the start
      // to `min_probe` makes the guard probe at `epsilon` itself, and "close" means finer than the
      // comparison band: at the floor that start can call a valid narrow feature a sliver. That is
      // measured, not asserted — task 121's follow-up floored this start, `bottom.gbr` went from
      // 15.46 s to 49 s, and the failed pair sent `flush_pending_unions` down its one-at-a-time
      // fallback before the layer refused with "the arrangement revisits a piece". Below the floor the
      // walk is unchanged, and
      // `boolean_corpus::micro_edge_one_micron_combine_preserves_area_identity` answers through it,
      // which is why deleting the guard is not equivalent.
      let min_probe = (PROBE_FLOOR * 2.0).max(tolerance.epsilon);
      let mut probe = PROBE_FLOOR * PROBE_GROWTH.powi(2);
      let mut sliver: Option<bool> = None;
      while probe * 2.0 <= length && probe >= min_probe {
        if let Some((left_point, right_point)) = probe_points(segment, probe) {
          let left = material_beside(region, path, left_point, tolerance);
          let right = material_beside(region, path, right_point, tolerance);
          match (left, right) {
            (Some(l), Some(r)) if l == r => {
              sliver = Some(l);
              probe /= PROBE_GROWTH;
              continue;
            }
            (Some(l), Some(r)) if l != r => {
              sliver = None;
              break;
            }
            _ => {
              sliver = None;
              break;
            }
          }
        } else {
          sliver = None;
          break;
        }
      }
      if let Some(l) = sliver {
        return Ok(if l { Side::Both } else { Side::Neither });
      }
    }
    return Ok(side);
  }
  Err(GeomError::EditRefused {
    reason: UNRESOLVABLE,
  })
}

/// Two probe points a short distance either side of a piece's midpoint: left first, right second.
fn probe_points(segment: Segment, distance: f64) -> Option<(Point2, Point2)> {
  match segment {
    Segment::Line(line) => {
      let direction = line.direction()?;
      let midpoint = line.point_at(0.5);
      let normal = direction.perp_ccw();
      Some((midpoint + normal * distance, midpoint - normal * distance))
    }
    Segment::Arc(arc) => {
      let midpoint = arc.mid_point();
      let outward = (midpoint - arc.center()).normalized()?;
      // Travelling counter-clockwise around a circle the left-hand side is the inward one.
      let inward = midpoint - outward * distance;
      let beyond = midpoint + outward * distance;
      if arc.is_ccw() {
        Some((inward, beyond))
      } else {
        Some((beyond, inward))
      }
    }
  }
}

/// Whether the point is material, counting every boundary except `path`.
///
/// The piece's own boundary cannot be classified by distance at a probe deliberately close to it, so
/// its contribution is the winding number there: inside or outside *that* boundary, which is the
/// parity of one boundary and does not depend on how it happens to be oriented.
fn material_beside(
  region: &Region,
  path: usize,
  point: Point2,
  tolerance: crate::TolerancePolicy,
) -> Option<bool> {
  enclosed_by(region, Some(path), point, tolerance)
}

/// Whether `point` lies in `region`'s material, skipping one boundary the caller already owns.
///
/// Membership is parity across the boundaries, never orientation. `None` means a probe landed within
/// some boundary's tolerance band, so the question cannot be answered at that distance and the caller
/// must step farther out.
fn enclosed_by(
  region: &Region,
  skip: Option<usize>,
  point: Point2,
  tolerance: crate::TolerancePolicy,
) -> Option<bool> {
  // Which side of a boundary a probe point falls on is a *numerical* question, so it is answered at
  // the kernel's computational resolution and not at the comparison tolerance. `epsilon` decides
  // whether two boundaries are one edge; it must not decide whether a point can be placed on a side,
  // because then every probe within a hundredth of a millimetre of any boundary is inconclusive and a
  // coarse comparison tolerance can only ever lose the layer.
  let tolerance = numerical(tolerance);
  let mut enclosed = 0_usize;
  for (index, boundary) in region.boundaries.iter().enumerate() {
    if Some(index) == skip {
      if winding_number(boundary, point).rem_euclid(2) == 1 {
        enclosed += 1;
      }
      continue;
    }
    match classify(boundary, point, tolerance) {
      Membership::OnBoundary => return None,
      Membership::Inside => enclosed += 1,
      Membership::Outside => {}
    }
  }
  Some(enclosed % 2 == 1)
}

/// Exact identity of a point under `PartialEq`, as a hashable key.
///
/// `Point2` does not implement `Hash`, and equality treats `-0.0` and `0.0` as the same point, so the
/// bits are folded through `+0.0` before hashing. The geometry the arrangement carries is finite.
fn point_key(point: Point2) -> (u64, u64) {
  ((point.x + 0.0).to_bits(), (point.y + 0.0).to_bits())
}

/// The snap graph's transitive closure, built once per assembly.
///
/// [`points_identified_transitive`] answers "are these two endpoints one junction" by walking every
/// snap for every vertex already inserted, which is quadratic in the region. The relation itself is
/// static for one assembly: `allowed` is every surviving endpoint and a snap is traversable only when
/// both of its sides are allowed (the start and the target are themselves piece ends). So the same
/// answer is the connected component of the graph whose nodes are the allowed points and whose edges
/// are those snaps. This index is that component map; it never mutates with the vertex list, so it
/// cannot go stale while `assemble` walks.
///
/// `first_vertex` remembers the first vertex created for a component, which is exactly the lowest
/// index the linear scan would match by identification. The near-miss rule and the grouping are not
/// reimplemented here: the graph is built from the same snap list and the same `allowed` set.
#[derive(Clone, Debug, Default)]
struct SnapGroups {
  root_of_point: HashMap<(u64, u64), usize>,
  first_vertex: HashMap<usize, usize>,
}

impl SnapGroups {
  fn build(snaps: &[(Point2, Point2)], allowed: &[Point2]) -> Self {
    let mut node_of: HashMap<(u64, u64), usize> = HashMap::with_capacity(allowed.len());
    let mut parent: Vec<usize> = Vec::with_capacity(allowed.len());
    for &point in allowed {
      let key = point_key(point);
      if node_of.contains_key(&key) {
        continue;
      }
      let id = parent.len();
      parent.push(id);
      node_of.insert(key, id);
    }

    fn find(parent: &mut [usize], mut node: usize) -> usize {
      while parent[node] != node {
        parent[node] = parent[parent[node]];
        node = parent[node];
      }
      node
    }
    for &(from, to) in snaps {
      let (Some(&a), Some(&b)) = (node_of.get(&point_key(from)), node_of.get(&point_key(to)))
      else {
        // A side that is not a surviving endpoint cannot be an intermediate step: the original walk
        // prunes it, and only an exact target would be accepted, which is the query itself.
        continue;
      };
      let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
      if ra != rb {
        parent[rb] = ra;
      }
    }
    let mut root_of_point = HashMap::with_capacity(node_of.len());
    for (key, node) in node_of {
      let root = find(&mut parent, node);
      root_of_point.insert(key, root);
    }
    Self {
      root_of_point,
      first_vertex: HashMap::new(),
    }
  }

  fn component(&self, point: Point2) -> Option<usize> {
    self.root_of_point.get(&point_key(point)).copied()
  }

  fn first_vertex(&self, component: usize) -> Option<usize> {
    self.first_vertex.get(&component).copied()
  }

  fn record_vertex(&mut self, component: usize, index: usize) {
    self.first_vertex.entry(component).or_insert(index);
  }

  /// Whether two points are one junction, with the original walk kept as the fallback for a point the
  /// index does not know (it should not happen: every query is a surviving endpoint).
  fn identified(
    &self,
    a: Point2,
    b: Point2,
    snaps: &[(Point2, Point2)],
    allowed: &[Point2],
  ) -> bool {
    if a == b {
      return true;
    }
    match (self.component(a), self.component(b)) {
      (Some(first), Some(second)) => first == second,
      _ => points_identified_transitive(a, b, snaps, &[], allowed),
    }
  }
}

/// Chain the survivors into closed contours by walking the arrangement.
fn assemble(
  pieces: &[Segment],
  owners: &[bool],
  tolerance: crate::TolerancePolicy,
  flattened: &mut bool,
  near_miss_snaps: &[(Point2, Point2)],
) -> Result<Vec<Contour>, GeomError> {
  let allowed: Vec<Point2> = pieces
    .iter()
    .flat_map(|piece| [piece.start_point(), piece.end_point()])
    .collect();
  let mut snap_groups =
    (!near_miss_snaps.is_empty()).then(|| SnapGroups::build(near_miss_snaps, &allowed));
  let mut vertices: Vec<Vertex> = Vec::new();
  let mut vertex_grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
  // Two piece ends are the same junction when the arrangement's computational resolution cannot tell
  // them apart: it is a numerical question, and answering it at the comparison tolerance would merge
  // junctions the caller called distinct. Which junctions are the same *edge* is a different question,
  // answered by the snap graph and by the band in `drop_doubled_edges`.
  let weld_band = numerical_band(tolerance);
  let welding = tolerance.with_epsilon(weld_band);
  let cell = weld_band.max(1.0e-12);
  for (index, piece) in pieces.iter().enumerate() {
    if piece.length() <= 0.0 {
      return Err(GeomError::EditRefused {
        reason: "a surviving piece has no length",
      });
    }
    let start = vertex_index(
      &mut vertices,
      &mut vertex_grid,
      piece.start_point(),
      welding,
      cell,
      near_miss_snaps,
      &mut snap_groups,
    );
    let end = vertex_index(
      &mut vertices,
      &mut vertex_grid,
      piece.end_point(),
      welding,
      cell,
      near_miss_snaps,
      &mut snap_groups,
    );
    if start == end {
      return Err(GeomError::EditRefused {
        reason: "a surviving piece begins and ends at the same point",
      });
    }
    vertices[start].ends.push((index, EndAt::Start));
    vertices[end].ends.push((index, EndAt::End));
  }

  let mut used = vec![false; pieces.len()];
  // The end a walk arrives at, in clockwise order, is the previous one in ascending angle order at
  // that vertex. Keeping the material on the left is what makes that the correct continuation.
  let mut clockwise_next = vec![0_usize; 2 * pieces.len()];
  for vertex in &mut vertices {
    vertex
      .ends
      .sort_by(|a, b| angular_order(pieces, owners, *a, *b));
    let count = vertex.ends.len();
    for (slot, end) in vertex.ends.iter().enumerate() {
      let previous = vertex.ends[(slot + count - 1) % count];
      clockwise_next[end_id(*end)] = end_id(previous);
    }
  }

  let mut order: Vec<usize> = (0..pieces.len()).collect();
  order.sort_by(|a, b| start_order(pieces, *a, *b));

  let mut contours = Vec::new();
  for &first in &order {
    if used[first] {
      continue;
    }
    let seed = end_id((first, EndAt::Start));
    let mut current = seed;
    let mut chained: Vec<Segment> = Vec::new();
    let mut consumed = 0_usize;
    loop {
      consumed += 1;
      let (piece_index, at) = split_id(current);
      if used[piece_index] {
        return Err(GeomError::EditRefused {
          reason: "the arrangement revisits a piece, so its pieces cannot be chained closed",
        });
      }
      used[piece_index] = true;
      let segment = if at == EndAt::Start {
        pieces[piece_index]
      } else {
        pieces[piece_index].reversed()
      };
      chained.extend(exactly(segment, tolerance, flattened));
      let following = clockwise_next[other_end_id(current)];
      if following == seed {
        break;
      }
      if consumed > pieces.len() {
        return Err(GeomError::EditRefused {
          reason: "the arrangement does not close, so its pieces cannot be chained closed",
        });
      }
      current = following;
    }
    if chained.len() < 2 {
      return Err(GeomError::EditRefused {
        reason: "a chained contour has fewer than two pieces",
      });
    }
    let contour = Contour::from_segments(&chained, true).map_err(|_| GeomError::EditRefused {
      reason: "a chained contour is not a representable contour",
    })?;
    contours.push(contour);
  }
  Ok(contours)
}

/// The vertex a point belongs to, creating it if this is the first piece end here.
///
/// Near-miss snaps unify an endpoint with its projection on another segment: the two points are
/// farther apart than `tolerance` but are the same junction in the arrangement. A point matches a
/// vertex when it is within tolerance, or when either side of any snap pair identifies it with a
/// vertex already present through surviving endpoints.
fn vertex_index(
  vertices: &mut Vec<Vertex>,
  vertex_grid: &mut HashMap<(i64, i64), Vec<usize>>,
  point: Point2,
  tolerance: crate::TolerancePolicy,
  cell: f64,
  near_miss_snaps: &[(Point2, Point2)],
  snap_groups: &mut Option<SnapGroups>,
) -> usize {
  if near_miss_snaps.is_empty() {
    let cx = (point.x / cell).floor() as i64;
    let cy = (point.y / cell).floor() as i64;
    let mut found: Option<usize> = None;
    for dx in -1..=1 {
      for dy in -1..=1 {
        if let Some(bucket) = vertex_grid.get(&(cx + dx, cy + dy)) {
          for &index in bucket {
            if vertices[index].point.is_near(point, tolerance) {
              found = Some(match found {
                Some(prev) if prev < index => prev,
                _ => index,
              });
            }
          }
        }
      }
    }
    if let Some(index) = found {
      return index;
    }
    // The nine-cell probe is the whole answer, and there is nothing left to defend against: a vertex
    // within `tolerance` of the point has `|Δx|, |Δy| ≤ tolerance`, and `cell` is that same distance,
    // so it cannot sit in a bucket more than one cell away in either axis. The linear scan that used
    // to stand here was O(vertices) on *every* endpoint that created a vertex, which is the quadratic
    // term inside a single merge that task 122 L10 measured: 583,000 scans and 1.44 billion
    // comparisons on one layer, and 630 ms of a 20,000-piece `assemble` reduced to 15 ms.
    let index = vertices.len();
    vertices.push(Vertex {
      point,
      ends: Vec::new(),
    });
    vertex_grid.entry((cx, cy)).or_default().push(index);
    return index;
  }

  let cx = (point.x / cell).floor() as i64;
  let cy = (point.y / cell).floor() as i64;
  let mut near: Option<usize> = None;
  for dx in -1..=1 {
    for dy in -1..=1 {
      if let Some(bucket) = vertex_grid.get(&(cx + dx, cy + dy)) {
        for &index in bucket {
          if vertices[index].point.is_near(point, tolerance) {
            near = Some(match near {
              Some(prev) if prev < index => prev,
              _ => index,
            });
          }
        }
      }
    }
  }
  let component = snap_groups
    .as_ref()
    .and_then(|groups| groups.component(point));
  // The linear scan returned the first vertex that was near or identified, which is the smallest of
  // these two indices. The component's first vertex is exactly the first identified one in vertex
  // order, and the grid gives the first spatially near one.
  let identified = component.and_then(|root| {
    snap_groups
      .as_ref()
      .and_then(|groups| groups.first_vertex(root))
  });
  if let Some(index) = match (near, identified) {
    (Some(a), Some(b)) => Some(a.min(b)),
    (Some(a), None) => Some(a),
    (None, Some(b)) => Some(b),
    (None, None) => None,
  } {
    return index;
  }
  let index = vertices.len();
  vertices.push(Vertex {
    point,
    ends: Vec::new(),
  });
  if let Some(root) = component {
    if let Some(groups) = snap_groups.as_mut() {
      groups.record_vertex(root, index);
    }
  }
  vertex_grid.entry((cx, cy)).or_default().push(index);
  index
}

/// Drop snaps that would collapse a surviving piece: if a piece has one endpoint at `from` and the
/// other at `to` (or identified through the snap set), snapping makes it zero-length in the graph.
/// Identification is transitive through surviving endpoints only. Only snaps that participate in
/// collapsing a surviving piece are removed.
fn filter_valid_snaps(pieces: &[Segment], snaps: &[(Point2, Point2)]) -> Vec<(Point2, Point2)> {
  let allowed: Vec<Point2> = pieces
    .iter()
    .flat_map(|piece| [piece.start_point(), piece.end_point()])
    .collect();
  let mut current = snaps.to_vec();
  loop {
    // Find a piece whose endpoints would be identified by the current snap set. The index is rebuilt
    // from `current` on every iteration because removing a snap changes the relation; it is never
    // carried across a mutation, so a dropped snap cannot leave a stale component behind.
    let groups = SnapGroups::build(&current, &allowed);
    let collapse = pieces.iter().find_map(|piece| {
      let s = piece.start_point();
      let e = piece.end_point();
      if groups.identified(s, e, &current, &allowed) {
        Some((s, e))
      } else {
        None
      }
    });
    let Some((s, e)) = collapse else {
      return current;
    };
    // Remove one snap on a path connecting s and e (prefer a snap directly touching either).
    let path = identifying_path(s, e, &current, &allowed);
    let Some(path) = path else {
      // Should not happen, but avoid infinite loop.
      return current;
    };
    // Choose a snap in the path to drop: prefer one whose endpoint matches s or e. An empty path
    // means `s` and `e` are already one point — a piece whose own ends coincide — so there is no snap
    // to drop: decline this fold instead of indexing `path[0]`, which would turn a tolerance into a
    // panic.
    let drop_idx = path.iter().copied().find(|&i| {
      let (from, to) = current[i];
      from == s || to == s || from == e || to == e
    });
    let Some(drop_idx) = drop_idx.or_else(|| path.first().copied()) else {
      return current;
    };
    current.remove(drop_idx);
  }
}

/// Indices of snaps forming a path that identifies `a` and `b`, if any, through allowed points.
fn identifying_path(
  a: Point2,
  b: Point2,
  snaps: &[(Point2, Point2)],
  allowed: &[Point2],
) -> Option<Vec<usize>> {
  if a == b {
    return Some(Vec::new());
  }
  // BFS over points, tracking snap index used to reach each point.
  let mut queue: std::collections::VecDeque<Point2> = std::collections::VecDeque::new();
  let mut parent: Vec<Option<(Point2, usize)>> = Vec::new();
  let mut seen: Vec<Point2> = Vec::new();

  seen.push(a);
  parent.push(None);
  queue.push_back(a);

  while let Some(current) = queue.pop_front() {
    for (idx, (from, to)) in snaps.iter().copied().enumerate() {
      let next = if current == from {
        Some(to)
      } else if current == to {
        Some(from)
      } else {
        None
      };
      let Some(next) = next else { continue };
      if seen.contains(&next) {
        continue;
      }
      if next != b && !allowed.contains(&next) {
        continue;
      }
      seen.push(next);
      parent.push(Some((current, idx)));
      if next == b {
        // Reconstruct path
        let mut path = Vec::new();
        let mut cur = b;
        while cur != a {
          let pos = seen
            .iter()
            .position(|p| *p == cur)
            .expect("a reached point is in `seen`");
          let (p, snap_idx) = parent[pos].expect("a reached point has a parent");
          path.push(snap_idx);
          cur = p;
        }
        path.sort_unstable();
        path.dedup();
        return Some(path);
      }
      queue.push_back(next);
    }
  }
  None
}

/// Whether two points are the same junction via near-miss snap pairs (transitively) through
/// allowed intermediate points (surviving piece endpoints).
fn points_identified_transitive(
  a: Point2,
  b: Point2,
  snaps: &[(Point2, Point2)],
  extra: &[(Point2, Point2)],
  allowed: &[Point2],
) -> bool {
  if a == b {
    return true;
  }
  let mut seen: Vec<Point2> = vec![a];
  let mut stack: Vec<Point2> = vec![a];
  while let Some(current) = stack.pop() {
    if current == b {
      return true;
    }
    for (from, to) in snaps.iter().chain(extra.iter()).copied() {
      let next = if current == from {
        Some(to)
      } else if current == to {
        Some(from)
      } else {
        None
      };
      if let Some(next) = next {
        if next == b {
          return true;
        }
        if !allowed.contains(&next) || seen.contains(&next) {
          continue;
        }
        seen.push(next);
        stack.push(next);
      }
    }
  }
  false
}

/// The unique id of a piece end: pieces are pairs of ends, so the low bit is the end.
fn end_id(end: (usize, EndAt)) -> usize {
  end.0 * 2 + usize::from(end.1 == EndAt::End)
}

/// The piece and end an id names.
fn split_id(id: usize) -> (usize, EndAt) {
  (
    id / 2,
    if id % 2 == 0 {
      EndAt::Start
    } else {
      EndAt::End
    },
  )
}

/// The id of the piece's other end.
fn other_end_id(id: usize) -> usize {
  id ^ 1
}

/// The direction a piece leaves a vertex in, if its geometry defines one.
fn outward_vector(pieces: &[Segment], end: (usize, EndAt)) -> Option<Vec2> {
  let segment = pieces[end.0];
  match (segment, end.1) {
    (Segment::Line(line), EndAt::Start) => line.direction(),
    (Segment::Line(line), EndAt::End) => line.reversed().direction(),
    (Segment::Arc(arc), EndAt::Start) => Some(arc.tangent_at_start()),
    (Segment::Arc(arc), EndAt::End) => Some(arc.reversed().tangent_at_start()),
  }
}

/// The direction a piece leaves a vertex in, as an angle in `(-pi, pi]`.
fn outward_angle(pieces: &[Segment], end: (usize, EndAt)) -> f64 {
  outward_vector(pieces, end)
    .map(|vector: Vec2| vector.angle())
    .unwrap_or(0.0)
}

/// Which way a piece bends as it leaves a vertex: clockwise `-1`, straight `0`, counter-clockwise `1`.
///
/// Two boundaries that touch at a vertex leave it in the *same* direction, so the angle alone cannot
/// order them, and the order is what decides the chaining. The second-order answer is the only one
/// that tells them apart: an arc turns towards its centre, so the sign of the turn separates two
/// tangent arcs from one another.
fn curvature_sign(pieces: &[Segment], end: (usize, EndAt)) -> i8 {
  let Segment::Arc(arc) = pieces[end.0] else {
    return 0;
  };
  let Some(direction) = outward_vector(pieces, end) else {
    return 0;
  };
  let point = match end.1 {
    EndAt::Start => arc.start_point(),
    EndAt::End => arc.end_point(),
  };
  let offset = arc.center() - point;
  let turn = direction.x * offset.y - direction.y * offset.x;
  if turn > 0.0 {
    1
  } else if turn < 0.0 {
    -1
  } else {
    0
  }
}

/// Where a piece end sorts at its vertex: the direction it leaves in, with the way it bends folded in.
///
/// A tangency is two ends leaving one vertex in the same direction, so the direction alone cannot
/// order them, and the order is what decides the chaining. Folding the bend into the key as a
/// third-order perturbation separates that pair while keeping **one scalar per end**, which is what a
/// total order needs. Deciding "these two angles are close enough to be equal" instead is not
/// transitive -- three ends within a tolerance of each other can be ordered three different ways --
/// and `sort_by` on a comparator like that may cycle, panic, or chain the arrangement arbitrarily.
/// The counter-clockwise bend sorts first and the clockwise bend last, as the walk's left-hand rule
/// wants.
fn angular_key(pieces: &[Segment], end: (usize, EndAt)) -> f64 {
  outward_angle(pieces, end) - ANGLE_TIE_BREAK * f64::from(curvature_sign(pieces, end))
}

/// Ascending direction order at a vertex, over the whole key and then the identity as a tie-break.
///
/// Tangency is why the key carries the bend at all. Two pieces tangent at a vertex share a direction
/// exactly, and ordering such a pair by its index alone chains a hairpin that walks the same piece
/// twice. The input and piece order after the key keep the walk deterministic when the curvature
/// agrees too, and each of them is a total order, so the composition is one.
fn angular_order(
  pieces: &[Segment],
  owners: &[bool],
  a: (usize, EndAt),
  b: (usize, EndAt),
) -> Ordering {
  angular_key(pieces, a)
    .partial_cmp(&angular_key(pieces, b))
    .unwrap_or(Ordering::Equal)
    .then(owners[a.0].cmp(&owners[b.0]))
    .then(a.0.cmp(&b.0))
    .then(a.1.rank().cmp(&b.1.rank()))
}

/// The order chains start in: lowest `(bounds.min.y, bounds.min.x, input index)` first.
fn start_order(pieces: &[Segment], a: usize, b: usize) -> Ordering {
  let first = pieces[a].bounds();
  let second = pieces[b].bounds();
  first
    .min
    .y
    .partial_cmp(&second.min.y)
    .unwrap_or(Ordering::Equal)
    .then(
      first
        .min
        .x
        .partial_cmp(&second.min.x)
        .unwrap_or(Ordering::Equal),
    )
    .then(a.cmp(&b))
}

/// The piece as the contour model will keep it: exact, or rebuilt as straight segments and reported.
///
/// A contour stores an arc as a bulge and rebuilds it from its endpoints, so an arc the bulge cannot
/// hold would come back as a different arc — or, through the segment builder's own fallback, as a
/// straight chord. Such a piece is rebuilt here, at the caller's tolerance, and the caller is told
/// (A8, D-RB-5) instead of being handed geometry that quietly changed shape.
fn exactly(
  segment: Segment,
  tolerance: crate::TolerancePolicy,
  flattened: &mut bool,
) -> Vec<Segment> {
  let Segment::Arc(arc) = segment else {
    return vec![segment];
  };
  if survives_the_bulge(arc, tolerance) {
    return vec![segment];
  }
  *flattened = true;
  let points = arc.tessellate(tolerance);
  let mut lines: Vec<Segment> = Vec::with_capacity(points.len().saturating_sub(1));
  for window in points.windows(2) {
    if window[0].is_near(window[1], crate::TolerancePolicy::uniform(0.0)) {
      continue;
    }
    lines.push(Segment::Line(LineSeg::new(window[0], window[1])));
  }
  if lines.is_empty() {
    vec![Segment::Line(LineSeg::new(
      arc.start_point(),
      arc.end_point(),
    ))]
  } else {
    lines
  }
}

/// Whether the contour model's bulge round trip reproduces this arc within `tolerance`.
fn survives_the_bulge(arc: Arc, tolerance: crate::TolerancePolicy) -> bool {
  let Ok(rebuilt) = Arc::from_endpoints_bulge(arc.start_point(), arc.end_point(), arc.bulge())
  else {
    return false;
  };
  let radius_error = (rebuilt.radius() - arc.radius()).abs();
  let sweep_error = (rebuilt.sweep() - arc.sweep()).abs() * arc.radius().max(1.0);
  radius_error <= tolerance.epsilon && sweep_error <= tolerance.epsilon
}

/// Which set operation to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanOp {
  /// Material in either region.
  Union,
  /// Material in both regions.
  Intersection,
  /// Material in the first region and outside the second.
  Difference,
}

impl BooleanOp {
  /// Whether a point with these memberships is inside the result.
  fn holds(self, in_a: bool, in_b: bool) -> bool {
    match self {
      Self::Union => in_a || in_b,
      Self::Intersection => in_a && in_b,
      Self::Difference => in_a && !in_b,
    }
  }
}

/// The answer to a set operation, which may legitimately be nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Combined {
  /// No material at all.
  ///
  /// This is an answer and not a failure: two disjoint regions intersect in nothing, and so do a
  /// region and itself subtracted. [`normalize`] refuses an empty result because a normalization that
  /// produces nothing means the input was broken; a combination that produces nothing means the answer
  /// is nothing.
  Empty,
  /// The combined region, with no crossing between its boundaries.
  Region {
    /// The result.
    region: Region,
    /// True when a surviving piece was rebuilt as straight segments instead of being kept exact.
    flattened: bool,
    /// How many boundary pieces were folded into their neighbours because they were shorter than the
    /// welding distance (see [`weld_distance`]). A fold is a contraction, not a refusal: the piece is
    /// removed and its ends identified, so the contour stays closed and its area changes by the
    /// sliver's own. Reported so that folding cannot hide behind a green result.
    folded: usize,
  },
}

/// A piece of a boundary of either input, before it is classified.
#[derive(Clone, Copy, Debug)]
struct Piece {
  /// Whether the piece came from the first region.
  from_a: bool,
  /// Index of the boundary in that region's own order.
  path: usize,
  /// The piece itself.
  segment: Segment,
}

/// One segment of an operand region, kept with its boundary identity for indexed queries.
#[derive(Clone, Copy, Debug)]
struct IndexedSeg {
  /// Boundary index in the source region.
  boundary: usize,
  /// Segment index within that boundary's segment list, for self-skip identity.
  index: usize,
  /// The segment geometry.
  segment: Segment,
  /// Axis-aligned bounds of the segment.
  bounds: Bounds,
}

/// A balanced chain index that answers a contour's winding number without walking every segment.
///
/// [`winding_number_of_segments`] sums one angle per segment, so every membership probe walks the
/// whole boundary and the arrangement is quadratic in its segments. An open chain whose bounding box
/// does not contain the query point cannot wind around it, so the sum of its angles is exactly the
/// principal signed angle from its start direction to its end direction — one `atan2` for the whole
/// chain, however many segments it holds. The tree stores each contiguous chain's bounding box, start
/// and end; a query descends only into chains whose box contains the point and takes one segment's
/// exact contribution at the leaves.
///
/// The tree is immutable once built and shares [`BoundaryIndex::segments`], so there is no second copy
/// of the geometry and nothing to invalidate: a mutation rebuilds the index that reads it. The result
/// is rounded exactly where the angle sum rounds, and a point on (or within
/// [`WINDING_FALLBACK_BAND`] of) the boundary is answered by the original angle sum instead — see
/// `classify_boundary` and the skipped boundary in `RegionIndex::enclosed_by` — which is the only
/// place the two can disagree.
#[derive(Clone, Debug, Default)]
struct ChainWinding {
  root: Option<Box<ChainWindingNode>>,
}

#[derive(Clone, Debug)]
struct ChainWindingNode {
  bounds: Bounds,
  start: Point2,
  end: Point2,
  leaf: Option<usize>,
  left: Option<Box<ChainWindingNode>>,
  right: Option<Box<ChainWindingNode>>,
}

impl ChainWinding {
  fn build(segments: &[Segment]) -> Self {
    fn node(segments: &[Segment], ids: &[usize]) -> Option<Box<ChainWindingNode>> {
      if ids.is_empty() {
        return None;
      }
      let mut bounds = Bounds::empty();
      for &id in ids {
        bounds = bounds.union(segments[id].bounds());
      }
      let start = segments[ids[0]].start_point();
      let end = segments[*ids.last().expect("a non-empty chain")].end_point();
      if ids.len() == 1 {
        return Some(Box::new(ChainWindingNode {
          bounds,
          start,
          end,
          leaf: Some(ids[0]),
          left: None,
          right: None,
        }));
      }
      let middle = ids.len() / 2;
      Some(Box::new(ChainWindingNode {
        bounds,
        start,
        end,
        leaf: None,
        left: node(segments, &ids[..middle]),
        right: node(segments, &ids[middle..]),
      }))
    }
    Self {
      root: node(segments, &(0..segments.len()).collect::<Vec<_>>()),
    }
  }

  fn winding_number(&self, segments: &[Segment], point: Point2) -> Option<i32> {
    let root = self.root.as_deref()?;
    fn walk(node: &ChainWindingNode, segments: &[Segment], point: Point2, total: &mut f64) {
      if !point_inside_bounds(node.bounds, point, 0.0) {
        // The chain lies in a box that does not contain the point, so it cannot have wound around it:
        // the sum of its segment angles is the principal angle between its two end directions.
        *total += winding_contribution(Segment::Line(LineSeg::new(node.start, node.end)), point);
        return;
      }
      if let Some(id) = node.leaf {
        *total += winding_contribution(segments[id], point);
        return;
      }
      if let Some(left) = node.left.as_deref() {
        walk(left, segments, point, total);
      }
      if let Some(right) = node.right.as_deref() {
        walk(right, segments, point, total);
      }
    }
    let mut total = 0.0;
    walk(root, segments, point, &mut total);
    Some((total / TAU).round() as i32)
  }
}

/// All segments of one boundary, precomputed once so membership probes need no contour rebuilds.
#[derive(Clone, Debug)]
struct BoundaryIndex {
  segments: Vec<Segment>,
  bounds: Bounds,
  winding: Option<ChainWinding>,
}

impl BoundaryIndex {
  fn winding_number(&self, point: Point2) -> Option<i32> {
    self
      .winding
      .as_ref()
      .and_then(|winding| winding.winding_number(&self.segments, point))
  }
}

/// Uniform grid over operand segments, local to a single boolean operation.
#[derive(Clone, Debug)]
struct SegmentGrid {
  cell_size: f64,
  origin: Point2,
  cells: HashMap<(i32, i32), Vec<usize>>,
}

impl SegmentGrid {
  /// Build a grid over `segments`, inserting each by its bounds expanded by `margin`.
  fn build(segments: &[IndexedSeg], overall: Bounds, margin: f64) -> Self {
    let count = segments.len().max(1) as f64;
    let width = (overall.max.x - overall.min.x).abs().max(1.0);
    let height = (overall.max.y - overall.min.y).abs().max(1.0);
    let area_cell = (width * height / count).sqrt();
    let cell_size = area_cell.clamp(0.5, 50.0).max(margin.max(1.0e-6));
    let mut grid = Self {
      cell_size,
      origin: overall.min,
      cells: HashMap::new(),
    };
    for (id, seg) in segments.iter().enumerate() {
      let b = seg.bounds.expand(margin);
      let (min_cx, min_cy) = grid.cell(b.min.x, b.min.y);
      let (max_cx, max_cy) = grid.cell(b.max.x, b.max.y);
      for cx in min_cx..=max_cx {
        for cy in min_cy..=max_cy {
          grid.cells.entry((cx, cy)).or_default().push(id);
        }
      }
    }
    grid
  }

  fn cell(&self, x: f64, y: f64) -> (i32, i32) {
    let cx = ((x - self.origin.x) / self.cell_size).floor() as i32;
    let cy = ((y - self.origin.y) / self.cell_size).floor() as i32;
    (cx, cy)
  }

  /// Visit segment ids whose inserted bounds overlap `query` (expanded bounds query).
  fn query_bounds(&self, query: Bounds, mut visit: impl FnMut(usize)) {
    if self.cells.is_empty() {
      return;
    }
    let (min_cx, min_cy) = self.cell(query.min.x, query.min.y);
    let (max_cx, max_cy) = self.cell(query.max.x, query.max.y);
    for cx in min_cx..=max_cx {
      for cy in min_cy..=max_cy {
        if let Some(ids) = self.cells.get(&(cx, cy)) {
          for &id in ids {
            visit(id);
          }
        }
      }
    }
  }
}

/// The boundary-visit marks one membership query needs, held for a whole union.
///
/// A query walks the boundary grid and must ask each boundary at most once, so it needs somewhere to
/// remember which boundaries it has already visited. That memory is invariant across the union's own
/// queries: the marks are sized by the operand's boundary count, and no query can change that count.
/// A union therefore keeps one of these per operand index for its whole life — the near-miss retry
/// included — instead of allocating one per query. Task 122 S11 states the property, and L19 measured
/// what breaking it costs: a pair of 512 segments asked 15 872 questions and allocated 15 872 buffers.
///
/// A query is told apart from the previous one by `generation`, not by clearing. Clearing would cost
/// the same walk over the boundary count that the allocation already cost, so a reuse that cleared
/// would buy nothing; the generation wraps after `u32::MAX` queries and only then is the buffer cleared.
///
/// Nothing here outlives the union: it is created by [`combine`], threaded to the queries that need it,
/// and dropped with the call. There is no `static`, no `thread_local`, and no state a later union could
/// inherit.
struct BoundaryStamp {
  /// `marks[id] == generation` means boundary `id` was already visited by *this* query.
  marks: Vec<u32>,
  /// The mark the current query stamps; zero means "no query yet".
  generation: u32,
  /// How many times **this stamp's own mark buffer** was sized: the S11 count, one per operand
  /// index and not one per query.
  ///
  /// This is not an allocation count for the union. It answers "was the mark buffer rebuilt per
  /// query?" and nothing else. An allocation added *beside* the stamp in the same query loop — for
  /// example a `vec!` inside `for_candidate_boundaries` — is invisible to this counter, because the
  /// counter only moves when `begin_query` re-sizes `marks`.
  #[allow(dead_code)] // the S11 instrument, read by `query_scratch_tests`
  sizings: usize,
  /// How many queries this stamp answered, so the count above can be read against real work.
  #[allow(dead_code)] // the S11 instrument, read by `query_scratch_tests`
  queries: usize,
}

impl BoundaryStamp {
  fn new() -> Self {
    Self {
      marks: Vec::new(),
      generation: 0,
      sizings: 0,
      queries: 0,
    }
  }

  /// Begin a query over `boundaries` boundaries and return the mark it stamps.
  fn begin_query(&mut self, boundaries: usize) -> u32 {
    if self.marks.len() != boundaries {
      // The operand's boundary count is fixed for the index's whole life, so this happens once per
      // operand index and never inside a query loop.
      self.marks = vec![0_u32; boundaries];
      self.sizings += 1;
      self.generation = 0;
    }
    self.queries += 1;
    self.generation = self.generation.wrapping_add(1);
    if self.generation == 0 {
      // The mark space wrapped, so every mark in the buffer is at least `u32::MAX` queries old and
      // indistinguishable from a fresh one. Clear once here instead of on every query; a reuse that
      // cleared per query would cost exactly what the allocation it replaces cost.
      self.marks.fill(0);
      self.generation = 1;
    }
    self.generation
  }
}

/// The scratch one union owns, for the whole of its life.
///
/// One [`BoundaryStamp`] per operand index: [`combine`] builds two indexes and both are asked questions
/// until they are dropped, so two buffers is the count S11 pins — for a pair of eight segments and for a
/// pair of five hundred twelve alike.
struct UnionScratch {
  a: BoundaryStamp,
  b: BoundaryStamp,
}

impl UnionScratch {
  fn new() -> Self {
    Self {
      a: BoundaryStamp::new(),
      b: BoundaryStamp::new(),
    }
  }

  /// How many times the union's mark buffers were sized: one per operand index, not one per query.
  ///
  /// This counts the stamps' own sizing only. It does **not** observe arbitrary allocations in the
  /// query loop; one added beside the stamp in `for_candidate_boundaries` would leave this at 2.
  #[allow(dead_code)] // the S11 instrument, read by `query_scratch_tests`
  fn sizings(&self) -> usize {
    self.a.sizings + self.b.sizings
  }
  /// How many membership queries the union asked, so the count can be read against real work.
  #[allow(dead_code)] // the S11 instrument, read by `query_scratch_tests`
  fn queries(&self) -> usize {
    self.a.queries + self.b.queries
  }
}

/// Acceleration structure over one operand region, built once per boolean combination.
///
/// Used internally by [`combine`] for the cut phase and membership probes, and exposed so tests
/// can prove the indexed membership answer equals [`Region::contains`](crate::region::Region::contains).
pub struct RegionIndex {
  boundaries: Vec<BoundaryIndex>,
  segments: Vec<IndexedSeg>,
  grid: SegmentGrid,
  boundary_grid: HashMap<(i32, i32), Vec<usize>>,
  boundary_cell_size: f64,
  boundary_origin: Point2,
}

impl RegionIndex {
  /// Build the index over every segment of every boundary in `region`.
  pub fn build(region: &Region, tolerance: crate::TolerancePolicy) -> Self {
    let mut boundaries = Vec::with_capacity(region.boundaries.len());
    let mut segments = Vec::new();
    let mut overall = Bounds::empty();
    for (b_idx, contour) in region.boundaries.iter().enumerate() {
      let segs = contour.segments();
      let mut b_bounds = Bounds::empty();
      for (s_idx, &segment) in segs.iter().enumerate() {
        let bounds = segment.bounds();
        b_bounds = b_bounds.union(bounds);
        overall = overall.union(bounds);
        segments.push(IndexedSeg {
          boundary: b_idx,
          index: s_idx,
          segment,
          bounds,
        });
      }
      let winding = Some(ChainWinding::build(&segs));
      boundaries.push(BoundaryIndex {
        segments: segs,
        bounds: b_bounds,
        winding,
      });
    }
    if overall.is_empty() {
      overall = Bounds {
        min: Point2::new(0.0, 0.0),
        max: Point2::new(0.0, 0.0),
      };
    }
    let margin = tolerance.epsilon.max(1.0e-9);
    let grid = SegmentGrid::build(&segments, overall, margin);

    let b_count = boundaries.len().max(1) as f64;
    let width = (overall.max.x - overall.min.x).abs().max(1.0);
    let height = (overall.max.y - overall.min.y).abs().max(1.0);
    let area_cell = (width * height / b_count).sqrt();
    let boundary_cell_size = area_cell.clamp(0.5, 100.0).max(margin.max(1.0e-6));
    let boundary_origin = overall.min;
    let mut boundary_grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let b_cell = |x: f64, y: f64| -> (i32, i32) {
      (
        ((x - boundary_origin.x) / boundary_cell_size).floor() as i32,
        ((y - boundary_origin.y) / boundary_cell_size).floor() as i32,
      )
    };
    for (index, boundary) in boundaries.iter().enumerate() {
      let b = boundary.bounds.expand(margin);
      let (min_cx, min_cy) = b_cell(b.min.x, b.min.y);
      let (max_cx, max_cy) = b_cell(b.max.x, b.max.y);
      for cx in min_cx..=max_cx {
        for cy in min_cy..=max_cy {
          boundary_grid.entry((cx, cy)).or_default().push(index);
        }
      }
    }

    Self {
      boundaries,
      segments,
      grid,
      boundary_grid,
      boundary_cell_size,
      boundary_origin,
    }
  }

  /// Whether `point` is material, equivalent to
  /// [`Region::contains`](crate::region::Region::contains): a point within `tolerance` of any
  /// boundary is not material, otherwise parity of winding over the boundaries decides.
  pub fn contains(&self, point: Point2, tolerance: crate::TolerancePolicy) -> bool {
    if self.boundaries.is_empty() {
      return false;
    }
    let mut enclosed = 0_usize;
    // One query is all a bare `contains` has, so its scratch is its own. The union, which asks many,
    // keeps one per operand instead — see [`BoundaryStamp`].
    let mut stamp = BoundaryStamp::new();
    self
      .for_candidate_boundaries(
        &mut stamp,
        point,
        tolerance.epsilon,
        |index, boundary| match self.classify_boundary(index, boundary, point, tolerance.epsilon) {
          Membership::OnBoundary => Err(()),
          Membership::Inside => {
            enclosed += 1;
            Ok(())
          }
          Membership::Outside => Ok(()),
        },
      )
      .is_ok()
      && enclosed % 2 == 1
  }

  /// Membership test equivalent to [`enclosed_by`], but using precomputed segments and spatial
  /// filtering for the boundary-distance check. Winding/parity semantics are preserved exactly.
  fn enclosed_by(
    &self,
    stamp: &mut BoundaryStamp,
    skip: Option<usize>,
    point: Point2,
    tolerance: crate::TolerancePolicy,
  ) -> Option<bool> {
    // The band a probe point may sit inside without an answer is the computational resolution; see
    // the free [`enclosed_by`] for why it is not `epsilon`.
    let eps = numerical_band(tolerance);
    let mut enclosed = 0_usize;
    let result = self.for_candidate_boundaries(stamp, point, eps, |index, boundary| {
      if Some(index) == skip {
        // Same rule as the non-indexed path: parity of the boundary's winding number, without the
        // on-boundary short-circuit used for non-skipped boundaries.
        if !point_inside_bounds(boundary.bounds, point, 0.0) {
          return Ok(());
        }
        // A point essentially on the boundary is the one case where the chain index and the angle sum
        // can disagree (there is no side to count from), so that case keeps the original angle sum.
        // Every other point is away from the boundary and the chain index is the same integer.
        let winding = if self.near_boundary(index, point, WINDING_FALLBACK_BAND) {
          winding_number_of_segments(&boundary.segments, point)
        } else {
          boundary
            .winding_number(point)
            .unwrap_or_else(|| winding_number_of_segments(&boundary.segments, point))
        };
        if winding.rem_euclid(2) == 1 {
          enclosed += 1;
        }
        return Ok(());
      }
      match self.classify_boundary(index, boundary, point, eps) {
        Membership::OnBoundary => Err(()),
        Membership::Inside => {
          enclosed += 1;
          Ok(())
        }
        Membership::Outside => Ok(()),
      }
    });
    result.ok().map(|()| enclosed % 2 == 1)
  }

  fn for_candidate_boundaries(
    &self,
    stamp: &mut BoundaryStamp,
    point: Point2,
    eps: f64,
    mut visit: impl FnMut(usize, &BoundaryIndex) -> Result<(), ()>,
  ) -> Result<(), ()> {
    if self.boundaries.is_empty() {
      return Ok(());
    }
    let cx = ((point.x - self.boundary_origin.x) / self.boundary_cell_size).floor() as i32;
    let cy = ((point.y - self.boundary_origin.y) / self.boundary_cell_size).floor() as i32;
    let extra = ((eps / self.boundary_cell_size).ceil() as i32).max(0);
    // The marks are the same size for every query this index answers, so the buffer is the caller's and
    // not this query's; `generation` is what makes it a fresh query. The counter this feeds counts that
    // sizing only: an allocation added beside the stamp in this loop is invisible to it.
    let generation = stamp.begin_query(self.boundaries.len());
    for dx in -extra..=extra {
      for dy in -extra..=extra {
        if let Some(ids) = self.boundary_grid.get(&(cx + dx, cy + dy)) {
          for &id in ids {
            if stamp.marks[id] == generation {
              continue;
            }
            stamp.marks[id] = generation;
            visit(id, &self.boundaries[id])?;
          }
        }
      }
    }
    Ok(())
  }

  fn classify_boundary(
    &self,
    boundary_index: usize,
    boundary: &BoundaryIndex,
    point: Point2,
    eps: f64,
  ) -> Membership {
    let in_expanded = point_inside_bounds(boundary.bounds, point, eps);
    if !in_expanded {
      return Membership::Outside;
    }
    let in_tight = point_inside_bounds(boundary.bounds, point, 0.0);
    // A point within tolerance of any segment of this boundary is on it.
    if self.near_boundary(boundary_index, point, eps) {
      return Membership::OnBoundary;
    }
    // Outside the contour's bounds (and not on it) means outside the contour; a point in the
    // margin band cannot be inside the contour, so the winding test is unnecessary.
    if !in_tight {
      return Membership::Outside;
    }
    // The near-boundary case returned above, so the point is away from this boundary and the chain index
    // is the same integer the angle sum would report. A boundary the chain tree cannot answer falls
    // back to the angle sum.
    let winding = boundary
      .winding_number(point)
      .unwrap_or_else(|| winding_number_of_segments(&boundary.segments, point));
    if winding == 0 {
      Membership::Outside
    } else {
      Membership::Inside
    }
  }

  /// True if `point` is within `eps` of any segment of `boundary_index`.
  fn near_boundary(&self, boundary_index: usize, point: Point2, eps: f64) -> bool {
    let query = Bounds {
      min: Point2::new(point.x, point.y),
      max: Point2::new(point.x, point.y),
    }
    .expand(eps);
    let mut found = false;
    self.grid.query_bounds(query, |id| {
      if found {
        return;
      }
      let seg = self.segments[id];
      if seg.boundary != boundary_index {
        return;
      }
      if seg
        .bounds
        .expand(eps)
        .contains(point, crate::TolerancePolicy::uniform(0.0))
        && seg.segment.distance_to_point(point) <= eps
      {
        found = true;
      }
    });
    found
  }

  /// Whether the way from a piece to one of its probe points crosses a boundary of this region.
  ///
  /// A side probe asks "is material on this side of this piece?" at a distance from the piece, and its
  /// answer is about the piece's side only while nothing lies in between. Two boundaries closer than
  /// that distance — and it is a fraction of the *piece's* length, so it can be hundreds of times the
  /// gap — make the probe answer for the far side of the nearer boundary, so the piece is classified as
  /// if it stood on the other side of it. Measured (task 123): two discs of radius `0.05` flashed 142 nm
  /// apart put their 78.5 µm quarter arcs at 0.786 nm, 12.6 nm, 201 nm and 3.2 µm, the 201 nm and 3.2 µm
  /// probes stepped over the other disc's boundary, both interior quarters were kept instead of dropped,
  /// and the union was composed as the two crescents of the symmetric difference — `2.839999046e-5` mm²
  /// against `7.869830559e-3` mm², **99.64 % of the material lost with no refusal**.
  ///
  /// `skip` is the boundary the piece belongs to: the piece lies *on* it, so a crossing there is the
  /// piece itself and is not a crossing to report. A crossing within the numerical band of the probe's
  /// own start is the same case. Running along a boundary counts, because a probe that cannot leave a
  /// curve is as far from a free side as one that crosses it.
  fn crossed_between(
    &self,
    piece: Segment,
    skip: Option<usize>,
    from: Point2,
    to: Point2,
    tolerance: crate::TolerancePolicy,
  ) -> bool {
    let band = numerical_band(tolerance);
    let probe = Segment::Line(LineSeg::new(from, to));
    let mut crossed = false;
    self.grid.query_bounds(probe.bounds().expand(band), |id| {
      if crossed {
        return;
      }
      let candidate = self.segments[id];
      if candidate.segment == piece || Some(candidate.boundary) == skip {
        return;
      }
      match intersect(probe, candidate.segment, tolerance) {
        Intersections::Point(point) => {
          if point.distance_to(from) > band {
            crossed = true;
          }
        }
        Intersections::Points(first, second) => {
          if first.distance_to(from) > band || second.distance_to(from) > band {
            crossed = true;
          }
        }
        Intersections::Coincident => crossed = true,
        Intersections::None | Intersections::Tangent(_) => {}
      }
    });
    crossed
  }
}

/// Point inside (or on edge of) bounds, with an optional outward expansion.
fn point_inside_bounds(bounds: Bounds, point: Point2, expand: f64) -> bool {
  if bounds.is_empty() {
    return false;
  }
  point.x >= bounds.min.x - expand
    && point.x <= bounds.max.x + expand
    && point.y >= bounds.min.y - expand
    && point.y <= bounds.max.y + expand
}

/// Winding number of a closed contour given as precomputed segments, same angle-sum algorithm as
/// [`crate::winding::winding_number`].
fn winding_number_of_segments(segments: &[Segment], point: Point2) -> i32 {
  if segments.is_empty() {
    return 0;
  }
  let total: f64 = segments
    .iter()
    .map(|segment| winding_contribution(*segment, point))
    .sum();
  (total / TAU).round() as i32
}

/// The angle one segment subtends at `point`, mirroring `crate::winding::contribution`.
fn winding_contribution(segment: Segment, point: Point2) -> f64 {
  match segment {
    Segment::Line(line) => {
      let from = line.start - point;
      let to = line.end - point;
      if from.length_squared() == 0.0 || to.length_squared() == 0.0 {
        0.0
      } else {
        from.cross(to).atan2(from.dot(to))
      }
    }
    Segment::Arc(arc) => arc_winding_contribution(arc, point),
  }
}

/// Arc winding contribution, mirroring `crate::winding::arc_contribution` and its helpers.
fn arc_winding_contribution(arc: Arc, point: Point2) -> f64 {
  use std::f64::consts::PI;
  let centre = arc.center();
  let radius = arc.radius();
  let height = point.y - centre.y;

  let mut cuts = vec![0.0_f64, 1.0];
  let remaining = radius * radius - height * height;
  if remaining > 0.0 {
    let half_chord = remaining.sqrt();
    for x in [centre.x - half_chord, centre.x + half_chord] {
      let angle = height.atan2(x - centre.x);
      if let Some(fraction) = fraction_at_angle_arc(arc, angle) {
        if fraction > 1.0e-12 && fraction < 1.0 - 1.0e-12 {
          cuts.push(fraction);
        }
      }
    }
  }
  cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
  cuts.dedup_by(|a, b| (*a - *b).abs() <= 1.0e-12);

  let mut total = 0.0;
  for window in cuts.windows(2) {
    let (from, to) = (window[0], window[1]);
    if to - from <= 1.0e-12 {
      continue;
    }
    let start = arc.point_at_fraction(from) - point;
    let end = arc.point_at_fraction(to) - point;
    let middle = arc.point_at_fraction((from + to) * 0.5) - point;
    let below = middle.y < 0.0;
    total += branch_angle_vec(end, below, PI) - branch_angle_vec(start, below, PI);
  }
  total
}

fn fraction_at_angle_arc(arc: Arc, angle: f64) -> Option<f64> {
  let sweep = arc.sweep();
  let magnitude = sweep.abs();
  let start = arc.start_angle();
  let travelled = if sweep >= 0.0 {
    (angle - start).rem_euclid(TAU)
  } else {
    (start - angle).rem_euclid(TAU)
  };
  if travelled > magnitude {
    return None;
  }
  Some(travelled / magnitude)
}

fn branch_angle_vec(vector: Vec2, below: bool, pi: f64) -> f64 {
  if vector.length_squared() == 0.0 {
    return 0.0;
  }
  let on_line = vector.y.abs() <= 1.0e-9 * vector.length();
  if on_line {
    return match (below, vector.x > 0.0) {
      (true, true) => TAU,
      (_, true) => 0.0,
      (_, false) => pi,
    };
  }
  if below && vector.y < 0.0 {
    let angle = vector.angle();
    return if angle < 0.0 { angle + TAU } else { angle };
  }
  vector.angle()
}

/// Where a piece goes in the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
  /// Keep it as it is: the result's material is on its left.
  Keep,
  /// Reverse it: the result's material is on its right.
  Reverse,
  /// Drop it: the result looks the same on both sides.
  Drop,
}

fn combine_with_indexed(
  _a: &Region,
  _b: &Region,
  ia: &RegionIndex,
  ib: &RegionIndex,
  op: BooleanOp,
  tolerance: crate::TolerancePolicy,
  detect_near_misses: bool,
  scratch: &mut UnionScratch,
) -> Result<Combined, GeomError> {
  // One arrangement over both regions, so no piece ever straddles the predicate's answer: every
  // segment is cut where it meets the other region's boundaries as well as its own.
  let mut pieces: Vec<Piece> = Vec::new();
  let mut re_cut = false;
  // Near-miss junctions are detected only on retry after an unchainable arrangement, so
  // legitimate gaps in well-formed arrangements are never snapped.
  let mut near_miss_snaps: Vec<(Point2, Point2)> = Vec::new();

  let mut stamp_a = vec![0u32; ia.segments.len()];
  let mut stamp_b = vec![0u32; ib.segments.len()];
  let mut stamp: u32 = 1;

  let sides = [(true, ia, ib), (false, ib, ia)];
  for (from_a, own, foreign) in sides {
    let (own_stamp, foreign_stamp) = if from_a {
      (&mut stamp_a, &mut stamp_b)
    } else {
      (&mut stamp_b, &mut stamp_a)
    };
    for seg in &own.segments {
      let segment = seg.segment;
      let mut fractions = vec![0.0_f64, 1.0];
      // The window the index is asked with. Near-miss detection reaches farther than a crossing does,
      // by exactly what the near-miss rule can accept — [`near_miss_radius`] derives it from the rule's
      // own numbers — so one query answers both halves of the scan and the O(n²) sibling walk is gone.
      // Only the radius differs.
      let query = segment.bounds().expand(if detect_near_misses {
        near_miss_radius(segment, tolerance)
      } else {
        tolerance.epsilon
      });

      // Cut against siblings in the same region, excluding the segment itself.
      stamp = stamp.wrapping_add(1);
      if stamp == 0 {
        own_stamp.fill(0);
        stamp = 1;
      }
      own.grid.query_bounds(query, |id| {
        if own_stamp[id] == stamp {
          return;
        }
        own_stamp[id] = stamp;
        let other = own.segments[id];
        if other.boundary == seg.boundary && other.index == seg.index {
          return;
        }
        push_fractions(
          &mut fractions,
          segment,
          std::iter::once(other.segment),
          tolerance,
          &mut re_cut,
          &mut near_miss_snaps,
          detect_near_misses,
        );
      });

      // Cut against every segment of the other region.
      stamp = stamp.wrapping_add(1);
      if stamp == 0 {
        foreign_stamp.fill(0);
        stamp = 1;
      }
      foreign.grid.query_bounds(query, |id| {
        if foreign_stamp[id] == stamp {
          return;
        }
        foreign_stamp[id] = stamp;
        let other = foreign.segments[id];
        push_fractions(
          &mut fractions,
          segment,
          std::iter::once(other.segment),
          tolerance,
          &mut re_cut,
          &mut near_miss_snaps,
          detect_near_misses,
        );
      });

      let fractions = dedup(&mut fractions, segment, tolerance);
      for piece in split_at(segment, &fractions)? {
        pieces.push(Piece {
          from_a,
          path: seg.boundary,
          segment: piece,
        });
      }
    }
  }
  // Pieces are classified first and contracted afterwards, in that order, exactly as before: folding
  // a piece *before* the decision would record a snap for slivers the classification would have
  // dropped, and those snaps would identify junctions that are not one junction. What is new is only
  // what happens when the classification cannot answer — see the `None` arm below.
  let weld = coincidence_band(tolerance);
  let mut folded = 0_usize;
  let mut survivors: Vec<(Segment, bool, bool)> = Vec::with_capacity(pieces.len());
  // Where in `survivors` the pieces nobody could classify landed, so the envelope below can ask about
  // them once the classify-away pieces are known: see [`unclassified_nobody_carries`].
  let mut unclassified: Vec<usize> = Vec::new();
  for piece in &pieces {
    match decide_indexed(
      *piece,
      ia,
      ib,
      op,
      tolerance,
      &near_miss_snaps,
      &mut scratch.a,
      &mut scratch.b,
    )? {
      Some((Decision::Keep, far_flip_boundary)) => {
        survivors.push((piece.segment, piece.from_a, far_flip_boundary));
      }
      Some((Decision::Reverse, far_flip_boundary)) => {
        survivors.push((piece.segment.reversed(), piece.from_a, far_flip_boundary));
      }
      Some((Decision::Drop, _)) => {}
      None => {
        // No probe could be placed beside this piece: every distance the piece has room for landed
        // inside some boundary's band, so there is no side to be asked about. That is a fact about
        // the arrangement and not a failure of it, and it is not by itself a reason to refuse the
        // layer: a piece nobody can put a probe beside is a piece the arrangement cannot see the
        // *sides* of, which is what a sliver thinner than the band is. So the piece itself is
        // contributed as it arrived — nothing was observed to reverse it, and `far_flip` records an
        // observation about far probes, of which there are none — subject to the envelope the next
        // paragraph states and [`unclassified_nobody_carries`] enforces:
        //
        // * the contraction below folds it if it is no longer than the welding distance — the same
        //   rule that already folds every *classifiable* piece of that length, on the same snap list
        //   and under the same counter, so a piece the band swallows is folded exactly once and
        //   reported;
        // * `dedup_pieces` and `drop_doubled_edges` still ask whether it is the same edge as another
        //   piece, by identity and within the coincidence band, which is the question a piece lying
        //   inside that band is actually the answer to;
        // * the walk still refuses if the result cannot close, so a piece kept where it should have
        //   been dropped fails loudly instead of quietly.
        //
        // Dropping it here instead would discard real boundary the walk has no other copy of, and
        // folding it here would identify two ends regardless of their distance — which for a piece
        // *longer* than the weld is the one thing the contraction is careful never to do.
        unclassified.push(survivors.len());
        survivors.push((piece.segment, piece.from_a, false));
      }
    }
  }
  unclassified_nobody_carries(&survivors, &unclassified, tolerance)?;
  // A doubled edge is not a boundary: crossing it flips parity twice, so a region that kept both
  // copies would enclose nothing at all while its boundaries still summed to a nonzero area. Two
  // inputs that share a boundary produce exactly that -- identical regions, or a hole touching the
  // outer edge along a segment -- so identical pieces are kept once.
  let survivors = dedup_pieces(survivors, tolerance);
  // Two boundaries that run within the tolerance of each other are one edge in the arrangement.
  // Keeping both leaves a strip thinner than any probe can resolve, whose ends become vertices the
  // walk cannot pair; the edge is contributed once, as the input order already decides for identical
  // pieces. See [`drop_doubled_edges`].
  let survivors = drop_doubled_edges(survivors, tolerance);
  // A piece no longer than the welding distance has no representable length here: its two ends weld
  // into one vertex, so keeping it would collapse it to a point and dropping it outright would leave
  // the junction at odd degree. The operation is a *contraction* — remove it and identify its ends, so
  // the neighbours it joined still meet — and it is counted.
  let mut contracted: Vec<(Segment, bool, bool)> = Vec::with_capacity(survivors.len());
  for (segment, owner, far_flip) in survivors {
    if segment.length() <= weld {
      near_miss_snaps.push((segment.start_point(), segment.end_point()));
      folded += 1;
    } else {
      contracted.push((segment, owner, far_flip));
    }
  }
  let survivors = contracted;
  if survivors.is_empty() {
    return Ok(Combined::Empty);
  }
  let mut segments: Vec<Segment> = Vec::with_capacity(survivors.len());
  let mut owners: Vec<bool> = Vec::with_capacity(survivors.len());
  let mut far_flips: Vec<bool> = Vec::with_capacity(survivors.len());
  for (s, o, f) in survivors {
    segments.push(s);
    owners.push(o);
    far_flips.push(f);
  }
  if detect_near_misses && !near_miss_snaps.is_empty() {
    let odd_points = odd_degree_points(&segments, tolerance);
    if odd_points.is_empty() {
      near_miss_snaps.clear();
    } else {
      near_miss_snaps.retain(|snap| snap_relevant_to_odd_degree(*snap, &odd_points, tolerance));
    }
  }
  // 063: when retrying an unchainable arrangement, a boundary piece whose two closest probes agreed
  // on Drop but farther probes flipped it to Keep/Reverse can leave a dangling leaf where an adjacent
  // interior piece was correctly dropped (asm 5025/top_r1: b0->top). Drop such far-flip boundary
  // pieces, then if the graph is pure open chains (degree-1/2) snap close degree-1 pairs.
  // Bound retry-repair work: on severely broken arrangements the extra repair/assemble passes can
  // stall for minutes with no convergence, turning a bounded unchainable failure into prolonged
  // processing. Skip repair when the arrangement is pathological.
  //
  // **What "pathological" means, measured (task 141 T4).** The bound used to be a piece count
  // (`segments.len() <= 6000`) and that asked the wrong question: a layer with 9,732 pieces and
  // **thirty-two** dangling ends is not a broken arrangement, it is a good one with sixteen gaps, and
  // the piece count turned every such layer into a refusal instead of a repair. Measured on the corpus:
  // `kicad-large-pours/bottom` refused with «the arrangement revisits a piece», its arrangement carried
  // `d1=32 d3=0`, and the repair — which was never allowed to run — pairs those sixteen gaps and
  // composes the layer to 266 boundaries / 20,631.679356 mm² in 2.4 s. Eight more layers were refused
  // for the same reason at 8,054 to 19,495 pieces.
  //
  // The pathology the comment above describes is the **number of dangling ends** — that is both what
  // makes a repair hopeless and what its cost grows with, `d1²` pairwise distances — and it is already
  // bounded by [`RETRY_REPAIR_MAX_DEGREE1`] below. So the piece count is dropped and the degree-1 bound
  // stands alone.
  //
  // The bound is 4,096 because the corpus' largest census is **1,624** (`kicad-4l-pours/inner1`, whose
  // 19,488-piece arrangement is repaired and composed to 840 boundaries / 9,434.582523 mm² in 3.3 s
  // end-to-end) and 4,096 is that with room for a board twice its size; the 16.7 M distance tests it
  // admits are what the pairing costs, and the whole worst layer measures 3.3 s. It was 256 — a number
  // no measurement produced, and below six layers of the corpus.
  const RETRY_REPAIR_MAX_DEGREE1: usize = 4096;
  if detect_near_misses {
    let trace_repair = std::env::var_os("CAMCRAFT_TRACE_063").is_some();
    let any_far_flip = far_flips.iter().any(|f| *f);
    if any_far_flip {
      let mut s2 = Vec::with_capacity(segments.len());
      let mut o2 = Vec::with_capacity(segments.len());
      let mut f2 = Vec::with_capacity(segments.len());
      for i in 0..segments.len() {
        if !far_flips[i] {
          s2.push(segments[i]);
          o2.push(owners[i]);
          f2.push(false);
        } else if trace_repair {
          use std::io::Write as _;
          if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/tmp/trace_063_repair.log")
          {
            let s = segments[i].start_point();
            let e = segments[i].end_point();
            let _ = writeln!(
              f,
              "REPAIR_DROP i={} s=({:.9},{:.9}) e=({:.9},{:.9})",
              i, s.x, s.y, e.x, e.y
            );
          }
        }
      }
      if !s2.is_empty() {
        let mut repaired_snaps = near_miss_snaps.clone();
        let repaired_odd = odd_degree_points(&s2, tolerance);
        if repaired_odd.is_empty() {
          repaired_snaps.clear();
        } else if !repaired_snaps.is_empty() {
          repaired_snaps
            .retain(|snap| snap_relevant_to_odd_degree(*snap, &repaired_odd, tolerance));
        }
        let mut flattened = false;
        let valid_snaps = filter_valid_snaps(&s2, &repaired_snaps);
        match assemble(&s2, &o2, tolerance, &mut flattened, &valid_snaps) {
          Ok(boundaries) => {
            if trace_repair {
              use std::io::Write as _;
              if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("/tmp/trace_063_repair.log")
              {
                let _ = writeln!(f, "REPAIR_OK segs={} bounds={}", s2.len(), boundaries.len());
              }
            }
            return Ok(Combined::Region {
              region: Region { boundaries },
              flattened,
              folded,
            });
          }
          Err(_) => {
            // Adopt the far-flip-repaired set as the working baseline.
            segments = s2;
            owners = o2;
            far_flips = f2;
          }
        }
      }
    }

    // If the current set has only degree-1/degree-2 vertices (open chains with micro-gaps),
    // try to snap close degree-1 endpoint pairs to each other and reassemble.
    //
    // The census below is the same question [`assemble`] asks when it welds two ends into one vertex,
    // so it is asked at the same band and not at the comparison tolerance: a census that coalesces ends
    // twenty times farther apart than the weld reports degree 2 where the walk sees two degree-1
    // vertices, the repair declines to run, and the layer is refused with exactly the message the repair
    // exists to prevent (task 118 L5).
    //
    // The rewrites below are a *different* question — "is this end already at the midpoint" — and they
    // ask it exactly, not at that band. The midpoint of a pair inside the pairing window is by
    // construction closer to both ends than the welding band is wide, so a proximity test there vetoes
    // the very pairs the census has just called two ends (task 118: two ends 1.414 µm apart at
    // `uniform(1e-6)`, midpoint 0.707 µm from each, welding 1 µm, and `bottom` refused).
    let welding = numerical(tolerance);
    let vertices = vertex_census(&segments, welding);
    let mut d1 = 0usize;
    let mut _d2 = 0usize;
    let mut d3 = 0usize;
    let mut d4p = 0usize;
    for (_, d) in &vertices {
      match *d {
        1 => d1 += 1,
        2 => _d2 += 1,
        3 => d3 += 1,
        _ => d4p += 1,
      }
    }
    // A degree-4 vertex is an ordinary crossing of a valid arrangement, not an ambiguity by itself,
    // so it must not veto pairing the dangling ends around it. What it does change is how wide the
    // pairing window may be: with crossings present, the comparison tolerance would let two ends of
    // unrelated contours be paired across a real gap. The arithmetic window is safe because a gap of
    // a few weld bands is the input's coordinate quantization (a 1 nm fabrication grid turns one
    // junction into ends sqrt(2), sqrt(5), 2, ... nm apart), not geometry the board contains, and the
    // finest feature the kernel keeps apart is 47 nm (task 115). A degree-3 vertex stays a veto: it
    // is a T-junction the walk cannot pair, and closing it would join a contour to the middle of
    // another.
    let pairing_window = if d3 != 0 {
      None
    } else if d4p == 0 {
      Some(tolerance.epsilon.max(numerical_band(tolerance) * JOIN_LIMIT) + 1e-12)
    } else {
      Some(numerical_band(tolerance) * JOIN_LIMIT + 1e-12)
    };
    if let Some(join_limit) =
      pairing_window.filter(|_| (2..=RETRY_REPAIR_MAX_DEGREE1).contains(&d1))
    {
      let mut s3 = segments.clone();
      let d1_points: Vec<Point2> = vertices
        .iter()
        .filter(|(_, d)| *d == 1)
        .map(|(p, _)| *p)
        .collect();
      // A degree-1 end is repaired by pairing it with the nearest other degree-1 end. The window is
      // `max(epsilon, JOIN_LIMIT * numerical_band)`: the welding distance — the same distance at which
      // two ends are one junction everywhere else — and never narrower than a few of them, because a
      // repair that can only close what the welder already closed repairs nothing. The two terms are
      // not the same size, and the code is where they are read:
      //
      // * the second is `JOIN_LIMIT` resolutions, four micrometres at the canonical resolution (one
      //   micrometre). That is the number in machine terms and not a tolerance: the finest feature this
      //   kernel has to keep apart is `4.7e-5` mm (task 115), so a four-micrometre window cannot pair
      //   two ends the caller asked to keep distinct, and the gaps it does close are the arithmetic of a
      //   crossing, not geometry the board contains.
      // * the first is the caller's comparison tolerance, and at the floor it is the term that binds:
      //   `max(0.01, 4e-6)` is **0.01 mm**, ten micrometres and not four. A window taken from `epsilon`
      //   alone is the size of that finest feature, which is a minimum feature size wearing a numerical
      //   guard's name — the argument task 118 L5 made, and the reason this `epsilon` term is the
      //   disputed half of the expression rather than a settled one. It is inventoried as class (c),
      //   row B15 of task 121, and it closes with a measurement of every pair the repair actually
      //   closes under the two windows, which task 121 T4 owes. Until then this comment describes what
      //   runs and does not claim the window is four micrometres when it is ten. That window is the
      //   one for a pure degree-1/2 graph (`d4p == 0`); with crossings the `pairing_window` above is
      //   the arithmetic term alone.
      let mut changed = false;
      for (i, &p1) in d1_points.iter().enumerate() {
        let mut best_j = None;
        let mut best_d = f64::INFINITY;
        for (j, &p2) in d1_points.iter().enumerate() {
          if i == j {
            continue;
          }
          let d = p1.distance_to(p2);
          if d > 0.0 && d <= join_limit && d < best_d {
            best_d = d;
            best_j = Some(j);
          }
        }
        if let Some(j) = best_j {
          let q = d1_points[j];
          let target = Point2::new((p1.x + q.x) * 0.5, (p1.y + q.y) * 0.5);
          for seg in s3.iter_mut() {
            let sp = seg.start_point();
            let ep = seg.end_point();
            // `sp != target`, not `!sp.is_near(target, welding)`: the guard asks whether this end
            // already *is* the point the repair computed, which is exact identity; asking it at the
            // welding band makes every gap in (weld, 2·weld] unrepairable, and that interval is inside
            // the window the pairing above just accepted.
            if sp.is_near(p1, welding) && sp != target {
              match *seg {
                Segment::Line(_) => {
                  *seg = Segment::Line(LineSeg::new(target, ep));
                  changed = true;
                }
                Segment::Arc(arc) => {
                  let vs = target - arc.center();
                  let ve = ep - arc.center();
                  let new_start = vs.y.atan2(vs.x);
                  let new_end = ve.y.atan2(ve.x);
                  let sweep = if arc.sweep() >= 0.0 {
                    let mut s = new_end - new_start;
                    while s <= 0.0 {
                      s += std::f64::consts::TAU;
                    }
                    while s > std::f64::consts::TAU {
                      s -= std::f64::consts::TAU;
                    }
                    s
                  } else {
                    let mut s = new_end - new_start;
                    while s >= 0.0 {
                      s -= std::f64::consts::TAU;
                    }
                    while s < -std::f64::consts::TAU {
                      s += std::f64::consts::TAU;
                    }
                    s
                  };
                  if let Ok(a) = Arc::new(arc.center(), arc.radius(), new_start, sweep) {
                    *seg = Segment::Arc(a);
                    changed = true;
                  }
                }
              }
            } else if ep.is_near(p1, welding) && ep != target {
              match *seg {
                Segment::Line(_) => {
                  *seg = Segment::Line(LineSeg::new(sp, target));
                  changed = true;
                }
                Segment::Arc(arc) => {
                  let vs = sp - arc.center();
                  let ve = target - arc.center();
                  let new_start = vs.y.atan2(vs.x);
                  let new_end = ve.y.atan2(ve.x);
                  let sweep = if arc.sweep() >= 0.0 {
                    let mut s = new_end - new_start;
                    while s <= 0.0 {
                      s += std::f64::consts::TAU;
                    }
                    while s > std::f64::consts::TAU {
                      s -= std::f64::consts::TAU;
                    }
                    s
                  } else {
                    let mut s = new_end - new_start;
                    while s >= 0.0 {
                      s -= std::f64::consts::TAU;
                    }
                    while s < -std::f64::consts::TAU {
                      s += std::f64::consts::TAU;
                    }
                    s
                  };
                  if let Ok(a) = Arc::new(arc.center(), arc.radius(), new_start, sweep) {
                    *seg = Segment::Arc(a);
                    changed = true;
                  }
                }
              }
            }
          }
        }
      }
      if changed {
        let mut repaired_snaps3 = near_miss_snaps.clone();
        let odd3 = odd_degree_points(&s3, tolerance);
        if odd3.is_empty() {
          repaired_snaps3.clear();
        } else if !repaired_snaps3.is_empty() {
          repaired_snaps3.retain(|snap| snap_relevant_to_odd_degree(*snap, &odd3, tolerance));
        }
        let mut flattened = false;
        let valid_snaps = filter_valid_snaps(&s3, &repaired_snaps3);
        if let Ok(boundaries) = assemble(&s3, &owners, tolerance, &mut flattened, &valid_snaps) {
          if trace_repair {
            use std::io::Write as _;
            if let Ok(mut f) = std::fs::OpenOptions::new()
              .create(true)
              .append(true)
              .open("/tmp/trace_063_repair.log")
            {
              let _ = writeln!(
                f,
                "REPAIR_JOIN_OK segs={} bounds={}",
                s3.len(),
                boundaries.len()
              );
            }
          }
          return Ok(Combined::Region {
            region: Region { boundaries },
            flattened,
            folded,
          });
        }
        if trace_repair {
          use std::io::Write as _;
          if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/tmp/trace_063_repair.log")
          {
            let _ = writeln!(f, "REPAIR_JOIN_FAIL segs={}", s3.len());
          }
        }
      }
    }
  }

  let mut flattened = false;
  let valid_snaps = filter_valid_snaps(&segments, &near_miss_snaps);
  let boundaries = match assemble(&segments, &owners, tolerance, &mut flattened, &valid_snaps) {
    Ok(b) => b,
    Err(e) => {
      if std::env::var_os("CAMCRAFT_TRACE_FAIL").is_some() {
        let mut vertices: Vec<(Point2, usize)> = Vec::new();
        for seg in &segments {
          for point in [seg.start_point(), seg.end_point()] {
            if let Some(idx) = vertices
              .iter()
              .position(|(v, _)| v.is_near(point, tolerance))
            {
              vertices[idx].1 += 1;
            } else {
              vertices.push((point, 1));
            }
          }
        }
        let mut d1 = 0usize;
        let mut d2 = 0usize;
        let mut d3 = 0usize;
        let mut d4p = 0usize;
        for (_, d) in &vertices {
          match *d {
            1 => d1 += 1,
            2 => d2 += 1,
            3 => d3 += 1,
            _ => d4p += 1,
          }
        }
        eprintln!(
          "  FINAL_FAIL segs={} vertices={} deg1={} deg2={} deg3={} deg4+={} far_flips={} err={:?}",
          segments.len(),
          vertices.len(),
          d1,
          d2,
          d3,
          d4p,
          far_flips.iter().filter(|f| **f).count(),
          e
        );
      }
      return Err(e);
    }
  };
  Ok(Combined::Region {
    region: Region { boundaries },
    flattened,
    folded,
  })
}

/// Combine two regions.
///
/// The rule is the one [`normalize`] already applies to a single region, with the predicate evaluated
/// on both probes: a point is inside the result when [`BooleanOp::holds`] says so for its membership of
/// each input, a piece survives when the answer differs across it, and it is oriented so the
/// **result's** material is on its left. There is no per-operation special casing: a difference
/// inverts the second region by itself, because a piece inside it has the predicate false.
///
/// # Errors
///
/// Returns the first piece the tolerance cannot resolve, with the inspection that failed. A piece that
/// lies within a boundary's band at every probe distance is refused rather than classified by guess.
pub fn combine(
  a: &Region,
  b: &Region,
  op: BooleanOp,
  tolerance: crate::TolerancePolicy,
) -> Result<Combined, GeomError> {
  combine_measured(a, b, op, tolerance).map(|(combined, _scratch)| combined)
}

/// [`combine`], handing back the scratch the union itself allocated for its queries.
///
/// `combine` is this function with the measurement dropped, so the counters are the ones the
/// **production path** used: a per-query allocation reintroduced anywhere inside `combine` — in this
/// function, in [`combine_with_indexed`], or in the stamp below it — moves this count. A count read from
/// a scratch the *caller* owned would not see that, which is why the union's own scratch is returned
/// instead of accepted. The property being counted is task 122 S11; see [`BoundaryStamp::begin_query`].
fn combine_measured(
  a: &Region,
  b: &Region,
  op: BooleanOp,
  tolerance: crate::TolerancePolicy,
) -> Result<(Combined, UnionScratch), GeomError> {
  if !tolerance.epsilon.is_finite()
    || tolerance.epsilon <= 0.0
    || !tolerance.resolution.is_finite()
    || tolerance.resolution <= 0.0
  {
    return Err(GeomError::EditRefused {
      reason: "a set operation needs a positive, finite tolerance",
    });
  }

  let ia = RegionIndex::build(a, tolerance);
  let ib = RegionIndex::build(b, tolerance);
  // One scratch for the whole union, the near-miss retry included: the boundary-visit marks are
  // invariant across every query the union asks (task 122 S11).
  let mut scratch = UnionScratch::new();
  let combined = match combine_with_indexed(a, b, &ia, &ib, op, tolerance, false, &mut scratch) {
    Ok(result) => result,
    Err(err) if is_unchainable_error(&err) => {
      let res = combine_with_indexed(a, b, &ia, &ib, op, tolerance, true, &mut scratch);
      if std::env::var_os("CAMCRAFT_TRACE_FAIL").is_some() {
        if let Err(ref e) = res {
          eprintln!(
            "COMBINE_FAIL a_bounds={} b_bounds={} op={:?} err={:?}",
            a.boundaries.len(),
            b.boundaries.len(),
            op,
            e
          );
        }
      }
      res?
    }
    Err(err) => return Err(err),
  };
  Ok((combined, scratch))
}

/// Decide where a piece goes by asking the predicate on both of its sides.
///
/// `None` is the answer "no probe can be placed beside this piece": the arrangement cannot see a side
/// of it, which the caller turns into the sliver rule the rest of the arrangement already applies.
/// See [`combine_with_indexed`].
fn decide_indexed(
  piece: Piece,
  a: &RegionIndex,
  b: &RegionIndex,
  op: BooleanOp,
  tolerance: crate::TolerancePolicy,
  near_miss_snaps: &[(Point2, Point2)],
  stamp_a: &mut BoundaryStamp,
  stamp_b: &mut BoundaryStamp,
) -> Result<Option<(Decision, bool)>, GeomError> {
  let segment = piece.segment;
  let length = segment.length();
  if length <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a zero-length piece cannot be classified",
    });
  }
  // 063 T1 instrument: the missing 0.208 mm piece on kicad-2l-simple/top.
  let trace_063 = std::env::var_os("CAMCRAFT_TRACE_063").is_some() && {
    let va = Point2::new(148.699500, -87.652139294);
    let vb = Point2::new(148.699500, -87.443774000);
    let s = segment.start_point();
    let e = segment.end_point();
    let near = 0.02_f64;
    (s.distance_to(va) < near && e.distance_to(vb) < near)
      || (s.distance_to(vb) < near && e.distance_to(va) < near)
  };
  // A piece's own boundary is skipped on its own side, exactly as the single-region walk does; the
  // other region's boundaries are all consulted.
  let skip_a = if piece.from_a { Some(piece.path) } else { None };
  let skip_b = if piece.from_a { None } else { Some(piece.path) };
  // Same rule as `material_side`: the probe is floored by the computational resolution, never by
  // `epsilon`.
  let base = (length * PROBE_STEP).max(PROBE_FLOOR);
  let mut samples: Vec<(Decision, usize)> = Vec::with_capacity(PROBE_TRIES);
  let mut trace_lines: Vec<String> = Vec::new();
  if trace_063 {
    trace_lines.push(format!(
      "PIECE from_a={} path={:?} len={:.12} s=({:.9},{:.9}) e=({:.9},{:.9}) op={:?} skip_a={:?} skip_b={:?} base={:.6e}",
      piece.from_a,
      piece.path,
      length,
      segment.start_point().x,
      segment.start_point().y,
      segment.end_point().x,
      segment.end_point().y,
      op,
      skip_a,
      skip_b,
      base,
    ));
  }
  for attempt in 0..PROBE_TRIES {
    let distance = base * PROBE_GROWTH.powi(attempt as i32);
    if distance * 2.0 > length {
      if trace_063 {
        trace_lines.push(format!(
          "  attempt={} distance={:.6e} STOP distance*2>len",
          attempt, distance
        ));
      }
      break;
    }
    let Some((left, right)) = probe_points(segment, distance) else {
      if trace_063 {
        trace_lines.push(format!(
          "  attempt={} distance={:.6e} STOP no-probe-points",
          attempt, distance
        ));
      }
      break;
    };
    let memberships = (
      a.enclosed_by(stamp_a, skip_a, left, tolerance),
      b.enclosed_by(stamp_b, skip_b, left, tolerance),
      a.enclosed_by(stamp_a, skip_a, right, tolerance),
      b.enclosed_by(stamp_b, skip_b, right, tolerance),
    );
    let (Some(left_a), Some(left_b), Some(right_a), Some(right_b)) = memberships else {
      // A probe landed within some boundary's band; step farther out and ask again.
      if trace_063 {
        trace_lines.push(format!(
          "  attempt={} distance={:.6e} BAND memberships={:?} left=({:.9},{:.9}) right=({:.9},{:.9})",
          attempt, distance, memberships, left.x, left.y, right.x, right.y
        ));
      }
      continue;
    };
    let left_inside = op.holds(left_a, left_b);
    let right_inside = op.holds(right_a, right_b);
    let decision = match (left_inside, right_inside) {
      (true, false) => Decision::Keep,
      (false, true) => Decision::Reverse,
      _ => Decision::Drop,
    };
    // The two probe points are laid out symmetrically about the piece's midpoint, so their average is
    // that midpoint — the point on the piece the probes were stepped away from.
    let middle = Point2::new((left.x + right.x) * 0.5, (left.y + right.y) * 0.5);
    let crossed = |point: Point2| {
      a.crossed_between(segment, skip_a, middle, point, tolerance)
        || b.crossed_between(segment, skip_b, middle, point, tolerance)
    };
    // A sample whose way to its probe points crossed a boundary is not about this piece: the probe
    // answered for the far side of the boundary it stepped over. Task 123: two discs 142 nm apart put
    // their 78.5 µm quarter arcs at 0.786 nm, 12.6 nm, 201 nm and 3.2 µm, the far two stepped over the
    // other disc's boundary, the quarter arc *inside* the other disc was kept instead of dropped, and the
    // union came back as the two crescents of the symmetric difference — 99.64 % of the material gone
    // with no refusal.
    //
    // Only a *disagreement* is adjudicated, and by that test. Samples are taken at growing distances, so
    // the first is the closest to the piece and the one least likely to have stepped over anything; a
    // sample that agrees with it changes nothing by being kept, which is why the crossing test only runs
    // when the two disagree. That keeps two behaviours measured rather than assumed: a piece the probes
    // already agree on is classified exactly as it was, and a pair closer together than the first probe
    // has no clear sample at all and keeps the answer every sample gave it. The alternative — treating
    // such a piece as unclassified — refuses a layer that composes: `kicad-large-pours/silk-top` (395
    // boundaries, `8662.348502` mm² at the floor) refused at command 3693 with "the arrangement is finer
    // than the tolerance can resolve", because its dense silk is exactly that case.
    if let Some((closest, _)) = samples.first().copied() {
      if decision != closest && (crossed(left) || crossed(right)) {
        if trace_063 {
          trace_lines.push(format!(
            "  attempt={} distance={:.6e} decision={:?} disagrees with {:?} across a boundary => skipped",
            attempt, distance, decision, closest
          ));
        }
        continue;
      }
    }
    if trace_063 {
      trace_lines.push(format!(
        "  attempt={} distance={:.6e} left_a={:?} left_b={:?} right_a={:?} right_b={:?} left_in={} right_in={} => {:?}",
        attempt, distance, left_a, left_b, right_a, right_b, left_inside, right_inside, decision
      ));
    }
    samples.push((decision, attempt));
  }
  let first_definitive = if samples.is_empty() {
    None
  } else {
    let counts_for = |samples: &[(Decision, usize)]| {
      let mut c = [0_u32; 3];
      for (d, _) in samples {
        let idx = match d {
          Decision::Keep => 0,
          Decision::Reverse => 1,
          Decision::Drop => 2,
        };
        c[idx] += 1;
      }
      c
    };
    let total = samples.len();
    let filtered: Vec<(Decision, usize)> = if total <= 2 {
      samples.clone()
    } else {
      let counts = counts_for(&samples);
      let kept: Vec<(Decision, usize)> = samples
        .iter()
        .copied()
        .filter(|(d, _)| {
          let idx = match d {
            Decision::Keep => 0,
            Decision::Reverse => 1,
            Decision::Drop => 2,
          };
          counts[idx] > 1
        })
        .collect();
      if kept.is_empty() {
        samples.clone()
      } else {
        kept
      }
    };
    let counts = counts_for(&filtered);
    let mut best = filtered[0].0;
    let mut best_count = 0_u32;
    let mut best_attempt = usize::MAX;
    for (d, attempt) in &filtered {
      let idx = match d {
        Decision::Keep => 0,
        Decision::Reverse => 1,
        Decision::Drop => 2,
      };
      let count = counts[idx];
      let priority = |d: Decision| match d {
        // Keeping a boundary avoids opening the arrangement; on a genuine tie prefer it.
        Decision::Keep => 2_u8,
        Decision::Reverse => 1,
        Decision::Drop => 0,
      };
      let better = if count != best_count {
        count > best_count
      } else if priority(*d) != priority(best) {
        priority(*d) > priority(best)
      } else {
        *attempt < best_attempt
      };
      if better {
        best = *d;
        best_count = count;
        best_attempt = *attempt;
      }
    }
    if trace_063 {
      trace_lines.push(format!(
        "  samples={:?} filtered={:?} counts(K,R,D)={:?} => {:?}",
        samples, filtered, counts, best
      ));
    }
    Some(best)
  };
  let far_flip =
    samples.len() >= 2 && samples[0].0 == Decision::Drop && samples[1].0 == Decision::Drop;
  if let Some(decision) = first_definitive {
    // A boundary at normal scale may straddle a thin sliver created by a near-miss junction;
    // a close probe detects it (both sides the same locally). Only run this guard on pieces
    // adjacent to a near-miss snap (one endpoint matches a snap endpoint or projection).
    let is_adjacent_to_snap = near_miss_snaps.iter().any(|(endpoint, projection)| {
      segment.start_point() == *endpoint
        || segment.end_point() == *endpoint
        || segment.start_point() == *projection
        || segment.end_point() == *projection
    });
    if trace_063 {
      trace_lines.push(format!(
        "  definitive={:?} adjacent_to_snap={}",
        decision, is_adjacent_to_snap
      ));
    }
    if is_adjacent_to_snap && matches!(decision, Decision::Keep | Decision::Reverse) {
      // Probe close to detect a thin sliver. Try smaller distances if a close probe suggests a
      // sliver, to avoid misclassifying a narrow valid feature that the probe stepped past.
      //
      // The start stays the sub-floor constant rather than `min_probe`; see the note in [`classify`]
      // for what raising it to the floor cost, and why deleting the guard instead is not equivalent
      // (task 121, row B16).
      let min_probe = (PROBE_FLOOR * 2.0).max(tolerance.epsilon);
      let mut probe = PROBE_FLOOR * PROBE_GROWTH.powi(2);
      let mut drop_as_sliver = false;
      while probe * 2.0 <= length && probe >= min_probe {
        if let Some((left, right)) = probe_points(segment, probe) {
          let memberships = (
            a.enclosed_by(stamp_a, skip_a, left, tolerance),
            b.enclosed_by(stamp_b, skip_b, left, tolerance),
            a.enclosed_by(stamp_a, skip_a, right, tolerance),
            b.enclosed_by(stamp_b, skip_b, right, tolerance),
          );
          match memberships {
            (Some(left_a), Some(left_b), Some(right_a), Some(right_b)) => {
              let left_inside = op.holds(left_a, left_b);
              let right_inside = op.holds(right_a, right_b);
              if left_inside == right_inside {
                drop_as_sliver = true;
                if trace_063 {
                  trace_lines.push(format!("  sliver-probe={:.6e} same-side => drop", probe));
                }
                probe /= PROBE_GROWTH;
                continue;
              } else {
                drop_as_sliver = false;
                if trace_063 {
                  trace_lines.push(format!(
                    "  sliver-probe={:.6e} different-side => keep-decision",
                    probe
                  ));
                }
                break;
              }
            }
            _ => {
              drop_as_sliver = false;
              if trace_063 {
                trace_lines.push(format!(
                  "  sliver-probe={:.6e} band => keep-decision",
                  probe
                ));
              }
              break;
            }
          }
        } else {
          break;
        }
      }
      if drop_as_sliver {
        if trace_063 {
          use std::io::Write as _;
          if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/tmp/trace_063.log")
          {
            for line in &trace_lines {
              let _ = writeln!(f, "{}", line);
            }
            let _ = writeln!(f, "  FINAL=Drop (sliver guard)");
            let _ = writeln!(f, "---");
          }
        }
        return Ok(Some((Decision::Drop, false)));
      }
    }
    if trace_063 {
      use std::io::Write as _;
      if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("/tmp/trace_063.log")
      {
        for line in &trace_lines {
          let _ = writeln!(f, "{}", line);
        }
        let _ = writeln!(
          f,
          "  FINAL={:?} far_flip_boundary={}",
          decision,
          far_flip && matches!(decision, Decision::Keep | Decision::Reverse)
        );
        let _ = writeln!(f, "---");
      }
    }
    return Ok(Some((
      decision,
      far_flip && matches!(decision, Decision::Keep | Decision::Reverse),
    )));
  }
  if trace_063 {
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new()
      .create(true)
      .append(true)
      .open("/tmp/trace_063.log")
    {
      for line in &trace_lines {
        let _ = writeln!(f, "{}", line);
      }
      let _ = writeln!(f, "  FINAL=NoProbe");
      let _ = writeln!(f, "---");
    }
  }
  // No probe escaped a boundary's band at any distance the piece has room for, so the piece has no
  // side to be asked about. That is the caller's decision to make, because it is a question about
  // the piece and not about the probes: see the `None` arm in [`combine_with_indexed`].
  Ok(None)
}

/// Keep one copy of each geometrically identical piece.
///
/// Two pieces are the same edge only when they are the same curve traversed the same way. Sharing
/// endpoints is not enough: two semicircles of the same circle meet at the same seam points but are
/// different curves, and both must survive. Pieces whose oriented endpoints and geometry agree
/// within tolerance are treated as duplicates to avoid non-manifold slivers from near-coincident
/// representations.
fn dedup_pieces(
  pieces: Vec<(Segment, bool, bool)>,
  tolerance: crate::TolerancePolicy,
) -> Vec<(Segment, bool, bool)> {
  let tol = numerical_band(tolerance);
  let cell = tol.max(1.0e-12);
  let key = |p: crate::point::Point2| -> (i64, i64) {
    ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64)
  };
  let same_point = |a: crate::point::Point2, b: crate::point::Point2| a.distance_to(b) <= tol;

  let equiv = |a: Segment, b: Segment| -> bool {
    let same_dir =
      same_point(a.start_point(), b.start_point()) && same_point(a.end_point(), b.end_point());
    let opp_dir =
      same_point(a.start_point(), b.end_point()) && same_point(a.end_point(), b.start_point());
    if !same_dir && !opp_dir {
      return false;
    }
    match (a, b) {
      (Segment::Line(_), Segment::Line(_)) => true,
      (Segment::Arc(a1), Segment::Arc(a2)) => {
        let sweep2 = if same_dir { a2.sweep() } else { -a2.sweep() };
        if a1.center().distance_to(a2.center()) <= tol
          && (a1.radius() - a2.radius()).abs() <= tol
          && (a1.sweep() - sweep2).abs() * a1.radius().max(1.0) <= tol
        {
          return true;
        }
        let b_cmp = if same_dir {
          Segment::Arc(a2)
        } else {
          Segment::Arc(a2.reversed())
        };
        let a_seg = Segment::Arc(a1);
        same_point(point_at(a_seg, 0.25), point_at(b_cmp, 0.25))
          && same_point(point_at(a_seg, 0.5), point_at(b_cmp, 0.5))
          && same_point(point_at(a_seg, 0.75), point_at(b_cmp, 0.75))
      }
      _ => false,
    }
  };

  type EndpointPairKey = ((i64, i64), (i64, i64));
  let mut index: HashMap<EndpointPairKey, Vec<usize>> = HashMap::new();
  let mut kept: Vec<(Segment, bool, bool)> = Vec::with_capacity(pieces.len());
  for (piece, owner, far_flip) in pieces {
    let sc = key(piece.start_point());
    let ec = key(piece.end_point());
    let mut duplicate = false;
    'search: for dsx in -1..=1 {
      for dsy in -1..=1 {
        for dex in -1..=1 {
          for dey in -1..=1 {
            let sk = (sc.0 + dsx, sc.1 + dsy);
            let ek = (ec.0 + dex, ec.1 + dey);
            if let Some(candidates) = index.get(&(sk, ek)) {
              for &ki in candidates {
                if equiv(piece, kept[ki].0) {
                  duplicate = true;
                  break 'search;
                }
              }
            }
          }
        }
      }
    }
    if duplicate {
      continue;
    }
    let idx = kept.len();
    index.entry((sc, ec)).or_default().push(idx);
    index.entry((ec, sc)).or_default().push(idx);
    kept.push((piece, owner, far_flip));
  }
  kept
}

/// Refuse the pieces no probe could classify that no surviving boundary carries.
///
/// `decide_indexed` answers `None` when every probe distance the piece has room for lands inside some
/// boundary's band, and the caller contributes the piece as it arrived. That is the right answer for
/// the two things such a piece can be, and the wrong answer for the third:
///
/// * **It is not an edge yet.** A piece no longer than the welding distance has no representable
///   length: its two ends weld into one vertex, so the contraction below folds it — on the same snap
///   list and under the same `folded` counter as every classifiable piece of that length. Nothing was
///   lost by not asking about its sides, so this case never refuses.
/// * **It is an edge something else already carries.** A piece lying within the coincidence band of
///   another surviving piece along its whole length is the same curve as that piece: the arrangement
///   owns the edge, and [`dedup_pieces`] and [`drop_doubled_edges`] ask the identity question that
///   decides it. Measured: two 1 µm squares that overlap by 3 nm contribute the overlap strip's short
///   edges twice each, the copies lie exactly on one another, and both are unclassifiable — the union
///   composes to the correct `2e-6` mm² and this envelope must not touch it.
/// * **It is an edge nobody carries, and it is longer than the weld.** Then nothing in the arrangement
///   can say whether the material is on its left or its right, and nothing folds it. Contributing it
///   leaves the walk to close the arrangement by itself, and the walk *does* close it: the retry repair
///   pairs degree-1 ends within `JOIN_LIMIT` welds of each other, and the two long edges of a 3 nm
///   strip are 3 nm apart. Measured: an intersection of two 1 µm squares overlapping by 3 nm returned
///   a closed contour of `1.5e-9` mm² where the strip is `3e-9`, with no message. That is the case this
///   function refuses, and it is reachable only at the width where one of the two short strip edges is
///   cut out and the other is not: measured at exactly three welds (3 nm), where the cut veto turns on
///   the `f64` residue of the corner subtraction. Narrower overlaps have both cuts vetoed and so no
///   strip edge to classify at all; that loss is a band decision recorded in task 120's log, and this
///   envelope cannot see it.
///
/// The threshold is the piece's own length against the **welding** distance and never the numerical
/// band alone, and that is a measurement and not a preference: the piece that makes
/// `kicad-2l-simple/top.gbr` import at the shipped policy is a `5.5356e-6` mm crescent — 5.5 numerical
/// bands, and still 2.8 welding distances, so an envelope that refused everything above the band would
/// re-break the layer `af3de1e` fixed. What separates it from the strip's edge is not its length but
/// that the neighbouring cap circle carries it: the two circles are `0.31` nm apart, well inside the
/// band, so it is the second case above and is contributed as it always was.
///
/// # Errors
///
/// [`UNRESOLVABLE`] when a piece above the welding distance is unclassifiable and nothing carries it.
fn unclassified_nobody_carries(
  survivors: &[(Segment, bool, bool)],
  unclassified: &[usize],
  tolerance: crate::TolerancePolicy,
) -> Result<(), GeomError> {
  if unclassified.is_empty() {
    return Ok(());
  }
  let weld = coincidence_band(tolerance);
  for &index in unclassified {
    let piece = survivors[index].0;
    // Folding is the answer for a piece with no representable length; see the contraction below.
    if piece.length() <= weld {
      continue;
    }
    let start = piece.start_point();
    let end = piece.end_point();
    let carried = survivors
      .iter()
      .enumerate()
      .any(|(other_index, (other, _, _))| {
        if other_index == index {
          return false;
        }
        // Cheap refusal first: a piece whose box both of this piece's ends fall inside is the only
        // kind that can carry it at the coincidence band, so the five-sample distance test never has
        // to run for the rest.
        let bounds = other.bounds().expand(weld);
        let inside = |point: Point2| {
          point.x >= bounds.min.x
            && point.x <= bounds.max.x
            && point.y >= bounds.min.y
            && point.y <= bounds.max.y
        };
        inside(start) && inside(end) && covers(*other, piece, weld)
      });
    if !carried {
      return Err(GeomError::EditRefused {
        reason: UNRESOLVABLE,
      });
    }
  }
  Ok(())
}

/// Whether every sample of `inner` lies within `band` of `outer` — the two pieces are the same curve.
///
/// A curve and not an edge: whether they are one edge or two boundaries facing each other across a gap
/// is [`runs_the_same_way`]'s question, and it needs no band. [`drop_doubled_edges`] and
/// [`unclassified_nobody_carries`] ask this one, so it is answered in one place.
fn covers(outer: Segment, inner: Segment, band: f64) -> bool {
  COINCIDENCE_SAMPLES
    .iter()
    .all(|fraction| outer.distance_to_point(point_at(inner, *fraction)) <= band)
}

/// Drop the pieces that are a doubly contributed edge: their whole length lies within the
/// coincidence band of a piece of the other region and they run the same way along it, so the other
/// one already carries the same edge.
///
/// Three questions decide a pair, the first two about the geometry and the last about identity:
///
/// * **Is it the same curve?** — `covered`: every sample of one piece lies within the band of the
///   other. The band is the arithmetic's, not the caller's: below it the arrangement has already
///   declared that it cannot tell the two curves apart.
/// * **Is it the same edge, or a gap between two edges?** — the direction the two pieces traverse
///   the shared curve, which is a sign and needs no band: a doubled edge is one edge contributed
///   twice, so both copies run the same way, while two boundaries facing each other across a gap run
///   opposite ways. This is what has to be asked instead of a distance, because the perpendicular
///   distance between two copies is a residue of the arithmetic — exactly zero for collinear pieces,
///   sub-band for any pair the band calls one edge — and reading that residue as a decision kept both
///   copies of a doubled cap and refused the layer (task 120 L5). See [`runs_the_same_way`].
/// * **Which copy owns it?** — identity, and never the geometry: pieces that both span the shared
///   curve are the same edge twice over, and the only thing that tells them apart is the order the
///   arrangement contributed them (the earlier piece keeps the edge); a piece whose span the other's
///   covers is the copy that carries less of the edge and is dropped.
///
/// A pair that runs opposite ways is left to [`on_material_side`], which asks a different question —
/// is this piece running through the *other's* material at all — and is a sign the two curves'
/// positions really do decide.
fn drop_doubled_edges(
  pieces: Vec<(Segment, bool, bool)>,
  tolerance: crate::TolerancePolicy,
) -> Vec<(Segment, bool, bool)> {
  let band = coincidence_band(tolerance);
  let indexed: Vec<IndexedSeg> = pieces
    .iter()
    .enumerate()
    .map(|(index, (segment, owner, _))| IndexedSeg {
      boundary: usize::from(*owner),
      index,
      segment: *segment,
      bounds: segment.bounds(),
    })
    .collect();
  let mut overall = Bounds::empty();
  for seg in &indexed {
    overall = overall.union(seg.bounds);
  }
  if overall.is_empty() {
    return pieces;
  }
  let grid = SegmentGrid::build(&indexed, overall, band);
  let covered = |outer: Segment, inner: Segment| covers(outer, inner, band);
  let mut keep = vec![true; pieces.len()];
  for seg in &indexed {
    let mut doubled = false;
    grid.query_bounds(seg.bounds.expand(band), |id| {
      if doubled || id == seg.index {
        return;
      }
      let other = indexed[id];
      if other.boundary == seg.boundary {
        return;
      }
      if !covered(other.segment, seg.segment) {
        return;
      }
      let middle = point_at(seg.segment, 0.5);
      if runs_the_same_way(seg.segment, other.segment, middle) {
        // One edge, contributed twice: the piece that spans less of it is the copy, and two pieces
        // that span the same stretch are told apart by which one the arrangement contributed first.
        // Neither answer is a measurement, which is the point — a collinear pair has no side to
        // measure from (task 120 L5).
        doubled = !covered(seg.segment, other.segment) || other.index < seg.index;
      } else if on_material_side(other.segment, middle) {
        doubled = true;
      }
    });
    if doubled {
      keep[seg.index] = false;
    }
  }
  pieces
    .into_iter()
    .zip(keep)
    .filter_map(|(piece, kept)| kept.then_some(piece))
    .collect()
}

/// Whether `point` lies on the material side of `segment`, which survives with its material on its
/// left: the left of a line's direction, the inside of a counter-clockwise arc, the outside of a
/// clockwise one.
///
/// This is a distance with its sign thrown away, and the sign is the whole answer only when the two
/// pieces are on opposite sides of each other: two copies of one edge lie *on* each other's curve by
/// construction, so the distance is exactly zero for a collinear pair and inside the band for any pair
/// the band calls one edge, and `false` then means "not on that side" as much as "not measurable". The
/// copies are told apart by [`runs_the_same_way`] and identity before this test is reached — see
/// [`drop_doubled_edges`].
fn on_material_side(segment: Segment, point: Point2) -> bool {
  match segment {
    Segment::Line(line) => (line.end - line.start).cross(point - line.start) > 0.0,
    Segment::Arc(arc) => {
      let radial = point.distance_to(arc.center());
      if arc.sweep() >= 0.0 {
        radial < arc.radius()
      } else {
        radial > arc.radius()
      }
    }
  }
}

/// Whether two pieces that lie on one curve traverse it the same way.
///
/// A doubled edge is one edge contributed twice, so both copies run the same way along it; two
/// boundaries facing each other across a gap run opposite ways. That difference is a sign and it
/// needs no band: the two tangents are taken at `point`, which the caller has already established
/// lies on both curves, so the answer does not depend on how far apart the curves are.
fn runs_the_same_way(segment: Segment, other: Segment, point: Point2) -> bool {
  let tangent = |piece: Segment| -> Option<Vec2> {
    match piece {
      Segment::Line(line) => line.direction(),
      Segment::Arc(arc) => {
        let radial = point - arc.center();
        let counter_clockwise = radial.perp_ccw();
        Some(if arc.sweep() >= 0.0 {
          counter_clockwise
        } else {
          -counter_clockwise
        })
      }
    }
  };
  match (tangent(segment), tangent(other)) {
    (Some(one), Some(two)) => one.dot(two) > 0.0,
    _ => false,
  }
}

#[cfg(test)]
mod angular_key_tests {
  use super::*;

  fn line(angle: f64) -> Segment {
    Segment::Line(LineSeg::new(
      Point2::new(0.0, 0.0),
      Point2::new(angle.cos(), angle.sin()),
    ))
  }

  /// An arc whose tangent at its start points at `angle` and turns counter-clockwise.
  fn ccw_arc_at_tangent(angle: f64) -> Segment {
    arc(
      0.0,
      angle - std::f64::consts::PI / 2.0,
      std::f64::consts::PI,
    )
  }

  /// An arc whose tangent at its start points at `angle` and turns clockwise.
  fn cw_arc_at_tangent(angle: f64) -> Segment {
    arc(
      0.0,
      angle + std::f64::consts::PI / 2.0,
      -std::f64::consts::PI,
    )
  }

  fn arc(center_x: f64, start_angle: f64, sweep: f64) -> Segment {
    Segment::Arc(Arc::new(Point2::new(center_x, 0.0), 5.0, start_angle, sweep).expect("an arc"))
  }

  /// Both ends of every piece, which is what the chaining walk sorts at a vertex.
  fn ends(pieces: &[Segment]) -> Vec<(usize, EndAt)> {
    (0..pieces.len())
      .flat_map(|index| [(index, EndAt::Start), (index, EndAt::End)])
      .collect()
  }

  /// The walk calls `sort_by` on this comparator, so an intransitive one can cycle or panic.
  ///
  /// This is the triple that makes a tolerance-based tie intransitive: a clockwise arc at angle 0, a
  /// straight line 0.6e-12 rad away and a counter-clockwise arc 1.2e-12 rad away. Each neighbour is
  /// within the tie tolerance, so the old comparator ordered them by bend (clockwise arc last, of
  /// course, the other way round), while the far pair fell back to the angle and reversed it. A total
  /// order cannot do that, and this one no longer does.
  #[test]
  fn the_order_is_total_so_a_sort_cannot_cycle() {
    let pieces = vec![
      cw_arc_at_tangent(0.0),
      line(0.6e-12),
      ccw_arc_at_tangent(1.2e-12),
    ];
    let owners = vec![true; pieces.len()];
    let all = ends(&pieces);

    for a in &all {
      for b in &all {
        for c in &all {
          let ab = angular_order(&pieces, &owners, *a, *b);
          let bc = angular_order(&pieces, &owners, *b, *c);
          let ac = angular_order(&pieces, &owners, *a, *c);
          if ab != Ordering::Greater && bc != Ordering::Greater {
            assert_ne!(
              ac,
              Ordering::Greater,
              "{a:?} <= {b:?} and {b:?} <= {c:?} must imply {a:?} <= {c:?}"
            );
          }
        }
      }
    }

    let mut sorted = all.clone();
    sorted.sort_by(|a, b| angular_order(&pieces, &owners, *a, *b));
    let mut by_key = all;
    by_key.sort_by(|a, b| {
      angular_key(&pieces, *a)
        .partial_cmp(&angular_key(&pieces, *b))
        .unwrap_or(Ordering::Equal)
    });
    assert_eq!(sorted, by_key, "one scalar per end, sorted the same way");
  }

  /// Two discs touching at one point leave it in the same direction: only the bend tells them apart.
  #[test]
  fn a_tangency_sorts_the_counter_clockwise_bend_first() {
    let pieces = vec![ccw_arc_at_tangent(0.0), cw_arc_at_tangent(0.0)];
    let owners = vec![true, true];
    let (left, right) = ((0, EndAt::Start), (1, EndAt::Start));

    assert_eq!(
      outward_angle(&pieces, left),
      outward_angle(&pieces, right),
      "the two ends leave in the same direction"
    );
    assert_eq!(curvature_sign(&pieces, left), 1);
    assert_eq!(curvature_sign(&pieces, right), -1);
    assert_eq!(
      angular_order(&pieces, &owners, left, right),
      Ordering::Less,
      "the counter-clockwise bend comes first"
    );
  }
}

#[cfg(test)]
mod near_miss_candidate_tests {
  //! Task 119 T2: the near-miss retry asks the index for its candidates instead of scanning every
  //! sibling, so the query must return a **superset** of what the linear scan found; the rule then
  //! filters, exactly as it did before.
  //!
  //! The risk this module exists for: a query that returns *fewer* candidates repairs fewer ends, the
  //! arrangement changes, and nothing about the timing would notice. So the property is proved here and
  //! not by inspection — for every segment of a small arrangement, and for each of the awkward
  //! placements, the candidates the rule actually acts on are compared between the linear scan and the
  //! index.
  //!
  //! Every number below is derived at `TolerancePolicy::uniform(0.01)`, the policy the app imports at.
  use super::*;

  /// The policy the app imports at: `cam_import::folder` applies `uniform(0.01)`.
  fn shipped() -> crate::TolerancePolicy {
    crate::TolerancePolicy::uniform(0.01)
  }

  /// The segment under test: the 400 mm top edge of a 400 x 99.9 mm rectangle.
  ///
  /// The rectangle is that size for two reasons, both of them properties of the index and not taste:
  /// its area over its eight segments puts [`SegmentGrid`]'s cell at its 50 mm maximum, and its top edge
  /// lands 0.1 mm below the `y = 0` cell boundary — so the awkward candidate, the one in the *next* grid
  /// row, is one row and 0.15 mm away at the same time.
  fn long_edge() -> Segment {
    Segment::Line(LineSeg::new(
      Point2::new(400.0, -0.1),
      Point2::new(0.0, -0.1),
    ))
  }

  /// A closed rectangle, listed counter-clockwise from `(min_x, min_y)`: bottom, right, top, left.
  fn rect(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Contour {
    Contour::from_points(
      &[
        Point2::new(min_x, min_y),
        Point2::new(max_x, min_y),
        Point2::new(max_x, max_y),
        Point2::new(min_x, max_y),
      ],
      true,
    )
    .expect("a rectangle closes on itself")
  }

  fn region(contours: Vec<Contour>) -> Region {
    Region::new(contours).expect("closed contours are a region")
  }

  /// The region `long_edge()` belongs to: the big rectangle, plus a sibling whose short vertical edge
  /// is a near miss too — the same-region half of the scan, which has its own loop.
  fn own_region() -> Region {
    region(vec![
      rect(0.0, -100.0, 400.0, -0.1),
      rect(220.0, 0.05, 220.5, 0.55),
    ])
  }

  /// The same-region candidate: 0.15 mm above a point 180 mm from the long edge's end, so the rule's
  /// thousandth-of-the-piece bound reaches it.
  fn sibling_vertical_edge() -> Segment {
    Segment::Line(LineSeg::new(
      Point2::new(220.0, 0.55),
      Point2::new(220.0, 0.05),
    ))
  }

  /// The other-region awkward pair: a short vertical edge whose lower end is 0.15 mm above the long
  /// edge, and the horizontal edge it shares that end with — close in the index's metric, and rejected
  /// by the rule for being parallel to the segment it is near.
  fn foreign_region() -> Region {
    region(vec![rect(200.0, 0.05, 200.5, 0.55)])
  }

  /// The near-miss contributor of [`foreign_region`]: 0.15 mm above the long edge, in the next row.
  fn foreign_vertical_edge() -> Segment {
    Segment::Line(LineSeg::new(
      Point2::new(200.0, 0.55),
      Point2::new(200.0, 0.05),
    ))
  }

  /// The candidate that is close in the index's metric and *not* a near miss: parallel to the long
  /// edge, 0.15 mm from it.
  fn foreign_parallel_edge() -> Segment {
    Segment::Line(LineSeg::new(
      Point2::new(200.0, 0.05),
      Point2::new(200.5, 0.05),
    ))
  }

  /// A region whose near end sits at *exactly* the window measured from [`long_edge`], so the query's
  /// reach is tested at its own boundary and not only inside it.
  fn at_radius_region(touching: f64) -> Region {
    region(vec![rect(200.0, touching, 200.5, touching + 0.5)])
  }

  /// The candidate of [`at_radius_region`] that reaches exactly the window: it hangs off the point
  /// [`touching`] away from the long edge.
  fn at_radius_vertical_edge(touching: f64) -> Segment {
    Segment::Line(LineSeg::new(
      Point2::new(200.0, touching + 0.5),
      Point2::new(200.0, touching),
    ))
  }

  /// The one segment of `index` running from `from` to `to`.
  fn id_between(index: &RegionIndex, from: Point2, to: Point2) -> usize {
    let hits: Vec<usize> = (0..index.segments.len())
      .filter(|id| {
        let segment = index.segments[*id].segment;
        segment.start_point() == from && segment.end_point() == to
      })
      .collect();
    assert_eq!(hits.len(), 1, "exactly one segment runs {from:?} -> {to:?}");
    hits[0]
  }

  /// The id of [`long_edge`] in `own`.
  fn long_edge_id(own: &RegionIndex) -> usize {
    id_between(own, Point2::new(400.0, -0.1), Point2::new(0.0, -0.1))
  }

  /// What [`push_fractions`] contributes when `segment` is offered `others`, near-miss detection on.
  ///
  /// The two outputs are kept apart on purpose: a fraction is a cut the arrangement must make anyway,
  /// a snap is a junction the near-miss rule decided exists, and the superset property is about both.
  fn contributions(
    segment: Segment,
    others: &[Segment],
    tolerance: crate::TolerancePolicy,
  ) -> (Vec<f64>, Vec<(Point2, Point2)>) {
    let mut fractions = vec![0.0_f64, 1.0];
    let mut re_cut = false;
    let mut snaps: Vec<(Point2, Point2)> = Vec::new();
    push_fractions(
      &mut fractions,
      segment,
      others.iter().copied(),
      tolerance,
      &mut re_cut,
      &mut snaps,
      true,
    );
    (fractions, snaps)
  }

  /// Whether the rule acts on `other` at all, when `other` is the only candidate offered.
  fn acts_on(segment: Segment, other: Segment, tolerance: crate::TolerancePolicy) -> bool {
    let (fractions, snaps) = contributions(segment, &[other], tolerance);
    fractions.len() > 2 || !snaps.is_empty()
  }

  /// `f64` keys that compare as a set: `x + 0.0` folds `-0.0` into `0.0`, and both sides of every
  /// comparison here come from the same arithmetic, so equal results have equal bits.
  fn key(value: f64) -> u64 {
    (value + 0.0).to_bits()
  }

  /// The fractions as an order-free multiset: the order they were pushed in is not part of the rule.
  fn fraction_multiset(fractions: &[f64]) -> Vec<u64> {
    let mut keys: Vec<u64> = fractions.iter().map(|value| key(*value)).collect();
    keys.sort_unstable();
    keys
  }

  /// The snaps, likewise.
  fn snap_multiset(snaps: &[(Point2, Point2)]) -> Vec<[u64; 4]> {
    let mut keys: Vec<[u64; 4]> = snaps
      .iter()
      .map(|(from, to)| [key(from.x), key(from.y), key(to.x), key(to.y)])
      .collect();
    keys.sort_unstable();
    keys
  }

  /// Every candidate the *linear* scan offers: each sibling except the segment itself, then every
  /// segment of the other region. Ids below `own.segments.len()` are siblings, the rest foreign.
  fn linear_candidates(own: &RegionIndex, foreign: &RegionIndex, id: usize) -> Vec<usize> {
    let segment = own.segments[id];
    let mut ids: Vec<usize> = (0..own.segments.len())
      .filter(|other| {
        *other != id
          && !(own.segments[*other].boundary == segment.boundary
            && own.segments[*other].index == segment.index)
      })
      .collect();
    ids.extend(own.segments.len()..own.segments.len() + foreign.segments.len());
    ids
  }

  /// Every candidate the *indexed* query offers at `radius`, deduplicated the way the grid's stamp
  /// does, with the same self-skip the linear scan makes.
  fn indexed_candidates(
    own: &RegionIndex,
    foreign: &RegionIndex,
    id: usize,
    radius: f64,
  ) -> Vec<usize> {
    let segment = own.segments[id];
    let query = segment.bounds.expand(radius);
    let mut ids: Vec<usize> = Vec::new();
    let mut seen = vec![false; own.segments.len()];
    own.grid.query_bounds(query, |candidate| {
      if seen[candidate] {
        return;
      }
      seen[candidate] = true;
      let other = own.segments[candidate];
      if other.boundary == segment.boundary && other.index == segment.index {
        return;
      }
      ids.push(candidate);
    });
    let mut seen = vec![false; foreign.segments.len()];
    foreign.grid.query_bounds(query, |candidate| {
      if seen[candidate] {
        return;
      }
      seen[candidate] = true;
      ids.push(own.segments.len() + candidate);
    });
    ids.sort_unstable();
    ids
  }

  /// The segment a candidate id names.
  fn candidate_segment(own: &RegionIndex, foreign: &RegionIndex, id: usize) -> Segment {
    if id < own.segments.len() {
      own.segments[id].segment
    } else {
      foreign.segments[id - own.segments.len()].segment
    }
  }

  fn candidates_as_segments(
    own: &RegionIndex,
    foreign: &RegionIndex,
    ids: &[usize],
  ) -> Vec<Segment> {
    ids
      .iter()
      .map(|id| candidate_segment(own, foreign, *id))
      .collect()
  }

  /// The property the whole change rests on: for every segment of the arrangement, every candidate the
  /// near-miss rule acts on is a candidate the index returns, and the two candidate sets contribute the
  /// same cuts and the same snaps — so the wider window costs lookups, not results.
  #[test]
  fn the_index_offers_every_candidate_the_rule_acts_on() {
    let tolerance = shipped();
    let own = RegionIndex::build(&own_region(), tolerance);
    let radius = near_miss_radius(long_edge(), tolerance);
    let foreign = [
      RegionIndex::build(&foreign_region(), tolerance),
      RegionIndex::build(&at_radius_region(-0.1 + radius), tolerance),
    ];

    let mut acted_on_total = 0_usize;
    for other in &foreign {
      for id in 0..own.segments.len() {
        let segment = own.segments[id].segment;
        let linear = linear_candidates(&own, other, id);
        let indexed = indexed_candidates(&own, other, id, radius);

        for candidate in &linear {
          let acts = acts_on(
            segment,
            candidate_segment(&own, other, *candidate),
            tolerance,
          );
          if !acts {
            continue;
          }
          acted_on_total += 1;
          assert!(
            indexed.contains(candidate),
            "the index missed a candidate the near-miss rule acts on: segment {id} {:?} -> {:?}, \
             candidate {candidate} {:?} -> {:?}, window {radius}",
            segment.start_point(),
            segment.end_point(),
            candidate_segment(&own, other, *candidate).start_point(),
            candidate_segment(&own, other, *candidate).end_point()
          );
        }

        let (linear_fractions, linear_snaps) = contributions(
          segment,
          &candidates_as_segments(&own, other, &linear),
          tolerance,
        );
        let (indexed_fractions, indexed_snaps) = contributions(
          segment,
          &candidates_as_segments(&own, other, &indexed),
          tolerance,
        );
        assert_eq!(
          fraction_multiset(&linear_fractions),
          fraction_multiset(&indexed_fractions),
          "segment {id} cuts at the same places through the index"
        );
        assert_eq!(
          snap_multiset(&linear_snaps),
          snap_multiset(&indexed_snaps),
          "segment {id} records the same snaps through the index"
        );
      }
    }
    assert!(
      acted_on_total >= 2,
      "the awkward geometry has to exercise the rule, or this proves nothing"
    );
  }

  /// Where the window comes from, measured: a candidate one comparison tolerance away is *not* enough,
  /// a candidate in the next grid row is, the candidate exactly at the window is still returned, and
  /// the candidates the rule rejects inside the window are returned and filtered.
  #[test]
  fn the_window_is_the_rule_reach_and_not_the_crossing_window() {
    let tolerance = shipped();
    let radius = near_miss_radius(long_edge(), tolerance);
    let own = RegionIndex::build(&own_region(), tolerance);
    let foreign = RegionIndex::build(&foreign_region(), tolerance);
    let segment = long_edge();
    let id = long_edge_id(&own);
    assert_eq!(own.segments[id].segment, segment, "the edge under test");

    // The window is the rule's own reach, and it is wider than the crossing window by four decades of
    // tolerance: `length * NEAR_MISS_RATIO / 2` for a 400 mm edge is 0.2 mm against an epsilon of 0.01.
    assert_eq!(
      radius,
      400.0 * NEAR_MISS_RATIO / 2.0,
      "the window is the length-dependent bound of the near-miss rule"
    );
    assert!(
      radius > tolerance.epsilon * 10.0,
      "a crossing window would not be this"
    );

    // The awkward placement is a grid cell away: the index's own grid is 50 mm — the maximum, because
    // the region's area over its eight segments is far above it — with its origin at the region's
    // corner, so the edge is in row 1 and the candidate is in row 2. A window of one tolerance covers
    // row 1 only, which is what makes the window load-bearing rather than decorative.
    let (_, edge_row) = own.grid.cell(0.0, segment.start_point().y);
    let sibling = id_between(
      &own,
      sibling_vertical_edge().start_point(),
      sibling_vertical_edge().end_point(),
    );
    let sibling_bounds = own.segments[sibling].bounds;
    let (_, candidate_low) = own.grid.cell(sibling_bounds.min.x, sibling_bounds.min.y);
    let (_, candidate_high) = own.grid.cell(sibling_bounds.max.x, sibling_bounds.max.y);
    assert_eq!(edge_row, 1, "the long edge's row in the index's own grid");
    assert_eq!(
      (candidate_low, candidate_high),
      (2, 2),
      "the candidate lies in the next row, not the edge's"
    );
    let crossing = segment.bounds().expand(tolerance.epsilon);
    let (_, crossing_low) = own.grid.cell(crossing.min.x, crossing.min.y);
    let (_, crossing_high) = own.grid.cell(crossing.max.x, crossing.max.y);
    assert_eq!(
      (crossing_low, crossing_high),
      (1, 1),
      "a window of one comparison tolerance is the edge's own row and nothing else"
    );

    // The rule acts on it, and the index returns it — which the crossing window does not.
    assert!(
      acts_on(segment, sibling_vertical_edge(), tolerance),
      "the near-miss rule records a junction for the same-region candidate"
    );
    let found = indexed_candidates(&own, &foreign, id, radius);
    assert!(
      found.contains(&sibling),
      "the index returns the same-region candidate in the next row"
    );
    assert!(
      !indexed_candidates(&own, &foreign, id, tolerance.epsilon).contains(&sibling),
      "a window of one comparison tolerance would have missed it"
    );
    assert!(
      !found.contains(&id),
      "and never the segment itself, which it would otherwise meet along its whole length"
    );

    // The other-region half of the scan: its grid is finer (0.5 mm, the minimum, because that region
    // has four segments), so the same tolerance reaches it; the candidate is still the rule's.
    let straddler = id_between(
      &foreign,
      foreign_vertical_edge().start_point(),
      foreign_vertical_edge().end_point(),
    );
    assert!(
      acts_on(segment, foreign_vertical_edge(), tolerance),
      "the near-miss rule records a junction for the other-region candidate"
    );
    let found = indexed_candidates(&own, &foreign, id, radius);
    assert!(
      found.contains(&(own.segments.len() + straddler)),
      "the index returns the other-region candidate"
    );

    // A candidate at exactly the window is still returned: the reach is closed at its own bound. Only
    // one kind of candidate can sit that far and be a near miss at all, so it is tested where the
    // bounds, not the rule, decide.
    let touching = segment.start_point().y + radius;
    let at_radius = RegionIndex::build(&at_radius_region(touching), tolerance);
    let edge = at_radius_vertical_edge(touching);
    let candidate = id_between(&at_radius, edge.start_point(), edge.end_point());
    let found = indexed_candidates(&own, &at_radius, id, radius);
    assert!(
      found.contains(&(own.segments.len() + candidate)),
      "a candidate exactly at the window is returned"
    );
    assert!(
      !acts_on(segment, edge, tolerance),
      "and the rule is what decides: at exactly the window the miss is no longer under a thousandth \
       of the piece, so it records nothing"
    );

    // Close in the index's metric, not a near miss: parallel to the edge it is near.
    let parallel = id_between(
      &foreign,
      foreign_parallel_edge().start_point(),
      foreign_parallel_edge().end_point(),
    );
    let found = indexed_candidates(&own, &foreign, id, radius);
    assert!(
      found.contains(&(own.segments.len() + parallel)),
      "the parallel candidate is inside the window and is returned"
    );
    assert!(
      !acts_on(segment, foreign_parallel_edge(), tolerance),
      "and the rule rejects it, so returning it changes nothing"
    );
  }
}

#[cfg(test)]
mod arrangement_index_tests {
  //! The two structures task 122 T2 added are exact re-expressions of the walks they replace, not
  //! approximations: the snap graph is the same transitive closure and the chain tree returns the same
  //! winding integer. These tests compare both against the original walks on cases the corpus does not
  //! pin, so a speed-up cannot buy a different arrangement quietly.

  use super::*;

  #[test]
  fn the_snap_groups_are_the_same_transitive_relation() {
    // A small grid with gaps: some neighbours are snapped, some are not, and two snaps leave the
    // allowed set so the "only surviving endpoints are intermediate" rule is exercised.
    let allowed: Vec<Point2> = (0..24)
      .map(|index| Point2::new((index % 6) as f64, (index / 6) as f64))
      .collect();
    let mut snaps: Vec<(Point2, Point2)> = Vec::new();
    for index in 0..allowed.len() - 1 {
      if index % 3 != 0 {
        snaps.push((allowed[index], allowed[index + 1]));
      }
    }
    snaps.push((allowed[2], Point2::new(9.0, 9.0)));
    snaps.push((Point2::new(-1.0, -1.0), allowed[7]));

    let groups = SnapGroups::build(&snaps, &allowed);
    for &a in &allowed {
      for &b in &allowed {
        assert_eq!(
          groups.identified(a, b, &snaps, &allowed),
          points_identified_transitive(a, b, &snaps, &[], &allowed),
          "the index and the walk disagree about {a:?} and {b:?}"
        );
      }
    }
    let outside = Point2::new(9.0, 9.0);
    assert_eq!(
      groups.identified(allowed[2], outside, &snaps, &allowed),
      points_identified_transitive(allowed[2], outside, &snaps, &[], &allowed),
      "a point outside the allowed set keeps the walk's answer"
    );
  }

  fn star(vertices: usize) -> Vec<Segment> {
    let points: Vec<Point2> = (0..vertices)
      .map(|index| {
        let angle = index as f64 * std::f64::consts::TAU / vertices as f64;
        let radius = if index % 2 == 0 { 10.0 } else { 3.0 };
        Point2::new(radius * angle.cos(), radius * angle.sin())
      })
      .collect();
    Contour::from_points(&points, true)
      .expect("the star is a closed contour")
      .segments()
  }

  #[test]
  fn the_chain_index_returns_the_angle_sums_winding_number() {
    let segments = star(17);
    let index = ChainWinding::build(&segments);
    let mut state = 0x122D_1A6E_u64;
    let mut next = || {
      state ^= state << 13;
      state ^= state >> 7;
      state ^= state << 17;
      (state as f64) / (u64::MAX as f64 + 1.0)
    };
    for _ in 0..4000 {
      let point = Point2::new(-11.0 + next() * 22.0, -11.0 + next() * 22.0);
      // A point on the boundary has no side to count from; the production path answers those with the
      // original angle sum, so they are not part of this equivalence.
      if segments
        .iter()
        .any(|segment| segment.distance_to_point(point) <= 1.0e-9)
      {
        continue;
      }
      assert_eq!(
        index.winding_number(&segments, point),
        Some(winding_number_of_segments(&segments, point)),
        "the chain index and the segment walk disagree at ({}, {})",
        point.x,
        point.y
      );
    }
  }
}

#[cfg(test)]
mod vertex_census_tests {
  use super::*;

  /// The census as it was written before task 122 L10: a scan of every vertex recorded so far.
  ///
  /// Kept here as the reference the indexed census is compared against, not as a second answer: the
  /// index exists because this scan is O(pieces²), and the day the two disagree the index has started
  /// missing a junction the weld would have made.
  fn by_scan(pieces: &[Segment], welding: crate::TolerancePolicy) -> Vec<(Point2, usize)> {
    let mut vertices: Vec<(Point2, usize)> = Vec::new();
    for piece in pieces {
      for point in [piece.start_point(), piece.end_point()] {
        if let Some(index) = vertices
          .iter()
          .position(|(vertex, _)| vertex.is_near(point, welding))
        {
          vertices[index].1 += 1;
        } else {
          vertices.push((point, 1));
        }
      }
    }
    vertices
  }

  /// A deterministic sequence, so a failure names a case that can be re-run rather than a seed.
  struct Rolls(u64);

  impl Rolls {
    fn next(&mut self) -> f64 {
      self.0 = self
        .0
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
      (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
  }

  /// Pieces whose ends land on and around the weld band on purpose.
  ///
  /// The band is the grid's cell, so the case that would break the index is an end one cell away from
  /// the vertex it welds with — including the exact cell boundary, which is where `floor` and the
  /// distance test are both decided. Coordinates are placed on a coarse lattice and then nudged by
  /// multiples of the band, so the sample carries exact zeros, sub-band gaps, band-sized gaps and
  /// gaps a hair over the band.
  fn sample(count: usize) -> Vec<Segment> {
    let mut rolls = Rolls(0x5eed);
    let band = 1.0e-9;
    let mut pieces = Vec::with_capacity(count);
    for _ in 0..count {
      let base = |rolls: &mut Rolls| {
        let cell = (rolls.next() * 6.0).floor();
        let nudge = (rolls.next() * 5.0).floor() - 2.0;
        (cell * band + nudge * band, cell * band - nudge * band)
      };
      let (ax, ay) = base(&mut rolls);
      let (bx, by) = base(&mut rolls);
      pieces.push(Segment::Line(LineSeg::new(
        Point2::new(ax, ay),
        Point2::new(bx, by),
      )));
    }
    pieces
  }

  #[test]
  fn the_indexed_census_is_the_scan_the_weld_used_to_do() {
    for &count in &[1_usize, 2, 7, 64, 512, 2048] {
      let pieces = sample(count);
      let welding = crate::TolerancePolicy::uniform(1.0e-9);
      assert_eq!(
        vertex_census(&pieces, welding),
        by_scan(&pieces, welding),
        "the indexed census and the scan it replaced disagree on {count} pieces; a grid that misses \
         a near vertex splits one junction into two and every walk keyed on it changes"
      );
    }
  }

  /// The same question at the floor policy, whose weld band is a tenth of the samples' lattice, so
  /// almost every end is its own vertex and the index has to be right about the few that are not.
  #[test]
  fn the_indexed_census_agrees_at_the_floor_band() {
    let pieces = sample(1024);
    let welding = numerical(crate::TolerancePolicy::standard());
    assert_eq!(
      vertex_census(&pieces, welding),
      by_scan(&pieces, welding),
      "the census differs at the floor's weld band"
    );
  }
}

#[cfg(test)]
mod query_scratch_tests {
  //! Task 122 S11: a union must not re-derive, per query nor per call, work that is invariant across
  //! its own queries.
  //!
  //! The invariant here is the boundary-visit mark buffer: its size is the operand's boundary count,
  //! and no query can change that count, so a union allocates **one buffer per operand index** and not
  //! one per query. The assertion is a count and not a clock on purpose. L19 measured exactly this change
  //! and the clock did not separate from this host's noise — 57,362 s → 56,933 s for `silk-top`'s merges,
  //! against three runs of identical work that spanned 69,190–160,195 s — so a wall-clock assertion would
  //! be a test of the machine and not of the kernel. The query count is reported beside the buffer count
  //! so that "two buffers" cannot be met by asking nothing.
  //!
  //! What the count does **not** observe: it is the stamp's own sizing count, not an allocation count
  //! for the query loop. A `vec!` added beside the stamp inside `for_candidate_boundaries` leaves it at
  //! 2. The equivalence tests below are what catch a stale mark, which parity can hide.

  use super::*;

  /// `cols` x `rows` disjoint 0.8 mm squares on a 2 mm pitch, shifted by `offset_x`.
  ///
  /// Two of these offset by 0.9 mm are the pair `boolean_acceleration_regression` already unions: the
  /// squares of one grid never touch the squares of the other, so every piece is material of exactly one
  /// operand and the union has 2 x `cols * rows` boundaries and 8 x `cols * rows` segments to classify.
  fn grid_region(cols: i32, rows: i32, offset_x: f64) -> Region {
    let mut boundaries = Vec::new();
    for iy in 0..rows {
      for ix in 0..cols {
        let x = offset_x + ix as f64 * 2.0;
        let y = iy as f64 * 2.0;
        boundaries.push(
          Contour::from_points(
            &[
              Point2::new(x, y),
              Point2::new(x + 0.8, y),
              Point2::new(x + 0.8, y + 0.8),
              Point2::new(x, y + 0.8),
            ],
            true,
          )
          .expect("a square closes on itself"),
        );
      }
    }
    Region::new(boundaries).expect("disjoint squares are a region")
  }

  /// One union of two `cols` x `rows` grids, reported as (mark buffers sized, queries asked).
  ///
  /// The count comes from the scratch **the union itself created**: `combine_measured` is `combine` with
  /// the measurement handed back, so a per-query allocation reintroduced anywhere in the production path
  /// moves this number. Building the scratch here and passing it in would not — that is the defect this
  /// shape exists to close.
  fn union_scratch_for(cols: i32, rows: i32) -> (usize, usize) {
    let tolerance = crate::TolerancePolicy::uniform(1.0e-9);
    let a = grid_region(cols, rows, 0.0);
    let b = grid_region(cols, rows, 0.9);
    let (combined, scratch) = combine_measured(&a, &b, BooleanOp::Union, tolerance)
      .expect("the union of two offset grids composes");
    let Combined::Region { region, .. } = combined else {
      panic!("two grids of squares have material, so their union is a region");
    };
    // The measured path is the published one: `combine` is this function with the scratch dropped, so the
    // two answers have to be the same region.
    let Combined::Region {
      region: public_region,
      ..
    } = combine(&a, &b, BooleanOp::Union, tolerance).expect("the union composes")
    else {
      panic!("two grids of squares have material, so their union is a region");
    };
    assert_eq!(
      region.boundaries.len(),
      public_region.boundaries.len(),
      "the arrangement this test counted is not the one `combine` runs"
    );
    (scratch.sizings(), scratch.queries())
  }

  /// The union's own mark buffer is **sized** once per operand index, and not once per query.
  ///
  /// The name says `sized` and not `allocated` because that is what the number is: the counter is
  /// `BoundaryStamp::sizings`, and it moves only when `begin_query` re-sizes `marks`. An allocation
  /// added beside the stamp in the query loop leaves it at two (L46).
  #[test]
  fn a_union_sizes_its_mark_buffer_once_per_operand_index() {
    // The two sizes L19 used: a pair of eight segments (two boundaries each) and a pair of five hundred
    // twelve (one hundred twenty-eight each), two orders of magnitude in boundaries, pieces and queries.
    let (small_sizings, small_queries) = union_scratch_for(1, 1);
    let (large_sizings, large_queries) = union_scratch_for(8, 8);
    println!(
      "8 segments: {small_sizings} sizings over {small_queries} queries; \
       512 segments: {large_sizings} sizings over {large_queries} queries"
    );
    assert!(
      large_queries > small_queries * 10,
      "the two pairs have to differ by orders of magnitude in work for the count to mean anything, \
       and they asked {small_queries} and {large_queries} questions"
    );
    for (segments, sizings) in [(8_usize, small_sizings), (512, large_sizings)] {
      assert_eq!(
        sizings, 2,
        "the boundary-visit marks are invariant across a union's own queries, so a pair of {segments} \
         segments sizes them once per operand index — twice — and it sized them {sizings} times"
      );
    }
  }

  /// The probes the equivalence tests ask about: a square's centre, the gap between two squares, the
  /// sheet's corner, a point on a boundary and a point off the sheet.
  fn probe_points() -> [Point2; 6] {
    [
      Point2::new(0.4, 0.4),
      Point2::new(1.2, 1.2),
      Point2::new(-1.0, -1.0),
      Point2::new(0.0, 0.4),
      Point2::new(0.8, 0.8),
      Point2::new(5.0, 5.0),
    ]
  }

  /// The boundary ids one query visits, in order.
  fn visits(index: &RegionIndex, stamp: &mut BoundaryStamp, point: Point2, eps: f64) -> Vec<usize> {
    let mut ids = Vec::new();
    index
      .for_candidate_boundaries(stamp, point, eps, |id, _| {
        ids.push(id);
        Ok(())
      })
      .expect("every probe sits off the boundaries or on one; the visitor never refuses");
    ids
  }

  /// A reused mark space must answer exactly what a fresh one answers, query by query.
  ///
  /// This is the equivalence the reuse rests on: the reusable buffer carries a generation instead of a
  /// fresh `vec![false; n]`, and the answer, including `OnBoundary` and the `skip` variants, has to be
  /// bit for bit the same one the old per-query buffer gave.
  #[test]
  fn a_reused_stamp_answers_like_a_fresh_one() {
    let tolerance = crate::TolerancePolicy::uniform(1.0e-9);
    let index = RegionIndex::build(&grid_region(2, 2, 0.0), tolerance);
    let mut reused = BoundaryStamp::new();
    for round in 0..3 {
      for point in probe_points() {
        for skip in [None, Some(0_usize), Some(3)] {
          let fresh = index.enclosed_by(&mut BoundaryStamp::new(), skip, point, tolerance);
          let shared = index.enclosed_by(&mut reused, skip, point, tolerance);
          assert_eq!(
            shared, fresh,
            "round {round}, point {point:?}, skip {skip:?}: the reused mark space answered \
             {shared:?} where a fresh buffer answered {fresh:?}"
          );
        }
      }
    }
  }

  /// A reused mark space must visit the same boundaries a fresh one visits, every time.
  ///
  /// The visited set is the sharpest observable: a stale mark makes a boundary look already seen and
  /// the query silently skips it. The parity answer can hide that — an even number of skipped
  /// boundaries leaves the point's side unchanged — so the count is asserted here and not only the
  /// boolean answer.
  #[test]
  fn a_reused_stamp_visits_every_boundary_a_fresh_one_would() {
    let tolerance = crate::TolerancePolicy::uniform(1.0e-9);
    let index = RegionIndex::build(&grid_region(2, 2, 0.0), tolerance);
    let eps = numerical_band(tolerance);
    let mut reused = BoundaryStamp::new();
    let mut saw_a_boundary = false;
    for round in 0..3 {
      for point in probe_points() {
        let fresh = visits(&index, &mut BoundaryStamp::new(), point, eps);
        let shared = visits(&index, &mut reused, point, eps);
        assert_eq!(
          shared, fresh,
          "round {round}, point {point:?}: the reused mark space visited {shared:?} where a fresh \
           buffer visited {fresh:?}"
        );
        saw_a_boundary |= !fresh.is_empty();
      }
    }
    assert!(
      saw_a_boundary,
      "no probe reached a candidate boundary, so the visit count would compare empty lists"
    );
  }

  /// Growing the operand and wrapping the generation both start a fresh query.
  ///
  /// A resize re-sizes the buffer and resets the mark space; the `u32` wrap clears it. Both must leave
  /// no mark that a later query could mistake for its own.
  #[test]
  fn a_resized_or_wrapped_stamp_starts_a_fresh_query() {
    let mut stamp = BoundaryStamp::new();
    stamp.begin_query(4);
    let stale = stamp.begin_query(4);
    stamp.marks.fill(stale);

    let after_resize = stamp.begin_query(9);
    assert_eq!(
      stamp.marks.len(),
      9,
      "the resize did not follow the new boundary count"
    );
    assert_eq!(
      stamp.sizings, 2,
      "a buffer that grows once per new boundary count is sized twice over two counts, and it was \
       sized {} times",
      stamp.sizings
    );
    assert_eq!(
      after_resize, 1,
      "a resized mark space has to start its marks from scratch, and it returned {after_resize}"
    );
    assert!(
      stamp.marks.iter().all(|&mark| mark == 0),
      "the resize left marks from the old query behind: {:?}",
      stamp.marks
    );

    stamp.marks.fill(7);
    stamp.generation = u32::MAX;
    let after_wrap = stamp.begin_query(stamp.marks.len());
    assert_eq!(
      after_wrap, 1,
      "the generation wrapped to a value a later query could mistake for its own: {after_wrap}"
    );
    assert!(
      stamp.marks.iter().all(|&mark| mark == 0),
      "the wrap kept old marks that the next query would read as visited: {:?}",
      stamp.marks
    );
    assert_eq!(
      stamp.sizings, 2,
      "a wrap is not a resize and must not re-size the buffer"
    );
  }

  /// Two unions never share a scratch: each builds its own and leaves nothing behind.
  #[test]
  fn a_second_union_starts_with_its_own_scratch() {
    let tolerance = crate::TolerancePolicy::uniform(1.0e-9);
    let a = grid_region(2, 2, 0.0);
    let b = grid_region(2, 2, 0.9);
    let (_, first) = combine_measured(&a, &b, BooleanOp::Union, tolerance)
      .expect("the first union of two offset grids composes");
    let (_, second) = combine_measured(&a, &b, BooleanOp::Union, tolerance)
      .expect("the second union of two offset grids composes");
    assert_eq!(
      first.sizings(),
      2,
      "the first union did not size one buffer per operand index"
    );
    assert_eq!(
      second.sizings(),
      2,
      "the second union did not size one buffer per operand index"
    );
    assert!(
      first.a.marks.as_ptr() != second.a.marks.as_ptr()
        && first.b.marks.as_ptr() != second.b.marks.as_ptr(),
      "two unions shared a mark buffer, so one could inherit the other's visited boundaries"
    );
    let fresh = UnionScratch::new();
    assert_eq!(
      (fresh.sizings(), fresh.queries()),
      (0, 0),
      "a new scratch starts without sizing a buffer or answering a query"
    );
  }

  /// A reused mark space is sized once and not once per query: its size is the invariant, not the
  /// query.
  ///
  /// This observes the stamp's own sizing only. An allocation added beside the stamp in
  /// `for_candidate_boundaries` would leave the count at 1, so the equivalence tests above are what
  /// cover that blind spot.
  #[test]
  fn a_reused_stamp_is_sized_once_not_once_per_query() {
    let mut stamp = BoundaryStamp::new();
    stamp.begin_query(128);
    assert_eq!(stamp.sizings, 1, "one buffer for one boundary count");
    for _ in 0..10_000_usize {
      stamp.begin_query(128);
    }
    assert_eq!(
      stamp.sizings, 1,
      "the boundary count never changed, so the mark buffer must be sized once and not per query; \
       it was sized {} times",
      stamp.sizings
    );
    assert_eq!(
      stamp.queries, 10_001,
      "the loop has to have asked the query it claims to measure"
    );
  }
}
