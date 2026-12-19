//! Non-copper clearing: generate NCC G-code from a document's NonCopperClear toolpaths (F4).
//!
//! Finds every `Operation::NonCopperClear` toolpath and emits the motion clearing it produces
//! through the post-processor. The derivation — the board envelope, the outline-versus-copper split,
//! the margin and the copper offset — is `cam_app::ncc`'s, the same function `cam_app::generate`
//! calls for the app's own clearing toolpaths. This command contributes the flags, the report and the
//! program around it, and no second reading of what "clear the non-copper" means.

use std::path::PathBuf;

use cam_geom::Point2;
use cam_model::{Document, Operation};
use cam_move::{MoveStream, Segment, ToolShape};
use cam_post::{emit, parse_post, ProgramMeta};
use cam_units::Length;

use crate::{number, open, option_value, write_report, Failure};

struct Flags {
  document: Option<PathBuf>,
  post: Option<PathBuf>,
  out: Option<PathBuf>,
  tool_number: u32,
  diameter: Option<f64>,
  feed: f64,
  plunge: f64,
  spindle: u32,
}

fn parse_flags(rest: &[String]) -> Result<Flags, Failure> {
  let mut flags = Flags {
    document: None,
    post: None,
    out: None,
    tool_number: 1,
    diameter: None,
    feed: 100.0,
    plunge: 30.0,
    spindle: 18_000,
  };

  let mut index = 0;
  while index < rest.len() {
    let flag = rest[index].as_str();
    match flag {
      "--post" => {
        flags.post = Some(PathBuf::from(option_value(rest, index, "--post")?));
        index += 2;
      }
      "--out" => {
        flags.out = Some(PathBuf::from(option_value(rest, index, "--out")?));
        index += 2;
      }
      "--tool" => {
        let value = option_value(rest, index, "--tool")?;
        flags.tool_number = value
          .parse::<u32>()
          .map_err(|_| Failure::input(format!("--tool expects a tool number, got {value:?}")))?;
        index += 2;
      }
      "--diameter" => {
        flags.diameter = Some(number(rest, index, "--diameter")?);
        index += 2;
      }
      "--feed" => {
        flags.feed = number(rest, index, "--feed")?;
        index += 2;
      }
      "--plunge" => {
        flags.plunge = number(rest, index, "--plunge")?;
        index += 2;
      }
      "--spindle" => {
        let value = option_value(rest, index, "--spindle")?;
        flags.spindle = value.parse::<u32>().map_err(|_| {
          Failure::input(format!("--spindle expects a speed in rpm, got {value:?}"))
        })?;
        index += 2;
      }
      other if other.starts_with('-') => {
        return Err(Failure::input(format!("unknown ncc option {other:?}")));
      }
      other => {
        if flags.document.is_some() {
          return Err(Failure::input("ncc takes exactly one document"));
        }
        flags.document = Some(PathBuf::from(other));
        index += 1;
      }
    }
  }

  Ok(flags)
}

struct NccRun {
  name: String,
  contours: usize,
  moves: Vec<cam_move::Move>,
  degraded: Option<String>,
}

/// `cam-cli ncc <document>`: non-copper clearing for the document's NonCopperClear toolpaths.
pub fn run(rest: &[String]) -> Result<(), Failure> {
  let flags = parse_flags(rest)?;
  let path = flags
    .document
    .clone()
    .ok_or_else(|| Failure::input("ncc requires a document path"))?;
  let document = open(&path)?;
  let diameter = flags
    .diameter
    .ok_or_else(|| Failure::input("ncc requires --diameter <mm>"))?;
  if diameter <= 0.0 {
    return Err(Failure::input("--diameter must be greater than zero"));
  }

  let (runs, total_moves) = ncc_runs(&document, diameter)?;

  let Some(post_path) = flags.post.clone() else {
    if flags.out.is_some() {
      return Err(Failure::input(
        "ncc --out writes the program, so it needs --post: without a post-processor the run \
         prints a report and writes no file",
      ));
    }
    let mut report = String::new();
    for run in &runs {
      let degraded = run
        .degraded
        .as_deref()
        .map(|reason| format!(" degraded: {reason}"))
        .unwrap_or_default();
      report.push_str(&format!(
        "ncc {}: {} contour(s), {} move(s){degraded}\n",
        run.name,
        run.contours,
        run.moves.len()
      ));
    }
    report.push_str(&format!(
      "ncc: {} toolpath(s), {} move(s)\n",
      runs.len(),
      total_moves
    ));
    return write_report(&mut std::io::stdout(), &report);
  };

  // The document's program setup is the clearance the stream's safe-Z references carry.
  let mut stream = MoveStream::new(document.setup.safe_z, Point2::new(0.0, 0.0));
  for run in runs {
    stream.segments.push(Segment {
      name: run.name,
      tool_number: flags.tool_number,
      tool: ToolShape::cylinder(Length::from_mm(diameter)),
      feed_rate: flags.feed,
      plunge_rate: flags.plunge,
      spindle_speed: flags.spindle,
      moves: run.moves,
    });
  }
  let stream = cam_ops::route_stream_around_exc_areas(
    &stream,
    &document.exc_areas,
    cam_geom::TolerancePolicy::default(),
  )
  .map_err(|e| Failure::input(format!("{e}")))?;
  emit_program(&stream, &post_path, flags.out.as_deref(), &path, &document.setup)
}

fn ncc_runs(document: &Document, diameter: f64) -> Result<(Vec<NccRun>, usize), Failure> {
  // The floor, the same policy this command already hands the travel routing above: the whole
  // machining pipeline compares at the policy's tolerance, so a sub-floor band here is a geometric
  // decision taken at a resolution no machine can hold, and it reaches the program (task 121 S4,
  // row D3). It shipped at `uniform(1.0e-6)`.
  let tolerance = cam_geom::TolerancePolicy::default();
  let mut runs = Vec::new();
  let mut history: Vec<cam_app::ncc::ClearedPass> = Vec::new();
  let mut total = 0usize;

  for toolpath in &document.toolpaths {
    let Operation::NonCopperClear(params) = &toolpath.operation else {
      continue;
    };

    // Rest machining (O20, S14) is held to the clearing passes already run in this loop, in
    // document order: each successful pass joins the history so a later toolpath with `rest` on
    // clears only what these left. A document with one clearing toolpath has no history, so its
    // rest flag changes nothing — the same rule the app's generation follows.
    let cleared = cam_app::ncc::clear_non_copper(
      document,
      toolpath,
      params,
      Length::from_mm(diameter),
      tolerance,
      &history,
    )
    .map_err(|error| {
      // The typed error belongs to the derivation; the words are the command's. A clearing failure
      // has always read `ncc <toolpath>: <kernel error>`, so it is mapped back here instead of
      // inheriting the derivation's longer wording.
      Failure::input(match error {
        cam_app::ncc::NccError::Geometry { toolpath, source } => {
          format!("ncc {toolpath:?}: {source}")
        }
        other => format!("ncc {other}"),
      })
    })?;

    total += cleared.moves.len();
    history.push(cam_app::ncc::ClearedPass {
      toolpath_id: toolpath.id.clone(),
      entity_ids: toolpath.entity_ids.clone(),
      layer_ids: cam_app::ncc::owning_layer_ids(document, &toolpath.entity_ids),
      contours: cleared.contours.clone(),
      diameter: diameter as f64,
    });
    runs.push(NccRun {
      name: toolpath.name.clone(),
      contours: cleared.contours.len(),
      moves: cleared.moves,
      degraded: cleared.degraded,
    });
  }

  if runs.is_empty() {
    return Err(Failure::input(
      "ncc found no NonCopperClear toolpaths in the document",
    ));
  }

  Ok((runs, total))
}

fn emit_program(
  stream: &MoveStream,
  post_path: &std::path::Path,
  out: Option<&std::path::Path>,
  document_path: &std::path::Path,
  setup: &cam_model::ProgramSetup,
) -> Result<(), Failure> {
  let post_text = std::fs::read_to_string(post_path)
    .map_err(|error| Failure::input(format!("{}: {error}", post_path.display())))?;
  let post = parse_post(&post_text)
    .map_err(|error| Failure::post(format!("{}: {error}", post_path.display())))?;
  let meta = ProgramMeta {
    file_name: document_path
      .file_name()
      .map(|name| name.to_string_lossy().into_owned())
      .unwrap_or_else(|| document_path.display().to_string()),
    file_path: document_path.display().to_string(),
    dwell_s: setup.dwell,
    end: cam_post::end_park(setup.end_xy, setup.end_z, setup.safe_z),
    spindle_ccw: setup.spindle == cam_model::SpindleDirection::Ccw,
    ..ProgramMeta::default()
  };
  let emitted = emit(&post, stream, &meta)
    .map_err(|error| Failure::post(format!("{}: {error}", post_path.display())))?;

  match out {
    Some(destination) => {
      let unique = format!(
        "tmp.{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
          .duration_since(std::time::UNIX_EPOCH)
          .map(|d| d.as_nanos())
          .unwrap_or(0)
      );
      let temporary = destination.with_extension(
        destination
          .extension()
          .and_then(|ext| ext.to_str())
          .map(|ext| format!("{ext}.{unique}"))
          .unwrap_or(unique),
      );
      std::fs::write(&temporary, emitted.text.as_bytes())
        .map_err(|error| Failure::input(format!("{}: {error}", temporary.display())))?;
      std::fs::rename(&temporary, destination).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        Failure::input(format!("{}: {error}", destination.display()))
      })?;
      eprintln!(
        "wrote {} ({} line(s), {} block(s))",
        destination.display(),
        emitted.lines,
        emitted.blocks
      );
      Ok(())
    }
    None => {
      use std::io::Write;
      let mut stdout = std::io::stdout().lock();
      stdout
        .write_all(emitted.text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|error| Failure::input(format!("cannot write the program: {error}")))
    }
  }
}

