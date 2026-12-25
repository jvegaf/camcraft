//! Non-copper clearing (NCC): compute the envelope of non-copper to remove (E4.1) and,
//! in later slices, fill it with toolpaths.
//!
//! The non-copper envelope is the area that must be cleared: the clearing boundary (for example the
//! board outline) inset by `margin`, minus the copper of the layer kept with a clearance of
//! `copper_offset`. Copper contours are united first (E3.1) so overlapping copper becomes one keep-out
//! region; that copper keep-out is then grown outward by `copper_offset` so the envelope stays on the
//! non-copper side of the copper ("to the left of the material", FlatCAM semantics for the cleared
//! side adjacent to copper). Geometry is never tessellated here except where the underlying kernel
//! already requires it.

use std::collections::{BTreeMap, VecDeque};
use std::f64::consts::TAU;

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::intersect::{intersect, Intersections};
use cam_geom::region::Region;
use cam_geom::winding::{Membership, classify_with_distance};
use cam_geom::{Arc, Bounds, Contour, GeomError, LineSeg, Point2, Segment, TolerancePolicy, Vec2};
use cam_model::Job;
use cam_move::{Move, Point3};
use cam_units::Length;
use rayon::prelude::*;

/// The non-copper envelope: the region to clear (E4.1).
///
/// `boundary` is the outer clearing boundary (typically the board outline as a region). `copper`
/// contours are the copper of the layer; they are united into a single copper region and then grown
/// outward by `copper_offset` millimetres to form the copper keep-out (clearance from copper). The
/// boundary is inset inward by `margin` millimetres to form the clearing limit. The envelope is the
/// clearing limit minus the copper keep-out.
///
/// With `margin == 0.0` and `copper_offset == 0.0` the envelope is the non-copper area inside the
/// boundary: `boundary \ united_copper`.
///
/// # Errors
///
/// Returns an error when `margin` or `copper_offset` is negative or not finite, when the copper
/// cannot be united, when an offset cannot be computed, when the boundary/margin leaves no clearing
/// area, or when the boolean difference cannot be produced.
pub fn non_copper_envelope(
  boundary: &Region,
  copper: &[Contour],
  margin: f64,
  copper_offset: f64,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  if !margin.is_finite() || margin < 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear margin must be a finite, non-negative number",
    });
  }
  if !copper_offset.is_finite() || copper_offset < 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear copper offset must be a finite, non-negative number",
    });
  }

  let clearing_limit = if margin == 0.0 {
    boundary.clone()
  } else {
    // Positive distance removes material / shrinks the boundary inward.
    boundary.offset(margin, tolerance)?.region
  };

  let united_copper = crate::unite_copper(copper, tolerance)?;
  if united_copper.boundaries.is_empty() {
    return Ok(clearing_limit);
  }

  let keep_out = if copper_offset == 0.0 {
    united_copper
  } else {
    // Negative distance grows the material outward, expanding copper into the non-copper side
    // (clearance kept around copper, FlatCAM "left of material" for the preserved copper).
    united_copper.offset(-copper_offset, tolerance)?.region
  };

  subtract_region(&clearing_limit, &keep_out, tolerance)
}

fn subtract_region(
  minuend: &Region,
  subtrahend: &Region,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  if subtrahend.boundaries.is_empty() {
    return Ok(minuend.clone());
  }
  match combine(minuend, subtrahend, BooleanOp::Difference, tolerance)? {
    Combined::Empty => Region::new(Vec::new()),
    Combined::Region { region, .. } => Ok(region),
  }
}

/// Concentric fill rings over a non-copper envelope (E4.2).
#[derive(Clone, Debug, PartialEq)]
pub struct NccFill {
  /// Concentric offset contours, outermost first.
  pub contours: Vec<Contour>,
  /// True when some ring was rebuilt as straight segments.
  pub flattened: bool,
  /// Why this fill is a partial clear, when an offset retry could not resolve a pinch.
  ///
  /// `None` means the fill reached the end of the material: every remaining sliver is narrower
  /// than the fill can resolve. `Some(reason)` means material the tool should still cut remains,
  /// so a caller that treats the fill as a complete clear would be reporting success for a
  /// partial one.
  pub degraded: Option<String>,
}

/// Fill a non-copper envelope with concentric offset rings (E4.2, Standard/Rings fill).
///
/// The first ring is inset by `tool_diameter / 2` from the envelope boundary so the tool stays
/// inside the clearable area. Subsequent rings step inward by `tool_diameter * (1.0 - overlap)`.
/// Each region is offset from itself, so the stepover of its chain is exact: an inward offset is a
/// Minkowski erosion, which composes, and a region that never splits is the same geometry as
/// offsetting the original by the accumulated distance. A pinch in the envelope (a notch closing, an
/// island meeting a wall) makes the distance proof drop a whole contour even though most of the
/// region is still clearable; the fill then continues from the last good ring at the full stepover
/// and halves the step only when that offset fails, restoring the full stepover as soon as a ring
/// succeeds. A smaller step only increases overlap, so it can never cut where the previous ring did
/// not, and it clears the remainder instead of ending at the first pinch. A candidate ring that would
/// not shrink the region is a spent sliver and ends the fill; rings that collapse because the area is
/// exhausted are omitted, and the first ring must fit. A boundary that collapses under its offset
/// is retried with its arcs tessellated before it is dropped, so a corner narrower than the step
/// does not end the fill; the kernel's distance proof still measures the retried pieces against the
/// original boundary. When the halved-step retry still leaves material larger than the tool's own
/// footprint, the fill carries the reason in [`NccFill::degraded`] instead of looking like a
/// complete clear.
///
/// When an offset step splits a region into several disjoint polygons, each piece is kept on a
/// worklist and continued from the distance already reached by its boundary with the remaining
/// ring budget instead of only the first. Following one chain would leave the other lobes uncleared
/// even though the tool fits in them, and it would report the loss as either success or an
/// unexplained degraded marker.
///
/// Independent island components are filled in parallel (E4.4) and merged in a stable deterministic
/// order, so the output is identical regardless of `RAYON_NUM_THREADS`.
///
/// # Errors
///
/// Returns an error when `tool_diameter` is not positive and finite, when `overlap` is not in
/// `[0, 1)`, or when the envelope cannot be offset for a required ring.
pub fn ncc_fill_rings(
  envelope: &Region,
  tool_diameter: f64,
  overlap: f64,
  tolerance: TolerancePolicy,
) -> Result<NccFill, GeomError> {
  if !tool_diameter.is_finite() || tool_diameter <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear fill needs a positive, finite tool diameter",
    });
  }
  if !overlap.is_finite() || !(0.0..1.0).contains(&overlap) {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear fill overlap must be a finite number in [0, 1)",
    });
  }

  if envelope.boundaries.is_empty() {
    return Ok(NccFill {
      contours: Vec::new(),
      flattened: false,
      degraded: None,
    });
  }

  let components = island_components(envelope, tolerance);
  let mut filled: Vec<(usize, NccFill)> = components
    .par_iter()
    .enumerate()
    .map(|(idx, component)| {
      fill_component(component, tool_diameter, overlap, tolerance).map(|fill| (idx, fill))
    })
    .collect::<Result<Vec<_>, _>>()?;

  filled.sort_by_key(|(idx, _)| *idx);
  let mut contours = Vec::new();
  let mut flattened = false;
  let mut degraded: Vec<String> = Vec::new();
  for (_, fill) in filled {
    flattened |= fill.flattened;
    if let Some(reason) = fill.degraded {
      if !degraded.contains(&reason) {
        degraded.push(reason);
      }
    }
    contours.extend(fill.contours);
  }

  Ok(NccFill {
    contours,
    flattened,
    degraded: (!degraded.is_empty()).then(|| degraded.join("; ")),
  })
}

/// One region still to clear, and how its next ring is computed.
struct FillWork {
  /// The region the next ring is offset from.
  region: Region,
  /// The source of the exact chain, when this region has not split or retried yet. Offsetting it
  /// by the absolute distance `inset + index * stepover` keeps the stepover exact for the whole
  /// chain, exactly as a single-region fill always did.
  origin: Option<Region>,
  /// Rings already taken from `origin`.
  index: usize,
  /// Step used once the chain retries from `region` instead of `origin`.
  step: f64,
  /// Rings this region may still produce.
  remaining: usize,
}

fn fill_component(
  envelope: &Region,
  tool_diameter: f64,
  overlap: f64,
  tolerance: TolerancePolicy,
) -> Result<NccFill, GeomError> {
  let inset = tool_diameter / 2.0;
  let stepover = tool_diameter * (1.0 - overlap);
  let floor = tolerance.chord.max(tolerance.epsilon);
  let mut contours = Vec::new();
  let mut flattened = false;

  // Every region still to clear. A region that splits at a pinch is pushed back whole, one item
  // per disjoint piece, instead of one chain being followed to the exclusion of the others.
  let mut worklist: VecDeque<FillWork> = VecDeque::new();
  worklist.push_back(FillWork {
    region: envelope.clone(),
    origin: Some(envelope.clone()),
    index: 0,
    step: stepover,
    remaining: ring_budget(envelope, floor),
  });

  let mut unresolved_area = 0.0_f64;
  let mut unresolved_step = f64::INFINITY;
  let mut root = true;

  while let Some(mut work) = worklist.pop_front() {
    let is_root = root;
    root = false;
    let mut produced = 0usize;
    loop {
      if work.remaining == 0 {
        unresolved_area += leftover_area(&work.region, tool_diameter, tolerance);
        unresolved_step = unresolved_step.min(work.step);
        break;
      }
      let before_region = work.region.clone();
      let before = region_area(&before_region, tolerance);
      let ring_step = if work.origin.is_some() { stepover } else { work.step };
      let attempt = match &work.origin {
        Some(origin) => {
          let distance = inset + work.index as f64 * stepover;
          origin.offset_retrying_tessellated(distance, tolerance)
        }
        None => work.region.offset_retrying_tessellated(work.step, tolerance),
      };
      match attempt {
        // The exact chain keeps the kernel's ring even if it barely shrinks, as it always did;
        // a retried chain must strictly shrink or it is wrapping a spent sliver.
        Ok(offset)
          if !offset.region.boundaries.is_empty()
            && (work.origin.is_some() || region_area(&offset.region, tolerance) < before) =>
        {
          flattened |= offset.flattened;
          let next = offset.region;
          let after = region_area(&next, tolerance);
          contours.extend(next.boundaries.iter().cloned());
          // The step can only remove `perimeter * step` of material. A larger loss means the
          // kernel dropped a loop it could not keep (it keeps the largest one at a pinch), so the
          // missing lobe is recorded instead of letting the fill look complete.
          let expected = region_perimeter(&before_region) * ring_step;
          if before - after > expected * 1.5 + inset * inset {
            unresolved_area += before - after - expected;
            unresolved_step = unresolved_step.min(ring_step);
          }
          work.remaining -= 1;
          produced += 1;
          let components = island_components(&next, tolerance);
          if components.len() > 1 {
            // The offset came back as several disjoint pieces. Each one continues from the
            // distance already reached by its boundary with the remaining budget.
            for component in components {
              worklist.push_back(FillWork {
                region: component,
                origin: None,
                index: 0,
                step: stepover,
                remaining: work.remaining,
              });
            }
            break;
          }
          work.region = components
            .into_iter()
            .next()
            .expect("a non-empty offset has a component");
          if work.origin.is_none() {
            // A halved step was a local retry around a pinch. Once it succeeds, the rest of the
            // chain goes back to the full stepover so it does not keep re-sweeping the same band.
            work.step = stepover;
          }
          if work.origin.is_some() {
            work.index += 1;
          } else if leftover_area(&work.region, tool_diameter, tolerance) <= inset * inset {
            // The last ring's swept band already covers what is left: another ring cannot cut
            // anything the tool has not passed over, and chasing it only makes degenerate rings
            // that graze the boundary.
            break;
          }
        }
        Ok(_) => {
          if is_root && produced == 0 {
            // The first ring does not fit anywhere: the envelope is narrower than the tool.
            return Ok(NccFill {
              contours: Vec::new(),
              flattened: false,
              degraded: None,
            });
          }
          if work.origin.is_some() {
            // The exact distance proof against the original boundary can no longer be met (a
            // notch closed or a pinch appeared). Continue from the last good ring at the full
            // stepover: halving here would re-sweep the same bands several times over. Halving
            // remains the fallback when a step from the last good ring actually fails.
            work.origin = None;
            work.step = stepover;
          } else if work.step > floor {
            work.step /= 2.0;
          } else {
            unresolved_area += leftover_area(&work.region, tool_diameter, tolerance);
            unresolved_step = unresolved_step.min(work.step);
            break;
          }
        }
        Err(err) => {
          if is_root && produced == 0 {
            if is_clearance_exhausted(&err) {
              return Ok(NccFill {
                contours: Vec::new(),
                flattened: false,
                degraded: None,
              });
            }
            return Err(err);
          }
          if work.origin.is_some() {
            work.origin = None;
            work.step = stepover;
          } else if work.step > floor {
            work.step /= 2.0;
          } else {
            unresolved_area += leftover_area(&work.region, tool_diameter, tolerance);
            unresolved_step = unresolved_step.min(work.step);
            break;
          }
        }
      }
    }
  }

  // Ending a chain is not proof of completion: a pinch can leave a whole lobe behind, and the
  // offset then refuses at every step down to the floor. Material larger than the tool's own
  // footprint is material the tool should have cut, so the fill is a partial clear.
  // Ending a chain is not proof of completion: a pinch can leave a whole lobe behind, and the
  // offset then refuses at every step down to the floor. Material larger than the tool's own
  // footprint is material the tool should have cut, so the fill is a partial clear.
  let degraded = (unresolved_area > inset * inset).then(|| {
    format!(
      "an offset retry could not resolve a pinch: {unresolved_area:.6} mm² of material remain at \
       offset step {unresolved_step:.6} mm"
    )
  });

  Ok(NccFill {
    contours,
    flattened,
    degraded,
  })
}
fn region_perimeter(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .flat_map(|boundary| boundary.segments())
    .map(|segment| segment.length())
    .sum()
}

fn region_area(region: &Region, tolerance: TolerancePolicy) -> f64 {
  if region.boundaries.is_empty() {
    return 0.0;
  }
  let depths = nesting_depths(region, tolerance);
  let mut area = 0.0;
  for (boundary, depth) in region.boundaries.iter().zip(depths) {
    let piece = boundary.signed_area().abs();
    if depth % 2 == 0 {
      area += piece;
    } else {
      area -= piece;
    }
  }
  area.max(0.0)
}

/// Material a region still holds outside the swept band of its own boundary rings.
///
/// The leftover of a stalled chain is not uncut material just because it has area: the last ring
/// already swept a tool-wide band around itself. Subtracting that band is what tells a genuine
/// missed lobe from a sliver the tool has covered.
fn uncut_area(region: &Region, tool_diameter: f64, tolerance: TolerancePolicy) -> f64 {
  match swept_band_region(&region.boundaries, tool_diameter, tolerance)
    .and_then(|swept| subtract_region(region, &swept, tolerance))
  {
    Ok(left) => region_area(&left, tolerance),
    Err(_) => region_area(region, tolerance),
  }
}

/// Whether the tool can sit anywhere inside `region`.
///
/// A leftover the tool cannot fit in is material the tool's own width already holds: it is not a
/// missed lobe, however thin it is.
fn has_tool_room(region: &Region, radius: f64, tolerance: TolerancePolicy) -> bool {
  let Some(bounds) = region_bounds(region) else {
    return false;
  };
  // A single seed can land in a narrow neck and say the whole region is too thin. Sample the
  // bounding box instead: one interior point farther than the radius from every boundary is a
  // place the tool can sit.
  const STEPS: usize = 24;
  for iy in 0..=STEPS {
    for ix in 0..=STEPS {
      let x = bounds.min.x + (bounds.max.x - bounds.min.x) * ix as f64 / STEPS as f64;
      let y = bounds.min.y + (bounds.max.y - bounds.min.y) * iy as f64 / STEPS as f64;
      let point = Point2::new(x, y);
      if !region.contains(point, tolerance) {
        continue;
      }
      if let Some(nearest) = region.distance_to_boundary(point, tolerance) {
        if nearest.inside && nearest.distance > radius + tolerance.epsilon {
          return true;
        }
      }
    }
  }
  false
}

/// Material a stalled region leaves that the tool should still cut.
///
/// The swept-band measure is exact only while the region is wide enough to offset; where it is
/// not, the band covers the whole region and would report zero. A region the tool can sit in but
/// cannot offset is still material to clear, so its full area counts.
fn leftover_area(region: &Region, tool_diameter: f64, tolerance: TolerancePolicy) -> f64 {
  if has_tool_room(region, tool_diameter / 2.0, tolerance) {
    region_area(region, tolerance)
  } else {
    uncut_area(region, tool_diameter, tolerance)
  }
}

/// How many rings one component may produce before the fill gives up on it.
///
/// No chain can produce more rings than its extent divided by the finest step the kernel resolves,
/// and a halving retry only adds rings inside that same extent. The budget bounds a pathological
/// sliver that keeps shrinking by a negligible amount instead of looping forever.
fn ring_budget(region: &Region, floor: f64) -> usize {
  let Some(bounds) = region_bounds(region) else {
    return 0;
  };
  let dx = bounds.max.x - bounds.min.x;
  let dy = bounds.max.y - bounds.min.y;
  let extent = (dx * dx + dy * dy).sqrt();
  let steps = (extent / floor).ceil();
  if !steps.is_finite() || steps <= 0.0 {
    return 1;
  }
  steps.min(usize::MAX as f64) as usize + 2
}
fn island_components(envelope: &Region, tolerance: TolerancePolicy) -> Vec<Region> {
  let n = envelope.boundaries.len();
  if n <= 1 {
    return vec![envelope.clone()];
  }

  let depths = nesting_depths(envelope, tolerance);

  let mut outers: Vec<usize> = (0..n).filter(|&i| depths[i] % 2 == 0).collect();
  if outers.len() <= 1 {
    return vec![envelope.clone()];
  }
  outers.sort_unstable();

  let mut groups: Vec<Vec<Contour>> = outers
    .iter()
    .map(|&i| vec![envelope.boundaries[i].clone()])
    .collect();
  for i in 0..n {
    if depths[i] % 2 == 0 {
      continue;
    }
    let Some(rep) = representative_point(&envelope.boundaries[i]) else {
      continue;
    };
    let mut owner: Option<usize> = None;
    let mut owner_depth = usize::MAX;
    for (gi, &outer_i) in outers.iter().enumerate() {
      if point_in_contour(&envelope.boundaries[outer_i], rep, tolerance)
        && depths[outer_i] < owner_depth
      {
        owner = Some(gi);
        owner_depth = depths[outer_i];
      }
    }
    if let Some(gi) = owner {
      groups[gi].push(envelope.boundaries[i].clone());
    } else {
      groups[0].push(envelope.boundaries[i].clone());
    }
  }

  let mut components = Vec::with_capacity(groups.len());
  for group in groups {
    if let Ok(region) = Region::new(group) {
      components.push(region);
    }
  }
  if components.is_empty() {
    vec![envelope.clone()]
  } else {
    components
  }
}

/// How many other boundaries strictly contain each boundary.
fn nesting_depths(region: &Region, tolerance: TolerancePolicy) -> Vec<usize> {
  let n = region.boundaries.len();
  let mut depths = vec![0usize; n];
  for i in 0..n {
    let Some(rep) = representative_point(&region.boundaries[i]) else {
      continue;
    };
    for (j, boundary) in region.boundaries.iter().enumerate() {
      if i != j && point_in_contour(boundary, rep, tolerance) {
        depths[i] += 1;
      }
    }
  }
  depths
}

fn representative_point(contour: &Contour) -> Option<Point2> {
  contour.vertices().first().map(|v| v.point)
}

fn point_in_contour(contour: &Contour, point: Point2, tolerance: TolerancePolicy) -> bool {
  Region::new(vec![contour.clone()])
    .map(|r| r.contains(point, tolerance))
    .unwrap_or(false)
}

fn is_clearance_exhausted(err: &GeomError) -> bool {
  match err {
    GeomError::EditRefused { reason } => {
      reason.contains("leaves no material")
        || reason.contains("collapsed an enclosing boundary")
        || reason.contains("collapsed a hole boundary")
    }
    GeomError::OffsetCollapsed { .. } => true,
    // An offset whose joined corners merge into coincident vertices cannot build its candidate
    // contour: the feature it was tracing has pinched out, which is a collapse, not bad input
    // (`Contour::new` validates every input, so a coincident pair here can only arise mid-offset).
    // `cam-geom`'s own collapse matcher does not classify this variant yet, so the callers here do.
    GeomError::DegenerateArc { .. } => true,
    _ => false,
  }
}

/// Swept area of a tool following `contours` (stroke band of `tool_diameter`).
///
/// For each contour, the band is `grow(radius) \ shrink(radius)`; bands are unioned.
pub fn swept_band_region(
  contours: &[Contour],
  tool_diameter: f64,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  if !tool_diameter.is_finite() || tool_diameter <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a swept band needs a positive, finite tool diameter",
    });
  }
  let radius = tool_diameter / 2.0;
  let mut swept = Region::new(Vec::new())?;
  for contour in contours {
    let c_region = Region::new(vec![contour.clone()])?
      .normalize(tolerance)?
      .region;
    let grown = match c_region.offset(-radius, tolerance) {
      Ok(o) => o.region,
      Err(err) if is_clearance_exhausted(&err) => continue,
      Err(err) => return Err(err),
    };
    let band = match c_region.offset(radius, tolerance) {
      Ok(inner) => match combine(&grown, &inner.region, BooleanOp::Difference, tolerance)? {
        Combined::Empty => grown,
        Combined::Region { region, .. } => region,
      },
      Err(err) if is_clearance_exhausted(&err) => grown,
      Err(err) => return Err(err),
    };
    swept = match combine(&swept, &band, BooleanOp::Union, tolerance)? {
      Combined::Empty => Region::new(Vec::new())?,
      Combined::Region { region, .. } => region,
    };
  }
  Ok(swept)
}

/// Remaining non-copper region after a coarse tool pass (E4.5 rest machining).
///
/// Subtracts the swept band of `coarse_contours` (diameter `coarse_diameter`) from `envelope`.
/// The result is the region a finer tool should clear, avoiding redundant recuts.
pub fn ncc_rest_region(
  envelope: &Region,
  coarse_contours: &[Contour],
  coarse_diameter: f64,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  let swept = swept_band_region(coarse_contours, coarse_diameter, tolerance)?;
  subtract_region(envelope, &swept, tolerance)
}

/// Fill a non-copper envelope with parallel scanlines (E4.6, Lines method).
///
/// Lines are spaced by `tool_diameter * (1.0 - overlap)` and clipped to the envelope via
/// `Region::raster_spans`. Each span becomes an open 2-point contour.
pub fn ncc_fill_lines(
  envelope: &Region,
  tool_diameter: f64,
  overlap: f64,
  tolerance: TolerancePolicy,
) -> Result<NccFill, GeomError> {
  if !tool_diameter.is_finite() || tool_diameter <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear fill needs a positive, finite tool diameter",
    });
  }
  if !overlap.is_finite() || !(0.0..1.0).contains(&overlap) {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear fill overlap must be a finite number in [0, 1)",
    });
  }
  if envelope.boundaries.is_empty() {
    return Ok(NccFill {
      contours: Vec::new(),
      flattened: false,
      degraded: None,
    });
  }
  let Some(bounds) = region_bounds(envelope) else {
    return Ok(NccFill {
      contours: Vec::new(),
      flattened: false,
      degraded: None,
    });
  };
  let stepover = tool_diameter * (1.0 - overlap);
  let inset = tool_diameter / 2.0;
  let y_start = bounds.min.y + inset;
  let y_end = bounds.max.y - inset;
  let mut contours = Vec::new();
  let mut y = y_start;
  let mut row = 0usize;
  while y <= y_end + tolerance.epsilon {
    if let Some(spans) = envelope.raster_spans(y, tolerance) {
      let iter: Box<dyn Iterator<Item = (f64, f64)>> = if row % 2 == 0 {
        Box::new(spans.into_iter())
      } else {
        Box::new(spans.into_iter().rev())
      };
      for (left, right) in iter {
        let l = left + inset;
        let r = right - inset;
        if r - l <= tolerance.epsilon {
          continue;
        }
        let (p1, p2) = if row % 2 == 0 {
          (Point2::new(l, y), Point2::new(r, y))
        } else {
          (Point2::new(r, y), Point2::new(l, y))
        };
        if let Ok(c) = Contour::from_points(&[p1, p2], false) {
          contours.push(c);
        }
      }
    }
    y += stepover;
    row += 1;
  }
  Ok(NccFill {
    contours,
    flattened: false,
    degraded: None,
  })
}

/// Fill a non-copper envelope with seed (expanding circles from a seed point) (E4.6).
///
/// Starts from a representative point inside the envelope and grows circular offsets by
/// `tool_diameter * (1.0 - overlap)`, intersecting each ring with the envelope.
pub fn ncc_fill_seed(
  envelope: &Region,
  tool_diameter: f64,
  overlap: f64,
  tolerance: TolerancePolicy,
) -> Result<NccFill, GeomError> {
  if !tool_diameter.is_finite() || tool_diameter <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear fill needs a positive, finite tool diameter",
    });
  }
  if !overlap.is_finite() || !(0.0..1.0).contains(&overlap) {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear fill overlap must be a finite number in [0, 1)",
    });
  }
  if envelope.boundaries.is_empty() {
    return Ok(NccFill {
      contours: Vec::new(),
      flattened: false,
      degraded: None,
    });
  }

  let Some(seed) = find_seed_point(envelope, tolerance) else {
    return Ok(NccFill {
      contours: Vec::new(),
      flattened: false,
      degraded: None,
    });
  };
  let Some(bounds) = region_bounds(envelope) else {
    return Ok(NccFill {
      contours: Vec::new(),
      flattened: false,
      degraded: None,
    });
  };
  let max_r = ((bounds.max.x - bounds.min.x).powi(2) + (bounds.max.y - bounds.min.y).powi(2))
    .sqrt()
    + tool_diameter;
  let stepover = tool_diameter * (1.0 - overlap);
  let mut radius = tool_diameter / 2.0;
  let mut contours = Vec::new();
  let mut flattened = false;

  while radius <= max_r {
    let circle = match cam_geom::primitive::circle(seed, radius) {
      Ok(c) => c,
      Err(_) => {
        radius += stepover;
        continue;
      }
    };
    let circle_region =
      match Region::new(vec![circle]).and_then(|r| r.normalize(tolerance).map(|n| n.region)) {
        Ok(r) => r,
        Err(_) => {
          radius += stepover;
          continue;
        }
      };
    match combine(&circle_region, envelope, BooleanOp::Intersection, tolerance)? {
      Combined::Empty => {}
      Combined::Region {
        region,
        flattened: f,
        ..
      } => {
        flattened |= f;
        contours.extend(region.boundaries);
      }
    }
    radius += stepover;
  }

  Ok(NccFill {
    contours,
    flattened,
    degraded: None,
  })
}

fn region_bounds(region: &Region) -> Option<Bounds> {
  let mut iter = region.boundaries.iter();
  let first = iter.next()?;
  let mut b = first.bounds();
  for boundary in iter {
    let bb = boundary.bounds();
    b.min.x = b.min.x.min(bb.min.x);
    b.min.y = b.min.y.min(bb.min.y);
    b.max.x = b.max.x.max(bb.max.x);
    b.max.y = b.max.y.max(bb.max.y);
  }
  Some(b)
}
fn find_seed_point(envelope: &Region, tolerance: TolerancePolicy) -> Option<Point2> {
  let bounds = region_bounds(envelope)?;
  let cx = (bounds.min.x + bounds.max.x) * 0.5;
  let cy = (bounds.min.y + bounds.max.y) * 0.5;
  let center = Point2::new(cx, cy);
  if envelope.contains(center, tolerance) {
    return Some(center);
  }
  // Try representative points from boundary vertices nudged inward.
  for b in &envelope.boundaries {
    let verts: Vec<_> = b.vertices().iter().map(|v| v.point).collect();
    if verts.is_empty() {
      continue;
    }
    let mx = verts.iter().map(|p| p.x).sum::<f64>() / verts.len() as f64;
    let my = verts.iter().map(|p| p.y).sum::<f64>() / verts.len() as f64;
    for (px, py) in [(mx, my)].into_iter().chain(
      verts
        .iter()
        .take(20)
        .map(|v| (v.x * 0.8 + mx * 0.2, v.y * 0.8 + my * 0.2)),
    ) {
      let p = Point2::new(px, py);
      if envelope.contains(p, tolerance) {
        return Some(p);
      }
    }
  }
  None
}

/// Rejoin the fragments a keep-out clip leaves into long paths.
///
/// A ring fill assembled as a region and differenced against a keep-out comes back as thousands
/// of small closed cells: the material is right, but every cell is cut on its own, so the program
/// plunges once per cell. The cells tile the same bands, and a cell is within a stepover of the
/// cells of the neighbouring band, so the tool can stay down and walk from one into the next.
///
/// This function builds that walk. Fragments are visited in input order, and each one attaches to
/// the nearest point of an earlier fragment when that point is within `max_gap` and the straight
/// bridge stays inside `limit` and outside `keep_out`. Further bounded passes let a surviving root
/// attach its whole tree to a fragment of another tree, so a pair whose order hid its closest
/// bridge in the first pass still merges without creating a cycle. A final pass over the surviving
/// roots tries a bounded two-segment detour around a small keep-out island when no straight bridge
/// clears. The attachment is a splice, not an endpoint merge: the tool bridges out, cuts the whole
/// fragment in the fragment's own orientation, and bridges back, so every fragment is still cut
/// exactly as it was and only the bridges are new. Because a fragment can be entered at any of its
/// points, one path absorbs every fragment that reaches it, which is what turns a lattice of cells
/// into a handful of continuous cuts.
///
/// The result is one closed contour per group of fragments. It is deterministic: candidates are
/// ordered by distance, then fragment, then segment index, never by hash order.
///
/// # Errors
///
/// Returns an error when `max_gap` is not positive and finite, or when a joined path cannot be
/// stored as a contour.
pub fn join_clear_paths(
  contours: &[Contour],
  keep_out: &Region,
  limit: &Region,
  max_gap: f64,
  tolerance: TolerancePolicy,
) -> Result<Vec<Contour>, GeomError> {
  if !max_gap.is_finite() || max_gap <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a path join needs a positive, finite bridge length",
    });
  }
  if contours.len() < 2 {
    return Ok(contours.to_vec());
  }
  let bridge_index = BridgeIndex::new(keep_out, limit);
  let loops: Vec<Vec<Segment>> = contours.iter().map(Contour::segments).collect();
  if loops.iter().any(|segments| segments.is_empty()) {
    // A fragment with no segment has nothing to cut and nothing to attach to; joining the rest
    // would reorder it for no gain, so the input is returned as it is.
    return Ok(contours.to_vec());
  }

  // The search grid: a cell is at least a millimetre, so the 3x3 cells around a query cover
  // `max_gap` in every direction and a short bridge only looks at its own neighbourhood.
  let cell = max_gap.max(1.0);
  let reach = (max_gap / cell).ceil() as i64;
  let mut index: BTreeMap<(i64, i64), Vec<(usize, usize)>> = BTreeMap::new();

  // The attachment of every fragment to an earlier one, or `None` when it starts a path.
  let mut parents: Vec<Option<JoinEdge>> = vec![None; loops.len()];
  for (loop_index, segments) in loops.iter().enumerate() {
    parents[loop_index] = find_best_attachment(
      loop_index,
      segments,
      &index,
      &loops,
      max_gap,
      cell,
      reach,
      tolerance,
      &bridge_index,
      |_| true,
      false,
    );
    // A fragment joins the index only after it has looked at the earlier ones: an attachment is
    // a tree edge to a fragment already in the walk, never a cycle between two new ones.
    index_fragments(loop_index, segments, cell, &mut index);
  }

  // Pass 1 only sees earlier fragments, so two neighbours that arrive in the wrong order miss
  // their closest bridge. Each further pass lets a surviving root attach its whole tree to a
  // fragment of a different tree, merging two paths without ever creating a cycle. Bounded at
  // five passes, and a pass that joins nothing ends the loop.
  let mut full_index: BTreeMap<(i64, i64), Vec<(usize, usize)>> = BTreeMap::new();
  for (loop_index, segments) in loops.iter().enumerate() {
    index_fragments(loop_index, segments, cell, &mut full_index);
  }
  for _ in 1..5 {
    let mut joined = 0usize;
    for root in 0..loops.len() {
      if parents[root].is_some() {
        continue;
      }
      let Some(edge) = find_best_attachment(
        root,
        &loops[root],
        &full_index,
        &loops,
        max_gap,
        cell,
        reach,
        tolerance,
        &bridge_index,
        |other| component_root(other, &parents) != root,
        false,
      ) else {
        continue;
      };
      parents[root] = Some(edge);
      joined += 1;
    }
    if joined == 0 {
      break;
    }
  }

  // Only the surviving roots need the more expensive routed detour around a small keep-out island.
  // The full index is already in place, so one pass over the roots merges every tree a detour
  // reaches without ever creating a cycle.
  for root in 0..loops.len() {
    if parents[root].is_some() {
      continue;
    }
    if let Some(edge) = find_best_attachment(
      root,
      &loops[root],
      &full_index,
      &loops,
      max_gap,
      cell,
      reach,
      tolerance,
      &bridge_index,
      |other| component_root(other, &parents) != root,
      true,
    ) {
      parents[root] = Some(edge);
    }
  }

  let mut children: Vec<Vec<JoinEdge>> = vec![Vec::new(); loops.len()];
  for edge in parents.iter().flatten() {
    children[edge.parent].push(edge.clone());
  }

  let mut joined = Vec::new();
  for loop_index in 0..loops.len() {
    if parents[loop_index].is_some() {
      continue;
    }
    let walk = assemble_joined_path(loop_index, &loops, &children, tolerance)?;
    joined.push(Contour::from_segments(&walk, true)?);
  }
  Ok(joined)
}

/// The nearest eligible fragment to attach `loop_index` to, checking bridges in distance order.
#[allow(clippy::too_many_arguments)]
fn find_best_attachment(
  loop_index: usize,
  segments: &[Segment],
  index: &BTreeMap<(i64, i64), Vec<(usize, usize)>>,
  loops: &[Vec<Segment>],
  max_gap: f64,
  cell: f64,
  reach: i64,
  tolerance: TolerancePolicy,
  bridge_index: &BridgeIndex<'_>,
  eligible: impl Fn(usize) -> bool,
  try_routed: bool,
) -> Option<JoinEdge> {
  let mut best: Option<(f64, JoinEdge)> = None;
  for (vertex_index, segment) in segments.iter().enumerate() {
    let vertex = segment.start_point();
    let mut candidates: BTreeMap<(usize, usize), (f64, Point2)> = BTreeMap::new();
    let (cx, cy) = grid_cell(vertex, cell);
    for gx in cx - reach..=cx + reach {
      for gy in cy - reach..=cy + reach {
        for &(other, other_segment) in index.get(&(gx, gy)).map(Vec::as_slice).unwrap_or(&[]) {
          if other == loop_index || !eligible(other) {
            continue;
          }
          let candidate = loops[other][other_segment];
          if !candidate
            .bounds()
            .expand(max_gap)
            .contains(vertex, tolerance)
          {
            continue;
          }
          let nearest = candidate.nearest_point(vertex);
          if nearest.distance > max_gap {
            continue;
          }
          let slot = candidates
            .entry((other, other_segment))
            .or_insert((f64::INFINITY, nearest.point));
          if nearest.distance < slot.0 {
            *slot = (nearest.distance, nearest.point);
          }
        }
      }
    }
    let mut ordered: Vec<(f64, usize, usize, Point2)> = candidates
      .into_iter()
      .map(|((other, other_segment), (distance, point))| (distance, other, other_segment, point))
      .collect();
    ordered.sort_by(|a, b| {
      a.0
        .partial_cmp(&b.0)
        .unwrap_or(std::cmp::Ordering::Equal)
        .then(a.1.cmp(&b.1))
        .then(a.2.cmp(&b.2))
    });
    for (distance, other, other_segment, point) in ordered {
      if best.as_ref().is_some_and(|(bound, _)| distance >= *bound) {
        break;
      }
      let waypoint = if try_routed {
        bridge_waypoint(vertex, point, bridge_index, max_gap, tolerance)
      } else if bridge_clears(vertex, point, bridge_index, tolerance) {
        Some(None)
      } else {
        None
      };
      let Some(waypoint) = waypoint else {
        continue;
      };
      best = Some((
        distance,
        JoinEdge {
          child: loop_index,
          child_vertex: vertex_index,
          parent: other,
          parent_segment: other_segment,
          parent_point: point,
          waypoint,
        },
      ));
      break;
    }
  }
  best.map(|(_, edge)| edge)
}

/// Put every segment of `loop_index` in the grid cells its bounds touch.
fn index_fragments(
  loop_index: usize,
  segments: &[Segment],
  cell: f64,
  index: &mut BTreeMap<(i64, i64), Vec<(usize, usize)>>,
) {
  for (segment_index, segment) in segments.iter().enumerate() {
    let bounds = segment.bounds();
    for gx in (bounds.min.x / cell).floor() as i64..=(bounds.max.x / cell).floor() as i64 {
      for gy in (bounds.min.y / cell).floor() as i64..=(bounds.max.y / cell).floor() as i64 {
        index
          .entry((gx, gy))
          .or_default()
          .push((loop_index, segment_index));
      }
    }
  }
}

/// The root of the tree `fragment` currently belongs to in `parents`.
fn component_root(mut fragment: usize, parents: &[Option<JoinEdge>]) -> usize {
  for _ in 0..=parents.len() {
    match parents[fragment] {
      Some(ref edge) => fragment = edge.parent,
      None => return fragment,
    }
  }
  fragment
}

/// One fragment attached to an earlier one at a pair of nearest points.
#[derive(Clone, Debug)]
struct JoinEdge {
  /// The fragment being attached.
  child: usize,
  /// The vertex of `child` the walk enters at.
  child_vertex: usize,
  /// The fragment it attaches to.
  parent: usize,
  /// The segment of `parent` holding the attachment point.
  parent_segment: usize,
  /// The attachment point on that segment.
  parent_point: Point2,
  /// A clear waypoint when the straight bridge was blocked by a small keep-out island.
  waypoint: Option<Point2>,
}

/// One fragment being walked, with the attachment points that fall on it.
struct WalkFrame {
  /// The fragment being walked.
  loop_index: usize,
  /// Attachment points along the fragment, sorted: a parameter is `segment index + fraction`,
  /// and a point carries the child leaving from it.
  points: Vec<(f64, Option<usize>)>,
  /// Index in `points` the walk entered at.
  start: usize,
  /// Attachment points consumed so far, counted from `start`.
  current: usize,
  /// The bridge back to the parent point, once this frame is finished, when it was entered as a
  /// child: the walk cuts the fragment and returns to where it left the parent. The optional
  /// point is the waypoint of a routed bridge.
  return_bridge: Option<(Point2, Option<Point2>, Point2)>,
}

/// Walk a fragment and every fragment attached below it into one closed segment list.
fn assemble_joined_path(
  root: usize,
  loops: &[Vec<Segment>],
  children: &[Vec<JoinEdge>],
  tolerance: TolerancePolicy,
) -> Result<Vec<Segment>, GeomError> {
  let mut out = Vec::new();
  let mut stack = vec![walk_frame(root, 0.0, None, loops, children)];
  while !stack.is_empty() {
    let top = stack.len() - 1;
    let count = stack[top].points.len();
    if stack[top].current == count {
      let frame = stack.pop().expect("the frame is on top");
      if let Some((from, waypoint, to)) = frame.return_bridge {
        push_bridge(&mut out, from, waypoint, to, tolerance);
      }
      continue;
    }
    let from = stack[top].points[(stack[top].start + stack[top].current) % count].0;
    let to = stack[top].points[(stack[top].start + stack[top].current + 1) % count].0;
    if from != to || count == 1 {
      out.extend(arc_between(&loops[stack[top].loop_index], from, to)?);
    }
    stack[top].current += 1;
    let child = stack[top].points[(stack[top].start + stack[top].current) % count].1;
    if let Some(child_index) = child {
      let loop_index = stack[top].loop_index;
      let edge = children[loop_index][child_index].clone();
      let parent_point = edge.parent_point;
      let child_point = loops[edge.child][edge.child_vertex].start_point();
      push_bridge(&mut out, parent_point, edge.waypoint, child_point, tolerance);
      let entry = edge.child_vertex as f64;
      stack.push(walk_frame(
        edge.child,
        entry,
        Some((child_point, edge.waypoint, parent_point)),
        loops,
        children,
      ));
    }
  }
  // A slice can land so close to a segment end that its endpoints round to the same point. The
  // contour model refuses two consecutive vertices at one point, and such a segment cuts nothing,
  // so it is dropped; its neighbour then ends where the next one starts, because the walk is
  // contiguous.
  let mut path: Vec<Segment> = Vec::with_capacity(out.len());
  for segment in out {
    if let Some(last) = path.last() {
      if last.start_point().distance_to(segment.start_point()) == 0.0 {
        path.pop();
      }
    }
    path.push(segment);
  }
  if path.len() > 1 {
    let first = path[0].start_point();
    let last = path[path.len() - 1].start_point();
    if first.distance_to(last) == 0.0 {
      path.pop();
    }
  }
  Ok(coalesce(path, tolerance))
}

/// The frame for one fragment: the entry point plus every attachment point of its children, sorted
/// along the fragment.
fn walk_frame(
  loop_index: usize,
  entry: f64,
  return_bridge: Option<(Point2, Option<Point2>, Point2)>,
  loops: &[Vec<Segment>],
  children: &[Vec<JoinEdge>],
) -> WalkFrame {
  let mut points: Vec<(f64, Option<usize>)> = vec![(entry, None)];
  for (position, edge) in children[loop_index].iter().enumerate() {
    let segment = loops[loop_index][edge.parent_segment];
    let parameter = wrap_parameter(
      edge.parent_segment as f64 + segment_fraction(segment, edge.parent_point),
      loops[loop_index].len(),
    );
    points.push((parameter, Some(position)));
  }
  points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
  let start = points
    .iter()
    .position(|(parameter, _)| *parameter == entry)
    .expect("the entry point is in the list");
  WalkFrame {
    loop_index,
    points,
    start,
    current: 0,
    return_bridge,
  }
}

/// Merge neighbouring segments that are really one curve cut in two.
///
/// The walk stops and starts on segments, so one arc of the fill can leave as two pieces with a
/// point between them. They are the same curve, and cutting them as two moves is a plunge-free but
/// pointless stop; merging keeps the path and its length identical with fewer moves.
fn coalesce(segments: Vec<Segment>, tolerance: TolerancePolicy) -> Vec<Segment> {
  let mut out: Vec<Segment> = Vec::with_capacity(segments.len());
  for segment in segments {
    if let Some(last) = out.last_mut() {
      if let Some(merged) = merge_segments(*last, segment, tolerance) {
        *last = merged;
        continue;
      }
    }
    out.push(segment);
  }
  out
}

/// One segment covering both, when they continue the same line or the same arc.
fn merge_segments(first: Segment, second: Segment, tolerance: TolerancePolicy) -> Option<Segment> {
  match (first, second) {
    (Segment::Line(a), Segment::Line(b)) => {
      if !a.end.is_near(b.start, tolerance) {
        return None;
      }
      let span = a.end - a.start;
      let next = b.end - b.start;
      let cross = span.cross(next);
      if cross.abs() > tolerance.epsilon * (span.length() + next.length()) || span.dot(next) <= 0.0 {
        return None;
      }
      Some(Segment::Line(LineSeg::new(a.start, b.end)))
    }
    (Segment::Arc(a), Segment::Arc(b)) => {
      if !a.center().is_near(b.center(), tolerance)
        || (a.radius() - b.radius()).abs() > tolerance.epsilon
        || !a.end_point().is_near(b.start_point(), tolerance)
        || a.sweep().signum() != b.sweep().signum()
      {
        return None;
      }
      Arc::new(a.center(), a.radius(), a.start_angle(), a.sweep() + b.sweep())
        .ok()
        .map(Segment::Arc)
    }
    _ => None,
  }
}

/// A loop parameter with a whole-segment fraction folded into the next segment.
///
/// A parameter is `segment index + fraction`; at fraction 1 the point is the next segment's
/// start, and leaving it as `index + 1` can name one past the last segment. Folding keeps every
/// parameter a real index in `0..count`.
fn wrap_parameter(parameter: f64, count: usize) -> f64 {
  let index = parameter.floor();
  let fraction = parameter - index;
  if fraction >= 1.0 - 1.0e-12 {
    ((index as usize + 1) % count) as f64
  } else if fraction <= 1.0e-12 {
    (index as usize % count) as f64
  } else {
    (index as usize % count) as f64 + fraction
  }
}

/// The grid cell a point falls in.
fn grid_cell(point: Point2, cell: f64) -> (i64, i64) {
  (
    (point.x / cell).floor() as i64,
    (point.y / cell).floor() as i64,
  )
}

/// Push a straight or two-segment routed bridge from `from` to `to` into `out`.
fn push_bridge(
  out: &mut Vec<Segment>,
  from: Point2,
  waypoint: Option<Point2>,
  to: Point2,
  tolerance: TolerancePolicy,
) {
  if from.is_near(to, tolerance) {
    return;
  }
  match waypoint {
    Some(w) => {
      out.push(Segment::Line(LineSeg::new(from, w)));
      out.push(Segment::Line(LineSeg::new(w, to)));
    }
    None => out.push(Segment::Line(LineSeg::new(from, to))),
  }
}

/// A clear bridge from `from` to `to`: `None` when rejected, `Some(None)` for a straight bridge,
/// `Some(Some(waypoint))` for a two-segment detour around a small keep-out island.
///
/// The straight bridge wins whenever it clears. Otherwise a waypoint offset perpendicular to the
/// bridge at its midpoint is tried on both sides, in increasing offset steps of a quarter of
/// `max_gap` (one tool diameter at the app's four-diameter gap), with the total routed length
/// capped at twice `max_gap`. Both halves must clear the limit and the keep-out.
fn bridge_waypoint(
  from: Point2,
  to: Point2,
  index: &BridgeIndex<'_>,
  max_gap: f64,
  tolerance: TolerancePolicy,
) -> Option<Option<Point2>> {
  if bridge_clears(from, to, index, tolerance) {
    return Some(None);
  }
  let span = to - from;
  let length = span.length();
  if length <= tolerance.epsilon {
    return None;
  }
  let midpoint = from.lerp(to, 0.5);
  let normal = Vec2::new(-span.y / length, span.x / length);
  let step = max_gap / 4.0;
  let bound = 2.0 * max_gap;
  for k in 1..=4 {
    let offset = (k as f64) * step;
    for side in [1.0, -1.0] {
      let waypoint = midpoint + normal * (side * offset);
      let routed = (waypoint - from).length() + (to - waypoint).length();
      if routed > bound {
        continue;
      }
      if bridge_clears(from, waypoint, index, tolerance)
        && bridge_clears(waypoint, to, index, tolerance)
      {
        return Some(Some(waypoint));
      }
    }
  }
  None
}

/// Cached bounding boxes for the keep-out and limit boundaries and their walls.
struct BridgeIndex<'a> {
  keep_out: Vec<(Bounds, &'a Contour)>,
  limit: Vec<(Bounds, &'a Contour)>,
  walls: Vec<(Segment, Bounds)>,
}

impl<'a> BridgeIndex<'a> {
  fn new(keep_out: &'a Region, limit: &'a Region) -> Self {
    let mut keep_out_bounds = Vec::new();
    let mut limit_bounds = Vec::new();
    let mut walls = Vec::new();
    for (boundaries, is_limit) in [(&keep_out.boundaries, false), (&limit.boundaries, true)] {
      for boundary in boundaries {
        let bounds = boundary.bounds();
        if is_limit {
          limit_bounds.push((bounds, boundary));
        } else {
          keep_out_bounds.push((bounds, boundary));
        }
        for wall in boundary.segments() {
          walls.push((wall, wall.bounds()));
        }
      }
    }
    Self {
      keep_out: keep_out_bounds,
      limit: limit_bounds,
      walls,
    }
  }
}

/// Whether the straight bridge from `from` to `to` may be cut.
///
/// A bridge of no length adds nothing, so it is always allowed. Otherwise it must stay inside
/// `limit` and outside `keep_out`, and it must not cross either boundary anywhere but at its own
/// ends: an end is allowed to sit on a boundary (that is where a clipped fragment ends), a middle
/// is not.
fn bridge_clears(
  from: Point2,
  to: Point2,
  index: &BridgeIndex<'_>,
  tolerance: TolerancePolicy,
) -> bool {
  if from.is_near(to, tolerance) {
    return true;
  }
  let bridge = Segment::Line(LineSeg::new(from, to));
  let middle = from.lerp(to, 0.5);
  if !region_contains_local(&index.limit, middle, tolerance)
    || region_contains_local(&index.keep_out, middle, tolerance)
  {
    return false;
  }
  let bounds = bridge.bounds().expand(tolerance.epsilon);
  for (wall, wall_bounds) in &index.walls {
    if bounds.min.x > wall_bounds.max.x
      || wall_bounds.min.x > bounds.max.x
      || bounds.min.y > wall_bounds.max.y
      || wall_bounds.min.y > bounds.max.y
    {
      continue;
    }
    match intersect(bridge, *wall, tolerance) {
      Intersections::None => {}
      Intersections::Coincident => return false,
      other => {
        if other
          .points()
          .into_iter()
          .any(|point| !point.is_near(from, tolerance) && !point.is_near(to, tolerance))
        {
          return false;
        }
      }
    }
  }
  true
}

/// Even-odd membership with the exact distance-to-boundary rule of `Region::contains`, skipping
/// boundaries whose bounding box is farther than `tolerance.epsilon` from `point`.
fn region_contains_local(
  boundaries: &[(Bounds, &Contour)],
  point: Point2,
  tolerance: TolerancePolicy,
) -> bool {
  let margin = tolerance.epsilon;
  let mut on_boundary = false;
  let mut enclosed = 0usize;
  for (bounds, boundary) in boundaries {
    if point.x < bounds.min.x - margin
      || point.x > bounds.max.x + margin
      || point.y < bounds.min.y - margin
      || point.y > bounds.max.y + margin
    {
      continue;
    }
    match classify_with_distance(boundary, point, tolerance) {
      (Membership::OnBoundary, _) => on_boundary = true,
      (Membership::Inside, _) => enclosed += 1,
      (Membership::Outside, _) => {}
    }
  }
  !on_boundary && enclosed % 2 == 1
}

/// How far along its segment a point sits, as a fraction in `[0, 1]`.
fn segment_fraction(segment: Segment, point: Point2) -> f64 {
  match segment {
    Segment::Line(line) => {
      let span = line.end - line.start;
      let length_squared = span.length_squared();
      if length_squared <= 0.0 {
        return 0.0;
      }
      ((point - line.start).dot(span) / length_squared).clamp(0.0, 1.0)
    }
    Segment::Arc(arc) => {
      let angle = (point - arc.center()).angle();
      let mut along = angle - arc.start_angle();
      if arc.sweep() >= 0.0 {
        while along < 0.0 {
          along += TAU;
        }
        while along >= TAU {
          along -= TAU;
        }
      } else {
        while along > 0.0 {
          along -= TAU;
        }
        while along <= -TAU {
          along += TAU;
        }
      }
      (along / arc.sweep()).clamp(0.0, 1.0)
    }
  }
}

/// Split a segment at a fraction in `(0, 1)` into the part before and the part after.
fn split_segment(segment: Segment, fraction: f64) -> Result<(Segment, Segment), GeomError> {
  match segment {
    Segment::Line(line) => {
      let point = line.start.lerp(line.end, fraction);
      Ok((
        Segment::Line(LineSeg::new(line.start, point)),
        Segment::Line(LineSeg::new(point, line.end)),
      ))
    }
    Segment::Arc(arc) => {
      let angle = arc.start_angle() + arc.sweep() * fraction;
      let head = Arc::new(
        arc.center(),
        arc.radius(),
        arc.start_angle(),
        arc.sweep() * fraction,
      )?;
      let tail = Arc::new(
        arc.center(),
        arc.radius(),
        angle,
        arc.sweep() * (1.0 - fraction),
      )?;
      Ok((Segment::Arc(head), Segment::Arc(tail)))
    }
  }
}

/// The segments of a loop between two parameters, walking forward.
///
/// A parameter is `segment index + fraction`, so `from == to` on a loop of one segment is the
/// whole loop and on a longer one it is nothing.
fn arc_between(segments: &[Segment], from: f64, to: f64) -> Result<Vec<Segment>, GeomError> {
  let count = segments.len();
  let from = wrap_parameter(from, count);
  let to = wrap_parameter(to, count);
  let from_index = from.floor() as usize;
  let to_index = to.floor() as usize;
  let from_fraction = from - from_index as f64;
  let to_fraction = to - to_index as f64;
  if from_index == to_index && from_fraction < to_fraction {
    return segment_slice(segments[from_index], from_fraction, to_fraction);
  }
  let mut out = Vec::new();
  if from_fraction > 0.0 {
    out.extend(segment_slice(segments[from_index], from_fraction, 1.0)?);
  } else {
    out.push(segments[from_index]);
  }
  let mut index = (from_index + 1) % count;
  while index != to_index {
    out.push(segments[index]);
    index = (index + 1) % count;
  }
  if to_fraction > 0.0 {
    out.extend(segment_slice(segments[to_index], 0.0, to_fraction)?);
  }
  Ok(out)
}

/// The part of a segment between two fractions, empty when they meet.
fn segment_slice(segment: Segment, from: f64, to: f64) -> Result<Vec<Segment>, GeomError> {
  let from = from.clamp(0.0, 1.0);
  let to = to.clamp(0.0, 1.0);
  if to - from <= 1.0e-12 {
    return Ok(Vec::new());
  }
  if from <= 1.0e-12 && to >= 1.0 - 1.0e-12 {
    return Ok(vec![segment]);
  }
  let piece = if from > 0.0 {
    split_segment(segment, from)?.1
  } else {
    segment
  };
  let span = if from > 0.0 {
    (to - from) / (1.0 - from)
  } else {
    to
  };
  if span >= 1.0 - 1.0e-12 {
    Ok(vec![piece])
  } else {
    let (head, _) = split_segment(piece, span)?;
    Ok(vec![head])
  }
}

/// Convert NCC fill contours to cut moves (E4.8/T8 integration helper).
///
/// Each contour is cut at `z = -cut_depth` with rapid in, plunge, contour feed, retract to safe Z.
/// Open contours (e.g. Lines fill) are traversed start-to-end without closing.
pub fn ncc_moves(
  contours: &[Contour],
  cut_depth: f64,
  safe_z: Length,
  job: &Job,
) -> Result<Vec<Move>, GeomError> {
  if !cut_depth.is_finite() || cut_depth <= 0.0 {
    return Err(GeomError::EditRefused {
      reason: "a non-copper clear cut depth must be a positive, finite number",
    });
  }
  // The document's clearance: every approach rapid and retract sits here (O16, S1).
  let z = -cut_depth;
  let mut moves = Vec::new();
  for contour in contours {
    let segments = contour.segments();
    let Some(first) = segments.first() else {
      continue;
    };
    let start = first.start_point();
    let start_m = crate::shared::machine_point(job, start);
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
      crate::shared::push_horizontal(&mut moves, job, *segment, segment.start_point(), to, z);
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
  Ok(moves)
}
