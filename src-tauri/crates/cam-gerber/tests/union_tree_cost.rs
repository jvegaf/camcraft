//! What the two hanging silk layers of `kicad-4l-pours` cost, and what the union tree's per-level
//! attribution is (task 122 L10).
//!
//! The technique is truncation, the one task 122 has used since L5: cut the layer's command stream at
//! a valid construct boundary (never inside a `G36`/`G37` region), compose the prefix, and measure.
//! The prefix is the layer's own material in the layer's own order, so what it costs is what the layer
//! costs up to that point. A size equal to the layer's construct count measures the whole layer.
//!
//! ```text
//! cargo test -p cam-gerber --release --test union_tree_cost -- --ignored --nocapture
//! ```
//!
//! `LAYERS` narrows the layers (comma separated, `board/role`, default both silks of
//! `kicad-4l-pours`), `SIZES` the construct counts (default `1024,2048`, a few seconds per rung). A
//! size above the count the layer prints on its first line is skipped with a note, because a prefix
//! cannot be longer than the layer it truncates. The whole-layer numbers are in
//! [`measure_the_union_tree_by_truncation`]; to reproduce one of them, pass the parsed construct
//! count the run prints for that layer:
//!
//! ```text
//! SIZES=10345 LAYERS=kicad-4l-pours/silk-top \
//!   cargo test -p cam-gerber --release --test union_tree_cost -- --ignored --nocapture
//! ```
//!
//! Every rung is bounded on purpose: 66.8 s is what the largest layer costs whole, so a ladder of
//! several whole layers would cross the 120 s a single measurement may take. One layer per command,
//! and a loaded host wants the rungs lowered rather than the bound raised.

use std::path::Path;
use std::time::Instant;

use cam_geom::TolerancePolicy;
use cam_gerber::{Command, Gerber, Polarity};

fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Whether a command closes one construct of the dark batch: a stroke, a region, or a flash.
fn builds(command: &Command) -> bool {
  matches!(
    command,
    Command::Line { .. } | Command::Arc { .. } | Command::RegionEnd | Command::Flash { .. }
  )
}

/// The commands of the first `constructs` constructs of the layer.
///
/// The cut lands on a construct boundary and never inside a region: a region is a single construct
/// finished at `G37`, so a count that falls on an edge of it is advanced to the `G37` that closes it.
/// Cutting an open region would drop its material without saying so, which would make the prefix
/// cheaper than the layer is at that point.
fn prefix(gerber: &Gerber, constructs: usize) -> Vec<Command> {
  let mut commands = Vec::new();
  let mut seen = 0_usize;
  let mut in_region = false;
  for command in &gerber.commands {
    if in_region {
      commands.push(*command);
      if matches!(command, Command::RegionEnd) {
        in_region = false;
        seen += 1;
        if seen == constructs {
          break;
        }
      }
      continue;
    }
    if seen == constructs {
      break;
    }
    commands.push(*command);
    match command {
      Command::RegionBegin => in_region = true,
      other if builds(other) => seen += 1,
      _ => {}
    }
  }
  commands
}

/// How many constructs the layer composes: a stroke or a flash outside a region, and one region per
/// `G36`..`G37` however many edges it is drawn with. Counting every `Line` would count a region's
/// edges as separate constructs, which is what the first attempt at this instrument did and why its
/// "50,109 constructs" did not match the 10,250 the batch actually holds.
fn count_constructs(gerber: &Gerber) -> usize {
  let mut constructs = 0_usize;
  let mut in_region = false;
  for command in &gerber.commands {
    match command {
      Command::RegionBegin => in_region = true,
      Command::RegionEnd => {
        in_region = false;
        constructs += 1;
      }
      other if !in_region && builds(other) => constructs += 1,
      _ => {}
    }
  }
  constructs
}

/// Compose the prefix of `constructs` constructs and report its wall time and what it produced.
fn measure(gerber: &Gerber, constructs: usize, tolerance: TolerancePolicy) -> String {
  let mut windowed = gerber.clone();
  windowed.commands = prefix(gerber, constructs);
  let started = Instant::now();
  let outcome = windowed.image_reporting(tolerance);
  let elapsed = started.elapsed().as_secs_f64();
  match outcome {
    Ok((region, skipped)) => {
      let area: f64 = region
        .boundaries
        .iter()
        .map(|boundary| boundary.signed_area().abs())
        .sum();
      let points: usize = region
        .boundaries
        .iter()
        .map(|boundary| boundary.tessellate(tolerance).len())
        .sum();
      format!(
        "{constructs} constructs: {elapsed:.3} s, polygons={}, points={points}, area={area:.12}, skipped={}",
        region.boundaries.len(),
        skipped.len()
      )
    }
    Err(error) => format!("{constructs} constructs: {elapsed:.3} s refused: {error}"),
  }
}

fn layers() -> Vec<String> {
  std::env::var("LAYERS")
    .unwrap_or_else(|_| "kicad-4l-pours/silk-top,kicad-4l-pours/silk-bottom".to_owned())
    .split(',')
    .map(|value| value.trim().to_owned())
    .collect()
}

fn sizes() -> Vec<usize> {
  std::env::var("SIZES")
    .unwrap_or_else(|_| "1024,2048".to_owned())
    .split(',')
    .map(|value| value.trim().parse().expect("a construct count"))
    .collect()
}

/// The ladder: what each truncated prefix of the two hanging layers costs, in the layer's own order.
///
/// The whole-layer numbers. The split is the one the temporary level profiler printed (it costs a few
/// percent, so the profiled totals are slightly above the plain ones); the plain totals are this
/// instrument's whole-layer rungs.
///
/// | layer | applied constructs | tree | image applies and recovery | total (plain) | outcome |
/// | --- | --- | --- | --- | --- | --- |
/// | `kicad-4l-pours/silk-top` | 10,250 | 22.6 s | 46.5 s | 66.8 s | composes |
/// | `kicad-4l-pours/silk-bottom` | 6,602 | 18.8 s | 14.7 s | 33.5 s | refuses at command 32670 |
///
/// `applied constructs` is what reaches the batch: the layers parse to **10,345** and **6,670**
/// constructs, and the reader skips 95 and 68 of them. `SIZES` counts parsed constructs, so the
/// whole-layer rung for `silk-top` is `SIZES=10345` even though its batch holds 10,250; that is the
/// difference the 10,250 in this table used to blur.
///
/// `silk-top` composes to 1,824 polygons, 58,333 points and 3,248.033685046192 mm² with 95 constructs
/// skipped by the reader; `silk-bottom` refuses with "the arrangement revisits a piece, so its pieces
/// cannot be chained closed" at command 32670. What the two layers cost before task 122 L10 was 67 s
/// of tree for the first and 55 s for the second, and neither finished inside the harness' 60 s bound;
/// the second now terminates, as a refusal, inside it.
///
/// The tree's per-level split on the same two batches, which is what makes the mechanism visible:
///
/// | level | `silk-top` merges | time | `silk-bottom` merges | time |
/// | --- | --- | --- | --- | --- |
/// | 0 | 10,250 | 2.62 s | 6,602 | 1.86 s |
/// | 1 | 5,124 | 2.45 s | 3,300 | 1.76 s |
/// | 2 | 2,562 | 2.32 s | 1,650 | 1.80 s |
/// | 3 | 1,282 | 2.35 s | 826 | 1.85 s |
/// | 4 | 640 | 2.45 s | 412 | 1.87 s |
/// | 5 | 320 | 2.39 s | 206 | 1.99 s |
/// | 6 | 79 | 1.20 s | 104 | 1.80 s |
/// | 7 | 40 | 1.13 s | 52 | 1.67 s |
/// | 8 | 20 | 1.08 s | 26 | 1.54 s |
/// | 9 | 10 | 0.98 s | 12 | 1.29 s |
/// | 10 | 5 | 0.95 s | 3 | 0.88 s |
/// | 11 | 2 | 0.81 s | 1 | 0.08 s |
/// | 12 | 1 | 0.87 s | — | — |
/// | 13 | 1 | 0.91 s | — | — |
/// | **sum** | **10,250** | **22.6 s** | **6,602** | **18.8 s** |
///
/// Halving the merges doubles the geometry each one carries, and the per-level time does not move: a
/// merge's cost is linear in the pieces it is handed, and every level hands the same total to the same
/// number of merges. That is why the tree pays `log n` times the geometry exactly once per level, and
/// why the level table is flat instead of growing: the quadratic term that used to live in one merge
/// (`assemble`'s vertex lookup, task 122 L10) is gone, and what is left is the kernel's linear cost.
#[test]
#[ignore = "measures whole and truncated layers (tens of seconds in release); run with --ignored --nocapture"]
fn measure_the_union_tree_by_truncation() {
  let tolerance = TolerancePolicy::standard();
  for layer in layers() {
    let text = corpus(&format!("{layer}.gbr"));
    let gerber = cam_gerber::parse(&text).expect("the layer parses");
    let total = count_constructs(&gerber);
    println!("{layer}: {total} constructs, {} commands", gerber.commands.len());
    for constructs in sizes() {
      if constructs > total {
        println!("{constructs} constructs: skipped, the layer has {total}");
        continue;
      }
      println!("{}", measure(&gerber, constructs, tolerance));
    }
  }
}

/// Split a layer's constructs into the sizes of its dark batches and its count of clear constructs.
///
/// A construct is a stroke or a flash outside a region, or one `G36`..`G37` region however many
/// edges it is drawn with. Polarity is state, not decoration: it applies to every construct that
/// follows it, so a region closed under `LPC` is clear material and a batch ends where a dark run
/// ends. Every construct lands on exactly one side of the split, which the last assertion enforces
/// against the layer's own construct count; a disagreement is a bug in this instrument, not a table
/// to print.
fn construct_structure(gerber: &Gerber) -> (Vec<usize>, usize) {
  let mut batches: Vec<usize> = Vec::new();
  let mut current = 0_usize;
  let mut polarity = Polarity::Dark;
  let mut in_region = false;
  let mut clears = 0_usize;
  for command in &gerber.commands {
    match command {
      Command::Polarity(next) => {
        if polarity == Polarity::Dark && *next == Polarity::Clear && current > 0 {
          batches.push(current);
          current = 0;
        }
        polarity = *next;
      }
      Command::RegionBegin => in_region = true,
      Command::RegionEnd => {
        in_region = false;
        match polarity {
          Polarity::Dark => current += 1,
          Polarity::Clear => clears += 1,
        }
      }
      other if !in_region && builds(other) => match polarity {
        Polarity::Dark => current += 1,
        Polarity::Clear => clears += 1,
      },
      _ => {}
    }
  }
  if current > 0 {
    batches.push(current);
  }
  let dark: usize = batches.iter().sum();
  let total = count_constructs(gerber);
  assert_eq!(
    dark + clears,
    total,
    "the batch structure must account for every construct of the layer: {dark} dark + {clears} clear != {total} total"
  );
  (batches, clears)
}

/// The sizes of the dark batches a layer composes: a batch ends where the polarity goes clear, and
/// the material after it forms the next one. Printed without composing anything, so it costs a parse.
/// No corpus artefact has clear material (all 54 are all-dark), so the polarity fixture
/// `fixtures/gerber/pour-with-clears.gbr` is what pins the clear side of the split.
#[test]
#[ignore = "prints the batch structure of a layer (parse only); run with --ignored --nocapture"]
fn measure_the_batch_structure() {
  for layer in layers() {
    let text = corpus(&format!("{layer}.gbr"));
    let gerber = cam_gerber::parse(&text).expect("the layer parses");
    let (mut batches, clears) = construct_structure(&gerber);
    let polarities = gerber
      .commands
      .iter()
      .filter(|command| matches!(command, Command::Polarity(_)))
      .count();
    batches.sort_unstable();
    println!(
      "{layer}: {} constructs in {} dark batches, {polarities} polarity commands, {} clear constructs; largest {:?}",
      count_constructs(&gerber),
      batches.len(),
      clears,
      batches.iter().rev().take(8).collect::<Vec<_>>()
    );
  }
}

/// The polarity fixture is the one layer with both dark and clear material: one dark region, two
/// clear regions and one clear flash, so only the pour is a dark batch and everything else is clear.
#[test]
fn clear_regions_and_flashes_are_not_dark_batch_material() {
  let gerber = cam_gerber::parse(include_str!("../../../../fixtures/gerber/pour-with-clears.gbr"))
    .expect("the polarity fixture parses");
  let (mut batches, clears) = construct_structure(&gerber);
  batches.sort_unstable();
  assert_eq!(count_constructs(&gerber), 4);
  assert_eq!(batches, vec![1]);
  assert_eq!(clears, 3);
}
