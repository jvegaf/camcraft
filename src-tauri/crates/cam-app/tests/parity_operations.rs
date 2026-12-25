//! The operations half of the parity oracle: what isolation and drilling cost on the corpus, compared
//! against the FlatCAM baseline (G-JOB-18).
//!
//! # What the two columns are, and why both are pinned
//!
//! `fixtures/baseline/<board>.json` is not this tree's measurement. It is **FlatCAM's**, taken by
//! `scripts/baseline/run.sh` (FlatCAM 1.3.6 on Python 3.14.4, recorded in each golden's `environment`
//! key) and read back by `scripts/baseline/compare.py`, which only ever compares FlatCAM against
//! FlatCAM. Nothing in `scripts/check.sh` runs an operation at all, so until this file a regression in
//! isolation or drilling had no name until somebody ran the FlatCAM harness by hand.
//!
//! A golden from another instrument cannot be the expected value of this tree's operation, so the
//! table here pins **two** columns per board, operation and metric: today's Camcraft number and the
//! FlatCAM number the committed golden carries. A run fails when either column moves away from its pin,
//! and the failure names the board, the operation and the metric. The distance between the columns is
//! printed on every run and never bounded: it is the measurement this wave exists to make visible, and
//! asserting it away would be the one thing the task forbids (S3). What the test refuses to do is
//! change a golden, an operation or a parameter to make that distance smaller.
//!
//! # How the Camcraft column is measured
//!
//! Through the product's own path and nothing else: `cam_import::import_folder` on a temporary copy of
//! the board's `top.gbr` and `drill.drl` (the two artefacts `scripts/baseline/collect.py` names in
//! `OPERATION_SOURCES`), then `cam_app::generate` on a toolpath authored over what was imported —
//! isolation on the top layer's contours, drilling per distinct hole diameter. The parameters come from
//! the golden's own `operation_parameters`, so the two columns were measured with the same job.
//!
//! # The four metrics
//!
//! `moves` is every `Move` the stream carries; `cut_moves` are `Feed`/`Arc`/`Helix` and `travel_moves`
//! are `Rapid`/`Retract`, which is FlatCAM's own cut/travel split of `CNCjob.gcode_parsed`;
//! `path_mm` is the XY length of **every** move, cut and travel alike, because that is what
//! `scripts/baseline/flatcam_measure.py`'s `moves_of` sums (a drill program's `path_mm` is almost all
//! travel, and counting only the plunges would report the same job as zero). The cutting half reuses
//! [`cam_move::MoveStream::cut_length`], so the one place this tree measures an arc as its chord and
//! FlatCAM as its true arc is the tree's existing convention and not a second rule invented here.
//!
//! Counts compare exactly; `path_mm` compares with the relative `1e-9` `scripts/baseline/compare.py`
//! uses for its own floats (`RELATIVE_EPSILON`), relative and not absolute because a whole board's path
//! is a sum of hundreds of segments.
//!
//! # The parameters the golden records that this tree cannot take
//!
//! `operation_parameters.isolation.z_move` (2 mm) and `operation_parameters.drill.toolchange_z` (30 mm)
//! are **not expressible** through the public API of this comparison: the golden's Z-move height is
//! only the isolation pass's own clearance picture — `cam_app::generate` takes the document's
//! `setup.safe_z` (default 5 mm, `cam_model::DEFAULT_SAFE_Z_MM`), not a per-operation Z — and nothing
//! in `cam_model`/`cam_move` models a tool-change height. No substitute value is passed in their
//! place. They are read from the golden and printed with the table so the gap stays visible, and
//! neither can reach the four compared metrics: both are Z heights of positioning moves, and the metrics
//! count moves and measure XY length. (`isolation.overlap` is the golden's percentage — `15.0` — and the
//! model takes the fraction, `0.15`; `z_cut`/`drill_z` are recorded negative and `cut_depth` is a
//! positive magnitude. Those are unit conventions, not substitute parameters.)
//!
//! Feed rates the golden does **not** record are taken from `cam-cli`'s own documented defaults
//! (`spindle_speed: 18_000`, `plunge_rate: 30.0` for isolation), never invented here; drilling's Z feed
//! is the golden's `feedrate_z`, and its XY feed is never used because a point-drill program has no XY
//! cutting move.
//!
//! # Two columns, and what each row is worth today
//!
//! Every row is pinned; not every row carries a number, because this tree does not measure every
//! operation on every board yet. That is the finding, and the table states it rather than a zero:
//!
//! * **Isolation — refused on all six boards, five of them after the import.** Only
//!   `substitute-easyeda`'s `top.gbr` is refused by the import now: the repair the kernel gained (task
//!   141 T4) reads `kicad-4l-pours`' and `substitute-eagle`'s top layers, so those two stopped being
//!   import refusals and became operation refusals. The five boards that hand a top layer to the
//!   operation refuse there for four distinct reasons: the kernel cannot offset the arrangement at this
//!   tolerance (`kicad-2l-simple`), meets a degenerate arc (`kicad-4l-pours`, `substitute-altium`),
//!   cannot chain its swept cut closed (`kicad-large-pours`), or cannot chain the arrangement itself
//!   closed (`substitute-eagle`). The refused import still carries the stage that refused the file —
//!   `parse`, or `composition` — and the refusal that proves it, so a reader refusal stays
//!   distinguishable from a failure to build the image out of what the reader accepted (S11); one board
//!   of the corpus carries the composition half, and a file written in the test carries the parse half.
//!   Each row carries the tree's own words, so a change of state — a refusal becoming a measurement, a
//!   different refusal, or the same file refused at the other stage — is a named drift and not silence.
//! * **Drilling — measured on two boards, a verdict on four.** The four verdicts are the slot gap:
//!   their `drill.drl` carries slot features, and a `Drilling` toolpath refuses a `Slot` entity
//!   (`generate.rs:547`, C-JOB-29 / G-JOB-13). Measuring only the holes would be a number for a job
//!   nobody runs and not the job FlatCAM measured, so those rows carry the verdict instead.
//!
//! Where both columns do carry numbers, the distance is worth reading: the cut count agrees exactly
//! (`kicad-large-pours` 251, `substitute-easyeda` 165) while this tree travels twice per hole and its
//! `path_mm` is 27-30 % of FlatCAM's — its drilling tour is shorter, which is the property F2's
//! ordering exists to beat, and the table is where that claim stops being an assumption.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicU64, atomic::Ordering, OnceLock};

use cam_app::generate::{generate, GenerateRequest};
use cam_import::{import_folder, FolderImport, ImportOptions};
use cam_model::{
  Document, DrillingParams, EntityKind, IsolationKind, IsolationParams, LayerRole, MillingDirection,
  Operation, SlotMode, Toolpath,
};
use cam_move::{Move, MoveStream, Point3};
use cam_store::tools::{CuttingData, StoredTool, ToolGeometry, ToolKind};
use cam_units::{Angle, Length, UnitSystem};
use serde_json::Value;

/// The fixed corpus of E0.5: a board directory appearing or vanishing is a diff to argue with, exactly
/// as `scripts/baseline/compare.py` argues it, not a quietly smaller comparison.
const BOARDS: [&str; 6] = [
  "kicad-2l-simple",
  "kicad-4l-pours",
  "kicad-large-pours",
  "substitute-altium",
  "substitute-eagle",
  "substitute-easyeda",
];

/// The four metrics, in the order the table prints them.
const METRICS: [&str; 4] = ["moves", "cut_moves", "travel_moves", "path_mm"];

/// `scripts/baseline/compare.py`'s relative epsilon, borrowed rather than retuned: a whole board's path
/// is a sum of hundreds of segments, so an absolute epsilon would be a different rule per board size.
const RELATIVE_EPSILON: f64 = 1e-9;

/// `cam-cli`'s documented defaults for the values the golden does not record (`drill.rs`, `isolate.rs`):
/// isolation's plunge rate, and the XY feed a drilling tool needs to exist at all. Neither can reach a
/// compared metric — a point-drill program emits no XY cutting move, and a spindle speed is not a move.
const DEFAULT_SPINDLE_SPEED: u32 = 18_000;
const DEFAULT_ISOLATION_PLUNGE_RATE: f64 = 30.0;
const DEFAULT_XY_FEED_RATE: f64 = 100.0;

/// The four metrics of one operation on one board.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Counts {
  moves: u64,
  cut_moves: u64,
  travel_moves: u64,
  path_mm: f64,
}

impl Counts {
  fn metric(&self, metric: &str) -> Option<f64> {
    match metric {
      "moves" => Some(self.moves as f64),
      "cut_moves" => Some(self.cut_moves as f64),
      "travel_moves" => Some(self.travel_moves as f64),
      "path_mm" => Some(self.path_mm),
      _ => None,
    }
  }
}

/// Which stage of the import refused `top.gbr`. Two different defects with two different owners: a
/// reader that cannot read the file, and a reader that read it and could not build its image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
  /// The file was refused while it was being read, so no command stream was ever produced.
  Parse,
  /// The file was read and the commands could not be composed into geometry.
  Composition,
}

/// Why an operation could not be measured on a board. A verdict is not a zero: it names the defect.
#[derive(Clone, Debug, PartialEq)]
enum Verdict {
  /// This tree's import refuses `top.gbr`, so there is no top layer and no isolation to run. The stage
  /// names which half of the import refused it, and the error is the refusal that proves it.
  RefusesTop {
    /// Which stage refused the file.
    stage: Stage,
    /// The refusal, verbatim from the import.
    error: String,
  },
  /// `drill.drl` carries slot features, which a `Drilling` toolpath rejects (C-JOB-29, G-JOB-13).
  SlotsNotMachinable {
    /// How many slot features the import produced.
    slots: usize,
  },
  /// The operation itself refused, in its own words.
  Refused {
    /// The refusal, verbatim from the generator.
    reason: String,
  },
}

impl Verdict {
  /// How a message names this verdict. The pin holds the verdict itself, not this label: a refusal that
  /// changes its words is a diff to review, not a state that changed silently.
  fn kind(&self) -> &'static str {
    match self {
      Self::RefusesTop { stage, .. } => match stage {
        Stage::Parse => "top.gbr is refused while parsing it",
        Stage::Composition => "top.gbr is refused while composing its image",
      },
      Self::SlotsNotMachinable { .. } => {
        "drill slots are not machinable from the document (C-JOB-29, G-JOB-13)"
      }
      Self::Refused { .. } => "the operation refuses",
    }
  }

  fn detail(&self) -> String {
    match self {
      Self::RefusesTop { error, .. } => format!("{}: {error}", self.kind()),
      Self::SlotsNotMachinable { slots } => format!("{}: {slots} slot feature(s)", self.kind()),
      Self::Refused { reason } => format!("{}: {reason}", self.kind()),
    }
  }
}

/// The refusal of a board's `top.gbr`, as the folder import wrote it down: which stage refused it, and
/// the refusal that proves it.
///
/// `cam_import::import_folder` reports a layer it could not build as one warning of a fixed shape,
/// `<path>: recognized as <role>/<side> but skipped: <error>` (the `Err(message)` arm of its per-layer
/// outcome), so the proof of the stage is the error inside that warning. The path it names is the
/// scratch copy's, so only the error is kept and only the error is pinned.
fn top_refusal(imported: &FolderImport) -> Option<(Stage, String)> {
  const REFUSED_TOP: &str = "top.gbr: recognized as CopperTop/Top but skipped: ";
  imported
    .warnings
    .iter()
    .find_map(|warning| {
      warning
        .find(REFUSED_TOP)
        .map(|at| &warning[at + REFUSED_TOP.len()..])
    })
    .map(|error| (stage_of(error), error.to_owned()))
}

/// Which stage refused the file, read from the refusal itself.
///
/// Both stages arrive through the same warning, so the stage is read from where `cam-gerber` says the
/// refusal was made. `line 0` is a refusal the reader reached once the whole file had been read: it
/// then knows the command whose material it could not place, or the image it could not represent, and
/// not the source line, so every refusal the image builder raises is written at `line 0` —
/// `combine_into` is the shape of them, including one that names no command at all for an aperture the
/// command stream never selected. A refusal that carries a source line is one the reader raised while
/// reading, and that line is 1-based because `parse` numbers the lines as it goes. A message that stops
/// carrying the marker it is pinned with changes the pinned verdict, so it is a diff somebody reviews
/// and not a silent reclassification.
fn stage_of(error: &str) -> Stage {
  if error.starts_with("line 0: ") {
    Stage::Composition
  } else {
    Stage::Parse
  }
}

/// One board's operation row: the number, or the reason there is none.
#[derive(Clone, Debug, PartialEq)]
enum Row {
  Counts(Counts),
  Verdict(Verdict),
}

impl Row {
  fn kind(&self) -> String {
    match self {
      Self::Counts(counts) => format!("{} moves", counts.moves),
      Self::Verdict(verdict) => verdict.detail(),
    }
  }
}

/// `"isolation"` and `"drill"`: the two operations, keyed as the golden keys them.
const OPERATIONS: [&str; 2] = ["isolation", "drill"];

/// The parameters the golden recorded the operations with, read from the golden so both columns were
/// measured with the same job. `z_move_mm` and `toolchange_z_mm` are carried only to be printed: they
/// have no home in the public API (see the module documentation).
struct Parameters {
  isolation_diameter_mm: f64,
  isolation_passes: u32,
  isolation_overlap: f64,
  isolation_cut_depth_mm: f64,
  isolation_feed_rate: f64,
  drill_cut_depth_mm: f64,
  drill_plunge_rate: f64,
  z_move_mm: f64,
  toolchange_z_mm: f64,
}

/// A committed golden, as this test reads it: the four metrics of both operations and the parameters.
struct Golden {
  isolation: Counts,
  drill: Counts,
  parameters: Parameters,
}

impl Golden {
  fn row(&self, operation: &str) -> &Counts {
    match operation {
      "isolation" => &self.isolation,
      "drill" => &self.drill,
      other => panic!("{other:?} is not one of {OPERATIONS:?}"),
    }
  }
}

/// The pinned columns of one board's operation, or the same two columns as the run just left them.
#[derive(Clone, Debug, PartialEq)]
struct Columns {
  board: &'static str,
  operation: &'static str,
  /// Today's Camcraft measurement: a number, or the verdict that says why there is none.
  camcraft: Row,
  /// The FlatCAM number the committed golden carries.
  flatcam: Counts,
}

/// One column of one metric that no longer reads what it is pinned to.
#[derive(Clone, Debug, PartialEq)]
struct Drift {
  board: &'static str,
  operation: &'static str,
  metric: &'static str,
  column: Column,
  pinned: String,
  today: String,
}

/// Which of the two pinned columns drifted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Column {
  Camcraft,
  Flatcam,
}

impl Column {
  fn name(self) -> &'static str {
    match self {
      Self::Camcraft => "Camcraft",
      Self::Flatcam => "FlatCAM golden",
    }
  }
}

// ---------------------------------------------------------------------------------------------
// The pinned table. Both columns are pinned on purpose; see the module documentation.
// ---------------------------------------------------------------------------------------------

/// What each column read when this oracle was written.
///
/// The Camcraft column is pinned **verbatim**, verdicts included: a refusal that changes its reason, or
/// a count that changes at all, is a diff somebody reviews rather than a state that changed silently.
/// The FlatCAM column is the committed golden's own number, pinned here so that a re-pin of
/// `fixtures/baseline/` is a diff this oracle forces into the open instead of a baseline that moved
/// under it.
fn pins() -> Vec<Columns> {
  let flatcam = |moves: u64, cut_moves: u64, travel_moves: u64, path_mm: f64| Counts {
    moves,
    cut_moves,
    travel_moves,
    path_mm,
  };
  let measured = |moves: u64, cut_moves: u64, travel_moves: u64, path_mm: f64| {
    Row::Counts(Counts {
      moves,
      cut_moves,
      travel_moves,
      path_mm,
    })
  };
  // The four refusals the isolation rows carry from `generate`, word for word. `REVISITS` and
  // `SWEPT_CUT` are one kernel refusal reached by two callers — the arrangement itself, and the
  // anti-gouge guard's swept cut — and they are kept apart instead of one absorbing the other.
  const ARRANGEMENT: &str = "toolpath \"isolation\" cannot be generated: the tool does not fit: edit \
     refused: the arrangement is finer than the tolerance can resolve";
  const SWEPT_CUT: &str = "toolpath \"isolation\" cannot be generated: the tool does not fit: anti-gouge \
     guard could not build swept cut: edit refused: the arrangement revisits a piece, so its pieces \
     cannot be chained closed";
  const ARC: &str = "toolpath \"isolation\" cannot be generated: the tool does not fit: degenerate arc: \
     consecutive vertices coincide";
  const REVISITS: &str = "toolpath \"isolation\" cannot be generated: the tool does not fit: edit \
     refused: the arrangement revisits a piece, so its pieces cannot be chained closed";

  // The refusal the import carries instead, for the one board of the corpus it carries it for: the
  // error inside its layer warning, word for word. It names the command whose material could not be
  // placed and was written at `line 0`, which is what makes it a refusal to *compose* and not to read —
  // see [`stage_of`].
  const EASYEDA_TOP: &str = "line 0: command 837: polarity could not be applied: edit refused: the \
     arrangement is finer than the tolerance can resolve; the batch refused the merge of commands 481 \
     and 679";

  let refused_at_composition = |error: &str| {
    Row::Verdict(Verdict::RefusesTop {
      stage: Stage::Composition,
      error: error.to_owned(),
    })
  };

  let mut pins = Vec::new();
  for (board, operation, camcraft, golden) in [
    // Isolation: refused on every board of the corpus today — one at the import (while composing,
    // which the old "refused by the reader" label got wrong) and five at the operation. The verdict
    // carries the tree's own words; a change of state is a named drift.
    (
      "kicad-2l-simple",
      "isolation",
      Row::Verdict(Verdict::Refused {
        reason: ARRANGEMENT.to_owned(),
      }),
      flatcam(19, 9, 10, 586.4144283090382),
    ),
    (
      "kicad-4l-pours",
      "isolation",
      Row::Verdict(Verdict::Refused {
        reason: ARC.to_owned(),
      }),
      flatcam(835, 417, 418, 4737.029411327716),
    ),
    (
      "kicad-large-pours",
      "isolation",
      Row::Verdict(Verdict::Refused {
        reason: SWEPT_CUT.to_owned(),
      }),
      flatcam(653, 326, 327, 5141.0846943051165),
    ),
    (
      "substitute-altium",
      "isolation",
      Row::Verdict(Verdict::Refused {
        reason: ARC.to_owned(),
      }),
      flatcam(809, 404, 405, 9569.73327392352),
    ),
    (
      "substitute-eagle",
      "isolation",
      Row::Verdict(Verdict::Refused {
        reason: REVISITS.to_owned(),
      }),
      flatcam(375, 187, 188, 2223.867488616539),
    ),
    (
      "substitute-easyeda",
      "isolation",
      refused_at_composition(EASYEDA_TOP),
      flatcam(313, 156, 157, 2831.9322541153306),
    ),
    // Drilling: measured on the two boards whose drill file carries no slot feature, a verdict on the
    // four whose slots a `Drilling` toolpath rejects (C-JOB-29 / G-JOB-13).
    (
      "kicad-2l-simple",
      "drill",
      Row::Verdict(Verdict::SlotsNotMachinable { slots: 1 }),
      flatcam(177, 87, 90, 993.7182230012454),
    ),
    (
      "kicad-4l-pours",
      "drill",
      Row::Verdict(Verdict::SlotsNotMachinable { slots: 4 }),
      flatcam(1383, 688, 695, 6308.79845919323),
    ),
    (
      "kicad-large-pours",
      "drill",
      measured(1004, 251, 753, 1812.9604945991339),
      flatcam(516, 251, 265, 6714.028581935106),
    ),
    (
      "substitute-altium",
      "drill",
      Row::Verdict(Verdict::SlotsNotMachinable { slots: 3 }),
      flatcam(1056, 523, 533, 6777.270453998935),
    ),
    (
      "substitute-eagle",
      "drill",
      Row::Verdict(Verdict::SlotsNotMachinable { slots: 6 }),
      flatcam(889, 439, 450, 6035.288592766616),
    ),
    (
      "substitute-easyeda",
      "drill",
      measured(660, 165, 495, 1169.5291553719528),
      flatcam(338, 165, 173, 3935.97866601623),
    ),
  ] {
    pins.push(Columns {
      board,
      operation,
      camcraft,
      flatcam: golden,
    });
  }
  pins
}

// ---------------------------------------------------------------------------------------------
// Measurement
// ---------------------------------------------------------------------------------------------

fn repository() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn baseline_dir() -> PathBuf {
  repository().join("fixtures/baseline")
}

fn corpus_dir() -> PathBuf {
  repository().join("fixtures/corpus")
}

/// A fresh directory under the system temp tree that no other call and no other test process shares.
fn scratch(tag: &str) -> PathBuf {
  static COUNT: AtomicU64 = AtomicU64::new(0);
  let unique = COUNT.fetch_add(1, Ordering::Relaxed);
  std::env::temp_dir().join(format!(
    "camcraft-parity-operations-{}-{unique}-{tag}",
    std::process::id()
  ))
}

fn read_golden(baseline: &Path, board: &str) -> Result<Golden, String> {
  let path = baseline.join(format!("{board}.json"));
  let text = std::fs::read_to_string(&path)
    .map_err(|error| format!("{}: {error}", path.display()))?;
  let document: Value =
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;

  let number = |path: &[&str]| -> Result<f64, String> {
    let mut value = &document;
    for key in path {
      value = value
        .get(key)
        .ok_or_else(|| format!("{board}: no {}", path.join(".")))?;
    }
    value
      .as_f64()
      .ok_or_else(|| format!("{board}: {} is not a number", path.join(".")))
  };

  let counts = |operation: &str| -> Result<Counts, String> {
    Ok(Counts {
      moves: number(&["operations", operation, "moves"])? as u64,
      cut_moves: number(&["operations", operation, "cut_moves"])? as u64,
      travel_moves: number(&["operations", operation, "travel_moves"])? as u64,
      path_mm: number(&["operations", operation, "path_mm"])?,
    })
  };

  Ok(Golden {
    isolation: counts("isolation")?,
    drill: counts("drill")?,
    parameters: Parameters {
      isolation_diameter_mm: number(&["operation_parameters", "isolation", "dia"])?,
      isolation_passes: number(&["operation_parameters", "isolation", "passes"])? as u32,
      // The golden records the overlap as a percentage (`25` means 25 %); `IsolationParams` takes the
      // fraction `[0, 1)` the offset arithmetic is written in.
      isolation_overlap: number(&["operation_parameters", "isolation", "overlap"])? / 100.0,
      // `z_cut` is recorded negative because FlatCAM measures down from the stock surface; a
      // `cut_depth` is the magnitude of the same descent.
      isolation_cut_depth_mm: number(&["operation_parameters", "isolation", "z_cut"])?.abs(),
      isolation_feed_rate: number(&["operation_parameters", "isolation", "feedrate"])?,
      drill_cut_depth_mm: number(&["operation_parameters", "drill", "drill_z"])?.abs(),
      drill_plunge_rate: number(&["operation_parameters", "drill", "feedrate_z"])?,
      z_move_mm: number(&["operation_parameters", "isolation", "z_move"])?,
      toolchange_z_mm: number(&["operation_parameters", "drill", "toolchange_z"])?,
    },
  })
}

/// Copy the two artefacts the golden's operations were measured on into a directory of their own, so the
/// import sees exactly what `scripts/baseline/collect.py`'s `OPERATION_SOURCES` names and nothing else.
fn board_copy(board: &str) -> Result<PathBuf, String> {
  let directory = scratch(board);
  std::fs::create_dir_all(&directory).map_err(|error| format!("{}: {error}", directory.display()))?;
  for artefact in ["top.gbr", "drill.drl"] {
    let from = corpus_dir().join(board).join(artefact);
    let to = directory.join(artefact);
    std::fs::copy(&from, &to)
      .map_err(|error| format!("{} -> {}: {error}", from.display(), to.display()))?;
  }
  Ok(directory)
}

fn tool(diameter_mm: f64, kind: ToolKind, feed_rate: f64, plunge_rate: f64, number: u32) -> StoredTool {
  StoredTool {
    geometry: ToolGeometry {
      id: format!("G{number}"),
      name_format: "{Diameter}".into(),
      tool_type: kind.raw(),
      units: UnitSystem::Mm,
      diameter: Some(Length::from_mm(diameter_mm)),
      // A drill's footprint is its point's cone, so the harness declares one; the four metrics are
      // move counts and lengths, which no shape changes.
      included_angle: Some(Angle::from_degrees(118.0)),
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
      id: format!("C{number}"),
      rate_units: UnitSystem::Mm,
      feed_rate: Some(feed_rate),
      plunge_rate: Some(plunge_rate),
      spindle_speed: Some(DEFAULT_SPINDLE_SPEED),
      stepdown: None,
      stepover: None,
      clear_stepover: None,
      tool_number: Some(number),
      notes: None,
    },
  }
}

/// The four metrics of a program this tree would run.
fn counts_of(stream: &MoveStream) -> Counts {
  let mut cut_moves = 0;
  let mut travel_moves = 0;
  for segment in &stream.segments {
    for movement in &segment.moves {
      match movement {
        Move::Feed { .. } | Move::Arc { .. } | Move::Helix { .. } => cut_moves += 1,
        Move::Rapid { .. } | Move::Retract { .. } => travel_moves += 1,
      }
    }
  }
  Counts {
    moves: stream.move_count() as u64,
    cut_moves,
    travel_moves,
    path_mm: path_mm(stream),
  }
}

/// The XY length of every move, cut and travel alike, which is the quantity FlatCAM's `path_mm` is
/// (`scripts/baseline/flatcam_measure.py`'s `moves_of` sums the geometry of every parsed move).
///
/// The cutting half is [`MoveStream::cut_length`], the crate's own definition, and the travel half adds
/// the XY displacement of every `Rapid`/`Retract`. The first move of a segment has no predecessor and so
/// contributes nothing, which is `cut_length`'s reading of the same boundary.
fn path_mm(stream: &MoveStream) -> f64 {
  let mut total = stream.cut_length().mm();
  for segment in &stream.segments {
    let mut previous: Option<Point3> = None;
    for movement in &segment.moves {
      let destination = movement.destination();
      if let Some(from) = previous {
        if matches!(movement, Move::Rapid { .. } | Move::Retract { .. }) {
          total += from.xy().distance_to(destination.xy());
        }
      }
      previous = Some(destination);
    }
  }
  total
}

/// The document's top copper layer, when the reader produced one.
fn top_layer(document: &Document) -> Option<&cam_model::Layer> {
  document.layers.iter().find(|layer| {
    layer.role == LayerRole::CopperTop
      && layer
        .entities
        .iter()
        .any(|entity| matches!(entity.kind, EntityKind::Contour { .. }))
  })
}

fn measure_isolation(
  document: &mut Document,
  golden: &Golden,
  refusal: Option<(Stage, String)>,
) -> Result<Row, String> {
  let Some(layer) = top_layer(document) else {
    return match refusal {
      Some((stage, error)) => Ok(Row::Verdict(Verdict::RefusesTop { stage, error })),
      // A top layer that never appeared, with nothing in the import's warnings to explain it, is not a
      // verdict this table can state: naming no stage would be the collapse S11 removed.
      None => Err(
        "the top layer produced no contour and the import named no refusal for it".to_string(),
      ),
    };
  };
  let parameters = &golden.parameters;
  let tools = [tool(
    parameters.isolation_diameter_mm,
    ToolKind::IsolationMill,
    parameters.isolation_feed_rate,
    DEFAULT_ISOLATION_PLUNGE_RATE,
    1,
  )];

  document.toolpaths.push(Toolpath {
    id: "isolation".into(),
    name: "isolation".into(),
    entity_ids: layer
      .entities
      .iter()
      .filter(|entity| matches!(entity.kind, EntityKind::Contour { .. }))
      .map(|entity| entity.id.clone())
      .collect(),
    tool_id: Some(tools[0].geometry.id.clone()),
    tool_number: 1,
    operation: Operation::Isolation(IsolationParams {
      passes: parameters.isolation_passes,
      overlap: parameters.isolation_overlap,
      direction: MillingDirection::default(),
      kind: IsolationKind::Full,
      cut_depth: Length::from_mm(parameters.isolation_cut_depth_mm),
      pass_depth: Length::ZERO,
      target_width: None,
      keep_pours: false,
    }),
  });

  let stream = generate(GenerateRequest {
    document,
    toolpath_id: "isolation",
    tools: Some(&tools),
  });
  match stream {
    Ok(stream) => Ok(Row::Counts(counts_of(&stream))),
    Err(error) => Ok(Row::Verdict(Verdict::Refused {
      reason: error.to_string(),
    })),
  }
}

fn measure_drill(document: &mut Document, golden: &Golden) -> Result<Row, String> {
  let mut holes: BTreeMap<u64, Vec<String>> = BTreeMap::new();
  let mut slots = 0;
  for layer in &document.layers {
    for entity in &layer.entities {
      match &entity.kind {
        EntityKind::Drill { diameter, .. } => {
          // Grouped by the recorded diameter, in a total order so the run is deterministic: one
          // drilling toolpath per tool, which is what a person authors and what the golden's
          // multi-tool drill program was.
          let key = (diameter.mm() * 1_000_000.0).round() as u64;
          holes.entry(key).or_default().push(entity.id.clone());
        }
        EntityKind::Slot { .. } => slots += 1,
        EntityKind::Contour { .. } => {}
      }
    }
  }
  if slots > 0 {
    return Ok(Row::Verdict(Verdict::SlotsNotMachinable { slots }));
  }

  let parameters = &golden.parameters;
  let mut tools = Vec::new();
  let mut total = Counts {
    moves: 0,
    cut_moves: 0,
    travel_moves: 0,
    path_mm: 0.0,
  };
  for (index, (key, entity_ids)) in holes.iter().enumerate() {
    let number = index as u32 + 1;
    let diameter_mm = *key as f64 / 1_000_000.0;
    tools.push(tool(
      diameter_mm,
      ToolKind::Drill,
      DEFAULT_XY_FEED_RATE,
      parameters.drill_plunge_rate,
      number,
    ));
    let tool_id = tools.last().map(|tool| tool.geometry.id.clone());
    let id = format!("drill-{number}");
    document.toolpaths.push(Toolpath {
      id: id.clone(),
      name: id.clone(),
      entity_ids: entity_ids.clone(),
      tool_id,
      tool_number: number,
      operation: Operation::Drilling(DrillingParams {
        cut_depth: Length::from_mm(parameters.drill_cut_depth_mm),
        peck_depth: Length::from_mm(0.0),
        dwell: 0.0,
        slot_mode: SlotMode::Drill,
      }),
    });
    let stream = generate(GenerateRequest {
      document,
      toolpath_id: &id,
      tools: Some(&tools),
    });
    let stream = match stream {
      Ok(stream) => stream,
      Err(error) => {
        return Ok(Row::Verdict(Verdict::Refused {
          reason: error.to_string(),
        }))
      }
    };
    let counts = counts_of(&stream);
    total.moves += counts.moves;
    total.cut_moves += counts.cut_moves;
    total.travel_moves += counts.travel_moves;
    total.path_mm += counts.path_mm;
  }
  Ok(Row::Counts(total))
}

/// Measure one board through the product's path. The temporary copy is removed before returning.
fn measure_board(board: &str, golden: &Golden) -> Result<(Row, Row), String> {
  let directory = board_copy(board)?;
  let outcome = (|| {
    let imported = import_folder(&directory, &ImportOptions::default())
      .map_err(|error| format!("{board}: import failed: {error}"))?;
    let refusal = top_refusal(&imported);
    let mut document = imported.document;
    let isolation = measure_isolation(&mut document, golden, refusal)
      .map_err(|error| format!("{board}: {error}"))?;
    let drill = measure_drill(&mut document, golden)?;
    Ok((isolation, drill))
  })();
  let _ = std::fs::remove_dir_all(&directory);
  outcome
}

/// The corpus measured once per test binary: both tests need the same six boards, and cargo runs them
/// in one process, so measuring twice would double the cost of the target.
fn measurement() -> Result<&'static [(Row, Row)], String> {
  static MEASURED: OnceLock<Result<Vec<(Row, Row)>, String>> = OnceLock::new();
  MEASURED
    .get_or_init(|| {
      let mut rows = Vec::new();
      for board in BOARDS {
        let golden = read_golden(&baseline_dir(), board)?;
        rows.push(measure_board(board, &golden)?);
      }
      Ok(rows)
    })
    .as_ref()
    .map(Vec::as_slice)
    .map_err(String::clone)
}

/// Drive the harness over `baseline`: read both columns of every board and operation.
fn harness(baseline: &Path) -> Result<Vec<Columns>, String> {
  let measured = measurement()?;
  let mut live = Vec::new();
  for (index, board) in BOARDS.iter().enumerate() {
    let golden = read_golden(baseline, board)?;
    let (isolation, drill) = &measured[index];
    for (operation, camcraft) in [("isolation", isolation), ("drill", drill)] {
      live.push(Columns {
        board,
        operation,
        camcraft: camcraft.clone(),
        flatcam: *golden.row(operation),
      });
    }
  }
  Ok(live)
}

fn close(pinned: f64, today: f64) -> bool {
  if pinned == today {
    return true;
  }
  let scale = pinned.abs().max(today.abs());
  (pinned - today).abs() <= RELATIVE_EPSILON * scale
}

/// Every metric whose two columns do not read what they are pinned to.
fn drifts(live: &[Columns]) -> Vec<Drift> {
  let pins = pins();
  let mut found = Vec::new();
  for pin in &pins {
    let Some(row) = live
      .iter()
      .find(|row| row.board == pin.board && row.operation == pin.operation)
    else {
      found.push(Drift {
        board: pin.board,
        operation: pin.operation,
        metric: "row",
        column: Column::Camcraft,
        pinned: format!("{:?}", pin.camcraft.kind()),
        today: "the board or operation is not in the run".to_owned(),
      });
      continue;
    };

    match (&pin.camcraft, &row.camcraft) {
      (Row::Counts(pinned), Row::Counts(today)) => {
        for metric in METRICS {
          let (pinned, today) = (
            pinned.metric(metric).expect("a count has every metric"),
            today.metric(metric).expect("a count has every metric"),
          );
          if !close(pinned, today) {
            found.push(Drift {
              board: pin.board,
              operation: pin.operation,
              metric,
              column: Column::Camcraft,
              pinned: format!("{pinned}"),
              today: format!("{today}"),
            });
          }
        }
      }
      (pinned, today) if pinned == today => {}
      (pinned, today) => found.push(Drift {
        board: pin.board,
        operation: pin.operation,
        metric: "verdict",
        column: Column::Camcraft,
        pinned: pinned.kind(),
        today: today.kind(),
      }),
    }

    for metric in METRICS {
      let (pinned, today) = (
        pin.flatcam.metric(metric).expect("a count has every metric"),
        row.flatcam.metric(metric).expect("a count has every metric"),
      );
      if !close(pinned, today) {
        found.push(Drift {
          board: pin.board,
          operation: pin.operation,
          metric,
          column: Column::Flatcam,
          pinned: format!("{pinned}"),
          today: format!("{today}"),
        });
      }
    }
  }
  found
}

/// The table, with the distance between the columns printed rather than bounded. The `-` in a Camcraft
/// cell is a verdict, named in the reason column.
fn table(live: &[Columns], parameters: &Parameters) -> String {
  let mut out = String::new();
  out.push_str(&format!(
    "not expressible through the public API, so absent from both columns: isolation.z_move = {} mm, \
     drill.toolchange_z = {} mm\n",
    parameters.z_move_mm, parameters.toolchange_z_mm
  ));
  out.push_str(&format!(
    "{:<20} {:<10} {:<13} {:>14} {:>14} {:>14}  {}\n",
    "board", "operation", "metric", "camcraft", "flatcam", "delta", "reason"
  ));
  for row in live {
    let (reason, counts) = match &row.camcraft {
      Row::Counts(counts) => (String::new(), Some(counts)),
      Row::Verdict(verdict) => (verdict.detail(), None),
    };
    for metric in METRICS {
      let camcraft = counts.and_then(|counts| counts.metric(metric));
      let flatcam = row.flatcam.metric(metric);
      out.push_str(&format!(
        "{:<20} {:<10} {:<13} {:>14} {:>14} {:>14}  {}\n",
        row.board,
        row.operation,
        metric,
        camcraft.map(|value| format!("{value}")).unwrap_or_else(|| "-".into()),
        flatcam.map(|value| format!("{value}")).unwrap_or_else(|| "-".into()),
        match (camcraft, flatcam) {
          (Some(camcraft), Some(flatcam)) => format!("{}", camcraft - flatcam),
          _ => "-".into(),
        },
        reason
      ));
    }
  }
  out
}

fn parameters() -> Parameters {
  read_golden(&baseline_dir(), BOARDS[0])
    .expect("the first board's golden is committed")
    .parameters
}

fn failures(found: &[Drift]) -> String {
  found
    .iter()
    .map(|drift| {
      format!(
        "{} / {} / {} ({}) reads {} and is pinned to {}",
        drift.board,
        drift.operation,
        drift.metric,
        drift.column.name(),
        drift.today,
        drift.pinned
      )
    })
    .collect::<Vec<_>>()
    .join("\n")
}

/// S11: a refused `top.gbr` used to carry one verdict, `RefusesTop`, whose message called every cause
/// "refused by the reader". That is wrong and describes none of them: the stage that refused the file
/// and the refusal that proves it are both part of the verdict now, so the oracle stops calling a
/// composition failure a reader refusal.
///
/// One board of the corpus is left to say it on. When this test was written three were refused while
/// composing (`kicad-4l-pours`, `substitute-eagle`, `substitute-easyeda`); the kernel's repair (task 141
/// T4) reads the first two now, and their isolation rows became operation refusals in [`pins`]. Their
/// verdicts are still pinned there, so narrowing this case to the file the import still refuses loses
/// nothing: the other direction — a refusal raised while reading is not a composition failure — is
/// measured on a file written in the test below.
#[test]
fn a_refused_top_layer_names_the_stage_that_refused_it() {
  let live = harness(&baseline_dir()).expect("the corpus measures");
  for (board, stage, proof) in [(
    "substitute-easyeda",
    Stage::Composition,
    "command 837: polarity could not be applied",
  )] {
    let row = live
      .iter()
      .find(|row| row.board == board && row.operation == "isolation")
      .unwrap_or_else(|| panic!("{board} / isolation is not in the run"));
    let Row::Verdict(Verdict::RefusesTop {
      stage: named,
      error,
    }) = &row.camcraft
    else {
      panic!(
        "{board} / isolation carries no `top.gbr` refusal, and reads {:?}",
        row.camcraft.kind()
      )
    };
    assert_eq!(
      *named, stage,
      "{board}: the verdict names the wrong stage for this refusal: {error}"
    );
    assert!(
      error.contains(proof),
      "{board}: the verdict must carry the refusal that proves it, and reads {error:?}"
    );
  }
}

/// The other stage, which no board of the corpus hits today: a file the reader refuses *while reading*
/// is not a file it read and could not compose. Measured on a file written here — three commands the
/// reader refuses at the third line — next to a real drill file, so the folder import itself answers.
#[test]
fn a_file_refused_while_reading_is_not_called_a_composition_failure() {
  let directory = scratch("parse-refusal");
  std::fs::create_dir_all(&directory).expect("a scratch directory");
  std::fs::write(
    directory.join("top.gbr"),
    "%FSLAX24Y24*%\n%MOMM*%\n%FOOBAR*%\n",
  )
  .expect("the file writes");
  std::fs::copy(
    corpus_dir().join("kicad-2l-simple/drill.drl"),
    directory.join("drill.drl"),
  )
  .expect("the drill copies");

  let imported = import_folder(&directory, &ImportOptions::default());
  let _ = std::fs::remove_dir_all(&directory);
  let imported = imported.expect("the folder imports");

  assert!(
    top_layer(&imported.document).is_none(),
    "the refused file produced no top layer"
  );
  // The stage is the claim; the error is the proof, and it is the source line the reader was reading
  // when it refused. The wording after the line is the reader's own and is pinned verbatim in the
  // corpus rows above; here it is only what makes the location a *line* and not `line 0`.
  let (stage, error) = top_refusal(&imported).expect("the import refused the top layer");
  assert_eq!(stage, Stage::Parse, "{error}");
  assert!(
    error.starts_with("line 3: "),
    "a refusal raised while reading names the line it was reading: {error:?}"
  );
}

#[test]
fn both_columns_of_every_operation_still_read_what_they_are_pinned_to() {
  let live = harness(&baseline_dir()).expect("the corpus measures");
  let found = drifts(&live);
  eprintln!("{}", table(&live, &parameters()));
  assert!(
    found.is_empty(),
    "the operations oracle drifted:\n{}\n\n{}",
    failures(&found),
    table(&live, &parameters())
  );
}

#[test]
fn a_perturbed_golden_metric_is_reported_against_the_metric_it_names() {
  let directory = scratch("perturbed-baseline");
  std::fs::create_dir_all(&directory).expect("a scratch directory");
  for board in BOARDS {
    std::fs::copy(
      baseline_dir().join(format!("{board}.json")),
      directory.join(format!("{board}.json")),
    )
    .expect("the goldens copy");
  }

  // Every board, both operations and all four metrics, one perturbation at a time: the sensitivity S4
  // asks for, kept in the repository instead of in a manual run. The corpus is measured once (see
  // `measurement`), so each case costs a JSON rewrite and nothing else.
  for board in BOARDS {
    let path = directory.join(format!("{board}.json"));
    let pristine = std::fs::read_to_string(&path).expect("the copy reads");
    for operation in OPERATIONS {
      for metric in METRICS {
        let mut document: Value = serde_json::from_str(&pristine).expect("the golden is JSON");
        let cell = &mut document["operations"][operation][metric];
        let original = cell.clone();
        let perturbed = match cell.as_u64() {
          Some(count) => Value::from(count + 1),
          None => Value::from(cell.as_f64().expect("the golden records a number") + 1.0),
        };
        *cell = perturbed.clone();
        std::fs::write(&path, serde_json::to_string(&document).expect("it serialises"))
          .expect("the perturbed golden writes");

        let found = drifts(&harness(&directory).expect("the perturbed baseline reads"));

        std::fs::write(&path, &pristine).expect("the original golden comes back");

        assert_eq!(
          found.len(),
          1,
          "{board} / {operation} / {metric} perturbed to {perturbed} is exactly one divergence, and \
           it was: {found:#?}"
        );
        let drift = &found[0];
        assert_eq!(drift.board, board);
        assert_eq!(drift.operation, operation);
        assert_eq!(drift.metric, metric);
        assert_eq!(drift.column, Column::Flatcam);
        assert_eq!(drift.today, format!("{perturbed}"));
        assert_eq!(drift.pinned, format!("{original}"));
        // The failure the first test prints, word for word: it has to name the board, the operation
        // and the metric, not "a golden changed somewhere".
        assert_eq!(
          failures(&found),
          format!(
            "{board} / {operation} / {metric} (FlatCAM golden) reads {perturbed} and is pinned to \
             {original}"
          )
        );
      }
    }
  }

  let _ = std::fs::remove_dir_all(&directory);
}
