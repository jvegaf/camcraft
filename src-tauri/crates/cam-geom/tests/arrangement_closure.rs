//! Scratch exploration: timing and bisection of the arrangement refusal at the tolerance floor.

use std::path::Path;
use std::time::Instant;

use cam_geom::TolerancePolicy;

fn corpus(name: &str) -> String {
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn explore_full_layers() {
  for name in ["kicad-2l-simple/silk-top.gbr", "kicad-2l-simple/top.gbr"] {
    let gerber = cam_gerber::parse(&corpus(name)).expect("parses");
    println!("{name}: {} commands", gerber.commands.len());
    for eps in [1.0e-6_f64, 0.01] {
      let started = Instant::now();
      let result = gerber.image_reporting(TolerancePolicy::uniform(eps));
      let elapsed = started.elapsed();
      match result {
        Ok((region, skipped)) => println!(
          "  eps {eps}: {} boundaries, {} skipped, {:?}",
          region.boundaries.len(),
          skipped.len(),
          elapsed
        ),
        Err(error) => println!("  eps {eps}: ERR {error} after {:?}", elapsed),
      }
    }
  }
}
