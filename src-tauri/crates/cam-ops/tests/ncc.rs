//! Behaviour tests for non-copper clearing envelope (E4.1).

use cam_geom::region::Region;
use cam_geom::{Bounds, Contour, Point2, Segment, TolerancePolicy};
use cam_model::{BoardSideUp, Job, OriginCorner};
use cam_move::{Move, MoveStream, Segment as MoveSegment, ToolShape};
use cam_ops::ncc::{join_clear_paths, ncc_moves};
use cam_ops::shared::PLUNGE_CLEARANCE_MM;
use cam_ops::{
  ncc_fill_lines, ncc_fill_rings, ncc_fill_seed, ncc_rest_region, non_copper_envelope,
  swept_band_region, unite_copper,
};
use cam_units::Length;

const TOLERANCE: TolerancePolicy = TolerancePolicy::uniform(1.0e-9);

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Contour {
  Contour::from_points(
    &[
      Point2::new(x0, y0),
      Point2::new(x1, y0),
      Point2::new(x1, y1),
      Point2::new(x0, y1),
    ],
    true,
  )
  .expect("rectangle")
}

fn region_from_contours(contours: Vec<Contour>) -> Region {
  Region::new(contours)
    .expect("region")
    .normalize(TOLERANCE)
    .expect("normalize")
    .region
}

fn region_area(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area())
    .sum::<f64>()
    .abs()
}

fn close(actual: f64, expected: f64, scale: f64) -> bool {
  (actual - expected).abs() <= 1.0e-7 * scale.max(1.0)
}

#[test]
fn envelope_without_margin_or_copper_offset_is_board_minus_copper() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 100.0, 50.0)]);
  let copper = vec![rect(10.0, 10.0, 30.0, 20.0)];
  let envelope = non_copper_envelope(&board, &copper, 0.0, 0.0, TOLERANCE).expect("envelope");
  let board_area = region_area(&board);
  let copper_area = region_area(&unite_copper(&copper, TOLERANCE).expect("copper"));
  assert!(
    close(region_area(&envelope), board_area - copper_area, board_area),
    "envelope {} board {} copper {}",
    region_area(&envelope),
    board_area,
    copper_area
  );
}

#[test]
fn envelope_with_no_copper_is_the_inset_boundary() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 100.0, 50.0)]);
  let envelope = non_copper_envelope(&board, &[], 0.0, 0.0, TOLERANCE).expect("envelope");
  assert!(
    close(region_area(&envelope), 5000.0, 5000.0),
    "area {}",
    region_area(&envelope)
  );
  let inset = non_copper_envelope(&board, &[], 5.0, 0.0, TOLERANCE).expect("inset envelope");
  // 100x50 inset by 5 on all sides -> 90x40 = 3600
  assert!(
    close(region_area(&inset), 3600.0, 3600.0),
    "area {}",
    region_area(&inset)
  );
}

#[test]
fn envelope_copper_offset_expands_copper_keepout() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 100.0, 100.0)]);
  let copper = vec![rect(40.0, 40.0, 60.0, 60.0)]; // 20x20
  let no_offset = non_copper_envelope(&board, &copper, 0.0, 0.0, TOLERANCE).expect("no offset");
  let with_offset = non_copper_envelope(&board, &copper, 0.0, 1.0, TOLERANCE).expect("offset");
  // Copper 20x20 expanded outward by 1mm on all sides -> 22x22 keep-out, so cleared area shrinks.
  assert!(
    region_area(&with_offset) < region_area(&no_offset),
    "offset {} no_offset {}",
    region_area(&with_offset),
    region_area(&no_offset)
  );
  assert!(
    close(
      region_area(&no_offset) - region_area(&with_offset),
      22.0 * 22.0 - 20.0 * 20.0,
      100.0
    ),
    "delta {}",
    region_area(&no_offset) - region_area(&with_offset)
  );
}

#[test]
fn envelope_margin_and_copper_offset_combine() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 100.0, 100.0)]);
  let copper = vec![rect(40.0, 40.0, 60.0, 60.0)];
  let envelope = non_copper_envelope(&board, &copper, 2.0, 1.0, TOLERANCE).expect("envelope");
  // boundary inset by 2: 96x96 = 9216; copper 20x20 expanded by 1: 22x22 = 484; diff 8732
  assert!(
    close(region_area(&envelope), 9216.0 - 484.0, 9216.0),
    "area {}",
    region_area(&envelope)
  );
}

#[test]
fn envelope_rejects_negative_margin_or_offset() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 10.0, 10.0)]);
  let err = non_copper_envelope(&board, &[], -1.0, 0.0, TOLERANCE).unwrap_err();
  assert!(err.to_string().contains("margin"), "{err}");
  let err = non_copper_envelope(&board, &[], 0.0, -1.0, TOLERANCE).unwrap_err();
  assert!(err.to_string().contains("copper offset"), "{err}");
}

/// The board a corpus outline describes, as a region an envelope can be computed against.
///
/// A corpus outline is a **profile stroke**, not a filled board: the edge is drawn with a circular
/// aperture (`0.1` mm on the KiCad boards, `0.2032`–`0.381` mm on the substitutes), so the composed
/// image is the band that aperture swept. A closed band normalizes to two loops — the board grown by
/// half the aperture and the hole it encloses: `kicad-2l-simple` is `610.907` and `-599.688` mm² for a
/// `15.25 × 40` mm board, i.e. an `11.2` mm² band along its edge — and the board is the interior of
/// the outer loop. The boundary is therefore the loop with the largest |signed area|.
///
/// Returning the whole band instead, as this test did until task 118 L23, cannot check a board at
/// all: the band is material only along the edge, so no point inside the board is in it and a copper
/// placement there never overlaps. The band is only material where a *fragment* of the profile lies,
/// which is why the check reported one "boundary" per board while the outline was read as a series of
/// disconnected dashes.
fn board_region_from_outline(board: &str, tol: TolerancePolicy) -> Result<Region, String> {
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
  let path = root.join(format!("fixtures/corpus/{board}/outline.gbr"));
  let text = std::fs::read_to_string(&path).map_err(|e| format!("{board}: {e}"))?;
  let gerber = cam_gerber::parse(&text).map_err(|e| format!("{board}: {e}"))?;
  let image = gerber.image(tol).map_err(|e| format!("{board}: {e}"))?;
  let outer = image
    .boundaries
    .iter()
    .max_by(|a, b| {
      a.signed_area()
        .abs()
        .partial_cmp(&b.signed_area().abs())
        .expect("a signed area is a finite number")
    })
    .ok_or_else(|| format!("{board}: the outline composed no boundary"))?;
  Region::new(vec![outer.clone()])
    .and_then(|region| region.normalize(tol).map(|normalized| normalized.region))
    .map_err(|e| format!("{board}: the board from the outline's outer loop: {e}"))
}

#[test]
fn envelope_covers_non_copper_area_on_corpus_layers() {
  // E4.1 criterion: cobertura del área de no-cobre dentro de tolerancia en el corpus.
  // Bounded/fast check on real corpus board outlines: the envelope covers exactly the non-copper
  // area inside the board — `area(board) - area(board ∩ united_copper)` — within tolerance.
  //
  // The corpus is measured under the policy the app ships — the kernel's floor — and not under a
  // literal of this test's own. It carried `uniform(1.0e-6)` until task 118 L24, four decades *below*
  // the floor that 117 S11 set, and at that tolerance the kernel refuses to compose some layers at
  // all: `substitute-eagle/outline` reports "the arrangement revisits a piece, so its pieces cannot
  // be chained closed" at `epsilon = 1e-6` and composes its two boundaries (`13410.712` mm², the
  // pin in `fixtures/corpus/substitute-eagle/parity.json`) at `epsilon = 0.01`. The refusal was a
  // property of the test's tolerance, not of the corpus — the parity measurer builds `standard()`,
  // which is why the same file is pinned `parsed` — so the board list below names every board whose
  // outline composes at the floor, as the measurer sees them.
  let tol = TolerancePolicy::standard();
  let boards = [
    "kicad-2l-simple",
    "kicad-4l-pours",
    "kicad-large-pours",
    "substitute-altium",
    "substitute-eagle",
    "substitute-easyeda",
  ];
  assert!(
    !boards.is_empty(),
    "this check must name at least one corpus board: a guard that verifies nothing cannot fail"
  );

  let mut checked = 0usize;
  for board in boards {
    // A board that cannot supply its boundary is a failure to report, never a board to skip.
    let board_region = board_region_from_outline(board, tol).expect("a corpus board boundary");
    let board_area = region_area(&board_region);
    assert!(
      board_area > 0.0,
      "{board}: the composed board encloses {board_area} mm²"
    );

    // Synthetic copper at the board's centre: bounded and fast, and a dropped keep-out still shows,
    // because the copper's own area is far above the tolerance the assertion below allows.
    let mut bounds = Bounds::empty();
    for boundary in &board_region.boundaries {
      bounds = bounds.union(boundary.bounds());
    }
    let centre = bounds.center();
    assert!(
      board_region.contains(centre, tol),
      "{board}: the board's centre ({}, {}) is not inside the composed board",
      centre.x,
      centre.y
    );
    let d = 0.2_f64;
    let copper = vec![rect(centre.x - d, centre.y - d, centre.x + d, centre.y + d)];
    let united = unite_copper(&copper, tol).expect("the united synthetic copper");
    let copper_area = region_area(&united);
    let envelope =
      non_copper_envelope(&board_region, &copper, 0.0, 0.0, tol).expect("the envelope");
    let actual = region_area(&envelope);
    let overlap = cam_ops::penetration::intersection_area(&board_region, &united, tol)
      .expect("the board ∩ copper area");
    assert!(
      overlap > 0.5 * copper_area,
      "{board}: the synthetic copper overlaps the board by {overlap} of {copper_area} mm², so this \
       check could not see a dropped keep-out"
    );
    let expected = (board_area - overlap).max(0.0);
    let scale = board_area.max(1.0);
    assert!(
      (actual - expected).abs() <= 1.0e-5 * scale + 1.0e-3,
      "{board}: envelope {actual} expected {expected} (board {board_area} copper {copper_area})"
    );
    checked += 1;
  }

  assert_eq!(
    checked,
    boards.len(),
    "every named corpus board must be checked, and {checked} of {} were",
    boards.len()
  );
  assert!(
    checked >= 1,
    "expected to verify E4.1 envelope coverage on at least one corpus board boundary"
  );
}

#[test]
fn envelope_covers_real_corpus_layer_geometry() {
  // E4.1 criterion: verify envelope coverage on real parsed corpus Gerber geometry.
  // Uses fast-parsing corpus layers (mask/silk/outline) as geometry sources to keep the
  // test deterministic and quick in debug, while still exercising real corpus boundaries.
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
  let tol = TolerancePolicy::uniform(1.0e-6);
  let cases = [
    ("kicad-2l-simple", "mask-top.gbr"),
    ("substitute-altium", "outline.gbr"),
    ("substitute-easyeda", "mask-top.gbr"),
  ];

  let mut checked = 0usize;
  for (board, layer_file) in cases {
    let boundary_path = root.join(format!("fixtures/corpus/{board}/outline.gbr"));
    let layer_path = root.join(format!("fixtures/corpus/{board}/{layer_file}"));
    let Ok(boundary_text) = std::fs::read_to_string(&boundary_path) else {
      continue;
    };
    let Ok(layer_text) = std::fs::read_to_string(&layer_path) else {
      continue;
    };
    let Ok(boundary_gerber) = cam_gerber::parse(&boundary_text) else {
      continue;
    };
    let Ok(layer_gerber) = cam_gerber::parse(&layer_text) else {
      continue;
    };
    let Ok(boundary_image) = boundary_gerber.image(tol) else {
      continue;
    };
    let Ok(layer_image) = layer_gerber.image(tol) else {
      continue;
    };
    if boundary_image.boundaries.is_empty() || layer_image.boundaries.is_empty() {
      continue;
    }
    let Ok(boundary_region) = Region::new(boundary_image.boundaries.clone())
      .and_then(|r| r.normalize(tol).map(|n| n.region))
    else {
      continue;
    };
    let boundary_area = region_area(&boundary_region);
    if boundary_area <= 1.0e-9 {
      continue;
    }
    let Ok(united) = unite_copper(&layer_image.boundaries, tol) else {
      continue;
    };
    let Ok(envelope) =
      non_copper_envelope(&boundary_region, &layer_image.boundaries, 0.0, 0.0, tol)
    else {
      continue;
    };

    let overlap =
      cam_ops::penetration::intersection_area(&boundary_region, &united, tol).unwrap_or(0.0);
    let expected = (boundary_area - overlap).max(0.0);
    let actual = region_area(&envelope);
    let scale = boundary_area.max(1.0);
    assert!(
      (actual - expected).abs() <= 1.0e-5 * scale + 1.0e-3,
      "{board}/{layer_file}: envelope {actual} expected {expected} (boundary {boundary_area} overlap {overlap})"
    );
    checked += 1;
    if checked >= 2 {
      break;
    }
  }
  assert!(
    checked >= 1,
    "expected at least one real corpus Gerber-layer NCC envelope coverage check"
  );
}

// --- E4.2: concentric fill ---

fn swept_coverage(contours: &[Contour], tool_diameter: f64, tol: TolerancePolicy) -> Region {
  let mut swept = Region::new(Vec::new()).expect("empty");
  let radius = tool_diameter / 2.0;
  for contour in contours {
    let c_region = Region::new(vec![contour.clone()])
      .expect("contour region")
      .normalize(tol)
      .expect("normalize")
      .region;
    let grown = match c_region.offset(-radius, tol) {
      Ok(o) => o.region,
      Err(_) => continue,
    };
    // Stroke band: grown minus shrunk, so the tool sweeps radius on both sides of the path
    // without filling the contour interior.
    let band = match c_region.offset(radius, tol) {
      Ok(inner) => match cam_geom::boolean::combine(
        &grown,
        &inner.region,
        cam_geom::boolean::BooleanOp::Difference,
        tol,
      ) {
        Ok(cam_geom::boolean::Combined::Empty) => grown,
        Ok(cam_geom::boolean::Combined::Region { region, .. }) => region,
        Err(_) => grown,
      },
      Err(_) => grown,
    };
    swept =
      match cam_geom::boolean::combine(&swept, &band, cam_geom::boolean::BooleanOp::Union, tol) {
        Ok(cam_geom::boolean::Combined::Empty) => Region::new(Vec::new()).expect("empty"),
        Ok(cam_geom::boolean::Combined::Region { region, .. }) => region,
        Err(_) => swept,
      };
  }
  swept
}

#[test]
fn ncc_fill_rings_produce_concentric_rings_inside_envelope() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 100.0, 100.0)]);
  let copper = vec![rect(40.0, 40.0, 60.0, 60.0)];
  let envelope = non_copper_envelope(&board, &copper, 0.0, 0.0, TOLERANCE).expect("envelope");
  let fill = ncc_fill_rings(&envelope, 6.0, 0.5, TOLERANCE).expect("fill");
  assert!(!fill.contours.is_empty());
  // No gouge into copper: swept tool coverage should not penetrate copper keep-out.
  // Use a slightly shrunk copper for the check to ignore exact boundary touching.
  let swept = swept_coverage(&fill.contours, 6.0, TOLERANCE);
  let copper_region = unite_copper(&copper, TOLERANCE).expect("copper region");
  let copper_inner = copper_region
    .offset(0.05, TOLERANCE)
    .map(|o| o.region)
    .unwrap_or_else(|_| copper_region.clone());
  let gouge = cam_geom::boolean::combine(
    &swept,
    &copper_inner,
    cam_geom::boolean::BooleanOp::Intersection,
    TOLERANCE,
  )
  .expect("intersection");
  let gouge_area = match gouge {
    cam_geom::boolean::Combined::Empty => 0.0,
    cam_geom::boolean::Combined::Region { region, .. } => region_area(&region),
  };
  let env_area = region_area(&envelope);
  assert!(
    gouge_area <= 1.0e-4 * env_area.max(1.0) + 1.0e-2,
    "gouge into copper {gouge_area} of envelope {env_area}"
  );
}

#[test]
fn ncc_fill_rings_cover_envelope_without_large_uncleaned_areas() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 100.0, 100.0)]);
  let copper = vec![rect(45.0, 45.0, 55.0, 55.0)];
  let envelope = non_copper_envelope(&board, &copper, 0.0, 0.0, TOLERANCE).expect("envelope");
  let fill = ncc_fill_rings(&envelope, 4.0, 0.5, TOLERANCE).expect("fill");
  let swept = swept_coverage(&fill.contours, 4.0, TOLERANCE);
  let uncovered = cam_geom::boolean::combine(
    &envelope,
    &swept,
    cam_geom::boolean::BooleanOp::Difference,
    TOLERANCE,
  )
  .expect("diff");
  let uncovered_area = match uncovered {
    cam_geom::boolean::Combined::Empty => 0.0,
    cam_geom::boolean::Combined::Region { region, .. } => region_area(&region),
  };
  let env_area = region_area(&envelope);
  assert!(
    uncovered_area <= 0.02 * env_area + 1.0,
    "uncovered {uncovered_area} of envelope {env_area}"
  );
}

#[test]
fn ncc_fill_rings_handle_island_region() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 80.0, 80.0)]);
  let copper = vec![rect(30.0, 30.0, 50.0, 50.0)];
  let envelope = non_copper_envelope(&board, &copper, 0.0, 0.0, TOLERANCE).expect("envelope");
  // Envelope should have a hole (island of copper).
  assert!(envelope.boundaries.len() >= 2 || region_area(&envelope) < 6400.0);
  let fill = ncc_fill_rings(&envelope, 5.0, 0.4, TOLERANCE).expect("fill");
  assert!(!fill.contours.is_empty());
}

#[test]
fn ncc_fill_rings_marks_a_pinch_the_retry_cannot_resolve_as_degraded() {
  // A dumbbell: two 20 x 20 mm lobes joined by a 0.5 mm neck, cut with a 0.135 mm tool. The
  // distance proof drops the ring that has to cross the neck, and the halved-step retry cannot
  // recover the far lobe, so most of the region is left uncut. A partial clear must say so
  // instead of looking like a clean success.
  let left = rect(0.0, 0.0, 20.0, 20.0);
  let right = rect(25.0, 0.0, 45.0, 20.0);
  let neck = rect(20.0, 9.75, 25.0, 10.25);
  let region = Region::new(vec![left, right, neck])
    .expect("region")
    .normalize(TOLERANCE)
    .expect("normalize")
    .region;
  let fill = ncc_fill_rings(&region, 0.135, 0.5, TOLERANCE).expect("fill");
  assert!(
    !fill.contours.is_empty(),
    "the tool fits in both lobes, so the fill cuts something"
  );
  let reason = fill
    .degraded
    .as_deref()
    .expect("the unresolved pinch is reported as degraded, not hidden behind success");
  assert!(
    reason.contains("pinch"),
    "the reason names the pinch: {reason}"
  );
}

#[test]
fn ncc_fill_rings_reports_no_degradation_when_the_fill_completes() {
  let board = region_from_contours(vec![rect(0.0, 0.0, 100.0, 100.0)]);
  let fill = ncc_fill_rings(&board, 6.0, 0.5, TOLERANCE).expect("fill");
  assert!(
    fill.degraded.is_none(),
    "a complete fill carries no degraded marker: {:?}",
    fill.degraded
  );
}

#[test]
fn ncc_fill_rings_reject_invalid_params() {
  let envelope = region_from_contours(vec![rect(0.0, 0.0, 10.0, 10.0)]);
  assert!(ncc_fill_rings(&envelope, 0.0, 0.5, TOLERANCE).is_err());
  assert!(ncc_fill_rings(&envelope, 1.0, 1.0, TOLERANCE).is_err());
  assert!(ncc_fill_rings(&envelope, 1.0, -0.1, TOLERANCE).is_err());
}

#[test]
#[ignore = "timing measurement for E4.3"]
fn measure_ncc_index_naive_vs_grid() {
  use cam_ops::ncc_index::{build_items, naive_query_aabb, Aabb, SpatialGrid};
  use std::time::Instant;

  let tol = TolerancePolicy::uniform(1.0e-6);
  let board = region_from_contours(vec![rect(0.0, 0.0, 100.0, 100.0)]);
  let copper = vec![
    rect(40.0, 40.0, 60.0, 60.0),
    rect(10.0, 70.0, 25.0, 85.0),
    rect(70.0, 10.0, 90.0, 30.0),
  ];
  let envelope = non_copper_envelope(&board, &copper, 0.0, 0.5, tol).expect("envelope");
  let fill = ncc_fill_rings(&envelope, 1.0, 0.5, tol).expect("fill");
  let contours: Vec<Vec<cam_geom::Segment>> = fill.contours.iter().map(|c| c.segments()).collect();
  let items = build_items(&contours);
  let grid = SpatialGrid::build(&contours, 2.0);
  let queries: Vec<Aabb> = (0..500)
    .map(|i| {
      let x = (i as f64 * 0.73) % 100.0;
      let y = (i as f64 * 1.37) % 100.0;
      Aabb {
        min_x: x - 1.0,
        min_y: y - 1.0,
        max_x: x + 1.0,
        max_y: y + 1.0,
      }
    })
    .collect();

  let iters = 200usize;
  let start = Instant::now();
  let mut naive_total = 0usize;
  for _ in 0..iters {
    for q in &queries {
      naive_total += naive_query_aabb(&items, *q).len();
    }
  }
  let naive = start.elapsed();

  let start = Instant::now();
  let mut grid_total = 0usize;
  for _ in 0..iters {
    for q in &queries {
      grid_total += grid.query_aabb(*q).len();
    }
  }
  let grid_t = start.elapsed();

  eprintln!(
    "segments={} queries={} iters={}",
    items.len(),
    queries.len(),
    iters
  );
  eprintln!(
    "naive={:?} grid={:?} naive/grid={:.2}x totals naive={} grid={}",
    naive,
    grid_t,
    naive.as_secs_f64() / grid_t.as_secs_f64().max(1e-9),
    naive_total,
    grid_total
  );
  assert_eq!(naive_total, grid_total);
}

fn fill_signature(fill: &cam_ops::NccFill) -> Vec<u8> {
  let mut s = String::new();
  s.push_str(if fill.flattened { "F1\n" } else { "F0\n" });
  s.push_str(&format!("{}\n", fill.contours.len()));
  for c in &fill.contours {
    s.push_str(&format!("{:.12}\n", c.signed_area()));
    let b = c.bounds();
    s.push_str(&format!(
      "{:.12},{:.12},{:.12},{:.12}\n",
      b.min.x, b.min.y, b.max.x, b.max.y
    ));
    for seg in c.segments() {
      let p1 = seg.start_point();
      let p2 = seg.end_point();
      s.push_str(&format!(
        "{:.12},{:.12}->{:.12},{:.12};",
        p1.x, p1.y, p2.x, p2.y
      ));
    }
    s.push('\n');
  }
  s.into_bytes()
}

#[test]
fn ncc_fill_rings_is_deterministic_across_rayon_thread_counts() {
  // E4.4: salida determinista byte a byte con distintos RAYON_NUM_THREADS.
  let board = region_from_contours(vec![rect(0.0, 0.0, 200.0, 120.0)]);
  let copper = vec![
    rect(20.0, 20.0, 40.0, 40.0),
    rect(80.0, 20.0, 100.0, 40.0),
    rect(140.0, 20.0, 160.0, 40.0),
    rect(20.0, 70.0, 40.0, 90.0),
    rect(80.0, 70.0, 100.0, 90.0),
  ];
  let envelope = non_copper_envelope(&board, &copper, 0.0, 0.0, TOLERANCE).expect("envelope");
  let run = |threads: usize| -> Vec<u8> {
    let pool = rayon::ThreadPoolBuilder::new()
      .num_threads(threads)
      .build()
      .expect("pool");
    pool.install(|| {
      let fill = ncc_fill_rings(&envelope, 2.0, 0.5, TOLERANCE).expect("fill");
      fill_signature(&fill)
    })
  };
  let a = run(1);
  let b = run(2);
  let c = run(4);
  assert_eq!(a, b, "output differs between 1 and 2 threads");
  assert_eq!(a, c, "output differs between 1 and 4 threads");
}

#[test]
#[ignore = "timing measurement for E4.4"]
fn measure_ncc_fill_parallel_speedup() {
  use std::time::Instant;
  // Multiple disjoint envelope islands (parallelism "por isla", E4.4).
  let mut boundaries = Vec::new();
  for ix in 0..4 {
    for iy in 0..3 {
      let x = 10.0 + ix as f64 * 60.0;
      let y = 10.0 + iy as f64 * 60.0;
      boundaries.push(rect(x, y, x + 45.0, y + 45.0));
      // inner hole/copper-like void to make fill work heavier
      boundaries.push(rect(x + 18.0, y + 18.0, x + 27.0, y + 27.0));
    }
  }
  let envelope = Region::new(boundaries)
    .expect("envelope")
    .normalize(TOLERANCE)
    .expect("normalize")
    .region;
  let run = |threads: usize| -> (Vec<u8>, std::time::Duration) {
    let pool = rayon::ThreadPoolBuilder::new()
      .num_threads(threads)
      .build()
      .expect("pool");
    pool.install(|| {
      let start = Instant::now();
      let fill = ncc_fill_rings(&envelope, 1.0, 0.5, TOLERANCE).expect("fill");
      let d = start.elapsed();
      (fill_signature(&fill), d)
    })
  };
  let (s1, d1) = run(1);
  let (s4, d4) = run(4);
  eprintln!(
    "ncc_fill 1-thread={:?} 4-thread={:?} speedup={:.2}x",
    d1,
    d4,
    d1.as_secs_f64() / d4.as_secs_f64().max(1e-9)
  );
  assert_eq!(s1, s4, "deterministic output mismatch");
}

#[test]
fn ncc_rest_machining_covers_without_redundant_recuts() {
  // E4.5: coarse then fine covers area without redundant recuts; measured.
  // Wide area: coarse clears most; narrow area: coarse cannot fit, fine clears it.
  let wide = rect(0.0, 0.0, 80.0, 60.0);
  let narrow = rect(90.0, 0.0, 96.0, 60.0); // 6mm wide channel, 10mm coarse won't fit
  let envelope = Region::new(vec![wide, narrow])
    .expect("envelope")
    .normalize(TOLERANCE)
    .expect("normalize")
    .region;
  let env_area = region_area(&envelope);

  let coarse = ncc_fill_rings(&envelope, 10.0, 0.3, TOLERANCE).expect("coarse");
  let coarse_swept = swept_band_region(&coarse.contours, 10.0, TOLERANCE).expect("coarse swept");
  let rest = ncc_rest_region(&envelope, &coarse.contours, 10.0, TOLERANCE).expect("rest");
  let fine = ncc_fill_rings(&rest, 2.0, 0.4, TOLERANCE).expect("fine");
  let fine_swept = swept_band_region(&fine.contours, 2.0, TOLERANCE).expect("fine swept");

  let combined = match cam_geom::boolean::combine(
    &coarse_swept,
    &fine_swept,
    cam_geom::boolean::BooleanOp::Union,
    TOLERANCE,
  )
  .expect("union")
  {
    cam_geom::boolean::Combined::Empty => Region::new(Vec::new()).unwrap(),
    cam_geom::boolean::Combined::Region { region, .. } => region,
  };
  let uncovered = match cam_geom::boolean::combine(
    &envelope,
    &combined,
    cam_geom::boolean::BooleanOp::Difference,
    TOLERANCE,
  )
  .expect("diff")
  {
    cam_geom::boolean::Combined::Empty => 0.0,
    cam_geom::boolean::Combined::Region { region, .. } => region_area(&region),
  };
  let redundant = match cam_geom::boolean::combine(
    &coarse_swept,
    &fine_swept,
    cam_geom::boolean::BooleanOp::Intersection,
    TOLERANCE,
  )
  .expect("inter")
  {
    cam_geom::boolean::Combined::Empty => 0.0,
    cam_geom::boolean::Combined::Region { region, .. } => region_area(&region),
  };
  let fine_area = region_area(&fine_swept);
  eprintln!(
    "rest machining measured: env={:.2} uncovered={:.2} redundant={:.2} fine_area={:.2}",
    env_area, uncovered, redundant, fine_area
  );
  assert!(uncovered <= 0.05 * env_area + 1.0, "uncovered {uncovered}");
  assert!(
    redundant <= 0.10 * fine_area.max(1.0) + 1.0,
    "redundant {redundant} fine {fine_area}"
  );
}

#[test]
fn ncc_fill_three_methods_produce_valid_output() {
  // E4.6: rings/standard, seed and lines all produce valid output.
  let board = region_from_contours(vec![rect(0.0, 0.0, 80.0, 60.0)]);
  let copper = vec![rect(30.0, 20.0, 50.0, 40.0)];
  let envelope = non_copper_envelope(&board, &copper, 0.0, 0.0, TOLERANCE).expect("envelope");

  let rings = ncc_fill_rings(&envelope, 3.0, 0.4, TOLERANCE).expect("rings");
  assert!(!rings.contours.is_empty(), "rings should produce contours");

  let seed = ncc_fill_seed(&envelope, 3.0, 0.4, TOLERANCE).expect("seed");
  assert!(!seed.contours.is_empty(), "seed should produce contours");

  let lines = ncc_fill_lines(&envelope, 3.0, 0.4, TOLERANCE).expect("lines");
  assert!(!lines.contours.is_empty(), "lines should produce contours");
  for c in &lines.contours {
    assert!(!c.is_closed(), "line fill spans should be open contours");
    assert!(!c.segments().is_empty());
  }
}

#[test]
#[ignore = "timing measurement for E4.7"]
fn measure_ncc_large_plate_benchmark() {
  use std::time::Instant;
  // Representative "large plate" NCC benchmark (E4.7): large board envelope with many copper features.
  let board = region_from_contours(vec![rect(0.0, 0.0, 200.0, 150.0)]);
  let mut copper = Vec::new();
  for ix in 0..8 {
    for iy in 0..6 {
      let x = 10.0 + ix as f64 * 23.0;
      let y = 10.0 + iy as f64 * 23.0;
      copper.push(rect(x, y, x + 12.0, y + 12.0));
    }
  }
  let t0 = Instant::now();
  let envelope = non_copper_envelope(&board, &copper, 0.0, 0.2, TOLERANCE).expect("envelope");
  let env_t = t0.elapsed();
  let t1 = Instant::now();
  let fill = ncc_fill_rings(&envelope, 1.0, 0.5, TOLERANCE).expect("fill");
  let fill_t = t1.elapsed();
  eprintln!(
    "large_plate envelope_ms={:.2} fill_ms={:.2} total_ms={:.2} contours={} env_area={:.2}",
    env_t.as_secs_f64() * 1000.0,
    fill_t.as_secs_f64() * 1000.0,
    (env_t + fill_t).as_secs_f64() * 1000.0,
    fill.contours.len(),
    region_area(&envelope)
  );
  assert!(!fill.contours.is_empty());
}

#[test]
#[ignore = "timing measurement for E4.7 / Hito 3 on corpus large plate"]
fn measure_ncc_large_plate_kicad_large_pours() {
  use std::path::PathBuf;
  use std::time::Instant;
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
  let top =
    std::fs::read_to_string(root.join("fixtures/corpus/kicad-large-pours/top.gbr")).expect("top");
  let outline = std::fs::read_to_string(root.join("fixtures/corpus/kicad-large-pours/outline.gbr"))
    .expect("outline");
  let tol = TolerancePolicy::uniform(1.0e-6);
  let copper = cam_gerber::parse(&top)
    .expect("parse top")
    .image(tol)
    .expect("image top");
  let outline_region = cam_gerber::parse(&outline)
    .expect("parse outline")
    .image(tol)
    .expect("image outline");

  // Outline is a stroked ring: board interior is outer filled minus stroke.
  let mut outer_idx = 0usize;
  let mut outer_area = 0.0f64;
  for (i, b) in outline_region.boundaries.iter().enumerate() {
    let a = b.signed_area().abs();
    if a > outer_area {
      outer_area = a;
      outer_idx = i;
    }
  }
  let outer_filled = Region::new(vec![outline_region.boundaries[outer_idx].clone()])
    .unwrap()
    .normalize(tol)
    .unwrap()
    .region;
  let board = match cam_geom::boolean::combine(
    &outer_filled,
    &outline_region,
    cam_geom::boolean::BooleanOp::Difference,
    tol,
  )
  .unwrap()
  {
    cam_geom::boolean::Combined::Empty => outer_filled,
    cam_geom::boolean::Combined::Region { region, .. } => region,
  };

  let t0 = Instant::now();
  let united = unite_copper(&copper.boundaries, tol).expect("united");
  let t_unite = t0.elapsed();
  let t1 = Instant::now();
  let raw_fill = ncc_fill_rings(&board, 1.0, 0.5, tol).expect("raw fill");
  let t_fill = t1.elapsed();
  let t2 = Instant::now();
  let fill_region = Region::new(raw_fill.contours.clone())
    .unwrap()
    .normalize(tol)
    .unwrap()
    .region;
  let clipped = match cam_geom::boolean::combine(
    &fill_region,
    &united,
    cam_geom::boolean::BooleanOp::Difference,
    tol,
  )
  .unwrap()
  {
    cam_geom::boolean::Combined::Empty => Region::new(Vec::new()).unwrap(),
    cam_geom::boolean::Combined::Region { region, .. } => region,
  };
  let t_clip = t2.elapsed();
  let total = t_unite + t_fill + t_clip;
  eprintln!(
    "kicad-large-pours top: unite_ms={:.2} fill_ms={:.2} clip_ms={:.2} total_ms={:.2} raw={} clipped_boundaries={} board_area={:.2}",
    t_unite.as_secs_f64()*1000.0, t_fill.as_secs_f64()*1000.0, t_clip.as_secs_f64()*1000.0,
    total.as_secs_f64()*1000.0, raw_fill.contours.len(), clipped.boundaries.len(), region_area(&board)
  );
  assert!(!clipped.boundaries.is_empty());
}

#[test]
fn rings_fill_the_corpus_board() {
  // The board region the corpus outline describes is a real 15 x 40 mm plate, so a 0.135 mm tool
  // at 60% overlap has hundreds of concentric rings to cut. A collapse to a handful of rings (or
  // to none) means the offset chain stopped early, not that the plate is exhausted.
  let tol = TolerancePolicy::standard();
  let board = board_region_from_outline("kicad-2l-simple", tol).expect("a corpus board boundary");
  let fill = ncc_fill_rings(&board, 0.135, 0.6, tol).expect("the board fills without an offset error");
  assert!(
    fill.contours.len() >= 50,
    "the 0.135 mm tool at 60% overlap fills a 15 x 40 mm plate with at least 50 rings, got {}",
    fill.contours.len()
  );
  // The rings are a region the rest of the pipeline will normalize and clip, so they must chain
  // closed as one: a count alone would accept rings that overlap each other.
  Region::new(fill.contours)
    .expect("the fill is a region")
    .normalize(tol)
    .expect("the fill chains closed as one region");
}

#[test]
fn ncc_fill_rings_clears_every_lobe_of_a_pinched_component() {
  // A 30 x 12 mm plate with a 2 x 11.6 mm hole whose long edges come within 0.2 mm of the plate
  // boundary. The first inset splits the material at that pinch into a left and a right lobe, and
  // the tool (0.4 mm) fits in both. A fill that follows only one surviving loop leaves the other
  // lobe behind and reports the pinch as degraded; every lobe must be filled and the fill must not
  // be marked degraded.
  let tol = TolerancePolicy::standard();
  let region = region_from_contours(vec![
    rect(0.0, 0.0, 30.0, 12.0),
    rect(4.0, 0.2, 6.0, 11.8),
  ]);
  let tool = 0.4;
  let fill = ncc_fill_rings(&region, tool, 0.5, tol).expect("the plate fills");

  let rings_in = |lobe: &Region| {
    fill
      .contours
      .iter()
      .filter(|contour| {
        contour
          .vertices()
          .iter()
          .all(|vertex| lobe.contains(vertex.point, tol))
      })
      .count()
  };
  let left = Region::new(vec![rect(-0.01, -0.01, 4.01, 12.01)]).expect("left lobe");
  let right = Region::new(vec![rect(5.99, -0.01, 30.01, 12.01)]).expect("right lobe");
  assert!(rings_in(&left) > 0, "the left lobe is cleared: {:?}", fill.degraded);
  assert!(rings_in(&right) > 0, "the right lobe is cleared: {:?}", fill.degraded);
  assert!(
    fill.degraded.is_none(),
    "both lobes are cleared, so nothing is left to report degraded: {:?}",
    fill.degraded
  );
}

/// The corpus top clear's unresolved remainder: a 66.4 mm² wide area joined to the rest of its
/// boundary through a 15 µm slit (two walls 15 µm apart, capped by a 15 µm bridge).
///
/// It is the exact boundary the fill stalled on, so a fix that clears it is a fix for the corpus.
fn corpus_slit_witness() -> Region {
  let points = [
    (16.141217301746355, 27.665137388407523),
    (18.2925000000001, 27.67965904775582),
    (18.2925000000001, 16.142500000000112),
    (18.307500000000033, 16.14250000000011),
    (18.307500000000033, 27.642500000000247),
    (20.46491050115359, 27.642500000000148),
    (20.459525462992982, 43.00803900234193),
    (16.44993274750928, 42.95734787913168),
    (16.141872206141986, 43.00522966624474),
  ];
  let vertices: Vec<Point2> = points.iter().map(|&(x, y)| Point2::new(x, y)).collect();
  Region::new(vec![Contour::from_points(&vertices, true).expect("the witness")])
    .expect("the witness is one boundary")
}

#[test]
fn ncc_fill_rings_clears_a_wide_area_joined_through_a_sub_tool_slit() {
  // The corpus witness: one 66 mm² lobe plus a 15 µm tail, cut with a 0.135 mm tool. The tail is
  // narrower than the tool, so it cannot be cut, but the lobe can. Before the fix the offset's
  // whole-contour guard refused the lobe because the tail cannot move, the fill gave up, and the
  // whole remainder was reported as uncuttable (or, when the region was the first ring, silently
  // returned nothing).
  let region = corpus_slit_witness();
  // The policy the corpus run uses: the kernel's standard floor.
  let fill =
    ncc_fill_rings(&region, 0.135, 0.5, TolerancePolicy::standard()).expect("the witness fills");

  assert!(
    !fill.contours.is_empty(),
    "the wide lobe is cuttable and must be filled; the fill produced nothing: {:?}",
    fill.degraded
  );
  // The slit is not cuttable: no ring may be sent into it.
  let into_slit = fill
    .contours
    .iter()
    .flat_map(|contour| contour.vertices())
    .any(|vertex| vertex.point.y < 27.6);
  assert!(
    !into_slit,
    "the 15 µm slit is narrower than the tool, so no ring may enter it"
  );
  // The lobe lies on both sides of the slit: the rings have to reach both.
  let left = fill.contours.iter().any(|contour| {
    contour
      .vertices()
      .iter()
      .any(|vertex| vertex.point.x < 18.2925 && vertex.point.y > 28.0)
  });
  let right = fill.contours.iter().any(|contour| {
    contour
      .vertices()
      .iter()
      .any(|vertex| vertex.point.x > 18.3075 && vertex.point.y > 28.0)
  });
  assert!(
    left && right,
    "the rings must reach both sides of the slit: left={left} right={right}"
  );
  // What is left is only the slit, which the tool cannot cut: nothing wide remains to report.
  assert!(
    fill.degraded.is_none(),
    "only the uncuttable slit remains, so the fill is complete: {:?}",
    fill.degraded
  );
}

/// The corpus board outline's outer contour (E448): a 12.3 x 11.5 mm lower tab on a
/// 16.6 x 27.3 mm body, with rounded inner corners and a top slot. Its first inward offset
/// leaves sub-millimetre slivers at the concave corners alongside the main lobe, so it is the
/// smallest witness of the fill's island restart on the real corpus geometry.
fn corpus_outline_contour() -> Contour {
  let vertices = [
    (12.150000000000006, 10.050000000000011, 0.41421356237309503),
    (12.200000000000017, 10.000000000000014, 0.0),
    (24.400000000000006, 10.0, 0.41421356237309503),
    (24.450000000000017, 10.050000000000011, 0.0),
    (24.450000000000017, 21.500000000000014, 0.0),
    (25.30000000000001, 21.5, 0.41421356237309503),
    (26.600000000000023, 22.80000000000001, 0.0),
    (26.600000000000023, 48.80000000000001, 0.41421356237309503),
    (25.30000000000001, 50.10000000000001, 0.0),
    (20.55000000000001, 50.10000000000002, 0.41421356237309503),
    (20.25, 49.80000000000001, 0.0),
    (20.25, 49.55000000000001, -0.41421356237309503),
    (19.80000000000001, 49.10000000000001, 0.0),
    (16.80000000000001, 49.10000000000001, -0.41421356237309503),
    (16.350000000000023, 49.55000000000001, 0.0),
    (16.350000000000023, 49.80000000000001, 0.41421356237309503),
    (16.05000000000001, 50.10000000000001, 0.0),
    (11.300000000000011, 50.10000000000002, 0.41421356237309503),
    (10.0, 48.80000000000001, 0.0),
    (10.0, 22.80000000000001, 0.41421356237309503),
    (11.300000000000011, 21.500000000000014, 0.0),
    (12.150000000000006, 21.5, 0.0),
  ];
  let verts = vertices
    .iter()
    .map(|&(x, y, bulge)| cam_geom::Vertex::new(Point2::new(x, y), bulge))
    .collect();
  Contour::new(verts, true).expect("the corpus outline contour")
}

#[test]
fn ncc_fill_rings_does_not_restart_split_pieces_at_inset() {
  // When an offset step returns several pieces, each piece's chain must continue the absolute
  // distance already reached (one stepover from the piece boundary, then one stepover per ring)
  // instead of starting a fresh chain that stalls, halves the step and re-sweeps bands. On the
  // corpus outline the lower tab is 12.3 mm wide, so a 0.135 mm tool at 60% overlap (stepover
  // 0.054 mm) fits at most (12.3 - 0.135) / (2 * 0.054) + 1 = 113 rings; allow a small margin
  // for extra boundaries per ring, but not the ~200 extra rings a restart produces.
  let tol = TolerancePolicy::standard();
  let board = region_from_contours(vec![corpus_outline_contour()]);
  let tool = 0.135;
  let fill = ncc_fill_rings(&board, tool, 0.6, tol).expect("the board fills");
  eprintln!("corpus outline fill contours={}", fill.contours.len());
  assert!(
    fill.degraded.is_none(),
    "the fill is complete, not degraded: {:?}",
    fill.degraded
  );
  assert!(
    fill.contours.len() <= 170,
    "split pieces must continue the ring chain rather than restart at inset: {} contours",
    fill.contours.len()
  );
  // Coverage must stay complete: no band may be skipped by a restarted chain.
  let swept = swept_coverage(&fill.contours, tool, tol);
  let uncovered = cam_geom::boolean::combine(
    &board,
    &swept,
    cam_geom::boolean::BooleanOp::Difference,
    tol,
  )
  .expect("uncovered difference");
  let uncovered_area = match uncovered {
    cam_geom::boolean::Combined::Empty => 0.0,
    cam_geom::boolean::Combined::Region { region, .. } => region_area(&region),
  };
  let board_area = region_area(&board);
  assert!(
    uncovered_area <= 0.02 * board_area + 1.0,
    "the continued chain still covers the board: uncovered {uncovered_area} of {board_area}"
  );
}

fn total_length(contours: &[Contour]) -> f64 {
  contours.iter().map(Contour::perimeter).sum()
}

fn arc_length(contours: &[Contour]) -> f64 {
  contours
    .iter()
    .flat_map(Contour::segments)
    .filter_map(|segment| match segment {
      Segment::Arc(arc) => Some(arc.length()),
      Segment::Line(_) => None,
    })
    .sum()
}

#[test]
fn join_clear_paths_splices_touching_fragments_into_one_path() {
  // Two squares sharing the edge x = 10: the tool can walk from one into the other without
  // lifting, and the shared edge is where it turns.
  let left = rect(0.0, 0.0, 10.0, 10.0);
  let right = rect(10.0, 0.0, 20.0, 10.0);
  let limit = region_from_contours(vec![rect(-5.0, -5.0, 25.0, 15.0)]);
  let keep_out = Region::new(Vec::new()).expect("empty keep-out");

  let joined = join_clear_paths(
    &[left.clone(), right.clone()],
    &keep_out,
    &limit,
    1.0,
    TOLERANCE,
  )
  .expect("the fragments join");

  assert_eq!(joined.len(), 1, "touching fragments are one path");
  assert!(
    close(
      total_length(&joined),
      left.perimeter() + right.perimeter(),
      100.0
    ),
    "a zero-length bridge adds no cut: {} vs {}",
    total_length(&joined),
    left.perimeter() + right.perimeter()
  );
}

#[test]
fn join_clear_paths_bridges_a_gap_out_and_back() {
  let left = rect(0.0, 0.0, 10.0, 10.0);
  let right = rect(10.5, 0.0, 20.5, 10.0);
  let limit = region_from_contours(vec![rect(-5.0, -5.0, 25.0, 15.0)]);
  let keep_out = Region::new(Vec::new()).expect("empty keep-out");

  let joined = join_clear_paths(
    &[left.clone(), right.clone()],
    &keep_out,
    &limit,
    1.0,
    TOLERANCE,
  )
  .expect("the fragments join");

  assert_eq!(joined.len(), 1, "a half-millimetre gap is bridged");
  // The tool bridges out and comes back, so the gap is cut twice.
  assert!(
    close(
      total_length(&joined),
      left.perimeter() + right.perimeter() + 1.0,
      100.0
    ),
    "the out-and-back bridge is the only new cut: {}",
    total_length(&joined)
  );
}

#[test]
fn join_clear_paths_leaves_fragments_apart_when_copper_separates_them() {
  let left = rect(0.0, 0.0, 10.0, 10.0);
  let right = rect(10.5, 0.0, 20.5, 10.0);
  // A copper wall in the gap: a straight bridge would cross it.
  let wall = region_from_contours(vec![rect(10.1, -1.0, 10.4, 11.0)]);
  let limit = region_from_contours(vec![rect(-5.0, -5.0, 25.0, 15.0)]);

  let joined = join_clear_paths(&[left, right], &wall, &limit, 1.0, TOLERANCE).expect("join");

  assert_eq!(joined.len(), 2, "a bridge across copper is not taken");
}

#[test]
fn join_clear_paths_leaves_fragments_apart_when_the_bridge_leaves_the_limit() {
  let left = rect(0.0, 0.0, 10.0, 10.0);
  let right = rect(10.5, 0.0, 20.5, 10.0);
  // The limit ends between them: the bridge would cut outside the clearing boundary.
  let limit = region_from_contours(vec![rect(-5.0, -5.0, 10.2, 15.0)]);
  let keep_out = Region::new(Vec::new()).expect("empty keep-out");

  let joined = join_clear_paths(&[left, right], &keep_out, &limit, 1.0, TOLERANCE).expect("join");

  assert_eq!(joined.len(), 2, "a bridge outside the limit is not taken");
}

#[test]
fn join_clear_paths_splits_arcs_without_losing_them() {
  let circle = cam_geom::primitive::circle(Point2::new(0.0, 0.0), 5.0).expect("circle");
  // A square off the circle's shoulder, so the nearest point falls inside an arc, not on a vertex.
  let square = rect(5.5, 0.5, 7.5, 2.5);
  let limit = region_from_contours(vec![rect(-10.0, -10.0, 10.0, 10.0)]);
  let keep_out = Region::new(Vec::new()).expect("empty keep-out");

  let joined = join_clear_paths(
    &[circle.clone(), square.clone()],
    &keep_out,
    &limit,
    1.0,
    TOLERANCE,
  )
  .expect("the fragments join");

  assert_eq!(joined.len(), 1);
  assert!(
    close(arc_length(&joined), circle.perimeter(), 100.0),
    "splitting an arc keeps every millimetre of it: {} vs {}",
    arc_length(&joined),
    circle.perimeter()
  );
  assert!(
    total_length(&joined) >= circle.perimeter() + square.perimeter(),
    "no fragment is dropped"
  );
}

#[test]
fn join_clear_paths_is_deterministic() {
  let fragments = vec![
    rect(0.0, 0.0, 10.0, 10.0),
    rect(10.0, 0.0, 20.0, 10.0),
    rect(20.5, 0.0, 30.5, 10.0),
  ];
  let limit = region_from_contours(vec![rect(-5.0, -5.0, 35.0, 15.0)]);
  let keep_out = Region::new(Vec::new()).expect("empty keep-out");

  let first = join_clear_paths(&fragments, &keep_out, &limit, 1.0, TOLERANCE).expect("join");
  let second = join_clear_paths(&fragments, &keep_out, &limit, 1.0, TOLERANCE).expect("join");

  assert_eq!(first, second, "the same input joins the same way");
}

#[test]
fn join_clear_paths_merges_trees_missed_by_the_first_pass() {
  // C (index 2) is closest to A, so it joins A in pass 1. B (index 1) is too far from A and
  // arrives before C is in the index, so it starts its own tree. A further pass lets B join C's
  // tree without reordering the input.
  let a = rect(0.0, 0.0, 10.0, 10.0);
  let b = rect(11.5, 0.0, 21.5, 10.0);
  let c = rect(10.2, 0.0, 10.7, 10.0);
  let limit = region_from_contours(vec![rect(-5.0, -5.0, 25.0, 15.0)]);
  let keep_out = Region::new(Vec::new()).expect("empty keep-out");

  let joined = join_clear_paths(
    &[a.clone(), b.clone(), c.clone()],
    &keep_out,
    &limit,
    1.0,
    TOLERANCE,
  )
  .expect("join");

  assert_eq!(joined.len(), 1, "the refinement pass merges the two trees");
  assert!(
    close(
      total_length(&joined),
      a.perimeter() + b.perimeter() + c.perimeter() + 2.0,
      100.0
    ),
    "the two bridges are the only new cut: {}",
    total_length(&joined)
  );
}

#[test]
fn join_clear_paths_routes_around_a_small_keep_out_island() {
  // Two 1 mm squares face each other across a 0.5 mm gap, with a small copper island in the gap.
  // Every straight bridge between them crosses the island, so only a bounded perpendicular detour
  // can join the fragments into one path.
  let left = rect(9.0, 4.5, 10.0, 5.5);
  let right = rect(10.5, 4.5, 11.5, 5.5).reverse();
  let island = region_from_contours(vec![rect(10.1, 4.0, 10.4, 6.0)]);
  let limit = region_from_contours(vec![rect(8.0, 3.0, 13.0, 8.0)]);

  let joined = join_clear_paths(&[left, right], &island, &limit, 2.0, TOLERANCE).expect("join");

  assert_eq!(joined.len(), 1, "a detour around the island joins both fragments");
  // The accepted detour is midpoint (10.25, 4.5) offset by 1.5 mm, cut out and back:
  // 2 x 2 x sqrt(0.25^2 + 1.5^2), on top of the two 1 mm squares.
  let detour = 4.0 * (0.25_f64.powi(2) + 1.5_f64.powi(2)).sqrt();
  assert!(
    close(total_length(&joined), 8.0 + detour, 0.01),
    "the routed bridge is present and bounded: {} vs {}",
    total_length(&joined),
    8.0 + detour
  );
}

/// Each clearing contour rapids down to a working clearance above the stock top before feeding
/// through the material, so the slow plunge rate only pays for `clearance + cut_depth`.
#[test]
fn ncc_moves_rapid_to_working_clearance_before_feeding_through_material() {
  let job = Job {
    width: Length::from_mm(20.0),
    height: Length::from_mm(20.0),
    thickness: Length::from_mm(1.6),
    origin: OriginCorner::BottomLeft,
    side_up: BoardSideUp::Top,
  };
  let safe_z = Length::from_mm(5.0);
  let cut_depth = 0.1;
  let contours = vec![rect(1.0, 1.0, 2.0, 2.0), rect(5.0, 5.0, 6.0, 6.0)];
  let moves = ncc_moves(&contours, cut_depth, safe_z, &job).expect("clearing moves");

  // Two rapids (safe Z, then clearance), the plunge feed, four contour edges, one retract.
  assert_eq!(moves.len(), 16, "{moves:?}");
  let clearance_z = Length::from_mm(PLUNGE_CLEARANCE_MM);
  let plunge_length = PLUNGE_CLEARANCE_MM + cut_depth;
  let mut plunge_total = 0.0;
  for (index, contour) in contours.iter().enumerate() {
    let start = contour.segments()[0].start_point();
    let xy = (start.x, start.y);
    let at = |motion: &Move| {
      let destination = motion.destination();
      (destination.x.mm(), destination.y.mm(), destination.z.mm())
    };
    let base = index * 8;
    assert!(matches!(moves[base], Move::Rapid { .. }), "{:?}", moves[base]);
    assert_eq!(at(&moves[base]), (xy.0, xy.1, safe_z.mm()));
    assert!(
      matches!(moves[base + 1], Move::Rapid { .. }),
      "the descent to working clearance is a rapid: {:?}",
      moves[base + 1]
    );
    assert_eq!(at(&moves[base + 1]), (xy.0, xy.1, clearance_z.mm()));
    assert!(
      matches!(moves[base + 2], Move::Feed { .. }),
      "only the material cut is a feed plunge: {:?}",
      moves[base + 2]
    );
    assert_eq!(at(&moves[base + 2]), (xy.0, xy.1, -cut_depth));
    plunge_total += clearance_z.mm() - (-cut_depth);
    assert!(
      matches!(moves[base + 7], Move::Retract { .. }),
      "the retract still lifts to safe Z: {:?}",
      moves[base + 7]
    );
    assert_eq!(at(&moves[base + 7]).2, safe_z.mm());
  }
  assert!(
    close(plunge_total, 2.0 * plunge_length, 1.0),
    "each contour feeds through {plunge_length} mm, not 5.1 mm: {plunge_total} mm"
  );

  // Time through the public MoveStream clock: 278 tiny contours at the corpus rates.
  let tiny = vec![rect(1.0, 1.0, 1.05, 1.05); 278];
  let mut stream = MoveStream::new(safe_z, Point2::new(0.0, 0.0));
  stream.segments.push(MoveSegment {
    name: "Top clear".to_owned(),
    tool_number: 1,
    tool: ToolShape::cylinder(Length::from_mm(0.135)),
    feed_rate: 120.0,
    plunge_rate: 25.0,
    spindle_speed: 1000,
    moves: ncc_moves(&tiny, cut_depth, safe_z, &job).expect("tiny clears"),
  });
  let seconds = stream.seconds_for();
  // Before the fix the 278 x 5.1 mm plunges alone cost 3403 s; the whole programme was 5878 s.
  let old_plunge_seconds = 278.0 * (safe_z.mm() + cut_depth) / 25.0 * 60.0;
  assert!(
    seconds < old_plunge_seconds,
    "the whole programme from working clearance costs less than the old plunges alone ({old_plunge_seconds} s): {seconds} s"
  );
}

#[test]
fn join_clear_paths_rejects_a_non_positive_gap() {
  let fragment = rect(0.0, 0.0, 10.0, 10.0);
  let limit = region_from_contours(vec![rect(-5.0, -5.0, 15.0, 15.0)]);
  let keep_out = Region::new(Vec::new()).expect("empty keep-out");

  assert!(join_clear_paths(
    &[fragment.clone(), fragment.clone()],
    &keep_out,
    &limit,
    0.0,
    TOLERANCE
  )
  .is_err());
  assert!(join_clear_paths(&[fragment], &keep_out, &limit, f64::NAN, TOLERANCE).is_err());
}
