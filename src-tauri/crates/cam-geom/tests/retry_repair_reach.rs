//! Task 141 T4: the arrangement's own repair reaches the layers it was written for.
//!
//! `G-IMP-03` asked for `kicad-4l-pours/top` and `kicad-large-pours/bottom` to stop being `refused`, and
//! `G-IMP-04` for sixteen corpus artefacts to become `parsed`. Both were blocked at the same place and
//! by the same thing, and it is not a tolerance: it is a **bound the retry repair was never allowed to
//! cross**.
//!
//! # What the refusal actually was, measured
//!
//! Every one of the sixteen refusals is a refusal at **image composition**, not at `parse` — `parse`
//! succeeds on all sixteen, which is why the roadmap's 8/6/2 split (eight in the reader by `%AM` macros,
//! six composing, two arcs) does not describe them. Fourteen refuse inside the boolean batch with «the
//! arrangement revisits a piece, so its pieces cannot be chained closed» and two with «the arrangement is
//! finer than the tolerance can resolve».
//!
//! The fourteen are one mechanism. Each of their failing arrangements carries **odd-degree junctions** —
//! in practice a handful to a few hundred *dangling ends* (`d1` below), plus, in four layers, a few
//! degree-3 vertices — which is the signature of a piece having been dropped where its continuation was
//! kept. The kernel has a repair for exactly that (`combine_with_indexed`, task 063): it drops
//! far-flip boundary pieces, then pairs the closest degree-1 ends and re-assembles. It was gated by
//!
//! ```text
//! const RETRY_REPAIR_MAX_SEGMENTS: usize = 6000;
//! if detect_near_misses && segments.len() <= RETRY_REPAIR_MAX_SEGMENTS { … }
//! ```
//!
//! and that gate is a **piece count**, so it refuses the repair to precisely the arrangements whose
//! census is small and whose size is not:
//!
//! | layer | failing arrangement | census |
//! | --- | --- | --- |
//! | `kicad-large-pours/bottom` | 9,732 pieces | `d1=32 d3=0` |
//! | `kicad-4l-pours/inner1` | 18,625 pieces | `d1=580`, later `1,624` |
//! | `kicad-4l-pours/top` | 12,449 pieces | `d1=130` |
//! | `substitute-eagle/top` | 4,658 pieces | `d1=18` |
//!
//! Thirty-two dangling ends among 9,732 pieces is not a broken arrangement; it is a good one with sixteen
//! gaps 1 to 3 nm wide, and the repair pairs them and composes the layer. The pathology the gate's
//! comment describes — «10k+ segments, 1k+ degree-1 leaves … can stall for minutes» — is the **number of
//! dangling ends**, which is also what the repair's cost grows with (`d1²` pairwise distances) and which
//! the very next constant already bounds. So the piece count is gone and the degree-1 bound stands alone,
//! raised from 256 to 4,096 because the corpus' largest census is 1,624 and 256 was below six of its
//! layers.
//!
//! No band, floor, probe distance or refusal was widened or removed. `COINCIDENCE_BAND`,
//! `numerical_band`, `PROBE_STEP`, `PROBE_FLOOR`, `PROBE_TRIES`, `SLIVER_GUARD` and `JOIN_LIMIT` are
//! untouched, and an arrangement the repair cannot close still refuses with the same message it always
//! did — six layers of the corpus still do, and they are listed in the task's report.
//!
//! # What is measured here
//!
//! The two layers `G-IMP-03` names, composed through the reader at the policy the app ships, against the
//! numbers FlatCAM-Plus 1.3.6 measures for the same files (`fixtures/baseline/kicad-4l-pours.json` and
//! `…/kicad-large-pours.json`, the `artefacts.<role>` entries). `G-IMP-04`'s other eight layers are
//! measured by `scripts/parity/run.sh --update`, which is the harness that owns the whole corpus; a unit
//! test cannot bound a process, and pinning eight more multi-second compositions here would buy nothing
//! the harness does not already answer.
//!
//! Those eight are compared against FlatCAM here as well, and **two of them are not parity**:
//! `kicad-4l-pours/silk-bottom` and `substitute-eagle/top` sit at 3.40e-03 and 1.58e-03 relative, outside
//! the 1e-3 criterion, and [`RECORDED_DIVERGENCES`] names them for what they are. They are recorded,
//! never exempted — the harness reports them on every run and its tolerance override stays empty — so a
//! reader of this file meets the gap as a named divergence instead of reading a known difference as an
//! accepted comparison.
//!
//! [`the_layer_that_already_relied_on_the_repair_composes_to_the_same_image`] is the PRESERVE half: the
//! repair is on the path of every arrangement that is refused and retried, `kicad-2l-simple/top` among
//! them, and its image must not move by a single vertex.

use std::path::Path;
use std::time::Instant;

use cam_geom::region::Region;
use cam_geom::TolerancePolicy;

/// A corpus layer, as the reader emits it into the text the parser consumes.
fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The policy the app imports at: `TolerancePolicy::standard()`, which is what
/// `scripts/parity/measure` evaluates the image with, so these numbers and the goldens' are one policy.
fn shipped() -> TolerancePolicy {
  TolerancePolicy::standard()
}

/// One layer composed into its image, at the shipped policy.
///
/// Nothing is asserted about the constructs the reader skipped on the way: it reports a stroke it cannot
/// sweep or assemble and carries on, the harness counts the image and never the skips, and a skip that
/// removed material would move the pinned area below.
fn compose(layer: &str) -> Region {
  let gerber = cam_gerber::parse(&corpus(layer)).expect("the layer parses");
  gerber
    .image(shipped())
    .unwrap_or_else(|refusal| panic!("{layer} must compose at the shipped policy: {refusal}"))
}

/// The sum of the absolute area of every boundary, which is the harness' `contour_area_mm2`.
fn area(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum()
}

/// What a layer composes to, and what FlatCAM-Plus 1.3.6 measures for the same file.
///
/// The last field is FlatCAM's area, transcribed from `fixtures/baseline/<board>.json`
/// (`artefacts.<role>.contour_area_mm2`) with the same provenance `bottom_refusal_windows.rs` gives its
/// pinned areas. Both sides must agree to `G-IMP-03`'s 1e-3 relative.
struct Pinned {
  layer: &'static str,
  boundaries: usize,
  area_mm2: f64,
  flatcam_area_mm2: f64,
}

/// The two layers `G-IMP-03` names, at the numbers measured after the fix.
///
/// `kicad-large-pours/bottom` is the case the bound was hiding: 9,732 pieces, `d1=32`, refused at command
/// 11654 for as long as this harness has existed. Its ring count agrees with FlatCAM **exactly**, 266.
///
/// `kicad-4l-pours/top` is the same class one board over, and it is the layer `odd/tasks/141` L3 first
/// mis-attributed to the reader: its `FreePoly0` macro rotates by 180°, which O4 taught the reader to
/// accept, and the layer still refused — at command 20150, in the boolean batch, with «the arrangement
/// revisits a piece». 531 boundaries against FlatCAM's 533: the two-ring difference is the whole
/// divergence left on that layer, and the area is inside 6.2e-05 relative, which is what the criterion
/// asks for.
const SIX: [Pinned; 2] = [
  Pinned {
    layer: "kicad-4l-pours/top.gbr",
    boundaries: 531,
    area_mm2: 6_470.529_994_947_838_5,
    flatcam_area_mm2: 6_470.929_535_887_504,
  },
  Pinned {
    layer: "kicad-large-pours/bottom.gbr",
    boundaries: 266,
    area_mm2: 20_631.679_356_049_164,
    flatcam_area_mm2: 20_631.980_134_422_396,
  },
];

/// The relative tolerance `G-IMP-03` states, and the one `scripts/parity/compare-flatcam.py` uses.
const RELATIVE: f64 = 1.0e-3;

#[test]
fn the_two_boards_of_g_imp_03_stop_being_refused_and_are_within_flatcams_area() {
  for pinned in SIX {
    let started = Instant::now();
    let image = compose(pinned.layer);
    let elapsed = started.elapsed();

    assert_eq!(
      image.boundaries.len(),
      pinned.boundaries,
      "{} composes the boundaries it was measured at",
      pinned.layer
    );
    let measured = area(&image);
    assert!(
      (measured - pinned.area_mm2).abs() <= 1.0e-9 * pinned.area_mm2.abs(),
      "{} composes the area it was measured at: {measured} against {}",
      pinned.layer,
      pinned.area_mm2
    );
    // The criterion itself: the layer is no longer refused, and its area is FlatCAM's to 1e-3.
    let relative = (measured - pinned.flatcam_area_mm2).abs() / pinned.flatcam_area_mm2.abs();
    assert!(
      relative <= RELATIVE,
      "{} must be within {RELATIVE} of FlatCAM's {} mm²: measured {measured} mm², relative {relative:e}",
      pinned.layer,
      pinned.flatcam_area_mm2
    );
    // The bound that used to refuse these layers is a bound on work, not patience: both answer in
    // seconds at the policy the app ships. Printed rather than asserted — the image is the claim, and a
    // wall clock inside the test process measures the machine as much as the arrangement.
    println!("{} composed in {elapsed:?}", pinned.layer);
  }
}

/// `G-IMP-04`'s other eight: the layers the same bound refused and the same repair composes.
///
/// They are here as one test with the numbers the harness measured, so a regression that re-refuses one
/// of them names the layer instead of reporting a corpus diff somewhere else. Each entry is the layer,
/// its boundaries and its area as `scripts/parity/run.sh` measures them, plus FlatCAM's area for the
/// same file transcribed from `fixtures/baseline/<board>.json` — the same provenance and the same
/// fields as [`SIX`] above. The goldens still pin `refused` until the tramo's single re-pin pass, which
/// is why this list and not the goldens is the alarm.
const REPAIRED_BY_THE_SAME_BOUND: [Pinned; 8] = [
  Pinned {
    layer: "kicad-4l-pours/bottom.gbr",
    boundaries: 293,
    area_mm2: 9_479.544_281_421_091,
    flatcam_area_mm2: 9_479.882_282_396_103,
  },
  Pinned {
    layer: "kicad-4l-pours/inner1.gbr",
    boundaries: 840,
    area_mm2: 9_434.582_522_625_891,
    flatcam_area_mm2: 9_434.552_647_327_595,
  },
  Pinned {
    layer: "kicad-4l-pours/inner2.gbr",
    boundaries: 838,
    area_mm2: 9_435.119_947_483_001,
    flatcam_area_mm2: 9_435.090_185_948_876,
  },
  Pinned {
    layer: "kicad-4l-pours/silk-bottom.gbr",
    boundaries: 924,
    area_mm2: 2_077.526_885_919_602_6,
    flatcam_area_mm2: 2_070.460_233_736_454_5,
  },
  Pinned {
    layer: "substitute-eagle/top.gbr",
    boundaries: 196,
    area_mm2: 5_700.268_160_709_796,
    flatcam_area_mm2: 5_691.245_226_833_736,
  },
  Pinned {
    layer: "substitute-eagle/bottom.gbr",
    boundaries: 312,
    area_mm2: 4_711.777_251_029_048,
    flatcam_area_mm2: 4_711.983_902_130_437,
  },
  Pinned {
    layer: "substitute-eagle/inner1.gbr",
    boundaries: 401,
    area_mm2: 2_874.719_679_383_227,
    flatcam_area_mm2: 2_875.064_785_391_877_5,
  },
  Pinned {
    layer: "substitute-eagle/inner2.gbr",
    boundaries: 297,
    area_mm2: 6_543.101_225_989_023,
    flatcam_area_mm2: 6_543.262_680_212_519,
  },
];

/// The two of the eight that the comparison records as divergent, named here so no reader can mistake
/// a known gap for a passing comparison.
///
/// `scripts/parity/compare-flatcam.py` gives the numbers and their provenance: `kicad-4l-pours/silk-bottom`
/// reads 2,077.5269 against FlatCAM's 2,070.4602 (**3.40e-03** relative) and `substitute-eagle/top`
/// reads 5,700.2682 against 5,691.2452 (**1.58e-03**). Both are outside [`RELATIVE`], neither is
/// exempted in the harness (its override is keyed by role, so an entry for `silk-bottom` would cover six
/// other boards' silk-bottom layers), and which side is right about the two is a geometry question with
/// an owner. Until that is answered this list is the record, and the test below holds it to that: the
/// set of these eight outside [`RELATIVE`] must be exactly these two and nobody else. Neither number is
/// a tolerance and neither is widened.
const RECORDED_DIVERGENCES: [&str; 2] =
  ["kicad-4l-pours/silk-bottom.gbr", "substitute-eagle/top.gbr"];

#[test]
fn the_eight_layers_the_same_bound_refused_compose_to_what_was_measured() {
  let mut divergent: Vec<(&'static str, f64)> = Vec::new();
  for pinned in REPAIRED_BY_THE_SAME_BOUND {
    let started = Instant::now();
    let image = compose(pinned.layer);
    let elapsed = started.elapsed();

    assert_eq!(
      image.boundaries.len(),
      pinned.boundaries,
      "{} composes the boundaries it was measured at",
      pinned.layer
    );
    let measured = area(&image);
    assert!(
      (measured - pinned.area_mm2).abs() <= 1.0e-9 * pinned.area_mm2.abs(),
      "{} composes the area it was measured at: {measured} against {}",
      pinned.layer,
      pinned.area_mm2
    );
    // `G-IMP-03`'s criterion, on the eight: inside `RELATIVE` of FlatCAM, or one of the recorded
    // divergences below. The layer's cost is printed, not asserted — a slower machine does not compose
    // a different image, and a limit picked here would fail for no reason.
    let relative = (measured - pinned.flatcam_area_mm2).abs() / pinned.flatcam_area_mm2.abs();
    if relative > RELATIVE {
      divergent.push((pinned.layer, relative));
    }
    println!(
      "{} composed in {elapsed:?}; {relative:e} from FlatCAM",
      pinned.layer
    );
  }

  // Those two are recorded divergences and not accepted parity, and this is what says so in code: a
  // layer outside the criterion that is not on the list fails the test, so a new gap cannot hide behind
  // a clear one; a listed layer that is no longer outside fails too, so a divergence that closed cannot
  // stay recorded as open.
  assert_eq!(
    divergent.len(),
    RECORDED_DIVERGENCES.len(),
    "outside {RELATIVE} of FlatCAM: {divergent:?}, and the recorded divergences are \
     {RECORDED_DIVERGENCES:?}"
  );
  for (layer, relative) in &divergent {
    assert!(
      RECORDED_DIVERGENCES.contains(layer),
      "{layer} is {relative:e} from FlatCAM, outside {RELATIVE}, and is not a recorded divergence"
    );
  }
}

/// The PRESERVE half: a layer whose repair already ran before this task composes to the same image.
///
/// `kicad-2l-simple/top` is refused at the floor, retried with near-miss detection and repaired on the
/// same path this task changed — its census is `d1=110` over a few thousand pieces, so it ran under the
/// old bound and runs under the new one unchanged. Its pinned numbers are the ones
/// `fixtures/corpus/kicad-2l-simple/parity.json` records for the golden, and they are the same before and
/// after: `folded=79` is the repair's own counter of the boundary pieces it contracted.
#[test]
fn the_layer_that_already_relied_on_the_repair_composes_to_the_same_image() {
  let image = compose("kicad-2l-simple/top.gbr");
  assert_eq!(image.boundaries.len(), 35, "35 boundaries, as pinned");
  let measured = area(&image);
  assert!(
    (measured - 482.196_871_963_207_46).abs() <= 1.0e-9 * 482.196_871_963_207_46,
    "482.19687196320746 mm², as pinned: measured {measured}"
  );
}
