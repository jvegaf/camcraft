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
//! layer, and the stale measurement was carried forward exactly as L9 found for `top`. What refused was
//! `bottom` **at the floor** (`uniform(0.01)`, the tolerance the app ships), and that is the window this
//! file pins.
//!
//! `silk-bottom` refused at `uniform(1e-6)` too, in a window of fourteen commands.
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
//!   strokes of its net, the second into 90° arcs), so `covered` (`boolean.rs:2937`, band 2 nm at
//!   `:112`) cannot line the two cut sets up piece for piece: it drops the 325 nm arc of the first copy
//!   between `(144.550163009,-96.957017009)` and `(144.550392797,-96.956787220)` against a 90° arc of
//!   the *second* copy, and the first copy's 135° cap stays uncut, because `arc_arc`'s one-circle test
//!   compared the two centres with a bare `<= eps` and lost to its own rounding by `2.9e-14` mm — so the
//!   same pair was reported as two *crossing* circles and never as one circle with two cut sets. What is
//!   left is the 90° arc of the second copy ending `0.5 nm` from the first copy's vertex: a degree-3 end
//!   at `(144.422130,-96.903984)`, which is what `boolean.rs:2239` gates the retry repair on (`d3 == 0`),
//!   and a 325 nm gap between the two copies' ends that the repair would otherwise close.
//!
//! Neither is the ε-versus-resolution family `d0d6c2e` fixed: at `uniform(1e-6)` every band in the
//! arrangement is already `1e-6`, and the `bottom` refusal is at the floor where the bands are 2 nm and
//! the probes 1 nm. What failed is not *which number* answers "are these the same edge" but the shape of
//! the answer: a per-piece side test for collinear duplicates, and a band test that a rounding error at
//! its own boundary turns into the opposite decision for coincident circles cut differently.
//!
//! These tests were the RED of task 120 T2, and its acceptance test: the two composition tests failed
//! with the message task 120 quotes before the fix and pass after it. The three companions make the
//! refusal attributable — the same geometry minus one construct composes — and stayed green throughout.
//!
//! # What T2 changed, in one line each
//!
//! * **Collinear duplicates**: `drop_doubled_edges` no longer asks a cross-product sign whether one of
//!   two copies is on the other's material side. Two pieces that lie on one curve and run the same way
//!   along it are *one edge contributed twice* — a sign, not a distance — and a piece that both spans
//!   the shared curve is dropped by identity (the earlier contribution keeps the edge). A pair that
//!   runs opposite ways is a gap between two edges and is left to the material-side distance, which
//!   the two curves' positions do decide.
//! * **Coincident circles cut differently**: `arc_arc`'s one-circle test compared two centres with a
//!   bare `<= eps`, and for these two caps — `0.5e-6` mm apart at a `1e-6` mm band — the computed
//!   distance came out `2.9e-14` mm over, so the pair was read as two *crossing* circles. The two
//!   roots it then reported are the two seam points `0.15` mm apart, no cut set was reconciled, and
//!   the second copy's 90° arc stayed while the first copy's cap stayed uncut: one degree-3 vertex and
//!   a 325 nm gap no repair may close. The test now carries the arithmetic's own slack, so a pair the
//!   band calls one circle is one circle, both copies are cut at each other's ends, and the duplicates
//!   fall to the rule above.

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
  // The floor refused this window before T2 and composes it now; this companion is what made the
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

  assert_eq!(
    region.boundaries.len(),
    3,
    "three strokes, three boundaries"
  );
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
fn the_disc_pair_composes_at_the_floor() {
  // Before T2 this refused in 0.05 s with `command 16: polarity could not be applied: edit refused: the
  // arrangement revisits a piece, so its pieces cannot be chained closed`. Two copies of a 0.15 mm disc
  // `0.5 nm` apart, cut at different angles, left one degree-1 piece end and one degree-3 vertex: the
  // duplicate cap arc survived `drop_doubled_edges` because `arc_arc` read the pair as two crossing
  // circles, so the first copy's cap was never cut at the second copy's ends, and the degree-3 vertex
  // switched the retry repair off before it could close the 325 nm gap at
  // `(144.550163009,-96.957017009)`..`(144.550392797,-96.956787220)`.
  //
  // Measured after T2: 5 boundaries, nothing skipped, 0.03 s — the same five pieces the fine-tolerance
  // companion above composes, so the floor answers the same question the same way.
  let gerber = cam_gerber::parse(&corpus("kicad-2l-simple/bottom.gbr")).expect("the layer parses");
  let window = window(&gerber, &BOTTOM_DISC_PAIR);

  let started = Instant::now();
  let (region, skipped) = compose(&window, floor())
    .unwrap_or_else(|refusal| panic!("the floor must compose two copies of one disc: {refusal}"));
  let elapsed = started.elapsed();

  assert_eq!(
    region.boundaries.len(),
    5,
    "the same five boundaries the fine tolerance composes"
  );
  assert_eq!(skipped, 0, "nothing in the window is skipped");
  assert!(
    elapsed.as_secs_f64() < 5.0,
    "the window answers in seconds, not minutes: {elapsed:?}"
  );
}

#[test]
fn the_two_overlapping_quads_compose() {
  // Before T2 this refused in 0.00 s with `command 13: polarity could not be applied: edit refused: the
  // arrangement revisits a piece, so its pieces cannot be chained closed`, at `1e-6` and at the floor
  // (the coincidence band is 2 nm in both). The two copies' 0.15 mm cap edges are *collinear* with the
  // translation between the copies, so each midpoint lay exactly on the other's line, the cross product
  // was exactly zero, `> 0.0` answered "not on the material side" for both, both caps survived, and
  // their outer ends were left `0.149999615 mm` apart — 150 000 bands, which no repair pairs.
  //
  // Measured after T2: 1 boundary, nothing skipped, 0.002 s at both tolerances. One boundary is the
  // whole answer and not just "not a refusal": two copies of one edge leave one edge, and a second
  // contour here would mean the duplicate was kept somewhere else.
  let gerber =
    cam_gerber::parse(&corpus("kicad-2l-simple/silk-bottom.gbr")).expect("the layer parses");
  let window = window(&gerber, &SILK_BOTTOM_QUAD_PAIR);

  for tolerance in [fine(), floor()] {
    let started = Instant::now();
    let (region, skipped) = compose(&window, tolerance).unwrap_or_else(|refusal| {
      panic!("the arrangement must compose two copies of one quad: {refusal}")
    });
    let elapsed = started.elapsed();
    assert_eq!(
      region.boundaries.len(),
      1,
      "two copies of one quad are one boundary"
    );
    assert_eq!(skipped, 0, "nothing in the window is skipped");
    assert!(
      elapsed.as_secs_f64() < 5.0,
      "the window answers in seconds, not minutes: {elapsed:?}"
    );
  }
}
/// The four layers of `kicad-2l-simple` that composed identically at both tolerances before task 120,
/// with what they compose to at HEAD: boundaries, constructs skipped, and the sum of absolute contour
/// areas.
///
/// # Why two of the four are not task 118 L8's numbers
///
/// L8 measured these four before `80768c5` (`return the arc stroke to the reader`), and that commit is
/// a **reader** change: the command streams are the same (324 commands in `mask-bottom`, 42 in
/// `outline`, before and after), and the arcs in them became consumable. Measured at `d92418e` (its
/// parent) this test passes as written; measured at `80768c5` (the commit itself) it fails on
/// `mask-bottom`, and the two subjects are apart as this table shows:
///
/// | layer | at `d92418e` — L8's subject | at `80768c5` and HEAD |
/// | --- | --- | --- |
/// | `mask-top` | 126, 0 skipped, 140.736904126 | unchanged |
/// | `mask-bottom` | 163, **14 skipped, every one `an arc`** (`a stroke along an arc is not supported`), 85.259667824 | **169, 2 skipped, 99.111177423** |
/// | `silk-top` | 152, 0 skipped, 36.961021767 | unchanged |
/// | `outline` | 8, **8 skipped, every one `an arc`**, 10.260685835 | **2, 0 skipped, 1210.594136383** |
///
/// The twelve `mask-bottom` arcs and the eight `outline` arcs that the reader used to skip are swept
/// now, and the material they draw is exactly what the counts and the areas gained: the pin's
/// **subject** was stale, not the layer. `mask-bottom` stays one of the four, because it still answers
/// the same question at both tolerances — the two constructs it still skips are its arcs at commands
/// 37 and 39, of radius 0.025 under an aperture of diameter 0.15, where "the inner edge would fold
/// over itself", and a construct the reader will not sweep is reported and counted, never dropped
/// silently.
///
/// These numbers are not this file's private opinion: the corpus parity golden records the same two
/// values at this same floor — `fixtures/corpus/kicad-2l-simple/parity.json` has `mask-bottom` 169
/// polygons / 99.1111774231097 mm² and `outline` 2 / 1210.5941363831857 — so a number that drifts
/// here is contradicted by a golden that ships (`scripts/parity/measure`, through `image_folding`).
const HEALTHY_LAYERS: [(&str, usize, usize, f64); 4] = [
  ("mask-top", 126, 0, 140.736_904_126),
  ("mask-bottom", 169, 2, 99.111_177_423_11),
  ("silk-top", 152, 0, 36.961_021_767),
  ("outline", 2, 0, 1_210.594_136_383_19),
];

/// The four layers compose at both tolerances, and they compose to what was measured below.
///
/// Task 120 S4: "las cuatro capas … conservan estado, contornos, área y tiempo". The change this test
/// guards is in the arrangement every layer goes through — `drop_doubled_edges`'s decision and
/// `arc_arc`'s one-circle band — so the four layers that were already answered correctly are the
/// measurement that says the two fixes did not gain the two refused layers by moving anything else.
///
/// Both directions are asserted, because they fail differently. Equality between the tolerances says
/// the floor still answers what the one-nanometre reference answered; equality with the pinned numbers
/// says no tolerance moved the answer at all, so a regression that moved both would still be caught.
///
/// Measured at HEAD (debug, one composition each): `mask-top` 2.7 s and 2.7 s, `mask-bottom` 4.4 s and
/// 4.5 s, `silk-top` 3.8 s and 3.7 s, `outline` 0.05 s and 0.05 s — within the noise of the times task
/// 118 L8 recorded, so neither the task 120 fixes nor the arc stroke cost these layers anything
/// (task 120 S5).
#[test]
fn the_four_healthy_layers_answer_the_same_at_both_tolerances() {
  for (layer, boundaries, skipped_constructs, pinned_area) in HEALTHY_LAYERS {
    let gerber = cam_gerber::parse(&corpus(&format!("kicad-2l-simple/{layer}.gbr")))
      .expect("the layer parses");
    let mut answered = Vec::new();
    for tolerance in [fine(), floor()] {
      let started = Instant::now();
      let (region, skipped) = compose(&gerber, tolerance)
        .unwrap_or_else(|refusal| panic!("{layer} composes at {}: {refusal}", tolerance.epsilon));
      let elapsed = started.elapsed();
      assert!(
        elapsed.as_secs_f64() < 30.0,
        "{layer} answers in seconds at {}: {elapsed:?}",
        tolerance.epsilon
      );
      let area: f64 = region
        .boundaries
        .iter()
        .map(|boundary| boundary.signed_area().abs())
        .sum();
      assert_eq!(
        (region.boundaries.len(), skipped),
        (boundaries, skipped_constructs),
        "{layer} is the layer it was at {}",
        tolerance.epsilon
      );
      assert!(
        (area - pinned_area).abs() <= 1.0e-9,
        "{layer} covers the copper it covered at {}: {area} against {pinned_area}",
        tolerance.epsilon
      );
      answered.push(area.to_bits());
    }
    assert_eq!(
      answered[0], answered[1],
      "{layer} answers the floor bit for bit as it answers one nanometre"
    );
  }
}
