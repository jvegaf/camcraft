//! What recovering from a refused union costs (task 122 T2, spec S2).
//!
//! `flush_pending_unions` composes a layer by unioning a batch of constructs as a balanced tree and
//! merging the result into the image. When one merge in that tree is refused, the batch cannot be
//! unioned whole — but it used to be abandoned: every construct of it was applied to the growing
//! image one at a time, which is quadratic in the batch. Measured on `kicad-large-pours/silk-top`
//! (2,214 constructs, refused at the one-micrometre comparison tolerance because two strokes end
//! 201.95 nm from a segment of each other): **2,214 applies, ~265 s**, against **2.6 s** for the tree
//! the refusal interrupted. Twelve artefacts of the corpus did not finish because of it.
//!
//! S2 asks for the property, not for a number: recovering from a refusal must cost on the order of
//! the union, not of the square of the batch. So the instrument is a **truncated stream** — the first
//! `n` constructs of that layer followed by the two strokes the kernel used to refuse to merge (`Move`,
//! `Line`, `Move`, `Arc` at commands 4118..4122) — and what it measures is how the cost of reaching
//! that same pair grows with `n`. The pair never moves either: it is those two strokes. It composes
//! now — `b8579a6` stopped a side probe that crossed a boundary from answering for the piece, and the
//! pair alone at the one-micrometre comparison tolerance measures `ok` — so what the count below shows
//! is an apply count and not a division count, and the divisions are the synthetic fixtures' business.
//!
//! Three commands, and what they are for:
//!
//! ```text
//! cargo test -p cam-gerber --test fallback_cost -- --ignored --nocapture
//! ```
//!
//! runs all three ignored instruments — the ladder, the whole layer that composes after a refusal, and
//! the corpus table; `SIZES=100,400` and `BOARDS=…` narrow the last two. They are `#[ignore]`d because
//! the ladder's upper rungs, a whole layer and a whole corpus take seconds to tens of seconds. The
//! suite runs three non-ignored tests instead, and each one asserts a *count* rather than a time:
//!
//! * [`recovering_from_a_refused_union_applies_a_few_runs_and_not_every_construct`] — the batch behind
//!   100 and 400 constructs: two applies either way, against the 102 and 402 the
//!   one-construct-at-a-time path took. The count is what S2 promises; a duration is not, and a
//!   ratio of two durations taken one after the other on a host that is not quiet is how this test
//!   used to fail for no reason (task 122 R3-002).
//! * [`several_refusals_in_one_batch_are_each_divided_and_nothing_is_lost`] — a **synthetic** layer
//!   carrying three refusals in one batch, which the descent divides one at a time and composes
//!   whole. The only real layer that composes after a refusal (`substitute-altium/top`) costs 6 s in
//!   release on this host and 45 s in debug, so it stays in the `#[ignore]`d instrument below; a
//!   synthetic fixture is what CI can afford to run on every change (task 122 R3-004).
//! * [`a_long_run_of_adjacent_refusals_divides_without_growing_the_call_stack`] — the same shape with
//!   enough adjacent refusals that a call per refusal would not fit in the test's fixed, small stack.
//!   The descent is a worklist, so what a long run of refusals grows is the heap, not the call stack
//!   (task 122 R3-001).
//!
//! Every area a test here compares is compared at the relative `1e-9` the corpus harness compares at
//! ([`close`]), not for equality: an area is a sum of signed `f64` contour areas, so its last places
//! belong to the arithmetic and not to the geometry (task 122 R3-003).
//!
//! # What the two paths cost, measured
//!
//! The host drifts by nearly a factor of two across a session, so a number taken in one run and
//! compared with a number taken in another says little. The first table below is therefore measured
//! **back to back in one process**, one path after the other, with `EPS=1e-6` and `cargo test
//! --release`:
//!
//! | constructs | applies before | applies after | before | after |
//! | --- | --- | --- | --- | --- |
//! | 102 | 102 | 3 | 0.706 s | 0.230 s |
//! | 202 | 202 | 3 | 2.561 s | 0.480 s |
//! | 402 | 402 | 3 | 10.739 s | 0.847 s |
//! | 802 | 802 | 3 | 39.051 s | 1.648 s |
//!
//! Eight times the batch was fifty-five times the work, because one apply costs what the image
//! already holds: 6.9 ms, 12.7 ms, 26.7 ms and 48.7 ms per apply across those rungs. The count after the
//! change is three — the run before the refused pair, then the pair itself — and it is three whatever
//! the batch is. The descent was then narrowed (a refused operand is divided instead of being unioned
//! and applied once more, which was the same refusal again); the same ladder, measured alone
//! afterwards, is **0.118 s, 0.249 s, 0.572 s and 1.211 s**, a factor of 2.1 per doubling of the
//! batch where the old path took 3.6–4.2.
//!
//! The whole layer (`kicad-large-pours/silk-top`, `EPS=1e-6`) **composes in 1.751 s** — 395 polygons,
//! `8662.348502` mm², 2 constructs skipped — where it was refused in 5.670 s before `b8579a6`. The old
//! path cannot be measured there whole — the same quadratic puts it at ~300 s from its own two rungs —
//! which is why the instrument is the truncated stream.
//!
//! What the same change does to the corpus at the floor policy (`TolerancePolicy::standard()`), the
//! policy every golden in `fixtures/corpus/` is pinned at:
//!
//! * The **30 `.gbr` artefacts pinned `parsed` do not move**: every `polygons`, `points` and
//!   `contour_area_mm2` in `fixtures/corpus/*/parity.json` is reproduced exactly (area within the
//!   harness's relative `1e-9`), under the tree this change leaves alone — the change is reachable
//!   only where a merge is refused. `kicad-2l-simple/top` is still 482.19687196320746 mm² in 35
//!   polygons and `bottom` 901.4134638034379 mm² in 64. The 6 `drill` artefacts are `cam-excellon`'s
//!   and not measured here.
//! * The **11 artefacts pinned `refused` keep their command index and their reason** and get cheaper:
//!   `kicad-4l-pours/bottom` 82.6 s → 3.9 s, `substitute-altium/inner1` 46.8 s → 4.9 s,
//!   `kicad-large-pours/bottom` 35.4 s → 3.0 s, `substitute-eagle/top` 31.2 s → 4.1 s,
//!   `kicad-4l-pours/inner2` 21.6 s → 4.3 s, `substitute-easyeda/bottom` 20.8 s → 3.4 s,
//!   `kicad-4l-pours/inner1` 12.8 s → 4.4 s, `substitute-altium/inner2` 12.4 s → 4.5 s,
//!   `substitute-eagle/inner1` 11.1 s → 1.5 s, `substitute-eagle/inner2` 6.3 s → 3.1 s,
//!   `substitute-easyeda/top` 5.9 s → 0.8 s. A refusal is a measurement here, not a bound, so these
//!   are the same refusals the corpus had already pinned.
//! * Of the **7 artefacts pinned `skipped`** because they never finished: **`substitute-altium/top`
//!   now composes** (11.4 s, 634 boundaries, 2478.897280501794 mm²), **4 refuse inside the budget**
//!   (`kicad-4l-pours/top` 6.8 s at command 6840, `substitute-eagle/bottom` 7.4 s at 15700,
//!   `substitute-altium/bottom` 8.2 s at 20269, `substitute-eagle/silk-bottom` 25.6 s at 17666), and
//!   **2 still exceed it** (`kicad-4l-pours/silk-top`, `silk-bottom`): what those two still pay is the
//!   union of a 10,246- and a 6,598-construct batch — 67 s and 55 s, the tree that refused, not the
//!   fallback — and then image applies in the tens of seconds, which is the kernel's cost and task
//!   122 S4's question, not S2's.

use std::path::Path;
use std::time::Instant;

use cam_geom::{Point2, TolerancePolicy};
use cam_gerber::{Command, Gerber, Polarity};

/// The tolerance the truncated stream is measured at: the one at which the pair it carries is
/// refused (`TolerancePolicy::uniform(1e-6)`). At the floor policy those strokes merge.
fn refusal_policy() -> TolerancePolicy {
  TolerancePolicy::uniform(1e-6)
}

/// The tolerance a summed area is compared at, which is the one the corpus harness compares at
/// (`cam-geom/tests/parity.rs`, `RELATIVE_EPSILON`): an area is a sum of signed `f64` contour areas,
/// so the last place of it is the arithmetic's, not the geometry's, and asking for equality would be
/// asking for a bit pattern no machine but the one that pinned it can reproduce (task 122 R3-003).
const RELATIVE_EPSILON: f64 = 1e-9;

fn close(left: f64, right: f64) -> bool {
  if left == right {
    return true;
  }
  let scale = left.abs().max(right.abs());
  (left - right).abs() <= RELATIVE_EPSILON * scale
}

fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn area(region: &cam_geom::region::Region) -> f64 {
  region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum()
}

/// Whether a command builds one construct of a dark batch: the four the batch is flushed over.
fn builds(command: &Command) -> bool {
  matches!(
    command,
    Command::Line { .. } | Command::Arc { .. } | Command::RegionEnd | Command::Flash { .. }
  )
}

/// The window that carries the failing pair: the layer's first `constructs` constructs, then commands
/// 4118..4122 of the layer itself (move, line, move, arc), which are the two strokes whose union the
/// kernel refuses at the one-micrometre comparison tolerance. Their material ends 201.95 nm from a
/// segment of each other, which is the pair task 122 L3/L5 names.
fn window(gerber: &Gerber, constructs: usize) -> Gerber {
  let mut windowed = gerber.clone();
  windowed.commands = window_commands(gerber, constructs);
  windowed
}

/// The commands of the first `constructs` constructs of the layer, and then the refused pair.
fn window_commands(gerber: &Gerber, constructs: usize) -> Vec<Command> {
  let mut commands: Vec<Command> = Vec::new();
  let mut seen = 0_usize;
  for command in &gerber.commands {
    if builds(command) {
      if seen == constructs {
        break;
      }
      seen += 1;
    }
    commands.push(*command);
  }
  commands.extend_from_slice(&gerber.commands[4118..4122]);
  commands
}

/// The corners of every point the layer names, so a cover can be drawn around all of them.
fn extent(gerber: &Gerber) -> (Point2, Point2) {
  let mut min = Point2::new(f64::INFINITY, f64::INFINITY);
  let mut max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
  let mut include = |point: Point2| {
    min = Point2::new(min.x.min(point.x), min.y.min(point.y));
    max = Point2::new(max.x.max(point.x), max.y.max(point.y));
  };
  for command in &gerber.commands {
    match *command {
      Command::Move { to } | Command::Line { to } | Command::Arc { to, .. } => include(to),
      Command::Flash { at } => include(at),
      _ => {}
    }
  }
  assert!(
    min.x.is_finite() && max.x.is_finite(),
    "the layer names no point to draw a cover around"
  );
  (min, max)
}

/// The same window, with a dark cover drawn around the whole layer first and flushed into the image.
///
/// Applying the refused pair is refused by the *image* as well as by the tree — the pair does not
/// compose, which is why the corpus refuses those artefacts — so the count of applies the recovery
/// costs cannot be observed on a window that ends in the error. The cover is the smallest thing that
/// makes the recovery observable without changing what is recovered: every operand of the descent is
/// inside it, so each apply is an ordinary union that composes, and the pass reports its count.
fn covered_window(gerber: &Gerber, constructs: usize) -> (Gerber, f64) {
  let (min, max) = extent(gerber);
  let margin = 1.0;
  let (left, bottom) = (min.x - margin, min.y - margin);
  let (right, top) = (max.x + margin, max.y + margin);
  let mut commands = vec![
    Command::RegionBegin,
    Command::Move {
      to: Point2::new(left, bottom),
    },
    Command::Line {
      to: Point2::new(right, bottom),
    },
    Command::Line {
      to: Point2::new(right, top),
    },
    Command::Line {
      to: Point2::new(left, top),
    },
    Command::Line {
      to: Point2::new(left, bottom),
    },
    Command::RegionEnd,
    // A polarity change flushes the cover into the image, so the refusal in the window finds an
    // image that already holds the material around it.
    Command::Polarity(Polarity::Clear),
    Command::Polarity(Polarity::Dark),
  ];
  commands.extend(window_commands(gerber, constructs));
  let mut covered = gerber.clone();
  covered.commands = commands;
  (covered, (right - left) * (top - bottom))
}

/// Compose one window at the refusal tolerance and report the time and what came out of it.
fn time_window(gerber: &Gerber) -> (f64, Result<(usize, f64), String>) {
  let started = Instant::now();
  let outcome = gerber.image_reporting(refusal_policy());
  let elapsed = started.elapsed().as_secs_f64();
  let report = match outcome {
    Ok((region, _)) => Ok((region.boundaries.len(), area(&region))),
    Err(error) => Err(error.to_string()),
  };
  (elapsed, report)
}

/// The property S2 asks for, as the count S2 is actually about: a batch costs a handful of applies
/// however much material it carries, and not one applies per construct.
///
/// The window is enclosed in a cover (see [`covered_window`]) so that the count is observable at all,
/// and any duration ratio is host noise, which is why the version of this test that compared 100
/// against 400 constructs in wall time was flaky on a loaded machine (task 122 R3-002). What the cover
/// makes observable is the number S2 promises — **two** applies: the cover, and then the window's
/// batch unioned whole. Two behind 100 constructs and two behind 400, where applying the batch one
/// construct at a time took 102 and 402.
///
/// Two and not four: the count was four while the pair at commands 4118..4122 was refused at the
/// one-micrometre comparison tolerance, and then it was the cover, the run before the pair and the
/// pair's two strokes. `b8579a6` made a side probe that crosses a boundary stop answering for the
/// piece, that pair composes now, and a batch that composes is unioned whole. The divisions the count
/// used to cover are what the two synthetic fixtures below assert, and they refuse by construction.
#[test]
fn recovering_from_a_refused_union_applies_a_few_runs_and_not_every_construct() {
  let text = corpus("kicad-large-pours/silk-top.gbr");
  let gerber = cam_gerber::parse(&text).expect("the layer parses");

  // Two: the cover, then the window's whole batch unioned at once. It was four while the pair at
  // commands 4118..4122 was refused at the one-micrometre comparison tolerance — the cover, the run
  // before the pair, and the pair's two strokes — and it moved because the kernel's classification
  // did: `b8579a6` stopped a side probe that crossed a boundary from answering for the piece, the pair
  // composes (measured: the pair alone at `refusal_policy()` reports `ok`), and a batch that composes
  // is applied in one union instead of being divided. Fewer applies is the better direction, and two
  // is still not the batch: the one-construct-at-a-time fallback S2 removed would report 102 or 402.
  const APPLIES: usize = 2;

  for constructs in [100_usize, 400] {
    let (covered, expected) = covered_window(&gerber, constructs);
    let (region, applies) = covered.image_applying(refusal_policy()).unwrap_or_else(|refusal| {
      panic!(
        "the covered window of {constructs} constructs composes, and it was refused: {refusal}"
      )
    });
    assert_eq!(
      region.boundaries.len(),
      1,
      "every operand of the recovery is inside the cover, so the image is the cover"
    );
    assert!(
      close(area(&region), expected),
      "the window of {constructs} constructs composes to the cover's {} mm², and it composed to {}",
      expected,
      area(&region)
    );
    assert_eq!(
      applies, APPLIES,
      "the batch behind {constructs} constructs took {applies} applies, and it costs {APPLIES} (the \
       cover, then the batch unioned whole); a count that follows the batch is the \
       one-construct-at-a-time fallback S2 removed"
    );
    println!("{constructs} constructs: {applies} applies");
  }
}

/// The head of every synthetic layer here: millimetres, one round aperture, dark, linear.
const HEAD: &str = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\n%LPD*%\nG01*\nD10*\n";

/// One rectangular region, closed: one construct of a dark batch.
fn rectangle(from: (i64, i64), to: (i64, i64)) -> String {
  format!(
    "G36*\nX{:09}Y{:09}D02*\nX{:09}Y{:09}D01*\nX{:09}Y{:09}D01*\nX{:09}Y{:09}D01*\nX{:09}Y{:09}D01*\nG37*\n",
    from.0, from.1, to.0, from.1, to.0, to.1, from.0, to.1, from.0, from.1
  )
}

/// The refusal `gerber.rs` pins: a 1 mm square, and a 20 nm x 0.5 mm spike standing on its top edge.
///
/// The union of the two refuses (`the arrangement revisits a piece`): the probe step is relative to
/// the piece, so both probes of the spike's sides land outside a 20 nm width and the sides are
/// dropped, leaving four ends of degree 1. That is a fixture and not a guarantee — if it is ever
/// fixed the pair composes and the refusals below stop being refusals — which is why every test here
/// asserts the structure the refusals produce rather than only the image.
fn refusing_pair() -> String {
  let square = rectangle((2000000, -1000000), (3000000, 0));
  let spike = rectangle((2500000, 0), (2500020, 500000));
  format!("{square}{spike}")
}

/// A synthetic layer of `pairs` copies of [`refusing_pair`], all at the same place, and — when
/// `cover` — a 20 mm x 10 mm rectangle around them whose bottom edge the squares straddle.
///
/// The cover is flushed into the image before the batch, so each refused pair can be applied once it
/// has been divided: the image already holds the material around it. The copies share one position,
/// so what the covered layer composes to is the cover plus the part of a square that lies below it —
/// 201 mm² — however many copies there are, which is how a lost or duplicated operand shows. Without
/// the cover the same batch is refused, which is the fixture's own check that the refusals are real.
fn stacked_layer(cover: bool, pairs: usize) -> String {
  let mut text = String::from(HEAD);
  if cover {
    text.push_str(&rectangle((0, 0), (20000000, 10000000)));
    text.push_str("%LPC*%\n%LPD*%\n");
  }
  for _ in 0..pairs {
    text.push_str(&refusing_pair());
  }
  text.push_str("M02*\n");
  text
}

/// [`stacked_layer`] with the cover.
fn stacked_pairs(pairs: usize) -> String {
  stacked_layer(true, pairs)
}

/// What [`stacked_pairs`] composes to: the 20 mm x 10 mm cover, plus the 1 mm of square that hangs
/// below its bottom edge.
const STACKED_AREA: f64 = 201.0;

/// Three refusals in one batch, which CI would otherwise only meet in the ignored whole-layer test.
///
/// `substitute-altium/top` is the one real layer that composes after a refusal, and it costs 6 s in
/// release on this host and 45 s in debug: that is the ignored
/// [`a_layer_whose_union_is_refused_still_composes_from_its_runs`] below, not a suite test. This
/// fixture is the same shape in milliseconds — three pairs whose union the kernel refuses, inside a
/// cover that lets each of them be applied after the descent divides it — and it pins what the
/// descent must do with the second and third refusal, not just the first: divide each where it is,
/// apply its two constructs in batch order, and lose nothing.
///
/// The count is the assertion, and it is the one that is load-bearing: one apply for the cover and two
/// per refused pair is the descent's own structure, a batch the tree unioned whole would be two, and a
/// lost or duplicated operand changes the count — the copies are identical, so the area would not
/// show it. The one-construct-at-a-time fallback would still be seven here, which is why the count
/// alone does not separate that fallback from the descent on this fixture. The test above separates
/// them — two applies against 102 and 402 — but its batch composes since `b8579a6`, so it no longer
/// reaches the descent at all: what a second and a third refusal must do is what this fixture pins,
/// and no corpus layer refuses that way any more.
#[test]
fn several_refusals_in_one_batch_are_each_divided_and_nothing_is_lost() {
  const PAIRS: usize = 3;
  // Without the cover the same material is refused, so the fixture's refusals are still refusals and
  // the composition below is a recovery and not a batch that stopped being refused.
  let bare = cam_gerber::parse(&stacked_layer(false, PAIRS)).expect("the bare synthetic layer parses");
  let message = bare
    .image(TolerancePolicy::standard())
    .expect_err("a spike the probes cannot place refuses its union")
    .to_string();
  assert!(
    message.contains("the arrangement revisits a piece"),
    "the fixture refuses because the arrangement cannot close, and it refused for: {message}"
  );

  let gerber = cam_gerber::parse(&stacked_pairs(PAIRS)).expect("the synthetic layer parses");
  let (region, applies) = gerber
    .image_applying(TolerancePolicy::standard())
    .unwrap_or_else(|refusal| panic!("the covered layer composes from its divided runs: {refusal}"));
  assert_eq!(
    applies,
    1 + 2 * PAIRS,
    "three refusals in one batch cost the cover and both halves of each pair; {applies} applies is \
     not that structure"
  );
  assert_eq!(
    region.boundaries.len(),
    1,
    "the cover with the pairs inside it is one boundary"
  );
  assert!(
    close(area(&region), STACKED_AREA),
    "the recovered layer is the cover plus the square's overhang, {} mm², and it composed to {}",
    STACKED_AREA,
    area(&region)
  );
}

/// The stack the long run is measured on: 128 KiB. The worklist needs less than 64 KiB of it in a
/// debug build (measured: 64 KiB is enough, 32 KiB is not), and the recursion overflows it with the
/// batch below (measured: `fatal runtime error: stack overflow`), so the two are separable by a
/// factor of two in the stack and by four in the batch.
const DEEP_STACK: usize = 128 * 1024;

/// How many adjacent refusals the long run carries: enough that a call per refusal cannot fit in
/// [`DEEP_STACK`], and about three seconds of a debug build at the 3.5 ms a pair costs here.
const DEEP_PAIRS: usize = 800;

/// A run of adjacent refusals is a run of *suffixes*, and the descent must not follow it down the
/// call stack.
///
/// A refusal at the first pair of the run leaves `after` only two constructs shorter than the run it
/// came from, so the recursion this descent used to have nested one call per refused pair: on a layer
/// with a few thousand of them — the shape the rest of `substitute-altium/top` has — that is thousands
/// of frames and a stack overflow, where the one-construct-at-a-time path it replaced was a loop
/// (task 122 R3-001). The descent is a worklist now, so the parts wait on the heap and the call stack
/// stays constant.
///
/// This is what makes that observable in a suite: the batch is composed on a thread with a fixed,
/// small stack, so a descent that nests a frame per refusal cannot fit and the test dies of it, while
/// a descent that does not care about the batch's depth is unaffected. The image assertion is the
/// same as the other fixtures' — the cover plus the squares' overhang — because a descent that
/// dropped a part of the batch on the way down would still terminate and would still fit.
#[test]
fn a_long_run_of_adjacent_refusals_divides_without_growing_the_call_stack() {
  let layer = stacked_pairs(DEEP_PAIRS);
  let (applies, boundaries, area) = std::thread::Builder::new()
    .name("adjacent refusals".to_owned())
    .stack_size(DEEP_STACK)
    .spawn(move || {
      let gerber = cam_gerber::parse(&layer).expect("the synthetic layer parses");
      let (region, applies) = gerber
        .image_applying(TolerancePolicy::standard())
        .unwrap_or_else(|refusal| panic!("{DEEP_PAIRS} adjacent refused pairs compose: {refusal}"));
      (applies, region.boundaries.len(), area(&region))
    })
    .expect("the bounded-stack worker starts")
    .join()
    .expect("the descent fits in the bounded stack");
  assert_eq!(
    applies,
    1 + 2 * DEEP_PAIRS,
    "each of the {DEEP_PAIRS} refusals is divided into its two constructs and applied in order"
  );
  assert_eq!(boundaries, 1, "the cover with the pairs inside it is one boundary");
  assert!(
    close(area, STACKED_AREA),
    "the whole run contributes the cover and one overhang, {} mm², and it composed to {area}",
    STACKED_AREA
  );
}

/// A layer whose tree union is refused, and whose material still composes when it is divided.
///
/// `substitute-altium/top` is one of the seven artefacts the corpus pins `skipped` because they never
/// finished inside the harness's budget: the tree refuses at constructs 2512..2520, and applying the
/// 2,798 constructs one at a time into the image never ended. Divided where the refusals are, the same
/// material composes. That is what separates this recovery from the bisection fallback task 122 L4
/// measured and rejected — that one moved the refusal and refused again one command later.
///
/// `#[ignore]`d because it composes a whole layer: 6 s in release on this host and 45 s in debug,
/// which does not belong in a suite that runs on every change. The same reason `cam-geom`'s
/// `board_compose_time` carries. CI's cover for this path is
/// [`several_refusals_in_one_batch_are_each_divided_and_nothing_is_lost`]'s synthetic layer.
#[test]
#[ignore = "composes a whole layer (6 s release, 45 s debug); run it with --ignored --nocapture"]
fn a_layer_whose_union_is_refused_still_composes_from_its_runs() {
  let text = corpus("substitute-altium/top.gbr");
  let gerber = cam_gerber::parse(&text).expect("the layer parses");

  let started = Instant::now();
  let (region, applies) = gerber
    .image_applying(TolerancePolicy::standard())
    .expect("the layer composes from its runs");
  println!(
    "substitute-altium/top: {:.3} s, boundaries={}, area={:.12}, applies={applies}",
    started.elapsed().as_secs_f64(),
    region.boundaries.len(),
    area(&region)
  );

  assert_eq!(region.boundaries.len(), 634);
  let composed = area(&region);
  assert!(
    close(composed, 2478.897_280_501_794),
    "the layer composes to 2478.897280501794 mm² and it composed to {composed}, past a relative \
     {RELATIVE_EPSILON}"
  );
  // Six measured: one apply per batch the stream flushes — the layer's clear polarity switches make
  // more than one — plus one per operand the refusal divides a batch into (the run before the refused
  // pair, its two operands and the run after it). The bound leaves room for one more division without
  // this having to move, and it is nowhere near the 2,798 applies the one-construct-at-a-time path
  // would take, which is the property S2 states.
  assert!(
    applies <= 8,
    "the layer recovers by dividing the runs the refusal is between, not construct by construct: \
     {applies} applies"
  );
}

/// The truncated-stream ladder, one line per rung: the same refused pair behind 100, 200, 400 and 800
/// constructs. This is the instrument the table in this file's header was taken with.
#[test]
#[ignore = "measures wall time on truncated layers; run it with --ignored --nocapture"]
fn measure_truncated_stream_ladder() {
  let text = corpus("kicad-large-pours/silk-top.gbr");
  let gerber = cam_gerber::parse(&text).expect("the layer parses");
  let sizes: Vec<usize> = std::env::var("SIZES")
    .unwrap_or_else(|_| "100,200,400,800".to_owned())
    .split(',')
    .map(|value| value.trim().parse().expect("a construct count"))
    .collect();
  for size in sizes {
    let windowed = window(&gerber, size);
    let (elapsed, report) = time_window(&windowed);
    match report {
      Ok((boundaries, area)) => {
        println!("constructs-{size}: ok {elapsed:.3} s, boundaries={boundaries}, area={area:.12}");
      }
      Err(message) => println!("constructs-{size}: refused {elapsed:.3} s: {message}"),
    }
  }
}

/// Every `.gbr` of the named boards, measured at the floor policy the corpus goldens are pinned at,
/// one line per artefact: `polygons`, `points`, area and time, in the shape `cam-geom`'s parity
/// harness compares. Run it before and after a change to the fallback and diff the two outputs.
///
/// `BOARDS` selects boards (comma separated, default `kicad-2l-simple`), `ROLES` narrows to named
/// artefacts — which is how a board that carries a hanging layer is measured one layer at a time —
/// and `EPS` overrides the tolerance (`1e-6` is where `kicad-large-pours/silk-top` is refused; the
/// goldens are pinned at the floor).
#[test]
#[ignore = "measures whole layers; run it with --ignored --nocapture"]
fn measure_corpus() {
  let boards: Vec<String> = std::env::var("BOARDS")
    .unwrap_or_else(|_| "kicad-2l-simple".to_owned())
    .split(',')
    .map(|value| value.trim().to_owned())
    .collect();
  let roles: Option<Vec<String>> = std::env::var("ROLES")
    .ok()
    .map(|value| value.split(',').map(|role| role.trim().to_owned()).collect());
  let tolerance = match std::env::var("EPS") {
    Ok(text) => TolerancePolicy::uniform(text.parse().expect("a tolerance")),
    Err(_) => TolerancePolicy::standard(),
  };
  for board in boards {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
      .join("../../../fixtures/corpus")
      .join(&board);
    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(&directory)
      .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
      .map(|entry| entry.expect("a readable entry").path())
      .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("gbr"))
      .collect();
    entries.sort();
    for path in entries {
      let role = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a Unicode artefact name")
        .to_owned();
      if let Some(roles) = &roles {
        if !roles.contains(&role) {
          continue;
        }
      }
      let text = std::fs::read_to_string(&path).expect("a readable artefact");
      let gerber = match cam_gerber::parse(&text) {
        Ok(gerber) => gerber,
        Err(error) => {
          println!("{board}/{role}: parse refused: {error}");
          continue;
        }
      };
      let started = Instant::now();
      let outcome = gerber.image_reporting(tolerance);
      let elapsed = started.elapsed().as_secs_f64();
      match outcome {
        Ok((region, skipped)) => {
          let points: usize = region
            .boundaries
            .iter()
            .map(|boundary| boundary.tessellate(tolerance).len())
            .sum();
          println!(
            "{board}/{role}: ok {elapsed:.3} s, polygons={}, area={:.12}, points={points}, skipped={}",
            region.boundaries.len(),
            area(&region),
            skipped.len()
          );
        }
        Err(error) => println!("{board}/{role}: refused {elapsed:.3} s: {error}"),
      }
    }
  }
}
