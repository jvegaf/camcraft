//! The feed word a plunge writes, and the one the next cutting move restores.
//!
//! A plunge is a move down through the material, so the rate that drives it is the segment's plunge
//! rate, not its XY feed. The fixture post writes its plunge as `[N]G01[Z][F]`: `[F]` is the move's
//! feed rate, and on a descent that is the plunge rate. The cutting move after it is an XY move and
//! must put the XY feed back in force, or the machine would keep cutting at the plunge rate.

use cam_geom::Point2;
use cam_move::{Move, MoveStream, Point3, Segment, ToolShape};
use cam_post::{emit, parse_post, ProgramMeta};
use cam_units::Length;

const POST_MM: &str = include_str!("fixtures/post_mm.pp");

#[test]
fn a_plunge_writes_the_plunge_feed_and_the_next_cut_restores_the_xy_feed() {
  let post = parse_post(POST_MM).expect("fixture post parses");
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "part".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(3.0)),
    feed_rate: 120.0,
    plunge_rate: 25.0,
    spindle_speed: 12_000,
    moves: vec![
      Move::Rapid {
        to: Point3::new(10.0, 10.0, 5.0),
      },
      // The clearance-to-cut descent: same XY, lower Z.
      Move::Feed {
        to: Point3::new(10.0, 10.0, -1.0),
      },
      // The first cutting move at the new depth: the XY feed must be back in force.
      Move::Feed {
        to: Point3::new(20.0, 10.0, -1.0),
      },
    ],
  });
  let emitted = emit(&post, &stream, &ProgramMeta::default()).expect("the program emits");
  let lines: Vec<&str> = emitted.text.split("\r\n").filter(|l| !l.is_empty()).collect();
  let plunge = lines
    .iter()
    .find(|line| line.contains("Z-1.0000"))
    .expect("a plunge line");
  assert_eq!(*plunge, "N40G01Z-1.0000F25.0", "{}", emitted.text);
  let cut = lines
    .iter()
    .find(|line| line.contains("X20.0000"))
    .expect("a cutting line");
  assert_eq!(*cut, "N50G01X20.0000F120.0", "{}", emitted.text);
}
