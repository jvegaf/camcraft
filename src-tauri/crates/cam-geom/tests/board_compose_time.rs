//! Task 119 T2: what the two copper layers of `kicad-2l-simple` cost to compose, at the policy the app
//! imports at.
//!
//! Task 119 L6 attributed `top.gbr`'s composition time and found that **4 combines out of 4,244 — 0.09 %
//! of the calls — were 36 % of it**: the near-miss retry scanned every sibling segment for every
//! segment. T2 replaced that scan with a query against the index the kernel already builds, and these
//! two tests are the instrument that measured it, layer by layer, before and after.
//!
//! They are `#[ignore]`d because each composes a whole copper layer — 18 s and 23 s in release before
//! T2 — which does not belong in a suite that runs on every change; task 119 T3 owns the regression
//! gate with a committed baseline. Run one at a time:
//!
//! ```text
//! cargo test -p cam-geom --release --test board_compose_time -- --ignored --nocapture top_layer
//! cargo test -p cam-geom --release --test board_compose_time -- --ignored --nocapture bottom_layer
//! ```
//!
//! The numbers, `cargo test --release`, `TolerancePolicy::uniform(0.01)` (the app's
//! `ImportOptions::default()`), on this host:
//!
//! | layer | compose, linear scan → indexed query | retries | the retries' cut phase |
//! | --- | --- | --- | --- |
//! | `top` | 17.95–18.26 s → 13.14–13.55 s | 4 → 3 | 5.34 s → 0.040 s |
//! | `bottom` | 22.93–23.47 s → 15.16–15.43 s | 7 → 7 | 8.88 s → 0.052 s |
//!
//! # Two changes, and which one moved what
//!
//! T2 changed two things, and the numbers above separate them:
//!
//! 1. **The near-miss scan is indexed.** `combine_with_indexed` asked the index for candidates at the
//!    window [`cam_geom::boolean`]'s near-miss rule can reach, instead of walking every sibling for
//!    every segment. The retry count is unchanged by it (4 for `top`, 7 for `bottom`) and so is the
//!    result: with the defect below fixed, the linear scan and the indexed query return the same
//!    candidate set on both layers — measured, not assumed. Every contributing candidate the linear
//!    scan found (550 pairs on `top`, 1302 on `bottom`, across the retries) was returned by the index,
//!    the piece count of every retry matched, and the composed images came out with the same
//!    boundaries, vertices, area and vertex checksum in either mode.
//! 2. **`intersect::param_inside` compares a parameter to a parameter.** It used to compare a distance
//!    in millimetres against `numerical_band / length`, a fraction, so the *shorter* the segment the
//!    more of its own extension it was allowed to cover — at the shipped policy a 2 µm segment was read
//!    as spanning `0.45` mm, and a 0.25 mm cap circle 0.41 mm away came back as crossing it. The
//!    unbounded sibling scan was the only caller that could reach such a *far* pair, which is how the
//!    defect surfaced; it also manufactured nearer ones, because the same slack let a nanometre-scale
//!    segment be crossed anywhere in the `0.01` mm its own crossing window reaches past its ends. It
//!    is a defect whether or not a spatial query can reach it, and the crossing path could. Fixing it
//!    removes four vertices from `top` (`5036 → 5032`), eighteen from `bottom` (`5480 → 5462`) and one
//!    retry from `top` (`4 → 3`): the arrangement no longer has cuts where nothing crosses, so one
//!    combine that used to be unchainable now chains on its first attempt.
//!
//! What did **not** move: every boundary count (`109`, `152`), every skipped-construct count (`82`,
//! `99`), and the parity corpus — `git diff -- fixtures/` is empty, `top` and `bottom` are pinned there
//! as `skipped`, and the four layers the parity golden does measure are untouched at both tolerances.
//! The material area moved by `6.7e-9` mm² on `top` (`1.4e-11` relative) and `6.8e-13` mm² on `bottom`
//! (`7.6e-16` relative): below the harness' own `1e-9` relative pin, and the signature below is what
//! says the vertices themselves are the ones this code produces.

use std::path::Path;
use std::time::Instant;

use cam_geom::TolerancePolicy;

/// What `top.gbr` composes to at `uniform(0.01)`: boundaries, constructs skipped, the sum of the
/// absolute contour areas, and a checksum over every vertex.
///
/// The area and the checksum are the whole of the "same results" claim for this layer, because the
/// parity golden pins `top` as `skipped` and measures nothing about it: boundaries and skips would not
/// notice a vertex that moved, and the checksum would.
const TOP_BOUNDARIES: usize = 109;
const TOP_SKIPPED: usize = 82;
const TOP_AREA: f64 = 477.738_490_824_570_420;
const TOP_SIGNATURE: u64 = 0x5ca9_b981_d7eb_6c68;

/// The same four numbers for `bottom.gbr`, which the parity golden also pins as `skipped`.
const BOTTOM_BOUNDARIES: usize = 152;
const BOTTOM_SKIPPED: usize = 99;
const BOTTOM_AREA: f64 = 896.192_640_179_231_603;
const BOTTOM_SIGNATURE: u64 = 0xe575_5043_7495_44a7;

/// The policy `cam_import::folder` applies: `TolerancePolicy::uniform(DEFAULT_TOLERANCE)`, and
/// `DEFAULT_TOLERANCE` is the kernel's floor.
fn shipped() -> TolerancePolicy {
  TolerancePolicy::uniform(cam_geom::DEFAULT_CHORD)
}

/// A corpus layer, as text, the way the reader is handed it.
fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every vertex of the image, folded into one number: two compositions agree here only if they agree
/// at every coordinate to the bit. FNV-1a over the vertex bits, so it needs no dependency.
fn signature(region: &cam_geom::region::Region) -> u64 {
  let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
  let mut fold = |value: u64| {
    for byte in value.to_le_bytes() {
      hash ^= u64::from(byte);
      hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
  };
  for boundary in &region.boundaries {
    fold(boundary.vertices().len() as u64);
    for vertex in boundary.vertices() {
      fold((vertex.point.x + 0.0).to_bits());
      fold((vertex.point.y + 0.0).to_bits());
      fold((vertex.bulge + 0.0).to_bits());
    }
  }
  hash
}

/// Compose one layer at the shipped policy, print what it cost, and answer what it came to.
fn compose(layer: &str) -> (usize, usize, f64, u64, f64) {
  let text = corpus(&format!("kicad-2l-simple/{layer}.gbr"));
  let gerber = cam_gerber::parse(&text).expect("the layer parses");

  let started = Instant::now();
  let (region, skipped) = gerber
    .image_reporting(shipped())
    .unwrap_or_else(|refusal| panic!("{layer} composes at the shipped policy: {refusal}"));
  let seconds = started.elapsed().as_secs_f64();

  let area: f64 = region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum();
  let signature = signature(&region);
  let vertices: usize = region
    .boundaries
    .iter()
    .map(|boundary| boundary.vertices().len())
    .sum();
  eprintln!(
    "{layer}: compose {seconds:.2} s, {} boundaries, {vertices} vertices, {} constructs skipped, \
     {area:.15} mm2, signature {signature:#018x}",
    region.boundaries.len(),
    skipped.len()
  );
  (
    region.boundaries.len(),
    skipped.len(),
    area,
    signature,
    seconds,
  )
}

#[test]
#[ignore = "composes a whole copper layer (~14 s in release); run with --release, one layer at a time"]
fn top_layer_composes_within_the_bound() {
  let (boundaries, skipped, area, signature, seconds) = compose("top");
  assert_eq!(
    (boundaries, skipped),
    (TOP_BOUNDARIES, TOP_SKIPPED),
    "top composes to the same pieces it composed to before the near-miss scan was indexed"
  );
  assert!(
    (area - TOP_AREA).abs() <= 1.0e-9,
    "top covers the copper it covered: {area} against {TOP_AREA}"
  );
  assert_eq!(
    signature, TOP_SIGNATURE,
    "top composes to the same vertices, to the bit, as before the near-miss scan was indexed"
  );
  assert!(
    seconds < 60.0,
    "top composes in tens of seconds, not minutes: {seconds:.2} s"
  );
}

#[test]
#[ignore = "composes a whole copper layer (~20 s in release); run with --release, one layer at a time"]
fn bottom_layer_composes_within_the_bound() {
  let (boundaries, skipped, area, signature, seconds) = compose("bottom");
  assert_eq!(
    (boundaries, skipped),
    (BOTTOM_BOUNDARIES, BOTTOM_SKIPPED),
    "bottom composes to the same pieces it composed to before the near-miss scan was indexed"
  );
  assert!(
    (area - BOTTOM_AREA).abs() <= 1.0e-9,
    "bottom covers the copper it covered: {area} against {BOTTOM_AREA}"
  );
  assert_eq!(
    signature, BOTTOM_SIGNATURE,
    "bottom composes to the same vertices, to the bit, as before the near-miss scan was indexed"
  );
  assert!(
    seconds < 60.0,
    "bottom composes in tens of seconds, not minutes: {seconds:.2} s"
  );
}
