//! Non-copper clearing: derive the region to clear, fill it, and turn the fill into motion.
//!
//! `cam-ops` clears a *region* — it fills the area it is handed and keeps it off a keep-out region —
//! and the document records something else: the copper a clearing toolpath protects, and the
//! outline that bounds the board. The region to clear is therefore a derivation, and this module is
//! the one place it lives. [`crate::generate`] and `cam-cli ncc` both call [`clear_non_copper`], so
//! the rules below are the single meaning of "clear the non-copper":
//!
//! * The boundary is the outline layer's contours turned into the board interior
//!   ([`outline_region_to_board`]); a clearing toolpath that cites no outline contour falls back to
//!   the board rectangle.
//! * A cited contour on an [`cam_model::LayerRole::Outline`] layer is boundary; every other cited
//!   contour is copper to protect. That split is by layer role, not by the order the toolpath lists
//!   them in.
//! * `margin` insets the boundary, so the clearing stays `margin` millimetres inside the board.
//! * `copper_offset` shrinks the protected copper before it is held out, and `None` means the
//!   clearing touches the copper. The keep-out is the protected copper shrunk by the tool radius
//!   too, so the tool reaches the copper without cutting into it.
//!
//! The tool diameter is an argument, not a parameter: the generator takes it from the tool the
//! toolpath is bound to, and the CLI from its `--diameter` flag.

use cam_geom::{boolean, region::Region, Contour, GeomError, Point2, TolerancePolicy};
use cam_model::{
  Document, FillMethod, LayerRole, MillingDirection, NonCopperClearParams, Toolpath,
};
use cam_move::Move;
use cam_units::Length;

/// The filled non-copper area and the motion that clears it.
#[derive(Clone, Debug)]
pub struct ClearedNonCopper {
  /// The fill contours the cleared area resolved to, after the copper was held out.
  ///
  /// One boundary per cell of the fill lattice: this is the exact cut geometry, and it is what a
  /// rest pass measures its swept band against. `paths` is the same cut joined into long paths.
  pub contours: Vec<Contour>,
  /// The same cut as continuous paths: the fragments joined wherever the tool can stay down.
  ///
  /// Every fragment is still cut, in its own orientation; the join only adds the short bridges
  /// between them, so a path is what a program plunges for, and the report counts these.
  pub paths: Vec<Contour>,
  /// The moves that follow those contours at the requested depth.
  pub moves: Vec<Move>,
  /// Why the fill is a partial clear, when an offset retry could not resolve a pinch.
  ///
  /// `None` means the fill reached the end of the material. `Some(reason)` means the tool should
  /// still cut material the fill left behind, so a caller must not report the clear as complete.
  pub degraded: Option<String>,
}

/// One clearing pass already cut on the layer: the paths its tool followed and that tool's
/// diameter (O20, S14).
///
/// A rest pass is held to these: the region it may clear is the clearing boundary minus the band
/// each pass's tool swept. The toolpath identity and its cited entities travel with the pass so
/// the derivation can tell which passes are on the same layer as the toolpath being cleared — a
/// pass whose toolpath cites no entity in common clears a different region and holds nothing back.
#[derive(Clone, Debug)]
pub struct ClearedPass {
  /// The toolpath that cut these paths.
  pub toolpath_id: String,
  /// The entities that toolpath cited.
  pub entity_ids: Vec<String>,
  /// The sorted ids of the layers the toolpath's cited entities sit on: the layer identity a rest
  /// pass is matched on (R3-001). A shared outline alone is not: both sides cite it.
  pub layer_ids: Vec<String>,
  /// The cut paths, in document millimetres, in the order the tool followed them.
  pub contours: Vec<Contour>,
  /// The cutting tool's diameter, in millimetres.
  pub diameter: f64,
}

/// Why a non-copper clearing toolpath could not be derived.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum NccError {
  /// The toolpath cites an entity the document does not hold.
  #[error("toolpath {toolpath:?} references unknown entity {entity:?}")]
  UnknownEntity {
    /// The toolpath that cites it.
    toolpath: String,
    /// The identifier that did not resolve.
    entity: String,
  },
  /// The toolpath cites an entity that is not a contour.
  #[error("toolpath {toolpath:?} entity {entity:?} is not a contour")]
  NotAContour {
    /// The toolpath that cites it.
    toolpath: String,
    /// The identifier that resolved to another kind.
    entity: String,
  },
  /// The geometry kernel refused the derivation.
  #[error("toolpath {toolpath:?} cannot be cleared: {source}")]
  Geometry {
    /// The toolpath whose derivation failed.
    toolpath: String,
    /// The kernel's own error.
    #[source]
    source: GeomError,
  },
}

/// Derive and fill the region `toolpath` clears, then turn the fill into motion.
///
/// `diameter` is the diameter of the cutting tool, in the document's millimetres, and `tolerance` is
/// the policy every boolean and offset in the derivation compares at.
pub fn clear_non_copper(
  document: &Document,
  toolpath: &Toolpath,
  params: &NonCopperClearParams,
  diameter: Length,
  tolerance: TolerancePolicy,
  prior: &[ClearedPass],
) -> Result<ClearedNonCopper, NccError> {
  let name = || toolpath.name.clone();
  let fail = |source| NccError::Geometry {
    toolpath: name(),
    source,
  };
  let diameter = diameter.mm();

  let mut copper_contours = Vec::new();
  let mut outline_contours = Vec::new();
  for entity_id in &toolpath.entity_ids {
    let entity = document
      .entity(entity_id.as_str())
      .ok_or_else(|| NccError::UnknownEntity {
        toolpath: name(),
        entity: entity_id.clone(),
      })?;
    let contour = entity.kind.as_contour().ok_or_else(|| NccError::NotAContour {
      toolpath: name(),
      entity: entity_id.clone(),
    })?;
    // The layer a cited contour belongs to decides whether it bounds the board or is copper to
    // protect. A contour in no layer protects nothing; the authoring guard refuses such a selection,
    // so here it is treated as copper, exactly as the CLI has always treated it.
    match owning_role(document, entity_id) {
      Some(LayerRole::Outline) => outline_contours.push(contour.clone()),
      _ => copper_contours.push(contour.clone()),
    }
  }

  let boundary = if outline_contours.is_empty() {
    // No outline layer: the board rectangle is the boundary the document states.
    let width = document.board.width.mm();
    let height = document.board.height.mm();
    let rect = Contour::from_points(
      &[
        Point2::new(0.0, 0.0),
        Point2::new(width, 0.0),
        Point2::new(width, height),
        Point2::new(0.0, height),
      ],
      true,
    )
    .map_err(fail)?;
    normalize(Region::new(vec![rect]).map_err(fail)?, tolerance).map_err(fail)?
  } else {
    let outline = normalize(
      Region::new(outline_contours).map_err(fail)?,
      tolerance,
    )
    .map_err(fail)?;
    outline_region_to_board(&outline, tolerance).map_err(fail)?
  };

  let margin = params.margin.mm();
  let clearing_limit = if margin == 0.0 {
    boundary
  } else {
    boundary.offset(margin, tolerance).map_err(fail)?.region
  };

  // `None` and `Some(0)` are the same distance from the copper, so they take the same path.
  let copper_offset = params.copper_offset.map(|offset| offset.mm()).unwrap_or(0.0);
  let united_copper = cam_ops::unite_copper(&copper_contours, tolerance).map_err(fail)?;
  let keep_out = if copper_offset == 0.0 {
    united_copper
  } else {
    united_copper
      .offset(-copper_offset, tolerance)
      .map_err(fail)?
      .region
  };

  // The rest pass (O20, S14): with `rest` on, the toolpath clears only what earlier passes on its
  // layer have not swept. "On its layer" is the set of layers its cited entities sit on, compared
  // as a whole (R3-001): matching by any shared entity would let a bottom-side pass hold a
  // top-side rest back through the shared outline and omit cuts still required.
  let layer_ids = owning_layer_ids(document, &toolpath.entity_ids);
  let region_to_clear = if params.rest {
    let mut remaining = clearing_limit.clone();
    for pass in prior.iter().filter(|pass| pass.layer_ids == layer_ids) {
      remaining = cam_ops::ncc_rest_region(
        &remaining,
        &pass.contours,
        pass.diameter,
        tolerance,
      )
      .map_err(fail)?;
    }
    remaining
  } else {
    clearing_limit.clone()
  };

  let raw_fill = match params.method {
    FillMethod::Standard => {
      cam_ops::ncc_fill_rings(&region_to_clear, diameter, params.overlap, tolerance)
    }
    FillMethod::Seed => {
      cam_ops::ncc_fill_seed(&region_to_clear, diameter, params.overlap, tolerance)
    }
    FillMethod::Lines => {
      cam_ops::ncc_fill_lines(&region_to_clear, diameter, params.overlap, tolerance)
    }
  }
  .map_err(fail)?;

  let fill_region = normalize(
    Region::new(raw_fill.contours).map_err(fail)?,
    tolerance,
  )
  .map_err(fail)?;
  let degraded = raw_fill.degraded;
  // The keep-out is what the tool centre must stay out of: the protected copper shrunk by the tool
  // radius, so the tool's edge reaches the copper and no further.
  let clip_keepout = if keep_out.boundaries.is_empty() {
    keep_out
  } else {
    keep_out
      .offset(-diameter / 2.0, tolerance)
      .map_err(fail)?
      .region
  };
  let clipped_region = clipped_to_keepout(fill_region, &clip_keepout, tolerance).map_err(fail)?;

  let mut boundaries = clipped_region.boundaries;
  // The difference against the keep-out cuts every ring where it meets copper, so the fill comes
  // back as thousands of tiny cells. Rejoin them: a bridge up to four tool diameters crosses only
  // verified clear air inside the clearing limit and outside the copper keep-out, and a surviving
  // root can also take a bounded two-segment detour around a small keep-out island. One joined
  // path plunges once instead of once per cell. On the corpus top clear, four diameters cuts the
  // paths from 278 to 156, and the routed detours take it to 87 at 2903 mm cut length (2859 mm
  // without detours, 12887 moves in both cases). The join runs before the direction is applied, so
  // Conventional still reverses the whole path and the two senses stay exact mirrors of each other.
  let mut paths = cam_ops::ncc::join_clear_paths(
    &boundaries,
    &clip_keepout,
    &region_to_clear,
    diameter * 4.0,
    tolerance,
  )
  .map_err(fail)?;

  // The fill as produced is the climb sense this clearing has always emitted (O19, S12); the
  // Conventional direction reverses every fill contour relative to it, and nothing else changes.
  if params.direction == MillingDirection::Conventional {
    boundaries = boundaries
      .into_iter()
      .map(|contour| contour.reverse())
      .collect();
    paths = paths.into_iter().map(|contour| contour.reverse()).collect();
  }

  let mut moves = cam_ops::ncc_moves(
    &paths,
    params.cut_depth.mm(),
    document.setup.safe_z,
    &document.board,
  )
  .map_err(fail)?;

  // The contour parameter (O19, S13): besides the fill, one pass over the cleared boundary, held
  // to the same copper keep-out the fill is held to, so the ring follows the clearing limit with
  // the tool's edge on it and never cuts into the protected copper. A rest pass rings the region
  // it actually clears — the remainder — so the ring never enters what an earlier pass swept.
  let mut contours = boundaries;
  if params.contour {
    let ring = region_to_clear
      .offset(diameter / 2.0, tolerance)
      .map_err(fail)?
      .region;
    let ring = clipped_to_keepout(ring, &clip_keepout, tolerance).map_err(fail)?;
    if !ring.boundaries.is_empty() {
      let ring_moves = cam_ops::ncc_moves(
        &ring.boundaries,
        params.cut_depth.mm(),
        document.setup.safe_z,
        &document.board,
      )
      .map_err(fail)?;
      moves.extend(ring_moves);
      paths.extend(ring.boundaries.iter().cloned());
      contours.extend(ring.boundaries);
    }
  }

  // The connect parameter (O19, S13): drop the retract between consecutive contours. The approach
  // rapid to the next contour's start already ends at safe Z, so removing the retract turns
  // retract-plus-rapid into one rapid that lifts while it travels; no cutting move changes.
  if params.connect {
    connect_moves(&mut moves);
  }

  Ok(ClearedNonCopper {
    contours,
    paths,
    moves,
    degraded,
  })
}

/// Difference `region` against `keep_out`, keeping `region` when the keep-out holds nothing.
fn clipped_to_keepout(
  region: Region,
  keep_out: &Region,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  if keep_out.boundaries.is_empty() {
    return Ok(region);
  }
  match boolean::combine(&region, keep_out, boolean::BooleanOp::Difference, tolerance)? {
    boolean::Combined::Empty => Region::new(Vec::new()),
    boolean::Combined::Region { region, .. } => Ok(region),
  }
}

/// Remove the retract that only leads into the next contour's approach rapid (O19, S13).
///
/// `ncc_moves` ends every contour with a retract to safe Z and the next contour opens with a rapid
/// to its start at safe Z. When those two are neighbours, the rapid alone carries the lift: it
/// leaves the cutting depth and lands at the next start at clearance height, so the retract is a
/// duplicate of half of it.
fn connect_moves(moves: &mut Vec<Move>) {
  let mut index = 0;
  while index + 1 < moves.len() {
    let joins = matches!(
      (&moves[index], &moves[index + 1]),
      (Move::Retract { .. }, Move::Rapid { .. })
    );
    if joins {
      moves.remove(index);
    } else {
      index += 1;
    }
  }
}

/// The sorted ids of the layers holding `entity_ids`: the layer identity a rest pass is matched
/// on (R3-001). Entities in no layer contribute nothing.
pub fn owning_layer_ids(document: &Document, entity_ids: &[String]) -> Vec<String> {
  let mut ids: Vec<String> = document
    .layers
    .iter()
    .filter(|layer| layer.entities.iter().any(|entity| entity_ids.contains(&entity.id)))
    .map(|layer| layer.id.clone())
    .collect();
  ids.sort();
  ids
}

/// The role of the layer holding `entity_id`, if any layer holds it.
fn owning_role(document: &Document, entity_id: &str) -> Option<LayerRole> {
  document.layers.iter().find_map(|layer| {
    if layer.entities.iter().any(|entity| entity.id == *entity_id) {
      Some(layer.role)
    } else {
      None
    }
  })
}

/// Normalize a region at `tolerance`, returning the region itself.
fn normalize(region: Region, tolerance: TolerancePolicy) -> Result<Region, GeomError> {
  Ok(region.normalize(tolerance)?.region)
}

/// Convert a stroked outline region into the filled board interior.
///
/// Gerber outline layers are often drawn as strokes (thin ring). For NCC we need the board
/// interior, not the stroke band. If the outline has inner holes, return the holes filled;
/// otherwise return the outline region unchanged.
fn outline_region_to_board(
  outline: &Region,
  tolerance: TolerancePolicy,
) -> Result<Region, GeomError> {
  if outline.boundaries.len() < 2 {
    return Ok(outline.clone());
  }
  // Outermost boundary = largest absolute area.
  let mut outer_idx = 0usize;
  let mut outer_area = 0.0f64;
  for (i, b) in outline.boundaries.iter().enumerate() {
    let a = b.signed_area().abs();
    if a > outer_area {
      outer_area = a;
      outer_idx = i;
    }
  }
  let outer_filled = normalize(
    Region::new(vec![outline.boundaries[outer_idx].clone()])?,
    tolerance,
  )?;
  let outer = &outline.boundaries[outer_idx];
  // The stroke material is the region's material area: the signed areas add up, so an inner
  // hole subtracts from the outer loop instead of inflating the sum as if it were more material.
  let stroke_area: f64 = outline
    .boundaries
    .iter()
    .map(|b| b.signed_area())
    .sum::<f64>()
    .abs();
  // The width a stroke of this material would have: its area spread along the outer boundary.
  // The area ratio alone cannot tell a thin stroke ring from a filled profile with a large cutout
  // -- both leave material far below the outer area -- so the geometry decides instead.
  let band_width = stroke_area / outer.perimeter();
  // What the inner loops enclose: the outer interior less the outline material.
  let enclosed = match boolean::combine(
    &outer_filled,
    outline,
    boolean::BooleanOp::Difference,
    tolerance,
  )? {
    boolean::Combined::Empty => return Ok(outer_filled),
    boolean::Combined::Region { region, .. } => region,
  };
  // A stroke's inner loops sit one band width from the outer loop all the way round; a cutout's
  // do not, however similar their areas are. So compare every inner vertex's distance to the outer
  // boundary with that width: within a tenth of it everywhere is a stroke, and the board is what
  // the ring encloses; anything else is a filled profile, and the board is its outer interior.
  // A stroke band 0.1 mm wide is a stroke; a cutout inset a millimetre or more is not, even when
  // its offset is uniform. The corpus outline band is 0.05 to 0.11 mm, so half a millimetre is a
  // generous ceiling that still excludes any real board frame.
  const MAX_STROKE_WIDTH_MM: f64 = 0.5;
  let stroke = band_width <= MAX_STROKE_WIDTH_MM
    && enclosed
      .boundaries
      .iter()
      .flat_map(|boundary| boundary.vertices())
      .all(|vertex| {
        outer_filled
          .distance_to_boundary(vertex.point, tolerance)
          .is_some_and(|answer| {
            answer.distance >= band_width * 0.9 && answer.distance <= band_width * 1.1
          })
      });
  if stroke {
    Ok(enclosed)
  } else {
    Ok(outer_filled)
  }
}
