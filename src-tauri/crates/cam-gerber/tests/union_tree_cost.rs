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
//!
//! [`measure_the_union_tree_by_level`] is the second question: not what the layer costs, but what the
//! tree it builds *carries* — the vertices of every node at every level, which is the memory a reuse
//! of the intermediate regions takes (tasks 122 S8/S9). It rebuilds the production pass over the batch,
//! including the continuation of an abandoned tree from its completed levels, and guards itself
//! against the three figures production reports for the whole layer, because a replica that composes a
//! different region is a replica of a tree the code does not build. `REUSE=0` reproduces the design
//! before the continuation (each part rebuilt from its leaves), so one command can be run for the
//! before and after peaks; the default is the reuse production ships.

use std::borrow::Cow;
use std::path::Path;
use std::time::{Duration, Instant};

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::region::Region;
use cam_geom::{Point2, TolerancePolicy};
use cam_gerber::{Command, Gerber, Polarity, TreeSides};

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

/// Whether the replica continues the abandoned tree's levels (`REUSE=1`, production's design after
/// task 122 T6) or rebuilds every part from its leaves (`REUSE=0`, the design before it).
///
/// The switch exists so one command can measure the peak both ways, which is what the before/after
/// comparison of task 122 L17 needs. It is test-only: production has no such choice.
fn reuse() -> bool {
  std::env::var("REUSE")
    .map(|value| value != "0")
    .unwrap_or(true)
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
    println!(
      "{layer}: {total} constructs, {} commands",
      gerber.commands.len()
    );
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
  let gerber = cam_gerber::parse(include_str!(
    "../../../../fixtures/gerber/pour-with-clears.gbr"
  ))
  .expect("the polarity fixture parses");
  let (mut batches, clears) = construct_structure(&gerber);
  batches.sort_unstable();
  assert_eq!(count_constructs(&gerber), 4);
  assert_eq!(batches, vec![1]);
  assert_eq!(clears, 3);
}
/// What production reports for the whole `kicad-4l-pours/silk-top` layer (task 122 L10/L14): its
/// polygon and point counts, and the area they draw.
///
/// These are the guard, not a table to fill in: a replica that does not land on all three is not the
/// tree this crate builds, and whatever it says about vertices and seconds is about some other tree.
/// The figures were measured, so they are the specification.
const SILK_TOP: (&str, usize, usize, f64) =
  ("kicad-4l-pours/silk-top", 1_824, 58_333, 3_248.033685046193);

/// The tolerance a summed area is compared at, the one the corpus harness compares at
/// (`cam-geom/tests/parity.rs`, `RELATIVE_EPSILON`): an area is a sum of signed `f64` contour areas,
/// so the last place of it is the arithmetic's, not the geometry's, and two runs that draw the same
/// region can differ in it.
const RELATIVE_EPSILON: f64 = 1e-9;

/// Whether two sums of areas are the same area at [`RELATIVE_EPSILON`].
fn close(left: f64, right: f64) -> bool {
  if left == right {
    return true;
  }
  let scale = left.abs().max(right.abs());
  (left - right).abs() <= RELATIVE_EPSILON * scale
}

/// The points a region is drawn with, and the contours it is held in — the two counts its memory is
/// made of, at the sizes the region types give them (24 bytes a vertex, 32 bytes a contour).
fn footprint(region: &Region, tolerance: TolerancePolicy) -> (usize, usize) {
  let points = region
    .boundaries
    .iter()
    .map(|boundary| boundary.tessellate(tolerance).len())
    .sum();
  (points, region.boundaries.len())
}

/// What each depth of the trees production builds produces, and how much of it is live at once.
///
/// Depth is the absolute level: a node at depth `d` covers `2^d` constructs. Depth 0 is the batch,
/// which the pass already holds before any union and which is recorded once — with the reuse a
/// re-entered level is not recomputed, so its nodes are not counted again. A deeper depth is the
/// regions the merges at that span *produce*, summed over every tree the recovery builds. An odd tail
/// produces nothing at the next depth: it is the same region moved up a level, so it is counted once,
/// where it was made.
///
/// The cumulative bytes of that table are the work the pass does, not the memory it holds at any one
/// moment. The memory is [`Levels::peak_bytes`]: the most merged geometry that is live at once, which
/// is what a concrete reuse design actually pays (task 122 S8). The batch is not part of it — the
/// pass already holds the batch in the hand — so the figure is the cache a reuse adds.
#[derive(Default)]
struct Levels {
  /// Nodes produced at each depth.
  nodes: Vec<usize>,
  /// Points those nodes are drawn with.
  points: Vec<usize>,
  /// Contours those nodes are held in.
  contours: Vec<usize>,
  /// Seconds the merges of each depth took.
  seconds: Vec<f64>,
  /// Seconds the halves' merges took. The batch side's are the rest of [`Levels::seconds`], and the
  /// two are kept apart so the split of the tree count can be read against the split of the cost and
  /// not only against itself (task 122 S12).
  halving_seconds: f64,
  /// Seconds this instrument spent counting points. It is measurement overhead, not the pass's, and
  /// it is subtracted from the applies' share rather than being reported as part of them.
  tally_seconds: f64,
  /// How many trees the descent built, split by which division built them. A batch that composes is
  /// one tree on the batch side; a refusal continues the abandoned tree's levels and divides the run,
  /// so every part is a tree of its own; and an operand the *image* refuses is divided in half, whose
  /// halves are trees of the halving side (task 122 S12).
  trees: TreeSides,
  /// Bytes of the merged nodes and operands currently alive. Only a tree that finished returns this to
  /// zero: a refusal carries the operands its recovery had already built out in the `Refusal`, so a
  /// refused rung keeps them counted instead of dropping them here, and the zero-live invariant is
  /// asserted on a composed rung only ([`measure_levels`]).
  live_bytes: usize,
  /// The largest [`Levels::live_bytes`] reached.
  peak_bytes: usize,
}

impl Levels {
  /// Record `region` as a node produced at `depth`, and return the bytes it holds.
  fn record(&mut self, depth: usize, region: &Region, tolerance: TolerancePolicy) -> usize {
    let started = Instant::now();
    let (points, contours) = footprint(region, tolerance);
    self.tally_seconds += started.elapsed().as_secs_f64();
    self.grow(depth);
    self.nodes[depth] += 1;
    self.points[depth] += points;
    self.contours[depth] += contours;
    points * 24 + contours * 32
  }

  /// Count `bytes` of a node or operand as live, and remember the peak.
  fn spend(&mut self, bytes: usize) {
    self.live_bytes += bytes;
    self.peak_bytes = self.peak_bytes.max(self.live_bytes);
  }

  /// Drop `bytes` of a node or operand that is no longer alive.
  fn free(&mut self, bytes: usize) {
    assert!(
      self.live_bytes >= bytes,
      "the memory accounting freed {bytes} bytes with only {} live",
      self.live_bytes
    );
    self.live_bytes -= bytes;
  }

  fn grow(&mut self, depth: usize) {
    while self.nodes.len() <= depth {
      self.nodes.push(0);
      self.points.push(0);
      self.contours.push(0);
      self.seconds.push(0.0);
    }
  }

  /// Seconds the whole tree took, over every tree the descent built.
  fn total_seconds(&self) -> f64 {
    self.seconds.iter().sum()
  }
}

/// The region production builds for one construct of the layer, and nothing when its own shape could
/// not be built.
///
/// The builder of a construct reads exactly three things outside the construct's own commands: the
/// point it draws from, the aperture it draws with, and the tolerance. Those three are the whole
/// state, so a window carrying them builds the region the batch holds — which is why this asks the
/// public image entry point instead of re-deriving a capsule, a swept rectangle or an obround by
/// hand: a second derivation would compose a different shape to measure.
fn construct_region(
  window: &mut Gerber,
  aperture: Option<u32>,
  current: Option<Point2>,
  construct: &[Command],
  tolerance: TolerancePolicy,
) -> Option<Region> {
  let mut commands = Vec::with_capacity(construct.len() + 2);
  if let Some(code) = aperture {
    commands.push(Command::SelectAperture(code));
  }
  if let Some(to) = current {
    commands.push(Command::Move { to });
  }
  commands.extend_from_slice(construct);
  window.commands = commands;
  let (region, skipped) = window.image_reporting(tolerance).unwrap_or_else(|error| {
    panic!("one construct of the layer is a valid file on its own: {error}")
  });
  if skipped.is_empty() {
    Some(region)
  } else {
    None
  }
}

/// The dark batch production composes for a layer: one region per construct, in the layer's own
/// order, each carrying the index of the command that finished it — which is what a refusal names —
/// and none for a construct whose own shape could not be built, because the reader skips it and the
/// batch counts what it applied.
///
/// What counts as a construct is what [`count_constructs`] counts: a stroke or a flash outside a
/// region, and one `G36`..`G37` region however many edges it is drawn with. `constructs` truncates the
/// batch to the first that many constructs of the layer, so a rung is the layer's own material in the
/// layer's own order.
fn batch_of(
  gerber: &Gerber,
  constructs: usize,
  tolerance: TolerancePolicy,
) -> Vec<(usize, Region)> {
  let mut window = gerber.clone();
  let mut batch = Vec::new();
  let (mut current, mut aperture) = (None, None);
  let mut seen = 0_usize;
  let mut index = 0_usize;
  while index < gerber.commands.len() && seen < constructs {
    match gerber.commands[index] {
      Command::Move { to } => {
        current = Some(to);
        index += 1;
      }
      Command::SelectAperture(code) => {
        aperture = Some(code);
        index += 1;
      }
      Command::Polarity(_) => index += 1,
      Command::RegionBegin => {
        let mut end = index + 1;
        while end < gerber.commands.len() && !matches!(gerber.commands[end], Command::RegionEnd) {
          end += 1;
        }
        let finished = end.min(gerber.commands.len() - 1);
        let span = &gerber.commands[index..=finished];
        if let Some(region) = construct_region(&mut window, aperture, current, span, tolerance) {
          batch.push((finished, region));
        }
        for command in span {
          match command {
            Command::Move { to } | Command::Line { to } | Command::Arc { to, .. } => {
              current = Some(*to)
            }
            _ => {}
          }
        }
        index = finished + 1;
        seen += 1;
      }
      Command::Line { to } | Command::Arc { to, .. } => {
        let span = &gerber.commands[index..index + 1];
        if let Some(region) = construct_region(&mut window, aperture, current, span, tolerance) {
          batch.push((index, region));
        }
        current = Some(to);
        index += 1;
        seen += 1;
      }
      Command::Flash { .. } => {
        let span = &gerber.commands[index..index + 1];
        if let Some(region) = construct_region(&mut window, aperture, current, span, tolerance) {
          batch.push((index, region));
        }
        index += 1;
        seen += 1;
      }
      Command::RegionEnd => panic!("command {index}: a region ends outside a region"),
    }
  }
  batch
}

/// One union of the tree, performed the way `combine_into` performs it: `Combined::Empty` is an
/// answer and not a failure, so it is the empty region, and a refusal names the command the operand
/// came from, as production's does.
fn union_of(
  a: &Region,
  b: &Region,
  tolerance: TolerancePolicy,
  index: usize,
) -> Result<Region, String> {
  match combine(a, b, BooleanOp::Union, tolerance) {
    Ok(Combined::Empty) => Region::new(Vec::new()).map_err(|error| error.to_string()),
    Ok(Combined::Region { region, .. }) => Ok(region),
    Err(error) => Err(format!(
      "command {index}: polarity could not be applied: {error}"
    )),
  }
}

/// A node of one level of the replica: the region, the command index it names, and the bytes it
/// holds (zero while it is a borrowed leaf of the batch).
struct Node<'a> {
  index: usize,
  region: Cow<'a, Region>,
  bytes: usize,
}

/// One level of the replica, with the run of the batch it covers. The fields are the ones production's
/// `Level` carries, because the reuse is only faithful if the replica starts each part at the same
/// depth production does.
struct Level<'a> {
  base: usize,
  span: usize,
  end: usize,
  nodes: Vec<Node<'a>>,
}

impl<'a> Level<'a> {
  fn from_batch(batch: &'a [(usize, Region)]) -> Self {
    Level {
      base: 0,
      span: 1,
      end: batch.len(),
      nodes: batch
        .iter()
        .map(|(index, region)| Node {
          index: *index,
          region: Cow::Borrowed(region),
          bytes: 0,
        })
        .collect(),
    }
  }
}

/// A merge the replica's tree refused, divided into the four parts production continues from: the
/// level above the run before the pair, the pair's two completed nodes, and the rest of the level.
struct Refusal<'a> {
  before: Level<'a>,
  first: Level<'a>,
  second: Level<'a>,
  after: Level<'a>,
}

/// The balanced pairwise tree `union_all` builds, merge for merge, continued from the deepest level
/// the caller has.
///
/// Consecutive operands of a level are merged, an odd tail is carried to the next level untouched, and
/// a refused merge is reported with the four parts of the run it was about. Every node a merge
/// produces is recorded at its absolute depth and spends its bytes; the two operands it consumed are
/// freed. A refusal carries its parts out instead of dropping them, so the recovery does not recompute
/// a level the abandoned tree had already built (task 122 S9).
fn union_all<'a>(
  level: Level<'a>,
  tolerance: TolerancePolicy,
  levels: &mut Levels,
  halving: bool,
) -> Result<(Region, usize), Refusal<'a>> {
  if halving {
    levels.trees.halving += 1;
  } else {
    levels.trees.batch += 1;
  }
  let Level {
    base,
    mut span,
    end,
    mut nodes,
  } = level;
  while nodes.len() > 1 {
    let depth = span.trailing_zeros() as usize + 1;
    let mut next: Vec<Node<'a>> = Vec::with_capacity(nodes.len().div_ceil(2));
    let mut it = nodes.into_iter().enumerate();
    while let Some((position, a)) = it.next() {
      match it.next() {
        Some((_, b)) => {
          let started = Instant::now();
          let merged = union_of(&a.region, &b.region, tolerance, a.index);
          levels.grow(depth);
          let elapsed = started.elapsed().as_secs_f64();
          levels.seconds[depth] += elapsed;
          if halving {
            levels.halving_seconds += elapsed;
          }
          match merged {
            Ok(region) => {
              let bytes = levels.record(depth, &region, tolerance);
              levels.free(a.bytes);
              levels.free(b.bytes);
              levels.spend(bytes);
              next.push(Node {
                index: a.index,
                region: Cow::Owned(region),
                bytes,
              });
            }
            Err(_) => {
              let before_end = base + position * span;
              let middle = before_end + span;
              let after_end = (middle + span).min(end);
              let after_nodes: Vec<Node<'a>> = it.map(|(_, node)| node).collect();
              return Err(Refusal {
                before: Level {
                  base,
                  span: span * 2,
                  end: before_end,
                  nodes: next,
                },
                first: Level {
                  base: before_end,
                  span,
                  end: middle,
                  nodes: vec![a],
                },
                second: Level {
                  base: middle,
                  span,
                  end: after_end,
                  nodes: vec![b],
                },
                after: Level {
                  base: after_end,
                  span,
                  end,
                  nodes: after_nodes,
                },
              });
            }
          }
        }
        // The odd tail is carried to the next level as it is, index and all, as `union_all` carries
        // it.
        None => next.push(a),
      }
    }
    nodes = next;
    span *= 2;
  }
  Ok(
    nodes
      .into_iter()
      .next()
      .map(|node| (node.region.into_owned(), node.bytes))
      .unwrap_or_else(|| {
        (
          Region::new(Vec::new()).expect("an empty region is representable"),
          0,
        )
      }),
  )
}

/// The bytes a level's nodes hold, which is what the old design drops when it abandons a tree.
fn level_bytes(level: &Level<'_>) -> usize {
  level.nodes.iter().map(|node| node.bytes).sum()
}

/// One operand of a run: a contiguous slice of the batch, what that slice unions to, and the bytes the
/// region holds while it waits to be applied.
struct Operand<'a> {
  start: usize,
  end: usize,
  index: usize,
  region: Cow<'a, Region>,
  bytes: usize,
}

/// Union a run of the batch as a tree, dividing it only where the kernel refuses a merge, exactly as
/// `union_run` divides it and drains the parts in the same order.
fn union_run<'a>(
  batch: &'a [(usize, Region)],
  tolerance: TolerancePolicy,
  levels: &mut Levels,
  reuse: bool,
  halving: bool,
  operands: &mut Vec<Operand<'a>>,
) {
  let mut pending: Vec<Level<'a>> = vec![Level::from_batch(batch)];
  while let Some(level) = pending.pop() {
    if level.nodes.is_empty() {
      continue;
    }
    if level.nodes.len() == 1 {
      let start = level.base;
      let end = level.end;
      let Some(node) = level.nodes.into_iter().next() else {
        continue;
      };
      operands.push(Operand {
        start,
        end,
        index: node.index,
        region: node.region,
        bytes: node.bytes,
      });
      continue;
    }
    let start = level.base;
    let end = level.end;
    let index = level.nodes[0].index;
    match union_all(level, tolerance, levels, halving) {
      Ok((region, bytes)) => operands.push(Operand {
        start,
        end,
        index,
        region: Cow::Owned(region),
        bytes,
      }),
      Err(refusal) if reuse => {
        pending.push(refusal.after);
        pending.push(refusal.second);
        pending.push(refusal.first);
        pending.push(refusal.before);
      }
      Err(refusal) => {
        // The design before T6: the abandoned tree is dropped and each part is rebuilt from its
        // leaves. Free what the refusal built, then hand the four sub-runs to the tree again.
        let parts = [refusal.after, refusal.second, refusal.first, refusal.before];
        let freed: usize = parts.iter().map(level_bytes).sum();
        levels.free(freed);
        for part in parts {
          let mut leaves = Level::from_batch(&batch[part.base..part.end]);
          leaves.base = part.base;
          leaves.end = part.end;
          pending.push(leaves);
        }
      }
    }
  }
}

/// Apply a run of dark constructs to the image, dividing an operand the image refuses into halves —
/// the division `apply_run` uses, and the one that has nothing to go on beyond the refusal itself.
fn apply_run(
  image: Region,
  batch: &[(usize, Region)],
  tolerance: TolerancePolicy,
  levels: &mut Levels,
  reuse: bool,
  halving: bool,
) -> Result<Region, String> {
  if batch.is_empty() {
    return Ok(image);
  }
  if let [(index, region)] = batch {
    return union_of(&image, region, tolerance, *index);
  }
  let mut operands: Vec<Operand<'_>> = Vec::new();
  union_run(batch, tolerance, levels, reuse, halving, &mut operands);
  let mut current = image;
  for operand in operands {
    let region = operand.region.into_owned();
    let bytes = operand.bytes;
    match union_of(&current, &region, tolerance, operand.index) {
      Ok(merged) => {
        current = merged;
        levels.free(bytes);
      }
      Err(error) => {
        let run = &batch[operand.start..operand.end];
        if run.len() < 2 {
          return Err(error);
        }
        let middle = run.len() / 2;
        current = apply_run(current, &run[..middle], tolerance, levels, reuse, true)?;
        current = apply_run(current, &run[middle..], tolerance, levels, reuse, true)?;
        levels.free(bytes);
      }
    }
  }
  Ok(current)
}

/// One line of a rung: formatted once, kept in the rung's value, and handed to the caller's sink.
///
/// The two halves cannot drift apart because both are fed from this one place: the value is what a
/// test asserts on, and the sink is what makes the same text visible while the rung is still running
/// (see [`measure_levels`] for why that matters).
fn report(emit: &mut dyn FnMut(&str), lines: &mut Vec<String>, line: String) {
  emit(line.as_str());
  lines.push(line);
}

/// The region one rung composed, in the three figures the equivalence guard compares.
///
/// Named fields instead of an `Option<(usize, usize, f64)>`: two of the three are `usize`, so a
/// positional payload lets a polygon/point swap type-check and leaves only the `SILK_TOP` assertions
/// to catch it (task 122 S7, L30 R2-001).
struct Composed {
  polygons: usize,
  points: usize,
  area: f64,
}

/// What one rung of the level instrument produced, and the lines it prints for it.
///
/// Each line is printed as it becomes true and kept as a value besides, so the rung is observable while
/// it runs and assertable after: the documented `kicad-4l-pours/silk-bottom` run refuses, and a refusal
/// is a result to report, not a panic at the instrument's own invariant (task 122 S7, defect R3-001).
struct Rung {
  /// The lines the instrument prints for the rung, in order, exactly as it printed them.
  lines: Vec<String>,
  /// The region the rung composed, and `None` when its tree refused.
  composed: Option<Composed>,
}

/// One rung of the level instrument: the prefix's batch, the tree production builds over it level by
/// level, and the lines the instrument prints for it.
///
/// Every line is formatted once, handed to `emit` the moment it becomes true, and kept in
/// [`Rung::lines`] so the returned value is exactly the text the run printed. The emitter exists
/// because both halves of that have to hold on a rung that takes tens of seconds or fails: the batch
/// line has to be on screen before the tree starts instead of arriving with the lines that are only
/// known once it ends, and a rung that panics at the instrument's own assertion — as the refusal run
/// used to, and as any new invariant would — still leaves the lines it had already emitted on screen
/// instead of dying silently. Those lines name the construct count and the level depths, **not the
/// layer**: a layer inside them would break the pin's equality with [`Rung::lines`], so naming the
/// layer is the caller's job, and [`measure_the_union_tree_by_level`] does it before each rung starts.
/// The kept copy is what a test asserts on, because a test cannot read back a `println!`.
///
/// The outcome is read before the zero-live invariant is asked about, because the two do not hold on
/// the same rungs. A refusal carries the operands its recovery had already built out in the
/// `Refusal`, so a refused rung legitimately keeps [`Levels::live_bytes`] nonzero; only a tree that
/// finished owes every node and operand dropped. Asserting the invariant first panicked on exactly the
/// run the layer's documentation claims — `kicad-4l-pours/silk-bottom` refuses — and reported the
/// instrument instead of the refusal (task 122 S7, defect R3-001).
fn measure_levels(
  gerber: &Gerber,
  constructs: usize,
  tolerance: TolerancePolicy,
  reuse: bool,
  emit: &mut dyn FnMut(&str),
) -> Rung {
  let mut lines = Vec::new();
  let started = Instant::now();
  let batch = batch_of(gerber, constructs, tolerance);
  let built = started.elapsed().as_secs_f64();
  report(
    emit,
    &mut lines,
    format!(
      "{constructs} constructs: batch of {} regions in {built:.3} s",
      batch.len()
    ),
  );
  let empty = Region::new(Vec::new()).expect("an empty region is representable");
  let mut levels = Levels::default();
  // The batch is held once, not once per tree: a part that starts from an already-computed level
  // does not re-record the leaves below it.
  for (_, region) in &batch {
    levels.record(0, region, tolerance);
  }
  let started = Instant::now();
  let outcome = apply_run(empty, &batch, tolerance, &mut levels, reuse, false);
  let total_seconds = started.elapsed().as_secs_f64();
  let tree_seconds = levels.total_seconds();
  let region = match outcome {
    Ok(region) => region,
    Err(error) => {
      report(
        emit,
        &mut lines,
        format!("{constructs} constructs: refused: {error}"),
      );
      return Rung {
        lines,
        composed: None,
      };
    }
  };
  assert_eq!(
    levels.live_bytes, 0,
    "every node and operand the pass builds is dropped by the time it ends"
  );
  let side_seconds = (
    tree_seconds - levels.halving_seconds,
    levels.halving_seconds,
  );
  let area: f64 = region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum();
  let (points, contours) = footprint(&region, tolerance);
  let mut cumulated_points = 0_usize;
  let mut cumulated_contours = 0_usize;
  let mut cumulated_seconds = 0.0_f64;
  for depth in 0..levels.nodes.len() {
    cumulated_points += levels.points[depth];
    cumulated_contours += levels.contours[depth];
    cumulated_seconds += levels.seconds[depth];
    report(
      emit,
      &mut lines,
      format!(
        "level {depth}: nodes={}, points={}, contours={}, cumulated_points={cumulated_points}, cumulated_contours={cumulated_contours} ({:.3} s), cumulated {cumulated_seconds:.3} s, cumulated_bytes={}",
        levels.nodes[depth],
        levels.points[depth],
        levels.contours[depth],
        levels.seconds[depth],
        cumulated_points * 24 + cumulated_contours * 32
      ),
    );
  }
  report(
    emit,
    &mut lines,
    format!(
      "whole tree (reuse={reuse}): {} levels over {} trees ({}/{} batch/halving), {cumulated_points} points over all levels, merges {:.3} s ({:.3} batch / {:.3} halving); applies {:.3} s; total {total_seconds:.3} s; peak_bytes={} ({:.1} MiB)",
      levels.nodes.len(),
      levels.trees.total(),
      levels.trees.batch,
      levels.trees.halving,
      tree_seconds,
      side_seconds.0,
      side_seconds.1,
      total_seconds - tree_seconds - levels.tally_seconds,
      levels.peak_bytes,
      levels.peak_bytes as f64 / (1024.0 * 1024.0)
    ),
  );
  report(
    emit,
    &mut lines,
    format!(
      "{constructs} constructs: polygons={}, points={points}, contours={contours}, area={area:.12}",
      region.boundaries.len()
    ),
  );
  Rung {
    lines,
    composed: Some(Composed {
      polygons: region.boundaries.len(),
      points,
      area,
    }),
  }
}

/// The equivalence guard, then what the tree carries at each level, and the peak of what it holds.
///
/// Production reports 1,824 polygons, 58,333 points and 3,248.033685046193 mm² for the whole
/// `kicad-4l-pours/silk-top` layer. The replica has to land on all three before any per-level number
/// from it means anything: a replica that composes a different region is a replica of a tree the code
/// does not build, and the vertex totals it prints would be the memory of that tree instead.
///
/// Depth is the absolute level of a node: depth 0 is the batch, recorded once, and depth `d` holds the
/// nodes covering `2^d` constructs. The cumulative bytes column is the geometry the recovery
/// *produces*, summed over the trees it builds; the peak is the most of it that is live at one moment,
/// which is what a reuse of the intermediate regions actually costs (task 122 S8). A design that keeps
/// only the current level's nodes must peak near that level's bytes, not near the cumulative sum and
/// not near the 40-70 MB L12 guessed at.
///
/// `SIZES` counts parsed constructs, as in [`measure_the_union_tree_by_truncation`], so the whole
/// layer is `SIZES=10345`:
///
/// ```text
/// SIZES=10345 LAYERS=kicad-4l-pours/silk-top \
///   cargo test -p cam-gerber --release --test union_tree_cost measure_the_union_tree_by_level \
///   -- --ignored --nocapture
/// ```
///
/// A level's seconds are the merges that produced it, so the sum is the tree's cost and not the
/// applies', which are printed beside it. The tree count is printed beside both: the recovery's parts
/// are trees of their own, and a part that starts from the nodes the abandoned tree built does not pay
/// the levels below it again (task 122 S9). The count is printed **split by side** — the trees a run of
/// the batch cost, and the trees an image refusal's halves cost — with the merges of each side beside
/// it, because a total cannot say which division is the cost (task 122 S12). The replica is the
/// instrument that answers it: the split it prints for `kicad-4l-pours/silk-top` is the one
/// `Gerber::image_trees_by_side` reports for the layer.
///
/// A rung whose tree refuses prints its refusal — command and reason, as production's `union_all` names
/// them — and is not held to the zero-live invariant, which is [`measure_levels`]'s business and the
/// reason the `kicad-4l-pours/silk-bottom` rung below is a report instead of a panic (task 122 S7).
///
/// Every rung is preceded by a header naming the layer and the rung's construct count. The rung's own
/// lines carry no layer — a layer inside them would break the pin's equality with `Rung::lines` — so the
/// header is what keeps a rung that panics inside attributable: the layer is on screen because it was
/// printed before the rung started (task 122 S7, defect R2-001).
#[test]
#[ignore = "reproduces the whole tree level by level over a whole layer (tens of seconds in release); run with --ignored --nocapture"]
fn measure_the_union_tree_by_level() {
  let tolerance = TolerancePolicy::standard();
  let reuse = reuse();
  for layer in layers() {
    let text = corpus(&format!("{layer}.gbr"));
    let gerber = cam_gerber::parse(&text).expect("the layer parses");
    let total = count_constructs(&gerber);
    let (batches, clears) = construct_structure(&gerber);
    assert!(
      batches.len() == 1 && clears == 0,
      "{layer}: the replica models one dark batch, and this layer is {} of them with {clears} clear constructs",
      batches.len()
    );
    println!(
      "{layer}: {total} constructs, {} commands, one dark batch of applied constructs",
      gerber.commands.len()
    );
    for constructs in sizes() {
      if constructs > total {
        println!("{constructs} constructs: skipped, the layer has {total}");
        continue;
      }
      println!("{layer}: rung of {constructs} constructs");
      let rung = measure_levels(&gerber, constructs, tolerance, reuse, &mut |line: &str| {
        println!("{line}")
      });
      if let Some(Composed {
        polygons,
        points,
        area,
      }) = rung.composed
      {
        if layer == SILK_TOP.0 && constructs == total {
          assert!(
            close(area, SILK_TOP.3),
            "the replica's region is not the layer's: area {area:.12} against {:.12}",
            SILK_TOP.3
          );
          assert_eq!(
            polygons, SILK_TOP.1,
            "the replica does not reproduce the layer's polygon count"
          );
          assert_eq!(
            points, SILK_TOP.2,
            "the replica does not reproduce the layer's point count"
          );
        }
      }
    }
  }
}

/// The instrument's documented `silk-bottom` refusal is printed, not turned into a panic (defect
/// R3-001).
///
/// `kicad-4l-pours/silk-bottom` refuses, and a refusal leaves the level counters live because the
/// recovery carries the operands it had built out in its `Refusal`. The instrument asserted the
/// zero-live invariant before it read the outcome, so the documented refusal run panicked at its own
/// assertion and never printed the refusal it exists to document.
///
/// 4,096 constructs is the smallest rung of the layer that reaches the refusal (2,048 composes); it
/// costs ~22 s in release, which is why it carries a test cost note rather than running by default.
///
/// The sink is recorded, not a no-op: the refusal line has to be among the lines the sink received, it
/// has to be the last of them, and what it received has to be exactly `Rung::lines`. Reading the
/// returned value alone leaves the `Err` branch's emission unproved — a branch that keeps the refusal
/// line but stops calling `report` passes it — and the emission is the half the documented run exists
/// for (defects R2-002 and R3-001).
#[test]
#[ignore = "drives 4,096 constructs of silk-bottom to its refusal (~22 s in release); run with --ignored --nocapture"]
fn the_level_instrument_prints_the_refusal_instead_of_panicking() {
  let layer = "kicad-4l-pours/silk-bottom";
  let constructs = 4_096_usize;
  let text = corpus(&format!("{layer}.gbr"));
  let gerber = cam_gerber::parse(&text).expect("the layer parses");
  let mut emitted: Vec<String> = Vec::new();
  let rung = measure_levels(
    &gerber,
    constructs,
    TolerancePolicy::standard(),
    true,
    &mut |line: &str| emitted.push(line.to_owned()),
  );
  assert!(
    rung.composed.is_none(),
    "{layer} refuses at {constructs} constructs, so the rung must report a refusal"
  );
  let refusal = rung
    .lines
    .iter()
    .find(|line| line.contains("refused:"))
    .unwrap_or_else(|| {
      panic!(
        "the rung composed nothing and printed no refusal: {:?}",
        rung.lines
      )
    });
  assert!(
    refusal.starts_with("4096 constructs: refused: command 32670: "),
    "the refusal has to name the rung and the construct the replica refuses at (task 122 S8): {refusal}"
  );
  assert!(
    refusal.contains("the arrangement revisits a piece"),
    "the refusal has to carry the kernel's reason: {refusal}"
  );
  // The refusal has to reach the sink at the moment it becomes true, and the sink has to receive the
  // value's lines and nothing else. Reading `Rung::lines` alone passes on an `Err` branch that returns
  // the refusal line but never calls `report`, and a sink that receives the refusal anywhere but last
  // is a rung that kept printing after it was already refused (defects R2-002 and R3-001).
  assert!(
    emitted.iter().any(|line| line == refusal),
    "the sink has to receive the refusal line itself, not only keep it in the value: {emitted:?}"
  );
  assert_eq!(
    emitted.last(),
    Some(refusal),
    "the sink has to receive the refusal line last, after every line that came before it: {emitted:?}"
  );
  assert_eq!(
    emitted, rung.lines,
    "the sink has to receive exactly the lines the rung returns, in the same order"
  );
}

/// The least share of the batch-line-to-last-line interval that
/// [`the_level_instrument_emits_every_line_it_returns`] accepts between the batch line and the first
/// line the tree produces, which is what tells emission as the rung runs from a flush at its end
/// (defects R3-002 and L33 R3-001).
///
/// The bound is a **fraction** of the interval the gap is supposed to prove, not of the whole
/// `measure_levels` call and not an absolute duration. The batch line is emitted as soon as the batch
/// is built and the first level line only once the tree ends, so the gap *is* the tree's cost, and the
/// interval from the batch line to the last line is that same tree plus the lines that end it: a run
/// that emits while it works spends all of it between the two. Both grow and shrink together with the
/// build, so a faster build (or a timer that reports finer) moves the gap and the interval, not their
/// ratio. The whole-call elapsed time also spans the batch build before the first timestamp and the
/// return after the last, so a scheduler pause there would inflate the floor without widening the gap
/// and fail an intact emission; those two intervals are outside what this assertion proves and are
/// not part of the denominator (task 122 L33 R3-001).
///
/// Measured on a 32-construct rung of `kicad-4l-pours/silk-bottom`, gap between the first two lines the
/// sink receives over the batch-line-to-last-line interval: **0.9993–0.9995** in release (9.4–11.0 ms of
/// 9.4–11.0 ms) and **0.99991–0.99992** unoptimized (86.1–92.3 ms of 86.1–92.3 ms) with the emission
/// intact, against **0.18–0.29** in release (109–178 ns of 603–743 ns) and **0.19–0.43** unoptimized
/// (172–589 ns of 0.92–1.37 µs) for a run that collects every line and emits them in one block just
/// before returning. The bound sits between them: 1.7× below the emitting implementation's smallest
/// ratio and 1.4× above the buffered one's largest, so the buffered design fails while the intact
/// emission keeps a multiplicative margin. The gap the bound reads is still a one-sided clock reading:
/// a pause between the first and last emitted line of the tail would have to reach ~7 ms (from the
/// measured ~6 µs) to pull the intact ratio down to the bound.
const BATCH_BEFORE_TREE_FRACTION: f64 = 0.6;

/// The instrument prints every line it returns, as it produces it, and the two cannot drift apart
/// (defects R3-001 and R3-002).
///
/// A rung of a whole layer takes tens of seconds, so the batch line has to be on screen before the
/// tree starts rather than arriving with the per-level lines that are only known once it ends.
/// Buffering the lines into a value and letting the caller print them afterwards broke that while the
/// value stayed assertable.
///
/// Three assertions, and the third is the one that separates the two designs. The sink must receive the
/// batch line first; it must receive exactly the lines the rung returns in the same order (a line
/// formatted twice, kept but not emitted, or emitted but not kept fails that); and the gap between the
/// first and second line it receives must clear [`BATCH_BEFORE_TREE_FRACTION`] of the interval from
/// the batch line to the last line. Order and content alone accept a run that collects every line and
/// emits them in one block just before returning — only the moment of emission tells the two apart, and
/// that is what the fraction reads: the second line is the first level's, which is only known once the
/// tree has run.
///
/// The first two assertions are exact; the third is a one-sided clock bound, relative to the interval
/// that proves the emission so that the build's speed cancels out, and its doc carries the measured
/// ratios and the margin. The layer is deliberately not part of the emission: the caller names it
/// before each rung starts, and a layer inside these lines would break the equality with
/// [`Rung::lines`] (defect R2-001).
///
/// Cost: 32 constructs of `kicad-4l-pours/silk-bottom` is the rung measured above, ~0.03 s in release
/// and ~0.3 s unoptimized, and the ratio holds in both profiles, so it needs no `#[ignore]`.
#[test]
fn the_level_instrument_emits_every_line_it_returns() {
  let layer = "kicad-4l-pours/silk-bottom";
  let constructs = 32_usize;
  let text = corpus(&format!("{layer}.gbr"));
  let gerber = cam_gerber::parse(&text).expect("the layer parses");
  let mut emitted: Vec<String> = Vec::new();
  let mut emitted_at: Vec<Instant> = Vec::new();
  let rung = measure_levels(
    &gerber,
    constructs,
    TolerancePolicy::standard(),
    true,
    &mut |line: &str| {
      emitted.push(line.to_owned());
      emitted_at.push(Instant::now());
    },
  );
  assert!(
    rung.composed.is_some(),
    "{constructs} constructs of {layer} compose, so the pinned rung measures a tree"
  );
  assert!(
    emitted
      .first()
      .is_some_and(|line| line.starts_with("32 constructs: batch of 32 regions in ")),
    "the sink has to receive the batch line first, before the tree's own lines: {emitted:?}"
  );
  assert_eq!(
    emitted, rung.lines,
    "the sink has to receive exactly the lines the rung returns, in the same order"
  );
  let gap = emitted_at
    .get(1)
    .zip(emitted_at.first())
    .map(|(second, first)| second.duration_since(*first));
  // The denominator is the interval the gap is a part of: from the batch line to the last line the
  // rung emits, which is the time the tree is being built. `measure_levels`'s total elapsed also
  // spans the batch build before the first timestamp and the return after the last, so a pause or slow
  // work there would inflate the floor without widening the gap and fail an intact emission (task 122
  // L33 R3-001).
  let span = emitted_at
    .last()
    .zip(emitted_at.first())
    .map(|(last, first)| last.duration_since(*first));
  let floor = span.map_or(Duration::ZERO, |span| {
    span.mul_f64(BATCH_BEFORE_TREE_FRACTION)
  });
  assert!(
    gap.zip(span).is_some_and(|(gap, span)| gap >= span.mul_f64(BATCH_BEFORE_TREE_FRACTION)),
    "the batch line has to reach the sink before the tree runs, not be flushed with the lines that are \
     only known once it ends: the first two lines are {gap:?} apart ({:.1e} of the batch-to-last-line \
     interval), against a bound of {floor:?} ({BATCH_BEFORE_TREE_FRACTION:.2} of that {span:?}) — a run \
     that buffers every line and emits them in one block at the end leaves a few hundred nanoseconds \
     here and spends the rest of the flush microseconds later, far below the bound",
    gap.zip(span).map_or(f64::NAN, |(gap, span)| gap.as_secs_f64() / span.as_secs_f64())
  );
}
