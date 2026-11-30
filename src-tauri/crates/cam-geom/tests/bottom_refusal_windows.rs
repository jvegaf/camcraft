//! Task 120 T1: the windows in which `bottom` and `silk-bottom` are refused, and why.
//!
//! `kicad-2l-simple/bottom.gbr` and `silk-bottom.gbr` were read for several tasks as `TIMEOUT`,
//! because the corpus harness bounds each artefact at 30 s and the two layers took 226.6 s and 925 s to
//! answer. Both answers were `edit refused: the arrangement revisits a piece, so its pieces cannot be
//! chained closed`. Task [120](../../../../../odd/tasks/120-bottom-layers-refused.md) S2 asks for that
//! refusal in windows of seconds, each with a companion that composes, so the cause can be read instead
//! of timed.
//!
//! # What is measured here, and what is not
//!
//! `bottom` **does not refuse at `uniform(1e-6)` any more**: at HEAD it composes the whole layer in
//! 86.35 s into 152 boundaries with 102 constructs skipped (measured, once, by this author with a
//! 118 s bound). The 226.6 s / command 1936 refusal that task 120 L2 quotes was measured before
//! `d0d6c2e`, which fixed the repair's rewrite guard; the same fix that moved `top` (118 L9) moved this
//! layer, and the stale measurement was carried forward exactly as L9 found for `top`. What still
//! refuses is `bottom` **at the floor** (`uniform(0.01)`, the tolerance the app ships), and that is the
//! window this file pins.
//!
//! `silk-bottom` still refuses at `uniform(1e-6)`, in a window of fourteen commands.
//!
//! Both refusals are reproduced below from a sub-sequence of the layer's own command stream — the same
//! discipline as `arrangement_closure.rs` — and each is paired with the same geometry minus one
//! construct, which composes. A window that refused everything would prove nothing; these refuse one
//! duplicate pair and not the copy.
//!
//! # The two mechanisms
//!
//! They are two, not one, and neither is a band value:
//!
//! * `silk-bottom` commands `[4145,4152)` and `[4575,4582)` are two copies of one 0.70 × 0.15 mm
//!   parallelogram, the second translated **1.414213559 nm** along the stripe's own long axis. The
//!   long edges are then 1.414 nm apart perpendicular to themselves and `drop_doubled_edges`
//!   (`boolean.rs:2914`) drops exactly one of each such pair — but the 0.15 mm cap edges are
//!   *collinear* with the translation, so each cap's midpoint lies **exactly on** the other's line,
//!   `on_material_side` (`boolean.rs:2973`, strict `> 0.0` at `:2975`) answers false in both
//!   directions, and **both** cap edges survive. Five pieces remain: two long edges and one cap from
//!   one copy, two from the other. The two surviving caps are 150 µm long and 1.414 nm apart along
//!   their own direction, so their outer ends are **0.149999615 mm** apart — 150 000 welding bands.
//!   The retry repair (`boolean.rs:2239`) closes the two ends that are 1.414 nm apart and then fails,
//!   because the other two are 0.15 mm apart, and `assemble` refuses at `boolean.rs:1018`.
//! * `bottom` commands `[623,641)` at the floor are two copies of the same 0.15 mm disc — the start
//!   cap of a 0.15-aperture stroke at command 625, and the near-zero-length stroke at command 639 —
//!   whose centres are **0.5 nm** apart, `(144.497130,-96.903984)` and
//!   `(144.497130,-96.9039845)`. The two circles are cut at *different* angles (the first by the other
//!   strokes of its net, the second into 90° arcs), so `drop_doubled_edges` keeps 359.75° of the
//!   360.25° available: it drops one 325 nm arc between `(144.550163009,-96.957017009)` and
//!   `(144.550392797,-96.956787220)` (`covered` at `boolean.rs:2937`, band 2 nm at `:112`) and keeps
//!   the 90° arc of the second copy that ends at the same point. The arrangement is left with a
//!   degree-1 end at `(144.550163009,-96.957017009)` and a degree-3 end at
//!   `(144.422130,-96.903984)` — a 325 nm gap the repair would close (its window is 0.01 mm at the
//!   floor) but cannot be asked to, because `boolean.rs:2239` gates the repair on `d3 == 0`.
//!
//! Neither is the ε-versus-resolution family `d0d6c2e` fixed: at `uniform(1e-6)` every band in the
//! arrangement is already `1e-6`, and the `bottom` refusal is at the floor where the bands are 2 nm and
//! the probes 1 nm. What fails is not *which number* answers "are these the same edge" but the shape of
//! the answer: a per-piece side test for collinear duplicates, and a piece-granular coverage test for
//! coincident boundaries cut differently.
//!
//! These tests are the RED of task 120 T2. The two `#[ignore]`d ones assert that the window composes;
//! they fail today with the message task 120 quotes and are the acceptance test for the fix. The three
//! unignored ones are the companions that make the refusal attributable, and must stay green.

use std::path::Path;
use std::time::Instant;

use cam_geom::region::Region;
use cam_geom::TolerancePolicy;

/// Two circles of a 0.15 mm aperture, 0.5 nm apart, whose caps are cut at different angles.
///
/// `bottom.gbr` commands 623..641: the aperture-37 selection, then four strokes around
/// `(144.50,-96.90)`..`(146.09,-95.31)`. Command 639 is a stroke of length **1 nm** from
/// `(144.497130,-96.903985)` to `(144.497130,-96.903984)` — the same cap as the start of the stroke at
/// command 625, drawn twice.
const BOTTOM_DISC_PAIR: [(usize, usize); 1] = [(623, 641)];

/// The same window without the near-zero-length stroke: three strokes, and no duplicate circle.
const BOTTOM_WITHOUT_THE_SECOND_DISC: [(usize, usize); 1] = [(623, 633)];

/// Two copies of one parallelogram, 1.414 nm apart along the direction of its own cap edges.
///
/// `silk-bottom.gbr` region `[4145,4152)` starts at `(149.732752,-89.387778)`; region `[4575,4582)`
/// starts at `(149.732753,-89.387779)`, one micrometre of file precision — 1 nm — in each axis away.
/// They are the same polygon drawn twice.
const SILK_BOTTOM_QUAD_PAIR: [(usize, usize); 2] = [(4145, 4152), (4575, 4582)];

/// One of the two copies.
const SILK_BOTTOM_ONE_QUAD: [(usize, usize); 1] = [(4145, 4152)];

/// A corpus layer, as the reader emits it into the text the parser consumes.
fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The layer's command stream cut down to `ranges`, in the layer's own order.
///
/// The window is a sub-sequence of the stream and not a fixture: every command it keeps is the layer's
/// command at that index, and nothing is invented. Aperture definitions live beside the command stream,
/// and these windows need no `SelectAperture` of their own — a region draws with the aperture it was
/// parsed with, and a stroke reads the selection that precedes it, which is why the ranges start at the
/// selection rather than in the middle of a stroke.
fn window(gerber: &cam_gerber::Gerber, ranges: &[(usize, usize)]) -> cam_gerber::Gerber {
  let mut commands = Vec::new();
  for (from, to) in ranges {
    assert!(
      gerber.commands.len() > *to,
      "the window is inside the layer: {} commands",
      gerber.commands.len()
    );
    commands.extend_from_slice(&gerber.commands[*from..*to]);
  }
  let mut windowed = gerber.clone();
  windowed.commands = commands;
  windowed
}

/// Compose a window into its image, keeping what it skipped and the refusal reason.
fn compose(
  gerber: &cam_gerber::Gerber,
  tolerance: TolerancePolicy,
) -> Result<(Region, usize), String> {
  let (region, skipped) = gerber
    .image_reporting(tolerance)
    .map_err(|error| error.to_string())?;
  Ok((region, skipped.len()))
}

/// The one-nanometre reference: what `TolerancePolicy::uniform(1e-6)` means in millimetres.
///
/// Not a micrometre. `DEFAULT_RESOLUTION` and this reference are `1.0e-6` **mm**, which is one
/// nanometre, and the kernel's own documentation records that it was described as "one micrometre" for
/// a while, "three orders of magnitude wrong" (`tolerance.rs:83-84`).
fn fine() -> TolerancePolicy {
  TolerancePolicy::uniform(1.0e-6)
}

/// The floor the owner set and the kernel ships: one hundredth of a millimetre of comparison.
fn floor() -> TolerancePolicy {
  TolerancePolicy::uniform(0.01)
}

#[test]
fn the_fine_tolerance_composes_the_pair_of_discs() {
  // Measured: 5 boundaries, 1 construct skipped (the arc stroke the reader does not sweep), 0.02 s.
  // The same window refuses at the floor — see the ignored witness below — so this is what makes that
  // refusal a question about the floor and not about the window.
  let gerber = cam_gerber::parse(&corpus("kicad-2l-simple/bottom.gbr")).expect("the layer parses");
  let window = window(&gerber, &BOTTOM_DISC_PAIR);

  let started = Instant::now();
  let (region, _) = compose(&window, fine()).expect("the pair composes at the fine tolerance");
  let elapsed = started.elapsed();

  assert!(
    !region.boundaries.is_empty(),
    "the composed image carries the window's material"
  );
  assert!(
    elapsed.as_secs_f64() < 5.0,
    "the window answers in seconds, not minutes: {elapsed:?}"
  );
}

#[test]
fn the_disc_pair_without_the_second_disc_composes_at_the_floor() {
  // Measured: 3 boundaries, nothing skipped, 0.01 s. The second disc is the whole difference: with it
  // the same commands refuse at the floor.
  let gerber = cam_gerber::parse(&corpus("kicad-2l-simple/bottom.gbr")).expect("the layer parses");
  let window = window(&gerber, &BOTTOM_WITHOUT_THE_SECOND_DISC);

  let started = Instant::now();
  let (region, skipped) = compose(&window, floor()).expect("three strokes compose at the floor");
  let elapsed = started.elapsed();

  assert_eq!(region.boundaries.len(), 3, "three strokes, three boundaries");
  assert_eq!(skipped, 0, "nothing in the window is skipped");
  assert!(
    elapsed.as_secs_f64() < 5.0,
    "the window answers in seconds, not minutes: {elapsed:?}"
  );
}

#[test]
fn one_of_the_two_overlapping_quads_composes() {
  // Measured: 1 boundary, nothing skipped, 0.00 s, at both tolerances — the same copy that refuses
  // when it is drawn twice.
  let gerber =
    cam_gerber::parse(&corpus("kicad-2l-simple/silk-bottom.gbr")).expect("the layer parses");
  let window = window(&gerber, &SILK_BOTTOM_ONE_QUAD);

  for tolerance in [fine(), floor()] {
    let started = Instant::now();
    let (region, skipped) =
      compose(&window, tolerance).expect("one copy of the quad composes at both tolerances");
    let elapsed = started.elapsed();
    assert_eq!(region.boundaries.len(), 1, "one quad is one boundary");
    assert_eq!(skipped, 0, "nothing in the window is skipped");
    assert!(
      elapsed.as_secs_f64() < 5.0,
      "the window answers in seconds, not minutes: {elapsed:?}"
    );
  }
}

#[test]
#[ignore = "task 120 T2: the arrangement must compose these two copies, not refuse them"]
fn the_disc_pair_composes_at_the_floor() {
  // Task 120 T1, measured at HEAD: `command 16: polarity could not be applied: edit refused: the
  // arrangement revisits a piece, so its pieces cannot be chained closed`, in 0.05 s. Two degree odd
  // vertices: one degree-1 end at `(144.550163009,-96.957017009)` whose continuation — a 325 nm arc —
  // `drop_doubled_edges` took as a doubled edge, and one degree-3 end at `(144.422130,-96.903984)`
  // where the second copy's 90° arc starts 0.5 nm from the first copy's vertex. The retry repair would
  // close 325 nm (its window at the floor is 0.01 mm) but `boolean.rs:2239` lets it run only when no
  // vertex has degree 3.
  let gerber = cam_gerber::parse(&corpus("kicad-2l-simple/bottom.gbr")).expect("the layer parses");
  let window = window(&gerber, &BOTTOM_DISC_PAIR);

  let started = Instant::now();
  let (region, _) = compose(&window, floor()).unwrap_or_else(|refusal| {
    panic!("the floor must compose two copies of one disc: {refusal}")
  });
  let elapsed = started.elapsed();

  assert!(
    !region.boundaries.is_empty(),
    "the composed image carries the window's material"
  );
  assert!(
    elapsed.as_secs_f64() < 5.0,
    "the window answers in seconds, not minutes: {elapsed:?}"
  );
}

#[test]
#[ignore = "task 120 T2: the arrangement must compose two overlapping copies of one quad"]
fn the_two_overlapping_quads_compose() {
  // Task 120 T1, measured at HEAD: `command 13: polarity could not be applied: edit refused: the
  // arrangement revisits a piece, so its pieces cannot be chained closed`, in 0.00 s, at `1e-6` and at
  // the floor (the coincidence band is the resolution's, 2 nm, in both). Five pieces survive, four
  // ends have degree 1: two of them 1.414213559 nm apart — the pair the repair closes — and two
  // `0.149999615 mm` apart, the outer ends of the two collinear cap edges `on_material_side` kept
  // because each midpoint lies exactly on the other's line.
  let gerber =
    cam_gerber::parse(&corpus("kicad-2l-simple/silk-bottom.gbr")).expect("the layer parses");
  let window = window(&gerber, &SILK_BOTTOM_QUAD_PAIR);

  for tolerance in [fine(), floor()] {
    let started = Instant::now();
    let (region, _) = compose(&window, tolerance).unwrap_or_else(|refusal| {
      panic!("the arrangement must compose two copies of one quad: {refusal}")
    });
    let elapsed = started.elapsed();
    assert!(
      !region.boundaries.is_empty(),
      "the composed image carries the window's material"
    );
    assert!(
      elapsed.as_secs_f64() < 5.0,
      "the window answers in seconds, not minutes: {elapsed:?}"
    );
  }
}
