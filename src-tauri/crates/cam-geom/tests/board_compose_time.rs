//! Task 119 T2: what the two copper layers of `kicad-2l-simple` cost to compose, at the policy the app
//! imports at.
//!
//! Task 119 L6 attributed `top.gbr`'s composition time and found that **4 combines out of 4,244 — 0.09 %
//! of the calls — were 36 % of it**: the near-miss retry scanned every sibling segment for every
//! segment. T2 replaced that scan with a query against the index the kernel already builds, and these
//! two tests are the instrument that measured it, layer by layer, before and after.
//!
//! They are `#[ignore]`d because each composes a whole copper layer — 18 s and 23 s in release before
//! T2, 13 s and 15 s after it, ~2 s today — which does not belong in a suite that runs on every
//! change. Task 119 T3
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
//! The numbers T2 was measured with, `cargo test --release`, `TolerancePolicy::uniform(0.01)` (the
//! app's `ImportOptions::default()`), on this host:
//!
//! | layer | compose, linear scan → indexed query | retries | the retries' cut phase |
//! | --- | --- | --- | --- |
//! | `top` | 17.95–18.26 s → 13.14–13.55 s | 4 → 3 | 5.34 s → 0.040 s |
//! | `bottom` | 22.93–23.47 s → 15.16–15.43 s | 7 → 7 | 8.88 s → 0.052 s |
//!
//! Those are history: the pins below were re-measured on 2026-12-04, after the arc stroke came back to
//! the reader (task 114), after the index task 122 built (`d4be18f`), and after task 122's arrangement
//! work. Both layers compose in about **2.2 s** and **2.3 s** in release now; the constants below say
//! which run is pinned, why, and what the same moves did to the board.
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
//! What did **not** move under T2: every boundary count (`109`, `152`), every skipped-construct count
//! (`82`, `99`), and the parity corpus — `git diff -- fixtures/` is empty, `top` and `bottom` are
//! pinned there as `skipped`, and the four layers the parity golden does measure are untouched at both
//! tolerances. (The arc stroke of task 114 moved all four counts afterwards; the constants below are
//! the current ones and say by how much.)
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
///
/// Re-pinned on 2026-12-01, and every one of the four moved for geometry, not for policy: the reader
/// strokes the arc a `D01` walks again (task 114), so the 82 constructs it used to skip on `top` are
/// composed now (`TOP_SKIPPED` 82 → 0, `top`'s `boundaries` 109 → 35 and its `vertices` 5032 → 5104),
/// which is a different union of pieces and so a different area and a different checksum.
const TOP_BOUNDARIES: usize = 35;
const TOP_SKIPPED: usize = 0;
const TOP_AREA: f64 = 482.196_871_963_207_457;
const TOP_SIGNATURE: u64 = 0x032b_86df_93ef_ed36;

/// The same four numbers for `bottom.gbr`, which the parity golden also pins as `skipped`, re-pinned
/// the same day for the same reason: `BOTTOM_SKIPPED` 99 → 1 (one construct stays refused by name),
/// `boundaries` 152 → 64 and `vertices` 5462 → 5543.
const BOTTOM_BOUNDARIES: usize = 64;
const BOTTOM_SKIPPED: usize = 1;
const BOTTOM_AREA: f64 = 901.413_463_803_437_935;
const BOTTOM_SIGNATURE: u64 = 0x7e81_120e_7350_162a;

/// What each copper layer costs to compose in **release** on 2026-12-04 (`cargo test --release`,
/// `TolerancePolicy::uniform(0.01)`), three consecutive runs of the gate, one layer at a time:
/// **2.22 / 2.21 / 2.23 s** for `top` and **2.30 / 2.27 / 2.33 s** for `bottom`. The medians —
/// **2.22 s** and **2.30 s** — are the pins. All three runs composed to the same structural figures
/// and the same signatures (`top`: 35 boundaries, 5104 vertices, 0 skipped,
/// 482.196871963207457 mm², `0x032b86df93efed36`; `bottom`: 64 boundaries, 5543 vertices, 1 skipped,
/// 901.413463803437935 mm², `0x7e81120e7350162a`), so what moved between the runs was the clock and
/// not the geometry.
///
/// These replace the **4.60 s** and **4.89 s** pinned on 2026-12-01, whose ceilings were **5.75 s**
/// and **6.11 s**; the ceilings under these pins are **2.78 s** and **2.88 s**. The time fell for the
/// reason the board's ceiling fell with it: task 122's arrangement work (the fallback no longer applies
/// the rest of a rejected batch one construct at a time, so fewer trees are built and the recovered
/// region is reused) and the single-combine index (`d4be18f`: rebuild the snap closure once per
/// combine instead of once per probe, and sweep the boundary once instead of per probe). The same two
/// moves took the board's own ceiling from 17.30 s to 9.51 s;
/// `cam-import/tests/folder.rs` carries that measurement and the per-layer breakdown. The ratio below
/// is stated against these two numbers and nothing else.
const TOP_COMPOSE_BASELINE: f64 = 2.22;
const BOTTOM_COMPOSE_BASELINE: f64 = 2.30;

/// What a layer may cost before this gate fails: **1.25×** the baselines above — **2.78 s** for `top`,
/// **2.88 s** for `bottom`. The factor is **unchanged**: task 119 S5 set it and this re-pin replaced the
/// numbers under it, not the factor. The board's ceiling in `cam-import/tests/folder.rs` applies the
/// same factor to a different quantity — the sum of a folder import's per-layer parse-plus-compose
/// times, 7.61 s × 1.25 = 9.51 s — so only the factor is shared, not the measurement.
///
/// - **The band, measured.** The three release runs behind this pin on 2026-12-04 spanned 2.21–2.23 s
///   on `top` and 2.27–2.33 s on `bottom`, a 1.01× and 1.03× min-to-max spread that is the host's
///   ambient load and not the layers. The widest of each sits 0.5 % and 1.3 % over its pin, so the
///   2.78 s and 2.88 s ceilings clear it by about 23 %; the quietest sit 0.5–1.3 % under the pins.
/// - **What it must catch, measured.** Undoing the near-miss index means putting the unindexed
///   sibling scan back, which measured 18.0 s for `top` and 23.2 s for `bottom` in release (task 119
///   L7) — **8.1×** and **10.1×** of today's pins, where it was 3.9× and 4.7× of the old ones,
///   because this work removed far more time than the old pins already reflected. The stroke pushes
///   that up rather than down: it replaced the 82 / 99 skipped constructs with real segments, and the
///   unindexed retry is quadratic in the segments of a combine. A 2× ceiling (4.44 s / 4.60 s) would
///   fail on that undo too, so the undo alone does not force 1.25; it is left where task 119 put it.
/// - **Where 1.25 lands, in the band.** The window is **[1.01×, 8.1×]** on `top` and **[1.03×, 10.1×]**
///   on `bottom` — the widest run at the bottom, the cheapest undo at the top. 1.25 sits ~23 % above
///   the widest run measured and 6.5× below the cheapest undo, so the noise is the wall that sets it
///   and the undo is caught with margin.
/// - **What it costs, said plainly.** A layer ~23 % above the widest run measured reds out with no
///   code change in it. That is the price of a wall clock that is mostly ambient load. This is a
///   **quiet-host bound**: `cam-import/tests/folder.rs` measured the board's own wall at 16.14 s under
///   load average 7.57–9.14 — 70 % over its ceiling with nothing changed in the tree — and the same
///   applies here. This test is `#[ignore]`d and run by `just perf` and CI's `perf` job, not by the
///   default suite; a loaded host can red it without a code change, and a uniform shift on another CPU
///   class is an honest red, resolved by measuring on the reference host or re-pinning the baseline
///   there — never by widening the factor.
///
/// What it does **not** claim: a regression that costs less than this ceiling hides inside it, so
/// `top` alone (8.1×) and `bottom` alone (10.1×) are caught with margin and a code change worth +20 %
/// does not red here. Correctness has its own pins: `param_inside`'s phantom intersections are caught
/// by the signatures above, not here.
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
     2026-12-04 x {ALLOWED_FACTOR})"
  );
  assert!(
    seconds < ceiling,
    "{layer} composes in {seconds:.2} s, past the {ceiling:.2} s ceiling: {baseline:.2} s measured in \
     release on 2026-12-04 x {ALLOWED_FACTOR}, the factor task 119 S5 allows (the constants above say \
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
#[ignore = "composes a whole copper layer (~2 s in release); run with --release, one layer at a time"]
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
#[ignore = "composes a whole copper layer (~2 s in release); run with --release, one layer at a time"]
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
