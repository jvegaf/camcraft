//! Behaviour tests for the Excellon reader.

use cam_excellon::{parse, ExcellonError, Feature, Units};
use cam_geom::Point2;

/// A KiCad 10.0.7 drill file, exactly as it was written: metric, decimal coordinates, one tool, and
/// two routed slots instead of holes.
const KICAD_SLOTS: &str = "\
M48
; DRILL file KiCad 10.0.7 date 2026-11-02T23:43:16
; FORMAT={-:-/ absolute / metric / decimal}
; #@! TF.GenerationSoftware,Kicad,Pcbnew,10.0.7
FMAT,2
METRIC
; #@! TA.AperFunction,Plated,PTH,ComponentDrill
T1C1.000
%
G90
G05
T1
G00X-17.272Y1.75
M15
G01X-17.272Y-1.75
M16
G05
G00X17.221Y1.699
M15
G01X17.221Y-1.801
M16
G05
M30
";

fn close(actual: Point2, expected: (f64, f64)) -> bool {
  (actual.x - expected.0).abs() < 1.0e-9 && (actual.y - expected.1).abs() < 1.0e-9
}

#[test]
fn a_kicad_file_reads_its_tool_and_its_two_slots() {
  // The real file has no holes at all: both features are slots, written as a rapid, the tool down,
  // a feed and the tool up. A reader that only understands `X..Y..` would report an empty program.
  let file = parse(KICAD_SLOTS).expect("a KiCad drill file reads");
  assert_eq!(file.units, Units::Metric);
  assert_eq!(file.tools.len(), 1);
  assert_eq!(file.tools[0].number, 1);
  assert!((file.tools[0].diameter.mm() - 1.0).abs() < 1.0e-9);

  assert_eq!(file.features.len(), 2, "two slots: {:?}", file.features);
  match file.features[0] {
    Feature::Slot { tool, from, to } => {
      assert_eq!(tool, 1);
      assert!(close(from, (-17.272, 1.75)), "{from:?}");
      assert!(close(to, (-17.272, -1.75)), "{to:?}");
    }
    other => panic!("expected a slot, got {other:?}"),
  }
  match file.features[1] {
    Feature::Slot { from, to, .. } => {
      assert!(close(from, (17.221, 1.699)), "{from:?}");
      assert!(close(to, (17.221, -1.801)), "{to:?}");
    }
    other => panic!("expected a slot, got {other:?}"),
  }
}

#[test]
fn bare_coordinates_drill_holes_with_the_selected_tool() {
  let file =
    parse("M48\nMETRIC\nT1C0.8\nT2C1.2\n%\nT1\nX10.0Y10.0\nX20.0Y10.0\nT2\nX30.5Y15.25\nM30\n")
      .expect("a hole file reads");
  assert_eq!(file.tools.len(), 2);
  assert_eq!(file.features.len(), 3);
  match (file.features[0], file.features[1], file.features[2]) {
    (
      Feature::Hole { tool: first, at: a },
      Feature::Hole {
        tool: second,
        at: b,
      },
      Feature::Hole { tool: third, at: c },
    ) => {
      assert_eq!(
        (first, second, third),
        (1, 1, 2),
        "the tool change picks T2"
      );
      assert!(close(a, (10.0, 10.0)));
      assert!(close(b, (20.0, 10.0)));
      assert!(close(c, (30.5, 15.25)));
    }
    other => panic!("expected three holes, got {other:?}"),
  }
}

#[test]
fn an_inch_file_is_converted_to_millimetres() {
  let file = parse("M48\nINCH\nT1C0.04\n%\nT1\nX1.0Y2.0\nM30\n").expect("an inch file reads");
  assert_eq!(file.units, Units::Inch);
  assert!((file.tools[0].diameter.mm() - 1.016).abs() < 1.0e-9);
  match file.features[0] {
    Feature::Hole { at, .. } => assert!(close(at, (25.4, 50.8)), "{at:?}"),
    other => panic!("expected a hole, got {other:?}"),
  }
}

#[test]
fn a_relative_program_accumulates_from_the_last_position() {
  // E2: G91 makes every coordinate a step from where the tool already is. At 000.000 a step of
  // 1000 is a millimetre, so the two holes sit at 1 mm and 1.5 mm.
  let file = parse("M48\nMETRIC,000.000\nT1C1.0\n%\nT1\nG00X0Y0\nG91\nX1000Y0\nX500Y0\nM30\n")
    .expect("relative coordinates are read");
  let xs: Vec<f64> = file
    .features
    .iter()
    .filter_map(|feature| match feature {
      cam_excellon::Feature::Hole { at, .. } => Some(at.x),
      _ => None,
    })
    .collect();
  assert_eq!(xs.len(), 2, "two holes: {xs:?}");
  assert!(
    (xs[0] - 1.0).abs() < 1.0e-9,
    "first hole at 1 mm: {:?}",
    xs[0]
  );
  assert!(
    (xs[1] - 1.5).abs() < 1.0e-9,
    "the second is one step further: {:?}",
    xs[1]
  );
}

#[test]
fn g90_returns_to_absolute_coordinates() {
  let file =
    parse("M48\nMETRIC,000.000\nT1C1.0\n%\nT1\nG00X0Y0\nG91\nX1000Y0\nG90\nX2000Y0\nM30\n")
      .expect("both modes are read");
  let xs: Vec<f64> = file
    .features
    .iter()
    .filter_map(|feature| match feature {
      cam_excellon::Feature::Hole { at, .. } => Some(at.x),
      _ => None,
    })
    .collect();
  assert!((xs[0] - 1.0).abs() < 1.0e-9, "the step: {:?}", xs[0]);
  assert!(
    (xs[1] - 2.0).abs() < 1.0e-9,
    "absolute again, not 3: {:?}",
    xs[1]
  );
}

#[test]
fn a_hole_before_any_tool_is_refused() {
  let error = parse("M48\nMETRIC\nT1C1.0\n%\nX1.0Y1.0\n").expect_err("no tool is selected");
  assert!(
    matches!(error, ExcellonError::NoToolSelected { line: 5 }),
    "{error:?}"
  );
}

#[test]
fn selecting_a_tool_the_header_never_defined_is_refused() {
  let error = parse("M48\nMETRIC\nT1C1.0\n%\nT2\nX1.0Y1.0\n").expect_err("T2 is not in the table");
  assert!(
    matches!(error, ExcellonError::UnknownTool { line: 5, tool: 2 }),
    "{error:?}"
  );
  assert!(error.to_string().contains('2'), "{error}");
}

#[test]
fn a_hole_after_an_undefined_tool_loses_the_whole_file_not_just_that_hole() {
  // E1.7 (task 060, S2/S6): Gerber skips a broken construct, Excellon does not. A hole that is not
  // drilled reaches the machine unnoticed, so the file is refused whole — and the control case in
  // the same test proves the refusal comes from the undefined tool, not from the rest of the file.
  let header = "M48\nMETRIC\nT1C1.0\n%\nT1\nX1.0Y1.0\nX2.0Y2.0\n";

  let control =
    parse(&format!("{header}M30\n")).expect("without the undefined tool the file is fine");
  assert_eq!(
    control.features.len(),
    2,
    "the two holes the file does name"
  );

  let error = parse(&format!("{header}T3\nX3.0Y3.0\nM30\n"))
    .expect_err("a feature naming an undefined tool refuses the file");
  assert!(
    matches!(error, ExcellonError::UnknownTool { tool: 3, .. }),
    "{error:?}"
  );
  assert!(
    error.to_string().contains("not in this file's table"),
    "the message names the reason: {error}"
  );
}

#[test]
fn a_coordinate_without_units_has_no_scale_and_is_refused() {
  let error = parse("M48\nT1C1.0\n%\nT1\nX1.0Y1.0\n").expect_err("no units are declared");
  assert!(
    matches!(error, ExcellonError::MissingUnits { line: 5 }),
    "{error:?}"
  );
}

#[test]
fn a_header_entry_this_reader_does_not_know_is_refused_naming_it() {
  let error = parse("M48\nSOMETHING,1\n%\n").expect_err("the header entry is unknown");
  assert!(
    matches!(error, ExcellonError::Unsupported { line: 2, .. }),
    "{error:?}"
  );
  assert!(error.to_string().contains("SOMETHING"), "{error}");
}

#[test]
fn a_line_that_is_neither_a_command_nor_a_coordinate_is_refused() {
  let error = parse("M48\nMETRIC\nT1C1.0\n%\nT1\nnot a command\n").expect_err("not a word");
  assert!(
    matches!(error, ExcellonError::UnknownWord { line: 6, .. }),
    "{error:?}"
  );
}

#[test]
fn an_integer_coordinate_is_read_with_the_declared_file_format() {
  // E1: KiCad writes its digit split in a comment. 11528623 is eight digits, so 2:6 reads it as
  // 11.528623 mm; reading those digits as millimetres would put the hole a million times too far.
  let file = parse("M48\n;FILE_FORMAT=2:6\nMETRIC\nT1C0.800\n%\nT1\nX11528623Y0\nM30\n")
    .expect("fixture parses");
  match &file.features[0] {
    cam_excellon::Feature::Hole { at, .. } => {
      assert!((at.x - 11.528623).abs() < 1.0e-9, "x {:?}", at.x);
      assert!(at.y.abs() < 1.0e-9, "y {:?}", at.y);
    }
    other => panic!("a hole, got {other:?}"),
  }
}

#[test]
fn a_zero_pattern_declares_the_digit_format_too() {
  let file = parse("M48\nMETRIC,000.000\nT1C0.800\n%\nT1\nX11528Y0\nM30\n").expect("parses");
  match &file.features[0] {
    cam_excellon::Feature::Hole { at, .. } => {
      assert!((at.x - 11.528).abs() < 1.0e-9, "x {:?}", at.x);
    }
    other => panic!("a hole, got {other:?}"),
  }
}

#[test]
fn a_coordinate_with_a_decimal_point_keeps_its_own_scale() {
  let file = parse("M48\nMETRIC\nT1C0.800\n%\nT1\nX11.528623Y0\nM30\n").expect("parses");
  match &file.features[0] {
    cam_excellon::Feature::Hole { at, .. } => {
      assert!((at.x - 11.528623).abs() < 1.0e-9, "x {:?}", at.x);
    }
    other => panic!("a hole, got {other:?}"),
  }
}

#[test]
fn an_integer_coordinate_without_a_declared_format_is_refused() {
  // METRIC declares the unit and nothing about its digits — not even a zero suppression — so there is
  // no honest scale to apply.
  let error = parse("M48\nMETRIC\nT1C0.800\n%\nT1\nX11528623Y0\nM30\n")
    .expect_err("a bare unit does not declare the digits");
  let text = format!("{error}");
  assert!(
    text.contains("digit format"),
    "the refusal says why: {text}"
  );
}

#[test]
fn a_headerless_file_reads_the_tool_its_body_defines() {
  // G-IMP-09 (task 141 T2, S4). A file with no `M48` header at all declares its unit and its tool
  // table in the body; FlatCAM reads that dialect as a headerless one
  // (`flatcam:docs/features/excellon/states.md:69,85`) and a body `T01C0.8` is both the definition of
  // T1 and the line that selects it (`flatcam:appParsers/ParseExcellon.py:434-484`).
  let file = parse("METRIC\nT01C0.8\nX1.0Y1.0\nX2.0Y2.5\n").expect("a headerless file reads");
  assert_eq!(file.units, Units::Metric);
  assert_eq!(file.tools.len(), 1, "one tool: {:?}", file.tools);
  assert_eq!(file.tools[0].number, 1, "`T01` is tool 1");
  assert!(
    (file.tools[0].diameter.mm() - 0.8).abs() < 1.0e-9,
    "the diameter the body declares: {:?}",
    file.tools[0].diameter
  );
  assert_eq!(file.features.len(), 2, "its two holes: {:?}", file.features);
  match (file.features[0], file.features[1]) {
    (
      Feature::Hole {
        tool: first,
        at: before,
      },
      Feature::Hole {
        tool: second,
        at: after,
      },
    ) => {
      assert_eq!(
        (first, second),
        (1, 1),
        "both are drilled with the tool the body named"
      );
      assert!(close(before, (1.0, 1.0)), "{before:?}");
      assert!(close(after, (2.0, 2.5)), "{after:?}");
    }
    other => panic!("expected two holes, got {other:?}"),
  }
}

#[test]
fn an_r3_repeat_drills_three_holes_at_the_positions_the_line_declares() {
  // G-IMP-09 (S4). `R3` is a repeat: the line's X/Y are a step from where the tool already is, and
  // the file asks for three holes along it (`flatcam:appParsers/ParseExcellon.py:653-680`). The hole
  // before it fixes the starting point, so the three the repeat declares are (1.5, 2), (2, 2) and
  // (2.5, 2). `Y0` is a step of nothing, which is how a repeat moves along one axis.
  let file = parse("M48\nMETRIC,000.000\nT01C0.8\n%\nT01\nX1000Y2000\nX500Y0R3\nM30\n")
    .expect("a repeat reads");
  assert_eq!(file.tools.len(), 1, "{:?}", file.tools);
  let holes: Vec<Point2> = file
    .features
    .iter()
    .filter_map(|feature| match feature {
      Feature::Hole { tool, at } => {
        assert_eq!(*tool, 1, "every feature uses the selected tool");
        Some(*at)
      }
      other => panic!("a repeat drills holes, got {other:?}"),
    })
    .collect();
  assert_eq!(
    holes.len(),
    4,
    "the declared hole plus the three the repeat asks for: {holes:?}"
  );
  for (index, expected) in [(1.0, 2.0), (1.5, 2.0), (2.0, 2.0), (2.5, 2.0)]
    .into_iter()
    .enumerate()
  {
    assert!(
      close(holes[index], expected),
      "hole {index} is at {:?}, and the file declares {expected:?}",
      holes[index]
    );
  }
}

#[test]
fn an_inch_lz_file_reads_flatcams_box_without_moving_a_hole() {
  // G-IMP-10 (S5). `INCH,LZ` declares the unit and that leading zeros are omitted, and nothing about
  // how many digits there are; FlatCAM fills the second half from its own defaults — two integer
  // digits and four decimals in inches — and reads `digits / 10^(digits - 2)` inches
  // (`flatcam:appParsers/ParseExcellon.py:1022-1040`, `flatcam:defaults.py:253-254`). This file
  // writes the whole six-digit field, so the rule and the plain 2:4 reading agree on every hole: the
  // holes are at 3.5 × 2.5, 4.7 × 1.5 and 1.0 × 4.0 inches, and the box is those in millimetres.
  let file = parse(
    "M48\nINCH,LZ\nT1C0.04\n%\nT1\nX035000Y025000\nX047000Y015000\nX010000Y040000\nM30\n",
  )
  .expect("an INCH,LZ file reads");
  assert_eq!(file.units, Units::Inch);
  assert_eq!(file.tools.len(), 1, "{:?}", file.tools);
  assert!(
    (file.tools[0].diameter.mm() - 1.016).abs() < 1.0e-9,
    "0.04 in is 1.016 mm: {:?}",
    file.tools[0].diameter
  );

  let holes: Vec<Point2> = file
    .features
    .iter()
    .map(|feature| match feature {
      Feature::Hole { at, .. } => *at,
      other => panic!("a drill file of holes, got {other:?}"),
    })
    .collect();
  let declared = [(88.9, 63.5), (119.38, 38.1), (25.4, 101.6)];
  assert_eq!(holes.len(), declared.len(), "{holes:?}");
  for (hole, expected) in holes.iter().zip(declared) {
    assert!(
      close(*hole, expected),
      "a hole moved: {hole:?} is not ({}, {})",
      expected.0,
      expected.1
    );
  }

  // The box, to the four decimals the criterion names.
  let min_x = holes.iter().map(|hole| hole.x).fold(f64::INFINITY, f64::min);
  let max_x = holes.iter().map(|hole| hole.x).fold(f64::NEG_INFINITY, f64::max);
  let min_y = holes.iter().map(|hole| hole.y).fold(f64::INFINITY, f64::min);
  let max_y = holes.iter().map(|hole| hole.y).fold(f64::NEG_INFINITY, f64::max);
  for (got, want, what) in [
    (min_x, 25.4, "min x"),
    (min_y, 38.1, "min y"),
    (max_x, 119.38, "max x"),
    (max_y, 101.6, "max y"),
  ] {
    assert!(
      (got - want).abs() < 5.0e-5,
      "the drill box's {what} is {got}, and FlatCAM reads {want}"
    );
  }
}

#[test]
fn a_zero_suppression_without_a_pattern_reads_flatcams_metric_digit_split() {
  // The same rule on the metric side: `METRIC,LZ` names the suppression and FlatCAM's metric defaults
  // are three integer digits and three decimals (`flatcam:defaults.py:255-256`), so the six-digit
  // field 011528 is 11.528 mm and 002334 is 2.334 mm.
  let file = parse("M48\nMETRIC,LZ\nT1C0.800\n%\nT1\nX011528Y002334\nM30\n").expect("parses");
  match &file.features[0] {
    Feature::Hole { at, .. } => {
      assert!(close(*at, (11.528, 2.334)), "{at:?}");
    }
    other => panic!("a hole, got {other:?}"),
  }
}

/// The six fabrication drill files the corpus ships: each must read with the tool table and hit
/// count the file declares. "Hits" are the features the file cuts — holes and routed slots.
#[test]
fn the_six_corpus_drill_files_match_their_tools_and_hits() {
  struct Board {
    slug: &'static str,
    tools: &'static [(u32, f64)],
    features: usize,
  }

  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .canonicalize()
    .expect("fixtures/corpus is part of the repository");

  let boards = [
    Board {
      slug: "kicad-2l-simple",
      tools: &[(1, 0.3), (2, 0.4), (3, 1.5)],
      features: 88,
    },
    Board {
      slug: "kicad-4l-pours",
      tools: &[(1, 0.3), (2, 0.3), (3, 0.4), (4, 0.6), (5, 1.0), (6, 3.2)],
      features: 692,
    },
    Board {
      slug: "kicad-large-pours",
      tools: &[
        (1, 0.6),
        (2, 0.75),
        (3, 0.8),
        (4, 0.9),
        (5, 1.0),
        (6, 1.1),
        (7, 1.2),
        (8, 1.27),
        (9, 1.3),
        (10, 2.0),
        (11, 3.2),
        (12, 3.5),
        (13, 4.3),
      ],
      features: 251,
    },
    Board {
      slug: "substitute-altium",
      tools: &[
        (1, 0.4),
        (2, 0.75),
        (3, 0.8),
        (4, 0.813),
        (5, 1.0),
        (6, 1.016),
        (7, 1.2),
        (8, 1.3),
        (9, 1.6),
        (10, 3.2),
      ],
      features: 526,
    },
    Board {
      slug: "substitute-eagle",
      tools: &[
        (1, 0.3),
        (2, 0.4),
        (3, 0.6),
        (4, 0.65),
        (5, 0.7),
        (6, 0.9),
        (7, 0.914),
        (8, 1.0),
        (9, 1.1),
        (10, 1.3),
        (11, 1.6),
        (12, 1.8),
      ],
      features: 445,
    },
    Board {
      slug: "substitute-easyeda",
      tools: &[
        (1, 0.7),
        (2, 0.75),
        (3, 0.8),
        (4, 1.0),
        (5, 1.1),
        (6, 1.2),
        (7, 1.3),
      ],
      features: 165,
    },
  ];

  for board in boards {
    let slug = board.slug;
    let path = root.join(slug).join("drill.drl");
    let text = std::fs::read_to_string(&path)
      .unwrap_or_else(|error| panic!("{slug}: cannot read {}: {error}", path.display()));
    let file = parse(&text).unwrap_or_else(|error| panic!("{slug}: {error}"));

    assert_eq!(file.tools.len(), board.tools.len(), "{slug}: tool count");
    for (actual, &(number, diameter_mm)) in file.tools.iter().zip(board.tools) {
      assert_eq!(actual.number, number, "{slug}: tool number");
      assert!(
        (actual.diameter.mm() - diameter_mm).abs() < 1.0e-9,
        "{slug}: tool T{number} diameter: got {} mm, expected {diameter_mm} mm",
        actual.diameter.mm()
      );
    }
    assert_eq!(
      file.features.len(),
      board.features,
      "{slug}: feature/hit count"
    );
  }
}
