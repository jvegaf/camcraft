//! Task 120 T2 (continued): a piece no probe can be placed beside stops refusing the layer.
//!
//! `kicad-2l-simple/top.gbr` was the last layer of the board that failed through the app path: at the
//! shipped policy (`ImportOptions::default()`, i.e. `TolerancePolicy::uniform(0.01)`) the import
//! stopped at command 1529 with
//!
//! ```text
//! command 1529: polarity could not be applied: edit refused: the arrangement is finer than the
//! tolerance can resolve
//! ```
//!
//! Command 1529 is a `Line` from `(145.909547,-99.585735)` to `(145.909547,-99.585736)` — a stroke
//! **one nanometre long**, an aperture-23 round stroke drawn twice at the end of the track that
//! arrives there. Task 118 L10 named the mechanism and left it: `decide_indexed` refuses a piece no
//! probe can be placed beside, because the side probes are capped at half the piece's length and the
//! answer band is the numerical band, so every probe lands inside some boundary's band and the piece
//! is never classified. The refusal fires *before* the contraction that exists to fold exactly such
//! pieces, so a legitimate sliver takes the whole layer with it.
//!
//! # What the sliver is, measured
//!
//! The 1 nm stroke's outline is a capsule with 0.15 mm caps, and the tracks that end at the same point
//! draw the same cap: `stroke_of` gives them centres two to four nanometres apart and radii that differ
//! by `3.1e-7` mm. A piece of the new capsule's cap is therefore a **5.535601 nm** arc (radius
//! `0.0750003`, sweep `7.38e-5` rad) lying `3.1e-7` mm — a third of a nanometre — from the *other*
//! stroke's cap circle, which crosses it twice. Probing it at the three distances it has room for
//! (1 nm, 16 nm, 256 nm) lands within the 1 nm numerical band of that neighbouring cap every time, so
//! `enclosed_by` answers `None` at every probe, no sample is taken, and `decide_indexed` returned
//! `the arrangement is finer than the tolerance can resolve`.
//!
//! # What is measured here
//!
//! A window of the layer's own command stream — the same discipline as `arrangement_closure.rs` and
//! `bottom_refusal_windows.rs`: every aperture selection the file has (so the state in front of the
//! strokes is the file's own) plus the three strokes whose endpoints lie within 10 µm of the 1 nm
//! stroke, in the layer's own order. That is 214 commands — 208 selections and 6 `Move`/`Line`
//! commands — and it is a *sub-sequence* of the layer: nothing is invented, and the refusal it
//! produces is the one the app produces, at the app's own command, with the app's own message.
//!
//! * `the_sliver_stroke_composes_at_the_shipped_policy` — the case. Before the fix it refused in
//!   0.010 s with the message quoted above; after it, the window composes in 0.011 s.
//! * `the_same_window_without_the_sliver_stroke_composes` — the companion, and the reason the refusal
//!   is attributable: the same 214 commands minus the `Move`/`Line` pair of the 1 nm stroke compose
//!   both before and after the fix. A window that refused everything would prove nothing.
//!
//! # Where the fix is, and what it is not
//!
//! `decide_indexed` returns `Ok(None)` for "no probe can be placed beside this piece" instead of
//! refusing, and `combine_with_indexed` answers `None` with the piece itself, contributed as it
//! arrived. Nothing else moves: the classification still runs before the contraction, the contraction
//! still folds pieces no longer than the welding distance on the same snap list, and
//! `dedup_pieces`/`drop_doubled_edges` still ask by identity whether the piece is the same edge as
//! another. No band, floor or probe distance changed — `PROBE_STEP`, `PROBE_FLOOR`, `PROBE_TRIES`,
//! `COINCIDENCE_BAND` and `numerical_band` are untouched, which is what keeps this from being the
//! "raise the band until the case passes" that task 120 §3 forbids.
//!
//! At `TolerancePolicy::uniform(1e-6)` the same window still refuses, and not because of the probes:
//! there the two caps' crossings are far enough apart to leave a real 5.5 nm crescent, and the pieces
//! that should meet its ends are **5.5 nm** apart while the walk welds at 1 nm and the retry repair
//! reaches 4 nm. Closing that is a change to the welding band, which is the one thing this task does
//! not allow, so it is reported and not papered over. The app ships the floor, and the floor is what
//! this file pins.

use std::path::Path;
use std::time::Instant;

use cam_geom::region::Region;
use cam_geom::TolerancePolicy;
use cam_gerber::Command;

/// The point every construct of the window has an endpoint within, in millimetres.
///
/// It is the start of the one-nanometre stroke at command 1529 of `top.gbr`.
const SLIVER_AT: (f64, f64) = (145.909547, -99.585735);

/// The one-nanometre stroke itself: `Move` to the point above, then a `Line` a nanometre away.
const SLIVER_STROKE: ((f64, f64), (f64, f64)) =
  ((145.909547, -99.585735), (145.909547, -99.585736));

/// How far from [`SLIVER_AT`] a stroke's endpoints may lie and still be part of the window, in
/// millimetres.
///
/// 10 µm: chosen because it is the neighbourhood the sliver's own capsule and the tracks that end in it
/// occupy, not because it is a tolerance. Before the fix the same window at 20 µm and at 50 µm refused
/// with the same message at the same command in 0.014 s and 0.017 s; at 10 µm it was 214 commands and
/// 0.010 s, the smallest window that still refused, so that is the one pinned here.
const NEAR: f64 = 0.01;

/// The policy the app imports at: `cam_import::folder` applies `TolerancePolicy::uniform(tolerance)`
/// with `DEFAULT_TOLERANCE`, which is `cam_geom::DEFAULT_CHORD` = `cam_geom::DEFAULT_EPSILON` = 0.01.
fn shipped() -> TolerancePolicy {
  TolerancePolicy::uniform(cam_geom::DEFAULT_CHORD)
}

/// A corpus layer, as the reader emits it into the text the parser consumes.
fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The layer's commands cut down to the neighbourhood of the sliver, in the layer's own order.
///
/// Two kinds of command survive: every `SelectAperture` (208 of them, so the aperture in front of each
/// stroke is the one the file selected, not one this test guessed), and every stroke — a `Move`
/// followed by the `Line`s it draws — with an endpoint within [`NEAR`] of [`SLIVER_AT`]. Nothing is
/// reordered and nothing is invented.
fn window(gerber: &cam_gerber::Gerber, near: f64) -> Vec<Command> {
  let target = cam_geom::Point2::new(SLIVER_AT.0, SLIVER_AT.1);
  let mut kept: Vec<Command> = Vec::new();
  let mut index = 0;
  while index < gerber.commands.len() {
    match gerber.commands[index] {
      Command::Move { to: _ } => {
        let mut end = index + 1;
        while end < gerber.commands.len() && matches!(gerber.commands[end], Command::Line { .. }) {
          end += 1;
        }
        let draws = end > index + 1;
        let touched = gerber.commands[index..end]
          .iter()
          .any(|command| match command {
            Command::Move { to } | Command::Line { to } => to.distance_to(target) < near,
            _ => false,
          });
        if draws && touched {
          kept.extend_from_slice(&gerber.commands[index..end]);
        }
        index = end;
      }
      Command::SelectAperture(_) => {
        kept.push(gerber.commands[index]);
        index += 1;
      }
      _ => index += 1,
    }
  }
  kept
}

/// The window without the one-nanometre stroke: the same commands, minus its `Move`/`Line` pair.
fn window_without_the_sliver(window: &[Command]) -> Vec<Command> {
  let start = cam_geom::Point2::new(SLIVER_STROKE.0 .0, SLIVER_STROKE.0 .1);
  let end = cam_geom::Point2::new(SLIVER_STROKE.1 .0, SLIVER_STROKE.1 .1);
  let mut without: Vec<Command> = Vec::with_capacity(window.len());
  let mut index = 0;
  while index < window.len() {
    let pair = matches!(window[index], Command::Move { to } if to == start)
      && matches!(window.get(index + 1), Some(Command::Line { to }) if *to == end);
    if pair {
      index += 2;
      continue;
    }
    without.push(window[index]);
    index += 1;
  }
  assert_eq!(
    without.len(),
    window.len() - 2,
    "the window carries the sliver stroke exactly once"
  );
  without
}

/// Compose `commands` as one image, keeping what the reader skipped and the refusal reason.
fn compose(
  gerber: &cam_gerber::Gerber,
  commands: &[Command],
  tolerance: TolerancePolicy,
) -> Result<(Region, usize), String> {
  let mut windowed = gerber.clone();
  windowed.commands = commands.to_vec();
  let (region, skipped) = windowed
    .image_reporting(tolerance)
    .map_err(|error| error.to_string())?;
  Ok((region, skipped.len()))
}

fn layer() -> cam_gerber::Gerber {
  cam_gerber::parse(&corpus("kicad-2l-simple/top.gbr")).expect("the layer parses")
}

#[test]
fn the_window_is_the_layer_and_carries_the_sliver_once() {
  // The window is a sub-sequence of the layer, so it cannot contain a command the layer does not have
  // and it cannot contain the same stroke twice. 208 aperture selections and three strokes.
  let gerber = layer();
  let kept = window(&gerber, NEAR);
  assert_eq!(
    kept.len(),
    214,
    "208 selections and 3 strokes of 2 commands"
  );
  assert_eq!(
    kept
      .iter()
      .filter(|command| matches!(command, Command::SelectAperture(_)))
      .count(),
    208,
    "every aperture selection the layer has, so each stroke draws with the file's own aperture"
  );
  let strokes = kept
    .iter()
    .filter(|command| matches!(command, Command::Move { .. }))
    .count();
  assert_eq!(
    strokes, 3,
    "three strokes end within 10 µm of the sliver: the two tracks that meet there and the 1 nm stroke"
  );
  // The one-nanometre stroke is one of them, and it is the last thing the window draws.
  let last = cam_geom::Point2::new(SLIVER_STROKE.1 .0, SLIVER_STROKE.1 .1);
  assert!(
    matches!(kept.last(), Some(Command::Line { to }) if *to == last),
    "the window ends on the one-nanometre stroke's end point"
  );
}

#[test]
fn the_sliver_stroke_composes_at_the_shipped_policy() {
  // Before the fix this refused in 0.010 s with `command 213: polarity could not be applied: edit
  // refused: the arrangement is finer than the tolerance can resolve`, at this policy and at
  // `uniform(1e-6)` alike. Command 213 of the window is the layer's command 1529, which is the
  // command the app path stopped at (task 120 L6).
  //
  // Measured after the fix: 1 boundary, nothing skipped, 0.011 s.
  let gerber = layer();
  let kept = window(&gerber, NEAR);

  let started = Instant::now();
  let (region, skipped) = compose(&gerber, &kept, shipped()).unwrap_or_else(|refusal| {
    panic!("the shipped policy must compose the sliver's stroke: {refusal}")
  });
  let elapsed = started.elapsed();

  assert_eq!(
    region.boundaries.len(),
    1,
    "the window's material is one image"
  );
  assert_eq!(skipped, 0, "nothing in the window is skipped");
  assert!(
    elapsed.as_secs_f64() < 5.0,
    "the window answers in seconds, not minutes: {elapsed:?}"
  );
}

#[test]
fn the_same_window_without_the_sliver_stroke_composes() {
  // The companion, and what makes the refusal a question about the sliver and not about the window:
  // the same 214 commands minus the one-nanometre stroke compose before and after the fix, at both
  // tolerances. Measured: 1 boundary, nothing skipped, 0.085 s.
  let gerber = layer();
  let kept = window_without_the_sliver(&window(&gerber, NEAR));

  for tolerance in [shipped(), TolerancePolicy::uniform(1.0e-6)] {
    let started = Instant::now();
    let (region, skipped) = compose(&gerber, &kept, tolerance).unwrap_or_else(|refusal| {
      panic!(
        "the window without the sliver composes at {}: {refusal}",
        tolerance.epsilon
      )
    });
    let elapsed = started.elapsed();
    assert_eq!(
      region.boundaries.len(),
      1,
      "without the sliver the window is one boundary at {}",
      tolerance.epsilon
    );
    assert_eq!(skipped, 0, "nothing in the window is skipped");
    assert!(
      elapsed.as_secs_f64() < 5.0,
      "the window answers in seconds, not minutes: {elapsed:?}"
    );
  }
}

#[test]
fn the_shipped_policy_is_the_floor_the_app_imports_at() {
  // The window is only evidence about the app if it is composed at the same policy: `cam-import`'s
  // folder reader applies `TolerancePolicy::uniform(tolerance)` with `DEFAULT_TOLERANCE`, which is the
  // kernel's chord and comparison floor. Pinned here so a moved default cannot quietly move the test.
  assert_eq!(cam_geom::DEFAULT_CHORD, 0.01);
  assert_eq!(cam_geom::DEFAULT_EPSILON, 0.01);
  assert_eq!(
    shipped().epsilon,
    cam_geom::DEFAULT_EPSILON,
    "the shipped policy compares at the floor"
  );
  assert_eq!(
    shipped().resolution,
    cam_geom::DEFAULT_RESOLUTION,
    "and resolves at the kernel's own resolution, not at the floor"
  );
}
