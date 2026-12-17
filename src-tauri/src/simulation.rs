//! The open document's simulated surface, as the 3D preview paints it.
//!
//! The simulation is not a second authoring path: it sweeps the one [`MoveStream`] the program
//! emitter writes its text from (S1, G-JOB-16), over a heightfield of the document's stock. The
//! resulting field is meshed and projected by `cam-view`, and the projected triangles cross the
//! boundary as plain numbers so the window needs no geometry code of its own (S2, G-DOC-11).
//!
//! [`MoveStream`]: cam_move::MoveStream

use cam_app::Viewport;
use cam_model::Document;
use cam_move::Point3;
use cam_sim::{apply, Heightfield, DEFAULT_CELL};
use cam_store::tools::StoredTool;
use cam_units::Length;
use cam_view::{build_surface, Camera3d, SurfaceMesh};
use serde::Serialize;

use crate::{AppRuntime, CommandErrorDto};

/// The pixels the projected surface is laid out in: the preview's fixed drawing area.
const VIEWPORT_WIDTH: f64 = 800.0;
const VIEWPORT_HEIGHT: f64 = 600.0;

/// Decimation of the simulated lattice: every fourth grid line, so the payload is bounded by the
/// preview's resolution rather than by the job's cell count (`cam-view`'s S7 contract).
const STRIDE: usize = 4;

/// One projected vertex of the surface, in the preview's screen space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationVertexDto {
  /// Pixels from the left edge of the preview.
  pub x: f64,
  /// Pixels from the top edge of the preview.
  pub y: f64,
  /// Distance along the view axis, in millimetres: larger is farther from the eye.
  pub depth: f64,
}

/// The simulated surface of the open document, ready to paint.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationDto {
  /// Payload schema tag.
  pub schema: String,
  /// How many triangles the mesh holds: the figure `cam_output` summarises.
  pub triangle_count: usize,
  /// The machine time of the swept stream, in seconds, from the same `seconds_for` the program
  /// command publishes (S1).
  pub stream_time_s: f64,
  /// Movements the sweep walked.
  pub moves: usize,
  /// Rapids that ended below the material, which the sweep reports instead of hiding.
  pub crashes: usize,
  /// Projected vertices, in the mesh's lattice order.
  pub vertices: Vec<SimulationVertexDto>,
  /// Triangles as indices into [`SimulationDto::vertices`], farthest from the camera first.
  pub triangles: Vec<[usize; 3]>,
}

/// True when a document is open rather than the default empty one.
///
/// A drawing has layers, a program has toolpaths; the default document has neither, so there is
/// nothing to simulate and nothing has run.
pub(crate) fn has_document(document: &Document) -> bool {
  !document.layers.is_empty() || !document.toolpaths.is_empty()
}

/// The refusal for a simulation with no document to show.
fn no_document() -> CommandErrorDto {
  CommandErrorDto::new(
    "no_document",
    "no document is open, so there is no surface to simulate",
  )
}

/// Simulate the open document and answer its projected surface.
pub(crate) fn simulate_open_document(
  runtime: &AppRuntime,
) -> Result<SimulationDto, CommandErrorDto> {
  simulate_open_document_with(runtime, || {})
}

/// The command's body, with a probe the lock-scope test runs after the sweep.
#[cfg(test)]
pub(crate) fn simulate_open_document_probed(
  runtime: &AppRuntime,
  probe: impl FnOnce(),
) -> Result<SimulationDto, CommandErrorDto> {
  simulate_open_document_with(runtime, probe)
}

fn simulate_open_document_with(
  runtime: &AppRuntime,
  probe: impl FnOnce(),
) -> Result<SimulationDto, CommandErrorDto> {
  // Only the document crosses the lock: the generation, sweep, meshing and projection below are
  // the expensive part and run with the guard dropped, so the 3D preview never stalls another
  // state-dependent command. The tool library is read through the same read-only path the program
  // command uses, after the document lock is released.
  let (document, needs_tools) = {
    let state = runtime
      .0
      .lock()
      .map_err(|_| CommandErrorDto::state_poisoned())?;
    let document = state.app.document();
    (document.clone(), !document.toolpaths.is_empty())
  };
  if !has_document(&document) {
    return Err(no_document());
  }
  // A document with no toolpath needs no tool at all, and sweeping its empty stream still meshes
  // the stock.
  let tools = if needs_tools {
    crate::read_tool_library(runtime)?
  } else {
    Vec::new()
  };
  probe();
  simulate(&document, &tools)
}

/// Sweep `document`'s shared stream over its stock and project the surface.
pub(crate) fn simulate(
  document: &Document,
  tools: &[StoredTool],
) -> Result<SimulationDto, CommandErrorDto> {
  // One stream for the emitter and the simulation: the walk lives in `program`, not here.
  let stream = crate::program::assembled_stream(document, tools)?;
  let mut field = Heightfield::new(&document.board, Length::from_mm(DEFAULT_CELL))
    .map_err(|error| CommandErrorDto::new("simulation_grid_refused", error.to_string()))?;
  let removal = apply(&stream, &mut field);

  let camera = camera_for(document);
  let mesh = build_surface(&field, &camera, STRIDE);
  let (vertices, triangles) = project(&mesh, &camera);

  Ok(SimulationDto {
    schema: "cam-simulation@1".to_owned(),
    triangle_count: triangles.len(),
    stream_time_s: stream.seconds_for(),
    moves: removal.moves,
    crashes: removal.crashes.len(),
    vertices,
    triangles,
  })
}

/// A camera framing the document's stock: the orbit stays the preview's default three-quarter
/// view, and only the target and the distance follow the stock's own size.
fn camera_for(document: &Document) -> Camera3d {
  let board = &document.board;
  let (width, height, thickness) = (board.width.mm(), board.height.mm(), board.thickness.mm());
  let target = Point3::new(width / 2.0, height / 2.0, -thickness / 2.0);
  let mut camera = Camera3d::new(
    target,
    Viewport::new(VIEWPORT_WIDTH, VIEWPORT_HEIGHT),
  );
  let span = (width * width + height * height + thickness * thickness).sqrt();
  camera.distance = Length::from_mm(span.max(1.0));
  camera
}

/// Project every mesh vertex the camera can see, keeping the triangles whose three corners did.
///
/// A vertex behind the eye has no screen coordinate, so it is dropped and the triangles that used
/// it with it: the payload never carries an index into a vertex it did not send.
fn project(
  mesh: &SurfaceMesh,
  camera: &Camera3d,
) -> (Vec<SimulationVertexDto>, Vec<[usize; 3]>) {
  let mut remapped = vec![None; mesh.vertices.len()];
  let mut vertices = Vec::with_capacity(mesh.vertices.len());
  for (index, vertex) in mesh.vertices.iter().enumerate() {
    if let Some(screen) = camera.project(vertex.position) {
      remapped[index] = Some(vertices.len());
      vertices.push(SimulationVertexDto {
        x: screen.x,
        y: screen.y,
        depth: screen.depth,
      });
    }
  }
  let triangles = mesh
    .triangles
    .iter()
    .filter_map(|triangle| {
      Some([
        remapped[triangle[0]]?,
        remapped[triangle[1]]?,
        remapped[triangle[2]]?,
      ])
    })
    .collect();
  (vertices, triangles)
}
