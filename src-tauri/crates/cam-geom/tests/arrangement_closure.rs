//! The arrangement chains a corpus layer's pieces closed at the tolerance floor.
//!
//! `edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed` is the
//! message `top` and `bottom` of `kicad-2l-simple` answered with at a comparison tolerance of one
//! hundredth of a millimetre, and the message `silk-top` and `silk-bottom` answered with as well once
//! the arrangement's own bands were decoupled from that tolerance. Task
//! [118](../../../../../odd/tasks/118-arrangement-closure.md) S2(a) asked for that refusal reproduced on
//! corpus geometry, fast enough to iterate on; these tests are that reproduction and its fix. They were
//! the RED of task 118 T2 — two `#[ignore]`d witnesses — and they are green with the cause fixed, which
//! is what makes them worth keeping: they fail again if a numerical question in the arrangement ever
//! starts reading `epsilon` again.
//!
//! # What is composed
//!
//! A slice of a real layer, not a fixture built to fail: `kicad-2l-simple/top.gbr` truncated to its
//! first 314 commands, and `kicad-2l-simple/silk-top.gbr` to its first 342. Command 313 (top) and
//! command 199 (silk-top) are the strokes whose union into the accumulated image refuses when the
//! arrangement answers a numerical question at the comparison tolerance, and the reader stops at the
//! first refusal, so the rest of the layer is never reached and the other five layers of the folder are
//! separate readers. That is the whole of what was dropped, and the only thing it changes is how much of
//! the layer is measured.
//!
//! `bottom.gbr` is the third case and it cannot be truncated the same way: its refusal is at command
//! 1936, so the prefix of it that refuses takes 226 s to reach. Its window is the layer's first 120
//! commands — the polarity and aperture *selections*, which live in the command stream — plus its
//! command stream from 1830 to 1937, resumed at the first `D02`/`G36` after 1830 and cut back to the
//! last `G37` before 1937 so the window is well formed on its own. It drops 1716 commands of copper far
//! from the junction, is a subsequence of the layer's own stream, and refuses with the same message at
//! the same two ends as the whole layer.
//!
//! The slice matters for the run time and not for the answer: the whole layer refuses with the same
//! message at the same command, and the folder import — which re-reads every layer and re-measures
//! every probe — was measured at 119 s for the same refusal (`odd/tasks/119-board-import-performance.md`).
//! These four tests together run in the seconds it takes to press the button (8 s).
//!
//! # What the tests say
//!
//! Each of the two floor tests compares the floor against the same slice at the one-micrometre
//! comparison tolerance the kernel used to ship and demands the same image: the same number of
//! boundaries, and the same contour area to within one square micrometre. The floor *is* the shipped
//! tolerance now (task 118 T3 moved `DEFAULT_EPSILON` and `DEFAULT_CHORD` to 0.01 mm), so the helper
//! name keeps "shipped" as the historical reference value — `uniform(1e-6)`, the same value as the
//! computational resolution — not as a claim about `TolerancePolicy::standard()`. A layer that composes
//! but loses a piece is a failure of task 118, so "it did not refuse" is not the assertion.
//!
//! * `the_shipped_tolerance_composes_the_slice_of_the_layer` — the PRESERVE companion: at the
//!   one-micrometre reference tolerance the slice composes, which is what says the refusal belonged to
//!   the tolerance and not to the file.
//! * `the_floor_composes_the_slice_of_the_layer` — the case task 118 L5 named. At `uniform(0.01)` the
//!   sliver guard in `interior_fraction` vetoed a crossing 25.106 µm from a piece end, because the guard
//!   was `3 * epsilon`. The piece stayed 25.106 µm too long, the arc that would have continued the
//!   contour was classified interior and dropped, two vertices of degree 1 remained, and the walk
//!   refused. The guard is three computational resolutions now (3 µm) and the crossing is a vertex.
//! * `the_floor_composes_the_layer_once_the_bands_are_decoupled` — the case that survives the decoupling
//!   of the band, the guard and the probes, on `silk-top.gbr`. It refused at command 199 with two
//!   degree-1 ends 4.622764 µm apart: the retry repair's degree census counted them at `epsilon` (10 µm
//!   at the floor) as one degree-2 vertex and declined to run, and its pairing window (`4 * epsilon` =
//!   40 µm, a minimum feature size wearing a numerical guard's name) then refused the pair the caller
//!   calls one edge. The census reads the resolution and the window reads the comparison tolerance now.
//! * `the_shipped_tolerance_composes_the_tail_of_bottom` — the same junction class at the
//!   one-micrometre reference tolerance, where the comparison tolerance and the resolution are the same
//!   number: `bottom.gbr` refused at command 1936 with two degree-1 ends 1.414213559 µm apart, and the
//!   byte-identical pre-fix tree refuses the same slice the same way, so this is a defect the tolerance
//!   decoupling did not reach and could not. The retry repair found the pair — 1.414 µm is inside its
//!   4 µm window and the census calls it two ends — and then refused to move either end, because its
//!   rewrite guard asked "is this end already at the midpoint" at the 1 µm welding band, and the
//!   midpoint of a 1.414 µm gap is 0.707 µm from both ends. The guard asked a question about the
//!   arithmetic (`target != end`) at a band as wide as the gap the repair exists to close, so every gap
//!   in (weld, 2·weld] was unrepairable. It compares the point exactly now.

use std::path::Path;

use cam_geom::region::Region;
use cam_geom::TolerancePolicy;

/// The first command of `top.gbr` after the one whose union refuses.
const TOP_SLICE: usize = 314;

/// The first command of `silk-top.gbr` after the one whose union refuses.
const SILK_TOP_SLICE: usize = 342;

/// The `bottom.gbr` commands every window needs: the file's polarity and aperture selections.
///
/// `bottom.gbr` declares its apertures beside the command stream, so the window only needs the part of
/// the stream that *selects* them; without it a stroke is drawn with the wrong aperture and the window is
/// not the layer.
const BOTTOM_SETUP: usize = 120;

/// The first and last command of the `bottom.gbr` tail that carries the junction the layer leaves open.
///
/// The layer refuses at command 1936 with the two 1.414213559 µm-apart ends at `(145.861323,-94.762681)`
/// and `(145.861324,-94.762680)`. The window is the layer's first 120 commands (the selections) plus its
/// command stream from 1830, resumed at the first `D02` or `G36` after 1830 and cut back to the last
/// `G37` before 1937, so the window is well formed on its own. Everything the window drops is copper far
/// from that junction: its image is 86 boundaries against the layer's, and the refusal it reproduces is
/// the same message at the same two ends.
const BOTTOM_TAIL: (usize, usize) = (1830, 1937);

/// The largest area a layer may move between the floor and the one-micrometre reference, in square
/// millimetres.
///
/// One square micrometre. The two images are measured identical to the last digit, so this is not a
/// tolerance for the answer — it is the smallest amount of material a probe, a cut or a classification
/// could plausibly move, and any loss beyond it is a piece the floor dropped.
const AREA_TOLERANCE_MM2: f64 = 1.0e-9;

/// A corpus layer, as the reader emits it into the text the parser consumes.
fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The first `count` commands of a layer, with its apertures and macros intact.
///
/// Aperture definitions live beside the command stream rather than in it, so truncating the commands
/// truncates the geometry and nothing else.
fn slice(gerber: &cam_gerber::Gerber, count: usize) -> cam_gerber::Gerber {
  assert!(
    gerber.commands.len() > count,
    "the slice is a prefix of the layer, not the layer: {} commands",
    gerber.commands.len()
  );
  let mut sliced = gerber.clone();
  sliced.commands.truncate(count);
  sliced
}

/// The first `setup` commands of a layer plus its command stream from `from` to `to`, resumed.
///
/// The window is only well formed if it resumes outside a region and with a known current point, so the
/// tail starts at the first `D02`/`G36` at or after `from`, is preceded by the last `D02` before it, and
/// stops at the last `G37` before `to`. Nothing else is invented: the window is a subsequence of the
/// layer's own command stream.
fn tail(gerber: &cam_gerber::Gerber, setup: usize, from: usize, to: usize) -> cam_gerber::Gerber {
  assert!(
    gerber.commands.len() > to,
    "the window is inside the layer: {} commands",
    gerber.commands.len()
  );
  let mut commands: Vec<cam_gerber::Command> = gerber.commands[..setup].to_vec();
  let resume = (from..to)
    .find(|index| {
      matches!(
        gerber.commands[*index],
        cam_gerber::Command::Move { .. } | cam_gerber::Command::RegionBegin
      )
    })
    .expect("the window resumes at a move or a region");
  let mut stop = to;
  let mut inside = false;
  for index in resume..to {
    match gerber.commands[index] {
      cam_gerber::Command::RegionBegin => inside = true,
      cam_gerber::Command::RegionEnd => {
        inside = false;
        stop = index + 1;
      }
      _ => {}
    }
  }
  commands.extend(
    gerber.commands[..resume]
      .iter()
      .rev()
      .find(|command| matches!(command, cam_gerber::Command::Move { .. }))
      .copied(),
  );
  commands.extend_from_slice(&gerber.commands[resume..stop]);
  let mut windowed = gerber.clone();
  windowed.commands = commands;
  windowed
}

/// Compose a layer's commands into its image, keeping the refusal reason for the assertion message.
fn compose(gerber: &cam_gerber::Gerber, tolerance: TolerancePolicy) -> Result<Region, String> {
  let (region, skipped) = gerber
    .image_reporting(tolerance)
    .map_err(|e| e.to_string())?;
  assert!(
    skipped.is_empty(),
    "no construct of the slice may be skipped: {skipped:#?}"
  );
  Ok(region)
}

/// The sum of the absolute area of every boundary of an image, in square millimetres.
fn area(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum()
}

/// The one-micrometre reference: the comparison tolerance the kernel shipped before task 118 T3 moved
/// the floor to 0.01 mm. Its comparison tolerance and resolution are the same number, `1e-6`, which is
/// also the value of [`cam_geom::DEFAULT_RESOLUTION`]. The helper keeps the name `shipped` because the
/// tests below were written against that reference; it is not `TolerancePolicy::standard()`.
fn shipped() -> TolerancePolicy {
  TolerancePolicy::uniform(1.0e-6)
}

/// The floor the owner set and the kernel now ships: one hundredth of a millimetre of comparison, the
/// kernel's own computational resolution underneath it.
fn floor() -> TolerancePolicy {
  TolerancePolicy::uniform(0.01)
}

/// The floor's image of a slice, asserted to be the one-micrometre reference's image.
fn the_floor_composes_what_the_shipped_tolerance_composes(layer: &str, count: usize) -> Region {
  let gerber = cam_gerber::parse(&corpus(layer)).expect("the layer parses");
  let slice = slice(&gerber, count);

  let reference =
    compose(&slice, shipped()).expect("the slice composes at the one-micrometre reference");
  let measured = compose(&slice, floor()).unwrap_or_else(|refusal| {
    panic!("the floor must compose what the one-micrometre reference composes: {refusal}")
  });

  assert!(
    !measured.boundaries.is_empty(),
    "the composed image carries the slice's material"
  );
  assert_eq!(
    measured.boundaries.len(),
    reference.boundaries.len(),
    "the floor composes the same number of boundaries as the one-micrometre reference"
  );
  let (measured_area, reference_area) = (area(&measured), area(&reference));
  assert!(
    (measured_area - reference_area).abs() <= AREA_TOLERANCE_MM2,
    "the floor may not move the layer's material: {measured_area} against {reference_area}"
  );
  measured
}

#[test]
fn the_shipped_tolerance_composes_the_slice_of_the_layer() {
  let gerber = cam_gerber::parse(&corpus("kicad-2l-simple/top.gbr")).expect("the layer parses");
  let slice = slice(&gerber, TOP_SLICE);

  let region = compose(&slice, shipped()).expect("the slice composes at the shipped tolerance");

  assert!(
    !region.boundaries.is_empty(),
    "the composed image carries the slice's material"
  );
}

#[test]
fn the_floor_composes_the_slice_of_the_layer() {
  // Task 118 L5: at `uniform(0.01)` this refused with `command 313: polarity could not be applied: edit
  // refused: the arrangement revisits a piece, so its pieces cannot be chained closed`, in 3.91 s. The
  // crossing the sliver guard vetoed sits 25.106 µm from a piece end; 3 * epsilon was 30 µm.
  the_floor_composes_what_the_shipped_tolerance_composes("kicad-2l-simple/top.gbr", TOP_SLICE);
}

#[test]
fn the_floor_composes_the_layer_once_the_bands_are_decoupled() {
  // The case that survived decoupling the band, the cut guard and the probes: `command 199: …
  // revisits a piece …`, with two degree-1 ends 4.622764 µm apart. The repair's census and its window
  // were the residual; they are the resolution and the comparison tolerance now.
  the_floor_composes_what_the_shipped_tolerance_composes(
    "kicad-2l-simple/silk-top.gbr",
    SILK_TOP_SLICE,
  );
}

#[test]
fn the_shipped_tolerance_composes_the_tail_of_bottom() {
  // `bottom.gbr` at `uniform(1e-6)`, before the rewrite guard compared the repair's target with the end
  // exactly: `command 221: polarity could not be applied: edit refused: the arrangement revisits a
  // piece, so its pieces cannot be chained closed`, in 6.3 s. The two degree-1 ends are 1.414213559 µm
  // apart; the guard asked "is this end already at the midpoint" at the 1 µm welding band, so the
  // repair it had just found was vetoed by its own window.
  let gerber = cam_gerber::parse(&corpus("kicad-2l-simple/bottom.gbr")).expect("the layer parses");
  let window = tail(&gerber, BOTTOM_SETUP, BOTTOM_TAIL.0, BOTTOM_TAIL.1);

  let region = compose(&window, shipped()).expect("the shipped tolerance composes the tail");

  assert!(
    !region.boundaries.is_empty(),
    "the composed image carries the window's material"
  );
  assert_eq!(
    region.boundaries.len(),
    86,
    "the tail is 86 boundaries of the layer's copper"
  );
}
