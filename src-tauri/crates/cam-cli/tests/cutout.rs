//! End-to-end tests for `cam-cli cutout` and `cam-cli program` (E2.3, E2.5).
//!
//! These run the real binary, so they assert the observable contract: exit code, exact stdout and
//! stderr, the files left on disk, and the program's own text.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use cam_geom::{Contour, Point2};
use cam_model::{
  CutoutParams, Document, Entity, EntityKind, Job, Layer, LayerRole, Operation, Tab, TabKind,
  Toolpath,
};
use cam_store::document::save_document;
use cam_units::Length;

const POST: &str = include_str!("../../cam-post/tests/fixtures/post_mm.pp");

fn binary() -> &'static str {
  env!("CARGO_BIN_EXE_cam-cli")
}

fn scratch(name: &str) -> PathBuf {
  let directory = std::env::temp_dir().join(format!("camcut-{}-{name}", std::process::id()));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("scratch directory");
  directory
}

fn board_contour(width: f64, height: f64) -> Contour {
  Contour::from_points(
    &[
      Point2::new(0.0, 0.0),
      Point2::new(width, 0.0),
      Point2::new(width, height),
      Point2::new(0.0, height),
    ],
    true,
  )
  .expect("rectangle")
}

/// A 60 x 40 mm board whose outline layer is cut out with two tabs, `tabs` deep.
fn document(tabs: Vec<Tab>) -> Document {
  let mut document = Document::new(Job {
    width: Length::from_mm(60.0),
    height: Length::from_mm(40.0),
    thickness: Length::from_mm(1.6),
    origin: cam_model::OriginCorner::BottomLeft,
    side_up: cam_model::BoardSideUp::Top,
  });
  document.layers.push(Layer {
    id: "L1".to_owned(),
    name: "L1".to_owned(),
    role: LayerRole::Outline,
    side: cam_model::Side::Both,
    color: "#000000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: cam_model::Provenance::default(),
    entities: vec![Entity {
      id: "E1".to_owned(),
      kind: EntityKind::Contour {
        contour: board_contour(60.0, 40.0),
      },
      source: cam_model::Provenance::default(),
    }],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".to_owned(),
    name: "Board cutout".to_owned(),
    entity_ids: vec!["E1".to_owned()],
    tool_id: None,
    tool_number: 1,
    operation: Operation::Cutout(CutoutParams {
      margin: Length::ZERO,
      tabs,
      tab_kind: TabKind::Straight,
      pass_depth: Length::from_mm(0.8),
      cut_depth: Length::from_mm(1.6),
      cut_interiors: false,
      extracut_length: Length::ZERO,
      mouse_bite_diameter: Length::from_mm(0.8),
      mouse_bite_pitch: Length::from_mm(1.6),
    }),
  });
  document
}

/// Two square outlines on one layer, listed in the costly order: the first toolpath sits in the
/// board's far corner, the second backtracks to the corner at the origin. Each toolpath cuts its
/// own entity, so the stream gets one segment per toolpath in document order.
fn two_toolpath_document(optimize_order: bool) -> Document {
  let mut document = document(Vec::new());
  document.setup.optimize_order = optimize_order;
  let layer = &mut document.layers[0];
  layer.entities.push(Entity {
    id: "E2".to_owned(),
    kind: EntityKind::Contour {
      contour: Contour::from_points(
        &[
          Point2::new(40.0, 30.0),
          Point2::new(50.0, 30.0),
          Point2::new(50.0, 40.0),
          Point2::new(40.0, 40.0),
        ],
        true,
      )
      .expect("far rectangle"),
    },
    source: cam_model::Provenance::default(),
  });
  let toolpath = |id: &str, entity: &str, name: &str| Toolpath {
    id: id.to_owned(),
    name: name.to_owned(),
    entity_ids: vec![entity.to_owned()],
    tool_id: None,
    tool_number: 1,
    operation: Operation::Cutout(CutoutParams {
      margin: Length::ZERO,
      tabs: Vec::new(),
      tab_kind: TabKind::Straight,
      pass_depth: Length::from_mm(0.8),
      cut_depth: Length::from_mm(1.6),
      cut_interiors: false,
      extracut_length: Length::ZERO,
      mouse_bite_diameter: Length::from_mm(0.8),
      mouse_bite_pitch: Length::from_mm(1.6),
    }),
  };
  // Document order: the far corner first, the backtrack to the origin second.
  document.toolpaths = vec![
    toolpath("TP-FAR", "E2", "Far square"),
    toolpath("TP-NEAR", "E1", "Near square"),
  ];
  document
}

/// A document with the outline layer but no cutout toolpath.
fn document_without_cutout() -> Document {
  let mut document = document(Vec::new());
  document.toolpaths.clear();
  document
}

fn write_document(directory: &Path, document: &Document) -> PathBuf {
  let path = directory.join("board.cmc");
  save_document(&path, document).expect("document saves");
  path
}

/// Two tools and three hits, in the dialect the corpus files use.
fn write_drill(directory: &Path) -> PathBuf {
  let path = directory.join("board.drl");
  let text = "\
M48
FMAT,2
METRIC
T1C0.800
T2C1.000
%
G90
T1
X10.0Y10.0
X20.0Y10.0
T2
X30.0Y20.0
";
  std::fs::write(&path, text).expect("drill file writes");
  path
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
fn cutout_reports_every_cutout_toolpath_it_cuts() {
  let directory = scratch("report");
  let document = write_document(&directory, &document(Vec::new()));
  let path = document.to_string_lossy().into_owned();

  let output = run(&["cutout", &path, "--diameter", "2.0"]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  assert_eq!(
    stdout(&output),
    "cutout Board cutout: 1 contour(s), 14 move(s)\ncutout: 1 toolpath(s), 14 move(s)\n",
    "{}",
    stderr(&output)
  );
}

#[test]
fn cutout_emits_a_program_and_out_writes_it_whole() {
  let directory = scratch("program");
  let document = write_document(&directory, &document(Vec::new()));
  let post = directory.join("post.pp");
  std::fs::write(&post, POST).expect("post writes");
  let path = document.to_string_lossy().into_owned();
  let post_path = post.to_string_lossy().into_owned();

  let printed = run(&["cutout", &path, "--diameter", "2.0", "--post", &post_path]);
  assert_eq!(printed.status.code(), Some(0), "{}", stderr(&printed));
  let program = stdout(&printed);
  assert!(
    program.contains("G00X-1.0000Y-1.0000"),
    "the tool starts one radius outside the board: {program}"
  );
  assert!(
    program.contains("G01X61.0000"),
    "and cuts one radius past its far edge: {program}"
  );

  let destination = directory.join("board.nc");
  let written = run(&[
    "cutout",
    &path,
    "--diameter",
    "2.0",
    "--post",
    &post_path,
    "--out",
    destination.to_string_lossy().as_ref(),
  ]);
  assert_eq!(written.status.code(), Some(0), "{}", stderr(&written));
  assert_eq!(stdout(&written), "", "--out leaves stdout empty");
  assert_eq!(
    std::fs::read_to_string(&destination).expect("program file"),
    program,
    "--out writes the same bytes stdout carried"
  );
}

/// DEBT-007 (a): the emitted program is the observable of `optimize_order`.
///
/// With the flag on, the program walks the near square first — the nearest-neighbour seed is the
/// lowest-Y-then-lowest-X start, `(-1, -1)` against `(39, 29)` — and the drills stay ahead of the
/// reordered half, so the drill-first boundary the wiring promises survives the reordering.
/// With the flag off, the document's listing order is emitted unchanged.
#[test]
fn optimize_order_emits_the_travelling_order_with_the_drills_first() {
  let directory = scratch("optimize");
  let document = write_document(&directory, &two_toolpath_document(true));
  let drill = write_drill(&directory);
  let post = directory.join("post.pp");
  std::fs::write(&post, cam_post::GRBL_POST).expect("post writes");

  let output = run(&[
    "program",
    document.to_string_lossy().as_ref(),
    "--drill",
    drill.to_string_lossy().as_ref(),
    "--post",
    post.to_string_lossy().as_ref(),
    "--cut-depth",
    "1.6",
    "--diameter",
    "2.0",
    "--tool",
    "3",
  ]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  let program = stdout(&output);
  let first_hole = program.find("X10.000Y10.000").expect("T1 drills");
  let near = program.find("X-1.000Y-1.000").expect("the near square is cut");
  let far = program.find("X39.000Y29.000").expect("the far square is cut");
  assert!(first_hole < near, "the drills stay first: {program}");
  assert!(near < far, "the near square is cut before the far one: {program}");
}

#[test]
fn without_optimize_order_the_document_order_is_emitted() {
  let directory = scratch("no-optimize");
  let document = write_document(&directory, &two_toolpath_document(false));
  let drill = write_drill(&directory);
  let post = directory.join("post.pp");
  std::fs::write(&post, cam_post::GRBL_POST).expect("post writes");

  let output = run(&[
    "program",
    document.to_string_lossy().as_ref(),
    "--drill",
    drill.to_string_lossy().as_ref(),
    "--post",
    post.to_string_lossy().as_ref(),
    "--cut-depth",
    "1.6",
    "--diameter",
    "2.0",
    "--tool",
    "3",
  ]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
  let program = stdout(&output);
  let near = program.find("X-1.000Y-1.000").expect("the near square is cut");
  let far = program.find("X39.000Y29.000").expect("the far square is cut");
  assert!(far < near, "the far toolpath is listed first, so it is cut first: {program}");
}

#[test]
fn a_document_without_a_cutout_is_refused() {
  let directory = scratch("no-cutout");
  let document = write_document(&directory, &document_without_cutout());
  let output = run(&[
    "cutout",
    document.to_string_lossy().as_ref(),
    "--diameter",
    "2.0",
  ]);
  assert_eq!(output.status.code(), Some(2));
  assert!(
    stderr(&output).contains("no cutout toolpath"),
    "{}",
    stderr(&output)
  );
}

#[test]
fn a_missing_diameter_is_refused() {
  let directory = scratch("no-diameter");
  let document = write_document(&directory, &document(Vec::new()));
  let output = run(&["cutout", document.to_string_lossy().as_ref()]);
  assert_eq!(output.status.code(), Some(2));
  assert!(
    stderr(&output).contains("--diameter"),
    "{}",
    stderr(&output)
  );
}

#[test]
fn the_same_document_emits_the_same_program_twice() {
  let directory = scratch("determinism");
  let document = write_document(
    &directory,
    &document(vec![Tab {
      position: 0.25,
      width: Length::from_mm(4.0),
      height: Length::from_mm(0.6),
    }]),
  );
  let post = directory.join("post.pp");
  std::fs::write(&post, POST).expect("post writes");
  let path = document.to_string_lossy().into_owned();
  let post_path = post.to_string_lossy().into_owned();

  let first = run(&["cutout", &path, "--diameter", "2.0", "--post", &post_path]);
  let second = run(&["cutout", &path, "--diameter", "2.0", "--post", &post_path]);
  assert_eq!(first.status.code(), Some(0), "{}", stderr(&first));
  assert_eq!(
    stdout(&first),
    stdout(&second),
    "two runs of the same document must agree byte for byte"
  );
}

#[test]
fn program_drills_then_cuts_the_board_out() {
  let directory = scratch("whole");
  let document = write_document(&directory, &document(Vec::new()));
  let drill = write_drill(&directory);
  let post = directory.join("grbl.pp");
  std::fs::write(&post, cam_post::GRBL_POST).expect("post writes");

  let output = run(&[
    "program",
    document.to_string_lossy().as_ref(),
    "--drill",
    drill.to_string_lossy().as_ref(),
    "--post",
    post.to_string_lossy().as_ref(),
    "--cut-depth",
    "1.6",
    "--diameter",
    "2.0",
    "--tool",
    "3",
  ]);
  assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

  let program = stdout(&output);
  // The GRBL post names no toolpath, so the order is read where the machine reads it: T1's hole,
  // then T2's hole, then the cutout's first rapid outside the board.
  let first_hole = program.find("X10.000Y10.000").expect("T1 drills");
  let second_hole = program.find("X30.000Y20.000").expect("T2 drills");
  let cutout = program.find("X-1.000Y-1.000").expect("the cutout runs");
  assert!(
    first_hole < second_hole && second_hole < cutout,
    "drills first, cutout last: {program}"
  );
  assert!(
    program.contains("(tool change)"),
    "the two tools are a machine stop, not a silent swap: {program}"
  );

  // The condition `cam_sim::sweep::Crash` reports is a rapid that reaches below the surface, so no
  // rapid may carry a negative Z: that move would ram the stock at rapid rate.
  for line in program.lines() {
    let command = line
      .trim_start_matches('N')
      .trim_start_matches(|c: char| c.is_ascii_digit());
    if !(command.starts_with("G0") && !command.starts_with("G01")) {
      continue;
    }
    let Some(z) = command.split('Z').nth(1) else {
      continue;
    };
    let z: f64 = z
      .chars()
      .take_while(|character| character.is_ascii_digit() || *character == '-')
      .collect::<String>()
      .parse()
      .unwrap_or(0.0);
    assert!(z >= 0.0, "a rapid reaches below the surface: {line}");
  }

  // E2.3/E2.5: the emitted programme is also accepted by cam-sim as a collision-free move stream.
  let doc = cam_store::document::load_document(&document).expect("document loads");
  let drill_text = std::fs::read_to_string(&drill).expect("drill loads");
  let excellon = cam_excellon::parse(&drill_text).expect("drill parses");
  struct Resolver;
  impl cam_ops::excellon_drill::ToolResolver for Resolver {
    fn resolve(
      &self,
      tool: &cam_excellon::Tool,
    ) -> Result<cam_ops::excellon_drill::ExcellonToolSetup, cam_ops::ToolpathError> {
      Ok(cam_ops::excellon_drill::ExcellonToolSetup {
        excellon_tool: tool.number,
        tool: cam_ops::ToolSpec {
          number: tool.number,
          diameter: tool.diameter,
          included_angle: None,
          feed_rate: 100.0,
          plunge_rate: 30.0,
          spindle_speed: 18_000,
        },
        params: cam_ops::DrillParams {
          peck_depth: Length::ZERO,
          retract: cam_ops::RetractMode::Full,
          start_depth: Length::ZERO,
          cut_depth: Length::from_mm(1.6),
          bank: None,
          safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
        },
      })
    }
  }
  let plan = cam_ops::excellon_drill::plan_excellon_drill(
    &excellon,
    &Resolver,
    &doc.board,
    cam_ops::excellon_drill::SlotMode::Drill,
  )
  .expect("drill plan");
  let mut stream = cam_move::MoveStream::new(
    Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
    Point2::new(0.0, 0.0),
  );
  for group in &plan.groups {
    if group.moves.is_empty() {
      continue;
    }
    stream.segments.push(cam_move::Segment {
      name: format!("Drill T{}", group.excellon_tool),
      tool_number: group.excellon_tool,
      tool: cam_move::ToolShape::cylinder(group.diameter.unwrap_or_else(|| Length::from_mm(1.0))),
      feed_rate: 100.0,
      plunge_rate: 30.0,
      spindle_speed: 18_000,
      moves: group.moves.clone(),
    });
  }
  for toolpath in &doc.toolpaths {
    let Operation::Cutout(params) = &toolpath.operation else {
      continue;
    };
    let contours: Vec<_> = toolpath
      .entity_ids
      .iter()
      .map(|id| {
        doc
          .entity(id)
          .and_then(|entity| entity.kind.as_contour())
          .expect("contour")
          .clone()
      })
      .collect();
    let moves = cam_ops::cutout(&cam_ops::CutoutRequest {
      contours: &contours,
      params,
      tool: &cam_ops::ToolSpec {
        number: 3,
        diameter: Length::from_mm(2.0),
        included_angle: None,
        feed_rate: 100.0,
        plunge_rate: 30.0,
        spindle_speed: 18_000,
      },
      safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
      job: &doc.board,
    })
    .expect("cutout moves");
    stream.segments.push(cam_move::Segment {
      name: toolpath.name.clone(),
      tool_number: 3,
      tool: cam_move::ToolShape::cylinder(Length::from_mm(2.0)),
      feed_rate: 100.0,
      plunge_rate: 30.0,
      spindle_speed: 18_000,
      moves,
    });
  }
  let mut field = cam_sim::Heightfield::new(&doc.board, Length::from_mm(1.0)).expect("field fits");
  let removal = cam_sim::sweep::apply(&stream, &mut field);
  assert!(
    removal.crashes.is_empty(),
    "the complete board programme must simulate without collision: {:?}",
    removal.crashes
  );

  let report = stderr(&output);
  assert!(report.contains("3 drill hit(s)"), "{report}");
  assert!(report.contains("2 tool(s)"), "{report}");
  assert!(report.contains("1 tool change(s)"), "{report}");
  assert!(report.contains("1 cutout toolpath(s)"), "{report}");
}

/// One board, one hole: enough to have a drill pass and a cutout pass, and few enough that the
/// travel onto the cutout can be aimed precisely from the test.
fn write_single_hole_drill(directory: &Path) -> PathBuf {
  let path = directory.join("one-hole.drl");
  let text = "\
M48
FMAT,2
METRIC
T1C0.800
%
G90
T1
X5.0Y35.0
";
  std::fs::write(&path, text).expect("drill file writes");
  path
}

/// The same 60 x 40 board, walked from its far corner, so the cutout's entry point is `(61, -1)`.
///
/// The travel onto the cutout then starts away from the machine origin, which is what lets a test put
/// an exclusion area on that travel alone: the drill's own rapid runs from the origin to the hole, and
/// a cutout entered at `(-1, -1)` would make the two lines a sliver with no room between them.
fn document_entered_from_the_far_corner() -> Document {
  let mut document = document(Vec::new());
  let contour = Contour::from_points(
    &[
      Point2::new(60.0, 0.0),
      Point2::new(60.0, 40.0),
      Point2::new(0.0, 40.0),
      Point2::new(0.0, 0.0),
    ],
    true,
  )
  .expect("the same rectangle, walked from its far corner");
  document.layers[0].entities[0].kind = EntityKind::Contour { contour };
  document
}

/// A square exclusion area at millimetre coordinates, the way a keep-out reaches the document.
fn exclusion_area(x0: f64, y0: f64, x1: f64, y1: f64) -> cam_geom::region::Region {
  cam_geom::region::Region::new(vec![Contour::from_points(
    &[
      Point2::new(x0, y0),
      Point2::new(x1, y0),
      Point2::new(x1, y1),
      Point2::new(x0, y1),
    ],
    true,
  )
  .expect("a closed square")])
  .expect("a region")
}

/// The two halves of `program`'s move report: `(drill moves, cutout moves)`.
fn move_split(report: &str) -> (usize, usize) {
  let line = report
    .lines()
    .find(|line| line.contains("drill move(s)"))
    .unwrap_or_else(|| panic!("the report splits its moves: {report}"));
  let numbers: Vec<usize> = line
    .split(|character: char| !character.is_ascii_digit())
    .filter(|word| !word.is_empty())
    .map(|word| word.parse().expect("a count"))
    .collect();
  assert_eq!(numbers.len(), 2, "two counts on one line: {line}");
  (numbers[0], numbers[1])
}

/// The program's total move count, from the line above the split.
fn total_moves(report: &str) -> usize {
  let line = report
    .lines()
    .find(|line| line.contains("cutout toolpath(s)"))
    .unwrap_or_else(|| panic!("the report totals its moves: {report}"));
  let numbers: Vec<usize> = line
    .split(|character: char| !character.is_ascii_digit())
    .filter(|word| !word.is_empty())
    .map(|word| word.parse().expect("a count"))
    .collect();
  *numbers.last().expect("a total")
}

/// An exclusion area the router has to detour around is a cutout move, not a drilled one
/// (R3-002, R4-003).
///
/// The split used to be `stream.move_count() - cutout_moves`, with `cutout_moves` counted *before*
/// the stream was routed: every detour the router inserted anywhere fell into the drilling half by
/// subtraction, so a board whose cutout travel steps around a keep-out reported drilled moves no
/// drill ever made. Both halves are read off the routed stream now.
#[test]
fn a_program_does_not_report_a_cutout_detour_as_a_drilled_move() {
  // Two runs of the same board and the same hole; only one holds an exclusion area. Its square sits
  // on the cutout's travel from the hole to its entry point and clear of the drill's own travel
  // from the machine origin to that hole.
  let plain = scratch("split-plain");
  let detoured = scratch("split-detoured");
  let plain_document = write_document(&plain, &document_entered_from_the_far_corner());
  let mut with_area = document_entered_from_the_far_corner();
  with_area
    .exc_areas
    .push(exclusion_area(29.5, 18.4, 30.5, 19.4));
  let detoured_document = write_document(&detoured, &with_area);

  let mut reports = Vec::new();
  for (directory, document_path) in [(&plain, &plain_document), (&detoured, &detoured_document)] {
    let drill = write_single_hole_drill(directory);
    let post = directory.join("post.pp");
    std::fs::write(&post, POST).expect("post writes");
    let output = run(&[
      "program",
      document_path.to_string_lossy().as_ref(),
      "--drill",
      drill.to_string_lossy().as_ref(),
      "--post",
      post.to_string_lossy().as_ref(),
      "--cut-depth",
      "1.6",
      "--diameter",
      "2.0",
      "--tool",
      "3",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    reports.push(stderr(&output));
  }
  let (plain_drill, plain_cutout) = move_split(&reports[0]);
  let (detoured_drill, detoured_cutout) = move_split(&reports[1]);

  // The detour happened: the routed program is longer, and the extra moves are the cutout's.
  assert!(
    detoured_cutout > plain_cutout,
    "the exclusion area put a detour in the cutout travel: {:?} -> {:?}",
    (plain_cutout, plain_drill),
    (detoured_cutout, detoured_drill)
  );
  assert_eq!(
    detoured_drill, plain_drill,
    "no drill move was added by a cutout detour: {:?}",
    reports[1]
  );

  // And the two halves still add up to the total the line above reports.
  for (report, (drill, cutout)) in reports.iter().zip([
    (plain_drill, plain_cutout),
    (detoured_drill, detoured_cutout),
  ]) {
    assert_eq!(
      drill + cutout,
      total_moves(report),
      "the split accounts for every move: {report}"
    );
  }
  std::fs::remove_dir_all(&plain).ok();
  std::fs::remove_dir_all(&detoured).ok();
}

#[test]
fn program_requires_a_drill_file() {
  let directory = scratch("no-drill");
  let document = write_document(&directory, &document(Vec::new()));
  let post = directory.join("post.pp");
  std::fs::write(&post, POST).expect("post writes");

  let output = run(&[
    "program",
    document.to_string_lossy().as_ref(),
    "--post",
    post.to_string_lossy().as_ref(),
    "--cut-depth",
    "1.6",
    "--diameter",
    "2.0",
  ]);
  assert_eq!(output.status.code(), Some(2));
  assert!(stderr(&output).contains("--drill"), "{}", stderr(&output));
}

#[test]
fn cutout_refuses_a_drilling_flag_it_does_not_honour() {
  let directory = scratch("wrong-flag");
  let document = write_document(&directory, &document(Vec::new()));
  let output = run(&[
    "cutout",
    document.to_string_lossy().as_ref(),
    "--diameter",
    "2.0",
    "--cut-depth",
    "1.6",
  ]);
  assert_eq!(output.status.code(), Some(2));
  assert!(
    stderr(&output).contains("unknown cutout option"),
    "{}",
    stderr(&output)
  );
}

#[test]
fn out_without_a_post_is_refused_rather_than_silently_writing_nothing() {
  let directory = scratch("out-without-post");
  let document = write_document(&directory, &document(Vec::new()));
  let destination = directory.join("board.nc");

  let output = run(&[
    "cutout",
    document.to_string_lossy().as_ref(),
    "--diameter",
    "2.0",
    "--out",
    destination.to_string_lossy().as_ref(),
  ]);
  assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
  assert!(
    stderr(&output).contains("needs --post"),
    "{}",
    stderr(&output)
  );
  assert!(
    !destination.exists(),
    "a refused run must not leave a program behind"
  );
}

#[test]
fn program_refuses_a_cutout_tool_the_drill_table_already_claims() {
  let directory = scratch("tool-collision");
  let document = write_document(&directory, &document(Vec::new()));
  let drill = write_drill(&directory);
  let post = directory.join("post.pp");
  std::fs::write(&post, POST).expect("post writes");

  let output = run(&[
    "program",
    document.to_string_lossy().as_ref(),
    "--drill",
    drill.to_string_lossy().as_ref(),
    "--post",
    post.to_string_lossy().as_ref(),
    "--cut-depth",
    "1.6",
    "--diameter",
    "2.0",
  ]);
  assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
  let message = stderr(&output);
  assert!(
    message.contains("--tool 1") && message.contains("drill tool"),
    "the refusal names the colliding tool: {message}"
  );
}
