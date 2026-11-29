//! The arrangement will not chain a corpus layer's pieces closed at the tolerance floor.
//!
//! `edit refused: the arrangement revisits a piece, so its pieces cannot be chained closed` is the
//! message `top` and `bottom` of `kicad-2l-simple` answer with at a comparison tolerance of one
//! hundredth of a millimetre — and, once the coincidence band and the probes are decoupled from that
//! tolerance, the message `silk-top` and `silk-bottom` answer with as well. At the tolerance the app
//! ships, the same layers compose. Task
//! [118](../../../../../odd/tasks/118-arrangement-closure.md) S2(a) asks for that refusal reproduced on
//! corpus geometry, fast enough to iterate on; this file is that reproduction, and the two `#[ignore]`d
//! tests are the evidence its diagnosis rests on.
//!
//! # What is composed
//!
//! A slice of a real layer, not a fixture built to fail: `kicad-2l-simple/top.gbr` truncated to its
//! first 314 commands. Command 313 is the stroke whose union into the accumulated image refuses, and
//! the reader stops at the first refusal, so the remaining 4607 commands of the layer are never reached and the other five
//! layers of the folder are separate readers. That is the whole of what was dropped, and the only
//! thing it changes is how much of the layer is measured.
//!
//! The slice matters for the run time and not for the answer: the whole layer refuses with the same
//! message at the same command, and the folder import — which re-reads every layer and re-measures
//! every probe — was measured at 119 s for the same refusal (`odd/tasks/119-board-import-performance.md`).
//! These three tests together run in the seconds it takes to press the button.
//!
//! # What the tests say
//!
//! * `the_shipped_tolerance_composes_the_slice_of_the_layer` — green: at the shipped tolerance the
//!   slice composes into one region and nothing is skipped. This is the PRESERVE companion: the
//!   geometry is well formed, and the refusal belongs to the tolerance and not to the file.
//! * `the_floor_composes_the_slice_of_the_layer` — red, ignored: at `uniform(0.01)` the same slice is
//!   refused with the message above. This is S2(a) reproduced, and task 118 T2's RED.
//! * `the_floor_composes_the_layer_once_the_bands_are_decoupled` — red, ignored: the same refusal on
//!   `silk-top.gbr` after the bands and probes are scaled from `TolerancePolicy::resolution` instead of
//!   `epsilon` (the decoupling task 117 measured and `wip/117-floor` holds). It is here so that the
//!   fix's RED does not turn green as a side effect of the decoupling: the mechanism that survives it
//!   is named in the test's own reason, with the coordinates measured.

use std::path::Path;

use cam_geom::region::Region;
use cam_geom::TolerancePolicy;

/// The first command of `top.gbr` after the one whose union refuses, counted from zero.
const TOP_SLICE: usize = 314;

/// The first command of `silk-top.gbr` after the one whose union refuses once the bands are decoupled.
const SILK_TOP_SLICE: usize = 342;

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

/// The shipped tolerance: one micrometre of comparison, the same micrometre of resolution.
fn shipped() -> TolerancePolicy {
  TolerancePolicy::uniform(1.0e-6)
}

/// The floor the owner set: one hundredth of a millimetre, ten micrometres of comparison.
fn floor() -> TolerancePolicy {
  TolerancePolicy::uniform(0.01)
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

#[ignore = "RED for task 118 T2 (S2 a): at uniform(0.01) the arrangement leaves two piece ends \
            25.106 um apart and cannot chain them, so the slice is refused. Observed on 2026-11-29: \
            `line 0: command 313: polarity could not be applied: edit refused: the arrangement \
            revisits a piece, so its pieces cannot be chained closed`, 3.91 s. The named rule is \
            `interior_fraction`'s sliver guard (boolean.rs:534-539), which refuses to make a crossing \
            a vertex when it lands within 3 * epsilon of a piece end; see the coordinates in \
            odd/tasks/118-arrangement-closure.md."]
#[test]
fn the_floor_composes_the_slice_of_the_layer() {
  let gerber = cam_gerber::parse(&corpus("kicad-2l-simple/top.gbr")).expect("the layer parses");
  let slice = slice(&gerber, TOP_SLICE);

  let region = compose(&slice, floor()).unwrap_or_else(|refusal| {
    panic!("the floor must compose what the shipped tolerance composes: {refusal}")
  });

  assert!(
    !region.boundaries.is_empty(),
    "the composed image carries the slice's material"
  );
}

#[ignore = "RED for task 118 T2 (S2 a) and the case that survives the decoupling: with the \
            coincidence band, the cut guard and the probes scaled from `resolution` instead of \
            `epsilon` (task 117's decoupling, `wip/117-floor`), this slice still refuses at \
            uniform(0.01) — observed `line 0: command 199: ... revisits a piece ...`, 3.26 s — and \
            composes at uniform(1e-6) (21 boundaries, 0 skipped, 0.95 s). The residual decision is \
            the retry repair's degree census and its rewrite guards (boolean.rs:2306-2319), which \
            measure with `epsilon` while `assemble` welds at `resolution`: at the floor a 4.62 um \
            gap reads as one degree-2 vertex and the repair that would close it declines to run. \
            Moving those three comparisons to the resolution composes this slice at the floor \
            (21 boundaries, 0 skipped, 1.26 s)."]
#[test]
fn the_floor_composes_the_layer_once_the_bands_are_decoupled() {
  let gerber =
    cam_gerber::parse(&corpus("kicad-2l-simple/silk-top.gbr")).expect("the layer parses");
  let slice = slice(&gerber, SILK_TOP_SLICE);

  let region = compose(&slice, floor()).unwrap_or_else(|refusal| {
    panic!("the floor must compose what the shipped tolerance composes: {refusal}")
  });

  assert!(
    !region.boundaries.is_empty(),
    "the composed image carries the slice's material"
  );
}
