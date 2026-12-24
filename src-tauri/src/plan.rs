//! The open document's machining plan, as one projected [`MoveStream`].
//!
//! The plan is a view of the very stream [`crate::program::assembled_stream`] emits G-code from and
//! [`crate::simulation::simulate`] sweeps over the stock (S2, G-JOB-16). Projecting that stream into
//! plain numbers lets the window draw the toolpaths as motion without carrying a geometry engine of
//! its own, and keeps the displayed time and distances identical to the program's figures.
//!
//! [`MoveStream`]: cam_move::MoveStream

use cam_move::{Move, MoveStream, Point3};
use serde::Serialize;

use crate::{AppRuntime, CommandErrorDto};

/// The payload's schema tag, published on the wire so the window can tell what it received.
pub const PLAN_SCHEMA: &str = "cam-plan@1";

/// One movement's kind, as the window draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanMoveKind {
  /// Positioning at rapid rate.
  Rapid,
  /// Cutting at feed rate, including arcs and helixes.
  Cut,
  /// Lift to clearance.
  Retract,
}

/// The circular part of an arc or helix, in document XY coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanArcDto {
  /// Arc centre in XY, in millimetres.
  pub center: [f64; 2],
  /// True for counter-clockwise.
  pub ccw: bool,
}

/// One movement in document coordinates, from where the tool stood to where it ends.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanMoveDto {
  /// How the tool travels.
  pub kind: PlanMoveKind,
  /// Starting position `[x, y, z]` in millimetres.
  pub from: [f64; 3],
  /// Ending position `[x, y, z]` in millimetres.
  pub to: [f64; 3],
  /// Circular centre and direction for [`Move::Arc`] and [`Move::Helix`], `None` otherwise.
  pub arc: Option<PlanArcDto>,
}

/// One segment of the assembled stream: a document toolpath and its moves.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanSegmentDto {
  /// The toolpath's own name.
  pub name: String,
  /// The tool number the emitter uses for tool changes.
  pub tool_number: u32,
  /// Moves in execution order.
  pub moves: Vec<PlanMoveDto>,
}

/// The open document's whole machining plan, ready for the window to draw.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanDto {
  /// Payload schema tag.
  pub schema: String,
  /// Segments in the order [`crate::program::assembled_stream`] produces them.
  pub segments: Vec<PlanSegmentDto>,
  /// Machine time in seconds, from [`cam_move::MoveStream::seconds_for`].
  pub time_s: f64,
  /// Cutting distance in millimetres, from [`cam_move::MoveStream::cut_length`].
  pub cut_mm: f64,
  /// Travel distance in millimetres, from [`cam_move::MoveStream::travel_length`].
  pub travel_mm: f64,
}

/// The same refusal the simulation command publishes when no document is open (its `no_document`
/// helper is private to `simulation`): matching its code and message keeps the shell's error
/// handling uniform for state-dependent commands.
fn no_document() -> CommandErrorDto {
  CommandErrorDto::new(
    "no_document",
    "no document is open, so there is no surface to simulate",
  )
}

/// Project the open document's assembled stream into the plan DTO.
pub(crate) fn plan_generate_impl(runtime: &AppRuntime) -> Result<PlanDto, CommandErrorDto> {
  // Only the document crosses the lock: generation and projection are the expensive part and run
  // with the guard dropped, the way `simulation::simulate_open_document` keeps other
  // state-dependent commands from stalling. The tool library is read through the same read-only
  // path `program.rs` uses, after the document lock is released.
  let document = {
    let state = runtime
      .0
      .lock()
      .map_err(|_| CommandErrorDto::state_poisoned())?;
    state.app.document().clone()
  };
  if !crate::simulation::has_document(&document) {
    return Err(no_document());
  }
  let tools = crate::read_tool_library(runtime)?;
  if document.toolpaths.is_empty() {
    return Err(CommandErrorDto::new(
      "no_toolpaths",
      "the document holds no toolpath, so there is no program to emit",
    ));
  }
  let stream = crate::program::assembled_stream(&document, &tools)?;
  Ok(project(&stream))
}

/// Project one assembled stream: every move carries the point the previous one ended at, starting
/// from the stream's entry point (home at clearance height), and the published figures are the
/// stream's own.
fn project(stream: &MoveStream) -> PlanDto {
  let mut from = [stream.home.x, stream.home.y, stream.safe_z.mm()];
  let mut segments = Vec::with_capacity(stream.segments.len());
  for segment in &stream.segments {
    let mut moves = Vec::with_capacity(segment.moves.len());
    for movement in &segment.moves {
      let move_dto = project_move(movement, from);
      from = move_dto.to;
      moves.push(move_dto);
    }
    segments.push(PlanSegmentDto {
      name: segment.name.clone(),
      tool_number: segment.tool_number,
      moves,
    });
  }
  PlanDto {
    schema: PLAN_SCHEMA.to_owned(),
    segments,
    time_s: stream.seconds_for(),
    cut_mm: stream.cut_length().mm(),
    travel_mm: stream.travel_length().mm(),
  }
}

/// `[x, y, z]` in millimetres, the same document units every geometry command uses.
fn point3_array(point: Point3) -> [f64; 3] {
  [point.x.mm(), point.y.mm(), point.z.mm()]
}

/// Project one stream move, carrying the position it starts from and the circular data it holds.
fn project_move(movement: &Move, from: [f64; 3]) -> PlanMoveDto {
  let to = point3_array(movement.destination());
  let (kind, arc) = match movement {
    Move::Rapid { .. } => (PlanMoveKind::Rapid, None),
    Move::Feed { .. } => (PlanMoveKind::Cut, None),
    Move::Arc { center, ccw, .. } | Move::Helix { center, ccw, .. } => (
      PlanMoveKind::Cut,
      Some(PlanArcDto {
        center: [center.x, center.y],
        ccw: *ccw,
      }),
    ),
    Move::Retract { .. } => (PlanMoveKind::Retract, None),
  };
  PlanMoveDto {
    kind,
    from,
    to,
    arc,
  }
}
