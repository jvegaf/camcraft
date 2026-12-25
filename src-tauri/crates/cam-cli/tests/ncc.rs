//! Regression tests for `cam-cli ncc`: the command calls the derivation `cam-app` owns, so what it
//! prints and emits must match that derivation. The two goldens below are pinned from the real
//! binary on this fixture: exit code, exact stdout, and exact program text.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use cam_geom::{Contour, Point2};
use cam_model::{
  BoardSideUp, Document, Entity, EntityKind, FillMethod, Layer, LayerRole, MillingDirection,
  NonCopperClearParams, Operation, OriginCorner, Provenance, Side, Toolpath,
};
use cam_store::document::save_document;
use cam_units::Length;

const POST: &str = include_str!("../../cam-post/tests/fixtures/post_mm.pp");

/// What `cam-cli ncc` reported for the fixture, without a post-processor.
const REPORT: &str = "ncc Non-copper clear: 1 contour(s), 22 move(s)\nncc: 1 toolpath(s), 22 move(s)\n";

/// What `cam-cli ncc` wrote for the fixture, through the millimetre post.
///
/// This fixture post's rapid block omits `[Z]`, so the extra rapid to working clearance has no Z
/// word here; the GRBL test below checks the clearance Z reaches G-code through a post that writes
/// Z on rapid blocks.
const PROGRAM: &str = "( Non-copper clear )\r\n\
( CamPilot fixture Mach3 Arcs (mm) (*.nc) )\r\n\
N0G00G17G90G21\r\n\
N10T1M06\r\n\
N20S18000M03\r\n\
N30G00X1.0000Y1.0000\r\n\
N40G00\r\n\
N50G01Z-0.1000F30.0\r\n\
N60G01X2.3000F100.0\r\n\
N70G01Y1.8000\r\n\
N80G01X1.8000\r\n\
N90G01Y4.2000\r\n\
N100G01X2.3000\r\n\
N110G01Y4.7000\r\n\
N120G01X5.7000\r\n\
N130G01Y4.2000\r\n\
N140G01X6.2000\r\n\
N150G01Y1.8000\r\n\
N160G01X5.7000\r\n\
N170G01Y1.3000\r\n\
N180G01X2.3000\r\n\
N190G01Y1.0000\r\n\
N200G01X7.0000\r\n\
N210G01Y5.0000\r\n\
N220G01X1.0000\r\n\
N230G01Y1.0000\r\n\
N240G00Z5.0000\r\n\
N250G00Z5.0000\r\n\
N260G00X0.0000Y0.0000\r\n\
N270M05\r\n\
N280M30\r\n";

fn binary() -> &'static str {
  env!("CARGO_BIN_EXE_cam-cli")
}

fn scratch(name: &str) -> PathBuf {
  let directory = std::env::temp_dir().join(format!("camncc-{}-{name}", std::process::id()));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("scratch directory");
  directory
}

fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Contour {
  Contour::from_points(
    &[
      Point2::new(x0, y0),
      Point2::new(x1, y0),
      Point2::new(x1, y1),
      Point2::new(x0, y1),
    ],
    true,
  )
  .expect("rectangle")
}

/// An 8 x 6 mm board: an outline layer holding the board rectangle, a copper layer holding a
/// 2 x 2 mm square, and one clearing toolpath citing both, with a 0.5 mm margin and a 0.2 mm copper
/// offset.
fn document() -> Document {
  let mut document = Document::new(cam_model::Job {
    width: Length::from_mm(8.0),
    height: Length::from_mm(6.0),
    thickness: Length::from_mm(1.6),
    origin: OriginCorner::BottomLeft,
    side_up: BoardSideUp::Top,
  });
  document.layers.push(Layer {
    id: "L1".to_owned(),
    name: "outline".to_owned(),
    role: LayerRole::Outline,
    side: Side::Both,
    color: "#00ff00".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "E1".to_owned(),
      kind: EntityKind::Contour {
        contour: rectangle(0.0, 0.0, 8.0, 6.0),
      },
      source: Provenance::default(),
    }],
  });
  document.layers.push(Layer {
    id: "L2".to_owned(),
    name: "top".to_owned(),
    role: LayerRole::CopperTop,
    side: Side::Top,
    color: "#cc0000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "E2".to_owned(),
      kind: EntityKind::Contour {
        contour: rectangle(3.0, 2.0, 5.0, 4.0),
      },
      source: Provenance::default(),
    }],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".to_owned(),
    name: "Non-copper clear".to_owned(),
    entity_ids: vec!["E1".to_owned(), "E2".to_owned()],
    tool_id: None,
    tool_number: 1,
    operation: Operation::NonCopperClear(NonCopperClearParams {
      overlap: 0.2,
      margin: Length::from_mm(0.5),
      method: FillMethod::Standard,
      connect: false,
      contour: false,
      copper_offset: Some(Length::from_mm(0.2)),
      direction: MillingDirection::Climb,
      cut_depth: Length::from_mm(0.1),
    rest: false,
    }),
  });
  document
}

fn write_document(directory: &Path) -> PathBuf {
  write_named(directory, "board.cmc", &document())
}

fn write_named(directory: &Path, name: &str, document: &Document) -> PathBuf {
  let path = directory.join(name);
  save_document(&path, document).expect("document saves");
  path
}

/// An 8 x 6 mm board whose clearing margin (100 mm) is wider than the board, so the derivation
/// `cam-app` owns refuses it geometrically. This is what the CLI's failure text is pinned against.
fn document_with_unclearable_geometry() -> Document {
  let mut document = document();
  document.toolpaths[0].entity_ids = vec!["E2".to_owned()];
  let Operation::NonCopperClear(params) = &mut document.toolpaths[0].operation else {
    unreachable!("the fixture is a clearing toolpath")
  };
  params.margin = Length::from_mm(100.0);
  document
}

fn run(arguments: &[&str]) -> Output {
  Command::new(binary())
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
fn ncc_still_reports_what_it_reported_before_the_derivation_moved() {
  let directory = scratch("report");
  let document = write_document(&directory);
  let path = document.to_string_lossy().into_owned();

  let output = run(&["ncc", &path, "--diameter", "1.0"]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  assert_eq!(stdout(&output), REPORT, "{}", stderr(&output));
}

#[test]
fn ncc_still_emits_the_program_it_emitted_before_the_derivation_moved() {
  let directory = scratch("program");
  let document = write_document(&directory);
  let path = document.to_string_lossy().into_owned();
  let post = directory.join("post.pp");
  std::fs::write(&post, POST).expect("post writes");
  let post = post.to_string_lossy().into_owned();
  let out = directory.join("board.nc");
  let out_text = out.to_string_lossy().into_owned();

  let output = run(&[
    "ncc",
    &path,
    "--post",
    &post,
    "--out",
    &out_text,
    "--diameter",
    "1.0",
    "--tool",
    "1",
    "--feed",
    "100",
    "--plunge",
    "30",
    "--spindle",
    "18000",
  ]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  assert_eq!(stdout(&output), "", "the program goes to --out, not stdout");
  assert!(
    stderr(&output).starts_with("wrote "),
    "the run says where it wrote the program: {}",
    stderr(&output)
  );

  let emitted = std::fs::read_to_string(&out).expect("the program is on disk");
  assert_eq!(emitted, PROGRAM, "the emitted program is unchanged");
}

/// The clearance rapid is real G-code, not just a move in the stream: through a post whose rapid
/// block writes Z, the tool drops to 0.5 mm above the stock at G0 before feeding the 0.6 mm plunge.
#[test]
fn ncc_emits_a_working_clearance_rapid_before_the_plunge() {
  use cam_post::GRBL_POST;

  let directory = scratch("clearance");
  let document = write_document(&directory);
  let post = directory.join("grbl.pp");
  std::fs::write(&post, GRBL_POST).expect("post writes");
  let out = directory.join("board.nc");
  let output = run(&[
    "ncc",
    &document.to_string_lossy(),
    "--post",
    &post.to_string_lossy(),
    "--out",
    &out.to_string_lossy(),
    "--diameter",
    "1.0",
    "--tool",
    "1",
    "--feed",
    "100",
    "--plunge",
    "30",
  ]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  let program = std::fs::read_to_string(&out).expect("the program is on disk");
  let clearance = program
    .lines()
    .position(|line| line == "G0Z0.500")
    .unwrap_or_else(|| panic!("the rapid to working clearance is in the program:\n{program}"));
  assert_eq!(
    program.lines().nth(clearance - 1),
    Some("G0X1.000Y1.000Z5.000"),
    "the approach still rapids to safe Z first:\n{program}"
  );
  assert_eq!(
    program.lines().nth(clearance + 1),
    Some("G1Z-0.100F30.0"),
    "the feed plunge starts at working clearance:\n{program}"
  );
}

#[test]
fn ncc_still_reports_a_clearing_failure_the_way_it_always_has() {
  let directory = scratch("geometry");
  let document = write_named(&directory, "margin.cmc", &document_with_unclearable_geometry());
  let path = document.to_string_lossy().into_owned();

  let output = run(&["ncc", &path, "--diameter", "1.0"]);
  assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
  assert_eq!(stdout(&output), "", "a failed run writes no report");
  assert_eq!(
    stderr(&output),
    "error: ncc \"Non-copper clear\": edit refused: a region offset leaves no material: every \
     offset piece is closer to an original boundary than the distance\n",
    "the failure text is the CLI's, not the derivation's"
  );
}

/// A board outline drawn as a stroke ring: an outer contour and an inner hole contour, the shape a
/// Gerber profile layer composes (a 0.1 mm aperture swept along the edge). The board is the interior
/// the ring encloses, not the 0.1 mm band between its two loops, so clearing it must produce a fill,
/// not an empty pass.
fn stroked_ring_document() -> Document {
  let mut document = Document::new(cam_model::Job {
    width: Length::from_mm(15.275),
    height: Length::from_mm(40.0),
    thickness: Length::from_mm(1.6),
    origin: OriginCorner::BottomLeft,
    side_up: BoardSideUp::Top,
  });
  document.layers.push(Layer {
    id: "L1".to_owned(),
    name: "outline".to_owned(),
    role: LayerRole::Outline,
    side: Side::Both,
    color: "#00ff00".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![
      Entity {
        id: "E1".to_owned(),
        kind: EntityKind::Contour {
          contour: rectangle(0.0, 0.0, 15.275, 40.0),
        },
        source: Provenance::default(),
      },
      Entity {
        id: "E2".to_owned(),
        kind: EntityKind::Contour {
          contour: rectangle(0.1, 0.1, 15.175, 39.9).reverse(),
        },
        source: Provenance::default(),
      },
    ],
  });
  document.layers.push(Layer {
    id: "L2".to_owned(),
    name: "top".to_owned(),
    role: LayerRole::CopperTop,
    side: Side::Top,
    color: "#cc0000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "E3".to_owned(),
      kind: EntityKind::Contour {
        contour: rectangle(6.0, 18.0, 9.0, 22.0),
      },
      source: Provenance::default(),
    }],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".to_owned(),
    name: "Top clear".to_owned(),
    entity_ids: vec!["E1".to_owned(), "E2".to_owned(), "E3".to_owned()],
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

/// The `(contours, moves)` a one-line ncc report states, so a test asserts the numbers and not a
/// snapshot of the wording.
fn report_counts(report: &str) -> (usize, usize) {
  let line = report
    .lines()
    .find(|line| line.starts_with("ncc Top clear:"))
    .unwrap_or_else(|| panic!("the report names the clearing toolpath: {report:?}"));
  // A degraded clear appends its reason, and the reason carries numbers too; the counts are the
  // part before that suffix.
  let counts = line.split(" degraded: ").next().unwrap_or(line);
  let numbers: Vec<usize> = counts
    .split(|c: char| !c.is_ascii_digit())
    .filter(|part| !part.is_empty())
    .map(|part| part.parse().expect("a count"))
    .collect();
  assert_eq!(numbers.len(), 2, "one contour count and one move count in {line:?}");
  (numbers[0], numbers[1])
}

#[test]
fn ncc_reports_a_complete_clear_in_its_report_line() {
  // The stroked-ring board used to be a real pinch the halved-step retry could not recover, so
  // the report carried a degraded marker. The fill now continues on every piece an offset
  // keeps, so the clear completes and the report is counts alone.
  let directory = scratch("degraded-report");
  let document = write_named(&directory, "ring.cmc", &stroked_ring_document());
  let path = document.to_string_lossy().into_owned();

  let output = run(&["ncc", &path, "--diameter", "0.135"]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  let report = stdout(&output);
  let line = report
    .lines()
    .find(|line| line.starts_with("ncc Top clear:"))
    .unwrap_or_else(|| panic!("the report names the clearing toolpath: {report:?}"));
  assert!(
    !line.contains(" degraded: "),
    "a complete clear carries no degraded marker: {line}"
  );
}

#[test]
fn ncc_clears_the_interior_of_a_stroked_outline() {
  let directory = scratch("stroked-ring");
  let document = write_named(&directory, "ring.cmc", &stroked_ring_document());
  let path = document.to_string_lossy().into_owned();

  let output = run(&["ncc", &path, "--diameter", "0.135"]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  let (contours, moves) = report_counts(&stdout(&output));
  assert!(
    contours > 0 && moves > 0,
    "clearing the board interior of a stroked ring yields contours, got {contours} contour(s), {moves} move(s)"
  );

  let post = directory.join("post.pp");
  std::fs::write(&post, POST).expect("post writes");
  let out = directory.join("ring.nc");
  let output = run(&[
    "ncc",
    &path,
    "--post",
    &post.to_string_lossy(),
    "--out",
    &out.to_string_lossy(),
    "--diameter",
    "0.135",
    "--tool",
    "1",
    "--feed",
    "120",
    "--plunge",
    "25",
    "--spindle",
    "1000",
  ]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  let program = std::fs::read_to_string(&out).expect("the program is on disk");
  assert!(
    program.lines().any(|line| line.contains("G01") && line.contains('Z')),
    "the program plunges into the cleared interior:\n{program}"
  );
}
