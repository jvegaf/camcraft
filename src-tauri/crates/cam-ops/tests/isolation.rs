//! Behaviour tests for copper isolation (E3.1, E3.2).

use cam_geom::region::Region;
use cam_geom::{Contour, Point2, TolerancePolicy};
use cam_model::{Board, BoardSideUp, IsolationKind, MillingDirection, OriginCorner};
use cam_move::Move;
use cam_ops::penetration::PENETRATION_THRESHOLD;
use cam_ops::shared::PLUNGE_CLEARANCE_MM;
use cam_ops::{
  check_isolation_anti_gouge, isolation_moves, isolation_passes, isolation_passes_with_kind,
  pass_distance, unite_copper, vbit_isolation_depth_mm,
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

fn region_area(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area())
    .sum::<f64>()
    .abs()
}

fn close(actual: f64, expected: f64, scale: f64) -> bool {
  (actual - expected).abs() <= 1.0e-9 * scale.max(1.0)
}

// --- E3.1: copper union ---

#[test]
fn unite_copper_of_no_contours_is_empty() {
  let copper = unite_copper(&[], TOLERANCE).expect("empty copper");
  assert!(copper.boundaries.is_empty(), "no copper, no boundaries");
}

#[test]
fn unite_copper_of_one_contour_is_that_area() {
  let contour = rect(0.0, 0.0, 10.0, 5.0);
  let copper = unite_copper(&[contour], TOLERANCE).expect("one contour");
  assert!(
    close(region_area(&copper), 50.0, 50.0),
    "area {}",
    region_area(&copper)
  );
}

#[test]
fn unite_copper_merges_overlapping_contours() {
  let a = rect(0.0, 0.0, 10.0, 10.0);
  let b = rect(5.0, 0.0, 15.0, 10.0);
  let copper = unite_copper(&[a, b], TOLERANCE).expect("overlapping copper");
  // Union of 10x10 at 0 and 10x10 at 5 = 15x10 = 150
  assert!(
    close(region_area(&copper), 150.0, 150.0),
    "area {}",
    region_area(&copper)
  );
}

/// A rectangle wound clockwise (negative signed area), as a mirrored import hands it over.
fn reversed_rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Contour {
  Contour::from_points(
    &[
      Point2::new(x0, y0),
      Point2::new(x0, y1),
      Point2::new(x1, y1),
      Point2::new(x1, y0),
    ],
    true,
  )
  .expect("reversed rectangle")
}

#[test]
fn unite_copper_keeps_a_clockwise_copper_island() {
  // Polarity is even-odd, never winding. A mirrored (clockwise) copper island is still copper;
  // classifying it by a negative signed area subtracts it and deletes the whole layer.
  let island = reversed_rect(0.0, 0.0, 10.0, 5.0);
  let copper = unite_copper(&[island], TOLERANCE).expect("clockwise copper island");
  assert!(
    close(region_area(&copper), 50.0, 50.0),
    "area {} of a clockwise island",
    region_area(&copper)
  );
  assert!(
    copper.contains(Point2::new(5.0, 2.5), TOLERANCE),
    "a clockwise island is copper, not a hole"
  );
  assert!(
    copper
      .boundaries
      .iter()
      .all(|boundary| boundary.signed_area() > 0.0),
    "the copper comes back in the kernel's orientation (material on the left)"
  );
}

#[test]
fn unite_copper_treats_a_clearance_by_nesting_not_winding() {
  // A clearance wound counter-clockwise (positive signed area) is still a clearance because it is
  // nested inside the copper, not because of the direction it was drawn in.
  let outer = rect(0.0, 0.0, 100.0, 100.0);
  let clearance = rect(20.0, 20.0, 80.0, 80.0);
  let copper = unite_copper(&[outer, clearance], TOLERANCE).expect("nested clearance");
  assert!(
    close(region_area(&copper), 6400.0, 6400.0),
    "area {} of copper with a clearance",
    region_area(&copper)
  );
  assert!(
    !copper.contains(Point2::new(50.0, 50.0), TOLERANCE),
    "a nested boundary is a clearance whatever its winding"
  );
}

#[test]
fn unite_copper_keeps_copper_nested_inside_a_clearance() {
  // Uniting every copper contour first and subtracting every hole afterwards swallows the copper
  // that sits inside a clearance (a boss inside a hole), so the protection region loses it.
  let outer = rect(0.0, 0.0, 100.0, 100.0);
  let clearance = reversed_rect(20.0, 20.0, 80.0, 80.0);
  let boss = rect(40.0, 40.0, 60.0, 60.0);
  let copper = unite_copper(&[outer, clearance, boss], TOLERANCE).expect("nested copper");
  let expected = 100.0 * 100.0 - 60.0 * 60.0 + 20.0 * 20.0;
  assert!(
    close(region_area(&copper), expected, expected),
    "area {} of copper with a boss inside a clearance, expected {expected}",
    region_area(&copper)
  );
  assert!(
    copper.contains(Point2::new(50.0, 50.0), TOLERANCE),
    "copper nested inside a clearance is copper"
  );
  assert!(
    !copper.contains(Point2::new(30.0, 30.0), TOLERANCE),
    "the clearance around the nested copper is not copper"
  );
}

#[test]
fn unite_copper_keeps_disjoint_contours() {
  let a = rect(0.0, 0.0, 5.0, 5.0);
  let b = rect(20.0, 20.0, 25.0, 25.0);
  let copper = unite_copper(&[a, b], TOLERANCE).expect("disjoint copper");
  assert!(
    close(region_area(&copper), 50.0, 50.0),
    "area {}",
    region_area(&copper)
  );
  assert_eq!(copper.boundaries.len(), 2, "two separate copper areas");
}

// --- E3.1: corpus/FlatCAM criterion (S2, S7) ---

/// Sum of absolute boundary areas, the contour-area metric used by the parity harness and the
/// FlatCAM baseline (`fixtures/baseline/README.md`, `scripts/parity/measure/src/main.rs`).
fn contour_area(region: &Region) -> f64 {
  region
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum()
}

fn close_relative(actual: f64, expected: f64, relative: f64) -> bool {
  let scale = expected.abs().max(actual.abs()).max(1.0e-12);
  (actual - expected).abs() <= relative * scale
}

#[test]
fn unite_copper_of_corpus_layer_matches_flatcam_area() {
  // S2/S7: la unión de una capa del corpus coincide en área con FlatCAM dentro de tolerancia.
  // Corpus layer: substitute-altium outline (fixtures/corpus/substitute-altium/outline.gbr).
  // FlatCAM reference: fixtures/baseline/substitute-altium.json artefacts.outline.contour_area_mm2.
  // This tree's parity golden (fixtures/corpus/substitute-altium/parity.json) agrees with FlatCAM
  // for this layer within tolerance, so the united contour area (sum of absolute boundary areas,
  // the metric shared by parity and baseline) is compared against FlatCAM's value.
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
  let gerber_path = root.join("fixtures/corpus/substitute-altium/outline.gbr");
  let text = std::fs::read_to_string(&gerber_path)
    .unwrap_or_else(|e| panic!("read {}: {e}", gerber_path.display()));
  let gerber = cam_gerber::parse(&text).expect("parse outline.gbr");
  let image = gerber
    .image(TolerancePolicy::uniform(1.0e-6))
    .expect("image outline.gbr");

  let copper = unite_copper(&image.boundaries, TOLERANCE).expect("unite corpus layer");
  let actual = contour_area(&copper);
  let flatcam = 28800.201818089998_f64; // fixtures/baseline/substitute-altium.json artefacts.outline

  assert!(
    close_relative(actual, flatcam, 1.0e-3),
    "united contour area {actual} mm² differs from FlatCAM {flatcam} mm²"
  );
}

// --- E3.4: anti-gouge guard ---

#[test]
fn injected_penetration_fails_isolation_with_actionable_diagnosis() {
  // S4: inyectar un caso de penetración hace fallar la operación con mensaje accionable.
  let protected = Region::new(vec![rect(0.0, 0.0, 10.0, 10.0)]).expect("protected copper");
  // Swept cut fully inside protected copper -> large penetration.
  let swept = Region::new(vec![rect(2.0, 2.0, 7.0, 7.0)]).expect("swept cut");

  let err = check_isolation_anti_gouge(&swept, &protected, TOLERANCE, PENETRATION_THRESHOLD)
    .expect_err("penetration must be refused");

  let message = err.to_string();
  assert!(
    message.contains("isolation anti-gouge"),
    "diagnosis names the guard: {message}"
  );
  assert!(
    message.contains("penetrates protected copper"),
    "diagnosis states the problem: {message}"
  );
  assert!(
    message.contains("ratio") && message.contains("threshold"),
    "diagnosis reports measured ratio and threshold: {message}"
  );
  assert!(
    message.contains("reduce tool diameter")
      || message.contains("increase isolation clearance")
      || message.contains("adjust isolation parameters"),
    "diagnosis is actionable: {message}"
  );
}

#[test]
fn non_penetrating_cut_passes_anti_gouge_guard() {
  let protected = Region::new(vec![rect(0.0, 0.0, 10.0, 10.0)]).expect("protected copper");
  // Swept cut entirely outside protected copper.
  let swept = Region::new(vec![rect(20.0, 20.0, 25.0, 25.0)]).expect("swept cut");
  check_isolation_anti_gouge(&swept, &protected, TOLERANCE, PENETRATION_THRESHOLD)
    .expect("no penetration");
}

// --- E3.5: iso_type and keep_pours selector ---

#[test]
fn iso_type_selector_on_corpus_layer_with_pours() {
  // S5: iso_type exterior/interior/completo y opción de conservar pours, verificado en una capa
  // con pours del corpus. kicad-large-pours/top.gbr is a copper layer of a pours board; its
  // material image contains outer copper boundaries and hole clearances (pours/clearances). We
  // verify the selector on a pour sub-region extracted from this corpus layer (an outer copper
  // boundary that contains hole boundaries), so the test exercises real corpus geometry.
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
  let gerber_path = root.join("fixtures/corpus/kicad-large-pours/top.gbr");
  let text = std::fs::read_to_string(&gerber_path)
    .unwrap_or_else(|e| panic!("read {}: {e}", gerber_path.display()));
  let gerber = cam_gerber::parse(&text).expect("parse top.gbr");
  let image = gerber
    .image(TolerancePolicy::uniform(1.0e-6))
    .expect("image top.gbr");

  let has_holes = image.boundaries.iter().any(|b| b.signed_area() < 0.0);
  assert!(
    has_holes,
    "pours corpus layer must have interior clearances"
  );

  // Extract one pour from the corpus layer: an outer boundary that contains at least one hole.
  let tol = TolerancePolicy::uniform(1.0e-6);
  let mut pour_copper: Option<Region> = None;
  for outer in image.boundaries.iter().filter(|b| b.signed_area() > 0.0) {
    let holes: Vec<Contour> = image
      .boundaries
      .iter()
      .filter(|b| b.signed_area() < 0.0)
      .filter(|b| {
        b.vertices().first().is_some_and(|v| {
          Region::new(vec![(*outer).clone()])
            .map(|r| r.contains(v.point, tol))
            .unwrap_or(false)
        })
      })
      .cloned()
      .collect();
    if holes.is_empty() {
      continue;
    }
    let mut boundaries = vec![outer.clone()];
    boundaries.extend(holes);
    if let Ok(r) = Region::new(boundaries).and_then(|r| r.normalize(tol).map(|n| n.region)) {
      // pick a pour that is not degenerate and has a reasonable size for offsetting
      let area = r
        .boundaries
        .iter()
        .map(|b| b.signed_area().abs())
        .sum::<f64>();
      if area > 1.0 {
        pour_copper = Some(r);
        break;
      }
    }
  }
  let copper = pour_copper.expect("corpus pours layer must contain a pour (outer with holes)");

  let tool_diameter = 0.2;
  let overlap = 0.15;

  // Use Conventional direction so contour orientation reflects boundary kind (outer positive,
  // hole/clearance negative) without milling-direction reversal.
  let exterior = isolation_passes_with_kind(
    &copper,
    tool_diameter,
    1,
    overlap,
    MillingDirection::Conventional,
    IsolationKind::Exterior,
    false,
    tol,
  )
  .expect("exterior isolation on corpus pour");
  let interior = isolation_passes_with_kind(
    &copper,
    tool_diameter,
    1,
    overlap,
    MillingDirection::Conventional,
    IsolationKind::Interior,
    false,
    tol,
  )
  .expect("interior isolation on corpus pour");
  let full = isolation_passes_with_kind(
    &copper,
    tool_diameter,
    1,
    overlap,
    MillingDirection::Conventional,
    IsolationKind::Full,
    false,
    tol,
  )
  .expect("full isolation on corpus pour");

  assert!(!exterior.passes.is_empty(), "exterior produces paths");
  assert!(!interior.passes.is_empty(), "interior produces paths");
  assert!(!full.passes.is_empty(), "full produces paths");

  // Exterior selects only outer boundaries, interior only hole boundaries, full both.
  let ext_all_outer = exterior.passes[0]
    .contours
    .iter()
    .all(|c| c.signed_area() >= 0.0);
  let int_all_inner = interior.passes[0]
    .contours
    .iter()
    .all(|c| c.signed_area() < 0.0);
  assert!(
    ext_all_outer,
    "exterior isolation keeps only outer copper boundaries"
  );
  assert!(
    int_all_inner,
    "interior isolation keeps only hole/clearance boundaries"
  );

  let full_count = full.passes[0].contours.len();
  let sum = exterior.passes[0].contours.len() + interior.passes[0].contours.len();
  assert_eq!(
    full_count, sum,
    "full isolation is exterior plus interior paths"
  );

  // keep_pours omits interior paths inside pour areas (outers that contain holes).
  let interior_keep = isolation_passes_with_kind(
    &copper,
    tool_diameter,
    1,
    overlap,
    MillingDirection::Conventional,
    IsolationKind::Interior,
    true,
    tol,
  );
  // This copper region is itself a pour (outer with holes), so keeping pours suppresses its
  // interior isolation paths. Omitting every selected path is not a geometric failure.
  let kept = interior_keep
    .expect("keep_pours omits interior paths inside the pour; that is not an offset collapse");
  let kept_count: usize = kept.passes.iter().map(|pass| pass.contours.len()).sum();
  assert!(
    kept_count < interior.passes[0].contours.len(),
    "keep_pours reduces interior paths inside a pour ({kept_count} !< {})",
    interior.passes[0].contours.len()
  );
}

/// A copper region that is a pour: an outer boundary with two clearances inside it.
fn pour_copper() -> Region {
  unite_copper(
    &[
      rect(0.0, 0.0, 100.0, 100.0),
      reversed_rect(10.0, 10.0, 20.0, 20.0),
      reversed_rect(60.0, 60.0, 70.0, 70.0),
    ],
    TOLERANCE,
  )
  .expect("pour copper")
}

#[test]
fn keep_pours_omitting_every_interior_path_is_not_a_collapse() {
  // keep_pours omits the interior paths that lie inside pour areas; when that removes every selected
  // path there is nothing to cut, which is an answer and not a geometric failure claiming the offset
  // collapsed.
  let copper = pour_copper();
  let interior = isolation_passes_with_kind(
    &copper,
    0.2,
    1,
    0.15,
    MillingDirection::Conventional,
    IsolationKind::Interior,
    false,
    TOLERANCE,
  )
  .expect("interior isolation of the pour clearances");
  assert_eq!(
    interior.passes[0].contours.len(),
    2,
    "the pour has two clearances to isolate"
  );

  let kept = isolation_passes_with_kind(
    &copper,
    0.2,
    1,
    0.15,
    MillingDirection::Conventional,
    IsolationKind::Interior,
    true,
    TOLERANCE,
  )
  .expect("keeping the pour omits both interior paths, which is not a collapse");
  assert!(
    kept.passes.is_empty(),
    "every interior path lies inside the kept pour, so no pass is produced: {:?}",
    kept.passes.len()
  );
}

// --- E3.2: pass distance formula ---

#[test]
fn pass_distances_match_formula_for_overlap_half() {
  let d = 1.0;
  let overlap = 0.5;
  assert!(close(pass_distance(d, 0, overlap), 0.5, 1.0));
  assert!(close(pass_distance(d, 1, overlap), 1.0, 1.0));
  assert!(close(pass_distance(d, 2, overlap), 1.5, 1.0));
}

#[test]
fn pass_distances_match_formula_for_no_overlap() {
  let d = 2.0;
  let overlap = 0.0;
  assert!(close(pass_distance(d, 0, overlap), 1.0, 2.0));
  assert!(close(pass_distance(d, 1, overlap), 3.0, 3.0));
  assert!(close(pass_distance(d, 2, overlap), 5.0, 5.0));
}

// --- E3.2: multipass isolation geometry ---

/// Minimum distance from any vertex of any contour in `pass_contours` to any segment of any
/// contour in `other_contours`.
fn min_distance_between_passes(pass_contours: &[Contour], other_contours: &[Contour]) -> f64 {
  let mut min_d = f64::INFINITY;
  for contour in pass_contours {
    for v in contour.vertices() {
      for other in other_contours {
        for seg in other.segments() {
          let d = seg.distance_to_point(v.point);
          if d < min_d {
            min_d = d;
          }
        }
      }
    }
  }
  min_d
}

#[test]
fn three_passes_overlap_half_produce_rings_without_gouge_or_collision() {
  // E3.2 acceptance: 3 pasadas con overlap 0.5 producen anillos sin colisión entre sí y sin gouge.
  let copper_contour = rect(20.0, 20.0, 40.0, 35.0);
  let copper = unite_copper(std::slice::from_ref(&copper_contour), TOLERANCE).expect("copper");
  let tool_diameter = 2.0;
  let overlap = 0.5;
  let result = isolation_passes(
    &copper,
    tool_diameter,
    3,
    overlap,
    MillingDirection::Climb,
    TOLERANCE,
  )
  .expect("3 isolation passes");

  assert_eq!(result.passes.len(), 3, "three passes produced");

  // Expected distances: 1.0, 2.0, 3.0 mm from copper
  for (i, pass) in result.passes.iter().enumerate() {
    assert_eq!(pass.index, i);
    let expected = pass_distance(tool_diameter, i, overlap);
    assert!(
      (pass.distance - expected).abs() < 1.0e-12,
      "pass {i} distance {} != {expected}",
      pass.distance
    );
    assert!(!pass.contours.is_empty(), "pass {i} has contours");
  }

  // No gouge: every pass contour vertex is at least ~expected distance from original copper.
  // Kernel allows small slack (chord tolerance related), so allow a small margin.
  for pass in &result.passes {
    let pass_region = Region::new(pass.contours.clone()).expect("pass region");
    for boundary in &pass_region.boundaries {
      for v in boundary.vertices() {
        let d = copper
          .distance_to_boundary(v.point, TOLERANCE)
          .expect("distance to copper");
        assert!(
          d.distance + 0.01 >= pass.distance,
          "pass {} vertex {:?} too close to copper: {} < {} (gouge risk)",
          pass.index,
          v.point,
          d.distance,
          pass.distance
        );
        assert!(!d.inside, "pass {} vertex inside copper", pass.index);
      }
    }
  }

  // No collision between rings: each pair of pass paths is separated by roughly the stepover.
  let stepover = tool_diameter * (1.0 - overlap);
  for i in 0..result.passes.len() {
    for j in (i + 1)..result.passes.len() {
      let d = min_distance_between_passes(&result.passes[i].contours, &result.passes[j].contours);
      let expected_sep = (result.passes[j].distance - result.passes[i].distance).abs();
      assert!(
        d >= expected_sep - 0.05,
        "passes {i} and {j} collide or too close: min distance {d}, expected ~{expected_sep}"
      );
      assert!(stepover > 0.0);
    }
  }
}

#[test]
fn isolation_passes_reject_invalid_parameters() {
  let copper = unite_copper(&[rect(0.0, 0.0, 10.0, 10.0)], TOLERANCE).unwrap();
  assert!(isolation_passes(&copper, 0.0, 1, 0.5, MillingDirection::Climb, TOLERANCE).is_err());
  assert!(isolation_passes(&copper, -1.0, 1, 0.5, MillingDirection::Climb, TOLERANCE).is_err());
  assert!(isolation_passes(&copper, 1.0, 0, 0.5, MillingDirection::Climb, TOLERANCE).is_err());
  assert!(isolation_passes(&copper, 1.0, 1, 1.0, MillingDirection::Climb, TOLERANCE).is_err());
  assert!(isolation_passes(&copper, 1.0, 1, -0.1, MillingDirection::Climb, TOLERANCE).is_err());
}

#[test]
fn milling_direction_changes_contour_orientation_not_geometry() {
  let copper = unite_copper(&[rect(20.0, 20.0, 40.0, 35.0)], TOLERANCE).unwrap();
  let climb = isolation_passes(&copper, 2.0, 2, 0.5, MillingDirection::Climb, TOLERANCE).unwrap();
  let conv = isolation_passes(
    &copper,
    2.0,
    2,
    0.5,
    MillingDirection::Conventional,
    TOLERANCE,
  )
  .unwrap();
  assert_eq!(climb.passes.len(), conv.passes.len());
  // same areas/distances, reversed contours
  for (a, b) in climb.passes.iter().zip(conv.passes.iter()) {
    assert!((a.distance - b.distance).abs() < 1.0e-12);
    assert_eq!(a.contours.len(), b.contours.len());
    for (ca, cb) in a.contours.iter().zip(b.contours.iter()) {
      assert!(
        (ca.signed_area().abs() - cb.signed_area().abs()).abs() < 1.0e-9,
        "same geometry area"
      );
      // reversed orientation => opposite signed area (for non-degenerate)
      if ca.signed_area().abs() > 1.0e-6 {
        assert!(
          ca.signed_area() * cb.signed_area() < 0.0,
          "opposite orientation"
        );
      }
    }
  }
}

#[test]
fn catalogue_vbit_produces_expected_isolation_depth() {
  // E1.8 / E3.3: una V-bit de 30° y 0.2 mm de punta da profundidad calculada.
  // For a catalogue V-bit (30° included angle, 0.2 mm tip/flat diameter), the isolation
  // depth to achieve an effective isolation width equal to tip + 2*tan(15°) mm is 1.0 mm.
  let included_angle_deg = 30.0_f64;
  let tip_diameter_mm = 0.2_f64;
  let target_isolation_diameter_mm = tip_diameter_mm + 2.0 * (15.0_f64.to_radians()).tan();

  let depth = vbit_isolation_depth_mm(
    target_isolation_diameter_mm,
    included_angle_deg,
    tip_diameter_mm,
  )
  .expect("catalogue V-bit depth");

  assert!(
    (depth - 1.0).abs() < 1.0e-12,
    "expected isolation depth 1.0 mm, got {depth} mm for target {target_isolation_diameter_mm} mm"
  );

  // At the tip width, expected depth is zero.
  let tip_depth =
    vbit_isolation_depth_mm(tip_diameter_mm, included_angle_deg, tip_diameter_mm).unwrap();
  assert!(tip_depth.abs() < 1.0e-12, "tip depth {tip_depth}");

  // Cannot cut narrower than the tip.
  assert!(vbit_isolation_depth_mm(0.1, included_angle_deg, tip_diameter_mm).is_err());
}

/// A board the isolation tests cut on: 100 x 80 mm, bottom-left origin, top side up.
fn board() -> Board {
  Board {
    width: Length::from_mm(100.0),
    height: Length::from_mm(80.0),
    thickness: Length::from_mm(1.6),
    origin: OriginCorner::BottomLeft,
    side_up: BoardSideUp::Top,
  }
}

/// The depth a `Feed` descends to: a feed whose destination Z is below the previous move's is a
/// plunge; every other feed is a horizontal cutting move.
fn plunge_depths(moves: &[Move]) -> Vec<f64> {
  let mut depths = Vec::new();
  let mut previous_z = Length::from_mm(5.0);
  for motion in moves {
    if let Move::Feed { to } = motion {
      if to.z.mm() < previous_z.mm() - 1.0e-12 {
        depths.push(to.z.mm());
      }
    }
    previous_z = motion.destination().z;
  }
  depths
}

/// The horizontal cutting feeds: every feed that does not descend.
fn cutting_feeds(moves: &[Move]) -> Vec<&Move> {
  let mut cutting = Vec::new();
  let mut previous_z = Length::from_mm(5.0);
  for motion in moves {
    if let Move::Feed { to } = motion {
      if to.z.mm() >= previous_z.mm() - 1.0e-12 {
        cutting.push(motion);
      }
    }
    previous_z = motion.destination().z;
  }
  cutting
}

/// Each isolation contour rapids down to a working clearance above the stock top before feeding
/// through the material, for both single and stepped passes.
#[test]
fn isolation_moves_rapid_to_working_clearance_before_feeding_through_material() {
  let copper = unite_copper(&[rect(20.0, 20.0, 40.0, 35.0)], TOLERANCE).unwrap();
  let job = board();
  let safe_z = Length::from_mm(5.0);
  let moves = isolation_moves(
    &copper,
    2.0,
    1,
    0.0,
    MillingDirection::Climb,
    IsolationKind::Full,
    false,
    0.6,
    0.2,
    TOLERANCE,
    safe_z,
    &job,
    &copper,
  )
  .expect("stepped isolation cuts");

  let clearance_z = Length::from_mm(PLUNGE_CLEARANCE_MM);
  let mut previous_z = safe_z.mm();
  let mut plunge_lengths = Vec::new();
  for motion in &moves {
    match motion {
      Move::Rapid { to } => {
        assert!(
          (to.z.mm() - safe_z.mm()).abs() < 1.0e-12
            || (to.z.mm() - clearance_z.mm()).abs() < 1.0e-12,
          "every rapid sits at safe Z or working clearance, got {}",
          to.z.mm()
        );
        if to.z.mm() < previous_z - 1.0e-12 {
          assert!(
            (to.z.mm() - clearance_z.mm()).abs() < 1.0e-12,
            "the descending rapid stops at working clearance, got {}",
            to.z.mm()
          );
        }
      }
      Move::Feed { to } if to.z.mm() < previous_z - 1.0e-12 => {
        plunge_lengths.push(previous_z - to.z.mm());
      }
      _ => {}
    }
    previous_z = motion.destination().z.mm();
  }
  assert_eq!(plunge_lengths.len(), 3, "one plunge per pass: {moves:?}");
  // Each pass retracts to safe Z and re-approaches, so each plunge feeds through clearance + depth.
  let expected = [
    PLUNGE_CLEARANCE_MM + 0.2,
    PLUNGE_CLEARANCE_MM + 0.4,
    PLUNGE_CLEARANCE_MM + 0.6,
  ];
  for (actual, expected) in plunge_lengths.iter().zip(expected) {
    assert!(
      (actual - expected).abs() < 1.0e-9,
      "each plunge feeds through clearance + pass depth only: {plunge_lengths:?}"
    );
  }
}

/// O19, S10: a `pass_depth` below the cut depth steps each contour down in equal passes, one
/// plunge per step per contour in ascending-depth order, and triples the cutting moves against a
/// single pass.
#[test]
fn pass_depth_steps_each_contour_down_in_ordered_passes() {
  let copper = unite_copper(&[rect(20.0, 20.0, 40.0, 35.0)], TOLERANCE).unwrap();
  let job = board();
  let single = isolation_moves(
    &copper,
    2.0,
    1,
    0.0,
    MillingDirection::Climb,
    IsolationKind::Full,
    false,
    0.6,
    0.0,
    TOLERANCE,
    Length::from_mm(5.0),
    &job,
    &copper,
  )
  .expect("a single-pass isolation cuts");
  let stepped = isolation_moves(
    &copper,
    2.0,
    1,
    0.0,
    MillingDirection::Climb,
    IsolationKind::Full,
    false,
    0.6,
    0.2,
    TOLERANCE,
    Length::from_mm(5.0),
    &job,
    &copper,
  )
  .expect("a stepped isolation cuts");

  // One contour (one pass, one united copper region): three descents, in that order.
  let depths = plunge_depths(&stepped);
  assert_eq!(
    depths,
    vec![-0.2, -0.4, -0.6],
    "the contour steps down through -0.2, -0.4, and -0.6 in that order"
  );
  // And the cutting moves triple against a single pass.
  assert_eq!(
    cutting_feeds(&stepped).len(),
    3 * cutting_feeds(&single).len(),
    "three passes cut three times the horizontal moves of one pass"
  );
  // Each pass retracts and re-approaches: the plunges sit at the pass starts.
  let retract_count = stepped
    .iter()
    .filter(|motion| matches!(motion, Move::Retract { .. }))
    .count();
  assert_eq!(retract_count, 3, "one retract per pass");
}
