//! The reader's contract (148 T7, S13 · G-UI-01): the program this crate's emitter writes reads
//! back into the stream it was emitted from, and a line the reader does not understand is refused
//! by number and text.

use cam_geom::Point2;
use cam_move::{Move, MoveStream, Point3, Segment, ToolShape};
use cam_post::{emit, parse_post, read_gcode, ProgramMeta, GRBL_POST};
use cam_units::Length;

/// A stream every value of which the GRBL post writes exactly (3 decimals of position, 1 of rate),
/// so the program text carries each number without rounding: the round trip can then be compared
/// exactly instead of within a tolerance.
///
/// Its entry point is the reader's own, home `(0, 0)` at `Z0`: a program text does not carry where
/// the machine stood before its first move, so the entry leg is the one thing a round trip cannot
/// recover and the test starts both walks at the same point.
fn stream() -> MoveStream {
  let mut stream = MoveStream::new(Length::ZERO, Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "part".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(3.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 12_000,
    moves: vec![
      Move::Rapid {
        to: Point3::new(10.0, 10.0, 5.0),
      },
      // The plunge: a descent with no XY change, emitted through the plunge block.
      Move::Feed {
        to: Point3::new(10.0, 10.0, -1.0),
      },
      Move::Feed {
        to: Point3::new(20.0, 10.0, -1.0),
      },
      // A quarter turn: centre (10, 10), from (20, 10) to (20, 20), both 10 mm away.
      Move::Arc {
        to: Point3::new(20.0, 20.0, -1.0),
        center: Point2::new(10.0, 10.0),
        ccw: false,
      },
      Move::Retract {
        to: Point3::new(20.0, 20.0, 5.0),
      },
    ],
  });
  // A second segment with its own rates: the emitter writes the segment marker and then the new
  // feed and plunge, so the reader has to carry the rates across the boundary.
  stream.segments.push(Segment {
    name: "part 2".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(3.0)),
    feed_rate: 200.0,
    plunge_rate: 50.0,
    spindle_speed: 12_000,
    moves: vec![
      Move::Rapid {
        to: Point3::new(30.0, 30.0, 5.0),
      },
      Move::Feed {
        to: Point3::new(30.0, 30.0, -2.0),
      },
      Move::Feed {
        to: Point3::new(40.0, 30.0, -2.0),
      },
    ],
  });
  stream
}

fn grbl() -> cam_post::PostProcessor {
  parse_post(GRBL_POST).expect("the shipped GRBL post parses")
}

#[test]
fn an_emitted_program_reads_back_as_the_stream_it_came_from() {
  let source = stream();
  let text = emit(&grbl(), &source, &ProgramMeta::default())
    .expect("the stream emits")
    .text;
  let read = read_gcode(&text).expect("the program reads");
  assert_eq!(
    read.move_count(),
    source.move_count(),
    "the program has one motion line per move:\n{text}"
  );
  assert_eq!(
    read.seconds_for(),
    source.seconds_for(),
    "every coordinate and rate is exact in the text, so the time is the source's:\n{text}"
  );
}

/// The post that can express a helix: the shipped posts carry no helical block, so this test reads
/// its own dialect, the way the emitter's tests do.
const HELIX_POST: &str = "\
VAR X_POSITION = [X|C|X|1.3]
VAR Y_POSITION = [Y|C|Y|1.3]
VAR Z_POSITION = [Z|C|Z|1.3]
VAR FEED_RATE = [F|C|F|1.1]
VAR ARC_CENTRE_I_INC_POSITION = [I|A|I|1.3]
VAR ARC_CENTRE_J_INC_POSITION = [J|A|J|1.3]
begin HEADER
\"( helix )\"
begin INITIAL_RAPID_MOVE
\"G0[X][Y][Z]\"
begin RAPID_MOVE
\"G0[X][Y][Z]\"
begin FIRST_FEED_MOVE
\"G1[X][Y][Z][F]\"
begin FEED_MOVE
\"G1[X][Y][Z][F]\"
begin PLUNGE_MOVE
\"G1[Z][F]\"
begin RETRACT_MOVE
\"G0[Z]\"
begin FIRST_CW_HELIX_MOVE
\"G2[X][Y][I][J][Z][F]\"
begin CW_HELIX_MOVE
\"G2[X][Y][I][J][Z][F]\"
begin FOOTER
\"M30\"
";

#[test]
fn an_arc_that_descends_reads_back_as_a_helix() {
  let mut stream = MoveStream::new(Length::ZERO, Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "thread".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(3.0)),
    feed_rate: 120.0,
    plunge_rate: 40.0,
    spindle_speed: 8_000,
    moves: vec![
      Move::Rapid {
        to: Point3::new(10.0, 10.0, 0.0),
      },
      // Half a turn around (15, 10) while descending 1 mm.
      Move::Helix {
        to: Point3::new(20.0, 10.0, -1.0),
        center: Point2::new(15.0, 10.0),
        ccw: false,
      },
      Move::Retract {
        to: Point3::new(20.0, 10.0, 5.0),
      },
    ],
  });
  let post = parse_post(HELIX_POST).expect("the helix post parses");
  let text = emit(&post, &stream, &ProgramMeta::default())
    .expect("the stream emits")
    .text;
  let read = read_gcode(&text).expect("the program reads");
  assert_eq!(read.move_count(), stream.move_count(), "{text}");
  assert_eq!(read.seconds_for(), stream.seconds_for(), "{text}");
  assert!(
    matches!(read.segments[0].moves[1], Move::Helix { .. }),
    "a G2 with a Z word descends, so it is a helix and not a flat arc: {:?}",
    read.segments[0].moves
  );
}

#[test]
fn a_line_the_reader_does_not_understand_is_refused_by_number_and_text() {
  let text = "G21 G90 G17\nG0 X1.000 Y2.000 Z3.000\nG28 X0 Y0\n";
  let error = read_gcode(text).expect_err("G28 is not understood");
  assert_eq!(error.line, 3);
  assert_eq!(error.text, "G28 X0 Y0");
  let message = error.to_string();
  assert!(message.contains("line 3"), "{message}");
  assert!(message.contains("G28 X0 Y0"), "{message}");
}
