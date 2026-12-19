//! Behaviour tests for the data-driven G-code emitter (A5, A6, A9).

use cam_geom::Point2;
use cam_move::{Move, MoveStream, Point3, Segment, ToolShape};
use cam_post::{emit, end_park, parse_post, EmitError, EndPark, ProgramMeta, GRBL_POST, MARLIN_POST};
use cam_units::Length;

const POST_MM: &str = include_str!("fixtures/post_mm.pp");
const POST_INCH: &str = include_str!("fixtures/post_inch.pp");

fn meta() -> ProgramMeta {
  ProgramMeta {
    file_name: "part.cmc".to_owned(),
    file_path: "/jobs/part.cmc".to_owned(),
    ..ProgramMeta::default()
  }
}

fn profile_stream() -> MoveStream {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "Outside profile".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(6.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 18_000,
    moves: vec![
      Move::Rapid {
        to: Point3::new(10.0, 10.0, 5.0),
      },
      Move::Feed {
        to: Point3::new(10.0, 10.0, -1.0),
      },
      Move::Feed {
        to: Point3::new(30.0, 10.0, -1.0),
      },
      Move::Feed {
        to: Point3::new(30.0, 20.0, -1.0),
      },
      Move::Retract {
        to: Point3::new(30.0, 20.0, 5.0),
      },
    ],
  });
  stream
}

fn arc_stream() -> MoveStream {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "Arc segment".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(6.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 18_000,
    moves: vec![
      Move::Rapid {
        to: Point3::new(0.0, 0.0, 5.0),
      },
      Move::Feed {
        to: Point3::new(0.0, 0.0, -1.0),
      },
      Move::Arc {
        to: Point3::new(10.0, 0.0, -1.0),
        center: Point2::new(5.0, 0.0),
        ccw: true,
      },
      Move::Retract {
        to: Point3::new(10.0, 0.0, 5.0),
      },
    ],
  });
  stream
}

fn lines(text: &str) -> Vec<&str> {
  text.split("\r\n").filter(|line| !line.is_empty()).collect()
}

#[test]
fn emits_a_profile_program_byte_for_byte() {
  let post = parse_post(POST_MM).expect("fixture post parses");
  let emitted = emit(&post, &profile_stream(), &meta()).expect("emits");
  let expected = [
    "( Outside profile )",
    "( CamPilot fixture Mach3 Arcs (mm) (*.nc) )",
    "N0G00G17G90G21",
    "N10T1M06",
    "N20S18000M03",
    "N30G00X10.0000Y10.0000",
    "N40G01Z-1.0000F30.0",
    "N50G01X30.0000F100.0",
    "N60G01Y20.0000",
    "N70G00Z5.0000",
    "N80G00Z5.0000",
    "N90G00X0.0000Y0.0000",
    "N100M05",
    "N110M30",
  ];
  assert_eq!(lines(&emitted.text), expected);
  assert_eq!(emitted.lines, expected.len());
}

#[test]
fn a_conditional_variable_is_emitted_once_per_change() {
  let post = parse_post(POST_MM).expect("fixture post parses");
  let emitted = emit(&post, &profile_stream(), &meta()).expect("emits");
  let feed_mentions = lines(&emitted.text)
    .iter()
    .filter(|line| line.contains('F'))
    .count();
  // The profile changes depth once: the plunge writes the plunge rate and the first cutting move
  // restores the XY feed. The feed moves after that repeat no rate.
  assert_eq!(feed_mentions, 2, "{}", emitted.text);
}

#[test]
fn an_arc_emits_g3_with_incremental_centre_offsets() {
  let post = parse_post(POST_MM).expect("fixture post parses");
  let emitted = emit(&post, &arc_stream(), &meta()).expect("emits");
  let arc_line = lines(&emitted.text)
    .into_iter()
    .find(|line| line.contains("G03"))
    .expect("an arc line");
  assert_eq!(
    arc_line, "N50G03X10.0000I5.0000J0.0000F100.0",
    "{}",
    emitted.text
  );
}

#[test]
fn inches_convert_coordinates_at_the_emitter_boundary() {
  let post = parse_post(POST_INCH).expect("fixture post parses");
  let emitted = emit(&post, &profile_stream(), &meta()).expect("emits");
  let text = emitted.text;
  // 10 mm is 0.3937 in, 5 mm is 0.1969 in: the conversion happens here, not in the geometry.
  assert!(text.contains("X0.3937Y0.3937"), "{text}");
  assert!(text.contains("Z0.1969"), "{text}");
}

#[test]
fn a_scale_factor_is_applied_before_formatting() {
  let post = parse_post(
    "POST_NAME = \"scaled\"\nVAR FEED_RATE = [FC|A||1.2|0.5]\nbegin FIRST_FEED_MOVE\n\"[FC]\"\n",
  )
  .expect("parses");
  let emitted = emit(&post, &profile_stream(), &meta()).expect("emits");
  assert!(
    emitted.text.contains("50.00"),
    "100 mm/s scaled by 0.5 at two decimals: {}",
    emitted.text
  );
}

#[test]
fn a_post_that_cannot_express_arcs_refuses_rather_than_approximating() {
  let post = parse_post(
    "POST_NAME = \"lines only\"\nVAR X_POSITION = [X|C|X|1.4]\nbegin FEED_MOVE\n\"G01[X]\"\n",
  )
  .expect("parses");
  let error = emit(&post, &arc_stream(), &meta()).expect_err("must refuse");
  assert!(
    matches!(error, EmitError::ArcsUnsupported { .. }),
    "{error:?}"
  );
  assert!(error.to_string().contains("cannot express"), "{error}");
}

#[test]
fn emitting_the_same_stream_twice_is_byte_identical() {
  let post = parse_post(POST_MM).expect("fixture post parses");
  let first = emit(&post, &profile_stream(), &meta()).expect("emits");
  let second = emit(&post, &profile_stream(), &meta()).expect("emits");
  assert_eq!(first.text, second.text);
}

#[test]
fn line_numbers_wrap_at_the_maximum() {
  let post = parse_post(
    "POST_NAME = \"wrap\"\nLINE_NUMBER_START = 0\nLINE_NUMBER_INCREMENT = 10\nLINE_NUMBER_MAXIMUM = 20\n\
     VAR LINE_NUMBER = [N|A|N|1.0]\nbegin HEADER\n\"[N]A\"\n\"[N]B\"\n\"[N]C\"\n\"[N]D\"\n",
  )
  .expect("parses");
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "empty".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(6.0)),
    feed_rate: 1.0,
    plunge_rate: 1.0,
    spindle_speed: 1,
    moves: Vec::new(),
  });
  let emitted = emit(&post, &stream, &meta()).expect("emits");
  assert_eq!(lines(&emitted.text), ["N0A", "N10B", "N20C", "N0D"]);
}

#[test]
fn a_tool_change_between_segments_emits_toolchange_then_new_segment() {
  let post = parse_post(POST_MM).expect("fixture post parses");
  let mut stream = profile_stream();
  let mut second = stream.segments[0].clone();
  second.name = "Second".to_owned();
  second.tool_number = 2;
  stream.segments.push(second);

  let emitted = emit(&post, &stream, &meta()).expect("emits");
  let text = emitted.text;
  let toolchange = text.find("T2M06").expect("tool change emitted");
  let new_segment = text
    .rfind("G00Z5.0000")
    .expect("retract before new segment");
  assert!(
    toolchange < new_segment,
    "tool change precedes the new segment"
  );
}

#[test]
fn segments_sharing_a_tool_emit_one_tool_block_and_one_change_between_tools() {
  // The document lists T1, T2 and T1 again: the emitter's only tool key is `tool_number`, so the
  // two T1 toolpaths must share one tool block and the only change emitted is the step to T2
  // (O18, S9). Each toolpath is given its own XY so the order is read where the machine reads it.
  let post = parse_post(POST_MM).expect("fixture post parses");
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  for (name, tool, x) in [
    ("First T1", 1u32, 10.0),
    ("The T2 pass", 2u32, 40.0),
    ("Second T1", 1u32, 20.0),
  ] {
    stream.segments.push(Segment {
      name: name.to_owned(),
      tool_number: tool,
      tool: ToolShape::cylinder(Length::from_mm(6.0)),
      feed_rate: 100.0,
      plunge_rate: 30.0,
      spindle_speed: 18_000,
      moves: vec![Move::Rapid {
        to: Point3::new(x, x, 5.0),
      }],
    });
  }

  let text = emit(&post, &stream, &meta()).expect("emits").text;
  assert_eq!(
    text.matches("M06").count(),
    2,
    "one change for the tool the program starts on and one for the step to T2, nothing more: \
     {text}"
  );
  assert_eq!(
    text.matches("T1M06").count(),
    1,
    "the second T1 toolpath re-enters its own tool block without a change: {text}"
  );
  let second_t1 = text.find("X20.0000").expect("the second T1 toolpath");
  let t2 = text.find("X40.0000").expect("the T2 toolpath");
  assert!(
    second_t1 < t2,
    "both T1 toolpaths fall in the single T1 block, before the T2 change: {text}"
  );
}

#[test]
fn an_unknown_variable_is_an_error_not_an_empty_string() {
  let post = parse_post("begin HEADER\n\"G00[BOGUS]\"\n").expect("parses");
  let error = emit(&post, &profile_stream(), &meta()).expect_err("must reject");
  assert!(
    matches!(error, EmitError::UnknownVariable { .. }),
    "{error:?}"
  );
  assert!(error.to_string().contains("BOGUS"), "{error}");
}

#[test]
fn an_unterminated_reference_is_an_error() {
  let post = parse_post("begin HEADER\n\"G00[X\"\n").expect("parses");
  let error = emit(&post, &profile_stream(), &meta()).expect_err("must reject");
  assert!(
    matches!(error, EmitError::UnterminatedReference { .. }),
    "{error:?}"
  );
}

#[test]
fn a_post_without_a_footer_block_still_emits_cleanly() {
  let post = parse_post(
    "POST_NAME = \"minimal\"\nVAR X_POSITION = [X|A|X|1.0]\nbegin INITIAL_RAPID_MOVE\n\"G00[X]\"\n",
  )
  .expect("parses");
  let emitted = emit(&post, &profile_stream(), &meta()).expect("emits");
  assert_eq!(lines(&emitted.text), ["G00X10"]);
}

#[test]
fn blank_expansions_do_not_produce_empty_lines() {
  let post = parse_post(POST_MM).expect("fixture post parses");
  let emitted = emit(&post, &profile_stream(), &meta()).expect("emits");
  assert!(
    !emitted.text.contains("\r\n\r\n"),
    "no blank lines allowed: {:?}",
    emitted.text
  );
}

// --- helical arcs (M6 A7, D-M6-8) -------------------------------------------------------------

/// A program of `turns` full helical revolutions about `(10, 10)` at a tool-centre radius of 4 mm,
/// descending `pitch` millimetres a turn from the surface, followed by a retract.
///
/// The full turn is the degenerate case of the move's own geometry — the destination's XY is the start
/// point, and an arc whose ends coincide is one revolution, exactly as a full-circle `Move::Arc` is —
/// so a descent of several turns is several helical moves, one per revolution.
fn helix_stream(pitch: f64, turns: usize, ccw: bool) -> MoveStream {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  let centre = Point2::new(10.0, 10.0);
  let start = Point2::new(14.0, 10.0);
  let mut moves = vec![
    Move::Rapid {
      to: Point3::new(start.x, start.y, 5.0),
    },
    Move::Feed {
      to: Point3::new(start.x, start.y, 0.0),
    },
  ];
  for turn in 1..=turns {
    moves.push(Move::Helix {
      to: Point3::new(start.x, start.y, -pitch * turn as f64),
      center: centre,
      ccw,
    });
  }
  moves.push(Move::Retract {
    to: Point3::new(start.x, start.y, 5.0),
  });
  stream.segments.push(Segment {
    name: "Helix segment".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(4.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 18_000,
    moves,
  });
  stream
}

#[test]
fn a_helix_emits_its_helical_block_with_a_z_that_changes_each_turn() {
  // D-M6-8: a helical arc cannot ride on an arc block, whose template is `[X][Y][I][J]` and carries no
  // `[Z]` — the arc is constant-Z by contract — so the four helical block kinds carry the Z as well as
  // the centre offsets. Every turn's Z is emitted, and the XY of a full turn is unchanged and therefore
  // conditional-omitted: the line is a pure `G03` with its incremental centre and its new depth.
  let post = parse_post(POST_MM).expect("fixture post parses");
  let emitted = emit(&post, &helix_stream(2.0, 2, true), &meta()).expect("emits");
  let expected = [
    "( Helix segment )",
    "( CamPilot fixture Mach3 Arcs (mm) (*.nc) )",
    "N0G00G17G90G21",
    "N10T1M06",
    "N20S18000M03",
    "N30G00X14.0000Y10.0000",
    "N40G01Z0.0000F30.0",
    "N50G03Z-2.0000I-4.0000J0.0000F100.0",
    "N60G03Z-4.0000I-4.0000J0.0000",
    "N70G00Z5.0000",
    "N80G00Z5.0000",
    "N90G00X0.0000Y0.0000",
    "N100M05",
    "N110M30",
  ];
  assert_eq!(lines(&emitted.text), expected);
}

#[test]
fn the_four_helical_block_kinds_are_the_first_of_each_direction_and_the_rest() {
  // The four variants, pinned by a post whose templates differ per kind: the first clockwise helix of a
  // segment, the clockwise ones after it, and the same pair counter-clockwise. A program that used the
  // first kind for every move, or one kind for both directions, fails here.
  let post = parse_post(
    "POST_NAME = \"helix kinds\"\n\
     VAR X_POSITION = [X|A|X|1.0]\n\
     VAR Z_POSITION = [Z|A|Z|1.0]\n\
     VAR I = [I|A|I|1.0]\n\
     begin FIRST_CW_HELIX_MOVE\n\"FCW[X][Z]\"\n\
     begin CW_HELIX_MOVE\n\"CW[X][Z]\"\n\
     begin FIRST_CCW_HELIX_MOVE\n\"FCCW[X][Z]\"\n\
     begin CCW_HELIX_MOVE\n\"CCW[X][Z]\"\n",
  )
  .expect("parses");
  let mut stream = helix_stream(1.0, 2, true);
  // A second segment is where the "first of a segment" flags reset, so both directions get a first and
  // a subsequent move in one program.
  let mut second = stream.segments[0].clone();
  second.name = "Clockwise".to_owned();
  for movement in &mut second.moves {
    if let Move::Helix { ccw, .. } = movement {
      *ccw = false;
    }
  }
  stream.segments.push(second);

  let emitted = emit(&post, &stream, &meta()).expect("emits");
  assert_eq!(
    lines(&emitted.text),
    ["FCCWX14Z-1", "CCWX14Z-2", "FCWX14Z-1", "CWX14Z-2"],
  );
}

#[test]
fn a_post_without_helical_blocks_refuses_a_helical_program_by_name() {
  // M4's arc precedent, unchanged: no approximation and no silent flat arc at the wrong depth. The
  // refusal names the post and the move kind, so an operator knows which of the two to change.
  let post = parse_post(
    "POST_NAME = \"arcs only\"\n\
     VAR X_POSITION = [X|A|X|1.4]\n\
     VAR I = [I|A|I|1.4]\n\
     begin FIRST_CW_ARC_MOVE\n\"G02[X][I]\"\n\
     begin CW_ARC_MOVE\n\"G02[X][I]\"\n",
  )
  .expect("parses");
  let error = emit(&post, &helix_stream(2.0, 1, true), &meta()).expect_err("must refuse");
  assert!(
    matches!(error, EmitError::HelixUnsupported { .. }),
    "{error:?}"
  );
  let message = error.to_string();
  assert!(
    message.contains("arcs only"),
    "the refusal names the post: {message}"
  );
  assert!(
    message.contains("Move::Helix"),
    "and the move kind it cannot express: {message}"
  );
  assert!(
    message.contains("refusing to emit an approximation"),
    "and that it refuses rather than approximates: {message}"
  );
}

// --- program setup (O16, S2–S4) --------------------------------------------------------------
// The built-in GRBL post is the shipped post whose rapid block carries the `[Z]`, so the dwell, the
// end park and the spindle direction are pinned against its own templates.

fn grbl() -> cam_post::PostProcessor {
  parse_post(GRBL_POST).expect("built-in GRBL post parses")
}

/// The program's lines, whatever line ending the post writes.
fn program_lines(text: &str) -> Vec<&str> {
  text
    .lines()
    .filter(|line| !line.trim().is_empty())
    .collect()
}

#[test]
fn a_one_second_dwell_emits_one_g4_after_the_header() {
  let post = grbl();
  let mut meta = meta();
  meta.dwell_s = 1.0;
  let emitted = emit(&post, &profile_stream(), &meta).expect("emits");

  let baseline = emit(&post, &profile_stream(), &ProgramMeta::default()).expect("emits");
  let program = program_lines(&emitted.text);
  assert_eq!(program[0], "G21 G90 G94 G17", "{}", emitted.text);
  assert_eq!(program[1], "M3 S18000", "{}", emitted.text);
  assert_eq!(
    program[2], "G4 P1",
    "the pause sits between the start and the first movement:\n{}",
    emitted.text
  );
  assert!(
    program[3].starts_with("G0"),
    "the first movement follows the dwell:\n{}",
    emitted.text
  );
  assert_eq!(
    emitted.blocks,
    baseline.blocks + 1,
    "the dwell adds exactly one block\n{}",
    emitted.text
  );
}

/// C (R3-002/R4-002): the post expresses its own dwell unit, so a Marlin `P` — which its firmware
/// reads as milliseconds — carries the same wait the seconds value means.
#[test]
fn a_marlin_dwell_is_written_in_milliseconds() {
  let post = parse_post(MARLIN_POST).expect("built-in Marlin post parses");
  let mut meta = meta();
  meta.dwell_s = 1.0;
  let emitted = emit(&post, &profile_stream(), &meta).expect("emits");
  assert!(
    emitted.text.lines().any(|line| line == "G4 P1000"),
    "one second in Marlin's milliseconds:\n{}",
    emitted.text
  );
}

/// D (R4-003): a post whose header writes the spindle start literally cannot express CCW, so the
/// emit refuses instead of silently running the spindle the wrong way.
#[test]
fn a_post_that_writes_the_spindle_start_literally_refuses_a_ccw_spindle() {
  let post = parse_post(
    "POST_NAME = \"literal m3\"\nVAR SPINDLE_SPEED = [S|A|S|1.0]\nbegin HEADER\n\"M3 [S]\"\n",
  )
  .expect("parses");
  let mut ccw = meta();
  ccw.spindle_ccw = true;
  let error = emit(&post, &profile_stream(), &ccw).expect_err("must refuse");
  assert!(
    matches!(error, EmitError::SpindleDirectionUnsupported { .. }),
    "{error:?}"
  );
  let message = error.to_string();
  assert!(message.contains("literal m3"), "names the post: {message}");
  assert!(message.contains("counter-clockwise"), "names it: {message}");
}

/// B (R1-002): the shared `end_xy`/`end_z` derivation — a declared Z, the clearance when the XY
/// stands alone, a Z-only park, and no park at all.
#[test]
fn the_end_park_derivation_covers_every_end_xy_end_z_combination() {
  let xy = Some(Point2::new(10.0, 10.0));
  let safe_z = Length::from_mm(7.0);
  assert_eq!(end_park(xy, Some(Length::from_mm(2.0)), safe_z), Some(EndPark::At(Point3::new(10.0, 10.0, 2.0))));
  assert_eq!(end_park(xy, None, safe_z), Some(EndPark::At(Point3::new(10.0, 10.0, 7.0))));
  assert_eq!(end_park(None, Some(Length::from_mm(2.0)), safe_z), Some(EndPark::ToZ(Length::from_mm(2.0))));
  assert_eq!(end_park(None, None, safe_z), None);
}

/// R4-001: a post that declares its own `VAR SPINDLE_ON` shadows the built-in variable, so its
/// header passes a text search while the emitted word is the post's own. It must refuse.
#[test]
fn a_post_that_declares_its_own_spindle_on_refuses_a_ccw_spindle() {
  let post = parse_post(
    "POST_NAME = \"shadowing\"\nVAR SPINDLE_ON = [SPINDLE_ON|A||1.0]\nVAR SPINDLE_SPEED = [S|A|S|1.0]\nbegin HEADER\n\"[SPINDLE_ON] [S]\"\n",
  )
  .expect("parses");
  let mut ccw = meta();
  ccw.spindle_ccw = true;
  let error = emit(&post, &profile_stream(), &ccw).expect_err("must refuse");
  assert!(
    matches!(error, EmitError::SpindleDirectionUnsupported { .. }),
    "{error:?}"
  );
  let message = error.to_string();
  assert!(message.contains("shadowing"), "names the post: {message}");
  assert!(
    message.contains("counter-clockwise"),
    "names the direction: {message}"
  );
}

#[test]
fn a_zero_dwell_emits_no_g4() {
  let post = grbl();
  let emitted = emit(&post, &profile_stream(), &meta()).expect("emits");
  assert!(
    !emitted.text.contains("G4"),
    "a program without a declared dwell has no pause:\n{}",
    emitted.text
  );
}

#[test]
fn a_declared_end_position_emits_one_final_rapid_before_the_footer() {
  let post = grbl();
  let mut meta = meta();
  meta.end = Some(EndPark::At(Point3::new(10.0, 10.0, 2.0)));
  let emitted = emit(&post, &profile_stream(), &meta).expect("emits");

  let program = program_lines(&emitted.text);
  let footer = program
    .iter()
    .position(|line| *line == "M5")
    .expect("the footer's spindle stop");
  assert!(footer >= 1, "{}", emitted.text);
  assert_eq!(
    program[footer - 1], "G0X10.000Y10.000Z2.000",
    "the last motion before the footer is one rapid to the declared end position:\n{}",
    emitted.text
  );
}

#[test]
fn an_undeclared_end_position_emits_nothing_extra() {
  let post = grbl();
  let baseline = emit(&post, &profile_stream(), &meta()).expect("emits");
  assert!(
    !baseline.text.contains("G0X10.000Y10.000Z2.000"),
    "no park rapid without a declared end position:\n{}",
    baseline.text
  );
}

#[test]
fn a_ccw_spindle_writes_m4_in_the_header_and_nothing_else() {
  let post = grbl();
  let cw = emit(&post, &profile_stream(), &meta()).expect("emits");
  let mut ccw_meta = meta();
  ccw_meta.spindle_ccw = true;
  let ccw = emit(&post, &profile_stream(), &ccw_meta).expect("emits");

  let cw_lines = program_lines(&cw.text);
  let ccw_lines = program_lines(&ccw.text);
  assert_eq!(ccw_lines.len(), cw_lines.len(), "{}", ccw.text);
  assert_eq!(ccw_lines[1], "M4 S18000", "{}", ccw.text);
  assert_eq!(cw_lines[1], "M3 S18000", "{}", cw.text);
  for (index, (ccw_line, cw_line)) in ccw_lines.iter().zip(cw_lines.iter()).enumerate() {
    if index == 1 {
      continue;
    }
    assert_eq!(
      ccw_line, cw_line,
      "line {index} changed with the spindle direction:\n{}",
      ccw.text
    );
  }
}

// --- style-specific tool changes and line numbering (R3-003) ---------------------------------

/// A post that numbers its output lines *and* uses a style-specific tool change.
///
/// The style sequences are built by the emitter rather than authored as a block template, so they
/// have to pass through the same numbering path as every authored line: a program whose `[N]` words
/// stop at the tool change does not restart where the controller expects.
const POST_NUMBERED_MARLIN: &str = "\
POST_NAME = \"numbered marlin\"\n\
UNITS = \"MM\"\n\
LINE_ENDING = \"[13][10]\"\n\
LINE_NUMBER_START = 0\n\
LINE_NUMBER_INCREMENT = 10\n\
TOOLCHANGE_STYLE = \"MARLIN_M6\"\n\
VAR LINE_NUMBER = [N|A|N|1.0]\n\
VAR X_POSITION = [X|A|X|1.3]\n\
VAR Y_POSITION = [Y|A|Y|1.3]\n\
VAR Z_POSITION = [Z|A|Z|1.3]\n\
begin HEADER\n\"[N]G90\"\n\
begin INITIAL_RAPID_MOVE\n\"[N]G0[X][Y]\"\n\
begin FIRST_RAPID_MOVE\n\"[N]G0[X][Y]\"\n\
begin RAPID_MOVE\n\"[N]G0[X][Y]\"\n";

/// Two segments with different tools, so exactly one tool change is emitted between them.
fn two_tool_stream() -> MoveStream {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  for (tool, x) in [(1u32, 10.0), (2u32, 20.0)] {
    stream.segments.push(Segment {
      name: format!("Drill T{tool}"),
      tool_number: tool,
      tool: ToolShape::cylinder(Length::from_mm(1.0)),
      feed_rate: 100.0,
      plunge_rate: 30.0,
      spindle_speed: 12_000,
      moves: vec![Move::Rapid {
        to: Point3::new(x, 0.0, 5.0),
      }],
    });
  }
  stream
}

#[test]
fn a_grouped_stream_with_a_falling_tool_order_emits_byte_identically() {
  // Grouping must leave an already-grouped T2-then-T1 stream byte-identical, not reverse it to a
  // numeric order that was never the cutting order (R3-001).
  let post = parse_post(POST_MM).expect("fixture post parses");
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  for (tool, x) in [(2u32, 10.0), (1u32, 20.0)] {
    stream.segments.push(Segment {
      name: format!("Tool T{tool}"),
      tool_number: tool,
      tool: ToolShape::cylinder(Length::from_mm(6.0)),
      feed_rate: 100.0,
      plunge_rate: 30.0,
      spindle_speed: 18_000,
      moves: vec![Move::Rapid {
        to: Point3::new(x, 0.0, 5.0),
      }],
    });
  }

  let emitted = emit(&post, &stream, &meta()).expect("emits");
  let x10 = emitted.text.find("X10.0000").expect("the T2 toolpath");
  let x20 = emitted.text.find("X20.0000").expect("the T1 toolpath");
  assert!(
    x10 < x20,
    "the listing order is the cutting order, whatever the tool numbers are: {}",
    emitted.text
  );
  assert_eq!(
    emitted.text.matches("M06").count(),
    2,
    "two tools, one change each, in listed order: {}",
    emitted.text
  );
}

#[test]
fn a_style_specific_toolchange_is_numbered_like_every_other_block() {
  let post = parse_post(POST_NUMBERED_MARLIN).expect("parses");
  let emitted = emit(&post, &two_tool_stream(), &meta()).expect("emits");
  let expected = [
    "N0G90",
    "N10G0X10.000Y0.000",
    "N20M5",
    "N30G0 Z5.000",
    "N40T2",
    "N50M6",
    "N60(MSG, Change tool to T2)",
    "N70M0",
    "N80G0 Z5.000",
    "N90G0X20.000Y0.000",
  ];
  assert_eq!(lines(&emitted.text), expected, "{}", emitted.text);
  assert_eq!(emitted.lines, expected.len());
}

#[test]
fn a_repetier_pause_toolchange_is_numbered_too() {
  let post = parse_post(
    "POST_NAME = \"numbered repetier\"\n\
     UNITS = \"MM\"\n\
     LINE_ENDING = \"[13][10]\"\n\
     LINE_NUMBER_START = 0\n\
     LINE_NUMBER_INCREMENT = 10\n\
     TOOLCHANGE_STYLE = \"REPETIER_PAUSE\"\n\
     VAR LINE_NUMBER = [N|A|N|1.0]\n\
     VAR X_POSITION = [X|A|X|1.3]\n\
     VAR Y_POSITION = [Y|A|Y|1.3]\n\
     VAR Z_POSITION = [Z|A|Z|1.3]\n\
     begin HEADER\n\"[N]G90\"\n\
     begin INITIAL_RAPID_MOVE\n\"[N]G0[X][Y]\"\n\
     begin FIRST_RAPID_MOVE\n\"[N]G0[X][Y]\"\n\
     begin RAPID_MOVE\n\"[N]G0[X][Y]\"\n",
  )
  .expect("parses");
  let emitted = emit(&post, &two_tool_stream(), &meta()).expect("emits");
  let expected = [
    "N0G90",
    "N10G0X10.000Y0.000",
    "N20G0 Z5.000",
    "N30M84",
    "N40@pause Change tool to T2",
    "N50G0 Z5.000",
    "N60G0X20.000Y0.000",
  ];
  assert_eq!(lines(&emitted.text), expected, "{}", emitted.text);
}
