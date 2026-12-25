//! The open document as one G-code program: generation, assembly and emission.
//!
//! The chain is the product's own, not a copy of it: every toolpath goes through
//! [`cam_app::generate`], the streams are assembled into one [`MoveStream`], and the text is written
//! by the one emitter, [`cam_post::emit`] with [`cam_post::parse_post`] (`S9`). Nothing about the
//! `.pp` dialect lives here.
//!
//! # Paths come from the caller
//!
//! Both the post-processor and the output file are paths the caller supplies — in the app, the ones
//! the host's dialogs returned. No path is derived, imagined or defaulted here, and a refused emit
//! writes no file because the write starts only after the program exists as text.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use cam_model::Document;
use cam_move::MoveStream;
use cam_post::{emit, parse_post, Emitted, ProgramMeta};
use cam_store::tools::StoredTool;
use serde::{Deserialize, Serialize};

use crate::{AppRuntime, CommandErrorDto};

/// What the program commands need: the post-processor the host's dialog returned.
///
/// `None` is "none is selected", refused with its own words rather than defaulted to a built-in
/// dialect this command would have chosen for the operator.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgramRequest {
  /// Path of the `.pp` post-processor, as chosen in the host's open dialog.
  pub post_path: Option<String>,
}

/// The emitted program, as text and figures, for a caller that holds it rather than writes it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramDto {
  /// Payload schema tag.
  pub schema: String,
  /// The program itself.
  pub text: String,
  /// Number of output lines, as the emitter counted them.
  pub lines: usize,
  /// Number of blocks the emitter filled.
  pub blocks: usize,
  /// The machine time the program costs, in seconds, as [`cam_move::MoveStream::seconds_for`]
  /// computes it for the same stream the text was emitted from (O20, S16).
  pub total_time_s: f64,
  /// The distance the tool travels without cutting, in millimetres, as
  /// [`cam_move::MoveStream::travel_length`] measures it for the same stream (O20, S16).
  pub travel_mm: f64,
  /// The distance the tool cuts, in millimetres, as [`cam_move::MoveStream::cut_length`] has
  /// always measured it for the same stream (O20, S16).
  pub cut_mm: f64,
}

/// A program write: the post to emit through and the path the host's save dialog returned.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgramWriteRequest {
  /// Path of the `.pp` post-processor, as chosen in the host's open dialog.
  pub post_path: Option<String>,
  /// Destination of the program, as chosen in the host's save dialog.
  pub out_path: String,
}

/// What a write produced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramFileDto {
  /// Payload schema tag.
  pub schema: String,
  /// The file that now holds the program.
  pub path: String,
  /// Number of output lines, as the emitter counted them.
  pub lines: usize,
  /// Number of blocks the emitter filled.
  pub blocks: usize,
}

/// Emit the open document as a program and answer with its text and its figures.
pub fn program_impl(
  runtime: &AppRuntime,
  request: ProgramRequest,
) -> Result<ProgramDto, CommandErrorDto> {
  let (emitted, stream) = render(runtime, request.post_path.as_deref())?;
  Ok(ProgramDto {
    schema: "cam-program@2".to_owned(),
    text: emitted.text,
    lines: emitted.lines,
    blocks: emitted.blocks,
    // The figures are the assembled stream's own, the one the text was emitted from: the time
    // `seconds_for` computes for it, and the two halves of the distance it travels (O20, S16).
    total_time_s: stream.seconds_for(),
    travel_mm: stream.travel_length().mm(),
    cut_mm: stream.cut_length().mm(),
  })
}

/// Emit the open document and write the program to `out_path`.
///
/// The program is emitted as text first, so every refusal — no toolpath, no post, a toolpath that
/// cannot generate, a dialect that cannot express the motion — happens before the destination is
/// touched. The write itself is whole or not at all, the way `cam-cli` writes a program: a truncated
/// `.nc` beside a live job would read as a program and run short.
pub fn program_write_impl(
  runtime: &AppRuntime,
  request: ProgramWriteRequest,
) -> Result<ProgramFileDto, CommandErrorDto> {
  let (emitted, _stream) = render(runtime, request.post_path.as_deref())?;
  let destination = Path::new(&request.out_path);
  write_whole(destination, emitted.text.as_bytes()).map_err(|error| {
    CommandErrorDto::new(
      "program_write_failed",
      format!("{}: {error}", destination.display()),
    )
  })?;
  Ok(ProgramFileDto {
    schema: "cam-program-file@1".to_owned(),
    path: request.out_path,
    lines: emitted.lines,
    blocks: emitted.blocks,
  })
}

/// Generate every toolpath of the open document and emit the assembled stream.
///
/// The post is read and parsed **before** the generation loop, so a dialect that cannot be used is
/// refused without computing motion for it, and the program exists as text before any destination is
/// touched.
fn render(
  runtime: &AppRuntime,
  post_path: Option<&str>,
) -> Result<(Emitted, MoveStream), CommandErrorDto> {
  // The library is read through the same read-only path every other command uses, so the tool a
  // toolpath resolves to is the one the tool screen would show.
  let tools = crate::read_tool_library(runtime)?;
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  let document = state.app.document();
  if document.toolpaths.is_empty() {
    return Err(CommandErrorDto::new(
      "no_toolpaths",
      "the document holds no toolpath, so there is no program to emit",
    ));
  }
  let post_path = post_path.ok_or_else(|| {
    CommandErrorDto::new(
      "post_not_selected",
      "no post-processor is selected, so there is no dialect to emit the program in \u{2014} choose \
       a .pp file first",
    )
  })?;
  let post_text = resolve_post_text(post_path)?;
  let post = parse_post(&post_text)
    .map_err(|error| CommandErrorDto::new("post_invalid", format!("{post_path}: {error}")))?;

  let stream = assembled_stream(document, &tools)?;

  // The header names nothing: a document carries no name of its own in the model, and the runtime's
  // file path is host state, not document content. Naming the path here would make the same document
  // emit different text before and after its first save; leaving both fields empty keeps the program
  // a function of the document alone. The document's program setup travels beside those names: the
  // start dwell, the end park and the spindle direction are the emitter's inputs for the `G4`, the
  // final rapid and the header's `M4`. A park position is an XY position first, so an `end_xy` with
  // no `end_z` parks at the document's clearance height, and an `end_z` with no `end_xy` lifts or
  // drops to that Z at the tool's current XY (R1-002) — never silently dropped.
  let setup = &document.setup;
  let meta = ProgramMeta {
    dwell_s: setup.dwell,
    end: cam_post::end_park(setup.end_xy, setup.end_z, setup.safe_z),
    spindle_ccw: setup.spindle == cam_model::SpindleDirection::Ccw,
    ..ProgramMeta::default()
  };
  emit(&post, &stream, &meta)
    .map(|emitted| (emitted, stream))
    .map_err(|error| CommandErrorDto::new("program_emit_failed", error.to_string()))
}

/// The open document's assembled program as one stream: the walk every consumer shares.
///
/// [`render`] emits its text from this stream, [`program_impl`] publishes its figures, and the
/// simulation sweeps this same stream (S1, G-JOB-16). Sharing the function, not a copy of its
/// steps, is what keeps the simulated time and the emitted text from drifting apart: a feed rate
/// that changes one changes the other.
///
/// The walk over the document's toolpaths is the generation crate's own (O20, S14): each toolpath
/// goes through it in document order, so a clearing toolpath with `rest` on is held to the
/// clearing passes already cut on its layer and repeats no move they covered. An empty document
/// walks to an empty stream: the program refuses that for itself, while the simulation still has a
/// stock surface to show.
pub(crate) fn assembled_stream(
  document: &Document,
  tools: &[StoredTool],
) -> Result<MoveStream, CommandErrorDto> {
  let mut stream = cam_app::generate_document(document, Some(tools))
    .map_err(|error| CommandErrorDto::new("toolpath_generate_failed", error.to_string()))?
    .stream;
  // The document may ask for its toolpaths to be cut in travelling order rather than document
  // order (O18, S8): every segment here is a document toolpath, so the whole stream is reordered.
  // The ordering is a pure function of the geometry, so two runs agree byte for byte (A9).
  if document.setup.optimize_order {
    stream.segments = cam_move::ordered_by_proximity(stream.segments);
  }
  Ok(stream)
}

/// The text of the post the caller named: an embedded dialect when the path addresses one by its
/// `builtin:` id (`cam_post::BUILTIN_PATH_PREFIX`, 148 T2, S4), the file's text otherwise.
///
/// A plain path keeps exactly its old behavior — read, then `parse_post` refuses what the dialect
/// cannot parse, naming the file — so the catalog's addresses are the one addition, not a second
/// validation path.
fn resolve_post_text(post_path: &str) -> Result<String, CommandErrorDto> {
  if let Some(text) = cam_post::builtin_post(post_path) {
    return Ok(text.to_owned());
  }
  fs::read_to_string(post_path)
    .map_err(|error| CommandErrorDto::new("post_unreadable", format!("{post_path}: {error}")))
}

/// The write's attempt counter, so two writes in the same process and the same nanosecond still pick
/// different temporary names.
static TEMPORARY_ATTEMPT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Write `bytes` to `destination` through a temporary sibling, then rename it into place.
///
/// `pub(crate)` because the host's other file writes — the document export and the view capture
/// (148 T1) — need exactly this, and there is one write, not one per command: a truncated `.dxf` or
/// a half-written `.png` beside the file the operator chose fails the same way a truncated `.nc`
/// does.
///
/// The temporary is unique per attempt and **created**, never opened: `create_new` fails rather than
/// truncating an existing file, so a stale temporary from an earlier failed save, or any other file
/// that happens to sit beside the destination, is never written to and never consumed by the rename.
/// Only the destination the caller chose is overlaid, and only once the whole payload is in the
/// temporary; every failure removes the temporary it created.
pub(crate) fn write_whole(destination: &Path, bytes: &[u8]) -> std::io::Result<()> {
  let (temporary, mut file) = create_temporary(destination)?;
  let written = file
    .write_all(bytes)
    .and_then(|()| file.flush());
  drop(file);
  if let Err(error) = written {
    let _ = fs::remove_file(&temporary);
    return Err(error);
  }
  fs::rename(&temporary, destination).inspect_err(|_| {
    let _ = fs::remove_file(&temporary);
  })
}

/// Create a fresh, exclusive temporary beside `destination` and answer with its path and handle.
///
/// The name is not a function of the destination: it carries the process, the nanosecond and the
/// attempt, so it is unique per attempt. A name that is already taken is left exactly as it is — the
/// next candidate is tried instead of failing or reusing it.
fn create_temporary(destination: &Path) -> std::io::Result<(PathBuf, fs::File)> {
  let file_name = destination.file_name().ok_or_else(|| {
    std::io::Error::new(
      std::io::ErrorKind::InvalidInput,
      "destination has no file name",
    )
  })?;
  let directory = destination.parent().unwrap_or_else(|| Path::new("."));
  loop {
    let attempt = TEMPORARY_ATTEMPT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .map(|elapsed| elapsed.as_nanos())
      .unwrap_or_default();
    let mut name = std::ffi::OsString::from(".");
    name.push(file_name);
    name.push(format!(".{}-{nanos}-{attempt}.tmp", std::process::id()));
    let candidate = directory.join(name);
    match fs::OpenOptions::new()
      .write(true)
      .create_new(true)
      .open(&candidate)
    {
      Ok(file) => return Ok((candidate, file)),
      Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
      Err(error) => return Err(error),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use cam_app::{generate, GenerateRequest};
  use cam_geom::Point2;
  use crate::{RuntimeState, SettingsDto};
  use cam_app::AppState;
  use cam_geom::Contour;
  use cam_model::{
    Board, BoardSideUp, Document, DrillingParams, Entity, EntityKind, IsolationKind,
    IsolationParams, Layer, LayerRole, MillingDirection, Operation, OriginCorner, Provenance, Side,
    SlotMode, SpindleDirection, Toolpath,
  };
  use cam_store::tools::{CuttingData, StoredTool, ToolGeometry, ToolKind, ToolLibrary};
  use cam_units::{Length, UnitSystem};
  use std::sync::Mutex;

  fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
      "camcraft-program-{name}-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("mkdir");
    directory
  }

  fn board() -> Board {
    Board {
      width: Length::from_mm(100.0),
      height: Length::from_mm(80.0),
      thickness: Length::from_mm(1.6),
      origin: OriginCorner::BottomLeft,
      side_up: BoardSideUp::Top,
    }
  }

  fn square() -> Contour {
    Contour::from_points(
      &[
        Point2::new(10.0, 10.0),
        Point2::new(30.0, 10.0),
        Point2::new(30.0, 20.0),
        Point2::new(10.0, 20.0),
      ],
      true,
    )
    .expect("a closed square")
  }

  fn document_with_isolation() -> Document {
    let mut document = Document::new(board());
    document.layers.push(Layer {
      id: "L1".into(),
      name: "top".into(),
      role: LayerRole::CopperTop,
      side: Side::Top,
      color: "#cc0000".into(),
      visible: true,
      apertures: Vec::new(),
      source: Provenance::default(),
      entities: vec![Entity {
        id: "E1".into(),
        kind: EntityKind::Contour { contour: square() },
        source: Provenance::default(),
      }],
    });
    document.toolpaths.push(Toolpath {
      id: "TP1".into(),
      name: "Top isolation".into(),
      entity_ids: vec!["E1".into()],
      tool_id: Some("G1".into()),
      tool_number: 7,
      operation: Operation::Isolation(IsolationParams {
        passes: 1,
        overlap: 0.0,
        direction: MillingDirection::Climb,
        kind: IsolationKind::Full,
        cut_depth: Length::from_mm(0.1),
        pass_depth: Length::ZERO,
        target_width: None,
        keep_pours: false,
      }),
    });
    document
  }

  /// Three toolpaths that a program cannot confuse with one another: each drills one hole, at a
  /// position no other hole shares, and each carries its own name.
  ///
  /// One hole per toolpath keeps the geometry of a segment exact and trivial — the drill tour of a
  /// single hole is that hole — so the coordinates the program writes are the ones this fixture
  /// states, and a program that skipped or reordered a toolpath cannot be mistaken for a correct one.
  fn document_with_three_holes() -> Document {
    let holes = [
      ("E1", "Hole A", 10.0, 10.0),
      ("E2", "Hole B", 40.0, 40.0),
      ("E3", "Hole C", 70.0, 60.0),
    ];
    let mut document = Document::new(board());
    document.layers.push(Layer {
      id: "L1".into(),
      name: "drills".into(),
      role: LayerRole::CopperTop,
      side: Side::Top,
      color: "#cc0000".into(),
      visible: true,
      apertures: Vec::new(),
      source: Provenance::default(),
      entities: holes
        .iter()
        .map(|(id, _, x, y)| Entity {
          id: (*id).into(),
          kind: EntityKind::Drill {
            center: Point2::new(*x, *y),
            diameter: Length::from_mm(0.2),
          },
          source: Provenance::default(),
        })
        .collect(),
    });
    document.toolpaths = holes
      .iter()
      .enumerate()
      .map(|(position, (id, name, _, _))| Toolpath {
        id: format!("TP{}", position + 1),
        name: (*name).to_owned(),
        entity_ids: vec![(*id).into()],
        tool_id: Some("G1".into()),
        tool_number: 7,
        operation: Operation::Drilling(DrillingParams {
          cut_depth: Length::from_mm(0.5),
          peck_depth: Length::from_mm(0.0),
          dwell: 0.0,
          slot_mode: SlotMode::Drill,
        }),
      })
      .collect();
    document
  }

  fn tool() -> StoredTool {
    tool_with_feed(100.0)
  }

  fn tool_with_feed(feed: f64) -> StoredTool {
    StoredTool {
      geometry: ToolGeometry {
        id: "G1".into(),
        name_format: "{Diameter}".into(),
        tool_type: ToolKind::IsolationMill.raw(),
        units: UnitSystem::Mm,
        diameter: Some(Length::from_mm(0.2)),
        included_angle: None,
        flat_diameter: None,
        num_flutes: Some(1),
        flute_length: Some(Length::from_mm(5.0)),
        tip_radius: None,
        shank_diameter: Some(Length::from_mm(3.175)),
        overall_length: Some(Length::from_mm(20.0)),
        custom_attributes: None,
       tol_min: None,
       tol_max: None,
       destination: None,
      },
      cutting: CuttingData {
        id: "C1".into(),
        rate_units: UnitSystem::Mm,
        feed_rate: Some(feed),
        plunge_rate: Some(30.0),
        spindle_speed: Some(18_000),
        stepdown: Some(Length::from_mm(0.05)),
        stepover: Some(Length::from_mm(0.1)),
        clear_stepover: Some(Length::from_mm(0.1)),
        tool_number: Some(7),
        notes: None,
      },
    }
  }

  /// Write a real library through the store's own writer.
  fn seed_library(directory: &Path, tools: &[StoredTool]) {
    let library = ToolLibrary::open(directory.join("tools.sqlite")).expect("open the library");
    for (position, tool) in tools.iter().enumerate() {
      library.put_geometry(&tool.geometry).expect("geometry");
      library.put_cutting_data(&tool.cutting).expect("cutting");
      library
        .link(
          &format!("link-{position}"),
          &tool.geometry.id,
          &tool.cutting.id,
          None,
          None,
        )
        .expect("link");
    }
  }

  fn runtime_with(directory: &Path, document: Document) -> AppRuntime {
    AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(document),
      path: None,
      extras: std::collections::BTreeMap::new(),
      data_dir: Some(directory.to_path_buf()),
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), std::sync::atomic::AtomicU8::new(crate::IMPORT_STAGE_IDLE))
  }

  /// A resolvable document: the isolation toolpath and a library tool with every measured feed.
  fn resolvable(directory: &Path) -> AppRuntime {
    seed_library(directory, &[tool()]);
    runtime_with(directory, document_with_isolation())
  }

  fn write_post(directory: &Path) -> PathBuf {
    let path = directory.join("grbl.pp");
    fs::write(&path, cam_post::GRBL_POST).expect("the post writes");
    path
  }

  /// A post that names the toolpath on every motion line.
  ///
  /// No shipped post references `[TOOLPATH_NAME]`, and only a tool change speaks of the tool number,
  /// so their text cannot say which toolpath produced a given motion line. This post adds that one
  /// reference to the move blocks; the command takes the post path from its caller, so this stays at
  /// the boundary `program_impl` already exposes.
  const NAMED_POST: &str = "\
+ A test post that names the toolpath each motion line belongs to.
POST_NAME = \"Named (mm) (*.nc)\"
FILE_EXTENSION = \"nc\"
UNITS = \"MM\"
LINE_ENDING = \"[10]\"
VAR X_POSITION = [X|C|X|1.3]
VAR Y_POSITION = [Y|C|Y|1.3]
VAR Z_POSITION = [Z|C|Z|1.3]
VAR FEED_RATE = [F|C|F|1.1]
VAR PLUNGE_RATE = [FP|C|F|1.1]
begin HEADER
\"G21 G90 G94 G17\"
begin INITIAL_RAPID_MOVE
\"G0[X][Y][Z] (TP:[TOOLPATH_NAME])\"
begin FIRST_RAPID_MOVE
\"G0[X][Y][Z] (TP:[TOOLPATH_NAME])\"
begin RAPID_MOVE
\"G0[X][Y][Z] (TP:[TOOLPATH_NAME])\"
begin PLUNGE_MOVE
\"G1[Z][FP] (TP:[TOOLPATH_NAME])\"
begin FIRST_FEED_MOVE
\"G1[X][Y][Z][F] (TP:[TOOLPATH_NAME])\"
begin FEED_MOVE
\"G1[X][Y][Z][F] (TP:[TOOLPATH_NAME])\"
begin RETRACT_MOVE
\"G0[Z] (TP:[TOOLPATH_NAME])\"
begin FOOTER
\"M30\"
";

  fn write_named_post(directory: &Path) -> PathBuf {
    let path = directory.join("named.pp");
    fs::write(&path, NAMED_POST).expect("the post writes");
    path
  }

  /// A post whose header prints the document metadata the emitter is given.
  ///
  /// No shipped post references these fields, so the save boundary cannot show through their text.
  /// This post makes the header report exactly what `program_impl` handed the emitter, which is how a
  /// document that has never been saved and the same document after its first save can be compared.
  const META_POST: &str = "\
+ A test post that prints the document metadata in its header.
POST_NAME = \"Meta (mm) (*.nc)\"
FILE_EXTENSION = \"nc\"
UNITS = \"MM\"
LINE_ENDING = \"[10]\"
VAR X_POSITION = [X|C|X|1.3]
VAR Y_POSITION = [Y|C|Y|1.3]
VAR Z_POSITION = [Z|C|Z|1.3]
VAR FEED_RATE = [F|C|F|1.1]
begin HEADER
\"FILE_NAME=[FILE_NAME]\"
\"FILE_PATHNAME=[FILE_PATHNAME]\"
begin FEED_MOVE
\"G1[X][Y][Z][F]\"
begin FOOTER
\"M30\"
";

  fn write_meta_post(directory: &Path) -> PathBuf {
    let path = directory.join("meta.pp");
    fs::write(&path, META_POST).expect("the post writes");
    path
  }

  /// Every motion line the named post emits, with the toolpath name it carries.
  fn named_motion_lines(text: &str) -> Vec<(String, String)> {
    text
      .lines()
      .filter_map(|line| {
        let start = line.find("(TP:")?;
        let end = line[start..].find(')')? + start;
        Some((line[start + 4..end].to_owned(), line.to_owned()))
      })
      .collect()
  }

  /// The assembly loop must walk every toolpath in document order and keep each one's segment, not
  /// just emit one toolpath's worth of motion.
  #[test]
  fn three_toolpaths_emit_their_own_motion_in_document_order() {
    let directory = scratch("three-toolpaths");
    seed_library(&directory, &[tool()]);
    let runtime = runtime_with(&directory, document_with_three_holes());
    let post = write_named_post(&directory);

    let program = program_impl(
      &runtime,
      ProgramRequest {
        post_path: Some(post.to_string_lossy().into_owned()),
      },
    )
    .expect("the program emits");

    let lines = named_motion_lines(&program.text);
    assert!(
      !lines.is_empty(),
      "the named post emits motion lines:\n{}",
      program.text
    );

    // Collapsing consecutive duplicates answers "which toolpaths, in what order": a toolpath the
    // loop skipped is absent, one it reordered appears out of turn, and one whose segment was lost
    // has no line of its own. All three are visible here without counting lines.
    let order: Vec<&str> = lines.iter().map(|(name, _)| name.as_str()).collect();
    let mut toolpaths_in_order: Vec<&str> = Vec::new();
    for name in &order {
      if toolpaths_in_order.last() != Some(name) {
        toolpaths_in_order.push(name);
      }
    }
    assert_eq!(
      toolpaths_in_order,
      ["Hole A", "Hole B", "Hole C"],
      "all three toolpaths are emitted once each, in document order and not interleaved:\n{}",
      program.text
    );

    // Each toolpath keeps its own geometry: the hole it drills is written on a line that names that
    // toolpath, exactly once, so no segment was dropped or swapped for another's motion.
    let expected = [
      ("Hole A", "X10.000Y10.000"),
      ("Hole B", "X40.000Y40.000"),
      ("Hole C", "X70.000Y60.000"),
    ];
    for (name, coordinate) in expected {
      let carrying: Vec<&str> = lines
        .iter()
        .filter(|(_, line)| line.contains(coordinate))
        .map(|(name, _)| name.as_str())
        .collect();
      assert_eq!(
        carrying,
        vec![name],
        "the hole at {coordinate} is cut once, by {name}:\n{}",
        program.text
      );
    }

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn the_same_document_emits_identical_program_text_before_and_after_its_first_save() {
    let directory = scratch("program-before-and-after-save");
    let runtime = resolvable(&directory);
    let post = write_meta_post(&directory);
    let request = || ProgramRequest {
      post_path: Some(post.to_string_lossy().into_owned()),
    };

    let before = program_impl(&runtime, request()).expect("the unsaved document emits");
    assert!(
      before.text.contains("FILE_NAME=") && before.text.contains("FILE_PATHNAME="),
      "the post prints the metadata the emitter was given:\n{}",
      before.text
    );

    let document_path = directory.join("board.cmc");
    crate::save_document_impl(
      &runtime,
      Some(document_path.to_string_lossy().into_owned()),
    )
    .expect("the document saves");

    let after = program_impl(&runtime, request()).expect("the saved document emits");

    assert_eq!(
      before, after,
      "a save changes where the document lives, not the program its content emits"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn a_resolvable_document_emits_the_same_non_empty_program_twice() {
    let directory = scratch("determinism");
    let runtime = resolvable(&directory);
    let post = write_post(&directory);
    let request = || ProgramRequest {
      post_path: Some(post.to_string_lossy().into_owned()),
    };

    let first = program_impl(&runtime, request()).expect("the program emits");
    let second = program_impl(&runtime, request()).expect("the program emits again");

    assert_eq!(first.schema, "cam-program@2");
    assert!(!first.text.is_empty(), "the program has text");
    assert!(first.text.contains("G1"), "the cut is in the program:\n{}", first.text);
    assert!(first.lines > 0, "the emitter counted output lines");
    assert_eq!(first, second, "emitting the same document twice is identical");

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn writing_a_program_creates_the_file_with_the_emitted_text() {
    let directory = scratch("write");
    let runtime = resolvable(&directory);
    let post = write_post(&directory);
    let post_path = post.to_string_lossy().into_owned();

    let emitted = program_impl(
      &runtime,
      ProgramRequest {
        post_path: Some(post_path.clone()),
      },
    )
    .expect("the program emits");

    let out = directory.join("board.nc");
    let out_path = out.to_string_lossy().into_owned();
    let written = program_write_impl(
      &runtime,
      ProgramWriteRequest {
        post_path: Some(post_path),
        out_path: out_path.clone(),
      },
    )
    .expect("the program writes");

    assert_eq!(written.schema, "cam-program-file@1");
    assert_eq!(written.path, out_path);
    assert_eq!(written.lines, emitted.lines);
    assert_eq!(written.blocks, emitted.blocks);
    assert_eq!(
      fs::read_to_string(&out).expect("the program file"),
      emitted.text,
      "the file holds exactly the text the emit command returned"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  // O20, S16 (G-JOB-15): a document with a toolpath publishes a total time and a travel and cut
  // distance, and the time is `seconds_for` of the same `MoveStream` within 1 ms. The proof is
  // staged at the boundary the page reads — the command's own answer — with the stream the
  // emission ran, so a published figure that drifted from the stream's own would fail here.
  #[test]
  fn the_program_publishes_the_stream_time_and_distances() {
    let directory = scratch("stats");
    let runtime = resolvable(&directory);
    let post = write_post(&directory);

    let program = program_impl(
      &runtime,
      ProgramRequest {
        post_path: Some(post.to_string_lossy().into_owned()),
      },
    )
    .expect("the program emits");

    assert!(program.total_time_s > 0.0, "a cutting program costs time");
    assert!(program.cut_mm > 0.0, "a cutting program cuts distance");
    assert!(
      program.travel_mm > 0.0,
      "the entry rapid and retract are travel"
    );

    // The time is the same stream's `seconds_for`, within 1 ms. The command answers both the
    // figure and the stream it was computed from only through its own assembly, so the strongest
    // witness at this boundary is the same document walked the same way.
    let tools = crate::read_tool_library(&runtime).expect("the library reads");
    let state = runtime.0.lock().expect("the state reads");
    let document = state.app.document();
    let expected = cam_app::generate_document(document, Some(&tools))
      .expect("the document generates")
      .stream
      .seconds_for();
    drop(state);
    let difference_ms = (program.total_time_s - expected).abs() * 1000.0;
    assert!(
      difference_ms < 1.0,
      "the published time is the stream's seconds_for within 1 ms: {program:?} vs {expected}"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  // S1 (G-JOB-16): the simulation and the emitted program come from the same `MoveStream`. Two
  // documents differ only in the feed rate of the tool they use; the program's published time and
  // the simulated stream's time must change by exactly the same factor, because they are the same
  // stream's `seconds_for`, not two walks that could drift apart.
  #[test]
  fn the_simulation_and_the_program_change_time_in_the_same_proportion_with_the_feed() {
    let slow_directory = scratch("feed-slow");
    let fast_directory = scratch("feed-fast");
    let post = write_post(&slow_directory);
    seed_library(&slow_directory, &[tool_with_feed(100.0)]);
    seed_library(&fast_directory, &[tool_with_feed(200.0)]);
    let slow = runtime_with(&slow_directory, document_with_isolation());
    let fast = runtime_with(&fast_directory, document_with_isolation());

    let simulated_time = |runtime: &AppRuntime| {
      let document = runtime
        .0
        .lock()
        .expect("the state reads")
        .app
        .document()
        .clone();
      let tools = crate::read_tool_library(runtime).expect("the library reads");
      crate::simulation::simulate(&document, &tools)
        .expect("the document simulates")
        .stream_time_s
    };
    let request = || ProgramRequest {
      post_path: Some(post.to_string_lossy().into_owned()),
    };
    let slow_program = program_impl(&slow, request()).expect("the slow program emits");
    let fast_program = program_impl(&fast, request()).expect("the fast program emits");
    let slow_sim = simulated_time(&slow);
    let fast_sim = simulated_time(&fast);

    assert_eq!(
      slow_program.total_time_s, slow_sim,
      "the program's time is the simulated stream's time"
    );
    assert_eq!(
      fast_program.total_time_s, fast_sim,
      "the program's time is the simulated stream's time"
    );
    assert!(
      fast_sim < slow_sim,
      "a higher feed makes the same stream cost less time: {fast_sim} vs {slow_sim}"
    );
    let simulated_ratio = slow_sim / fast_sim;
    let program_ratio = slow_program.total_time_s / fast_program.total_time_s;
    assert!(
      (simulated_ratio - program_ratio).abs() < 1e-12,
      "the feed changes both times by the same factor: simulated {simulated_ratio}, program {program_ratio}"
    );

    let _ = fs::remove_dir_all(&slow_directory);
    let _ = fs::remove_dir_all(&fast_directory);
  }

  /// The names present in `directory`, so a test can say what a save added or left behind.
  fn names_in(directory: &Path) -> std::collections::BTreeSet<String> {
    fs::read_dir(directory)
      .expect("the directory reads")
      .map(|entry| {
        entry
          .expect("an entry")
          .file_name()
          .to_string_lossy()
          .into_owned()
      })
      .collect()
  }

  /// A save must not touch a file the operator never pointed at, so a sibling that happens to carry
  /// the name the temporary used to be given is left as it is.
  #[test]
  fn a_pre_existing_sibling_temporary_survives_a_successful_write_unchanged() {
    let directory = scratch("sibling-temp");
    let runtime = resolvable(&directory);
    let post = write_post(&directory);
    let post_path = post.to_string_lossy().into_owned();
    let out = directory.join("board.nc");

    let mut sibling = out.as_os_str().to_owned();
    sibling.push(".tmp");
    let sibling = PathBuf::from(sibling);
    fs::write(&sibling, b"a sibling file the save never selected").expect("the sibling writes");
    let before = fs::read(&sibling).expect("the sibling before the save");

    let emitted = program_impl(
      &runtime,
      ProgramRequest {
        post_path: Some(post_path.clone()),
      },
    )
    .expect("the program emits");
    program_write_impl(
      &runtime,
      ProgramWriteRequest {
        post_path: Some(post_path),
        out_path: out.to_string_lossy().into_owned(),
      },
    )
    .expect("the program writes");

    assert_eq!(
      fs::read(&sibling).expect("the sibling after the save"),
      before,
      "the sibling file is untouched by a save that never selected it"
    );
    assert_eq!(
      fs::read_to_string(&out).expect("the program file"),
      emitted.text,
      "the destination the caller chose holds the program"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  /// The temporary the write goes through is not left in the operator's directory on success.
  #[test]
  fn a_successful_write_leaves_no_temporary_file_behind() {
    let directory = scratch("no-temp-left");
    let runtime = resolvable(&directory);
    let post = write_post(&directory);
    let out = directory.join("board.nc");
    let before = names_in(&directory);

    program_write_impl(
      &runtime,
      ProgramWriteRequest {
        post_path: Some(post.to_string_lossy().into_owned()),
        out_path: out.to_string_lossy().into_owned(),
      },
    )
    .expect("the program writes");

    let added: Vec<String> = names_in(&directory)
      .difference(&before)
      .cloned()
      .collect();
    assert_eq!(
      added,
      vec!["board.nc".to_owned()],
      "the save adds the destination and leaves no temporary beside it"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  // --- program setup (O16, S1-S4) -------------------------------------------------------------

  fn grbl_request(post: &Path) -> ProgramRequest {
    ProgramRequest {
      post_path: Some(post.to_string_lossy().into_owned()),
    }
  }

  /// S1 (G-JOB-04): the document's `safe_z` is the clearance the XY approach rapids and the retracts
  /// of the emitted program sit at; the one Z rapid down to the working clearance (0.5 mm above the
  /// stock top) is the only rapid below it, and the emitter never invents its own safe height.
  #[test]
  fn a_document_safe_z_of_2mm_reaches_every_rapid_and_retract() {
    let directory = scratch("setup-safe-z");
    seed_library(&directory, &[tool()]);
    let mut document = document_with_isolation();
    document.setup.safe_z = Length::from_mm(2.0);
    let runtime = runtime_with(&directory, document);
    let post = write_post(&directory);

    let program = program_impl(&runtime, grbl_request(&post)).expect("the program emits");

    let rapids: Vec<&str> = program
      .text
      .lines()
      .filter(|line| line.starts_with("G0"))
      .collect();
    assert!(
      !rapids.is_empty(),
      "the program has rapid and retract lines:\n{}",
      program.text
    );
    assert!(
      rapids
        .iter()
        .all(|line| line.contains("Z2.000") || line.contains("Z0.500")),
      "every rapid is at the document's 2 mm safe Z or the working clearance:\n{}",
      program.text
    );
    assert!(
      rapids.iter().any(|line| line.contains("Z2.000") && line.contains('X')),
      "the approach rapid sits at the document's 2 mm safe Z:\n{}",
      program.text
    );
    assert!(
      program.text.contains("G0Z2.000"),
      "the retract sits at the document's 2 mm safe Z:\n{}",
      program.text
    );
    assert!(
      program.text.contains("G0Z0.500\nG1Z-0.100F30.0"),
      "the feed plunge starts at the working clearance:\n{}",
      program.text
    );
    assert!(
      !program.text.contains("Z5.000"),
      "the default 5 mm safe Z is gone:\n{}",
      program.text
    );

    let _ = fs::remove_dir_all(&directory);
  }

  /// S2 (G-JOB-06): a one-second dwell emits exactly one `G4 P1` between the header and the first
  /// movement, and the block count grows by one.
  #[test]
  fn a_one_second_dwell_emits_one_g4_between_the_header_and_the_first_movement() {
    let directory = scratch("setup-dwell");
    seed_library(&directory, &[tool()]);
    let post = write_post(&directory);

    let mut document = document_with_isolation();
    document.setup.dwell = 1.0;
    let runtime = runtime_with(&directory, document);
    let program = program_impl(&runtime, grbl_request(&post)).expect("the program emits");

    let baseline =
      program_impl(&runtime_with(&directory, document_with_isolation()), grbl_request(&post))
        .expect("the undwell program emits");

    let lines: Vec<&str> = program.text.lines().collect();
    let spindle = lines
      .iter()
      .position(|line| *line == "M3 S18000")
      .expect("the header's spindle start");
    assert_eq!(
      lines.get(spindle + 1),
      Some(&"G4 P1"),
      "the dwell sits right after the header:\n{}",
      program.text
    );
    let first_movement = lines
      .iter()
      .position(|line| line.starts_with("G0") || line.starts_with("G1"))
      .expect("the program moves");
    assert_eq!(
      first_movement,
      spindle + 2,
      "the first movement follows the dwell:\n{}",
      program.text
    );
    assert_eq!(
      program.blocks,
      baseline.blocks + 1,
      "the dwell adds exactly one block\n{}",
      program.text
    );

    let _ = fs::remove_dir_all(&directory);
  }

  /// S3 (G-JOB-07): a declared end position produces one final rapid to it before the footer.
  #[test]
  fn a_declared_end_position_emits_one_final_rapid_before_the_footer() {
    let directory = scratch("setup-end");
    seed_library(&directory, &[tool()]);
    let mut document = document_with_three_holes();
    document.setup.end_xy = Some(Point2::new(10.0, 10.0));
    document.setup.end_z = Some(Length::from_mm(2.0));
    let runtime = runtime_with(&directory, document);
    let post = write_post(&directory);

    let program = program_impl(&runtime, grbl_request(&post)).expect("the program emits");

    let lines: Vec<&str> = program.text.lines().collect();
    let footer = lines
      .iter()
      .position(|line| *line == "M5")
      .expect("the footer's spindle stop");
    assert!(
      footer >= 1,
      "the footer has a motion line before it:\n{}",
      program.text
    );
    assert_eq!(
      lines[footer - 1], "G0X10.000Y10.000Z2.000",
      "the last motion before the footer is one rapid to the declared end position:\n{}",
      program.text
    );

    let _ = fs::remove_dir_all(&directory);
  }

  /// S4 (G-JOB-19): a declared CCW spindle starts it with `M4`, and nothing else in the program
  /// changes against the same document with a CW spindle.
  #[test]
  fn a_ccw_spindle_emits_m4_in_the_header_and_leaves_the_rest_of_the_program_unchanged() {
    let directory = scratch("setup-spindle");
    seed_library(&directory, &[tool()]);
    let post = write_post(&directory);

    let mut document = document_with_isolation();
    document.setup.spindle = SpindleDirection::Ccw;
    let ccw =
      program_impl(&runtime_with(&directory, document), grbl_request(&post)).expect("the ccw emits");
    let cw = program_impl(
      &runtime_with(&directory, document_with_isolation()),
      grbl_request(&post),
    )
    .expect("the cw emits");

    let ccw_lines: Vec<&str> = ccw.text.lines().collect();
    let cw_lines: Vec<&str> = cw.text.lines().collect();
    assert_eq!(ccw_lines.len(), cw_lines.len(), "{}", ccw.text);
    assert_eq!(ccw_lines[1], "M4 S18000", "{}", ccw.text);
    assert_eq!(cw_lines[1], "M3 S18000", "{}", cw.text);
    for (index, (ccw_line, cw_line)) in ccw_lines.iter().zip(cw_lines.iter()).enumerate() {
      if index == 1 {
        continue;
      }
      assert_eq!(
        ccw_line, cw_line,
        "line {index} changed with the spindle direction:\n{}",
        ccw.text
      );
    }

    let _ = fs::remove_dir_all(&directory);
  }

  /// B (R1-002): an `end_z` without an `end_xy` is a final Z rapid at the current XY, not a
  /// silently dropped parameter.
  #[test]
  fn an_end_z_without_an_end_xy_emits_one_final_z_rapid() {
    let directory = scratch("setup-end-z-only");
    seed_library(&directory, &[tool()]);
    let mut document = document_with_three_holes();
    document.setup.end_z = Some(Length::from_mm(2.0));
    let runtime = runtime_with(&directory, document);
    let post = write_post(&directory);

    let program = program_impl(&runtime, grbl_request(&post)).expect("the program emits");
    let lines: Vec<&str> = program.text.lines().collect();
    let footer = lines
      .iter()
      .position(|line| *line == "M5")
      .expect("the footer's spindle stop");
    assert!(footer >= 1, "{}", program.text);
    assert_eq!(
      lines[footer - 1], "G0Z2.000",
      "the last motion before the footer is one Z rapid to the declared end Z:\n{}",
      program.text
    );

    let _ = fs::remove_dir_all(&directory);
  }

  /// Every refusal must leave the destination absent, so a refusal is never reported as a write.
  fn assert_write_refused(
    runtime: &AppRuntime,
    directory: &Path,
    post_path: Option<String>,
    code: &str,
    message: &str,
  ) {
    let out = directory.join("refused.nc");
    let error = program_write_impl(
      runtime,
      ProgramWriteRequest {
        post_path,
        out_path: out.to_string_lossy().into_owned(),
      },
    )
    .expect_err("the write is refused");
    assert_eq!(error.code, code);
    assert_eq!(error.message, message);
    assert!(fs::metadata(&out).is_err(), "a refusal writes no file");
  }

  #[test]
  fn a_document_without_toolpaths_is_refused() {
    let directory = scratch("no-toolpaths");
    seed_library(&directory, &[tool()]);
    let runtime = runtime_with(&directory, Document::new(board()));
    let post = write_post(&directory);

    let error = program_impl(
      &runtime,
      ProgramRequest {
        post_path: Some(post.to_string_lossy().into_owned()),
      },
    )
    .expect_err("there is nothing to emit");
    assert_eq!(error.code, "no_toolpaths");
    assert_eq!(
      error.message,
      "the document holds no toolpath, so there is no program to emit"
    );

    assert_write_refused(
      &runtime,
      &directory,
      Some(post.to_string_lossy().into_owned()),
      "no_toolpaths",
      "the document holds no toolpath, so there is no program to emit",
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn a_program_without_a_selected_post_processor_is_refused() {
    let directory = scratch("no-post");
    let runtime = resolvable(&directory);

    let error = program_impl(
      &runtime,
      ProgramRequest { post_path: None },
    )
    .expect_err("there is no dialect to emit in");
    assert_eq!(error.code, "post_not_selected");
    assert_eq!(
      error.message,
      "no post-processor is selected, so there is no dialect to emit the program in — choose a \
       .pp file first"
    );

    assert_write_refused(
      &runtime,
      &directory,
      None,
      "post_not_selected",
      "no post-processor is selected, so there is no dialect to emit the program in — choose a \
       .pp file first",
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn a_toolpath_that_cannot_generate_propagates_the_generators_refusal() {
    let directory = scratch("generate");
    // The library tool has no feed rate: `cam-ops` requires one and `cam-app` refuses rather than
    // inventing it. The command must repeat that sentence, not replace it.
    let mut incomplete = tool();
    incomplete.cutting.feed_rate = None;
    seed_library(&directory, &[incomplete.clone()]);
    let document = document_with_isolation();
    // The sentence under test is the one the generator writes for the incomplete tool, so ask it.
    let tools = [incomplete.clone()];
    let expected = generate(GenerateRequest {
      document: &document,
      toolpath_id: "TP1",
      tools: Some(&tools),
    })
    .expect_err("the incomplete tool is refused");
    let expected = expected.to_string();
    assert!(
      expected.contains("TP1") && expected.contains("feed rate"),
      "the generator's own sentence names the toolpath and the field: {expected}"
    );
    let runtime = runtime_with(&directory, document);
    let post = write_post(&directory);

    let error = program_impl(
      &runtime,
      ProgramRequest {
        post_path: Some(post.to_string_lossy().into_owned()),
      },
    )
    .expect_err("the toolpath cannot generate");
    assert_eq!(error.code, "toolpath_generate_failed");
    assert_eq!(error.message, expected);

    assert_write_refused(
      &runtime,
      &directory,
      Some(post.to_string_lossy().into_owned()),
      "toolpath_generate_failed",
      &expected,
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn an_unreadable_post_is_refused_without_writing() {
    let directory = scratch("post-missing");
    let runtime = resolvable(&directory);
    let missing = directory.join("absent.pp");
    let message = format!(
      "{}: {}",
      missing.display(),
      fs::read_to_string(&missing)
        .expect_err("the post is absent")
    );

    let error = program_impl(
      &runtime,
      ProgramRequest {
        post_path: Some(missing.to_string_lossy().into_owned()),
      },
    )
    .expect_err("there is no post to parse");
    assert_eq!(error.code, "post_unreadable");
    assert_eq!(error.message, message);

    assert_write_refused(
      &runtime,
      &directory,
      Some(missing.to_string_lossy().into_owned()),
      "post_unreadable",
      &message,
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn an_unreachable_document_is_refused_without_writing() {
    let directory = scratch("poisoned");
    let runtime = resolvable(&directory);
    let post = write_post(&directory);

    // The app always owns a document (`AppRuntime` is built with one), so "there is no document" is
    // only reachable as a state that cannot be read: poison the runtime lock the way a panicking
    // command would and the emit must refuse rather than emit from nothing.
    let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      let _guard = runtime.0.lock().expect("the runtime lock is fresh");
      panic!("poison the runtime state");
    }));
    assert!(poisoned.is_err(), "the runtime state is poisoned");

    let error = program_impl(
      &runtime,
      ProgramRequest {
        post_path: Some(post.to_string_lossy().into_owned()),
      },
    )
    .expect_err("the state cannot be read");
    assert_eq!(error.code, "state_poisoned");

    assert_write_refused(
      &runtime,
      &directory,
      Some(post.to_string_lossy().into_owned()),
      "state_poisoned",
      "runtime state poisoned",
    );

    let _ = fs::remove_dir_all(&directory);
  }
}
