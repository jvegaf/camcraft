//! The corpus board's top non-copper clear, end to end through `cam-cli ncc`.
//!
//! The fill of `kicad-2l-simple`'s top copper is clipped against the copper keep-out, and that
//! difference used to be refused by the arrangement with «the arrangement revisits a piece». The
//! refusal is a kernel question, so this test asks it on the real board: the import is the folder
//! import at the tolerance the reproduction names, the toolpath cites every copper-top and outline
//! contour, and the CLI runs the same derivation the app does.
//!
//! What it asserts is the observable contract: exit 0, a non-empty program, and a report line
//! that never carries the arrangement refusal. The fill's own pinch is a separate, pre-existing
//! limitation of the offset kernel: on this board a remainder of 66.387794 mm² carries a 15 µm
//! slit, and the whole-contour offset refuses it at every distance down to the floor. That is
//! reported as `degraded`, honestly, and the test pins the marker to that reason instead of
//! letting a refusal hide behind it.

use std::path::{Path, PathBuf};
use std::process::Output;

use cam_import::{import_folder, ImportOptions};
use cam_model::{
  Document, FillMethod, LayerRole, MillingDirection, NonCopperClearParams, Operation, Toolpath,
};
use cam_store::document::save_document;
use cam_units::Length;

fn repository() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn corpus() -> PathBuf {
  repository().join("fixtures/corpus/kicad-2l-simple")
}

fn post() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).join("../cam-post/tests/fixtures/post_mm.pp")
}

fn scratch(name: &str) -> PathBuf {
  let directory =
    std::env::temp_dir().join(format!("camncc-corpus-{}-{name}", std::process::id()));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("scratch directory");
  directory
}

/// The corpus board with one top clearing toolpath citing every copper-top and outline contour.
fn document() -> Document {
  let imported = import_folder(
    &corpus(),
    &ImportOptions {
      tolerance: 0.01,
    },
  )
  .expect("the corpus board imports");
  let mut document = imported.document;
  document.setup.safe_z = Length::from_mm(1.0);

  let mut entity_ids = Vec::new();
  for role in [LayerRole::CopperTop, LayerRole::Outline] {
    for layer in document.layers.iter().filter(|layer| layer.role == role) {
      entity_ids.extend(layer.entities.iter().map(|entity| entity.id.clone()));
    }
  }

  document.toolpaths.push(Toolpath {
    id: "TP1".to_owned(),
    name: "Top clear".to_owned(),
    entity_ids,
    tool_id: None,
    tool_number: 1,
    operation: Operation::NonCopperClear(NonCopperClearParams {
      overlap: 0.6,
      margin: Length::from_mm(0.0),
      method: FillMethod::Standard,
      connect: false,
      contour: false,
      copper_offset: None,
      direction: MillingDirection::Climb,
      cut_depth: Length::from_mm(0.1),
      rest: false,
    }),
  });
  document
}

fn run(arguments: &[&str]) -> Output {
  std::process::Command::new(env!("CARGO_BIN_EXE_cam-cli"))
    .args(arguments)
    .output()
    .expect("cam-cli runs")
}

fn stdout(output: &Output) -> String {
  String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
  String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn the_corpus_top_clear_completes_without_refusing() {
  let directory = scratch("top-clear");
  let document_path = directory.join("board.cmc");
  save_document(&document_path, &document()).expect("document saves");
  let out = directory.join("board.nc");

  // The reproduction's exact command: a program through the post into --out.
  let output = run(&[
    "ncc",
    &document_path.to_string_lossy(),
    "--diameter",
    "0.135",
    "--post",
    &post().to_string_lossy(),
    "--out",
    &out.to_string_lossy(),
    "--feed",
    "120",
    "--plunge",
    "25",
    "--spindle",
    "1000",
    "--tool",
    "1",
  ]);

  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  let program = std::fs::read_to_string(&out).expect("the program is on disk");
  assert!(!program.is_empty(), "a completed clear writes a program");
  assert!(
    stdout(&output).is_empty(),
    "the program goes to --out, not stdout"
  );

  // The report is the run without a post: the same derivation, its line on stdout.
  let output = run(&["ncc", &document_path.to_string_lossy(), "--diameter", "0.135"]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  let report = stdout(&output);
  let line = report
    .lines()
    .find(|line| line.starts_with("ncc Top clear:"))
    .unwrap_or_else(|| panic!("the run reports the clearing toolpath: {report:?}"));
  assert!(
    !line.contains("chained closed"),
    "the arrangement no longer refuses the corpus clip: {line}"
  );
  // The fixed-point join, the four-diameter bridge and the bounded detour around small keep-out
  // islands cut the 278 paths / 13229 moves of a single pass down to 87 paths / 12887 moves,
  // with the coverage test still pinning the area.
  let (_, counts) = line
    .split_once(": ")
    .unwrap_or_else(|| panic!("the report carries contour and move counts: {line:?}"));
  let (contours, moves) = counts
    .split_once(" contour(s), ")
    .unwrap_or_else(|| panic!("the report carries contour and move counts: {line:?}"));
  let contours: usize = contours.parse().expect("contour count");
  let moves: usize = moves
    .split_once(" move(s)")
    .expect("move count")
    .0
    .parse()
    .expect("move count");
  assert!(
    contours <= 100,
    "the joined clear stays below 101 paths, not the 278 of a single pass: {contours}"
  );
  assert!(
    moves <= 12900,
    "the joined clear stays near the 12887 moves of the straight-bridge join: {moves}"
  );
  if let Some((_, reason)) = line.split_once(" degraded: ") {
    assert!(
      reason.starts_with("an offset retry could not resolve a pinch:"),
      "the only degraded clear this board may report is the fill's unresolved pinch: {line}"
    );
  }
}
