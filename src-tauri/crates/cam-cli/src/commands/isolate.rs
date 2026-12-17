//! Isolation routing: generate isolation G-code from a document's Isolation toolpaths.
//!
//! Finds every `Operation::Isolation` toolpath in the document, unites the copper contours of its
//! referenced entities, computes isolation passes (with `iso_type` and `keep_pours` selection), runs
//! the anti-gouge guard, and emits G-code through the post-processor.

use std::io::Write;
use std::path::PathBuf;

use cam_geom::Point2;
use cam_model::{Document, Operation};
use cam_move::{MoveStream, Segment, ToolShape};
use cam_ops::vbit_isolation_depth_mm;
use cam_post::{emit, parse_post, ProgramMeta};
use cam_units::Length;

use crate::{number, open, option_value, write_report, Failure};

pub(crate) struct Flags {
  pub(crate) document: Option<PathBuf>,
  post: Option<PathBuf>,
  out: Option<PathBuf>,
  tool_number: u32,
  diameter: Option<f64>,
  feed: f64,
  plunge: f64,
  spindle: u32,
  vbit_angle: Option<f64>,
  vbit_tip: Option<f64>,
}

pub(crate) fn isolate_args(rest: &[String]) -> Result<Flags, Failure> {
  let mut flags = Flags {
    document: None,
    post: None,
    out: None,
    tool_number: 1,
    diameter: None,
    feed: 100.0,
    plunge: 30.0,
    spindle: 18_000,
    vbit_angle: None,
    vbit_tip: None,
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
      "--vbit-angle" => {
        flags.vbit_angle = Some(number(rest, index, "--vbit-angle")?);
        index += 2;
      }
      "--vbit-tip" => {
        flags.vbit_tip = Some(number(rest, index, "--vbit-tip")?);
        index += 2;
      }
      other if other.starts_with('-') => {
        return Err(Failure::input(format!("unknown isolate option {other:?}")));
      }
      other => {
        if flags.document.is_some() {
          return Err(Failure::input("isolate takes exactly one document"));
        }
        flags.document = Some(PathBuf::from(other));
        index += 1;
      }
    }
  }

  Ok(flags)
}

/// `cam-cli isolate <document>`: isolation for the document's Isolation toolpaths.
pub fn run(rest: &[String]) -> Result<(), Failure> {
  let flags = isolate_args(rest)?;
  let path = flags
    .document
    .clone()
    .ok_or_else(|| Failure::input("isolate requires a document path"))?;
  let document = open(&path)?;
  isolate_document(
    &document,
    Some(&path),
    &flags,
    &mut std::io::stdout(),
    &mut std::io::stderr(),
  )
}

/// Isolate and emit for `document`, the one implementation of both routes (M10 invariant 1).
///
/// The subcommand hands it the document it opened and the path it read it from; a script hands it the
/// document its session holds and the path that document came from, when it has one. Reports and
/// emitted programs without `--out` go to `reports`, the `wrote …` notice of `--out` goes to
/// `notices`.
pub(crate) fn isolate_document(
  document: &Document,
  document_path: Option<&std::path::Path>,
  flags: &Flags,
  reports: &mut dyn Write,
  notices: &mut dyn Write,
) -> Result<(), Failure> {
  let diameter = flags
    .diameter
    .ok_or_else(|| Failure::input("isolate requires --diameter <mm>"))?;
  if diameter <= 0.0 {
    return Err(Failure::input("--diameter must be greater than zero"));
  }

  let (runs, total_moves) = isolation_runs(document, flags, diameter)?;

  let Some(post_path) = flags.post.clone() else {
    if flags.out.is_some() {
      return Err(Failure::input(
        "isolate --out writes the program, so it needs --post: without a post-processor the run \
         prints a report and writes no file",
      ));
    }
    let mut report = String::new();
    for run in &runs {
      report.push_str(&format!(
        "isolate {}: {} contour(s), {} move(s)\n",
        run.name,
        run.contours,
        run.moves.len()
      ));
    }
    report.push_str(&format!(
      "isolate: {} toolpath(s), {} move(s)\n",
      runs.len(),
      total_moves
    ));
    return write_report(reports, &report);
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
  emit_program(
    &stream,
    &post_path,
    flags.out.as_deref(),
    document_path,
    &document.setup,
    reports,
    notices,
  )
}

struct IsolationRun {
  name: String,
  contours: usize,
  moves: Vec<cam_move::Move>,
}

fn isolation_runs(
  document: &Document,
  flags: &Flags,
  diameter: f64,
) -> Result<(Vec<IsolationRun>, usize), Failure> {
  // The floor, the same policy this command already hands the travel routing above: the whole
  // machining pipeline compares at the policy's tolerance, so a sub-floor band here is a geometric
  // decision taken at a resolution no machine can hold, and it reaches the program (task 121 S4,
  // row D3). It shipped at `uniform(1.0e-6)`.
  let tolerance = cam_geom::TolerancePolicy::default();
  let mut runs = Vec::new();
  let mut total = 0usize;

  for toolpath in &document.toolpaths {
    let Operation::Isolation(params) = &toolpath.operation else {
      continue;
    };

    // Collect copper contours from referenced entities.
    let mut copper_contours = Vec::new();
    for entity_id in &toolpath.entity_ids {
      let Some(entity) = document.entity(entity_id.as_str()) else {
        return Err(Failure::input(format!(
          "isolation toolpath {:?} references unknown entity {:?}",
          toolpath.name, entity_id
        )));
      };
      let Some(contour) = entity.kind.as_contour() else {
        return Err(Failure::input(format!(
          "isolation toolpath {:?} entity {:?} is not a contour",
          toolpath.name, entity_id
        )));
      };
      copper_contours.push(contour.clone());
    }

    let copper = cam_ops::unite_copper(&copper_contours, tolerance)
      .map_err(|err| Failure::input(format!("isolation {:?}: {err}", toolpath.name)))?;

    // V-bit depth wiring (E3.3/E3.6): derive cut depth from V-bit geometry when provided.
    let cut_depth = match (flags.vbit_angle, flags.vbit_tip) {
      (Some(angle), Some(tip)) => vbit_isolation_depth_mm(diameter, angle, tip)
        .map_err(|err| Failure::input(format!("isolation {:?}: {err}", toolpath.name)))?,
      (Some(_), None) | (None, Some(_)) => {
        return Err(Failure::input(
          "V-bit depth derivation needs both --vbit-angle <deg> and --vbit-tip <mm>",
        ));
      }
      (None, None) => params.cut_depth.mm(),
    };

    // Anti-gouge guard runs inside isolation_moves against protected (united) copper.
    let moves = cam_ops::isolation_moves(
      &copper,
      diameter,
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
    .map_err(|err| Failure::input(format!("isolation {:?}: {err}", toolpath.name)))?;

    let contour_count = moves
      .iter()
      .filter(|m| matches!(m, cam_move::Move::Rapid { .. }))
      .count();
    total += moves.len();
    runs.push(IsolationRun {
      name: toolpath.name.clone(),
      contours: contour_count,
      moves,
    });
  }

  if runs.is_empty() {
    return Err(Failure::input(
      "isolate found no Isolation toolpaths in the document",
    ));
  }

  Ok((runs, total))
}

fn emit_program(
  stream: &MoveStream,
  post_path: &std::path::Path,
  out: Option<&std::path::Path>,
  document_path: Option<&std::path::Path>,
  setup: &cam_model::ProgramSetup,
  reports: &mut dyn Write,
  notices: &mut dyn Write,
) -> Result<(), Failure> {
  let post_text = std::fs::read_to_string(post_path)
    .map_err(|error| Failure::input(format!("{}: {error}", post_path.display())))?;
  let post = parse_post(&post_text)
    .map_err(|error| Failure::post(format!("{}: {error}", post_path.display())))?;
  let mut meta = ProgramMeta {
    dwell_s: setup.dwell,
    end: cam_post::end_park(setup.end_xy, setup.end_z, setup.safe_z),
    spindle_ccw: setup.spindle == cam_model::SpindleDirection::Ccw,
    ..ProgramMeta::default()
  };
  // A script's document may be untitled: then the naming fields stay at their empty default, which
  // is what a post that does not reference them already emits.
  if let Some(document_path) = document_path {
    meta.file_name = document_path
      .file_name()
      .map(|name| name.to_string_lossy().into_owned())
      .unwrap_or_else(|| document_path.display().to_string());
    meta.file_path = document_path.display().to_string();
  }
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
      write_report(
        notices,
        &format!(
          "wrote {} ({} line(s), {} block(s))\n",
          destination.display(),
          emitted.lines,
          emitted.blocks
        ),
      )?;
      Ok(())
    }
    None => reports
      .write_all(emitted.text.as_bytes())
      .and_then(|()| reports.flush())
      .map_err(|error| Failure::input(format!("cannot write the program: {error}"))),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use cam_model::{
    BoardSideUp, EntityKind, IsolationKind, IsolationParams, Job, Layer, LayerRole,
    MillingDirection, Operation, OriginCorner, Provenance, Side, Toolpath,
  };

  fn document(contours: Vec<cam_geom::Contour>) -> Document {
    let mut document = Document::new(Job {
      width: Length::from_mm(100.0),
      height: Length::from_mm(80.0),
      thickness: Length::from_mm(1.6),
      origin: OriginCorner::BottomLeft,
      side_up: BoardSideUp::Top,
    });
    let entities: Vec<cam_model::Entity> = contours
      .into_iter()
      .enumerate()
      .map(|(index, contour)| cam_model::Entity {
        id: format!("E{index}"),
        kind: EntityKind::Contour { contour },
        source: Provenance::default(),
      })
      .collect();
    let entity_ids: Vec<String> = entities.iter().map(|entity| entity.id.clone()).collect();
    document.layers.push(Layer {
      id: "L1".to_owned(),
      name: "L1".to_owned(),
      role: LayerRole::CopperTop,
      side: Side::Top,
      color: "#cc0000".to_owned(),
      visible: true,
      apertures: Vec::new(),
      source: Provenance::default(),
      entities,
    });
    document.toolpaths.push(Toolpath {
      id: "TP1".to_owned(),
      name: "Top isolation".to_owned(),
      entity_ids,
      tool_id: None,
      tool_number: 1,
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

  fn flags() -> Flags {
    Flags {
      document: None,
      post: None,
      out: None,
      tool_number: 1,
      diameter: Some(0.2),
      feed: 100.0,
      plunge: 30.0,
      spindle: 18_000,
      vbit_angle: None,
      vbit_tip: None,
    }
  }

  fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> cam_geom::Contour {
    cam_geom::Contour::from_points(
      &[
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
      ],
      true,
    )
    .expect("a closed rectangle")
  }

  #[test]
  fn the_isolation_pipeline_is_not_a_second_policy_below_the_floor() {
    // What this pins, measured. The copper the importer hands over can carry a five-micrometre
    // collinear split on a boundary. At the floor that split is still refused — and *not* because of
    // the comparison tolerance: `assemble` welds piece ends at the arrangement's resolution (one
    // micrometre) and this piece is five, so the walk sees a piece it cannot chain and the command
    // refuses by name instead of emitting a program that misses it. That is the same refusal at
    // `uniform(1e-6)`, which is why raising the CLI's policy to the floor cannot quietly swallow
    // geometry: the band that decides this case is the welding band, and it did not move (task 121
    // S4, row D3; task 118's split between comparison and resolution).
    let healed = document(vec![rectangle(10.0, 10.0, 30.0, 30.0)]);
    let (clean, total) =
      isolation_runs(&healed, &flags(), 0.2).expect("the healed copper isolates");
    assert_eq!(clean.len(), 1);
    assert!(
      total > 0,
      "the isolation toolpath of a plain rectangle is not empty"
    );

    let split_top_edge = document(vec![cam_geom::Contour::from_points(
      &[
        Point2::new(10.0, 10.0),
        Point2::new(30.0, 10.0),
        Point2::new(30.0, 30.0),
        Point2::new(20.000_005, 30.0),
        Point2::new(20.0, 30.0),
        Point2::new(10.0, 30.0),
      ],
      true,
    )
    .expect("a closed contour with a five-micrometre split")]);
    let error = match isolation_runs(&split_top_edge, &flags(), 0.2) {
      Ok(_) => panic!("a piece below the welding band is refused, not approximated"),
      Err(error) => error,
    };
    assert!(
      error.message.contains("arrangement"),
      "the refusal names the arrangement, got {}",
      error.message
    );
  }
}
