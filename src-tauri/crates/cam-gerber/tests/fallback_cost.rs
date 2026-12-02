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
//! `n` constructs of that layer followed by the two strokes the kernel refuses to merge (`Move`,
//! `Line`, `Move`, `Arc` at commands 4118..4122) — and what it measures is how the cost of reaching
//! that same refusal grows with `n`. The refusal itself never moves: it is those two strokes.
//!
//! Two commands, and what they are for:
//!
//! ```text
//! cargo test -p cam-gerber --test fallback_cost -- --ignored --nocapture
//! ```
//!
//! runs the ladder and the corpus table both; `SIZES=100,400` and `BOARDS=…` narrow them. Both are
//! `#[ignore]`d because the ladder's upper rungs and the whole-layer corpus take tens of seconds, and
//! the two non-ignored tests are the property itself, which the suite runs.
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
//! The whole batch (`kicad-large-pours/silk-top`, 2,214 constructs, `EPS=1e-6`) is refused in
//! **5.670 s**. The old path cannot be measured there whole — the same quadratic puts it at ~300 s
//! from its own two rungs — which is why the instrument is the truncated stream.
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

use cam_geom::TolerancePolicy;
use cam_gerber::Gerber;

/// The tolerance the truncated stream is measured at: the one at which the pair it carries is
/// refused (`TolerancePolicy::uniform(1e-6)`). At the floor policy those strokes merge.
fn refusal_policy() -> TolerancePolicy {
  TolerancePolicy::uniform(1e-6)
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

/// The window that carries the failing pair: the layer's first `constructs` constructs, then commands
/// 4118..4122 of the layer itself (move, line, move, arc), which are the two strokes whose union the
/// kernel refuses at the one-micrometre comparison tolerance. Their material ends 201.95 nm from a
/// segment of each other, which is the pair task 122 L3/L5 names.
fn window(gerber: &Gerber, constructs: usize) -> Gerber {
  let mut commands: Vec<cam_gerber::Command> = Vec::new();
  let mut seen = 0_usize;
  for command in &gerber.commands {
    let builds = matches!(
      command,
      cam_gerber::Command::Line { .. }
        | cam_gerber::Command::Arc { .. }
        | cam_gerber::Command::RegionEnd
        | cam_gerber::Command::Flash { .. }
    );
    if builds {
      if seen == constructs {
        break;
      }
      seen += 1;
    }
    commands.push(*command);
  }
  commands.extend_from_slice(&gerber.commands[4118..4122]);
  let mut windowed = gerber.clone();
  windowed.commands = commands;
  windowed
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

/// The property S2 asks for: four times the batch may not cost sixteen times the work.
///
/// The same two strokes are refused at the end of both windows, so what differs between them is how
/// much material surrounds the refusal. Abandoning the tree pays for that material one construct at a
/// time into the growing image — in release 102 applies take 0.71 s and 402 take 10.74 s, and eight
/// times the constructs takes fifty-five times the time. Dividing the batch where the refusal is costs
/// three applies either way and one tree per part, so what this ratio measures is the tree's own
/// growth: 4.9 in release, and the 15.7 this test measured on the old path before the change.
///
/// The bound sits between those two answers with room on both sides, because this is a wall clock on a
/// host that is not quiet: linear growth is 4, and the old path measured 15.7 here and 55 across the
/// ladder.
#[test]
fn recovering_from_a_refused_union_costs_the_union_and_not_the_batch() {
  let text = corpus("kicad-large-pours/silk-top.gbr");
  let gerber = cam_gerber::parse(&text).expect("the layer parses");

  let (small, small_report) = time_window(&window(&gerber, 100));
  let (large, large_report) = time_window(&window(&gerber, 400));

  // Both windows reach the refusal, and it is the same one: the stroke at command 4119 that the arc
  // at 4121 will not join. A cost test that quietly stopped refusing something would prove nothing.
  let reason = "the arrangement revisits a piece";
  for (label, report) in [("100", &small_report), ("400", &large_report)] {
    let Err(message) = report else {
      panic!("a window of {label} constructs composed; the refusal this test measures is gone: {report:?}");
    };
    assert!(
      message.contains(reason),
      "a window of {label} constructs was refused for another reason: {message}"
    );
  }

  println!(
    "recovering from the same refusal: {small:.3} s behind 100 constructs, {large:.3} s behind 400 \
     ({:.1}× for 4× the batch)",
    large / small
  );

  assert!(
    large <= 8.0 * small,
    "recovering from the same refusal cost {large:.3} s behind 400 constructs and {small:.3} s behind \
     100: the fallback is still priced by the batch (4× the constructs, {:.1}× the time)",
    large / small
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
/// `#[ignore]`d because it composes a whole layer: 11 s in release and 80 s in a debug build, which
/// does not belong in a suite that runs on every change. The same reason `cam-geom`'s
/// `board_compose_time` carries.
#[test]
#[ignore = "composes a whole layer (11 s release, 80 s debug); run it with --ignored --nocapture"]
fn a_layer_whose_union_is_refused_still_composes_from_its_runs() {
  let text = corpus("substitute-altium/top.gbr");
  let gerber = cam_gerber::parse(&text).expect("the layer parses");

  let started = Instant::now();
  let (region, skipped) = gerber
    .image_reporting(TolerancePolicy::standard())
    .expect("the layer composes from its runs");
  println!(
    "substitute-altium/top: {:.3} s, boundaries={}, area={:.12}, skipped={}",
    started.elapsed().as_secs_f64(),
    region.boundaries.len(),
    area(&region),
    skipped.len()
  );

  assert_eq!(region.boundaries.len(), 634);
  assert_eq!(area(&region), 2478.897280501794);
  assert!(skipped.is_empty());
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
