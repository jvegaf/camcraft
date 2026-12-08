//! Behaviour of the toolpath generator: a `Toolpath` becomes motion, or a refusal that says why.

use cam_app::generate::{generate, GenerateError, GenerateRequest};
use cam_geom::{Contour, Point2};
use cam_model::{
  Board, BoardSideUp, Document, DrillingParams, Entity, EntityKind, IsolationKind, IsolationParams,
  Layer, LayerRole, MillingDirection, Operation, OriginCorner, Provenance, Side, Toolpath,
};
use cam_store::tools::{CuttingData, StoredTool, ToolGeometry, ToolKind};
use cam_units::{Length, UnitSystem};

fn board() -> Board {
  Board {
    width: Length::from_mm(100.0),
    height: Length::from_mm(80.0),
    thickness: Length::from_mm(1.6),
    origin: OriginCorner::BottomLeft,
    side_up: BoardSideUp::Top,
  }
}

fn square() -> Contour {
  Contour::from_points(
    &[
      Point2::new(10.0, 10.0),
      Point2::new(30.0, 10.0),
      Point2::new(30.0, 20.0),
      Point2::new(10.0, 20.0),
    ],
    true,
  )
  .unwrap()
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
      keep_pours: false,
    }),
  });
  document
}

fn document_with_drilling(dwell: f64) -> Document {
  let mut document = Document::new(board());
  document.layers.push(Layer {
    id: "L1".into(),
    name: "drill".into(),
    role: LayerRole::Drill,
    side: Side::Top,
    color: "#000000".into(),
    visible: true,
    source: Provenance::default(),
    entities: vec![Entity {
      id: "D1".into(),
      kind: EntityKind::Drill {
        center: Point2::new(20.0, 15.0),
        diameter: Length::from_mm(0.8),
      },
      source: Provenance::default(),
    }],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".into(),
    name: "Holes".into(),
    entity_ids: vec!["D1".into()],
    tool_id: Some("G1".into()),
    tool_number: 7,
    operation: Operation::Drilling(DrillingParams {
      cut_depth: Length::from_mm(1.6),
      peck_depth: Length::from_mm(0.0),
      dwell,
    }),
  });
  document
}

fn tool() -> StoredTool {
  StoredTool {
    geometry: ToolGeometry {
      id: "G1".into(),
      name_format: "{Diameter}".into(),
      tool_type: ToolKind::IsolationMill.raw(),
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

#[test]
fn a_tool_with_every_feed_resolves_to_a_non_empty_move_stream() {
  let document = document_with_isolation();
  let tools = vec![tool()];
  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a fully specified tool generates motion");

  assert_eq!(stream.move_count() > 0, true, "the stream holds cutting moves");
  assert_eq!(stream.segments.len(), 1);
  let segment = &stream.segments[0];
  assert_eq!(segment.name, "Top isolation");
  assert_eq!(segment.tool_number, 7, "the toolpath's number is authoritative");
  assert_eq!(segment.feed_rate, 100.0);
  assert_eq!(segment.plunge_rate, 30.0);
  assert_eq!(segment.spindle_speed, 18_000);
}

#[test]
fn a_tool_missing_a_cutting_field_is_refused_naming_tool_and_field() {
  let cases: [(&str, fn(&mut StoredTool)); 3] = [
    ("feed rate", |tool| tool.cutting.feed_rate = None),
    ("plunge rate", |tool| tool.cutting.plunge_rate = None),
    ("spindle speed", |tool| tool.cutting.spindle_speed = None),
  ];
  for (field, clear) in cases {
    let document = document_with_isolation();
    let mut tool = tool();
    clear(&mut tool);
    let tools = vec![tool];
    let error = generate(GenerateRequest {
      document: &document,
      toolpath_id: "TP1",
      tools: Some(&tools),
    })
    .expect_err("a tool without the field is refused");
    assert_eq!(
      error,
      GenerateError::MissingCuttingData {
        toolpath_id: "TP1".into(),
        tool: "G1".into(),
        field,
      }
    );
    let message = error.to_string();
    assert!(message.contains("G1"), "message names the tool: {message}");
    assert!(message.contains(field), "message names the field: {message}");
  }
}

#[test]
fn an_unknown_toolpath_id_is_refused_by_id() {
  let document = document_with_isolation();
  let tools = vec![tool()];
  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP404",
    tools: Some(&tools),
  })
  .expect_err("an unknown toolpath is refused");
  assert_eq!(
    error,
    GenerateError::UnknownToolpath {
      toolpath_id: "TP404".into()
    }
  );
  assert!(error.to_string().contains("TP404"));
}

#[test]
fn a_drilling_toolpath_with_a_non_zero_dwell_is_refused() {
  let document = document_with_drilling(0.5);
  let tools = vec![tool()];
  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a dwell the motion engine cannot express is a refusal, not a silent drop");
  assert_eq!(
    error,
    GenerateError::DwellUnsupported {
      toolpath_id: "TP1".into(),
      dwell: 0.5,
    }
  );
  let message = error.to_string();
  assert!(message.contains("TP1"), "message names the toolpath: {message}");
  assert!(message.contains("0.5"), "message names the dwell: {message}");
  assert!(
    message.contains("dwell"),
    "message says the dwell cannot be expressed: {message}"
  );
}

#[test]
fn an_unresolvable_entity_id_is_refused_by_entity() {
  let mut document = document_with_isolation();
  document.toolpaths[0].entity_ids = vec!["E404".into()];
  let tools = vec![tool()];
  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("an unknown entity is refused");
  assert_eq!(
    error,
    GenerateError::UnknownEntity {
      toolpath_id: "TP1".into(),
      entity_id: "E404".into(),
    }
  );
  assert!(error.to_string().contains("E404"));
}

#[test]
fn an_unopened_library_and_an_unresolvable_tool_are_each_refused() {
  let document = document_with_isolation();
  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: None,
  })
  .expect_err("no library open is a refusal");
  assert_eq!(
    error,
    GenerateError::NoToolLibrary {
      toolpath_id: "TP1".into()
    }
  );

  let tools = vec![tool()];
  let mut document = document_with_isolation();
  document.toolpaths[0].tool_id = Some("G404".into());
  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("an unknown tool id is a refusal");
  assert_eq!(
    error,
    GenerateError::UnknownTool {
      toolpath_id: "TP1".into(),
      tool_id: "G404".into(),
    }
  );
}
