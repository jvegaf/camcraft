//! G-GEO-07: `ToolShape` covers the seven `ToolKind`, or generation refuses naming the kinds whose
//! footprint it cannot sweep; simulating a 6 mm ball-nose leaves a hemisphere of 3 mm tip radius,
//! not a cylinder. The refusal and the footprint are verified in the same test.
//!
//! This file sits in `cam-cli` because it is the one crate that already links both sides the
//! criterion joins: `cam-app` (the generation that refuses) and `cam-sim` (the sweep that produces
//! the footprint). No crate between them links both.

use cam_app::generate::{generate, GenerateError, GenerateRequest};
use cam_geom::Point2;
use cam_model::{
  BoardSideUp, Document, Entity, EntityKind, IsolationKind, IsolationParams, Job, Layer, LayerRole,
  MillingDirection, Operation, OriginCorner, Provenance, Side, Toolpath,
};
use cam_move::{Move, Point3, ToolShape};
use cam_sim::{sweep, Heightfield};
use cam_store::tools::{CuttingData, StoredTool, ToolGeometry, ToolKind};
use cam_units::{Angle, Length, UnitSystem};

fn board() -> Job {
  Job {
    width: Length::from_mm(100.0),
    height: Length::from_mm(80.0),
    thickness: Length::from_mm(1.6),
    origin: OriginCorner::BottomLeft,
    side_up: BoardSideUp::Top,
  }
}

fn square() -> cam_geom::Contour {
  cam_geom::Contour::from_points(
    &[
      Point2::new(10.0, 10.0),
      Point2::new(30.0, 10.0),
      Point2::new(30.0, 20.0),
      Point2::new(10.0, 20.0),
    ],
    true,
  )
  .expect("square")
}

fn document_with_isolation() -> Document {
  let mut document = Document::new(board());
  document.layers.push(Layer {
    id: "L1".into(),
    name: "top".into(),
    role: LayerRole::CopperTop,
    side: Side::Top,
    color: "#cc0000".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "E1".into(),
      kind: EntityKind::Contour { contour: square() },
      source: Provenance::default(),
    }],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".into(),
    name: "Top isolation".into(),
    entity_ids: vec!["E1".into()],
    tool_id: Some("G1".into()),
    tool_number: 7,
    operation: Operation::Isolation(IsolationParams {
      passes: 1,
      overlap: 0.0,
      direction: MillingDirection::Climb,
      kind: IsolationKind::Full,
      cut_depth: Length::from_mm(0.1),
      pass_depth: Length::ZERO,
      target_width: None,
      keep_pours: false,
    }),
  });
  document
}

/// A fully specified tool of `kind`, so each refusal case breaks exactly one thing.
fn tool_of_kind(kind: ToolKind) -> StoredTool {
  StoredTool {
    geometry: ToolGeometry {
      id: "G1".into(),
      name_format: "{Diameter}".into(),
      tool_type: kind.raw(),
      units: UnitSystem::Mm,
      diameter: Some(Length::from_mm(0.2)),
      included_angle: None,
      flat_diameter: None,
      num_flutes: Some(1),
      flute_length: Some(Length::from_mm(5.0)),
      tip_radius: None,
      shank_diameter: Some(Length::from_mm(3.175)),
      overall_length: Some(Length::from_mm(20.0)),
      custom_attributes: None,
      tol_min: None,
      tol_max: None,
      destination: None,
    },
    cutting: CuttingData {
      id: "C1".into(),
      rate_units: UnitSystem::Mm,
      feed_rate: Some(100.0),
      plunge_rate: Some(30.0),
      spindle_speed: Some(18_000),
      stepdown: Some(Length::from_mm(0.05)),
      stepover: Some(Length::from_mm(0.1)),
      clear_stepover: Some(Length::from_mm(0.1)),
      tool_number: Some(7),
      notes: None,
    },
  }
}

/// The furthest distance from `centre` at which a cell on `centre`'s row is cut at all.
fn cut_radius_along_x(field: &Heightfield, centre: (f64, f64)) -> f64 {
  let grid = field.grid();
  let mut best_row = 0usize;
  let mut best_distance = f64::INFINITY;
  for row in 0..grid.rows {
    let point = field.cell_centre(0, row);
    let distance = (point.y - centre.1).abs();
    if distance < best_distance {
      best_distance = distance;
      best_row = row;
    }
  }
  let mut radius = 0.0f64;
  for column in 0..grid.columns {
    let point = field.cell_centre(column, best_row);
    if field.surface(column, best_row) < 0.0 {
      let distance = (point.x - centre.0).abs();
      if distance > radius {
        radius = distance;
      }
    }
  }
  radius
}

#[test]
fn generation_refuses_a_kind_lacking_its_data_and_a_ball_nose_sweeps_a_hemisphere_not_a_cylinder() {
  // --- Part 1: the refusal, naming the kind and the field it lacks. ---
  let refusals: [(ToolKind, &str, &str); 2] = [
    // A corner radius without its tip radius has no bull-nose footprint to sweep.
    (ToolKind::CornerRadius, "Corner radius", "tip radius"),
    // A V-bit without its included angle has no cone to sweep.
    (ToolKind::VBit, "V-bit", "included angle"),
  ];
  for (kind, kind_word, field_word) in refusals {
    let document = document_with_isolation();
    let tool = tool_of_kind(kind);
    let error = generate(GenerateRequest {
      document: &document,
      toolpath_id: "TP1",
      tools: Some(&[tool]),
    })
    .expect_err("a kind lacking the geometry its footprint needs is refused");
    assert!(
      matches!(error, GenerateError::ToolShapeIncomplete { .. }),
      "unexpected error for {kind:?}: {error}"
    );
    let message = error.to_string();
    assert!(
      message.contains("G1") && message.contains(kind_word) && message.contains(field_word),
      "the refusal names the tool, the kind and the missing field: {message}"
    );
  }

  // The same kinds with their data present do generate: the refusal is about the missing number,
  // not about the kind itself.
  for (kind, radius, angle, flat) in [
    (ToolKind::CornerRadius, Some(0.05), None, None),
    (ToolKind::VBit, None, Some(30.0), Some(0.05)),
    (ToolKind::BallNose, Some(0.1), None, None),
    (ToolKind::Drill, None, Some(118.0), None),
  ] {
    let document = document_with_isolation();
    let mut tool = tool_of_kind(kind);
    tool.geometry.tip_radius = radius.map(Length::from_mm);
    tool.geometry.included_angle = angle.map(Angle::from_degrees);
    tool.geometry.flat_diameter = flat.map(Length::from_mm);
    generate(GenerateRequest {
      document: &document,
      toolpath_id: "TP1",
      tools: Some(&[tool]),
    })
    .unwrap_or_else(|error| panic!("{kind:?} with its own data generates: {error}"));
  }

  // --- Part 2: the footprint. A 6 mm ball-nose leaves a hemisphere of 3 mm tip radius. ---
  let shape = ToolShape::ball_nose(Length::from_mm(6.0));
  // The tip is a point, the hemisphere reaches its full radius at its equator, and halfway down
  // its radius is sqrt(2*r*d - d^2) = sqrt(6.75) mm, never the cylinder's constant 3 mm.
  assert!(shape.radius_at(0.0).abs() < 1.0e-9, "the tip is a point");
  assert!(
    (shape.radius_at(3.0) - 3.0).abs() < 1.0e-9,
    "the hemisphere reaches its full radius at its equator, got {}",
    shape.radius_at(3.0)
  );
  assert!(
    (shape.radius_at(1.5) - 6.75f64.sqrt()).abs() < 1.0e-9,
    "halfway down the sphere's radius is sqrt(6.75), got {}",
    shape.radius_at(1.5)
  );

  // The same footprint, simulated: a plunge 1.5 mm deep with the ball nose cuts a disc of the
  // hemisphere's surface radius (sqrt(6.75) ≈ 2.598 mm), and a cylinder of the same diameter
  // would cut its full 3 mm radius. The two agree nowhere the difference is measurable.
  let centre = (20.0, 20.0);
  let plunge = Move::Feed {
    to: Point3::new(centre.0, centre.1, -1.5),
  };

  let mut ball_field = Heightfield::new(
    &Job {
      width: Length::from_mm(40.0),
      height: Length::from_mm(40.0),
      thickness: Length::from_mm(1.6),
      origin: OriginCorner::BottomLeft,
      side_up: BoardSideUp::Top,
    },
    Length::from_mm(0.25),
  )
  .expect("a small field fits");
  sweep::apply_move(
    &mut ball_field,
    Point3::new(centre.0, centre.1, 0.0),
    plunge,
    shape,
  );
  assert!(
    ball_field.surface_under(Point2::new(centre.0, centre.1)).unwrap() <= -1.49,
    "the tip reaches its full plunge depth"
  );
  let ball_radius = cut_radius_along_x(&ball_field, centre);
  assert!(
    (2.2..2.8).contains(&ball_radius),
    "the ball nose cuts to the hemisphere's surface radius sqrt(6.75) ≈ 2.598 mm, got {ball_radius}"
  );

  let mut cylinder_field = Heightfield::new(
    &Job {
      width: Length::from_mm(40.0),
      height: Length::from_mm(40.0),
      thickness: Length::from_mm(1.6),
      origin: OriginCorner::BottomLeft,
      side_up: BoardSideUp::Top,
    },
    Length::from_mm(0.25),
  )
  .expect("a small field fits");
  sweep::apply_move(
    &mut cylinder_field,
    Point3::new(centre.0, centre.1, 0.0),
    plunge,
    ToolShape::cylinder(Length::from_mm(6.0)),
  );
  let cylinder_radius = cut_radius_along_x(&cylinder_field, centre);
  assert!(
    cylinder_radius >= 2.8,
    "the control: a 6 mm cylinder cuts to its full 3 mm radius, got {cylinder_radius}"
  );
}
