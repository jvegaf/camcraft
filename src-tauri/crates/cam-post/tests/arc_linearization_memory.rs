//! Peak memory of arc linearization: the per-arc maximum must bound the expansion, not one arc.
//!
//! `ARC_LINEARIZATION` caps the resolution of a single arc. It says nothing about a segment that
//! holds many arcs, so an expansion materialized for the whole segment costs arcs x steps before
//! the first line is written (task 151, S2). This test measures peak live heap bytes during
//! `emit()` through a tracking global allocator and asserts that the expansion's own share stays
//! at a handful of arcs, whatever the segment holds.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use cam_geom::Point2;
use cam_move::{Move, MoveStream, Point3, Segment, ToolShape};
use cam_post::{emit, parse_post, ProgramMeta, ARC_LINEARIZATION_MAX};
use cam_units::Length;

/// Counts live heap bytes while `RECORDING` is on, keeping the high-water mark.
struct Tracking;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static RECORDING: AtomicBool = AtomicBool::new(false);

#[global_allocator]
static ALLOCATOR: Tracking = Tracking;

/// Add a successful allocation to the live total and the peak.
fn note(size: usize) {
  if !RECORDING.load(Ordering::Relaxed) {
    return;
  }
  let live = LIVE.fetch_add(size, Ordering::Relaxed) + size;
  PEAK.fetch_max(live, Ordering::Relaxed);
}

/// Remove a freed allocation from the live total, never below zero: the text emitted before the
/// measurement window is still alive, but a pointer freed inside it may have been allocated
/// outside.
fn release(size: usize) {
  if !RECORDING.load(Ordering::Relaxed) {
    return;
  }
  let _ = LIVE.try_update(Ordering::Relaxed, Ordering::Relaxed, |live| {
    Some(live.saturating_sub(size))
  });
}

unsafe impl GlobalAlloc for Tracking {
  unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
    let pointer = System.alloc(layout);
    if !pointer.is_null() {
      note(layout.size());
    }
    pointer
  }

  unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
    release(layout.size());
    System.dealloc(pointer, layout)
  }

  unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
    let new_pointer = System.realloc(pointer, layout, new_size);
    if !new_pointer.is_null() {
      if new_size >= layout.size() {
        note(new_size - layout.size());
      } else {
        release(layout.size() - new_size);
      }
    }
    new_pointer
  }
}

/// Run `body` and return the peak live heap bytes it reached.
fn peak_of(body: impl FnOnce()) -> usize {
  LIVE.store(0, Ordering::Relaxed);
  PEAK.store(0, Ordering::Relaxed);
  RECORDING.store(true, Ordering::Relaxed);
  body();
  RECORDING.store(false, Ordering::Relaxed);
  PEAK.load(Ordering::Relaxed)
}

/// A post that writes one short feed line per move, so the expansion is the only large allocation
/// besides the program text itself.
const POST: &str = "\
POST_NAME = \"memory fixture\"\n\
VAR X_POSITION = [X|A|X|1.1]\n\
VAR Y_POSITION = [Y|A|Y|1.1]\n\
begin HEADER\n\"( test )\"\n\
begin FIRST_FEED_MOVE\n\"G1[X][Y]\"\n\
begin FEED_MOVE\n\"G1[X][Y]\"\n\
begin FOOTER\n\"M30\"\n";

/// One segment of `arcs` full circles about `(5, 0)`, each one starting and ending at the origin:
/// every arc expands to exactly `ARC_LINEARIZATION_MAX` chords.
fn many_arcs(arcs: usize) -> MoveStream {
  let circle = Move::Arc {
    to: Point3::new(0.0, 0.0, 0.0),
    center: Point2::new(5.0, 0.0),
    ccw: true,
  };
  let mut stream = MoveStream::new(Length::from_mm(0.0), Point2::new(0.0, 0.0));
  stream.segments.push(Segment {
    name: "many arcs".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(3.0)),
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 12_000,
    moves: vec![circle; arcs],
  });
  stream
}

#[test]
fn a_segment_of_many_arcs_at_the_maximum_does_not_materialize_arcs_times_steps() {
  const ARCS: usize = 32;
  let post = parse_post(&format!("ARC_LINEARIZATION = {ARC_LINEARIZATION_MAX}\n{POST}"))
    .expect("the post with arc linearization parses");
  let stream = many_arcs(ARCS);

  let mut emitted = None;
  let peak = peak_of(|| {
    emitted = Some(
      emit(&post, &stream, &ProgramMeta::default()).expect("the linearized program emits"),
    );
  });
  let emitted = emitted.expect("the program was emitted");
  // Every arc is a full circle at the maximum, so the segment expands to ARCS x MAX chords.
  assert_eq!(
    emitted.lines,
    ARCS * ARC_LINEARIZATION_MAX as usize + 2,
    "the fixture expands every arc to the maximum"
  );

  // What the bound says: the program text is the only thing that must grow with the segment, and
  // a growing String never holds more than about twice its length. Two arcs' worth of expansion
  // is the headroom for the streaming buffer. Materializing the segment would need all ARCS arcs
  // at once, sixteen times the allowance below.
  let one_arc = ARC_LINEARIZATION_MAX as usize * std::mem::size_of::<Move>();
  let bound = 2 * emitted.text.len() + 2 * one_arc;
  assert!(
    peak <= bound,
    "peak heap was {peak} bytes for {ARCS} arcs at {ARC_LINEARIZATION_MAX} steps \
     (text {} bytes, one arc {one_arc} bytes): the expansion is materialized for the whole \
     segment, not streamed arc by arc; the bound is {bound}",
    emitted.text.len()
  );
}
