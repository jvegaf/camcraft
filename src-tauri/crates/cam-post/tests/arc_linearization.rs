//! Arc linearization: a post may ask for arcs to be written as polylines at a fixed resolution.
//!
//! FlatCAM linearizes arcs with its `steps_per_circle` setting, so a program it emits is purely
//! linear even when the controller could read `G02`/`G03`. The option exists so a program can be
//! emitted for such a target, and compared 1:1 with that golden, without changing what a post that
//! does not ask for it writes.

use cam_geom::Point2;
use cam_move::{Move, MoveStream, Point3, Segment, ToolShape};
use cam_post::{emit, parse_post, ProgramMeta, PostProcessor};
use cam_units::Length;

/// A post whose arc block is `G03`/`G02` with centre offsets and whose feed block is a plain
/// `G01`, so a line's leading word says which path produced it.
const POST: &str = "\
POST_NAME = \"linearization fixture\"\n\
VAR X_POSITION = [X|A|X|1.4]\n\
VAR Y_POSITION = [Y|A|Y|1.4]\n\
VAR I = [I|A|I|1.4]\n\
VAR J = [J|A|J|1.4]\n\
begin HEADER\n\"( test )\"\n\
begin FIRST_CW_ARC_MOVE\n\"G02[X][Y][I][J]\"\n\
begin CW_ARC_MOVE\n\"G02[X][Y][I][J]\"\n\
begin FIRST_CCW_ARC_MOVE\n\"G03[X][Y][I][J]\"\n\
begin CCW_ARC_MOVE\n\"G03[X][Y][I][J]\"\n\
begin FIRST_FEED_MOVE\n\"G01[X][Y]\"\n\
begin FEED_MOVE\n\"G01[X][Y]\"\n\
begin FOOTER\n\"M30\"\n";

/// A post that writes Z too, so a chord's depth is visible in the program.
const POST_WITH_Z: &str = "\
POST_NAME = \"linearization fixture with Z\"\n\
VAR X_POSITION = [X|A|X|1.4]\n\
VAR Y_POSITION = [Y|A|Y|1.4]\n\
VAR Z_POSITION = [Z|A|Z|1.4]\n\
begin HEADER\n\"( test )\"\n\
begin FIRST_FEED_MOVE\n\"G01[X][Y][Z]\"\n\
begin FEED_MOVE\n\"G01[X][Y][Z]\"\n\
begin FOOTER\n\"M30\"\n";

/// The tool starts at the origin at clearance height and cuts a half circle of radius 5 about
/// `(5, 0)`, from `(0, 0)` to `(10, 0)`, at that same height.
fn arc_stream(ccw: bool) -> MoveStream {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "Arc".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(3.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 12_000,
    moves: vec![Move::Arc {
      to: Point3::new(10.0, 0.0, 5.0),
      center: Point2::new(5.0, 0.0),
      ccw,
    }],
  });
  stream
}

/// The same half circle, but descending from `Z0` to `Z-1`: an arc that is also a helix, so a
/// chord has to follow it in Z as well as in XY. The stream starts at `Z0`, so the first move is the
/// arc itself and every emitted line belongs to it.
fn helical_arc_stream(ccw: bool) -> MoveStream {
  let mut stream = MoveStream::new(Length::from_mm(0.0), Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "Helical arc".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(3.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 12_000,
    moves: vec![Move::Arc {
      to: Point3::new(10.0, 0.0, -1.0),
      center: Point2::new(5.0, 0.0),
      ccw,
    }],
  });
  stream
}

fn post(steps: Option<u32>) -> Result<PostProcessor, cam_post::PostError> {
  match steps {
    None => parse_post(POST),
    Some(steps) => parse_post(&format!("ARC_LINEARIZATION = {steps}\n{POST}")),
  }
}

/// The X/Y words of one emitted line, in millimetres as written.
fn xy(line: &str) -> (f64, f64) {
  let after_x = line.split_once('X').expect("an X word").1;
  let (x, after_y) = after_x.split_once('Y').expect("a Y word");
  (
    x.parse().expect("an X number"),
    after_y.parse().expect("a Y number"),
  )
}

/// The X/Y/Z words of one emitted line, in millimetres as written.
fn xyz(line: &str) -> (f64, f64, f64) {
  let after_x = line.split_once('X').expect("an X word").1;
  let (x, after_y) = after_x.split_once('Y').expect("a Y word");
  let (y, after_z) = after_y.split_once('Z').expect("a Z word");
  (
    x.parse().expect("an X number"),
    y.parse().expect("a Y number"),
    after_z.parse().expect("a Z number"),
  )
}

fn emitted_lines(post: &PostProcessor, ccw: bool) -> Vec<String> {
  emit(post, &arc_stream(ccw), &ProgramMeta::default())
    .expect("the program emits")
    .text
    .lines()
    .map(str::to_owned)
    .collect()
}

#[test]
fn without_linearization_the_same_arc_still_emits_g03() {
  let lines = emitted_lines(&post(None).expect("the post parses"), true);
  assert_eq!(lines, ["( test )", "G03X10.0000Y0.0000I5.0000J0.0000", "M30"]);
}

#[test]
fn an_arc_linearizes_to_segments_on_its_circle_keeping_both_endpoints() {
  let steps = 16;
  let lines = emitted_lines(
    &post(Some(steps)).expect("the post with arc linearization parses"),
    true,
  );
  let linear: Vec<&str> = lines
    .iter()
    .filter(|line| line.starts_with("G01"))
    .map(String::as_str)
    .collect();
  // Half a circle at 16 segments per full circle is 8 chords, and no arc survives.
  assert_eq!(linear.len(), 8, "{}", lines.join("\n"));
  assert!(
    !lines.iter().any(|line| line.starts_with("G03")),
    "linearization replaces the arc: {}",
    lines.join("\n")
  );

  // The polyline starts where the tool already is and ends exactly at the arc's destination.
  let mut points = vec![(0.0, 0.0)];
  points.extend(linear.iter().map(|line| xy(line)));
  assert_eq!(*points.last().expect("a point"), (10.0, 0.0));

  // Every point lies on the circle, so the chords stay inside the arc: the greatest deviation of
  // one chord is its sagitta, `r (1 - cos(pi / steps))`, here 5 * (1 - cos(pi/16)) ≈ 0.096 mm.
  let sagitta = 5.0 * (1.0 - (std::f64::consts::PI / steps as f64).cos());
  for point in &points {
    let radius = ((point.0 - 5.0).powi(2) + point.1.powi(2)).sqrt();
    assert!(
      (radius - 5.0).abs() < 1e-4,
      "point {point:?} lies on the circle, radius {radius}"
    );
  }
  // No chord subtends more than one step, which is what bounds the deviation by `sagitta`.
  for pair in points.windows(2) {
    let chord = ((pair[1].0 - pair[0].0).powi(2) + (pair[1].1 - pair[0].1).powi(2)).sqrt();
    let chord_sagitta = 5.0 - (25.0 - (chord / 2.0).powi(2)).max(0.0).sqrt();
    assert!(
      chord_sagitta <= sagitta + 1e-4,
      "chord {pair:?} deviates {chord_sagitta} mm, more than {sagitta}"
    );
  }
}

#[test]
fn a_helical_arc_interpolates_z_from_start_to_destination() {
  let steps = 16;
  let post = parse_post(&format!("ARC_LINEARIZATION = {steps}\n{POST_WITH_Z}"))
    .expect("the post with arc linearization parses");
  let lines: Vec<String> = emit(&post, &helical_arc_stream(true), &ProgramMeta::default())
    .expect("the program emits")
    .text
    .lines()
    .map(str::to_owned)
    .collect();
  let chords: Vec<(f64, f64, f64)> = lines
    .iter()
    .filter(|line| line.starts_with("G01"))
    .map(|line| xyz(line))
    .collect();
  // Half a circle at 16 segments per full circle is 8 chords, ending at the destination.
  assert_eq!(chords.len(), 8, "{}", lines.join("\n"));
  assert_eq!(
    *chords.last().expect("a chord"),
    (10.0, 0.0, -1.0),
    "the last chord ends at the destination in X, Y and Z: {}",
    lines.join("\n")
  );

  // Z descends with the helix instead of jumping to its final depth on the first chord: the first
  // interior Z is one of eight steps down, not -1.
  let mut zs = vec![0.0];
  zs.extend(chords.iter().map(|chord| chord.2));
  for pair in zs.windows(2) {
    assert!(pair[1] < pair[0], "Z descends at every chord: {zs:?}");
  }
  assert!(
    (zs[1] - (-0.125)).abs() < 1e-4,
    "the first chord is one step down, not at the destination: {zs:?}"
  );
}

#[test]
fn a_clockwise_arc_linearizes_the_same_way_through_the_other_half() {
  // Direction is not lost: a clockwise half circle from `(0, 0)` to `(10, 0)` passes above the
  // centre, the counter-clockwise one below it.
  let post = post(Some(16)).expect("the post with arc linearization parses");
  let cw = emitted_lines(&post, false);
  let ccw = emitted_lines(&post, true);
  let middle_y = |lines: &[String]| {
    let linear: Vec<&str> = lines
      .iter()
      .filter(|line| line.starts_with("G01"))
      .map(String::as_str)
      .collect();
    xy(linear[linear.len() / 2]).1
  };
  assert!(
    middle_y(&cw) > 1.0,
    "a clockwise half circle passes above the centre: {}",
    cw.join("\n")
  );
  assert!(
    middle_y(&ccw) < -1.0,
    "a counter-clockwise half circle passes below the centre: {}",
    ccw.join("\n")
  );
}

#[test]
fn a_post_without_arc_blocks_emits_the_linearized_arc_instead_of_refusing() {
  // The point of the option: a target that cannot express an arc gets a program of lines. The
  // emitter's ordinary arc refusal must not fire once the arc has become feed moves.
  let post = parse_post(
    "POST_NAME = \"lines only\"\n\
     ARC_LINEARIZATION = 8\n\
     VAR X_POSITION = [X|A|X|1.4]\n\
     VAR Y_POSITION = [Y|A|Y|1.4]\n\
     begin FIRST_FEED_MOVE\n\"G01[X][Y]\"\n\
     begin FEED_MOVE\n\"G01[X][Y]\"\n",
  )
  .expect("the post parses");
  let emitted = emit(&post, &arc_stream(true), &ProgramMeta::default())
    .expect("a linearized arc needs no arc block");
  let linear: Vec<&str> = emitted.text.lines().filter(|line| line.starts_with("G01")).collect();
  // Half a circle at 8 segments per full circle is 4 chords.
  assert_eq!(linear.len(), 4, "{}", emitted.text);
  assert_eq!(xy(linear.last().expect("a chord")), (10.0, 0.0));
}

#[test]
fn a_non_positive_step_count_is_refused_by_name() {
  let error = post(Some(0)).expect_err("zero steps is not a resolution");
  assert!(
    error.to_string().contains("ARC_LINEARIZATION"),
    "the refusal names the directive: {error}"
  );
}

#[test]
fn a_zero_step_resolution_set_directly_is_refused_instead_of_emitting_one_feed() {
  // `arc_linearization` is a public field, so a caller can bypass the parser's range check. Zero
  // steps used to fall through `linearize_arc` as a single straight feed while the emit reported
  // success; the invalid resolution must be visible instead.
  let mut post = post(None).expect("the post parses");
  post.arc_linearization = Some(0);
  let error = emit(&post, &arc_stream(true), &ProgramMeta::default())
    .expect_err("zero steps is not a resolution");
  assert!(
    error.to_string().contains("ARC_LINEARIZATION"),
    "the refusal names the directive: {error}"
  );
}
