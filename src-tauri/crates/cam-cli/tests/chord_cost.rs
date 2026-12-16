//! What a chord finer than the floor costs the program (measurement instrument).
//!
//! The corpus instrument in `cam-gerber/tests/fallback_cost.rs` established that, between chord `0.01`
//! and `0.001`, the chord explains 77–100 % of the growth in `points` on the arc-bearing layers, and
//! that `area` never moves — the region keeps arcs and area is summed from the boundaries. That
//! `points` column is what a layer *would* tessellate to; it does not say what the extra points cost
//! an operation. This instrument measures that cost end to end for one real operation: points, the
//! operation's wall time, and the bytes and lines of the program emitted from its moves.
//!
//! # Why this is a new instrument and not an existing route
//!
//! No existing route varies the chord end to end. `cam-cli import --tolerance` is a single number
//! and it is the DXF/SVG importer's `ImportOptions::tolerance`, which the folder importer turns into
//! `TolerancePolicy::uniform(tolerance)` — chord **and** epsilon together, and only at import.
//! `cam-cli isolate` has no tolerance flag at all: it runs at `TolerancePolicy::default()`. The only
//! entry point that takes a policy and produces moves is `cam_ops::isolation_moves`, which is what
//! this instrument calls; `cam-ops`' own tests can reach the Gerber reader but not `cam-post`, and
//! `cam-post`' tests can reach neither the reader nor the operation, so the one crate whose tests
//! can hold a real layer, an operation and an emitter is `cam-cli` — which is why the instrument is
//! here. It is ~300 lines, a third of them this header.
//!
//! # The cell
//!
//! * **Layer** — `fixtures/corpus/<board>/silk-top.gbr`, the two layers the previous measurement
//!   found chord-dominated: `kicad-large-pours/silk-top` and `substitute-easyeda/silk-top`.
//! * **Import** — `cam_import::import_folder` at the floor (`uniform(0.01)`) into a fresh temp
//!   directory holding that one artefact, and `unite_copper` at epsilon `0.01`. Both run **once per
//!   layer**, before the cells, so they are identical in every cell and cannot explain a difference.
//! * **Operation** — `isolation_moves`: Exterior isolation, one pass, no overlap, climb, a 0.1 mm
//!   tool, 0.1 mm deep — narrower than the layer's narrowest stroke (0.12 mm) and the
//!   mode that does not need an interior offset on a 0.12 mm-wide shape. This is the operation the
//!   CLI ships and the one entry point that takes the policy and produces moves, so it is the only
//!   place a finer chord could reach the program. The same operation and parameters are used in every
//!   cell; only the policy's chord changes, and epsilon stays at 0.01.
//!
//!   The anti-gouge guard is excluded by handing `isolation_moves` an empty `protected_copper`, which
//!   makes the guard return `Ok` without intersecting. It is excluded because it cannot run on these
//!   two layers at the floor: `kicad-large-pours/silk-top` refuses at the kernel (`anti-gouge guard
//!   could not measure penetration: edit refused: the arrangement revisits a piece, so its pieces
//!   cannot be chained closed`) and `substitute-easyeda/silk-top` rejects the tool (`ratio 5.467e-2`
//!   against a `1.0e-9` threshold — the strokes are 0.12–0.15 mm wide and a 0.1 mm tool's envelope
//!   crosses the neighbouring strokes, which is a real "the tool does not fit this layer", not a
//!   chord effect). The guard decides accept/reject; it does not change the moves a passing guard
//!   leaves behind, so the bytes and lines below are the program the operation produces. The swept
//!   region it would compare is still built inside `isolation_moves` and still timed; only the
//!   guard's intersection area is omitted.
//! * **Program** — the emitted text through the same `post_mm.pp` the CLI's own isolate tests use.
//!
//! # What is printed, and what a cell is
//!
//! One line per layer for the shared import and unite, then one line per cell:
//!
//! ```text
//! <board>/<role>: chord=<c> epsilon=<e> points=<n> iso=<s> s bytes=<n> lines=<n>
//! ```
//!
//! `points` is the sum of `tessellate(policy).len()` over the united boundaries — the same count the
//! corpus instrument prints, so a row ties to that table. `iso` times `isolation_moves` alone, from
//! its first pass offset through building the swept region; building the stream and emitting are
//! outside the clock because they are the same work whatever the chord. `bytes` is
//! `Emitted::text.len()` and `lines` is `Emitted::lines`.
//!
//! Each cell runs on its own thread and is bounded at **300 s** (`TIMEOUT_SECONDS` to change it). A
//! cell that does not answer in that time prints `TIMEOUT` and is never a result — the thread cannot
//! be killed, but the test does not wait for it.
//!
//! # Running it
//!
//! ```text
//! cargo test -p cam-cli --test chord_cost --release -- --ignored --nocapture
//! ```
//!
//! `LAYERS` narrows the corpus list (comma separated `board/role`), `CHORDS` the ladder (default
//! `0.01,0.005,0.002,0.001`), `EPSILON` the fixed comparison band (default `0.01`) and
//! `TIMEOUT_SECONDS` the per-cell bound. Take the numbers in `--release`: a debug build is one to two
//! orders of magnitude slower and measures the assertion-checking, not the geometry.
//!
//! # What it measured
//!
//! Taken on 2026-12-04 with the command above, one process, `--release`; the host drifts several
//! percent across a session, so compare columns inside the run, not across runs. `iso` is seconds.
//!
//! | layer | chord | points | iso | bytes | lines |
//! | --- | --- | --- | --- | --- | --- |
//! | kicad-large-pours/silk-top | 0.01 | 9656 | 86.042 | 202866 | 6752 |
//! | kicad-large-pours/silk-top | 0.005 | 10792 | 82.583 | 202866 | 6752 |
//! | kicad-large-pours/silk-top | 0.002 | 13879 | 82.129 | 202866 | 6752 |
//! | kicad-large-pours/silk-top | 0.001 | 16415 | 81.750 | 202866 | 6752 |
//! | substitute-easyeda/silk-top | 0.01 | 16405 | 278.793 | 376524 | 12296 |
//! | substitute-easyeda/silk-top | 0.005 | 18057 | 274.912 | 376524 | 12296 |
//! | substitute-easyeda/silk-top | 0.002 | 22638 | 290.410 | 376524 | 12296 |
//! | substitute-easyeda/silk-top | 0.001 | 26152 | 293.923 | 376524 | 12296 |
//!
//! The growth in `points` is exactly the previous measurement's: `16415 − 9656 = 6759` for
//! `kicad-large-pours/silk-top` (it recorded +6759) and `26152 − 16405 = 9747` for
//! `substitute-easyeda/silk-top` (it recorded +9747). None of it survives: **bytes and lines are
//! bit-identical in all four cells of both layers**, and `iso` is flat within the host's drift and
//! not monotonic — `kicad-large-pours` is even marginally *faster* at 0.001 than at 0.01, and
//! `substitute-easyeda`'s 5 % spread has no direction. The mechanism is visible in the kernel: the
//! offset returns its arc-bearing candidate (the chord only feeds the self-intersection probe and the
//! shrinking guard's tessellation, which is clamped to `DEFAULT_CHORD` at its own call), and
//! `push_horizontal` turns an `Segment::Arc` into `Move::Arc`, which the post writes as `G2`/`G3`. The
//! arcs reach the file as arcs, so a finer chord has no points to add on the way there.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cam_geom::region::Region;
use cam_geom::{Contour, Point2, TolerancePolicy};
use cam_model::{Board, IsolationKind, MillingDirection};
use cam_move::{MoveStream, Segment, ToolShape};
use cam_ops::{isolation_moves, unite_copper};
use cam_post::{emit, parse_post, ProgramMeta};
use cam_units::Length;

/// The post the CLI's own isolate tests emit through.
const POST: &str = include_str!("../../cam-post/tests/fixtures/post_mm.pp");

/// One tool and one cut for every cell, so the only variable is the policy's chord.
const TOOL_DIAMETER_MM: f64 = 0.1;
const CUT_DEPTH_MM: f64 = 0.1;

/// The per-cell bound, in seconds. The eight cells of the default matrix are budgeted at ~40 minutes
/// worst case and measured much below that.
const CELL_TIMEOUT_SECONDS: u64 = 300;

struct Cell {
  points: usize,
  seconds: f64,
  bytes: usize,
  lines: usize,
}

fn corpus_path(name: &str) -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name)
}

/// A fresh directory in the system temp tree for one layer, named so two runs cannot collide.
fn scratch(name: &str) -> PathBuf {
  let directory = std::env::temp_dir().join(format!("camchord-{}-{name}", std::process::id()));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("scratch directory");
  directory
}

fn env_or<T: std::str::FromStr>(name: &str, default: T) -> T {
  match std::env::var(name) {
    Ok(text) => text
      .parse()
      .unwrap_or_else(|_| panic!("{name} expects a value")),
    Err(_) => default,
  }
}

fn env_list(name: &str, default: &str) -> Vec<String> {
  std::env::var(name)
    .unwrap_or_else(|_| default.to_owned())
    .split(',')
    .map(|value| value.trim().to_owned())
    .collect()
}

/// Every contour the imported document carries, in layer order.
fn document_contours(document: &cam_model::Document) -> Vec<Contour> {
  let mut contours = Vec::new();
  for layer in &document.layers {
    for entity in &layer.entities {
      if let Some(contour) = entity.kind.as_contour() {
        contours.push(contour.clone());
      }
    }
  }
  contours
}

/// The whole cell: points at this chord, the isolation's own wall time, and the emitted program.
fn measure(copper: Region, board: Board, policy: TolerancePolicy) -> Result<Cell, String> {
  let points: usize = copper
    .boundaries
    .iter()
    .map(|boundary| boundary.tessellate(policy).len())
    .sum();

  let started = Instant::now();
  // An empty protected region makes the anti-gouge guard return `Ok` without measuring: it cannot run
  // on these silk layers (see the header). The moves, and so the bytes, are the same a passing guard
  // leaves behind; the swept region the guard would compare is still built and still timed.
  let moves = isolation_moves(
    &copper,
    TOOL_DIAMETER_MM,
    1,
    0.0,
    MillingDirection::Climb,
    IsolationKind::Exterior,
    false,
    CUT_DEPTH_MM,
    0.0,
    policy,
    Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
    &board,
    &Region::default(),
  )
  .map_err(|error| error.to_string())?;
  let seconds = started.elapsed().as_secs_f64();

  let mut stream = MoveStream::new(
    Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
    Point2::new(0.0, 0.0),
  );
  stream.segments.push(Segment {
    name: "chord cost".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(TOOL_DIAMETER_MM)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 18_000,
    moves,
  });
  let post = parse_post(POST).map_err(|error| error.to_string())?;
  let meta = ProgramMeta {
    file_name: "chord-cost.nc".to_owned(),
    file_path: "chord-cost.nc".to_owned(),
    ..ProgramMeta::default()
  };
  let emitted = emit(&post, &stream, &meta).map_err(|error| error.to_string())?;

  Ok(Cell {
    points,
    seconds,
    bytes: emitted.text.len(),
    lines: emitted.lines,
  })
}

#[test]
#[ignore = "measures an operation on whole corpus layers; run it with --release --ignored --nocapture"]
fn measure_chord_cost_on_a_layer() {
  let layers = env_list(
    "LAYERS",
    "kicad-large-pours/silk-top,substitute-easyeda/silk-top",
  );
  let chords: Vec<f64> = env_list("CHORDS", "0.01,0.005,0.002,0.001")
    .iter()
    .map(|text| text.parse().expect("a chord"))
    .collect();
  let epsilon: f64 = env_or("EPSILON", 0.01);
  let timeout: u64 = env_or("TIMEOUT_SECONDS", CELL_TIMEOUT_SECONDS);

  for layer in &layers {
    let (board_name, role) = layer
      .split_once('/')
      .unwrap_or_else(|| panic!("LAYERS entries are board/role, got {layer:?}"));
    let source = corpus_path(&format!("{board_name}/{role}.gbr"));
    let directory = scratch(&format!("{board_name}-{role}"));
    std::fs::copy(&source, directory.join(format!("{role}.gbr")))
      .unwrap_or_else(|error| panic!("{}: {error}", source.display()));

    // The import and the unite run once, at the floor, and are the same in every cell: the import
    // chord is the floor on purpose, so what the cells measure is the chord the operation runs at.
    let import_started = Instant::now();
    let imported = cam_import::import_folder(
      &directory,
      &cam_import::ImportOptions { tolerance: epsilon },
    )
    .unwrap_or_else(|error| panic!("{layer}: {error}"));
    let import_seconds = import_started.elapsed().as_secs_f64();
    let _ = std::fs::remove_dir_all(&directory);

    let contours = document_contours(&imported.document);
    let policy = TolerancePolicy::standard().with_epsilon(epsilon);
    let unite_started = Instant::now();
    let copper = unite_copper(&contours, policy)
      .unwrap_or_else(|error| panic!("{layer}: unite refused: {error}"));
    let unite_seconds = unite_started.elapsed().as_secs_f64();
    println!(
      "{layer}: import={import_seconds:.3} s unite={unite_seconds:.3} s contours={} \
       polygons={} skipped={} warnings={} epsilon={epsilon:.6}",
      contours.len(),
      copper.boundaries.len(),
      imported.report.skipped.len(),
      imported.warnings.len(),
    );

    for &chord in &chords {
      let measured = TolerancePolicy::standard()
        .with_epsilon(epsilon)
        .with_chord(chord);
      let (sender, receiver) = std::sync::mpsc::channel();
      let (copper, board) = (copper.clone(), imported.document.board.clone());
      std::thread::spawn(move || {
        let _ = sender.send(measure(copper, board, measured));
      });
      match receiver.recv_timeout(Duration::from_secs(timeout)) {
        Ok(Ok(cell)) => println!(
          "{layer}: chord={chord:.6} epsilon={epsilon:.6} points={} iso={:.3} s bytes={} lines={}",
          cell.points, cell.seconds, cell.bytes, cell.lines
        ),
        Ok(Err(message)) => {
          println!("{layer}: chord={chord:.6} epsilon={epsilon:.6} failed: {message}");
        }
        Err(_) => {
          println!("{layer}: chord={chord:.6} epsilon={epsilon:.6} TIMEOUT after {timeout} s");
        }
      }
    }
  }
}
