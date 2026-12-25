//! Copper isolation: union the copper of a layer, then offset it in passes to route isolation paths.
//!
//! E3.1 computes the copper region of a layer by uniting its copper boundaries (a set union, so
//! overlapping copper becomes one area). E3.2 offsets that region outward by the isolation distance of
//! each pass, producing concentric rings around the copper. The distance of pass `i` (0-based) is
//! `tool_diameter * ((2*i + 1) / 2) - i * overlap * tool_diameter`, which is the accumulated
//! multipass offset law: the first pass clears half a tool diameter from the copper and later passes
//! step out by `tool_diameter * (1 - overlap)`.
//!
//! Geometry is never tessellated here: offsets keep their arcs wherever the kernel does, and the
//! kernel's distance proof refuses a piece that would gouge the copper it was offset from.

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{Contour, GeomError, TolerancePolicy};
use cam_model::{IsolationKind, Job, MillingDirection};
use cam_move::{Move, Point3};
use cam_units::Length;

use crate::penetration;
use crate::shared::{machine_point, pass_depths, push_horizontal, ToolpathError};

/// The copper of one layer, united into a single region (E3.1).
///
/// Overlapping copper boundaries are merged by set union so the result describes the area the copper
/// actually covers, not a stack of separate shapes. Boundaries that cross or touch are resolved by the
/// same normalization the boolean engine uses.
///
/// Which boundary is copper and which is a clearance inside it is answered by **nesting**, never by
/// winding: the copper of a layer is the material of the even-odd membership rule, so a boundary
/// nested inside an odd number of others is a clearance (a hole in a resolved region) and is
/// subtracted. Orientation is deliberately not part of the region model — a mirrored or reversed
/// import must not turn an island into a hole — and nesting also keeps the copper that sits inside a
/// clearance (a boss inside a hole): the depths are applied in order, so copper found inside a
/// clearance is added back after that clearance has been subtracted.
///
/// An empty input produces an empty region, which is the copper of a layer with no copper.
///
/// The returned boundaries carry the orientation the kernel gives a resolved region — material on the
/// left, so copper is positive and a clearance is negative — whatever winding the input arrived in.
///
/// # Errors
///
/// Returns the first geometric error reported by normalization or union: a boundary that cannot be
/// made into a region, a tolerance that cannot resolve the arrangement, or a union the engine refuses.
pub fn unite_copper(contours: &[Contour], tolerance: TolerancePolicy) -> Result<Region, GeomError> {
  // Each contour is normalized on its own first: a boundary that crosses itself is two loops wearing
  // one contour, and nesting cannot be answered until each loop is its own boundary.
  let mut boundaries = Vec::new();
  for contour in contours {
    let normalized = Region::new(vec![contour.clone()])?.normalize(tolerance)?;
    boundaries.extend(normalized.region.boundaries);
  }
  if boundaries.is_empty() {
    return Region::new(Vec::new());
  }

  let depths = nesting_depths(&boundaries, tolerance)?;
  let deepest = depths.iter().copied().max().unwrap_or(0);
  let mut united = Region::new(Vec::new())?;
  for depth in 0..=deepest {
    let level = boundaries
      .iter()
      .zip(&depths)
      .filter(|(_, boundary_depth)| **boundary_depth == depth)
      .map(|(boundary, _)| Region::new(vec![boundary.clone()]))
      .collect::<Result<Vec<_>, _>>()?;
    if level.is_empty() {
      continue;
    }
    let layer = balanced_union(level, tolerance)?;
    if layer.boundaries.is_empty() {
      continue;
    }
    // Even depth is copper and adds to the area; odd depth is a clearance inside it and is removed.
    // Applying one depth at a time is what preserves the copper nested inside a clearance.
    united = if depth % 2 == 0 {
      boolean_region(&united, &layer, BooleanOp::Union, tolerance)?
    } else {
      boolean_region(&united, &layer, BooleanOp::Difference, tolerance)?
    };
  }
  canonical_orientation(&united, tolerance)
}

/// The region with every boundary oriented material-on-the-left: copper positive, clearance negative.
///
/// Polarity is decided by nesting, exactly as in [`unite_copper`], so a mirrored import comes back in
/// the same orientation as any other. Nothing is moved: only the direction each boundary is walked
/// in changes, which the even-odd membership rule does not read.
fn canonical_orientation(region: &Region, tolerance: TolerancePolicy) -> Result<Region, GeomError> {
  let depths = nesting_depths(&region.boundaries, tolerance)?;
  let boundaries = region
    .boundaries
    .iter()
    .zip(depths)
    .map(|(boundary, depth)| {
      let copper = depth % 2 == 0;
      let positive = boundary.signed_area() >= 0.0;
      if copper == positive {
        boundary.clone()
      } else {
        boundary.reverse()
      }
    })
    .collect();
  Ok(Region { boundaries })
}

/// How many other boundaries contain each boundary, which is the copper polarity under parity.
///
/// An even depth is copper (material inside it) and an odd depth is a clearance inside that copper.
/// Containment is answered by the region's own membership test against a single boundary, and by a
/// majority of the boundary's vertices: a clearance that touches the copper that encloses it shares
/// a vertex with it, which membership reports as neither side.
///
/// # Cost
///
/// Asking membership is the expensive half — `Region::contains` measures the exact distance to every
/// segment of the candidate cell and then walks them again for the winding number — and a layer of
/// copper has hundreds of boundaries, so asking it once per (vertex, other boundary) pair is what made
/// this classification cost seconds on a real board. Two exact filters remove almost all of that
/// without changing a single answer:
///
/// * a vertex can only be enclosed by a boundary whose bounds contain it, so the vertices of a boundary
///   that fall outside the other boundary's bounds are counted, never asked, and a pair whose count
///   cannot reach a majority is skipped before any membership test runs;
/// * the majority question is answered as soon as it is decided — `enclosed * 2 > vertices.len()` once
///   enough vertices are inside, and `enclosed + remaining` too small to ever reach it — because both
///   bounds are monotone in the vertices still to visit.
///
/// Neither filter reads anything the unfiltered count did not: the bound test only skips vertices
/// `contains` would have answered `false` for (a point inside a boundary lies inside its bounds, and
/// the bounds contain a point the tolerance calls near their edge), and the early exits only stop
/// counting once the comparison's outcome cannot change.
fn nesting_depths(
  boundaries: &[Contour],
  tolerance: TolerancePolicy,
) -> Result<Vec<usize>, GeomError> {
  let regions = boundaries
    .iter()
    .map(|boundary| Region::new(vec![boundary.clone()]))
    .collect::<Result<Vec<_>, _>>()?;
  let spans: Vec<_> = boundaries.iter().map(Contour::bounds).collect();
  let mut depths = vec![0_usize; boundaries.len()];
  for (index, boundary) in boundaries.iter().enumerate() {
    let vertices = boundary.vertices();
    if vertices.is_empty() {
      continue;
    }
    let majority = vertices.len() / 2 + 1;
    for (other, region) in regions.iter().enumerate() {
      if other == index {
        continue;
      }
      let span = spans[other];
      let reachable = vertices
        .iter()
        .filter(|vertex| span.contains(vertex.point, tolerance))
        .count();
      if reachable < majority {
        continue;
      }
      let mut enclosed = 0_usize;
      for (seen, vertex) in vertices.iter().enumerate() {
        if region.contains(vertex.point, tolerance) {
          enclosed += 1;
        }
        // `enclosed` only grows and there are `vertices.len() - seen - 1` vertices left, so neither
        // side of the majority comparison can change once one of these holds.
        if enclosed >= majority || enclosed + vertices.len() - seen - 1 < majority {
          break;
        }
      }
      if enclosed >= majority {
        depths[index] += 1;
      }
    }
  }
  Ok(depths)
}

/// One boolean step of the copper reduction, where an empty left operand is nothing to combine with.
fn boolean_region(
  a: &Region,
  b: &Region,
  op: BooleanOp,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  if a.boundaries.is_empty() {
    return if matches!(op, BooleanOp::Union) {
      Ok(b.clone())
    } else {
      Region::new(Vec::new())
    };
  }
  match combine(a, b, op, tolerance)? {
    Combined::Empty => Region::new(Vec::new()),
    Combined::Region { region, .. } => Ok(region),
  }
}

fn balanced_union(
  mut regions: Vec<Region>,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  if regions.is_empty() {
    return Region::new(Vec::new());
  }
  while regions.len() > 1 {
    let mut next = Vec::with_capacity(regions.len().div_ceil(2));
    let mut it = regions.into_iter();
    while let Some(a) = it.next() {
      match it.next() {
        Some(b) => {
          let merged = boolean_region(&a, &b, BooleanOp::Union, tolerance)?;
          next.push(merged);
        }
        None => next.push(a),
      }
    }
    regions = next;
  }
  Ok(
    regions
      .into_iter()
      .next()
      .unwrap_or(Region::new(Vec::new())?),
  )
}

/// One isolation pass: the offset geometry at a given distance from the copper.
#[derive(Clone, Debug, PartialEq)]
pub struct IsolationPass {
  /// Zero-based pass index.
  pub index: usize,
  /// Offset distance from the copper boundary, in millimetres.
  pub distance: f64,
  /// The isolation paths of this pass: boundaries of the offset region, in the order the kernel
  /// produced them.
  pub contours: Vec<Contour>,
  /// True when some path had to be rebuilt as straight segments instead of keeping its arcs.
  pub flattened: bool,
}

/// The isolation passes computed for a copper region (E3.2).
#[derive(Clone, Debug, PartialEq)]
pub struct IsolationPath {
  /// One entry per pass that produced geometry, in pass order.
  pub passes: Vec<IsolationPass>,
}

/// Compute the isolation passes around `copper` (E3.2).
///
/// For each pass `i` in `0..passes` the copper region is offset by
/// `tool_diameter * ((2*i + 1) / 2) - i * overlap * tool_diameter`. The offset is taken from the
/// original copper region, not accumulated from the previous pass, so the distance of every pass is
/// exact and independent.
///
/// This function emits full isolation (`Exterior` and `Interior`) and does not keep pours; it is
/// equivalent to [`isolation_passes_with_kind`] with [`IsolationKind::Full`] and `keep_pours = false`.
/// Use [`isolation_passes_with_kind`] to select `iso_type` or to preserve pours (E3.5).
///
/// Passes whose offset leaves no material because the distance is larger than the clearance are
/// omitted rather than treated as an error once at least one pass has been produced.
///
/// # Errors
///
/// Returns an error when `tool_diameter` is not positive, when `passes` is zero, when `overlap` is
/// not in `[0, 1)`, when the copper region cannot be offset for the first pass that must produce
/// geometry, or when the kernel reports a geometric or tolerance error that is not an exhausted
/// clearance case for a later pass.
pub fn isolation_passes(
  copper: &Region,
  tool_diameter: f64,
  passes: u32,
  overlap: f64,
  direction: MillingDirection,
  tolerance: TolerancePolicy,
) -> Result<IsolationPath, GeomError> {
  isolation_passes_with_kind(
    copper,
    tool_diameter,
    passes,
    overlap,
    direction,
    IsolationKind::Full,
    false,
    tolerance,
  )
}

/// Compute isolation passes with explicit `iso_type` and `keep_pours` selection (E3.5).
///
/// All isolation paths are cut outside the copper material: the copper region is offset outward by
/// the pass distance (`offset(-distance)`), so outer copper boundaries expand and hole boundaries
/// inside copper contract. `kind` selects which of those paths to emit: [`IsolationKind::Exterior`]
/// keeps paths around copper exteriors (outer boundaries), [`IsolationKind::Interior`] keeps paths
/// around interior clearances (hole boundaries inside copper), and [`IsolationKind::Full`] keeps
/// both. When `keep_pours` is true, interior paths inside copper pour areas are omitted.
///
/// Omitting is not a geometric failure: when `keep_pours` (or a clearance narrower than the passes)
/// leaves no selected path at all, the result carries no passes rather than reporting that the offset
/// collapsed, because the offset succeeded and the selection is simply empty.
#[allow(clippy::too_many_arguments)]
pub fn isolation_passes_with_kind(
  copper: &Region,
  tool_diameter: f64,
  passes: u32,
  overlap: f64,
  direction: MillingDirection,
  kind: IsolationKind,
  keep_pours: bool,
  tolerance: TolerancePolicy,
) -> Result<IsolationPath, GeomError> {
  if !tool_diameter.is_finite() || tool_diameter <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "an isolation pass needs a positive, finite tool diameter",
    });
  }
  if passes == 0 {
    return Err(GeomError::EditRefused {
      reason: "an isolation pass needs at least one pass",
    });
  }
  if !overlap.is_finite() || !(0.0..1.0).contains(&overlap) {
    return Err(GeomError::EditRefused {
      reason: "an isolation overlap must be a finite number in [0, 1)",
    });
  }

  let pours = if keep_pours && matches!(kind, IsolationKind::Interior | IsolationKind::Full) {
    pour_regions(copper)
  } else {
    Vec::new()
  };

  let exterior_source = if matches!(kind, IsolationKind::Exterior | IsolationKind::Full) {
    Some(exteriors_only_region(copper, tolerance)?)
  } else {
    None
  };

  let mut result_passes = Vec::with_capacity(passes as usize);
  let mut omitted_by_keep_pours = false;
  for index in 0..passes as usize {
    let distance = pass_distance(tool_diameter, index, overlap);
    let mut contours = Vec::new();
    let mut flattened = false;

    match copper.offset(-distance, tolerance) {
      Ok(offset) => {
        flattened |= offset.flattened;
        for contour in offset.region.boundaries {
          if !select_boundary_for_kind(&contour, kind) {
            continue;
          }
          if keep_pours
            && is_interior_boundary(&contour)
            && contour_inside_any_pour(&contour, &pours)
          {
            omitted_by_keep_pours = true;
            continue;
          }
          contours.push(contour);
        }
      }
      Err(err) if is_hole_collapse_error(&err) => {
        // Some holes collapsed growing copper outward; get exterior from holes-filled region and/or
        // interior per-hole (skipping collapsed holes).
        if matches!(kind, IsolationKind::Exterior | IsolationKind::Full) {
          if let Some(ref src) = exterior_source {
            match src.offset(-distance, tolerance) {
              Ok(o) => {
                flattened |= o.flattened;
                for contour in o.region.boundaries {
                  if select_boundary_for_kind(&contour, kind) {
                    contours.push(contour);
                  }
                }
              }
              Err(e) if index == 0 && kind == IsolationKind::Exterior => return Err(e),
              Err(e) if is_clearance_exhausted(&e) && kind == IsolationKind::Exterior => break,
              Err(e) if kind == IsolationKind::Exterior => return Err(e),
              Err(_) => {}
            }
          }
        }
        if matches!(kind, IsolationKind::Interior | IsolationKind::Full) {
          for contour in interior_boundaries_per_hole(copper, distance, tolerance)? {
            if keep_pours && contour_inside_any_pour(&contour, &pours) {
              omitted_by_keep_pours = true;
              continue;
            }
            contours.push(contour);
          }
        }
        if contours.is_empty() {
          if index == 0 && !omitted_by_keep_pours {
            return Err(err);
          }
          break;
        }
      }
      Err(err) if index == 0 => return Err(err),
      Err(err) if is_clearance_exhausted(&err) => break,
      Err(err) => return Err(err),
    }

    if contours.is_empty() {
      if index == 0 && !omitted_by_keep_pours {
        return Err(GeomError::OffsetCollapsed {
          reason: "the isolation offset left no path to cut",
        });
      }
      if !result_passes.is_empty() || omitted_by_keep_pours {
        break;
      }
      continue;
    }

    let contours = orient_contours(contours, direction);
    result_passes.push(IsolationPass {
      index,
      distance,
      contours,
      flattened,
    });
  }

  if result_passes.is_empty() {
    if omitted_by_keep_pours {
      // Every selected path lies inside a kept pour: the offset succeeded and there is nothing left
      // to cut, which is an empty answer rather than a collapse to report.
      return Ok(IsolationPath { passes: Vec::new() });
    }
    return Err(GeomError::OffsetCollapsed {
      reason: "the isolation offset left no path to cut",
    });
  }

  Ok(IsolationPath {
    passes: result_passes,
  })
}

/// Interior isolation paths computed per hole boundary when full-region offset collapses holes.
///
/// Shrinks each hole (filled region of the hole contour) by `distance` so the path lies inside the
/// original hole, `distance` away from its edge (outside the copper material). Exhausted/collapsed
/// holes are skipped; unexpected geometric errors are reported instead of silently omitting paths.
///
/// # Errors
///
/// Returns an error when a hole boundary cannot be represented, normalized, or offset for reasons
/// other than exhausted clearance or hole collapse.
fn interior_boundaries_per_hole(
  copper: &Region,
  distance: f64,
  tolerance: TolerancePolicy,
) -> Result<Vec<Contour>, GeomError> {
  let mut contours = Vec::new();
  for boundary in &copper.boundaries {
    if boundary.signed_area() >= 0.0 {
      continue;
    }
    let hole = Region::new(vec![boundary.clone()]).map_err(|_| GeomError::EditRefused {
      reason:
        "could not recover an interior isolation path for a hole boundary during hole-collapse recovery",
    })?;
    let hole = match hole.normalize(tolerance) {
      Ok(n) => n.region,
      Err(err) if is_clearance_exhausted(&err) || is_hole_collapse_error(&err) => continue,
      Err(_) => {
        return Err(GeomError::EditRefused {
          reason:
            "could not normalize a hole boundary while recovering interior isolation after hole collapse",
        });
      }
    };
    match hole.offset(distance, tolerance) {
      Ok(offset) => contours.extend(offset.region.boundaries),
      Err(err) if is_clearance_exhausted(&err) || is_hole_collapse_error(&err) => {}
      Err(_) => {
        return Err(GeomError::EditRefused {
          reason:
            "could not compute an interior isolation path for a hole boundary during hole-collapse recovery",
        });
      }
    }
  }
  Ok(contours)
}

fn is_hole_collapse_error(err: &GeomError) -> bool {
  matches!(err, GeomError::EditRefused { reason } if reason.contains("collapsed a hole boundary"))
}

/// Copper region with holes removed (outer boundaries only), for exterior isolation fallback.
fn exteriors_only_region(copper: &Region, tolerance: TolerancePolicy) -> Result<Region, GeomError> {
  let outers: Vec<Contour> = copper
    .boundaries
    .iter()
    .filter(|b| b.signed_area() >= 0.0)
    .cloned()
    .collect();
  if outers.is_empty() {
    return Region::new(Vec::new());
  }
  Ok(Region::new(outers)?.normalize(tolerance)?.region)
}

/// Whether a contour is an interior isolation boundary (around a hole/clearance inside copper).
///
/// After offsetting a copper region outward, hole boundaries remain hole-like in the offset region
/// (material outside them in the local sense, negative signed area under the region's convention).
fn is_interior_boundary(contour: &Contour) -> bool {
  contour.signed_area() < 0.0
}

fn select_boundary_for_kind(contour: &Contour, kind: IsolationKind) -> bool {
  match kind {
    IsolationKind::Full => true,
    IsolationKind::Exterior => !is_interior_boundary(contour),
    IsolationKind::Interior => is_interior_boundary(contour),
  }
}

/// Identify copper pour regions: outer copper boundaries that contain at least one hole boundary.
///
/// "Contains" is asked at the policy's floor, not at a nanometre (task 121 S4, row D2): whether a
/// hole boundary lies inside a pour is a question about the part, so it gets the same answer every
/// other geometric comparison gets. At the one-nanometre band this shipped with, two edges the
/// machine cannot distinguish were told apart — the defect in the opposite direction from a literal
/// that is too coarse, and the same defect: it is not the floor's answer. The observable difference
/// is at the floor's own scale and only there: a vertex within one hundredth of a millimetre of the
/// boundary is *on* it ([`cam_geom::winding::classify`] answers `OnBoundary`, which is not material),
/// while a vertex a millimetre inside is inside at either band.
///
/// A copper area with interior clearances is treated as a pour to preserve when `keep_pours` is
/// enabled, so interior isolation paths inside it are omitted.
fn pour_regions(copper: &Region) -> Vec<Region> {
  let mut pours = Vec::new();
  for boundary in &copper.boundaries {
    if boundary.signed_area() <= 0.0 {
      continue;
    }
    if let Ok(outer) = Region::new(vec![boundary.clone()]) {
      let has_hole_inside = copper.boundaries.iter().any(|other| {
        if other.signed_area() >= 0.0 {
          return false;
        }
        other
          .vertices()
          .first()
          .is_some_and(|v| outer.contains(v.point, TolerancePolicy::default()))
      });
      if has_hole_inside {
        pours.push(outer);
      }
    }
  }
  pours
}

fn contour_inside_any_pour(contour: &Contour, pours: &[Region]) -> bool {
  if pours.is_empty() {
    return false;
  }
  let Some(v) = contour.vertices().first() else {
    return false;
  };
  pours
    .iter()
    .any(|pour| pour.contains(v.point, TolerancePolicy::default()))
}

/// The offset distance of pass `i` (0-based), in millimetres.
///
/// `dia * ((2*i + 1) / 2) - i * overlap * dia`, i.e. half a tool diameter for the first pass and one
/// stepover of `dia * (1 - overlap)` further out for each subsequent pass.
pub fn pass_distance(tool_diameter: f64, index: usize, overlap: f64) -> f64 {
  tool_diameter * ((2 * index + 1) as f64 / 2.0) - (index as f64) * overlap * tool_diameter
}

/// Depth a V-bit must cut to produce a given isolation width (E3.3, E1.8).
///
/// A V-bit with included angle `included_angle_deg` and tip flat diameter `tip_diameter_mm` cuts an
/// effective width of `tip_diameter_mm + 2 * depth * tan(included_angle_deg / 2)` at `depth` below the
/// tip. This function returns the depth that produces `target_diameter_mm` as that effective isolation
/// width.
///
/// `target_diameter_mm` is the isolation tool diameter/width to achieve (for example the
/// `tool_diameter` used by [`isolation_passes`]). All lengths are in millimetres and the angle is in
/// degrees.
///
/// # Errors
///
/// Returns an error when the angle or diameters are not finite, when the included angle is not in
/// `(0, 180)` degrees, when diameters are negative, or when `target_diameter_mm` is smaller than
/// `tip_diameter_mm` (a V-bit cannot cut narrower than its tip).
pub fn vbit_isolation_depth_mm(
  target_diameter_mm: f64,
  included_angle_deg: f64,
  tip_diameter_mm: f64,
) -> Result<f64, GeomError> {
  if !target_diameter_mm.is_finite()
    || !included_angle_deg.is_finite()
    || !tip_diameter_mm.is_finite()
  {
    return Err(GeomError::EditRefused {
      reason:
        "a V-bit isolation depth needs finite target diameter, included angle, and tip diameter",
    });
  }
  if !(included_angle_deg > 0.0 && included_angle_deg < 180.0) {
    return Err(GeomError::EditRefused {
      reason: "a V-bit isolation depth needs an included angle in (0, 180) degrees",
    });
  }
  if target_diameter_mm < 0.0 || tip_diameter_mm < 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a V-bit isolation depth needs non-negative diameters",
    });
  }
  if target_diameter_mm + 1.0e-12 < tip_diameter_mm {
    return Err(GeomError::EditRefused {
      reason: "a V-bit cannot cut an isolation width smaller than its tip diameter",
    });
  }
  let half_angle_rad = (included_angle_deg * 0.5).to_radians();
  let slope = 2.0 * half_angle_rad.tan();
  if slope <= 0.0 || !slope.is_finite() {
    return Err(GeomError::EditRefused {
      reason: "a V-bit isolation depth needs a valid included angle",
    });
  }
  let depth = (target_diameter_mm - tip_diameter_mm).max(0.0) / slope;
  Ok(depth)
}

/// Whether an offset error means this pass cannot fit around the copper (clearance exhausted),
/// rather than a malformed or unresolvable geometry.
fn is_clearance_exhausted(err: &GeomError) -> bool {
  match err {
    GeomError::EditRefused { reason } => {
      reason.contains("leaves no material")
        || reason.contains("collapsed an enclosing boundary")
        || reason.contains("collapsed a hole boundary")
    }
    GeomError::OffsetCollapsed { .. } => true,
    _ => false,
  }
}

/// Orient contours for the requested milling direction.
///
/// Conventional milling keeps contour orientation as produced. Climb milling reverses each contour.
fn orient_contours(contours: Vec<Contour>, direction: MillingDirection) -> Vec<Contour> {
  match direction {
    MillingDirection::Conventional => contours,
    MillingDirection::Climb => contours
      .into_iter()
      .map(|contour| contour.reverse())
      .collect(),
  }
}

/// Generate machining moves for isolation passes (E3.6).
///
/// Computes isolation paths for `copper` with the given parameters, verifies the anti-gouge guard
/// against the protected copper region, and emits moves: for each pass contour, rapid to safe Z,
/// plunge, feed along the contour, and retract to safe Z. A `pass_depth` below `cut_depth` cuts the
/// contour once per depth step, shallowest first, one plunge per step (O19, S10).
///
/// `protected_copper` is the copper that must remain (typically the united copper region). The
/// swept cut is approximated as the isolation path contours buffered by `tool_diameter / 2` for the
/// anti-gouge check.
///
/// # Errors
///
/// Returns a geometric/toolpath error if paths cannot be computed, or [`ToolpathError::IsolationGouge`]
/// if the anti-gouge guard detects penetration above [`penetration::PENETRATION_THRESHOLD`].
#[allow(clippy::too_many_arguments)]
pub fn isolation_moves(
  copper: &Region,
  tool_diameter: f64,
  passes: u32,
  overlap: f64,
  direction: MillingDirection,
  kind: IsolationKind,
  keep_pours: bool,
  cut_depth: f64,
  pass_depth: f64,
  tolerance: TolerancePolicy,
  safe_z: Length,
  job: &Job,
  protected_copper: &Region,
) -> Result<Vec<Move>, ToolpathError> {
  if !cut_depth.is_finite() || cut_depth <= 0.0 {
    return Err(ToolpathError::InvalidDepthRange {
      cut_depth,
      start_depth: 0.0,
    });
  }
  let path = isolation_passes_with_kind(
    copper,
    tool_diameter,
    passes,
    overlap,
    direction,
    kind,
    keep_pours,
    tolerance,
  )
  .map_err(|err| ToolpathError::OffsetCollapsed {
    reason: err.to_string(),
  })?;

  // Anti-gouge guard (E3.4): check swept cut (paths buffered by tool radius) against protected copper.
  let tool_radius = tool_diameter / 2.0;
  let swept = swept_cut_region(&path, tool_radius, tolerance).map_err(|err| {
    ToolpathError::OffsetCollapsed {
      reason: format!("anti-gouge guard could not build swept cut: {err}"),
    }
  })?;
  check_isolation_anti_gouge(
    &swept,
    protected_copper,
    tolerance,
    penetration::PENETRATION_THRESHOLD,
  )?;

  // The document's clearance: every approach rapid and pass-end retract sits here (O16, S1).
  // Depth steps per contour: a zero `pass_depth` means a single pass at the full cut depth, the
  // behaviour isolation had before the field existed (O19, S10); a declared step chunks the depth
  // with the same helper a cutout and a profile use, so equal numbers cut equal passes.
  if !pass_depth.is_finite() || pass_depth < 0.0 {
    return Err(ToolpathError::InvalidPassDepth);
  }
  let step = if pass_depth == 0.0 {
    cut_depth
  } else {
    pass_depth
  };
  let depths = pass_depths(0.0, cut_depth, step)?;
  let mut moves = Vec::new();
  for depth in depths {
    let z = -depth;
    for pass in &path.passes {
      for contour in &pass.contours {
        let segments = contour.segments();
        let Some(first) = segments.first() else {
          continue;
        };
        let start = first.start_point();
        let start_m = machine_point(job, start);
        moves.push(Move::Rapid {
          to: Point3 {
            x: Length::from_mm(start_m.x),
            y: Length::from_mm(start_m.y),
            z: safe_z,
          },
        });
        // Rapid down to working clearance above the stock top, then feed only through the material
        // at the slow plunge rate; never climb above the document's clearance.
        let clearance_z = Length::from_mm(crate::shared::PLUNGE_CLEARANCE_MM.min(safe_z.mm()));
        moves.push(Move::Rapid {
          to: Point3 {
            x: Length::from_mm(start_m.x),
            y: Length::from_mm(start_m.y),
            z: clearance_z,
          },
        });
        moves.push(Move::Feed {
          to: Point3 {
            x: Length::from_mm(start_m.x),
            y: Length::from_mm(start_m.y),
            z: Length::from_mm(z),
          },
        });
        for segment in &segments {
          let to = segment.end_point();
          push_horizontal(&mut moves, job, *segment, segment.start_point(), to, z);
        }
        let end_m = moves.last().map(|m| m.destination()).unwrap_or(Point3 {
          x: Length::from_mm(start_m.x),
          y: Length::from_mm(start_m.y),
          z: Length::from_mm(z),
        });
        moves.push(Move::Retract {
          to: Point3 {
            x: end_m.x,
            y: end_m.y,
            z: safe_z,
          },
        });
      }
    }
  }
  Ok(moves)
}

/// Approximate swept cut region: isolation path contours buffered by tool radius.
///
/// For each path contour, the tool sweeps a ring of width `2 * tool_radius` around the centerline.
/// This is approximated as `offset(contour, -tool_radius) \\ offset(contour, +tool_radius)`.
fn swept_cut_region(
  path: &IsolationPath,
  tool_radius: f64,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  let mut swept = Region::new(Vec::new())?;
  for pass in &path.passes {
    for contour in &pass.contours {
      let contour_region = Region::new(vec![contour.clone()])?
        .normalize(tolerance)?
        .region;
      let outer = match contour_region.offset(-tool_radius, tolerance) {
        Ok(o) => o.region,
        Err(err) if is_clearance_exhausted(&err) => continue,
        Err(err) => return Err(err),
      };
      let ring = match contour_region.offset(tool_radius, tolerance) {
        Ok(inner) => match combine(&outer, &inner.region, BooleanOp::Difference, tolerance)? {
          Combined::Empty => outer,
          Combined::Region { region, .. } => region,
        },
        // Inward offset collapsed: the whole outer buffer is swept.
        Err(err) if is_clearance_exhausted(&err) => outer,
        Err(err) => return Err(err),
      };
      swept = match combine(&swept, &ring, BooleanOp::Union, tolerance)? {
        Combined::Empty => Region::new(Vec::new())?,
        Combined::Region { region, .. } => region,
      };
    }
  }
  Ok(swept)
}

/// Anti-gouge guard (E3.4): fail when the swept isolation cut penetrates protected copper.
///
/// `swept_cut` is the tool's swept region (the area removed by the isolation cut, e.g. cut paths
/// buffered by tool radius). `protected_copper` is the copper that must remain. When the penetration
/// ratio `intersection(swept_cut, protected_copper) / area(protected_copper)` exceeds `threshold`,
/// the operation is refused with an actionable diagnosis.
///
/// # Errors
///
/// Returns [`ToolpathError::IsolationGouge`] with the measured ratio, threshold, overlap and
/// protected area when penetration exceeds the threshold, so the caller can report what to change.
/// Returns [`ToolpathError::OffsetCollapsed`] (as a geometric refusal) is not used here; geometric
/// errors from intersection/area computation are mapped into an actionable refusal.
pub fn check_isolation_anti_gouge(
  swept_cut: &Region,
  protected_copper: &Region,
  tolerance: TolerancePolicy,
  threshold: f64,
) -> Result<(), ToolpathError> {
  let protected_area_mm2 = penetration::region_area(protected_copper);
  if protected_area_mm2 <= 0.0 {
    return Ok(());
  }
  let overlap_area_mm2 = penetration::intersection_area(swept_cut, protected_copper, tolerance)
    .map_err(|err| ToolpathError::OffsetCollapsed {
      reason: format!("anti-gouge guard could not measure penetration: {err}"),
    })?;
  let ratio = overlap_area_mm2 / protected_area_mm2;
  if ratio > threshold {
    return Err(ToolpathError::IsolationGouge {
      ratio,
      threshold,
      protected_area_mm2,
      overlap_area_mm2,
    });
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use cam_geom::Point2;

  /// A closed rectangle wound counter-clockwise, i.e. positive signed area.
  fn boundary(x0: f64, y0: f64, x1: f64, y1: f64, reversed: bool) -> Contour {
    let points = if reversed {
      vec![
        Point2::new(x0, y0),
        Point2::new(x0, y1),
        Point2::new(x1, y1),
        Point2::new(x1, y0),
      ]
    } else {
      vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
      ]
    };
    Contour::from_points(&points, true).expect("a closed rectangle")
  }

  #[test]
  fn a_pour_is_detected_by_containment_at_the_floor() {
    // A hole well inside the outer boundary marks a pour at either band: this half is preservation.
    let outer = boundary(0.0, 0.0, 10.0, 10.0, false);
    let hole = boundary(4.0, 4.0, 6.0, 6.0, true);
    let copper = Region::new(vec![outer.clone(), hole]).expect("two boundaries");
    assert_eq!(
      pour_regions(&copper).len(),
      1,
      "a hole inside the outer boundary is a pour"
    );

    // And the half the floor decides: the hole's first vertex sits five micrometres inside the pour's
    // own boundary, so at one hundredth of a millimetre it is *on* that boundary — `OnBoundary` is
    // not material — and the hole does not mark a pour. At the one-nanometre band this shipped with
    // the point was "inside", so the question was answered at a resolution no machine can hold.
    let hole_at_the_edge = boundary(0.005, 0.005, 2.0, 2.0, true);
    let copper = Region::new(vec![outer, hole_at_the_edge]).expect("two boundaries");
    assert!(
      pour_regions(&copper).is_empty(),
      "a hole vertex within the floor of the boundary is on the boundary, not inside it"
    );
  }

  #[test]
  fn the_pour_band_ends_at_the_floor_on_both_sides() {
    // The band edge itself, where the test above pins one point inside the band. A hole whose first
    // vertex sits `offset` inside the pour's boundary asks one question — is that vertex inside the
    // pour? — and the floor answers it at 0.01 mm: nearer than the floor the vertex is *on* the
    // boundary and not material, past the floor it is inside. Both sides are measured, so moving the
    // band in either direction fails here.
    for offset in [1.0e-7, 1.0e-4, 0.005, 0.0099, 0.009_999] {
      let copper = Region::new(vec![
        boundary(0.0, 0.0, 10.0, 10.0, false),
        boundary(offset, offset, 2.0, 2.0, true),
      ])
      .expect("two boundaries");
      assert!(
        pour_regions(&copper).is_empty(),
        "a hole vertex {offset} mm inside the boundary is on it, not inside it"
      );
    }

    for offset in [0.010_1, 1.0] {
      let copper = Region::new(vec![
        boundary(0.0, 0.0, 10.0, 10.0, false),
        boundary(offset, offset, 2.0, 2.0, true),
      ])
      .expect("two boundaries");
      assert_eq!(
        pour_regions(&copper).len(),
        1,
        "a hole vertex {offset} mm inside the boundary marks a pour"
      );
    }
  }

  #[test]
  fn pass_distance_matches_the_roadmap_formula() {
    let d = 1.0;
    let overlap = 0.5;
    assert!((pass_distance(d, 0, overlap) - 0.5).abs() < 1.0e-12);
    assert!((pass_distance(d, 1, overlap) - 1.0).abs() < 1.0e-12);
    assert!((pass_distance(d, 2, overlap) - 1.5).abs() < 1.0e-12);
  }

  #[test]
  fn vbit_isolation_depth_for_30deg_tip_0_2mm() {
    // E3.3 / E1.8: 30° V-bit with 0.2 mm tip. Effective width w(d) = tip + 2*d*tan(15°),
    // so depth for target width w is (w - tip) / (2*tan(15°)).
    // For target width 0.2 + 2*tan(15°) the expected depth is 1.0 mm.
    let included_angle_deg = 30.0;
    let tip_diameter_mm = 0.2;
    let target_diameter_mm = 0.2 + 2.0 * (15.0_f64.to_radians()).tan();
    let depth =
      vbit_isolation_depth_mm(target_diameter_mm, included_angle_deg, tip_diameter_mm).unwrap();
    assert!(
      (depth - 1.0).abs() < 1.0e-12,
      "depth {depth} for target {target_diameter_mm}"
    );
  }
}
