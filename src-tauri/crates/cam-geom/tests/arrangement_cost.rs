//! Task 122 T2 shape D: what a truncated pour costs to combine, and what indexing the two growing
//! structures did to the exponent.
//!
//! The truncation is the diagnosis' own (L5): `kicad-4l-pours/inner{1,2}.gbr` each end with one giant
//! `G36` pour. Taking its first `N` edges and closing the contour gives a region of exactly `N`
//! segments, and combining it with the empty region reaches the arrangement's own cost without a
//! rejection outside it. Both trees refuse the resulting order — the refusal is not the thing this
//! instrument measures — and the same six sizes are used before and after:
//!
//! | segments | before | after (inner1) | after (inner2) |
//! | --- | --- | --- | --- |
//! | 249 | 22.3 ms | 9.1 ms | 8.2 ms |
//! | 499 | 84.2 ms | 16.8 ms | 16.7 ms |
//! | 999 | 389.7 ms | 40.0 ms | 38.9 ms |
//! | 1999 | 1.711 s | 94.1 ms | 96.4 ms |
//! | 3999 | 9.543 s | 314.3 ms | 306.4 ms |
//! | 7999 | 59.76 s | 550.6 ms | 619.5 ms |
//!
//! Log-log slope, all six sizes: **2.27 before, 1.24 after** on `inner1`; `inner2` gave **2.50
//! before, 1.29 after**. The last four sizes (999 to 7999, where the timer is not dominated by call
//! overhead) go from **2.43** to **1.31** on `inner1`. Earlier runs of the indexed tree came out
//! 1.14-1.29, so the shape is stable and the exact wall clock is not.
//!
//! Run it with:
//!
//! ```text
//! cargo test -p cam-geom --release --test arrangement_cost -- --ignored --nocapture
//! ```

use std::path::Path;
use std::time::Instant;

use cam_geom::boolean::{combine, BooleanOp};
use cam_geom::region::Region;
use cam_geom::{Contour, Point2, TolerancePolicy};

const SIZES: [usize; 6] = [249, 499, 999, 1999, 3999, 7999];

fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The edges of the last `G36` region in the file, which is the pour both layers end with.
fn pour_points(gerber: &cam_gerber::Gerber) -> Vec<Point2> {
  let start = gerber
    .commands
    .iter()
    .rposition(|command| matches!(command, cam_gerber::Command::RegionBegin))
    .expect("the layer carries a region");
  let mut points = Vec::new();
  let mut current = None;
  for command in &gerber.commands[start..] {
    match *command {
      cam_gerber::Command::Move { to } => current = Some(to),
      cam_gerber::Command::Line { to } => {
        if points.is_empty() {
          points.push(current.expect("a current point"));
        }
        points.push(to);
        current = Some(to);
      }
      cam_gerber::Command::RegionEnd => break,
      _ => {}
    }
  }
  points
}

fn truncated(points: &[Point2], count: usize) -> Region {
  let mut points: Vec<Point2> = points.iter().copied().take(count).collect();
  if points.len() > 1 && points[0] == *points.last().expect("a non-empty prefix") {
    points.pop();
  }
  Region::new(vec![
    Contour::from_points(&points, true).expect("the prefix closes into a contour")
  ])
  .expect("the contour is a region")
}

fn slope(sizes: &[usize], seconds: &[f64]) -> f64 {
  let x: Vec<f64> = sizes.iter().map(|&size| (size as f64).ln()).collect();
  let y: Vec<f64> = seconds.iter().map(|&second| second.ln()).collect();
  let n = x.len() as f64;
  let (sx, sy) = (x.iter().sum::<f64>(), y.iter().sum::<f64>());
  let (sxx, sxy) = (
    x.iter().map(|value| value * value).sum::<f64>(),
    x.iter().zip(&y).map(|(a, b)| a * b).sum::<f64>(),
  );
  (n * sxy - sx * sy) / (n * sxx - sx * sx)
}

/// The measured cost at every truncation, per layer. The assertion is the shape, not a wall-clock pin:
/// a return to the old slope would take many times the ceiling, and the ceiling itself is generous
/// enough for a loaded machine.
#[test]
#[ignore = "measures six truncated combines per layer (~1 s in release); run with --release and --nocapture"]
fn the_truncated_combine_is_no_longer_quadratic() {
  for layer in ["kicad-4l-pours/inner1.gbr", "kicad-4l-pours/inner2.gbr"] {
    let gerber = cam_gerber::parse(&corpus(layer)).expect("the layer parses");
    let points = pour_points(&gerber);
    let mut seconds = Vec::new();
    for &count in &SIZES {
      let region = truncated(&points, count);
      let segments: usize = region
        .boundaries
        .iter()
        .map(|boundary| boundary.vertices().len())
        .sum();
      assert_eq!(
        segments, count,
        "{layer}: the truncation has {count} segments"
      );
      let started = Instant::now();
      let result = combine(
        &region,
        &Region::default(),
        BooleanOp::Union,
        TolerancePolicy::standard(),
      );
      let elapsed = started.elapsed().as_secs_f64();
      assert!(
        matches!(
          result,
          Err(cam_geom::GeomError::EditRefused { reason })
            if reason == "the arrangement revisits a piece, so its pieces cannot be chained closed"
        ),
        "{layer} at {count}: the truncation still reaches the same shape-D refusal"
      );
      seconds.push(elapsed);
      eprintln!("{layer} {count} segments: {elapsed:.6} s");
    }
    let all = slope(&SIZES, &seconds);
    let tail = slope(&SIZES[2..], &seconds[2..]);
    eprintln!("{layer}: slope {all:.2} at all six sizes, {tail:.2} from 999 to 7999");
    assert!(
      all < 1.6,
      "{layer}: the combine costs {all:.2} power of its segments, so it is quadratic again \
       (the measured indexed tree is 1.14-1.29 across runs)"
    );
  }
}
