//! Task 119 T2: what the two copper layers of `kicad-2l-simple` cost to compose, at the policy the app
//! imports at.
//!
//! Task 119 L6 attributed `top.gbr`'s composition time and found that **4 combines out of 4,244 — 0.09 %
//! of the calls — were 36 % of it**: the near-miss retry scanned every sibling segment for every
//! segment. T2 replaced that scan with a query against the index the kernel already builds, and these
//! two tests are the instrument that measured it, layer by layer, before and after.
//!
//! They are `#[ignore]`d because each composes a whole copper layer — 18 s and 23 s in release before
//! T2, 13 s and 15 s after — which does not belong in a suite that runs on every change. Task 119 T3
//! wired them as the `perf` regression gate instead of writing a second instrument:
//! `scripts/perf-board-compose.sh` (`just perf`, and the dispatch-only `perf` job in
//! `.github/workflows/ci.yml`) runs both and fails when a layer composes past
//! `baseline × ALLOWED_FACTOR`, with the baseline pinned in this file. Run one at a time:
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

/// What each copper layer cost to compose in **release** on 2026-11-29, the run that closed task 119
/// T2 (`cargo test --release`, `TolerancePolicy::uniform(0.01)`): 13.15 s for `top`, 14.96 s for
/// `bottom`, measured at the app path, so 32.30 s for the whole eight-layer board (L8). Earlier runs
/// of this instrument came out 13.14–13.55 s and 15.16–15.43 s, which is the band the pin sits in.
/// The ratio below is stated against these two numbers and nothing else.
const TOP_COMPOSE_BASELINE: f64 = 13.15;
const BOTTOM_COMPOSE_BASELINE: f64 = 14.96;

/// What a layer may cost before this gate fails: **1.25×** the baseline above — 16.44 s for `top`,
/// 18.70 s for `bottom`.
///
/// S5 proposed 2×, adjustable if the measurement shows more noise. It shows less, and 2× sits on the
/// wrong side of the thing this gate exists to catch, so the factor is tighter and this is the whole
/// of the argument:
///
/// - **The band, measured.** Five release runs of `top` on 2026-11-29 ranged 12.64–14.01 s, and the
///   release runs taken while this gate was written spread `top` 12.86–14.70 s and `bottom` 14.81–
///   17.15 s. Two things are in there: run-to-run jitter of about ±5 %, and a machine-state drift of
///   ~16 % on `bottom` across one session of ten heavy runs, the later ones on a hot CPU. The widest
///   run measured is therefore 14.6 % over its pin (17.15 s of `bottom` against 14.96 s).
/// - **What it must catch, measured.** Undoing T2 means putting the unindexed near-miss scan back,
///   which measured 18.0 s for `top` and 23.2 s for `bottom` in release (L7) — 1.37× and 1.55× of
///   these pins. A 2× ceiling (26.3 s / 29.9 s) lets the entire undoing of this task through, so it
///   would pin the shape of the fix without pinning the fix. 1.25 fails on it.
/// - **Why 1.25 and not 1.2 or 1.4.** The two constraints squeeze from both sides: the ceiling has to
///   clear the widest run measured on this host (1.15× the pin) and sit under the cheapest undo
///   measured (1.37× the pin). 1.25 is the middle of that window — 8 % above the widest run, and the
///   `top` undo lands 9.5 % past it — so it is as tight as a single wall-clock run can be while still
///   being the factor that fails on the regression this task removed. Loosening it moves the ceiling
///   off the undo before it moves it off the noise.
/// - **What it costs, said plainly.** A run 8 % slower than the widest measured reds out with no code
///   change. That is the width of this window, not an oversight. Two things keep it from being a
///   gate that reds for nothing: the baseline was measured on a rested machine and a dispatch run
///   starts on one, and the job prints its host. A uniform shift on another CPU class is an honest
///   red, resolved by measuring on the reference host or re-pinning the baseline there — never by
///   widening the factor, which would put it back above the undo.
///
/// What it does **not** claim: `top` alone, at 1.37×, clears 1.25 by 9.5 % — about the width of the
/// observed band, so a `top`-only regression is caught most of the time and not every time. `bottom`
/// (1.55×, 23.2 s against 18.70 s) and any coarser regression are outside the band by enough to
/// fail. Correctness has its own pins: `param_inside`'s phantom intersections are caught by the
/// signatures above, not here.
const ALLOWED_FACTOR: f64 = 1.25;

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

/// The ceiling task 119 S5 asks for: fail when a layer costs more than the declared factor over its
/// pinned release time. The budget is printed on the way through so the log of a passing run says
/// what the run was measured against, not only the log of a failing one.
fn assert_within_gate(layer: &str, seconds: f64, baseline: f64) {
  let ceiling = baseline * ALLOWED_FACTOR;
  eprintln!(
    "{layer}: {seconds:.2} s against a {ceiling:.2} s ceiling ({baseline:.2} s pinned in release on \
     2026-11-29 x {ALLOWED_FACTOR})"
  );
  assert!(
    seconds < ceiling,
    "{layer} composes in {seconds:.2} s, past the {ceiling:.2} s ceiling: {baseline:.2} s measured in \
     release on 2026-11-29 x {ALLOWED_FACTOR}, the factor task 119 S5 allows (the constants above say \
     why 1.25 and not 2)"
  );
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
  assert_within_gate("top", seconds, TOP_COMPOSE_BASELINE);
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
  assert_within_gate("bottom", seconds, BOTTOM_COMPOSE_BASELINE);
}
