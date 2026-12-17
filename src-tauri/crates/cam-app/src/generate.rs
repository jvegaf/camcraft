//! Generate one toolpath's motion from the document.
//!
//! A [`cam_model::Toolpath`] is declarative: it names geometry, a tool and an operation with its
//! parameters. This module is the step that turns one into the [`MoveStream`] the machining
//! operations compute, so the app and, later, the CLI share one path from a saved toolpath to
//! motion.
//!
//! # Refusal instead of invention
//!
//! [`cam_store::tools::CuttingData`] keeps the feed rate, the plunge rate and the spindle speed as
//! `Option` on purpose: a feed the library invented would be a number nobody measured. A
//! [`cam_ops::ToolSpec`] requires all three. The gap is closed by refusing: a tool without one of
//! them is named, with the field that is missing, instead of being run at a substitute. An
//! unopened library, an unresolvable tool binding and an operation this service cannot compute are
//! refusals with their own words too — never an empty stream.
//!
//! # Which `cam-ops` entry point each variant reaches
//!
//! * `Isolation` → [`cam_ops::unite_copper`] then [`cam_ops::isolation_moves`].
//! * `Cutout` → [`cam_ops::cutout`], plus [`cam_ops::mouse_bite_drills`] for mouse-bite tabs.
//! * `Drilling` → [`cam_ops::drill`] for the holes, then [`cam_ops::route_slots`] when the
//!   operation's `slot_mode` is `Trajectory` (O21, S17). A non-zero `dwell` is refused:
//!   [`cam_ops::DrillParams`] has no dwell field, so the value could only be dropped. A slot cited
//!   by a drilling toolpath is machined per that mode: `Drill` emits one hit at the slot's midpoint
//!   (its width is the recorded diameter, held to the bound tool like any hole's), `Trajectory`
//!   routes the slot along its length to the depth the operation asks for.//! * `NonCopperClear` → [`crate::ncc::clear_non_copper`], the derivation that turns the copper a
//!   clearing toolpath protects into the region to clear, then [`cam_ops::ncc_moves`]. The tool
//!   diameter comes from the tool the toolpath is bound to; the rest of the derivation is described
//!   where it lives.
//!
//! A drilling toolpath resolves its holes from `EntityKind::Drill` entities as before, and also from
//! closed **circular** contours: the model still loads one as a legacy hole (`check_drill_geometry`),
//! and the FlatCAM meaning is a hole at the circle's centre whose diameter is the circle's. A `Drill`
//! entity records its own finished diameter. Neither diameter is decoration: one plunge with one tool
//! produces one diameter, so a hole the bound tool cannot cut is refused with both diameters named
//! instead of being bored at the tool's diameter. A closed contour that is not a circle has no one
//! centre to drill, so it is refused by name too rather than drilled at a guessed point. Both
//! questions are answered by [`cam_geom::primitive::as_circle`], which is where circle detection
//! lives.
//!
//! `Paint` is refused: it has no `cam-ops` strategy at all, and is not guessed at.
//! `Panelize` is a real strategy now (O21, S18): each grid cell of the panel gets one copy of every
//! cited contour, cut the way a profile cut on the line is. `NonCopperClear` used to be refused here
//! because the derivation lived in `cam-cli`; it now lives in [`crate::ncc`], so the generator
//! reaches the same entry point the CLI does.

use cam_geom::{primitive, Contour, GeomError, Point2, TolerancePolicy};
use cam_model::{Document, EntityKind, Operation};
use cam_move::{Move, MoveStream, Segment, ToolShape};
use cam_ops::{
  cutout, isolation_moves, unite_copper, DrillHole, DrillParams, DrillRequest, CutoutRequest,
  RetractMode, ToolSpec, ToolpathError,
};
use cam_store::tools::{
  stored_tool_for_toolpath, stored_tools_for_number, StoredTool, ToolKind,
};
use cam_units::Length;

/// One request to generate a toolpath's motion.
#[derive(Clone, Copy, Debug)]
pub struct GenerateRequest<'a> {
  /// The document holding the toolpath.
  pub document: &'a Document,
  /// Identifier of the toolpath to generate.
  pub toolpath_id: &'a str,
  /// A snapshot of the open tool library, or `None` when no library is open.
  pub tools: Option<&'a [StoredTool]>,
}

/// Why a toolpath's motion could not be generated.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum GenerateError {
  /// The document holds no toolpath with that identifier.
  #[error("toolpath {toolpath_id:?} is not in the document")]
  UnknownToolpath {
    /// The identifier that was asked for.
    toolpath_id: String,
  },
  /// A toolpath cites an entity the document does not hold.
  #[error("toolpath {toolpath_id:?} cites entity {entity_id:?}, which is not in the document")]
  UnknownEntity {
    /// The toolpath that cites it.
    toolpath_id: String,
    /// The identifier that did not resolve.
    entity_id: String,
  },
  /// A toolpath cites an entity of a kind its operation cannot cut.
  #[error("toolpath {toolpath_id:?} cites entity {entity_id:?}, which is a {found}, not a {expected}")]
  WrongEntityKind {
    /// The toolpath that cites it.
    toolpath_id: String,
    /// The identifier that resolved to the wrong kind.
    entity_id: String,
    /// What the operation needed: `contour` or `drill hole`.
    expected: &'static str,
    /// What the entity actually is, as the message names it.
    found: &'static str,
  },
  /// No tool library was open, so no tool could be resolved.
  #[error("no tool library is open, so toolpath {toolpath_id:?} cannot resolve its tool")]
  NoToolLibrary {
    /// The toolpath whose tool could not be resolved.
    toolpath_id: String,
  },
  /// A toolpath is bound to a stable tool id the library does not hold.
  #[error("toolpath {toolpath_id:?} is bound to tool {tool_id:?}, which is not in the tool library")]
  UnknownTool {
    /// The toolpath whose tool could not be resolved.
    toolpath_id: String,
    /// The stable id that did not resolve.
    tool_id: String,
  },
  /// A toolpath names a tool number no tool in the library carries.
  #[error("toolpath {toolpath_id:?} names tool number {tool_number}, and no tool in the library carries it")]
  UnknownToolNumber {
    /// The toolpath whose tool could not be resolved.
    toolpath_id: String,
    /// The number that did not resolve.
    tool_number: u32,
  },
  /// More than one tool in the library carries the toolpath's tool number.
  #[error(
    "toolpath {toolpath_id:?} names tool number {tool_number}, and more than one tool in the \
     library carries it ({tools}): the document does not say which of them is the tool, so the \
     toolpath is refused rather than resolved to whichever the library lists first"
  )]
  AmbiguousToolNumber {
    /// The toolpath whose tool could not be resolved.
    toolpath_id: String,
    /// The number more than one tool carries.
    tool_number: u32,
    /// The carrying tools, by stable library identity, in library order.
    tools: String,
  },
  /// A drilling toolpath cites a closed contour that is not a circle.
  #[error(
    "toolpath {toolpath_id:?} cites entity {entity_id:?}, a closed contour that is not a circle: \
     a legacy hole is drilled at a circle's centre, and this contour has no one centre to drill"
  )]
  DrillContourNotCircular {
    /// The toolpath that cites it.
    toolpath_id: String,
    /// The identifier that is a closed contour but not a circle.
    entity_id: String,
  },
  /// A drilling toolpath cites a hole whose recorded diameter the bound tool cannot cut.
  #[error(
    "toolpath {toolpath_id:?} cites entity {entity_id:?}, {found} of diameter {hole_diameter} mm, \
     and the tool it is bound to cuts {tool_diameter} mm: one plunge with one tool produces one \
     diameter, so the hole is refused rather than bored at the tool's diameter"
  )]
  DrillDiameterMismatch {
    /// The toolpath that cites it.
    toolpath_id: String,
    /// The identifier that records another diameter.
    entity_id: String,
    /// How the message names the hole's source: `a circle` or `a drill hole`.
    found: &'static str,
    /// The diameter the document records, in millimetres.
    hole_diameter: f64,
    /// The diameter the bound tool cuts, in millimetres.
    tool_diameter: f64,
  },
  /// The library does not record a field a `ToolSpec` requires. Never defaulted.
  #[error(
    "tool {tool:?} has no {field} in the tool library, and toolpath {toolpath_id:?} cannot run \
     without one: a substitute the generator invented would be a number nobody measured"
  )]
  MissingCuttingData {
    /// The toolpath whose tool is incomplete.
    toolpath_id: String,
    /// The tool, by its stable library identity.
    tool: String,
    /// The missing field, as the message names it.
    field: &'static str,
  },
  /// A drilling toolpath declares a dwell the motion engine cannot express.
  #[error(
    "toolpath {toolpath_id:?} declares a dwell of {dwell} s at the bottom of each hole, and the \
     motion engine cannot express a dwell: the value would be dropped, so the toolpath is refused"
  )]
  DwellUnsupported {
    /// The toolpath that declares it.
    toolpath_id: String,
    /// The dwell, in seconds.
    dwell: f64,
  },
  /// The operation has no strategy this service can reach.
  #[error("toolpath {toolpath_id:?} uses {operation}, which this generator does not compute: {reason}")]
  UnsupportedOperation {
    /// The toolpath using it.
    toolpath_id: String,
    /// The operation variant, as the message names it.
    operation: &'static str,
    /// Why it cannot be computed here.
    reason: &'static str,
  },
  /// A `cam-ops` strategy refused the toolpath's own parameters.
  #[error("toolpath {toolpath_id:?} cannot be generated: {source}")]
  Operation {
    /// The toolpath that was refused.
    toolpath_id: String,
    /// The strategy's own error.
    #[source]
    source: ToolpathError,
  },
  /// The toolpath's geometry could not be prepared for the strategy.
  #[error("toolpath {toolpath_id:?} cannot be cleared: {source}")]
  Clearing {
    /// The toolpath whose clearing was refused.
    toolpath_id: String,
    /// The clearing derivation's own error.
    #[source]
    source: crate::ncc::NccError,
  },
  /// The toolpath's geometry could not be prepared for the strategy.
  #[error("toolpath {toolpath_id:?} has unusable geometry: {source}")]
  Geometry {
    /// The toolpath whose geometry failed.
    toolpath_id: String,
    /// The geometry kernel's error.
    #[source]
    source: GeomError,
  },
  /// The library's record does not hold the geometry the declared kind's footprint needs.
  #[error(
    "tool {tool:?} is a {kind}, and the tool library records no {field} for it: toolpath \
     {toolpath_id:?} cannot be generated without one, because the footprint a tool of this kind \
     sweeps is not a guess"
  )]
  ToolShapeIncomplete {
    /// The toolpath whose tool cannot be swept.
    toolpath_id: String,
    /// The tool, by its stable library identity.
    tool: String,
    /// The kind the record declares, as the message names it.
    kind: &'static str,
    /// The missing field, as the message names it.
    field: &'static str,
  },
  /// A panelize toolpath's grid exceeds a constraint the document declared.
  #[error(
    "toolpath {toolpath_id:?} declares a maximum panel {axis} of {maximum_mm} mm, and its grid \
     spans {requested_mm} mm: the copies are not shrunk or dropped, so the panel is refused \
     rather than emitted past the constraint"
  )]
  PanelizeConstraintExceeded {
    /// The toolpath whose grid exceeds the cap.
    toolpath_id: String,
    /// Which cap was exceeded, as the message names it: `width` or `height`.
    axis: &'static str,
    /// The requested grid's extent, in millimetres.
    requested_mm: f64,
    /// The declared maximum, in millimetres.
    maximum_mm: f64,
  },
  /// A panelize toolpath's grid is larger than the generator will attempt.
  #[error(
    "toolpath {toolpath_id:?} asks for a {rows} x {columns} panel of {contours} contour(s): \
     {cells} cells and {copies} copies, over the {max_cells} cell / {max_copies} copy cap; the \
     panel is refused rather than attempted"
  )]
  PanelizeGridTooLarge {
    /// The toolpath whose grid exceeds the absolute cap.
    toolpath_id: String,
    /// Rows the document asked for.
    rows: u32,
    /// Columns the document asked for.
    columns: u32,
    /// Contours each cell copies.
    contours: usize,
    /// `rows * columns`.
    cells: u64,
    /// `rows * columns * contours`, saturated.
    copies: u64,
    /// The cell cap it exceeded or was checked against.
    max_cells: u64,
    /// The copy cap it exceeded or was checked against.
    max_copies: u64,
  },
}

/// Generate one toolpath's motion as a single-segment [`MoveStream`].
///
/// The toolpath is resolved first, then its geometry, then its tool, and only then is the
/// operation's `cam-ops` entry point called. The stream's segment carries the toolpath's own name
/// and tool number (S6: the toolpath is what names the program's `T` word) and the tool's measured
/// feed, plunge and spindle speed.
pub fn generate(request: GenerateRequest<'_>) -> Result<MoveStream, GenerateError> {
  generate_with_history(request, &[]).map(|(stream, _)| stream)
}

/// Generate one toolpath's motion, held to the clearing passes already cut on its layer (O20, S14).
///
/// Only a `NonCopperClear` toolpath reads `prior`: with `rest` on, its region is the remainder the
/// earlier passes left, derived by [`cam_ops::ncc_rest_region`] through [`crate::ncc`]. The answer
/// carries the pass this toolpath itself cut — the contours its tool followed and the tool's
/// diameter — so a caller walking a document in order can feed each pass to the next; every other
/// operation answers `None` and records nothing.
pub fn generate_with_history(
  request: GenerateRequest<'_>,
  prior: &[crate::ncc::ClearedPass],
) -> Result<(MoveStream, Option<crate::ncc::ClearedPass>), GenerateError> {
  let document = request.document;
  let toolpath = document
    .toolpaths
    .iter()
    .find(|toolpath| toolpath.id == request.toolpath_id)
    .ok_or_else(|| GenerateError::UnknownToolpath {
      toolpath_id: request.toolpath_id.to_owned(),
    })?;

  // The geometry each variant consumes, resolved before the tool so a broken selection is reported
  // even when the library is also incomplete.
  enum Geometry {
    Contours(Vec<Contour>),
    Drilling {
      holes: Vec<ResolvedHole>,
      slots: Vec<ResolvedSlot>,
    },
    None,
  }

  let geometry = match &toolpath.operation {
    Operation::Isolation(_) | Operation::Cutout(_) | Operation::Panelize(_) => {
      Geometry::Contours(resolve_contours(document, toolpath)?)
    }
    Operation::Drilling(_) => {
      let mode = match &toolpath.operation {
        Operation::Drilling(params) => params.slot_mode,
        _ => unreachable!("matched above"),
      };
      let (holes, slots) = resolve_drilling(document, toolpath, mode)?;
      Geometry::Drilling { holes, slots }
    }
    Operation::NonCopperClear(_) | Operation::Paint(_) => Geometry::None,
  };

  let tools = request.tools.ok_or_else(|| GenerateError::NoToolLibrary {
    toolpath_id: toolpath.id.clone(),
  })?;
  // A number more than one tool carries is refused, not tie-broken. `stored_tool_for_toolpath` answers
  // with the first tool in library order, and the document does not state that order: the same
  // toolpath would resolve to a different physical tool in a library that listed them the other way
  // round, so the generator names the carrying tools and stops.
  if toolpath.tool_id.is_none() {
    let carrying: Vec<&StoredTool> = stored_tools_for_number(tools, toolpath.tool_number).collect();
    if carrying.len() > 1 {
      return Err(GenerateError::AmbiguousToolNumber {
        toolpath_id: toolpath.id.clone(),
        tool_number: toolpath.tool_number,
        tools: carrying
          .iter()
          .map(|tool| tool.geometry.id.clone())
          .collect::<Vec<_>>()
          .join(", "),
      });
    }
  }
  let stored = stored_tool_for_toolpath(tools, toolpath.tool_id.as_deref(), toolpath.tool_number)
    .ok_or_else(|| match toolpath.tool_id.as_deref() {
      Some(tool_id) => GenerateError::UnknownTool {
        toolpath_id: toolpath.id.clone(),
        tool_id: tool_id.to_owned(),
      },
      None => GenerateError::UnknownToolNumber {
        toolpath_id: toolpath.id.clone(),
        tool_number: toolpath.tool_number,
      },
    })?;
  let tool = tool_spec(stored, toolpath)?;
  let shape = tool_shape(stored, tool.diameter, &toolpath.id)?;
  let tolerance = TolerancePolicy::default();

  // A hole's recorded diameter — a legacy circle's, a `Drill` entity's own, or a slot's width —
  // decides here. One plunge with one tool produces one diameter, so a hole or slot the bound tool
  // cannot cut is refused with both diameters named instead of being cut at the tool's diameter.
  if let Geometry::Drilling { holes, slots } = &geometry {
    for hole in holes {
      if (hole.diameter.mm() - tool.diameter.mm()).abs() > tolerance.epsilon {
        return Err(GenerateError::DrillDiameterMismatch {
          toolpath_id: toolpath.id.clone(),
          entity_id: hole.hole.entity.clone(),
          found: hole.found,
          hole_diameter: hole.diameter.mm(),
          tool_diameter: tool.diameter.mm(),
        });
      }
    }
    // A trajectory slot cuts a groove the size of the bound tool, so its recorded width is held to
    // the tool's diameter by the same refusal Drill mode answers its midpoint hit with (R4-001).
    for slot in slots {
      if (slot.width.mm() - tool.diameter.mm()).abs() > tolerance.epsilon {
        return Err(GenerateError::DrillDiameterMismatch {
          toolpath_id: toolpath.id.clone(),
          entity_id: slot.item.1.entity.clone(),
          found: "a slot",
          hole_diameter: slot.width.mm(),
          tool_diameter: tool.diameter.mm(),
        });
      }
    }
  }

  // The clearing pass this toolpath cut, `Some` for a `NonCopperClear` and filled inside the match
  // below; every other operation leaves it empty and records nothing in the clearing history.
  let mut cleared_pass: Option<crate::ncc::ClearedPass> = None;
  let moves = match (&toolpath.operation, geometry) {
    (Operation::Isolation(params), Geometry::Contours(contours)) => {
      let toolpath_id = &toolpath.id;
      let copper = unite_copper(&contours, tolerance).map_err(|source| GenerateError::Geometry {
        toolpath_id: toolpath_id.clone(),
        source,
      })?;
      // A V-bit with an included angle and a declared tip cuts an isolation whose width is the
      // document's target, so its depth is the one that produces that width, not the nominal
      // `cut_depth` (O19, S11). Without a declared target width, the nominal depth stands.
      let cut_depth = match (
        stored.geometry.included_angle,
        stored.geometry.flat_diameter,
        params.target_width,
      ) {
        (Some(angle), Some(tip), Some(width)) => {
          cam_ops::vbit_isolation_depth_mm(width.mm(), angle.degrees(), tip.mm()).map_err(
            |source| GenerateError::Geometry {
              toolpath_id: toolpath_id.clone(),
              source,
            },
          )?
        }
        _ => params.cut_depth.mm(),
      };
      isolation_moves(
        &copper,
        tool.diameter.mm(),
        params.passes,
        params.overlap,
        params.direction,
        params.kind,
        params.keep_pours,
        cut_depth,
        params.pass_depth.mm(),
        tolerance,
        document.setup.safe_z,
        &document.board,
        &copper,
      )
      .map_err(|source| GenerateError::Operation {
        toolpath_id: toolpath_id.clone(),
        source,
      })?
    }
    (Operation::Cutout(params), Geometry::Contours(contours)) => {
      let request = CutoutRequest {
        contours: &contours,
        params,
        tool: &tool,
        safe_z: document.setup.safe_z,
        job: &document.board,
      };
      let mut moves = cutout(&request).map_err(|source| GenerateError::Operation {
        toolpath_id: toolpath.id.clone(),
        source,
      })?;
      // Mouse-bite tabs hold the board by drilled perforations, and `cutout` leaves those to its
      // sibling entry point. They belong to this toolpath's motion, so they are appended here
      // rather than emitted as a second segment with a tool the document did not name.
      let mut bites =
        cam_ops::mouse_bite_drills(&request).map_err(|source| GenerateError::Operation {
          toolpath_id: toolpath.id.clone(),
          source,
        })?;
      moves.append(&mut bites);
      moves
    }
    (Operation::Drilling(params), Geometry::Drilling { holes, slots }) => {
      // A dwell the motion engine cannot express is refused rather than dropped: silently omitting
      // it would report success for a pause that never happens.
      if params.dwell != 0.0 {
        return Err(GenerateError::DwellUnsupported {
          toolpath_id: toolpath.id.clone(),
          dwell: params.dwell,
        });
      }
      let drill_params = DrillParams {
        peck_depth: params.peck_depth,
        retract: RetractMode::Full,
        start_depth: Length::from_mm(0.0),
        cut_depth: params.cut_depth,
        safe_z: document.setup.safe_z,
        bank: None,
      };
      let mut moves = Vec::new();
      let holes: Vec<DrillHole> = holes.into_iter().map(|hole| hole.hole).collect();
      if !holes.is_empty() {
        moves.extend(
          cam_ops::drill(&DrillRequest {
            holes: &holes,
            params: &drill_params,
            tool: &tool,
            job: &document.board,
          })
          .map_err(|source| GenerateError::Operation {
            toolpath_id: toolpath.id.clone(),
            source,
          })?
          .moves,
        );
      }
      if !slots.is_empty() {
        // The tool sits where the last hole left it — the origin when there were none — so the
        // travel into the first slot is measured from there, the same bookkeeping the Excellon
        // planner keeps.
        let previous = moves
          .last()
          .map(|movement| movement.destination().xy())
          .unwrap_or(Point2::new(0.0, 0.0));
        let items: Vec<(usize, cam_ops::SlotItem)> =
          slots.iter().map(|slot| slot.item.clone()).collect();
        let (slot_moves, _, _) =
          cam_ops::route_slots(&items, &tool, &drill_params, &document.board, previous).map_err(
            |source| GenerateError::Operation {
              toolpath_id: toolpath.id.clone(),
              source,
            },
          )?;
        moves.extend(slot_moves);
      }
      moves
    }
    (Operation::NonCopperClear(params), Geometry::None) => {
      // The cleared region is not resolved here: a clearing toolpath cites both the copper it
      // protects and the outline that bounds the board, and the layer each contour sits on is what
      // separates them. That derivation is `cam_app::ncc`, shared with `cam-cli ncc`. The prior
      // passes are the clearing history the caller accumulated on this layer; a rest toolpath is
      // held to them, and every clearing toolpath records the pass it cut.
      let cleared = crate::ncc::clear_non_copper(
        document,
        toolpath,
        params,
        tool.diameter,
        tolerance,
        prior,
      )
      .map_err(|source| GenerateError::Clearing {
        toolpath_id: toolpath.id.clone(),
        source,
      })?;
      cleared_pass = Some(crate::ncc::ClearedPass {
        toolpath_id: toolpath.id.clone(),
        entity_ids: toolpath.entity_ids.clone(),
        layer_ids: crate::ncc::owning_layer_ids(document, &toolpath.entity_ids),
        contours: cleared.contours,
        diameter: tool.diameter.mm(),
      });
      cleared.moves
    }
    (Operation::Panelize(params), Geometry::Contours(contours)) => {
      panelize_moves(
        &toolpath.id,
        &contours,
        params,
        &tool,
        document.setup.safe_z,
        &document.board,
        tolerance.epsilon,
      )?
    }
    (operation, _) => {
      return Err(unsupported(toolpath, operation));
    }
  };

  // The stream's clearance references come from the document's program setup, so the emitter's
  // safe-Z variables — and the moves the strategies built at clearance — carry the document's
  // own height (O16, S1).
  let mut stream = MoveStream::new(document.setup.safe_z, Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: toolpath.name.clone(),
    tool_number: toolpath.tool_number,
    tool: shape,
    feed_rate: tool.feed_rate,
    plunge_rate: tool.plunge_rate,
    spindle_speed: tool.spindle_speed,
    moves,
  });
  cam_ops::route_stream_around_exc_areas(&stream, &document.exc_areas, tolerance).map_err(
    |source| GenerateError::Operation {
      toolpath_id: toolpath.id.clone(),
      source,
    },
  )?;
  Ok((stream, cleared_pass))
}

/// One document's motion: the assembled stream of every toolpath, in document order, plus the
/// clearing history a rest pass on the same layer is held to (O20, S14).
pub struct GeneratedDocument {
  /// Every toolpath's segments, in the order the document lists the toolpaths.
  pub stream: MoveStream,
  /// One entry per clearing toolpath, in document order: the contours its tool cut and the tool's
  /// diameter. A later clearing toolpath with `rest` on is held to the passes whose toolpath cites
  /// an entity in common with it.
  pub clears: Vec<crate::ncc::ClearedPass>,
}

/// Generate every toolpath of a document, in document order, as one stream (O20, S14).
///
/// This is the walk the program emitter does, lifted into the crate that owns generation: each
/// toolpath goes through [`generate_with_history`] with the clearing passes accumulated so far, so
/// a `NonCopperClear` toolpath with `rest` on is held to the earlier clearing passes on its layer —
/// those citing an entity in common with it — and repeats no move they already covered. Refusals
/// are the same [`GenerateError`]s one toolpath's generation answers, naming the toolpath.
pub fn generate_document(
  document: &Document,
  tools: Option<&[StoredTool]>,
) -> Result<GeneratedDocument, GenerateError> {
  let mut stream = MoveStream::new(document.setup.safe_z, Point2::new(0.0, 0.0));
  let mut clears: Vec<crate::ncc::ClearedPass> = Vec::new();
  for toolpath in &document.toolpaths {
    let request = GenerateRequest {
      document,
      toolpath_id: &toolpath.id,
      tools,
    };
    let (generated, pass) = generate_with_history(request, &clears)?;
    stream.segments.extend(generated.segments);
    if let Some(pass) = pass {
      clears.push(pass);
    }
  }
  Ok(GeneratedDocument { stream, clears })
}

fn unsupported(toolpath: &cam_model::Toolpath, operation: &Operation) -> GenerateError {
  let (name, reason) = match operation {
    Operation::Paint(_) => (
      "Paint",
      "cam-ops has no solder-mask paint strategy to call",
    ),
    Operation::Isolation(_)
    | Operation::Cutout(_)
    | Operation::Drilling(_)
    | Operation::Panelize(_)
    | Operation::NonCopperClear(_) => (
      "a supported operation",
      "its geometry did not resolve to the kind the strategy needs",
    ),
  };
  GenerateError::UnsupportedOperation {
    toolpath_id: toolpath.id.clone(),
    operation: name,
    reason,
  }
}

/// How the message names an entity kind the operation could not use.
fn kind_name(kind: &EntityKind) -> &'static str {
  match kind {
    EntityKind::Contour { .. } => "contour",
    EntityKind::Drill { .. } => "drill hole",
    EntityKind::Slot { .. } => "slot",
  }
}

/// Resolve a toolpath's cited entities as closed contours, in document order.
fn resolve_contours(
  document: &Document,
  toolpath: &cam_model::Toolpath,
) -> Result<Vec<Contour>, GenerateError> {
  toolpath
    .entity_ids
    .iter()
    .map(|entity_id| {
      let entity =
        document
          .entity(entity_id)
          .ok_or_else(|| GenerateError::UnknownEntity {
            toolpath_id: toolpath.id.clone(),
            entity_id: entity_id.clone(),
          })?;
      let contour = entity
        .kind
        .as_contour()
        .ok_or_else(|| GenerateError::WrongEntityKind {
          toolpath_id: toolpath.id.clone(),
          entity_id: entity_id.clone(),
          expected: "contour",
          found: kind_name(&entity.kind),
        })?;
      Ok(contour.clone())
    })
    .collect()
}

/// A resolved hole and the finished diameter the document records for it.
///
/// [`cam_ops::DrillHole`] carries the centre only — the strategy plunges where the hole is and the
/// tool's own diameter is what the machine cuts — so the recorded diameter travels here, where it is
/// checked against the bound tool before a single move exists. Dropping it here would mean boring the
/// tool's diameter through a hole the document drew or recorded larger.
struct ResolvedHole {
  /// The hole as `cam-ops` takes it.
  hole: DrillHole,
  /// The diameter the document records: a legacy circle's, or a `Drill` entity's own.
  diameter: Length,
  /// How [`GenerateError::DrillDiameterMismatch`] names what recorded the diameter.
  found: &'static str,
}

/// A resolved slot trajectory and the width the document records for it.
///
/// [`cam_ops::SlotItem`] carries the slot's path only — the strategy routes where the slot lies and
/// the tool's own diameter is what the machine cuts — so the recorded width travels here alongside
/// the item, where the same [`GenerateError::DrillDiameterMismatch`] guard that holds the holes
/// checks it against the bound tool before a single move exists. Dropping it would mean routing a
/// groove the tool's size through a slot the document drew or recorded wider (R4-001).
struct ResolvedSlot {
  /// The slot as `cam-ops` takes it, with its document-order index for deterministic routing.
  item: (usize, cam_ops::SlotItem),
  /// The width the document records, held to the bound tool's diameter.
  width: Length,
}

/// Resolve a toolpath's cited entities as drill holes and slot trajectories, in document order.
///
/// A `Drill` entity carries its own centre and finished diameter. A closed circular contour is a
/// legacy hole: the model still loads one as a drilling toolpath's geometry, so it resolves to the
/// circle's centre, and its diameter is the circle's. Both diameters are then held to the bound tool
/// by [`GenerateError::DrillDiameterMismatch`].
///
/// A slot resolves per the operation's `slot_mode` (O21, S17): `Drill` makes it one hole at the
/// slot's midpoint whose recorded diameter is the slot's width — one plunge, one diameter, held to
/// the bound tool like any hole's; `Trajectory` makes it a [`cam_ops::SlotItem`] routed along the
/// slot's length by [`cam_ops::route_slots`], in the order the toolpath cites its entities.
fn resolve_drilling(
  document: &Document,
  toolpath: &cam_model::Toolpath,
  slot_mode: cam_model::SlotMode,
) -> Result<(Vec<ResolvedHole>, Vec<ResolvedSlot>), GenerateError> {
  let tolerance = TolerancePolicy::default();
  let mut holes = Vec::new();
  let mut slots: Vec<ResolvedSlot> = Vec::new();
  for (index, entity_id) in toolpath.entity_ids.iter().enumerate() {
    let entity =
      document
        .entity(entity_id)
        .ok_or_else(|| GenerateError::UnknownEntity {
          toolpath_id: toolpath.id.clone(),
          entity_id: entity_id.clone(),
        })?;
    if let Some(contour) = entity.kind.as_contour() {
      match primitive::as_circle(contour, tolerance) {
        Some((centre, radius)) => {
          holes.push(ResolvedHole {
            hole: DrillHole {
              entity: entity_id.clone(),
              centre,
            },
            diameter: Length::from_mm(2.0 * radius),
            found: "a circle",
          });
          continue;
        }
        None if contour.is_closed() => {
          return Err(GenerateError::DrillContourNotCircular {
            toolpath_id: toolpath.id.clone(),
            entity_id: entity_id.clone(),
          });
        }
        // An open contour has no centre to drill, so it is the wrong kind below.
        None => {}
      }
    }
    if let Some((start, end, width)) = entity.kind.as_slot() {
      match slot_mode {
        cam_model::SlotMode::Drill => holes.push(ResolvedHole {
          hole: DrillHole {
            entity: entity_id.clone(),
            centre: Point2::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5),
          },
          diameter: width,
          found: "a slot",
        }),
        cam_model::SlotMode::Trajectory => slots.push(ResolvedSlot {
          item: (
            index,
            cam_ops::SlotItem {
              entity: entity_id.clone(),
              from: start,
              to: end,
            },
          ),
          width,
        }),
      }
      continue;
    }
    let (centre, diameter) =
      entity
        .kind
        .as_drill()
        .ok_or_else(|| GenerateError::WrongEntityKind {
          toolpath_id: toolpath.id.clone(),
          entity_id: entity_id.clone(),
          expected: "drill hole",
          found: kind_name(&entity.kind),
        })?;
    holes.push(ResolvedHole {
      hole: DrillHole {
        entity: entity_id.clone(),
        centre,
      },
      diameter,
      found: "a drill hole",
    });
  }
  Ok((holes, slots))
}

/// The most grid cells a panelize toolpath may walk.
///
/// The nested loop visits every cell even when a document cites no contour, so cells are bounded on
/// their own and not only through the copy count. A million cells is four orders of magnitude past
/// a real panel (a few dozen boards) and is a short, allocation-free walk; the memory bound is
/// [`MAX_PANEL_COPIES`].
const MAX_PANEL_CELLS: u64 = 1_000_000;

/// The most copies (`rows * columns * contours`) a panelize toolpath may emit.
///
/// Every copy is a full `profile` call and all its moves are retained in one `Vec`, so this is the
/// memory bound the grid needs. A real panel is tens of copies; ten thousand is a hundredfold
/// margin that still keeps the retained moves to the low millions for ordinary contours. Past it
/// the document is refused, never shrunk or dropped.
const MAX_PANEL_COPIES: u64 = 10_000;

/// Route one copy of every cited contour per grid cell of the panel (O21, S18).
///
/// Cell (row, column) sits at `(column * spacing_x, row * spacing_y)` from the cited contour's own
/// coordinates, cells walked row-major. Each copy is cut the way a profile cut on the line is — one
/// pass, no offset, no leads, no tabs — so a copy is the contour itself, nothing added. The depth is
/// the board's stock thickness: separating a panel's copies is a through cut, and the thickness is
/// the document's own measured value for how deep that goes.
///
/// The caps `constrain_x`/`constrain_y` declare maximum panel extents, so the requested grid's own
/// extent — one spacing step per neighbouring pair plus the contours' own reach — is checked against
/// them before any move exists. The step's magnitude counts, not its sign: a negative spacing walks
/// the copies the other way but reaches just as far, so `-20` mm is as wide as `20` mm. A grid that
/// exceeds a declared cap is refused naming the cap and both numbers; the copies are never shrunk,
/// dropped or re-laid-out to fit, because that would be a different panel than the document asked
/// for.
///
/// Independently of any declared cap, the grid itself is bounded absolutely by
/// [`MAX_PANEL_CELLS`] and [`MAX_PANEL_COPIES`] before the nested loop runs: the loop walks every
/// cell even when no contour is cited, and every copy is a full profile whose moves are all
/// retained.
fn panelize_moves(
  toolpath_id: &str,
  contours: &[Contour],
  params: &cam_model::PanelizeParams,
  tool: &ToolSpec,
  safe_z: Length,
  job: &cam_model::Job,
  epsilon: f64,
) -> Result<Vec<Move>, GenerateError> {
  let profile_params = cam_ops::ProfileParams {
    side: cam_ops::ProfileSide::On,
    allowance: Length::ZERO,
    pass_depth: job.thickness,
    start_depth: Length::ZERO,
    cut_depth: job.thickness,
    lead_in: Length::ZERO,
    lead_out: Length::ZERO,
    extracut_length: Length::ZERO,
    tabs: Vec::new(),
  };
  let mut moves = Vec::new();
  // Bound the grid absolutely before anything is enqueued. Rows and columns are `u32`, so their
  // product fits `u64` exactly; copies saturates instead of overflowing on a huge contour count.
  let cells = u64::from(params.rows) * u64::from(params.columns);
  let contours_count = u64::try_from(contours.len()).unwrap_or(u64::MAX);
  let copies = cells.saturating_mul(contours_count);
  if cells > MAX_PANEL_CELLS || copies > MAX_PANEL_COPIES {
    return Err(GenerateError::PanelizeGridTooLarge {
      toolpath_id: toolpath_id.to_owned(),
      rows: params.rows,
      columns: params.columns,
      contours: contours.len(),
      cells,
      copies,
      max_cells: MAX_PANEL_CELLS,
      max_copies: MAX_PANEL_COPIES,
    });
  }
  // The extents are measured, not assumed: the contours' union bounds give their own reach, and
  // every neighbouring pair adds one spacing step. The step's magnitude counts, never its sign: a
  // negative spacing moves the grid the other way, it does not shrink it. A cap that the extent
  // does not provably fit under (the negated comparison also refuses a cap that is not a finite
  // length) stops the panel here, before a single move exists.
  let bounds = contours
    .iter()
    .fold(cam_geom::Bounds::empty(), |bounds, contour| {
      bounds.union(contour.bounds())
    });
  let reach_x = bounds.max.x - bounds.min.x;
  let reach_y = bounds.max.y - bounds.min.y;
  let extent_x = reach_x + f64::from(params.columns.saturating_sub(1)) * params.spacing_x.mm().abs();
  let extent_y = reach_y + f64::from(params.rows.saturating_sub(1)) * params.spacing_y.mm().abs();
  if let Some(maximum) = params.constrain_x {
    if !(extent_x <= maximum.mm() + epsilon) {
      return Err(GenerateError::PanelizeConstraintExceeded {
        toolpath_id: toolpath_id.to_owned(),
        axis: "width",
        requested_mm: extent_x,
        maximum_mm: maximum.mm(),
      });
    }
  }
  if let Some(maximum) = params.constrain_y {
    if !(extent_y <= maximum.mm() + epsilon) {
      return Err(GenerateError::PanelizeConstraintExceeded {
        toolpath_id: toolpath_id.to_owned(),
        axis: "height",
        requested_mm: extent_y,
        maximum_mm: maximum.mm(),
      });
    }
  }
  for row in 0..params.rows {
    for column in 0..params.columns {
      let offset = cam_geom::Vec2::new(
        f64::from(column) * params.spacing_x.mm(),
        f64::from(row) * params.spacing_y.mm(),
      );
      for contour in contours {
        let copy = cam_geom::transform::translate(contour, offset).map_err(|source| {
          GenerateError::Geometry {
            toolpath_id: toolpath_id.to_owned(),
            source,
          }
        })?;
        moves.extend(
          cam_ops::profile(&cam_ops::ProfileRequest {
            contour: &copy,
            params: &profile_params,
            tool,
            safe_z,
            job,
          })
          .map_err(|source| GenerateError::Operation {
            toolpath_id: toolpath_id.to_owned(),
            source,
          })?,
        );
      }
    }
  }
  Ok(moves)
}

/// The `ToolSpec` the strategies take, built only from measured library data.
fn tool_spec(
  stored: &StoredTool,
  toolpath: &cam_model::Toolpath,
) -> Result<ToolSpec, GenerateError> {
  let toolpath_id = &toolpath.id;
  let tool = &stored.geometry.id;
  let missing = |field| GenerateError::MissingCuttingData {
    toolpath_id: toolpath_id.clone(),
    tool: tool.clone(),
    field,
  };

  let diameter = match stored.geometry.diameter {
    Some(diameter) if diameter.mm() > 0.0 => diameter,
    _ => return Err(missing("usable diameter")),
  };
  let feed_rate = stored.cutting.feed_rate.ok_or_else(|| missing("feed rate"))?;
  let plunge_rate = stored
    .cutting
    .plunge_rate
    .ok_or_else(|| missing("plunge rate"))?;
  let spindle_speed = stored
    .cutting
    .spindle_speed
    .ok_or_else(|| missing("spindle speed"))?;

  Ok(ToolSpec {
    number: toolpath.tool_number,
    diameter,
    included_angle: stored.geometry.included_angle,
    feed_rate,
    plunge_rate,
    spindle_speed,
  })
}

/// The footprint the tool sweeps, mapped from the kind the record declares, never guessed.
///
/// Every kind maps to the shape its own footprint is (G-GEO-07): a ball nose is a hemisphere, a
/// corner radius is a flat bottom with a fillet, a V-bit and a drill are cones, and the flat-ended
/// kinds are cylinders. A kind whose row does not carry the number its shape needs is **refused**,
/// naming the kind and the missing field — treating it as a cylinder would sweep a footprint
/// nobody measured.
fn tool_shape(
  stored: &StoredTool,
  diameter: Length,
  toolpath_id: &str,
) -> Result<ToolShape, GenerateError> {
  let geometry = &stored.geometry;
  let kind = ToolKind::of(geometry);
  let missing = |field| GenerateError::ToolShapeIncomplete {
    toolpath_id: toolpath_id.to_owned(),
    tool: geometry.id.clone(),
    kind: kind.label(),
    field,
  };
  Ok(match kind {
    ToolKind::FlatEndMill | ToolKind::Engraving | ToolKind::IsolationMill => {
      ToolShape::cylinder(diameter)
    }
    // A ball nose's tip radius is its diameter's half by definition, so the record's diameter is
    // all the shape needs — and `diameter` is already guaranteed present by `tool_spec`.
    ToolKind::BallNose => ToolShape::ball_nose(diameter),
    ToolKind::CornerRadius => {
      let tip_radius = geometry.tip_radius.ok_or_else(|| missing("tip radius"))?;
      ToolShape::corner_radius(diameter, tip_radius)
    }
    ToolKind::VBit => {
      let angle = geometry.included_angle.ok_or_else(|| missing("included angle"))?;
      ToolShape::v_bit(
        angle,
        geometry.flat_diameter.unwrap_or_else(|| Length::from_mm(0.0)),
      )
    }
    // A drill's point is a cone ending in a point: the same footprint a zero-width flat makes.
    ToolKind::Drill => {
      let angle = geometry.included_angle.ok_or_else(|| missing("included angle"))?;
      ToolShape::v_bit(angle, Length::from_mm(0.0))
    }
  })
}
