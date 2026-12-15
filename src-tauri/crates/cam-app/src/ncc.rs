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
use cam_model::{Document, FillMethod, LayerRole, NonCopperClearParams, Toolpath};
use cam_move::Move;
use cam_units::Length;

/// The filled non-copper area and the motion that clears it.
#[derive(Clone, Debug)]
pub struct ClearedNonCopper {
  /// The fill contours the cleared area resolved to, after the copper was held out.
  pub contours: Vec<Contour>,
  /// The moves that follow those contours at the requested depth.
  pub moves: Vec<Move>,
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

  let raw_fill = match params.method {
    FillMethod::Standard => {
      cam_ops::ncc_fill_rings(&clearing_limit, diameter, params.overlap, tolerance)
    }
    FillMethod::Seed => {
      cam_ops::ncc_fill_seed(&clearing_limit, diameter, params.overlap, tolerance)
    }
    FillMethod::Lines => {
      cam_ops::ncc_fill_lines(&clearing_limit, diameter, params.overlap, tolerance)
    }
  }
  .map_err(fail)?;

  let fill_region = normalize(
    Region::new(raw_fill.contours).map_err(fail)?,
    tolerance,
  )
  .map_err(fail)?;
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
  let clipped_region = if clip_keepout.boundaries.is_empty() {
    fill_region
  } else {
    match boolean::combine(&fill_region, &clip_keepout, boolean::BooleanOp::Difference, tolerance)
      .map_err(fail)?
    {
      boolean::Combined::Empty => Region::new(Vec::new()).map_err(fail)?,
      boolean::Combined::Region { region, .. } => region,
    }
  };

  let moves = cam_ops::ncc_moves(
    &clipped_region.boundaries,
    params.cut_depth.mm(),
    document.setup.safe_z,
    &document.board,
  )
    .map_err(fail)?;

  Ok(ClearedNonCopper {
    contours: clipped_region.boundaries,
    moves,
  })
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
  let stroke_area: f64 = outline
    .boundaries
    .iter()
    .map(|b| b.signed_area().abs())
    .sum::<f64>();
  // If stroke material is much smaller than the outer filled area, it's a stroked outline.
  let filled_area = outline.boundaries[outer_idx].signed_area().abs();
  if stroke_area >= filled_area * 0.8 {
    return Ok(outline.clone());
  }
  match boolean::combine(&outer_filled, outline, boolean::BooleanOp::Difference, tolerance)? {
    boolean::Combined::Empty => Ok(outline.clone()),
    boolean::Combined::Region { region, .. } => Ok(region),
  }
}
