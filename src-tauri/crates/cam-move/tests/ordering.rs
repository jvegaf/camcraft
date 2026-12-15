//! Ordering and grouping of a program's segments (O18, S8–S9).

use cam_geom::Point2;
use cam_move::{Move, MoveStream, Point3, Segment, ToolShape, ordered_by_proximity};
use cam_units::Length;

/// One minimal contour: rapid in, plunge, one cutting move, retract.
fn contour(name: &str, tool_number: u32, start: (f64, f64), end: (f64, f64)) -> Segment {
  Segment {
    name: name.to_owned(),
    tool_number,
    tool: ToolShape::cylinder(Length::from_mm(2.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 18_000,
    moves: vec![
      Move::Rapid {
        to: Point3::new(start.0, start.1, 5.0),
      },
      Move::Feed {
        to: Point3::new(start.0, start.1, -1.0),
      },
      Move::Feed {
        to: Point3::new(end.0, end.1, -1.0),
      },
      Move::Retract {
        to: Point3::new(end.0, end.1, 5.0),
      },
    ],
  }
}

/// The XY distance the tool travels at rapid rate to enter each segment, in order: the walk
/// starts at the home position and every segment begins with the rapid that reaches it.
fn entering_rapids(stream: &MoveStream) -> Vec<f64> {
  let mut current = stream.home;
  let mut rapids = Vec::new();
  for segment in &stream.segments {
    let start = segment.moves.first().expect("contour").destination().xy();
    rapids.push(current.distance_to(start));
    current = segment
      .moves
      .last()
      .expect("contour")
      .destination()
      .xy();
  }
  rapids
}

/// Two contours, listed in the document in the expensive order: the first one sits far from
/// home and the second one backtracks across the board to reach it.
fn document_stream() -> MoveStream {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments = vec![
    contour("Backtracked", 1, (12.0, 9.0), (13.0, 10.0)),
    contour("Near origin", 1, (9.0, 9.0), (10.0, 10.0)),
  ];
  stream
}

#[test]
fn the_optimizer_shortens_the_second_rapid_without_changing_the_move_count() {
  let document = document_stream();
  let document_rapids = entering_rapids(&document);

  let optimized = MoveStream {
    segments: ordered_by_proximity(&document.segments),
    safe_z: document.safe_z,
    home: document.home,
  };
  let optimized_rapids = entering_rapids(&optimized);

  assert_eq!(
    optimized.move_count(),
    document.move_count(),
    "reordering never adds, drops or rewrites a move: {optimized:?}"
  );
  assert!(
    optimized_rapids[1] < document_rapids[1],
    "the second rapid is shorter in travelling order ({} < {}) with the same moves",
    optimized_rapids[1],
    document_rapids[1]
  );
}

#[test]
fn two_runs_of_the_optimizer_produce_the_same_move_stream() {
  let document = document_stream();
  let first = MoveStream {
    segments: ordered_by_proximity(&document.segments),
    safe_z: document.safe_z,
    home: document.home,
  };
  let second = MoveStream {
    segments: ordered_by_proximity(&document.segments),
    safe_z: document.safe_z,
    home: document.home,
  };
  assert_eq!(first, second, "the ordering is a function of the geometry");
}

#[test]
fn segments_are_stably_grouped_by_tool() {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments = vec![
    contour("First T1", 1, (9.0, 9.0), (10.0, 10.0)),
    contour("The T2 pass", 2, (20.0, 20.0), (21.0, 21.0)),
    contour("Second T1", 1, (12.0, 9.0), (13.0, 10.0)),
  ];

  let grouped = stream.grouped_by_tool();

  let names: Vec<&str> = grouped.segments.iter().map(|s| s.name.as_str()).collect();
  assert_eq!(
    names,
    vec!["First T1", "Second T1", "The T2 pass"],
    "both T1 toolpaths fall in one tool block, the T2 pass follows it"
  );
  assert_eq!(grouped.move_count(), stream.move_count());
  assert_eq!(grouped.safe_z, stream.safe_z);
  assert_eq!(grouped.home, stream.home);
}

#[test]
fn a_stream_grouped_by_first_appearance_is_not_reversed_by_tool_number() {
  // Tool numbers are labels, not an order: a grouped T2-then-T1 stream must come back unchanged
  // instead of silently reversed (R1-001).
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments = vec![
    contour("First listed, T2", 2, (20.0, 20.0), (21.0, 21.0)),
    contour("Second listed, T1", 1, (9.0, 9.0), (10.0, 10.0)),
  ];
  assert_eq!(stream.grouped_by_tool(), stream);
}

#[test]
fn an_already_grouped_stream_is_unchanged_by_grouping() {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  stream.segments = vec![
    contour("First T1", 1, (9.0, 9.0), (10.0, 10.0)),
    contour("Second T1", 1, (12.0, 9.0), (13.0, 10.0)),
    contour("The T2 pass", 2, (20.0, 20.0), (21.0, 21.0)),
  ];
  assert_eq!(stream.grouped_by_tool(), stream);
}

#[test]
fn a_segment_without_moves_stays_in_input_order_before_the_tour() {
  let mut stream = MoveStream::new(Length::from_mm(5.0), Point2::new(0.0, 0.0));
  let mut empty = contour("Empty", 1, (0.0, 0.0), (0.0, 0.0));
  empty.moves.clear();
  stream.segments = vec![
    empty.clone(),
    contour("Backtracked", 1, (12.0, 9.0), (13.0, 10.0)),
    contour("Near origin", 1, (9.0, 9.0), (10.0, 10.0)),
  ];

  let ordered = ordered_by_proximity(&stream.segments);

  let names: Vec<&str> = ordered.iter().map(|s| s.name.as_str()).collect();
  assert_eq!(
    names,
    vec!["Empty", "Near origin", "Backtracked"],
    "a segment with no geometry costs no travel and keeps its listing place"
  );
}
