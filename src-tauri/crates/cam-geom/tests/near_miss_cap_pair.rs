//! Witness: two strokes of one layer that share a cap disc and leave it at 1.63° must compose.
//!
//! `fixtures/corpus/kicad-4l-pours/silk-top.gbr` draws a polyline with a 0.01 mm aperture — a 5 µm
//! cap radius. Commands 50422 and 50423 are two consecutive strokes of it, and the bend between them
//! is 1.631°. Both strokes share the cap disc at their common point exactly (same centre, same radius),
//! so the two cap semicircles tile the circle and leave two 1.631° slivers where the bodies' side lines
//! take over. The corner of one end edge is `2 · 5 µm · sin(θ/2)` = **142.328 nm** from the other's.
//!
//! Each stroke composes alone. The two together are refused at the floor:
//!
//! ```text
//! command 4: polarity could not be applied: edit refused: the arrangement revisits a piece,
//! so its pieces cannot be chained closed
//! ```
//!
//! in 8.3 ms. `silk-bottom` commands 36765 and 36766 are the same shape at 1.626° / **141.894 nm**.
//!
//! # Why the near-miss retry does not repair it
//!
//! The retry runs — `near_miss_snaps` is empty on the first attempt and the second attempt is the one
//! that refuses — but it records **no snap at all**, so there is nothing for `filter_valid_snaps` to
//! reject and nothing for the 063 retry repair to pair (its census sees one degree-4 vertex, and its
//! gate requires `d3 == 0 && d4p == 0`). The pair is inside `near_miss_radius` (20 µm at the floor,
//! 140× the gap); the rule rejects it on its *lower* bound: `near_miss_fraction` treats every miss
//! within `epsilon` as already handled — "the intersection logic and vertex welding handle them" —
//! and at the floor `epsilon` is 10 µm while the weld is the numerical band, 1 nm. The interval
//! (1 nm, 10 µm] is handled by nothing, and a 142 nm miss is inside it.
//!
//! # What the refusal actually is
//!
//! The 16 pieces the arrangement cuts are identical at the floor and at `uniform(1e-7)`, and 14 of
//! them are classified identically. The two that flip are the 71.171 nm tails where the two side
//! lines cross (`S`, the crossing, 71.171 nm from each cap corner): `Drop` at `1e-7`, `Keep` at the
//! floor. Kept, they are the two degree-1 ends — the cap corners, 142.328 nm apart — that make the
//! walk revisit a piece. They flip because the probe schedule for a 71 nm piece starts at 1 pm, so at
//! the floor the 16 pm and 256 pm probes land inside the 1 nm band and are dropped unanswered: two of
//! the four samples survive, they disagree, and the tie-break prefers keeping material.
//!
//! Those tails are the boundary of a sliver whose width is `r · θ/2 · sin θ` = **2.026 nm**, and the
//! edge-identity band (`coincidence_band` in `boolean.rs`) is **2.000 nm**. It is `COINCIDENCE_BAND ·
//! numerical_band`, and both factors are read off the code, not remembered: the constant is **`2.0`**
//! (`COINCIDENCE_BAND`, `boolean.rs:110`) and the numerical band at the floor is the kernel's own
//! resolution, `1.0e-6` mm = **1 nm** (`DEFAULT_RESOLUTION`, `tolerance.rs:118`; `numerical()` is
//! `resolution.min(epsilon)`, `tolerance.rs:199-201`, and at the floor `epsilon` is 0.01 mm, four decades
//! coarser, so the resolution decides). `2.0 × 1.0e-6` mm is 2 nm at every tolerance the kernel ships —
//! the same 2.000 nm this file was written against. Every route the kernel has for a piece like this is
//! decided by that band: `drop_doubled_edges` cannot call it the same edge as the other stroke's side
//! (2.026 > 2.000), and the `unclassified` envelope cannot carry it either. The sliver misses the band
//! by 26 pm.
//!
//! So the pair was **not** to be snapped: the arrangement was being asked to compose a 2.026 nm sliver
//! of a 142 nm feature, and the answer was decided 1.3 % outside the band that would resolve it.
//! Turning these layers green then meant changing what "the same edge" means at the floor — a spec
//! decision (`odd/tasks/122-arrangement-fallback-cost.md`) — so this file waited, exactly as
//! `boolean_near_tangent_cap.rs` waited for task 120's.
//!
//! # What composes it now, and why waiting was not needed
//!
//! The band was never the lever: `COINCIDENCE_BAND` is still **2.0**, and the pair composes at it.
//! `b8579a6` (task 123) is what moved it, and it is the only change the decision path took between that
//! commit and here: a side sample that disagrees with the closest one and whose way to its probe points
//! **crossed a boundary** is no longer an answer about the piece. Re-measured while lifting the
//! `#[ignore]`, with the assertions below unchanged: at `9b0dc17` — the commit that parked this file —
//! both pairs still refuse with "the arrangement revisits a piece"; at `b8579a6` both compose to the one
//! boundary, nine vertices and analytic area asserted below, in the default profile. The witness
//! therefore guards the composition that already holds, and the record of the band experiment below stays
//! because it is why the constant is not the place to look.
//!
//! # The decision that was taken, measured, and reverted
//!
//! Task 122's owner moved `COINCIDENCE_BAND` to **3** to answer this file, and the unit then measured
//! what that costs. The pair does compose at 3 — the assertions below were green with 1 boundary, 9
//! vertices and 0.001181266 / 0.002377660 mm² — but the band is global to every boolean operation, so
//! the same measurement went over the whole corpus and over the kernel's own envelopes:
//!
//! * `kicad-2l-simple/top` refuses at command 842 and loses **482.19687196320746 mm²**, and
//!   `kicad-2l-simple/bottom` refuses at command 5100 and loses **901.4134638034379 mm²** — both parse
//!   at 2 and both are gone at 3, on the smallest board in the corpus;
//! * an intersection strip exactly one band wide is **erased** (an empty answer for 3e-9 mm²) instead of
//!   refused by `boolean_no_probe_envelope`, which is a material loss dressed as an answer;
//! * **none** of the seven layers that never finish was unblocked by it: `kicad-4l-pours/silk-top` —
//!   this file's own layer — still answers nothing after 118 s.
//!
//! So the 2.026 nm wedge is the right question answered at the wrong scope, and the constant went back
//! to 2 — where it stayed, and where the pair composes anyway (`b8579a6`, above). This test is not
//! `#[ignore]`d: the numbers it asserts are the ones the geometry requires, and they are what the suite
//! guards. Its decision lives in `odd/tasks/122-arrangement-fallback-cost.md`; §`COINCIDENCE_BAND` in
//! `boolean.rs` carries the same cost at the constant.

use std::path::Path;

use cam_geom::TolerancePolicy;

/// The floor the owner set and the kernel now ships.
fn floor() -> TolerancePolicy {
  TolerancePolicy::uniform(0.01)
}

/// A corpus layer, as it parses.
fn corpus(name: &str) -> cam_gerber::Gerber {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
  cam_gerber::parse(&text).expect("the layer parses")
}

/// The cap radius of the aperture both strokes are drawn with (D25 in the file: 0.01 mm diameter).
const CAP_RADIUS: f64 = 0.005;

/// The aperture the layer's own stream has selected when it draws command `index`.
fn selected_aperture(layer: &cam_gerber::Gerber, index: usize) -> u32 {
  (0..=index)
    .rev()
    .find_map(|index| match layer.commands[index] {
      cam_gerber::Command::SelectAperture(code) => Some(code),
      _ => None,
    })
    .expect("the layer selects an aperture before it draws")
}

/// One stroke of a layer: the aperture, a move and a draw, exactly as the layer's own stream has them.
///
/// A draw is a construct on its own — the reader sweeps the selected aperture from the current point
/// to the drawn one — so a window of two consecutive draws is two constructs and no invention. The
/// aperture is read from the layer rather than written here, so the window is the file's geometry.
fn stroke(
  layer: &cam_gerber::Gerber,
  code: u32,
  from: cam_geom::Point2,
  to: cam_geom::Point2,
) -> cam_gerber::Gerber {
  let mut window = layer.clone();
  window.commands = vec![
    cam_gerber::Command::Polarity(cam_gerber::Polarity::Dark),
    cam_gerber::Command::SelectAperture(code),
    cam_gerber::Command::Move { to: from },
    cam_gerber::Command::Line { to },
  ];
  window
}

/// Two consecutive strokes of a layer, which is the pair the layer's own stream draws.
fn strokes(
  layer: &cam_gerber::Gerber,
  code: u32,
  from: cam_geom::Point2,
  middle: cam_geom::Point2,
  to: cam_geom::Point2,
) -> cam_gerber::Gerber {
  let mut window = stroke(layer, code, from, middle);
  window.commands.push(cam_gerber::Command::Line { to });
  window
}

/// The three points a pair of consecutive draws runs through, taken from the layer's own commands.
///
/// `first` is the **first** draw of the pair; the second is the command after it. The pair therefore
/// runs from the endpoint of the draw before `first`, through `first`'s endpoint, to the second
/// draw's endpoint.
fn bend(
  layer: &cam_gerber::Gerber,
  first: usize,
) -> (cam_geom::Point2, cam_geom::Point2, cam_geom::Point2) {
  let point = |index: usize| match layer.commands[index] {
    cam_gerber::Command::Line { to } => to,
    other => panic!("command {index} is not a draw: {other:?}"),
  };
  (point(first - 1), point(first), point(first + 1))
}

/// The angle two consecutive draws turn through, in radians.
fn turn(from: cam_geom::Point2, middle: cam_geom::Point2, to: cam_geom::Point2) -> f64 {
  let one = middle - from;
  let two = to - middle;
  (one.cross(two)).atan2(one.dot(two)).abs()
}

/// The distance between the two cap corners of the shared disc, in millimetres.
///
/// Both strokes' end edges are diameters of the one cap circle, so their corners lie on it a turn
/// apart: `2 · r · sin(θ/2)`.
fn corner_gap(turn: f64) -> f64 {
  2.0 * CAP_RADIUS * (turn / 2.0).sin()
}

/// The width of the sliver between the two body side lines at the far cap corner, in millimetres.
///
/// The two side lines cross at the point `r · θ/2` along each from its own corner, so one corner is
/// `r · θ/2 · sin θ` from the other's line. That is the widest the sliver gets.
fn sliver_width(turn: f64) -> f64 {
  CAP_RADIUS * turn / 2.0 * turn.sin()
}

/// What each pair composes to once the band resolves the wedge: one closed boundary, **nine** vertices,
/// and the two strokes' union area in mm².
///
/// The area is the analytic expectation the diagnosis recorded, not a number read back off the
/// kernel: `2 · r · L₁ + 2 · r · L₂ + π · r²` — the two bodies as rectangles of width `2r` and the
/// four cap halves as two full discs, one of which the two strokes share — to seven digits. The
/// tolerance below is the width of that rounding, so the assertion is the formula and not a snapshot.
const COMPOSED: [(&str, usize, usize, f64); 2] = [
  ("kicad-4l-pours/silk-top.gbr", 50422, 9, 0.001181266),
  ("kicad-4l-pours/silk-bottom.gbr", 36765, 9, 0.002377660),
];

/// The rounding of [`COMPOSED`]'s areas, which are quoted to seven decimals.
const ANALYTIC_ROUNDING: f64 = 1.0e-9;

/// The pair composes: what the layer is asking for and the floor delivers at `COINCIDENCE_BAND = 2.0`.
///
/// The assertions are the geometry, not a snapshot: one closed boundary of nine vertices carrying
/// `2 · r · (L₁ + L₂) + π · r²`. They were written while the pair refused — at that band it did, and the
/// module docs record the band-3 experiment that composed it at the cost of two `kicad-2l-simple`
/// layers — and they hold at the band the kernel ships since `b8579a6`, so the witness guards them.
#[test]
fn the_pair_of_strokes_at_a_shared_cap_composes_at_the_floor() {
  let mut refusals: Vec<String> = Vec::new();
  for (layer, first, points, area) in COMPOSED {
    let parsed = corpus(layer);
    let (from, middle, to) = bend(&parsed, first);
    let window = strokes(&parsed, selected_aperture(&parsed, first), from, middle, to);
    let (region, skipped) = match window.image_reporting(floor()) {
      Ok(composed) => composed,
      Err(error) => {
        refusals.push(format!("{layer} commands {first}/{}: {error}", first + 1));
        continue;
      }
    };
    assert!(
      skipped.is_empty(),
      "{layer}: nothing may be skipped: {skipped:#?}"
    );
    assert_eq!(
      region.boundaries.len(),
      1,
      "{layer}: the two strokes share one cap disc, so their union is one boundary"
    );
    let boundary = &region.boundaries[0];
    assert_eq!(
      boundary.len(),
      points,
      "{layer}: the union is one bent capsule, so it has the same vertices it always had"
    );
    let composed = boundary.signed_area().abs();
    assert!(
      (composed - area).abs() <= ANALYTIC_ROUNDING,
      "{layer}: the union must carry `2 · r · (L₁ + L₂) + π · r²` = {area} mm², measured {composed}"
    );
  }
  assert!(
    refusals.is_empty(),
    "both pairs must compose:\n{}",
    refusals.join("\n")
  );
}

#[test]
fn each_stroke_of_the_pair_composes_alone() {
  for (layer, first) in [
    ("kicad-4l-pours/silk-top.gbr", 50422),
    ("kicad-4l-pours/silk-bottom.gbr", 36765),
  ] {
    let parsed = corpus(layer);
    let (from, middle, to) = bend(&parsed, first);
    let code = selected_aperture(&parsed, first);
    for (name, window) in [
      ("the first stroke", stroke(&parsed, code, from, middle)),
      ("the second stroke", stroke(&parsed, code, middle, to)),
    ] {
      let (region, skipped) = window
        .image_reporting(floor())
        .unwrap_or_else(|error| panic!("{layer} {name}: {error}"));
      assert!(skipped.is_empty(), "{layer} {name}: nothing may be skipped");
      assert_eq!(
        region.boundaries.len(),
        1,
        "{layer} {name}: one capsule, one boundary"
      );
    }
  }
}

/// The measurement the whole diagnosis rests on: the pair is 142 nm apart and the sliver is 2.026 nm
/// wide, against the 2.000 nm edge band the kernel answers "are these one edge" with.
#[test]
fn the_bend_leaves_a_turn_a_corner_gap_and_a_sliver_of_the_measured_size() {
  // The production edge band at the floor, read from the kernel rather than copied: `COINCIDENCE_BAND`
  // times the numerical band in `boolean.rs`. The margin below is the whole decision — at three
  // resolutions the sliver would be inside the band and the pair would compose, which is what the
  // board-level measurement in the module docs rejected.
  let band = cam_geom::boolean::coincidence_band(floor());

  for (layer, first, turn_deg, gap_nm, sliver_nm) in [
    ("kicad-4l-pours/silk-top.gbr", 50422, 1.631, 142.328, 2.026),
    (
      "kicad-4l-pours/silk-bottom.gbr",
      36765,
      1.626,
      141.894,
      2.013,
    ),
  ] {
    let parsed = corpus(layer);
    let (from, middle, to) = bend(&parsed, first);
    let turn = turn(from, middle, to);

    assert!(
      (turn.to_degrees() - turn_deg).abs() < 0.0005,
      "{layer} commands {first}/{firstn}: the bend is {turn_deg}°",
      firstn = first + 1
    );
    let gap = corner_gap(turn);
    assert!(
      (gap * 1.0e6 - gap_nm).abs() < 0.001,
      "{layer}: the cap corners are {gap_nm} nm apart, measured {} nm",
      gap * 1.0e6
    );
    let sliver = sliver_width(turn);
    assert!(
      (sliver * 1.0e6 - sliver_nm).abs() < 0.001,
      "{layer}: the sliver is {sliver_nm} nm wide, measured {} nm",
      sliver * 1.0e6
    );
    assert!(
      sliver > band,
      "{layer}: the sliver ({:.6} mm) is outside the edge band ({band:.6} mm) — which is why the \
       arrangement keeps both of its sides and cannot chain them",
      sliver
    );
    assert!(
      sliver < band * 1.02,
      "{layer}: the sliver ({:.6} mm) misses the edge band ({band:.6} mm) by well under 2 %, which \
       is the whole of the decision",
      sliver
    );
  }
}
