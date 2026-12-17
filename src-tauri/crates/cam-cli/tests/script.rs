//! End-to-end tests for the command language (M10 T1).
//!
//! These run the real binary on a real script file, so they assert the observable contract: the exit
//! code, the exact stdout and stderr, and the file left on disk.

use std::path::{Path, PathBuf};
use std::process::Command;

use cam_geom::{Contour, Point2};
use cam_model::{
  Document, Entity, EntityKind, IsolationKind, IsolationParams, Job, Layer, LayerRole,
  MillingDirection, Operation, Toolpath,
};
use cam_store::document::save_document;
use cam_units::Length;

fn binary() -> &'static str {
  env!("CARGO_BIN_EXE_cam-cli")
}

/// A scratch directory under `/var/tmp`: the brief forbids `/tmp`, which is a full tmpfs here.
fn scratch(name: &str) -> PathBuf {
  let directory =
    PathBuf::from("/var/tmp").join(format!("campilot-script-{}-{name}", std::process::id()));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("scratch directory");
  directory
}

fn rectangle_contour(width: f64, height: f64) -> Contour {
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

/// A document with two rectangular entities and one profile toolpath.
///
/// `parts` are the nesting parts the document already authors, as `(id, entity ids, instances)`: a
/// test of the script's own `part` command starts from none.
fn write_document(directory: &Path, parts: &[(&str, &[&str], usize)]) -> PathBuf {
  let mut document = Document::new(Job {
    width: Length::from_mm(200.0),
    height: Length::from_mm(100.0),
    thickness: Length::from_mm(18.0),
    origin: cam_model::OriginCorner::BottomLeft,
    side_up: cam_model::BoardSideUp::Top,
  });
  document.layers.push(Layer {
    id: "L1".to_owned(),
    name: "L1".to_owned(),
    role: LayerRole::Outline, /*was Geometry*/
    side: cam_model::Side::Both,
    color: "#000000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: cam_model::Provenance::default(),
    entities: vec![
      Entity {
        id: "E1".to_owned(),
        kind: EntityKind::Contour {
          contour: rectangle_contour(40.0, 30.0),
        },
        source: cam_model::Provenance::default(),
      },
      Entity {
        id: "E2".to_owned(),
        kind: EntityKind::Contour {
          contour: rectangle_contour(30.0, 20.0),
        },
        source: cam_model::Provenance::default(),
      },
    ],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".to_owned(),
    name: "Outside profile".to_owned(),
    entity_ids: vec!["E1".to_owned()],
    tool_id: None,
    tool_number: 1,
    operation: Operation::Isolation(IsolationParams {
      passes: 1,
      overlap: 0.5,
      direction: MillingDirection::Climb,
      kind: IsolationKind::Full,
      cut_depth: Length::from_mm(0.1),
      pass_depth: Length::ZERO,
      target_width: None,
      keep_pours: false,
    }),
  });

  if !parts.is_empty() {
    document.nesting = Some(cam_model::Nesting {
      sheets: Vec::new(),
      parts: parts
        .iter()
        .map(|(id, entity_ids, instances)| cam_model::NestingPart {
          id: (*id).to_owned(),
          entity_ids: entity_ids.iter().map(|id| (*id).to_owned()).collect(),
          instances: *instances,
        })
        .collect(),
      placements: Vec::new(),
      cost: None,
    });
  }

  let path = directory.join("parts.cmc");
  save_document(&path, &document).expect("document saved");
  path
}

/// A tool library with a 6 mm cutter as T1, so `emit` and `simulate` can name a tool.
fn write_script(directory: &Path, name: &str, text: &str) -> PathBuf {
  let path = directory.join(name);
  std::fs::write(&path, text).expect("script written");
  path
}

struct Outcome {
  code: i32,
  stdout: String,
  stderr: String,
}

fn outcome(output: std::process::Output) -> Outcome {
  Outcome {
    code: output.status.code().unwrap_or(-1),
    stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
    stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
  }
}

fn run(arguments: &[&str]) -> Outcome {
  outcome(
    Command::new(binary())
      .args(arguments)
      .output()
      .expect("the binary runs"),
  )
}

/// Run the binary with `directory` as its working directory, so a test can prove a command reaches no
/// ambient file.
fn run_in(directory: &Path, arguments: &[&str]) -> Outcome {
  outcome(
    Command::new(binary())
      .current_dir(directory)
      .env("CAM_CLI_DOCUMENT", "/var/tmp/decoy.cmc")
      .env("CAM_CLI_LIBRARY", "/var/tmp/decoy.sqlite")
      .env("CAM_CLI_POST", "/var/tmp/decoy.pp")
      .args(arguments)
      .output()
      .expect("the binary runs"),
  )
}

fn script_outcome(script: &Path) -> Outcome {
  run(&["script", script.to_str().expect("utf8")])
}

#[test]
fn a_bad_argument_count_reports_the_line_and_the_column_past_the_last_token() {
  let directory = scratch("bad-count");
  let document = write_document(&directory, &[]);
  let script = write_script(
    &directory,
    "bad-count.cam",
    &format!(
      "open {document}\nsheet 100\n",
      document = document.display()
    ),
  );

  let outcome = script_outcome(&script);
  assert_eq!(outcome.code, 2, "{}", outcome.stderr);
  assert_eq!(
    outcome.stderr,
    "error: line 2:10: sheet expects <width> <height> in millimetres, got 1 argument(s)\n"
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_bad_argument_count_after_a_quoted_token_reports_the_column_past_its_closing_quote() {
  let directory = scratch("bad-count-quoted");
  let document = write_document(&directory, &[]);
  let script = write_script(
    &directory,
    "bad-count-quoted.cam",
    &format!(
      "open {document}\nsheet \"100 200\"\n",
      document = document.display()
    ),
  );

  let outcome = script_outcome(&script);
  assert_eq!(outcome.code, 2, "{}", outcome.stderr);
  // `sheet "100 200"` is fifteen characters and the closing quote is the fifteenth, so the argument
  // the line does not have would have gone in column sixteen. Adding the token's text length to the
  // opening quote's column stops at fourteen: inside the token, two short of one past it.
  assert_eq!(
    outcome.stderr,
    "error: line 2:16: sheet expects <width> <height> in millimetres, got 1 argument(s)\n"
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_bad_value_reports_the_line_and_column_of_the_offending_token() {
  let directory = scratch("bad-value");
  let document = write_document(&directory, &[]);
  let script = write_script(
    &directory,
    "bad-value.cam",
    &format!(
      "open {document}\nsheet 100 wide\n",
      document = document.display()
    ),
  );

  let outcome = script_outcome(&script);
  assert_eq!(outcome.code, 2, "{}", outcome.stderr);
  assert_eq!(
    outcome.stderr,
    "error: line 2:11: sheet expects a height in millimetres, got \"wide\"\n"
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_model_refusal_names_the_script_line_and_the_model_message() {
  let directory = scratch("model-refusal");
  let document = write_document(&directory, &[]);
  let saved = directory.join("never.cmc");
  let script = write_script(
    &directory,
    "model.cam",
    &format!(
      "\
open {document}
sheet 0 100
save {saved}
",
      document = document.display(),
      saved = saved.display()
    ),
  );

  let outcome = script_outcome(&script);
  assert_eq!(outcome.code, 2, "{}", outcome.stderr);
  assert_eq!(
    outcome.stderr,
    "error: line 2:1: nesting sheet \"S1\" width must be positive, got 0 mm\n"
  );
  assert!(
    !saved.exists(),
    "a refused script writes nothing, and this one never reached its save"
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_mutation_that_would_not_validate_is_refused_and_leaves_the_file_alone() {
  let directory = scratch("refused-mutation");
  let document = write_document(&directory, &[]);
  let before = std::fs::read(&document).expect("document bytes");
  let script = write_script(
    &directory,
    "refused.cam",
    &format!(
      "\
open {document}
part 1 E9
save {document}
",
      document = document.display()
    ),
  );

  let outcome = script_outcome(&script);
  assert_eq!(outcome.code, 2, "{}", outcome.stderr);
  assert_eq!(
    outcome.stderr,
    "error: line 2:1: nesting part \"P1\" references unknown entity \"E9\"\n"
  );
  assert_eq!(
    std::fs::read(&document).expect("document bytes"),
    before,
    "the document on disk is unchanged"
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_comment_and_a_blank_line_change_nothing() {
  let directory = scratch("comments");
  let document = write_document(&directory, &[]);
  let plain = write_script(
    &directory,
    "plain.cam",
    &format!(
      "\
open {document}
sheet 100 100
part 2 E1
part 1 E2
validate
save {plain}
",
      document = document.display(),
      plain = directory.join("plain.cmc").display()
    ),
  );
  let annotated = write_script(
    &directory,
    "annotated.cam",
    &format!(
      "\
# The board, then the parts of the cabinet.
open {document}   # the document to mutate

   # authoring
sheet 100 100
part 2 E1

part 1 E2
validate
save {annotated}
# and that is the whole script
",
      document = document.display(),
      annotated = directory.join("annotated.cmc").display()
    ),
  );

  let from_plain = script_outcome(&plain);
  assert_eq!(from_plain.code, 0, "{}", from_plain.stderr);
  let from_annotated = script_outcome(&annotated);
  assert_eq!(from_annotated.code, 0, "{}", from_annotated.stderr);

  assert_eq!(
    from_annotated.stdout, from_plain.stdout,
    "a comment and a blank line change no output"
  );
  assert_eq!(
    std::fs::read(directory.join("annotated.cmc")).expect("annotated document"),
    std::fs::read(directory.join("plain.cmc")).expect("plain document"),
    "a comment and a blank line change no bytes"
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_path_comes_from_the_script_or_the_command_line_and_nowhere_else() {
  let directory = scratch("paths");
  let elsewhere = directory.join("elsewhere");
  let document = write_document(&elsewhere, &[]);
  let saved = directory.join("saved").join("nested.cmc");

  // A working directory holding a decoy of the document's own file name, and three decoy paths in the
  // environment: none of them is named by the script, so none of them may be read or written.
  let work = directory.join("work");
  std::fs::create_dir_all(&work).expect("work directory");
  let decoy = work.join("parts.cmc");
  std::fs::write(&decoy, b"not a document").expect("decoy written");
  let decoy_before = std::fs::read(&decoy).expect("decoy bytes");

  let script = write_script(
    &work,
    "paths.cam",
    &format!(
      "\
open {document}
part 1 E2
save {saved}
",
      document = document.display(),
      saved = saved.display()
    ),
  );

  let outcome = run_in(&work, &["script", script.to_str().expect("utf8")]);
  assert_eq!(outcome.code, 0, "{}", outcome.stderr);
  assert_eq!(
    std::fs::read(&decoy).expect("decoy bytes"),
    decoy_before,
    "the decoy beside the script is untouched"
  );

  let mut left: Vec<String> = std::fs::read_dir(&work)
    .expect("work directory")
    .map(|entry| {
      entry
        .expect("entry")
        .file_name()
        .to_string_lossy()
        .into_owned()
    })
    .collect();
  left.sort();
  assert_eq!(
    left,
    vec!["parts.cmc".to_owned(), "paths.cam".to_owned()],
    "the script wrote nothing into its working directory"
  );

  // What it saved came from the document the script named, not from the decoy.
  let loaded = cam_store::document::load_document(&saved).expect("saved document loads");
  assert_eq!(loaded.entities().count(), 2);
  assert_eq!(
    loaded
      .nesting
      .expect("nesting section")
      .parts
      .iter()
      .map(|part| part.entity_ids.clone())
      .collect::<Vec<_>>(),
    vec![vec!["E2".to_owned()]]
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_script_needs_a_path_and_an_open_document() {
  let outcome = run(&["script"]);
  assert_eq!(outcome.code, 2, "{}", outcome.stderr);
  assert_eq!(outcome.stderr, "error: script requires a path\n");

  let directory = scratch("no-document");
  let script = write_script(&directory, "bare.cam", "validate\n");
  let outcome = script_outcome(&script);
  assert_eq!(outcome.code, 2, "{}", outcome.stderr);
  assert_eq!(
    outcome.stderr,
    "error: line 1:1: no document is open: a script reads one with `open <document>`\n"
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_named_parameter_is_substituted_in_argument_positions() {
  let directory = scratch("param-subst");
  let document = write_document(&directory, &[]);
  let out = directory.join("out.cmc");
  let script = write_script(
    &directory,
    "param.cam",
    "open $DOC\nsheet $W $H\nvalidate\nsave $OUT\n",
  );

  let outcome = run(&[
    "script",
    "--param",
    &format!("DOC={}", document.display()),
    "--param",
    "W=100",
    "--param",
    "H=200",
    "--param",
    &format!("OUT={}", out.display()),
    script.to_str().expect("utf8"),
  ]);
  assert_eq!(
    outcome.code, 0,
    "stderr: {} stdout: {}",
    outcome.stderr, outcome.stdout
  );
  assert_eq!(
    outcome.stdout,
    "valid: 1 layer(s), 2 entity(ies), 1 toolpath(s)\n"
  );
  assert!(
    outcome.stderr.contains("wrote"),
    "save notice goes to stderr: {}",
    outcome.stderr
  );
  let loaded = cam_store::document::load_document(&out).expect("saved");
  let nesting = loaded.nesting.expect("nesting");
  assert_eq!(nesting.sheets[0].width, cam_units::Length::from_mm(100.0));
  assert_eq!(nesting.sheets[0].height, cam_units::Length::from_mm(200.0));

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn an_unbound_parameter_reference_fails_with_code_2_and_names_the_parameter() {
  let directory = scratch("param-missing");
  let document = write_document(&directory, &[]);
  let script = write_script(
    &directory,
    "missing.cam",
    &format!("open {}\nsheet $WIDTH 100\n", document.display()),
  );

  let outcome = script_outcome(&script);
  assert_eq!(outcome.code, 2, "{}", outcome.stderr);
  assert!(
    outcome.stderr.contains("line 2:7:"),
    "the refusal names the line and column: {}",
    outcome.stderr
  );
  assert!(
    outcome.stderr.contains("WIDTH"),
    "the refusal names the parameter: {}",
    outcome.stderr
  );
  assert!(
    outcome.stderr.contains("--param"),
    "the refusal tells how to provide it: {}",
    outcome.stderr
  );

  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_malformed_or_duplicate_param_is_refused_with_code_2() {
  let directory = scratch("param-bad");
  let document = write_document(&directory, &[]);
  let script = write_script(
    &directory,
    "ok.cam",
    &format!("open {}\nvalidate\n", document.display()),
  );
  let script_path = script.to_str().expect("utf8");

  let malformed = run(&["script", "--param", "NOEQUALS", script_path]);
  assert_eq!(malformed.code, 2, "{}", malformed.stderr);
  assert!(malformed.stderr.contains("NOEQUALS"), "{}", malformed.stderr);
  assert!(
    malformed.stderr.contains("NAME=VALUE"),
    "{}",
    malformed.stderr
  );

  let missing_value = run(&["script", "--param"]);
  assert_eq!(missing_value.code, 2, "{}", missing_value.stderr);
  assert!(missing_value.stderr.contains("--param"), "{}", missing_value.stderr);

  let duplicate = run(&[
    "script",
    "--param",
    "X=1",
    "--param",
    "X=2",
    script_path,
  ]);
  assert_eq!(duplicate.code, 2, "{}", duplicate.stderr);
  assert!(duplicate.stderr.contains('X'), "{}", duplicate.stderr);
  assert!(
    duplicate.stderr.to_lowercase().contains("duplicate"),
    "{}",
    duplicate.stderr
  );

  let bad_name = run(&["script", "--param", "=1", script_path]);
  assert_eq!(bad_name.code, 2, "{}", bad_name.stderr);

  std::fs::remove_dir_all(&directory).ok();
}

/// S5 (G-EXP-06): the window runs a script through the same engine the CLI uses. For the same
/// script file and the same document, the hosted (window) run produces the same report and the same
/// `line L:C` diagnostic as the CLI's file run, byte for byte.
#[test]
fn the_window_hosted_run_matches_cli_report_and_diagnostic_for_the_same_file_and_document() {
  let directory = scratch("window-parity");
  let document = write_document(&directory, &[]);

  // A script that works both as a CLI file script (`open` reads the document) and as a hosted
  // window run (`open` is a no-op because the document is already provided).
  let script = write_script(
    &directory,
    "run.cam",
    &format!(
      "open {}\nvalidate\nsheet 100 80\nvalidate\n",
      document.display()
    ),
  );

  // CLI path (file mode).
  let mut cli_out = Vec::new();
  let mut cli_err = Vec::new();
  cam_cli::script::run_script_to(&script, &mut cli_out, &mut cli_err).expect("cli run");

  // Window path (hosted, same engine, document already open).
  let mut doc = cam_store::document::load_document(&document).expect("load");
  let mut win_out = Vec::new();
  let mut win_err = Vec::new();
  cam_cli::script::run_script_on_open(
    &script,
    &mut doc,
    Some(&document),
    &mut win_out,
    &mut win_err,
  )
  .expect("window run");

  assert_eq!(win_out, cli_out, "report must be byte-identical");
  assert_eq!(win_err, cli_err, "notices must be byte-identical");

  // The hosted run mutated the caller's document (sheet was added).
  assert!(doc.nesting.is_some(), "the sheet command mutated the document");

  // Failure case: same `line L:C` diagnostic.
  let bad = write_script(
    &directory,
    "bad.cam",
    &format!("open {}\nsheet 0 100\n", document.display()),
  );
  let mut cli_out2 = Vec::new();
  let mut cli_err2 = Vec::new();
  let cli_fail =
    cam_cli::script::run_script_to(&bad, &mut cli_out2, &mut cli_err2).unwrap_err();
  let mut doc2 = cam_store::document::load_document(&document).expect("load");
  let mut win_out2 = Vec::new();
  let mut win_err2 = Vec::new();
  let win_fail = cam_cli::script::run_script_on_open(
    &bad,
    &mut doc2,
    Some(&document),
    &mut win_out2,
    &mut win_err2,
  )
  .unwrap_err();
  assert_eq!(
    win_fail.to_string(),
    cli_fail.to_string(),
    "diagnostic must be identical"
  );
  assert_eq!(win_out2, cli_out2, "report before failure must match");

  std::fs::remove_dir_all(&directory).ok();
}
