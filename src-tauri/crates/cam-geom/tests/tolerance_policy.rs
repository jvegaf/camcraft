//! E0.3 (W3): tolerance policy is explicit and operations use it.

use cam_geom::primitive;
use cam_geom::{
  Arc, Bounds, Contour, Point2, Segment, TolerancePolicy, Vertex, DEFAULT_CHORD, DEFAULT_EPSILON,
  DEFAULT_RESOLUTION,
};

#[test]
fn policy_defaults_match_system_design() {
  let p = TolerancePolicy::standard();
  assert_eq!(p.chord, DEFAULT_CHORD);
  assert_eq!(p.epsilon, DEFAULT_EPSILON);
  assert_eq!(p.resolution, DEFAULT_RESOLUTION);
  assert_eq!(p, TolerancePolicy::default());
}

#[test]
fn the_shipped_tolerances_are_the_floor() {
  // The owner's floor is one hundredth of a millimetre and it is the strictest tolerance the kernel may
  // use (task 117 S11). Both geometric tolerances sat below it until task 118 T2 made the arrangement
  // hold it; this test pins the numbers the crate ships so a value and its comment cannot drift apart
  // again — which is how `DEFAULT_EPSILON` came to be documented as "one micrometre" while holding a
  // nanometre.
  const FLOOR_MM: f64 = 0.01;
  assert_eq!(
    DEFAULT_EPSILON, FLOOR_MM,
    "the comparison tolerance is the floor"
  );
  assert_eq!(DEFAULT_CHORD, FLOOR_MM, "the chord tolerance is the floor");
  assert_eq!(
    cam_geom::DEFAULT_TOLERANCE,
    FLOOR_MM,
    "the chaining default is the same floor under its own name"
  );
  assert_eq!(
    TolerancePolicy::standard(),
    TolerancePolicy::uniform(FLOOR_MM),
    "the policy the kernel ships is the floor, with the kernel's own resolution"
  );
  // The one number finer than the floor is the computational resolution, which is not a tolerance the
  // part is measured against: it is how finely the arrangement tells two pieces apart (task 117 S13).
  assert_eq!(
    DEFAULT_RESOLUTION, 1.0e-6,
    "the computational resolution is not a geometric tolerance and does not follow the floor"
  );
}

#[test]
fn the_computational_resolution_is_finer_than_the_comparison_tolerance() {
  // The two numbers answer different questions and must not be the same one under two names: a
  // resolution at or above the comparison tolerance would make the arrangement unable to tell apart
  // anything the comparison already calls one edge. The value is justified numerically in
  // `tolerance.rs`: f64 noise at job scale is ~1e-9 mm and the finest real feature the kernel has had
  // to keep apart is 4.7e-5 mm, so one nanometre resolves it 47x over.
  assert_eq!(DEFAULT_RESOLUTION, 1.0e-6);
  assert!(
    DEFAULT_RESOLUTION <= DEFAULT_EPSILON,
    "the resolution ({DEFAULT_RESOLUTION}) must never be coarser than the comparison tolerance ({DEFAULT_EPSILON})"
  );
  // The observable property is that a caller's number never leaks into the kernel's granularity: at
  // any comparison tolerance, `uniform` leaves the resolution where the kernel put it. That is what
  // lets the comparison tolerance move to the floor without dragging the arrangement with it.
  for tolerance in [1.0e-9, 1.0e-6, 1.0e-2] {
    let p = TolerancePolicy::uniform(tolerance);
    assert_eq!(p.epsilon, tolerance);
    assert_eq!(
      p.resolution, DEFAULT_RESOLUTION,
      "`uniform` sets the comparison numbers only; the resolution is the kernel's own"
    );
  }
  let arranged = TolerancePolicy::uniform(0.01);
  assert_ne!(
    arranged.resolution, arranged.epsilon,
    "a policy that conflates the two is the defect this split removes"
  );
}

#[test]
fn proximity_uses_policy_epsilon() {
  let a = Point2::new(0.0, 0.0);
  let b = Point2::new(0.5e-6, 0.0);
  assert!(
    a.is_near(b, TolerancePolicy::uniform(1.0e-6)),
    "points closer than epsilon are near"
  );
  assert!(
    !a.is_near(b, TolerancePolicy::uniform(1.0e-7)),
    "points farther than epsilon are not near"
  );
}

#[test]
fn tessellation_uses_policy_chord() {
  let arc = Arc::new(Point2::ORIGIN, 10.0, 0.0, std::f64::consts::PI).expect("arc");
  let coarse = arc.step_count(TolerancePolicy::standard().with_chord(1.0));
  let fine = arc.step_count(TolerancePolicy::standard().with_chord(0.01));
  assert!(
    fine > coarse,
    "finer chord tolerance must produce more steps: coarse={coarse} fine={fine}"
  );
  let pts_coarse = arc.tessellate(TolerancePolicy::standard().with_chord(1.0));
  let pts_fine = arc.tessellate(TolerancePolicy::standard().with_chord(0.01));
  assert!(pts_fine.len() > pts_coarse.len());
}

#[test]
fn bounds_containment_uses_policy_epsilon() {
  let bounds = Bounds::from_points(&[Point2::new(0.0, 0.0), Point2::new(10.0, 10.0)]);
  let outside = Point2::new(10.0 + 5.0e-7, 5.0);
  assert!(bounds.contains(outside, TolerancePolicy::uniform(1.0e-6)));
  assert!(!bounds.contains(outside, TolerancePolicy::uniform(1.0e-8)));
}

#[test]
fn contour_tessellation_respects_policy() {
  let contour = primitive::circle(Point2::ORIGIN, 10.0).expect("circle");
  let coarse = contour.tessellate(TolerancePolicy::standard().with_chord(1.0));
  let fine = contour.tessellate(TolerancePolicy::standard().with_chord(0.01));
  assert!(
    fine.len() > coarse.len(),
    "contour tessellation must use policy chord: coarse={} fine={}",
    coarse.len(),
    fine.len()
  );
}

#[test]
fn public_operations_accept_explicit_policy() {
  let tol = TolerancePolicy::standard();
  let a = Point2::ORIGIN;
  let b = Point2::new(1.0, 0.0);
  let _ = a.is_near(b, tol);
  let bounds = Bounds::from_points(&[a, b]);
  let _ = bounds.contains(a, tol);
  let arc = Arc::new(Point2::ORIGIN, 5.0, 0.0, std::f64::consts::FRAC_PI_2).expect("arc");
  let _ = arc.step_count(tol);
  let _ = arc.tessellate(tol);
  let seg = Segment::Line(cam_geom::LineSeg::new(a, b));
  let mut out = Vec::new();
  seg.tessellate_into(tol, &mut out);
  let contour = Contour::new(
    vec![
      Vertex::new(Point2::new(5.0, 0.0), 1.0),
      Vertex::new(Point2::new(-5.0, 0.0), 1.0),
    ],
    true,
  )
  .expect("contour");
  let _ = contour.tessellate(tol);
  let _ = cam_geom::chain(&contour.segments(), tol);
}

#[test]
fn no_public_geom_operation_creates_its_own_tolerance_literal() {
  let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
  let excluded = ["tolerance.rs"]; // defaults are defined here by design
  let suspicious = [
    "tolerance: 0.001",
    "tolerance: 1.0e-6",
    "tolerance: 1e-6",
    "chord_tolerance: 0.001",
    "OFFSET_CHORD_TOLERANCE",
    "const DEFAULT_TOLERANCE: f64 = 1.0e-6",
    // Task 121 S3: the shrink guard's clamp used to *permit* a chord of one nanometre instead of
    // enforcing the floor, which is the one kernel line a sub-floor caller passed through.
    "chord.max(1.0e-6)",
  ];
  let mut violations = Vec::new();
  for entry in std::fs::read_dir(&src).expect("read cam-geom/src") {
    let entry = entry.expect("entry");
    let path = entry.path();
    if path.extension().and_then(|e| e.to_str()) != Some("rs") {
      continue;
    }
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    if excluded.iter().any(|e| *e == name) {
      continue;
    }
    let text = std::fs::read_to_string(&path).expect("read source");
    for needle in suspicious {
      if text.contains(needle) {
        violations.push(format!("{name}: contains `{needle}`"));
      }
    }
  }
  assert!(
    violations.is_empty(),
    "public geom operations must not create their own tolerance literals:\n{}",
    violations.join("\n")
  );
}
