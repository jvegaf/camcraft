//! Measure one corpus artefact, for the parity harness in `scripts/parity/`.
//!
//! This is deliberately a separate, standalone crate rather than a test inside the workspace, and the
//! reason is the process bound rather than the dependency: the two readers are dev-dependencies of
//! `crates/cam-geom` since task 044/W1c, which is what lets the in-workspace half measure real layers,
//! but keeping the measurer out of the workspace also keeps its cost out of `cargo test --workspace`.
//!
//! One artefact per process, on purpose. At the 2026-11-16 pin, 22 layers of the corpus took an
//! unbounded time in the geometry kernel; they are pinned `skipped` since E1.4's budget closure, so
//! nothing measures them right now — but un-skipping one is a one-line golden change, and the bound has
//! to exist before it is made. A process can be bounded by `timeout(1)` where a function call cannot,
//! so the harness records that bound as `status: "timeout"` instead of hanging CI.
//!
//! The two tolerances below the kernel's floor in this file are a declared exception to that floor, not
//! a survivor of the sweep that set it: task 121 S5.
//!
//! Usage: `parity-measure <artefact>` where the artefact is a `.gbr` or a `.drl`.
//! Output: one JSON object, on stdout, in the shape the goldens store under `<board>.<role>`.

use std::path::Path;

use serde_json::{Map, Number, Value};

/// The comparison tolerance the image of a layer is evaluated at, in millimetres.
///
/// **A declared exception to the kernel's floor, not a value the floor missed** (task 121 S5). The
/// kernel's comparison tolerance is `cam_geom::DEFAULT_EPSILON`, `0.01` mm since task 118, and this
/// harness evaluates the image below it on purpose: every golden in `fixtures/corpus/` was measured at
/// `1e-6`, which is what `DEFAULT_EPSILON` shipped as before task 118, so comparing at the floor today
/// would be comparing this tree against a different history instead of against what it measured.
///
/// What it is tied to: the committed goldens, and the identical literal in
/// `crates/cam-geom/tests/parity.rs`. What would have to happen for it to move: a re-pin of the whole
/// corpus in one reviewed commit — all 54 artefacts, each moved number classified by the README's
/// "When a golden moves" — because the image of every layer is a function of this number. It is *not*
/// recorded in the golden: a golden carries `flatten_tolerance_mm` and `timeout_seconds` and nothing
/// else, so a commit that moves this number has to say so in prose, or the next reader meets a large
/// unexplained diff. See "What a golden records, and what it does not" in `scripts/parity/README.md`.
///
/// The kernel's computational resolution is deliberately not set here: it is the kernel's own number,
/// not a knob of the measurement.
const IMAGE_TOLERANCE_MM: f64 = 1e-6;

/// The tolerance the contours are flattened at, in millimetres.
///
/// `points` counts the samples after flattening, so the count is a function of this number — and of the
/// policy's comparison tolerance, which is the band `Contour::tessellate` dedups within. That second
/// number is `cam_geom::DEFAULT_EPSILON`, not this one; the README section named on
/// [`IMAGE_TOLERANCE_MM`] is where that is spelled out, and it is why `points` is not recoverable from
/// the one tolerance the golden records. It is a separate constant from [`IMAGE_TOLERANCE_MM`] because
/// they answer different questions: the first decides how finely the boolean engine treats a curve
/// while it works, the second how finely the resulting contour is walked.
///
/// The **second half of the declared exception**: `0.001` was the kernel's chord floor
/// (`cam_geom::DEFAULT_CHORD`) until task 118 moved it to `0.01`, and the goldens were measured here,
/// so it stays here until the corpus is re-pinned as a whole. The golden does record it, as
/// `flatten_tolerance_mm`, so moving it alone is visible in the fixture diff; the dedup band that also
/// shapes `points` is not.
///
/// The policy actually built is `TolerancePolicy::with_default_epsilon(FLATTEN_TOLERANCE_MM)`: chord
/// error `0.001`, comparison tolerance `DEFAULT_EPSILON` (`0.01`), resolution `DEFAULT_RESOLUTION`,
/// arcs preserved, no simplification. `crates/cam-geom/tests/parity.rs` builds the same policy as
/// `TolerancePolicy::standard().with_chord(flatten_tolerance_mm)`; the two halves of the harness
/// compare apples to apples only while those stay equal, which is what the README's section on that
/// invariant says to check.
const FLATTEN_TOLERANCE_MM: f64 = 1e-3;

fn main() {
  let path = std::env::args_os()
    .nth(1)
    .expect("usage: parity-measure <artefact>");
  let path = Path::new(&path);
  let name = path
    .file_name()
    .and_then(|name| name.to_str())
    .unwrap_or_default();

  let measured = if name.ends_with(".gbr") {
    measure_gerber(path)
  } else if name.ends_with(".drl") {
    measure_drill(path)
  } else {
    panic!("{name:?} is neither a .gbr nor a .drl");
  };

  // A file that cannot be read is not a file the reader refused, and the difference decides whether the
  // harness is measuring or pretending to. `refused` means "the reader answered and said no"; an I/O
  // failure means nobody asked. Collapsing the two would let an unreadable artefact — a permission
  // change, a vanished file — match a golden already pinned as `refused` and report a false green, so
  // this exits non-zero and `collect.py` records `error`, which `run.sh` refuses to compare or pin.
  let measured = match measured {
    Ok(measured) => measured,
    Err(error) => {
      eprintln!("{name}: {error}");
      std::process::exit(1);
    }
  };

  println!(
    "{}",
    serde_json::to_string(&Value::Object(measured)).expect("serialise the measurement")
  );
}

/// What a Gerber layer comes to, or that it was refused.
///
/// A refusal is a measurement, not an absence: a file this reader cannot honour has zero polygons,
/// zero area and zero points, and the golden records that so the day it starts reading, the change is
/// visible. The *reason* is deliberately not stored here — the parser's message is prose that changes
/// when someone rewords a diagnostic, and a golden that moves for that reason is noise. The reason is
/// printed by the harness' readable report instead.
fn measure_gerber(path: &Path) -> Result<Map<String, Value>, String> {
  let refused = || Ok(refusal(0.0));

  let text = std::fs::read_to_string(path)
    .map_err(|error| format!("the file could not be read: {error}"))?;
  let name = path
    .file_name()
    .and_then(|name| name.to_str())
    .unwrap_or_default();
  let gerber = match cam_gerber::parse(&text) {
    Ok(gerber) => gerber,
    Err(error) => {
      eprintln!("{name}: {error}");
      return refused();
    }
  };
  // `image_folding` is `image` plus the number of boundary pieces the kernel folded into their
  // neighbours to get there. Measured and printed, deliberately not pinned: a fold is a diagnostic of
  // the arrangement, not a property of the artefact, and a pinned diagnostic nobody compares would go
  // stale silently.
  let (image, folded) =
    match gerber.image_folding(cam_geom::TolerancePolicy::uniform(IMAGE_TOLERANCE_MM)) {
      Ok(measured) => measured,
      Err(error) => {
        // The reason is not pinned (prose changes and a golden that moves for prose is noise), but it
        // is printed: a refusal nobody can read is a refusal nobody can fix.
        eprintln!("{name}: {error}");
        return refused();
      }
    };

  // `contour_area_mm2` is the sum of the absolute area of every boundary, and it is named that way
  // because it is not the material area of the layer: a region with a hole has two boundaries, and
  // subtracting the hole needs the parity depth of each boundary, which `Region` does not hand out.
  // The rule here is the one this repository's own boolean corpus already uses for the same reason
  // (`crates/cam-geom/tests/boolean_corpus.rs`), and it is spelled out rather than assumed: a board
  // outline reads as roughly twice its enclosed area, which is the signature of a sum and not of an
  // area. When material area becomes a question (D2, and the hole handling of G0.2), it gets its own
  // field and its own golden line, instead of silently changing what this one has always meant.
  let mut area = 0.0;
  let mut points = 0usize;
  for boundary in &image.boundaries {
    area += boundary.signed_area().abs();
    // `with_default_epsilon` takes the dedup band from `DEFAULT_EPSILON` and the chord error from
    // `FLATTEN_TOLERANCE_MM`; `crates/cam-geom/tests/parity.rs` asks for the same policy as
    // `TolerancePolicy::standard().with_chord(..)`. Both halves of the harness have to keep building
    // one policy, or `points` stops being comparable between the goldens and the workspace test.
    points += boundary
      .tessellate(cam_geom::TolerancePolicy::with_default_epsilon(
        FLATTEN_TOLERANCE_MM,
      ))
      .len();
  }

  let mut measured = Map::new();
  measured.insert("status".to_owned(), Value::String("parsed".to_owned()));
  measured.insert(
    "polygons".to_owned(),
    Value::Number((image.boundaries.len() as u64).into()),
  );
  measured.insert("folded".to_owned(), Value::Number((folded as u64).into()));
  measured.insert("contour_area_mm2".to_owned(), number(area));
  measured.insert("points".to_owned(), Value::Number((points as u64).into()));
  Ok(measured)
}

/// What an Excellon file comes to: how many tools it declares and how many features it asks for.
fn measure_drill(path: &Path) -> Result<Map<String, Value>, String> {
  let refused = || {
    let mut measured = Map::new();
    measured.insert("status".to_owned(), Value::String("refused".to_owned()));
    measured.insert("tools".to_owned(), Value::Number(0u64.into()));
    measured.insert("features".to_owned(), Value::Number(0u64.into()));
    Ok(measured)
  };

  let text = std::fs::read_to_string(path)
    .map_err(|error| format!("the file could not be read: {error}"))?;
  let drill = match cam_excellon::parse(&text) {
    Ok(drill) => drill,
    Err(_) => return refused(),
  };

  let mut measured = Map::new();
  measured.insert("status".to_owned(), Value::String("parsed".to_owned()));
  measured.insert(
    "tools".to_owned(),
    Value::Number((drill.tools.len() as u64).into()),
  );
  measured.insert(
    "features".to_owned(),
    Value::Number((drill.features.len() as u64).into()),
  );
  Ok(measured)
}

/// A refused Gerber layer: the three geometric metrics, all zero.
fn refusal(area: f64) -> Map<String, Value> {
  let mut measured = Map::new();
  measured.insert("status".to_owned(), Value::String("refused".to_owned()));
  measured.insert("polygons".to_owned(), Value::Number(0u64.into()));
  measured.insert("contour_area_mm2".to_owned(), number(area));
  measured.insert("points".to_owned(), Value::Number(0u64.into()));
  measured
}

/// A finite measurement as a JSON number that round-trips exactly.
///
/// `serde_json` with `float_roundtrip` writes the shortest representation that reads back as the same
/// bits, which is what makes the 1e-9 relative comparison in `compare.py` a comparison of the
/// measurement and not of its formatting.
fn number(value: f64) -> Value {
  Value::Number(Number::from_f64(value).expect("a finite measurement"))
}
