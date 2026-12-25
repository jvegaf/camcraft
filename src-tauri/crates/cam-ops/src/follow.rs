//! Profile (follow) machining: cut along a contour with side offset, leads and tabs.

use cam_geom::{
  winding::{classify, Membership},
  Contour, LineSeg, Point2, Segment, TolerancePolicy,
};
use cam_model::{CutoutParams, Job, MAX_MOUSE_BITE_HOLES_PER_TAB, Tab, TabKind};

use crate::params::{ProfileParams, ProfileSide};
use cam_move::{Move, Point3};
use cam_units::Length;

use crate::shared::{
  machine_point, pass_depths, piece_endpoints, push_horizontal, sub_segment, ToolSpec,
  ToolpathError,
};

/// Everything a profile pass needs.
#[derive(Clone, Copy, Debug)]
pub struct ProfileRequest<'a> {
  /// The closed geometry to cut.
  pub contour: &'a Contour,
  /// Side, allowance, depths, leads and tabs.
  pub params: &'a ProfileParams,
  /// The tool doing the cutting.
  pub tool: &'a ToolSpec,
  /// Clearance height the approach rapid and the final retract of every pass sit at: the
  /// document's `setup.safe_z` (O16, S1).
  pub safe_z: Length,
  /// Job setup, used to map document coordinates onto machine coordinates.
  pub job: &'a Job,
}

/// Everything a board cutout needs.
#[derive(Clone, Copy, Debug)]
pub struct CutoutRequest<'a> {
  /// The closed contours to cut (board outline and, when requested, interior outlines).
  pub contours: &'a [Contour],
  /// Cutout parameters as the document describes them.
  pub params: &'a CutoutParams,
  /// The tool doing the cutting.
  pub tool: &'a ToolSpec,
  /// Clearance height the approach rapids and the mouse-bite retracts sit at: the document's
  /// `setup.safe_z` (O16, S1).
  pub safe_z: Length,
  /// Job setup, used to map document coordinates onto machine coordinates.
  pub job: &'a Job,
}

/// Compute the moves for a board cutout.
///
/// Outermost contours are cut as outside profiles, offset by `params.margin`, in passes down to
/// `params.cut_depth`. Contours inside another cited contour are interior: when
/// `params.cut_interiors` is set they are cut as inside profiles so the tool stays inside the hole,
/// and otherwise they are skipped. Tabs hold the part in place on passes that would otherwise cut
/// them free. A `pass_depth` of zero cuts in a single pass.
///
/// Mouse-bite tabs cut the profile through at full depth and hold the board by drilled perforation
/// bridges along the tab span; the perforation drills themselves are returned by
/// [`mouse_bite_drills`].
pub fn cutout(request: &CutoutRequest<'_>) -> Result<Vec<Move>, ToolpathError> {
  let params = request.params;
  if params.cut_depth.mm() <= 0.0 {
    return Err(ToolpathError::InvalidDepthRange {
      cut_depth: params.cut_depth.mm(),
      start_depth: 0.0,
    });
  }
  if params.pass_depth.mm() < 0.0 {
    return Err(ToolpathError::InvalidPassDepth);
  }
  let pass_depth = if params.pass_depth.mm() <= 0.0 {
    params.cut_depth
  } else {
    params.pass_depth
  };
  let routing_tabs = if params.tab_kind == TabKind::MouseBites {
    Vec::new()
  } else {
    params.tabs.clone()
  };
  let mut profile_params = ProfileParams {
    side: ProfileSide::Outside,
    allowance: params.margin,
    pass_depth,
    start_depth: Length::ZERO,
    cut_depth: params.cut_depth,
    lead_in: Length::ZERO,
    lead_out: Length::ZERO,
    extracut_length: params.extracut_length,
    tabs: routing_tabs,
  };
  let mut moves = Vec::new();
  for (contour, side) in cutout_passes(request.contours, params.cut_interiors) {
    profile_params.side = side;
    let mut contour_moves = profile(&ProfileRequest {
      contour,
      params: &profile_params,
      tool: request.tool,
      safe_z: request.safe_z,
      job: request.job,
    })?;
    moves.append(&mut contour_moves);
  }
  Ok(moves)
}

/// Whether `inner` is enclosed by `outer`.
///
/// Uses the same winding membership as [`cam_geom::Region::contains`] (on a single boundary): a
/// nested contour has every vertex inside or touching the outer boundary, with at least one strictly
/// inside. Touching vertices are allowed so a hole sharing an edge with the outline still counts as
/// interior.
fn contour_inside(inner: &Contour, outer: &Contour) -> bool {
  let tolerance = TolerancePolicy::standard();
  let mut inside = false;
  for vertex in inner.vertices() {
    match classify(outer, vertex.point, tolerance) {
      Membership::Inside => inside = true,
      Membership::Outside => return false,
      Membership::OnBoundary => {}
    }
  }
  inside
}

/// Containment depth of each cited contour: 0 for the outermost contours, 1 for contours inside
/// one of them, and so on. Counting the enclosing contours makes the depth independent of their
/// order in the request.
fn containment_depths(contours: &[Contour]) -> Vec<usize> {
  (0..contours.len())
    .map(|index| {
      (0..contours.len())
        .filter(|&other| other != index && contour_inside(&contours[index], &contours[other]))
        .count()
    })
    .collect()
}

/// The contours a cutout cuts, paired with the side each one is offset to.
///
/// Outermost contours are cut on the outside; interior contours are cut on the inside so the tool
/// stays inside the hole, and are left out unless `cut_interiors` asks for them.
fn cutout_passes(contours: &[Contour], cut_interiors: bool) -> Vec<(&Contour, ProfileSide)> {
  containment_depths(contours)
    .into_iter()
    .zip(contours)
    .filter(|(depth, _)| *depth == 0 || cut_interiors)
    .map(|(depth, contour)| {
      (
        contour,
        if depth == 0 {
          ProfileSide::Outside
        } else {
          ProfileSide::Inside
        },
      )
    })
    .collect()
}

/// Compute the drilling moves for mouse-bite tab perforations.
///
/// Returns no moves when `tab_kind` is not [`TabKind::MouseBites`] or when there are no tabs. Holes
/// are placed along the offset cut path at each tab span so that bridges between holes hold the
/// board while the outline is cut through. The hole diameter and pitch are the document's
/// (`CutoutParams::mouse_bite_diameter` / `mouse_bite_pitch`), which default to the 0.8 mm holes
/// on a 1.6 mm pitch the geometry used before the fields existed.
pub fn mouse_bite_drills(request: &CutoutRequest<'_>) -> Result<Vec<Move>, ToolpathError> {
  let params = request.params;
  if params.tab_kind != TabKind::MouseBites || params.tabs.is_empty() {
    return Ok(Vec::new());
  }
  if params.cut_depth.mm() <= 0.0 {
    return Err(ToolpathError::InvalidDepthRange {
      cut_depth: params.cut_depth.mm(),
      start_depth: 0.0,
    });
  }
  let diameter = params.mouse_bite_diameter.mm();
  let pitch = params.mouse_bite_pitch.mm();
  if !diameter.is_finite() || diameter <= 0.0 || !pitch.is_finite() || pitch <= 0.0 {
    return Err(ToolpathError::InvalidMouseBite { diameter, pitch });
  }
  // The document's clearance: the perforation rapids and retracts sit here.
  let safe_z = request.safe_z;
  let mut moves = Vec::new();
  for (contour, side) in cutout_passes(request.contours, params.cut_interiors) {
    let cut = offset_cut(contour, side, params.margin, request.tool)?;
    let centres = mouse_bite_centres(&cut, &params.tabs, diameter, pitch)?;
    for centre in centres {
      let at = machine_point(request.job, centre);
      moves.push(Move::Rapid {
        to: Point3 {
          x: Length::from_mm(at.x),
          y: Length::from_mm(at.y),
          z: safe_z,
        },
      });
      // Rapid down to working clearance above the stock top, then feed only through the material
      // at the slow plunge rate; never climb above the document's clearance.
      let clearance_z = Length::from_mm(crate::shared::PLUNGE_CLEARANCE_MM.min(safe_z.mm()));
      moves.push(Move::Rapid {
        to: Point3 {
          x: Length::from_mm(at.x),
          y: Length::from_mm(at.y),
          z: clearance_z,
        },
      });
      moves.push(Move::Feed {
        to: Point3 {
          x: Length::from_mm(at.x),
          y: Length::from_mm(at.y),
          z: Length::from_mm(-params.cut_depth.mm()),
        },
      });
      moves.push(Move::Retract {
        to: Point3 {
          x: Length::from_mm(at.x),
          y: Length::from_mm(at.y),
          z: safe_z,
        },
      });
    }
  }
  Ok(moves)
}

/// The offset cut contour for a profile/cutout side and allowance.
fn offset_cut(
  contour: &Contour,
  side: ProfileSide,
  allowance: Length,
  tool: &ToolSpec,
) -> Result<Contour, ToolpathError> {
  let lateral = lateral_offset_profile(side, allowance, tool);
  if lateral.mm() == 0.0 {
    return Ok(contour.clone());
  }
  Ok(
    cam_geom::offset::offset_contour(
      contour,
      lateral.mm(),
      &cam_geom::offset::OffsetOptions::standard(),
    )
    .map_err(|error| offset_collapsed(error, allowance, tool))?
    .contour,
  )
}

fn lateral_offset_profile(side: ProfileSide, allowance: Length, tool: &ToolSpec) -> Length {
  let radius = tool.diameter.mm() / 2.0;
  match side {
    ProfileSide::On => Length::ZERO,
    ProfileSide::Outside => Length::from_mm(radius + allowance.mm()),
    ProfileSide::Inside => Length::from_mm(-(radius + allowance.mm())),
  }
}

/// Name the tool radius and margin behind a collapsed offset, so a refusal points at the margin
/// that starved the feature rather than blaming the tool alone.
fn offset_collapsed(
  error: impl std::fmt::Display,
  allowance: Length,
  tool: &ToolSpec,
) -> ToolpathError {
  ToolpathError::OffsetCollapsed {
    reason: format!(
      "{error} (offset by tool radius + margin: margin {} mm, tool Ø{} mm)",
      allowance.mm(),
      tool.diameter.mm()
    ),
  }
}

/// Hole centres along the cut contour for each tab span, in contour coordinates.
///
/// The count is the document's own numbers: one hole when the span is no longer than the hole
/// diameter, otherwise `max(2, round(span / pitch))` holes spread evenly over it (O17, S7). A pitch
/// that would ask for more than [`cam_model::MAX_MOUSE_BITE_HOLES_PER_TAB`] holes on one span is
/// refused by name instead of generating an unbounded count of holes and moves.
fn mouse_bite_centres(
  contour: &Contour,
  tabs: &[Tab],
  hole_diameter: f64,
  hole_pitch: f64,
) -> Result<Vec<Point2>, ToolpathError> {
  let segments = contour.segments();
  let lengths: Vec<f64> = segments.iter().map(|segment| segment.length()).collect();
  let total: f64 = lengths.iter().sum();
  if total <= 0.0 {
    return Ok(Vec::new());
  }
  let spans = tab_spans(tabs, total);
  let mut centres = Vec::new();
  for span in &spans {
    let span_length = (span.end - span.start).max(0.0);
    if span_length <= 1.0e-9 {
      continue;
    }
    let count = if span_length <= hole_diameter {
      1
    } else {
      ((span_length / hole_pitch).round() as usize).max(2)
    };
    if count > MAX_MOUSE_BITE_HOLES_PER_TAB {
      return Err(ToolpathError::MouseBiteTooManyHoles {
        span: span_length,
        pitch: hole_pitch,
        max_holes: MAX_MOUSE_BITE_HOLES_PER_TAB,
      });
    }
    for index in 0..count {
      let along = if count == 1 {
        (span.start + span.end) * 0.5
      } else {
        span.start + span_length * index as f64 / (count as f64 - 1.0)
      };
      if let Some(point) = point_along_contour(&segments, &lengths, along) {
        centres.push(point);
      }
    }
  }
  Ok(centres)
}

fn point_along_contour(segments: &[Segment], lengths: &[f64], along: f64) -> Option<Point2> {
  let mut remaining = along;
  for (segment, length) in segments.iter().zip(lengths.iter()) {
    if remaining <= *length
      || (segment == segments.last().unwrap() && remaining <= *length + 1.0e-9)
    {
      let fraction = if *length <= 0.0 {
        0.0
      } else {
        (remaining / *length).clamp(0.0, 1.0)
      };
      let (point, _) = piece_endpoints(*segment, fraction, fraction);
      return Some(point);
    }
    remaining -= *length;
  }
  segments.last().map(|segment| segment.end_point())
}

/// Compute the moves for a profile cut.
///
/// The moves always retract to the job's safe Z between passes: a wrong-depth pass is a ruined part,
/// and staying down between passes buys nothing on a profile cut.
pub fn profile(request: &ProfileRequest<'_>) -> Result<Vec<Move>, ToolpathError> {
  if !request.contour.is_closed() {
    return Err(ToolpathError::OpenContour);
  }
  if request.tool.diameter.mm() <= 0.0 {
    return Err(ToolpathError::InvalidToolDiameter);
  }
  let params = request.params;
  if params.pass_depth.mm() <= 0.0 {
    return Err(ToolpathError::InvalidPassDepth);
  }
  if params.cut_depth.mm() <= params.start_depth.mm() {
    return Err(ToolpathError::InvalidDepthRange {
      cut_depth: params.cut_depth.mm(),
      start_depth: params.start_depth.mm(),
    });
  }
  for (index, tab) in params.tabs.iter().enumerate() {
    if !(0.0..1.0).contains(&tab.position) {
      return Err(ToolpathError::TabOutOfRange {
        index,
        position: tab.position,
      });
    }
  }

  let lateral = lateral_offset_profile(params.side, params.allowance, request.tool);
  let cut = if lateral.mm() == 0.0 {
    request.contour.clone()
  } else {
    cam_geom::offset::offset_contour(
      request.contour,
      lateral.mm(),
      &cam_geom::offset::OffsetOptions::standard(),
    )
    .map_err(|error| offset_collapsed(error, params.allowance, request.tool))?
    .contour
  };

  // The document's clearance: the approach rapid and the final retract of every pass sit here.
  let safe_z = request.safe_z;
  let passes = pass_depths(
    params.start_depth.mm(),
    params.cut_depth.mm(),
    params.pass_depth.mm(),
  )?;
  let mut moves = Vec::new();

  for depth in passes {
    // Start point: the lead-in origin, so the plunge never happens on the finished edge. The
    // extracut backs the same tangent up further: the pass enters `extracut_length` before the
    // closing point and cuts over it (O17, S6), so both leads add on one line.
    let start = cut.segments().first().map(|segment| segment.start_point());
    let Some(start) = start else {
      return Err(ToolpathError::OffsetCollapsed {
        reason: "the offset contour has no segments".to_owned(),
      });
    };
    let lead = Length::from_mm(params.lead_in.mm() + params.extracut_length.mm());
    let approach = approach_point(&cut, start, lead);
    let approach_machine = machine_point(request.job, approach);
    // Where the pre-contour lead ends: with an extracut, the walk's own lead move carries the
    // closing point, so the lead-in move stops one extracut short of it.
    let surface = approach_point(&cut, start, params.extracut_length);
    let surface_machine = machine_point(request.job, surface);

    moves.push(Move::Rapid {
      to: Point3 {
        x: Length::from_mm(approach_machine.x),
        y: Length::from_mm(approach_machine.y),
        z: safe_z,
      },
    });
    // Rapid down to working clearance above the stock top, then feed only through the material
    // at the slow plunge rate; never climb above the document's clearance.
    let clearance_z = Length::from_mm(crate::shared::PLUNGE_CLEARANCE_MM.min(safe_z.mm()));
    moves.push(Move::Rapid {
      to: Point3 {
        x: Length::from_mm(approach_machine.x),
        y: Length::from_mm(approach_machine.y),
        z: clearance_z,
      },
    });
    moves.push(Move::Feed {
      to: Point3 {
        x: Length::from_mm(approach_machine.x),
        y: Length::from_mm(approach_machine.y),
        z: Length::from_mm(-depth),
      },
    });
    if params.lead_in.mm() > 0.0 {
      moves.push(Move::Feed {
        to: Point3 {
          x: Length::from_mm(surface_machine.x),
          y: Length::from_mm(surface_machine.y),
          z: Length::from_mm(-depth),
        },
      });
    }

    let lift_for = |tab: &Tab| -> Option<Length> {
      // A tab only matters once the pass is deeper than the material the tab keeps behind.
      let keep_level = params.cut_depth.mm() - tab.height.mm();
      if depth > keep_level + 1.0e-9 {
        Some(tab.height)
      } else {
        None
      }
    };
    moves.extend(walk_contour(
      &cut,
      request.job,
      -depth,
      &params.tabs,
      &lift_for,
      params.extracut_length,
    ));

    if params.lead_out.mm() > 0.0 {
      let end = cut
        .segments()
        .last()
        .map(|segment| segment.end_point())
        .unwrap_or(start);
      let departure = departure_point(&cut, end, params.lead_out);
      let departure_machine = machine_point(request.job, departure);
      moves.push(Move::Feed {
        to: Point3 {
          x: Length::from_mm(departure_machine.x),
          y: Length::from_mm(departure_machine.y),
          z: Length::from_mm(-depth),
        },
      });
    }

    let last = moves
      .last()
      .map(|movement| movement.destination())
      .unwrap_or(Point3::ORIGIN);
    moves.push(Move::Retract {
      to: Point3 {
        x: last.x,
        y: last.y,
        z: safe_z,
      },
    });
  }

  Ok(moves)
}

/// A point `lead` millimetres behind `start` along the contour's direction of travel.
fn approach_point(contour: &Contour, start: Point2, lead: Length) -> Point2 {
  if lead.mm() <= 0.0 {
    return start;
  }
  let tangent = start_tangent(contour);
  start - tangent * lead.mm()
}

/// A point `lead` millimetres beyond `end` along the contour's direction of travel.
fn departure_point(contour: &Contour, end: Point2, lead: Length) -> Point2 {
  if lead.mm() <= 0.0 {
    return end;
  }
  let tangent = end_tangent(contour);
  end + tangent * lead.mm()
}

fn start_tangent(contour: &Contour) -> cam_geom::Vec2 {
  contour
    .segments()
    .first()
    .map(|segment| tangent_of(*segment))
    .unwrap_or(cam_geom::Vec2::X_AXIS)
}

fn end_tangent(contour: &Contour) -> cam_geom::Vec2 {
  contour
    .segments()
    .last()
    .map(|segment| tangent_of(*segment))
    .unwrap_or(cam_geom::Vec2::X_AXIS)
}

/// Direction of travel at the start of a segment.
fn tangent_of(segment: Segment) -> cam_geom::Vec2 {
  match segment {
    Segment::Line(line) => line.direction().unwrap_or(cam_geom::Vec2::X_AXIS),
    Segment::Arc(arc) => arc.tangent_at_start(),
  }
}

/// Walk the contour once at `z`, splitting at tab boundaries and lifting where a tab applies.
///
/// With a non-zero `extracut`, the walk opens with one straight lead move that ends on the closing
/// point, starting that far before it along the first segment's direction of travel: the cut runs
/// over the point where it meets its own start, cleaning the seam (O17, S6). The closing point
/// stays a destination — the lead ends on it and the walk ends on it again — and no move of the
/// plain walk is lost, so the move count never drops. Under tabs the lead obeys the same window
/// rule the walk applies to the closing stretch: it is split at every tab boundary inside
/// `[total - extracut, total]` and each piece sits at the lift a walk window over that piece
/// would get — the lift inside a tab, full depth outside one. One single-z lead is only the case
/// where the whole stretch carries one uniform lift.
///
/// Shared with `chamfer`, which has no tabs: with an empty `tabs` the split is the whole contour, so a
/// one-pass strategy gets the same arc-preserving walk a profile pass does instead of a second
/// implementation of it.
pub(crate) fn walk_contour(
  contour: &Contour,
  job: &Job,
  z: f64,
  tabs: &[Tab],
  lift_for: &dyn Fn(&Tab) -> Option<Length>,
  extracut: Length,
) -> Vec<Move> {
  let segments = contour.segments();
  let lengths: Vec<f64> = segments.iter().map(|segment| segment.length()).collect();
  let total: f64 = lengths.iter().sum();
  let mut moves = Vec::new();
  let mut current_z = z;
  let extracut = extracut.mm();

  if tabs.is_empty() || total <= 0.0 {
    if extracut > 0.0 {
      push_extracut_lead(&mut moves, job, &segments, extracut, z);
    }
    for segment in &segments {
      let (from, to) = piece_endpoints(*segment, 0.0, 1.0);
      push_horizontal(&mut moves, job, *segment, from, to, z);
    }
    return moves;
  }

  // Boundaries along the whole contour: 0, each tab edge, each tab start, and the total.
  let spans = tab_spans(tabs, total);
  if extracut > 0.0 {
    // The lead is the closing stretch's own walk window: cut at every tab boundary inside
    // `[total - extracut, total]`, each piece at the lift a walk window over that piece gets.
    let lead_start = total - extracut;
    let Some(first) = segments.first() else {
      return moves;
    };
    let tangent = tangent_of(*first);
    let start = first.start_point();
    // Arc position `arc` of the closing stretch sits `total - arc` behind the closing point along
    // the lead: the lead is the tangent's own extension, as `push_extracut_lead` draws it.
    let lead_point = |arc: f64| start - tangent * (total - arc);
    let mut cuts: Vec<f64> = vec![lead_start];
    for span in &spans {
      for boundary in [span.start, span.end] {
        if boundary > lead_start + 1.0e-9 && boundary < total - 1.0e-9 {
          cuts.push(boundary);
        }
      }
    }
    cuts.push(total);
    cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1.0e-9);
    for window in cuts.windows(2) {
      let (from_along, to_along) = (window[0], window[1]);
      let lift = spans
        .iter()
        .find(|span| span.start <= from_along + 1.0e-9 && span.end >= to_along - 1.0e-9)
        .and_then(|span| lift_for(&tabs[span.tab_index]))
        .map(Length::mm)
        .unwrap_or(0.0);
      let target_z = z + lift;
      let from = lead_point(from_along);
      if (target_z - current_z).abs() > 1.0e-9 {
        let boundary = machine_point(job, from);
        moves.push(Move::Feed {
          to: Point3 {
            x: Length::from_mm(boundary.x),
            y: Length::from_mm(boundary.y),
            z: Length::from_mm(target_z),
          },
        });
        current_z = target_z;
      }
      let to = lead_point(to_along);
      push_horizontal(
        &mut moves,
        job,
        Segment::Line(LineSeg::new(from, to)),
        from,
        to,
        target_z,
      );
    }
  }
  for (index, segment) in segments.iter().enumerate() {
    let segment_start: f64 = lengths[..index].iter().sum();
    let segment_end = segment_start + lengths[index];
    let length = lengths[index];
    if length <= 0.0 {
      continue;
    }

    // Every boundary that falls inside this segment, in order, plus its own ends.
    let mut cuts: Vec<f64> = vec![segment_start];
    for span in &spans {
      for boundary in [span.start, span.end] {
        if boundary > segment_start + 1.0e-9 && boundary < segment_end - 1.0e-9 {
          cuts.push(boundary);
        }
      }
    }
    cuts.push(segment_end);
    cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1.0e-9);

    for window in cuts.windows(2) {
      let (from_along, to_along) = (window[0], window[1]);
      let from_fraction = (from_along - segment_start) / length;
      let to_fraction = (to_along - segment_start) / length;
      let (from, to) = piece_endpoints(*segment, from_fraction, to_fraction);

      let lift = spans
        .iter()
        .find(|span| span.start <= from_along + 1.0e-9 && span.end >= to_along - 1.0e-9)
        .and_then(|span| lift_for(&tabs[span.tab_index]))
        .map(Length::mm)
        .unwrap_or(0.0);
      let target_z = z + lift;

      if (target_z - current_z).abs() > 1.0e-9 {
        let boundary = machine_point(job, from);
        moves.push(Move::Feed {
          to: Point3 {
            x: Length::from_mm(boundary.x),
            y: Length::from_mm(boundary.y),
            z: Length::from_mm(target_z),
          },
        });
        current_z = target_z;
      }

      let piece = sub_segment(*segment, from_fraction, to_fraction);
      push_horizontal(&mut moves, job, piece, from, to, target_z);
    }
  }

  moves
}

/// The extracut lead: one straight cutting move that ends on the closing point, starting
/// `extracut` before it along the first segment's direction of travel (O17, S6). The lead is a
/// line even on a curved first segment: it is the tangent's own extension, the shortest overlap
/// the seam can get.
fn push_extracut_lead(
  moves: &mut Vec<Move>,
  job: &Job,
  segments: &[Segment],
  extracut: f64,
  z: f64,
) {
  let Some(first) = segments.first() else {
    return;
  };
  let start = first.start_point();
  let origin = start - tangent_of(*first) * extracut;
  push_horizontal(
    moves,
    job,
    Segment::Line(LineSeg::new(origin, start)),
    origin,
    start,
    z,
  );
}

/// A region of the contour covered by one tab.
struct Span {
  start: f64,
  end: f64,
  tab_index: usize,
}

/// The perimeter spans covered by tabs, with wrap-around applied.
fn tab_spans(tabs: &[Tab], total: f64) -> Vec<Span> {
  let mut spans = Vec::with_capacity(tabs.len());
  for (index, tab) in tabs.iter().enumerate() {
    let centre = tab.position * total;
    let half = tab.width.mm() / 2.0;
    let mut start = centre - half;
    let mut end = centre + half;
    if start < 0.0 {
      start += total;
      end += total;
    }
    if end > total {
      // A tab straddling the contour's start splits into two spans.
      spans.push(Span {
        start: 0.0,
        end: end - total,
        tab_index: index,
      });
      spans.push(Span {
        start,
        end: total,
        tab_index: index,
      });
    } else {
      spans.push(Span {
        start,
        end,
        tab_index: index,
      });
    }
  }
  spans.sort_by(|a, b| {
    a.start
      .partial_cmp(&b.start)
      .unwrap_or(std::cmp::Ordering::Equal)
  });
  spans
}
