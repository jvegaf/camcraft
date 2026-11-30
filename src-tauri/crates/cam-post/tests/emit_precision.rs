//! What the emitted file writes, at the precision the post itself declares.
//!
//! The independent verifier's throwaway probes for task 121 S4/S6 become durable tests: the exact
//! lines an `OnChange` post produces at the rounding boundaries, and the replay property that makes
//! those lines a regression guard instead of a claim. The subject is not the tolerance floor — a post's
//! precision is what the machine reads — but the two must not be confused: the plunge decision is made
//! with the post's own decimals, so a delta the file cannot show is a pure Z descent.

use cam_geom::Point2;
use cam_move::{Move, MoveStream, Point3, Segment, ToolShape};
use cam_post::{emit, parse_post, ProgramMeta, GRBL_POST};
use cam_units::{Format, Length};

/// One segment at feed 100 and plunge 30, the rates the probes used, so the F words in the expected
/// lines are the ones a real post writes.
fn program(post_text: &str, moves: Vec<Move>) -> String {
  let post = parse_post(post_text).expect("the test post parses");
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "part".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(3.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 12_000,
    moves,
  });
  emit(&post, &stream, &ProgramMeta::default())
    .expect("the program emits")
    .text
}

/// The lines that carry a motion, one per move.
///
/// Every post here writes its motions as `G0`/`G1` lines and has nothing else starting with those two
/// words: GRBL's header is one `G21 G90 G94 G17` line and its footer is `M5`/`M30`, and the
/// mixed-decimal posts have no header or footer at all. [`assert_xy_words_are_the_destination`] also
/// asserts there is exactly one such line per move, so a post that gained one would be caught.
fn motion_lines(text: &str) -> Vec<&str> {
  text
    .lines()
    .filter(|line| line.starts_with("G0") || line.starts_with("G1"))
    .collect()
}

/// A post shaped like the shipped GRBL one whose X carries four decimals and whose Y carries two.
///
/// Declaration order is the dialect's: `[source|mode|prefix|decimals]`, and the decimal count is
/// written `1.N` meaning *N* decimals. Both axes are `OnChange`, which is what puts the word state in
/// play: a word is written only when its formatted text changes.
const POST_X4_Y2: &str = "\
VAR X_POSITION = [X|C|X|1.4]
VAR Y_POSITION = [Y|C|Y|1.2]
VAR Z_POSITION = [Z|C|Z|1.3]
VAR FEED_RATE = [F|C|F|1.1]
VAR PLUNGE_RATE = [FP|C|F|1.1]
begin INITIAL_RAPID_MOVE
\"G0[X][Y][Z]\"
begin RAPID_MOVE
\"G0[X][Y][Z]\"
begin PLUNGE_MOVE
\"G1[Z][FP]\"
begin FIRST_FEED_MOVE
\"G1[X][Y][Z][F]\"
begin FEED_MOVE
\"G1[X][Y][Z][F]\"
begin RETRACT_MOVE
\"G0[Z]\"
";

/// The mirror image of [`POST_X4_Y2`]: two decimals of X and four of Y.
const POST_X2_Y4: &str = "\
VAR X_POSITION = [X|C|X|1.2]
VAR Y_POSITION = [Y|C|Y|1.4]
VAR Z_POSITION = [Z|C|Z|1.3]
VAR FEED_RATE = [F|C|F|1.1]
VAR PLUNGE_RATE = [FP|C|F|1.1]
begin INITIAL_RAPID_MOVE
\"G0[X][Y][Z]\"
begin RAPID_MOVE
\"G0[X][Y][Z]\"
begin PLUNGE_MOVE
\"G1[Z][FP]\"
begin FIRST_FEED_MOVE
\"G1[X][Y][Z][F]\"
begin FEED_MOVE
\"G1[X][Y][Z][F]\"
begin RETRACT_MOVE
\"G0[Z]\"
";

/// The verifier's program: one rapid, then a plunge, then four moves that walk every question.
fn probe_program() -> Vec<Move> {
  vec![
    Move::Rapid {
      to: Point3::new(10.0, 0.0, 5.0),
    },
    Move::Feed {
      to: Point3::new(10.0, 0.0, -1.0),
    },
    // `dx` is 1e-4: three decimals round it away, so the file's X word is unchanged and this is a
    // pure Z descent. The plunge rate is not repeated either — it was written on the move above.
    Move::Feed {
      to: Point3::new(10.000_1, 0.0, -2.0),
    },
    Move::Feed {
      to: Point3::new(10.02, 0.0, -2.0),
    },
    // `dy` is 2e-4: the same rounding, on the other axis.
    Move::Feed {
      to: Point3::new(10.02, 0.000_2, -3.0),
    },
    Move::Feed {
      to: Point3::new(10.02, 0.03, -3.0),
    },
  ]
}

#[test]
fn grbl_writes_only_the_words_a_move_changes() {
  let text = program(GRBL_POST, probe_program());
  assert_eq!(
    motion_lines(&text),
    vec![
      "G0X10.000Y0.000Z5.000",
      // The first feed descends with XY unchanged, so it is the plunge block: plunge rate, no XY.
      "G1Z-1.000F30.0",
      // 1e-4 of X rounds away at three decimals: still a plunge, and its rate was already written.
      "G1Z-2.000",
      // 0.02 of X is visible: a feed move, so X is written and the cutting rate appears.
      "G1X10.020F100.0",
      // 2e-4 of Y rounds away: a plunge again, at the rate already in force.
      "G1Z-3.000",
      // 0.03 of Y is visible: only the word that changed is written.
      "G1Y0.030",
    ]
  );
}

#[test]
fn four_decimal_x_and_two_decimal_y_each_ask_their_own_precision() {
  let text = program(
    POST_X4_Y2,
    vec![
      Move::Rapid {
        to: Point3::new(10.0, 0.0, 5.0),
      },
      // 1e-5 of X is below four decimals and 1e-4 of Y is below two, so neither word would change
      // and the descent is a plunge — at the plunge rate, which the second move then replaces.
      Move::Feed {
        to: Point3::new(10.000_01, 0.000_1, -1.0),
      },
      // 6.1e-3 of Y *is* visible at two decimals even though X stays put at four: the decision is
      // per axis, and the axis writes its own decimals.
      Move::Feed {
        to: Point3::new(10.000_01, 0.006_1, -1.0),
      },
    ],
  );
  assert_eq!(
    motion_lines(&text),
    vec![
      "G0X10.0000Y0.00Z5.000",
      "G1Z-1.000F30.0",
      "G1Y0.01F100.0",
    ]
  );
}

#[test]
fn two_decimal_x_and_four_decimal_y_keep_the_same_rule() {
  let text = program(
    POST_X2_Y4,
    vec![
      Move::Rapid {
        to: Point3::new(10.0, 0.0, 5.0),
      },
      Move::Feed {
        to: Point3::new(10.000_1, 0.000_01, -1.0),
      },
      // The mirror image: 6.1e-3 of X is visible at two decimals, 1e-5 of Y is not visible at four.
      Move::Feed {
        to: Point3::new(10.006_1, 0.000_01, -1.0),
      },
    ],
  );
  assert_eq!(
    motion_lines(&text),
    vec![
      "G0X10.00Y0.0000Z5.000",
      "G1Z-1.000F30.0",
      "G1X10.01F100.0",
    ]
  );
}

/// One program that asks every question an XY word can raise: a rapid onto the start, a descent whose
/// XY delta is the one under test, a pure Z descent, a lateral move by the same delta, a descent after
/// it, and a retract. Only one axis carries the delta, so the other axis' word state is exercised too.
fn replay(dx: f64, dy: f64) -> Vec<Move> {
  let (x, y) = (10.0 + dx, 10.0 + dy);
  let (far_x, far_y) = (10.0 + 2.0 * dx, 10.0 + 2.0 * dy);
  vec![
    Move::Rapid {
      to: Point3::new(10.0, 10.0, 5.0),
    },
    Move::Feed {
      to: Point3::new(x, y, -1.0),
    },
    Move::Feed {
      to: Point3::new(x, y, -2.0),
    },
    Move::Feed {
      to: Point3::new(far_x, far_y, -2.0),
    },
    Move::Feed {
      to: Point3::new(far_x, far_y, -3.0),
    },
    Move::Retract {
      to: Point3::new(far_x, far_y, 5.0),
    },
  ]
}

/// The `X`/`Y` word a line carries, if it carries one: the axis letter and the number after it.
///
/// All three posts here declare the axis letter as the prefix, which is what this reads; the value
/// comparison in [`assert_xy_words_are_the_destination`] is on the formatted number.
fn coordinate_word(line: &str, axis: char) -> Option<String> {
  let start = line.find(axis)?;
  let rest = &line[start + 1..];
  let end = rest
    .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
    .unwrap_or(rest.len());
  if end == 0 {
    return None;
  }
  Some(line[start..start + 1 + end].to_owned())
}

/// The property that makes the exact lines a guard rather than a claim.
///
/// After every move the word each axis has *in force* — written on that line or left by an earlier one
/// — must be exactly what this post's own decimal count produces for that move's destination:
/// `Format::fixed(decimals).apply(to.x)`. A post that drops a word it should have written leaves the
/// previous position in force and fails here, whether or not the motion survives in another word; a
/// post that writes a coordinate at a precision of its own fails here too, because the text is not the
/// text those decimals produce.
fn assert_xy_words_are_the_destination(post: &str, decimals: (u8, u8), moves: &[Move], text: &str) {
  let (x_decimals, y_decimals) = decimals;
  let lines = motion_lines(text);
  assert_eq!(
    lines.len(),
    moves.len(),
    "{post}: one motion line per move, got {lines:?}"
  );
  let (mut x, mut y): (Option<String>, Option<String>) = (None, None);
  for (line, movement) in lines.iter().zip(moves) {
    if let Some(word) = coordinate_word(line, 'X') {
      x = Some(word);
    }
    if let Some(word) = coordinate_word(line, 'Y') {
      y = Some(word);
    }
    let to = movement.destination();
    let expected_x = format!("X{}", Format::fixed(x_decimals).apply(to.x.mm()));
    let expected_y = format!("Y{}", Format::fixed(y_decimals).apply(to.y.mm()));
    assert_eq!(
      x.as_deref(),
      Some(expected_x.as_str()),
      "{post}: after {line:?} the X in force is not the destination at {x_decimals} decimals"
    );
    assert_eq!(
      y.as_deref(),
      Some(expected_y.as_str()),
      "{post}: after {line:?} the Y in force is not the destination at {y_decimals} decimals"
    );
  }
}

#[test]
fn every_written_xy_word_is_the_destination_at_the_posts_own_decimals() {
  // The deltas the verifier replayed, either side of every rounding boundary the three precisions
  // have: 5e-4 decides three decimals and 5e-3 decides two, so `±4.9e-4`/`±5.1e-4` bracket the first
  // and `±2e-3`/`±5e-3`/`±2e-2` walk across the second.
  const DELTAS: [f64; 19] = [
    0.0, 1.0e-6, -1.0e-6, 1.0e-5, -1.0e-5, 1.0e-4, -1.0e-4, 4.9e-4, -4.9e-4, 5.1e-4, -5.1e-4,
    1.0e-3, -1.0e-3, 2.0e-3, -2.0e-3, 5.0e-3, -5.0e-3, 2.0e-2, -2.0e-2,
  ];
  let posts = [
    ("the shipped GRBL post", GRBL_POST, (3, 3)),
    ("four decimals of X and two of Y", POST_X4_Y2, (4, 2)),
    ("two decimals of X and four of Y", POST_X2_Y4, (2, 4)),
  ];
  for (name, post_text, decimals) in posts {
    for delta in DELTAS {
      // Each delta on both axes: the Y word is judged at Y's decimals, so a rule applied to one axis
      // and not the other fails here.
      for (dx, dy) in [(delta, 0.0), (0.0, delta)] {
        let moves = replay(dx, dy);
        let text = program(post_text, moves.clone());
        assert_xy_words_are_the_destination(name, decimals, &moves, &text);
      }
    }
  }
}
