//! Behaviour of the toolpath generator: a `Toolpath` becomes motion, or a refusal that says why.

use cam_app::generate::{
  generate, generate_document, GenerateError, GenerateRequest,
};
use cam_ops::{ncc_rest_region, non_copper_envelope};
use cam_app::{set_toolpath_selection, AppState, clear_non_copper, ClearedPass};
use cam_geom::{region::Region, Contour, Point2, TolerancePolicy, Vertex};
use cam_model::{
  Board, BoardSideUp, CutoutParams, Document, DrillingParams, Entity, EntityKind, FillMethod,
  IsolationKind, IsolationParams, Layer, LayerRole, MillingDirection, NonCopperClearParams,
  Operation, OriginCorner, PaintParams, PanelizeParams, Provenance, Side, SlotMode, Tab, TabKind,
  Toolpath,
};
use cam_move::Move;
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

fn document_with_drilling(dwell: f64) -> Document {
  document_with_drilling_hole(0.2, dwell)
}

/// O21, S17: a drill layer holding one `Slot` entity, and one drilling toolpath naming it at the
/// given slot mode.
fn document_with_slot(slot_mode: SlotMode) -> Document {
  let mut document = Document::new(board());
  document.layers.push(Layer {
    id: "L1".into(),
    name: "drill".into(),
    role: LayerRole::Drill,
    side: Side::Top,
    color: "#000000".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "S1".into(),
      kind: EntityKind::Slot {
        start: Point2::new(10.0, 10.0),
        end: Point2::new(20.0, 10.0),
        width: Length::from_mm(0.2),
      },
      source: Provenance::default(),
    }],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".into(),
    name: "Slots".into(),
    entity_ids: vec!["S1".into()],
    tool_id: Some("G1".into()),
    tool_number: 7,
    operation: Operation::Drilling(DrillingParams {
      cut_depth: Length::from_mm(1.6),
      peck_depth: Length::from_mm(0.0),
      dwell: 0.0,
      slot_mode,
    }),
  });
  document
}

/// A drill layer holding one `Drill` entity of `diameter`, and one drilling toolpath naming it.
fn document_with_drilling_hole(diameter: f64, dwell: f64) -> Document {
  let mut document = Document::new(board());
  document.layers.push(Layer {
    id: "L1".into(),
    name: "drill".into(),
    role: LayerRole::Drill,
    side: Side::Top,
    color: "#000000".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "D1".into(),
      kind: EntityKind::Drill {
        center: Point2::new(20.0, 15.0),
        diameter: Length::from_mm(diameter),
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
      slot_mode: SlotMode::Drill,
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

// --- Two tools carrying one number, and legacy holes stored as circular contours ---

/// A library tool under its own stable id, carrying `number` as its program number.
fn numbered_tool(id: &str, number: u32) -> StoredTool {
  let mut tool = tool();
  tool.geometry.id = id.into();
  tool.cutting.id = format!("C-{id}");
  tool.cutting.tool_number = Some(number);
  tool
}

/// The same, with the diameter the tool cuts, so a hole's diameter can be matched or mismatched.
fn numbered_tool_cutting(id: &str, number: u32, diameter: Length) -> StoredTool {
  let mut tool = numbered_tool(id, number);
  tool.geometry.diameter = Some(diameter);
  tool
}

/// A drill layer holding one entity built from `contour`, and one drilling toolpath naming it.
fn document_with_legacy_hole(contour: Contour) -> Document {
  let mut document = Document::new(board());
  document.layers.push(Layer {
    id: "L1".into(),
    name: "drill".into(),
    role: LayerRole::Drill,
    side: Side::Top,
    color: "#000000".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "H1".into(),
      kind: EntityKind::Contour { contour },
      source: Provenance::default(),
    }],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".into(),
    name: "Legacy holes".into(),
    entity_ids: vec!["H1".into()],
    tool_id: None,
    tool_number: 7,
    operation: Operation::Drilling(DrillingParams {
      cut_depth: Length::from_mm(1.6),
      peck_depth: Length::from_mm(0.0),
      dwell: 0.0,
      slot_mode: SlotMode::Drill,
    }),
  });
  document
}

/// A number that more than one library tool carries is not resolved by library order: the document
/// does not state that tie-break, so the toolpath is refused and both tools are named.
#[test]
fn two_library_tools_carrying_one_number_are_refused_naming_both() {
  let mut document = document_with_isolation();
  document.toolpaths[0].tool_id = None;
  assert_eq!(document.toolpaths[0].tool_number, 7);
  let tools = vec![numbered_tool("G1", 7), numbered_tool("G2", 7)];

  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a number two tools carry is refused, not resolved to the first in library order");
  assert_eq!(
    error,
    GenerateError::AmbiguousToolNumber {
      toolpath_id: "TP1".into(),
      tool_number: 7,
      tools: "G1, G2".into(),
    }
  );
  let message = error.to_string();
  for named in ["TP1", "tool number 7", "G1", "G2"] {
    assert!(message.contains(named), "message names {named}: {message}");
  }
}

/// Exactly one tool carrying the number keeps resolving: the refusal is about a tie, not about the
/// number path.
#[test]
fn one_library_tool_carrying_the_number_still_resolves() {
  let mut document = document_with_isolation();
  document.toolpaths[0].tool_id = None;
  let tools = vec![numbered_tool("G9", 7)];

  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("exactly one tool carries the number, so the toolpath resolves");

  assert!(stream.move_count() > 0, "the stream holds cutting moves");
  assert_eq!(stream.segments[0].tool_number, 7);
}

/// A legacy hole stored as a closed circular contour drills the contour's centre, and the contour's
/// diameter is the hole's: the FlatCAM semantics the model still loads. One plunge with one tool
/// produces one diameter, so this only generates for a tool the circle's diameter.
#[test]
fn a_drilling_toolpath_over_a_circle_drills_its_centre_with_its_diameter() {
  let centre = Point2::new(20.0, 15.0);
  // The two spellings a circle reaches a document in: the builder's two half-turn arcs, and the four
  // quarter arcs a DXF exporter writes. Both are one circle and neither may be a special case.
  let quarter = std::f64::consts::FRAC_PI_8.tan();
  let quartered = Contour::new(
    vec![
      Vertex::new(Point2::new(20.4, 15.0), quarter),
      Vertex::new(Point2::new(20.0, 15.4), quarter),
      Vertex::new(Point2::new(19.6, 15.0), quarter),
      Vertex::new(Point2::new(20.0, 14.6), quarter),
    ],
    true,
  )
  .expect("four quarter arcs are a circle");
  let circles = [
    cam_geom::primitive::circle(centre, 0.4).expect("a circle is a valid contour"),
    quartered,
  ];
  let tolerance = cam_geom::TolerancePolicy::default();

  for circle in circles {
    let document = document_with_legacy_hole(circle.clone());
    // The one tool that can drill a 0.8 mm circle is a 0.8 mm tool.
    let tools = vec![numbered_tool_cutting("G1", 7, Length::from_mm(0.8))];

    let stream = generate(GenerateRequest {
      document: &document,
      toolpath_id: "TP1",
      tools: Some(&tools),
    })
    .expect("a legacy hole stored as a circle generates instead of loading and failing");

    let landed = coordinates(&stream);
    assert!(
      landed
        .iter()
        .any(|(x, y, _)| (*x - 20.0).abs() < 1e-9 && (*y - 15.0).abs() < 1e-9),
      "the hole is drilled at the circle's centre: {landed:?}"
    );

    let (derived_centre, derived_radius) =
      cam_geom::primitive::as_circle(&circle, tolerance).expect("the contour is one circle");
    assert!(
      derived_centre.is_near(centre, tolerance),
      "the derived centre is the circle's centre: {derived_centre:?}"
    );
    assert!(
      (2.0 * derived_radius - 0.8).abs() < 1e-9,
      "the hole takes the circle's diameter: {}",
      2.0 * derived_radius
    );
    assert!(
      matches!(
        stream.segments[0].tool,
        cam_move::ToolShape::Cylinder { diameter } if (diameter.mm() - 0.8).abs() < 1e-9
      ),
      "the tool that cut it is the circle's own diameter, not another: {:?}",
      stream.segments[0].tool
    );
  }
}

/// A circle whose diameter is not the bound tool's cannot be drilled: one plunge with one tool
/// produces one diameter, so the mismatch is refused naming both rather than silently cut at the
/// tool's diameter.
#[test]
fn a_legacy_circle_wider_than_the_bound_tool_is_refused_naming_both_diameters() {
  let document = document_with_legacy_hole(
    cam_geom::primitive::circle(Point2::new(20.0, 15.0), 1.5).expect("a circle is a valid contour"),
  );
  // A Ø3.0 hole, and the Ø1.0 tool the toolpath is bound to.
  let tools = vec![numbered_tool_cutting("G1", 7, Length::from_mm(1.0))];

  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a Ø3.0 circle cannot be cut by a Ø1.0 tool");

  assert_eq!(
    error,
    GenerateError::DrillDiameterMismatch {
      toolpath_id: "TP1".into(),
      entity_id: "H1".into(),
      found: "a circle",
      hole_diameter: 3.0,
      tool_diameter: 1.0,
    }
  );
  let message = error.to_string();
  assert_eq!(
    message,
    "toolpath \"TP1\" cites entity \"H1\", a circle of diameter 3 mm, and the tool it is bound \
     to cuts 1 mm: one plunge with one tool produces one diameter, so the hole is refused rather \
     than bored at the tool's diameter"
  );
  for named in ["TP1", "H1", "3", "1"] {
    assert!(message.contains(named), "message names {named}: {message}");
  }
  assert!(
    message.contains("mm"),
    "message gives the diameters a unit: {message}"
  );
}

/// A `Drill` entity records the finished diameter of its hole, so the same rule that holds a legacy
/// circle to the bound tool holds the entity: a tool of that diameter drills it, at its centre.
#[test]
fn a_drilling_toolpath_over_a_matching_drill_entity_generates_motion() {
  let document = document_with_drilling_hole(0.8, 0.0);
  let tools = vec![numbered_tool_cutting("G1", 7, Length::from_mm(0.8))];

  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a drill entity the bound tool can cut generates motion");

  let landed = coordinates(&stream);
  assert!(
    landed
      .iter()
      .any(|(x, y, _)| (*x - 20.0).abs() < 1e-9 && (*y - 15.0).abs() < 1e-9),
    "the hole is drilled at the entity's centre: {landed:?}"
  );
  assert!(
    matches!(
      stream.segments[0].tool,
      cam_move::ToolShape::Cylinder { diameter } if (diameter.mm() - 0.8).abs() < 1e-9
    ),
    "the tool that cut it is the entity's own diameter: {:?}",
    stream.segments[0].tool
  );
}

/// A `Drill` entity whose recorded diameter is not the bound tool's cannot be drilled either: one
/// plunge with one tool produces one diameter, so the mismatch is refused naming both rather than
/// silently cut at the tool's diameter.
#[test]
fn a_drill_entity_wider_than_the_bound_tool_is_refused_naming_both_diameters() {
  let document = document_with_drilling_hole(0.8, 0.0);
  // A Ø0.8 hole, and the Ø0.2 tool the toolpath is bound to.
  let tools = vec![numbered_tool_cutting("G1", 7, Length::from_mm(0.2))];

  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a Ø0.8 drill entity cannot be cut by a Ø0.2 tool");

  let message = error.to_string();
  assert_eq!(
    message,
    "toolpath \"TP1\" cites entity \"D1\", a drill hole of diameter 0.8 mm, and the tool it is \
     bound to cuts 0.2 mm: one plunge with one tool produces one diameter, so the hole is refused \
     rather than bored at the tool's diameter"
  );
  for named in ["TP1", "D1", "0.8", "0.2"] {
    assert!(message.contains(named), "message names {named}: {message}");
  }
  assert!(
    message.contains("mm"),
    "message gives the diameters a unit: {message}"
  );
}

/// A difference no larger than the comparison tolerance is the same diameter, and still generates;
/// one beyond it is a different hole and is refused.
#[test]
fn a_drill_entity_within_tolerance_of_the_bound_tool_still_generates() {
  let tools = vec![numbered_tool_cutting("G1", 7, Length::from_mm(0.8))];
  let within = document_with_drilling_hole(0.805, 0.0);

  let stream = generate(GenerateRequest {
    document: &within,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a difference within epsilon is the tool's own diameter");
  assert!(
    !coordinates(&stream).is_empty(),
    "the tolerated hole still reaches the motion"
  );

  let beyond = document_with_drilling_hole(0.82, 0.0);
  let error = generate(GenerateRequest {
    document: &beyond,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a difference beyond epsilon is a different diameter, not a tolerance");
  assert!(
    matches!(error, GenerateError::DrillDiameterMismatch { .. }),
    "the refusal is the diameter mismatch: {error:?}"
  );
}

/// A closed contour that is not a circle cannot be drilled as a legacy hole, and the refusal names
/// the entity instead of drilling a guessed centre.
#[test]
fn a_drilling_toolpath_over_a_closed_non_circular_contour_is_refused_naming_the_entity() {
  let document = document_with_legacy_hole(square());
  let tools = vec![numbered_tool("G1", 7)];

  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a square contour is not a hole");

  assert_eq!(
    error,
    GenerateError::DrillContourNotCircular {
      toolpath_id: "TP1".into(),
      entity_id: "H1".into(),
    }
  );
  let message = error.to_string();
  assert!(message.contains("H1"), "message names the entity: {message}");
  assert!(
    message.contains("circle"),
    "message says what the contour would have to be: {message}"
  );
}

// --- Coverage tests added for review debts R3-002 and R3-003 ---

fn add_contour_entity(document: &mut Document, id: &str, contour: Contour) {
  document.layers[0].entities.push(Entity {
    id: id.into(),
    kind: EntityKind::Contour { contour },
    source: Provenance::default(),
  });
}

fn add_drill_entity(document: &mut Document, id: &str, centre: Point2, diameter: f64) {
  document.layers[0].entities.push(Entity {
    id: id.into(),
    kind: EntityKind::Drill {
      center: centre,
      diameter: Length::from_mm(diameter),
    },
    source: Provenance::default(),
  });
}

fn cutout_params(tabs: Vec<Tab>) -> CutoutParams {
  CutoutParams {
    margin: Length::from_mm(0.0),
    tabs,
    tab_kind: TabKind::MouseBites,
    pass_depth: Length::from_mm(0.0),
    cut_depth: Length::from_mm(1.6),
    cut_interiors: false,
    extracut_length: Length::ZERO,
    mouse_bite_diameter: Length::from_mm(0.8),
    mouse_bite_pitch: Length::from_mm(1.6),
  }
}

fn document_with_cutout(tabs: Vec<Tab>) -> Document {
  let mut document = document_with_isolation();
  document.toolpaths[0].operation = Operation::Cutout(cutout_params(tabs));
  document
}

fn mouse_bite_tab(position: f64) -> Tab {
  Tab {
    position,
    width: Length::from_mm(2.0),
    height: Length::from_mm(0.0),
  }
}

/// R3-002: the toolpath owns the program's `T` word, not the library record.
#[test]
fn the_toolpath_tool_number_is_what_the_emitted_segment_carries() {
  let mut document = document_with_isolation();
  // The library says 7 and the toolpath says 12. They must not coincide: if they did, a swapped
  // reading of the two numbers would pass this test.
  document.toolpaths[0].tool_number = 12;
  let library = tool();
  assert_eq!(
    library.cutting.tool_number,
    Some(7),
    "the library carries its own tool number, distinct from the toolpath's"
  );
  let tools = vec![library];

  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a fully specified tool generates motion");

  assert!(stream.move_count() > 0, "the stream holds cutting moves");
  assert_eq!(stream.segments.len(), 1);
  assert_eq!(
    stream.segments[0].tool_number, 12,
    "the toolpath's tool number is authoritative, not the library's 7"
  );
}

/// The drilling refusal is not the only drilling behaviour that needs a test: zero dwell works.
#[test]
fn a_drilling_toolpath_with_zero_dwell_generates_motion() {
  let document = document_with_drilling(0.0);
  let tools = vec![tool()];
  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a zero dwell is expressible, so the toolpath generates");

  assert_eq!(stream.segments.len(), 1);
  let moves = &stream.segments[0].moves;
  assert!(!moves.is_empty(), "the hole is drilled, not silently skipped");
  assert!(
    moves.iter().any(|m| matches!(
      m,
      Move::Feed { to } if (to.z.mm() + 1.6).abs() < 1.0e-9
    )),
    "some move cuts to the requested 1.6 mm depth: {moves:?}"
  );
  assert!(
    moves.iter().any(|m| matches!(m, Move::Retract { .. })),
    "the tool leaves the hole: {moves:?}"
  );
}

/// R3-003: a cutout generates, and its mouse-bite drills are appended to that motion.
#[test]
fn a_cutout_appends_its_mouse_bite_drills_to_the_contour_motion() {
  let tools = vec![tool()];
  // Same document and same cut parameters; only the mouse-bite tabs differ. With mouse bites the
  // profile gets no routing tabs either, so the contour motion is the un-tabbed one.
  let plain = document_with_cutout(Vec::new());
  let bitten = document_with_cutout(vec![mouse_bite_tab(0.25), mouse_bite_tab(0.75)]);
  assert_eq!(
    plain.toolpaths[0].operation,
    Operation::Cutout(cutout_params(Vec::new())),
    "the baseline is the same cutout with no tabs"
  );

  let contour_only = generate(GenerateRequest {
    document: &plain,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a cutout with no tabs generates its contour motion");
  let with_bites = generate(GenerateRequest {
    document: &bitten,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a cutout with mouse-bite tabs generates both contour and bites");

  assert_eq!(contour_only.segments.len(), 1);
  assert_eq!(with_bites.segments.len(), 1);
  let contour_moves = &contour_only.segments[0].moves;
  let moves = &with_bites.segments[0].moves;
  assert!(!contour_moves.is_empty(), "the contour itself cuts");
  assert!(
    moves.len() > contour_moves.len(),
    "mouse bites add motion to the contour: {} contour-only moves, {} with bites",
    contour_moves.len(),
    moves.len()
  );
  assert_eq!(
    &moves[..contour_moves.len()],
    contour_moves.as_slice(),
    "the contour motion is untouched and the bites follow it"
  );

  let extras = &moves[contour_moves.len()..];
  assert_eq!(
    extras.len() % 4,
    0,
    "each bite is rapid-to-centre, clearance rapid, plunge, retract: {extras:?}"
  );
  let mut centres = Vec::new();
  for bite in extras.chunks(4) {
    let (
      Move::Rapid { to: rapid },
      Move::Rapid { to: clearance },
      Move::Feed { to: plunge },
      Move::Retract { to: retract },
    ) = (bite[0], bite[1], bite[2], bite[3])
    else {
      panic!("a bite is two rapids, a plunge and a retract, saw {bite:?}");
    };
    assert!(
      (rapid.z.mm() - with_bites.safe_z.mm()).abs() < 1.0e-9,
      "the bite approaches at clearance: {rapid:?}"
    );
    assert!(
      (clearance.z.mm() - cam_ops::shared::PLUNGE_CLEARANCE_MM).abs() < 1.0e-9,
      "the bite drops to working clearance before the plunge: {clearance:?}"
    );
    assert_eq!(
      (rapid.x.mm(), rapid.y.mm()),
      (plunge.x.mm(), plunge.y.mm()),
      "the bite plunges where it was positioned, so it is a drill and not a contour move"
    );
    assert!(
      (plunge.z.mm() + 1.6).abs() < 1.0e-9,
      "the bite is drilled to the cutout depth: {plunge:?}"
    );
    assert_eq!(
      (retract.x.mm(), retract.y.mm()),
      (plunge.x.mm(), plunge.y.mm()),
      "the bite retracts up its own hole"
    );
    assert!(
      (retract.z.mm() - with_bites.safe_z.mm()).abs() < 1.0e-9,
      "the bite retracts to clearance: {retract:?}"
    );
    centres.push((plunge.x.mm(), plunge.y.mm()));
  }

  assert!(
    centres.len() >= 2,
    "both mouse-bite tabs get perforations: {centres:?}"
  );
  for (index, centre) in centres.iter().enumerate() {
    assert!(
      !centres[..index].contains(centre),
      "every perforation is its own hole: {centres:?}"
    );
  }
}

/// O21, S17: a slot cited by a drilling toolpath at the document's default (`Drill`) mode machines
/// as one hit at the slot's midpoint, at the depth the operation asks for, without any refusal.
#[test]
fn a_slot_drills_one_hit_at_its_midpoint_in_drill_mode() {
  let document = document_with_slot(SlotMode::Drill);
  let tools = vec![tool()];
  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("the slot machines without refusal");

  let moves = &stream.segments[0].moves;
  assert_eq!(
    moves.len(),
    4,
    "one hit: approach, clearance rapid, plunge, retract: {moves:?}"
  );
  for motion in moves {
    let to = motion.destination();
    assert!(
      (to.x.mm() - 15.0).abs() < 1.0e-9 && (to.y.mm() - 10.0).abs() < 1.0e-9,
      "every move of the hit sits on the slot's midpoint, got ({}, {})",
      to.x.mm(),
      to.y.mm()
    );
  }
  match &moves[0] {
    Move::Rapid { to } => {
      assert_eq!(to.z.mm(), 5.0, "the approach sits at the document's clearance");
    }
    other => panic!("the hit opens with a rapid, got {other:?}"),
  }
  match &moves[1] {
    Move::Rapid { to } => {
      assert_eq!(
        to.z.mm(),
        cam_ops::shared::PLUNGE_CLEARANCE_MM,
        "the hit rapids to working clearance before the plunge"
      );
    }
    other => panic!("the hit drops to working clearance with a rapid, got {other:?}"),
  }
  match &moves[2] {
    Move::Feed { to } => {
      assert_eq!(to.z.mm(), -1.6, "the plunge reaches the depth the operation asks for");
    }
    other => panic!("the hit plunges with a feed, got {other:?}"),
  }
  assert!(matches!(moves[3], Move::Retract { .. }), "{moves:?}");
}

/// O21, S17: the same slot at `Trajectory` mode machines as one routed pass along the slot's length,
/// at the depth the operation asks for, without any refusal.
#[test]
fn a_slot_routes_along_its_length_in_trajectory_mode() {
  let document = document_with_slot(SlotMode::Trajectory);
  let tools = vec![tool()];
  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("the slot machines without refusal");

  let moves = &stream.segments[0].moves;
  assert_eq!(
    moves.len(),
    5,
    "approach, clearance rapid, plunge, route, retract: {moves:?}"
  );
  match &moves[0] {
    Move::Rapid { to } => {
      assert_eq!(to.x.mm(), 10.0);
      assert_eq!(to.y.mm(), 10.0);
      assert_eq!(to.z.mm(), 5.0, "the approach sits at the document's clearance");
    }
    other => panic!("the slot opens with a rapid, got {other:?}"),
  }
  match &moves[1] {
    Move::Rapid { to } => {
      assert_eq!(
        to.z.mm(),
        cam_ops::shared::PLUNGE_CLEARANCE_MM,
        "the slot rapids to working clearance before the plunge"
      );
    }
    other => panic!("the slot drops to working clearance with a rapid, got {other:?}"),
  }
  match &moves[2] {
    Move::Feed { to } => {
      assert_eq!(to.x.mm(), 10.0);
      assert_eq!(to.y.mm(), 10.0);
      assert_eq!(to.z.mm(), -1.6, "the plunge reaches the depth the operation asks for");
    }
    other => panic!("the slot plunges with a feed, got {other:?}"),
  }
  match &moves[3] {
    Move::Feed { to } => {
      assert_eq!(to.x.mm(), 20.0, "the route runs the slot's full length");
      assert_eq!(to.y.mm(), 10.0);
      assert_eq!(to.z.mm(), -1.6, "the route stays at the depth the operation asks for");
    }
    other => panic!("the slot routes with a feed, got {other:?}"),
  }
  match &moves[4] {
    Move::Retract { to } => {
      assert_eq!(to.x.mm(), 20.0);
      assert_eq!(to.y.mm(), 10.0);
      assert_eq!(to.z.mm(), 5.0, "the retract lifts back to the document's clearance");
    }
    other => panic!("the slot closes with a retract, got {other:?}"),
  }
}

/// O21, S18: a 2x2 panel with 2 mm spacing emits one copy of the cited contour per grid position —
/// cell (row, column) at `(column * spacing_x, row * spacing_y)` — and the move count is exactly
/// the quadruple of one copy's.
#[test]
fn a_panelize_grid_emits_one_copy_of_the_contour_per_grid_position() {
  let panelize = |rows, columns| {
    let mut document = document_with_isolation();
    document.toolpaths[0].operation = Operation::Panelize(PanelizeParams {
      rows,
      columns,
      spacing_x: Length::from_mm(2.0),
      spacing_y: Length::from_mm(2.0),
      constrain_x: None,
      constrain_y: None,
    });
    document
  };
  let tools = vec![tool()];
  let stream = generate(GenerateRequest {
    document: &panelize(2, 2),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a panelize toolpath generates");
  let single = generate(GenerateRequest {
    document: &panelize(1, 1),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a one-cell panel generates");

  assert_eq!(
    stream.move_count(),
    4 * single.move_count(),
    "the move count is exactly the quadruple of one copy's"
  );

  let moves = &stream.segments[0].moves;
  // One copy is one approach rapid at safe Z, one clearance rapid, one plunge and one walk, so the
  // four approaches mark the four grid positions on the cited square's own start corner (10, 10).
  let starts: Vec<(f64, f64)> = moves
    .iter()
    .filter_map(|motion| match motion {
      Move::Rapid { to } if (to.z.mm() - stream.safe_z.mm()).abs() < 1.0e-9 => {
        Some((to.x.mm(), to.y.mm()))
      }
      _ => None,
    })
    .collect();
  let at = |x: f64, y: f64| {
    starts
      .iter()
      .any(|(sx, sy)| (sx - x).abs() < 1.0e-9 && (sy - y).abs() < 1.0e-9)
  };
  assert_eq!(starts.len(), 4, "one approach per copy: {starts:?}");
  assert!(at(10.0, 10.0), "cell (0,0) keeps the contour where it is: {starts:?}");
  assert!(at(12.0, 10.0), "cell (0,1) sits one spacing step along X: {starts:?}");
  assert!(at(10.0, 12.0), "cell (1,0) sits one spacing step along Y: {starts:?}");
  assert!(at(12.0, 12.0), "cell (1,1) sits one spacing step along both: {starts:?}");

  // A copy is separated by a through cut, so its pass reaches the board's own stock thickness.
  assert!(
    moves
      .iter()
      .any(|motion| matches!(motion, Move::Feed { to } if (to.z.mm() + 1.6).abs() < 1.0e-9)),
    "every copy cuts through the board thickness"
  );
}

/// R4-001: a slot routed as a trajectory cuts a groove the size of the bound tool, so the tool's
/// diameter is held to the slot's recorded width exactly as Drill mode holds it for its hit: one
/// mismatched pair is refused naming both diameters, never silently cut at the tool's size.
#[test]
fn a_trajectory_slot_whose_width_the_bound_tool_cannot_cut_is_refused() {
  let mut document = document_with_slot(SlotMode::Trajectory);
  if let EntityKind::Slot { width, .. } = &mut document.layers[0].entities[0].kind {
    *width = Length::from_mm(0.5);
  }
  let tools = vec![tool()];
  let error = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a 0.5 mm slot under a 0.2 mm tool is a refusal, not an over-cut groove");
  assert_eq!(
    error,
    GenerateError::DrillDiameterMismatch {
      toolpath_id: "TP1".into(),
      entity_id: "S1".into(),
      found: "a slot",
      hole_diameter: 0.5,
      tool_diameter: 0.2,
    },
    "{error:?}"
  );
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"S1\", a slot of diameter 0.5 mm, and the tool it is bound \
     to cuts 0.2 mm: one plunge with one tool produces one diameter, so the hole is refused rather \
     than bored at the tool's diameter",
    "the refusal names both diameters"
  );
}

/// O21, S18: a constrained panel is held to its declared cap, never silently ignored. A grid whose
/// extent exceeds the cap is refused naming the constraint; one that fits is emitted.
#[test]
fn a_panelize_grid_exceeding_a_declared_constraint_is_refused_naming_it() {
  let panelize = |constrain_x, constrain_y| {
    let mut document = document_with_isolation();
    document.toolpaths[0].operation = Operation::Panelize(PanelizeParams {
      rows: 3,
      columns: 3,
      // Three columns of a 20 mm wide square, 20 mm apart: the copies span 60 mm along X, and
      // three rows of a 10 mm tall square, 20 mm apart: 50 mm along Y.
      spacing_x: Length::from_mm(20.0),
      spacing_y: Length::from_mm(20.0),
      constrain_x,
      constrain_y,
    });
    document
  };
  let tools = vec![tool()];

  // X cap of 50 mm against a 60 mm grid: refused, naming the constraint and both numbers.
  let error = generate(GenerateRequest {
    document: &panelize(Some(Length::from_mm(50.0)), None),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a grid wider than the declared cap is a refusal");
  assert_eq!(
    error,
    GenerateError::PanelizeConstraintExceeded {
      toolpath_id: "TP1".into(),
      axis: "width",
      requested_mm: 60.0,
      maximum_mm: 50.0,
    },
    "{error:?}"
  );
  let message = error.to_string();
  assert!(message.contains("width"), "names the axis: {message}");
  assert!(message.contains("60"), "names the requested extent: {message}");
  assert!(message.contains("50"), "names the declared maximum: {message}");

  // Y cap of 40 mm against a 50 mm grid: the same refusal on the other axis.
  let error = generate(GenerateRequest {
    document: &panelize(None, Some(Length::from_mm(40.0))),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a grid taller than the declared cap is a refusal");
  assert_eq!(
    error,
    GenerateError::PanelizeConstraintExceeded {
      toolpath_id: "TP1".into(),
      axis: "height",
      requested_mm: 50.0,
      maximum_mm: 40.0,
    },
    "{error:?}"
  );

  // Caps that fit (60 mm and 50 mm exactly): the grid is emitted, constraint honoured.
  let stream = generate(GenerateRequest {
    document: &panelize(Some(Length::from_mm(60.0)), Some(Length::from_mm(50.0))),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a grid within its caps emits");
  assert!(stream.move_count() > 0, "the grid's copies exist");
}

/// DEBT-008: a negative spacing flips the grid's direction, it does not shrink it. The cap is
/// checked against the extent's magnitude, so a grid reaching 60 mm is refused by a 50 mm cap even
/// when the signed arithmetic would report -20 mm.
#[test]
fn a_negative_spacing_cannot_evade_a_declared_constraint() {
  let panelize = |spacing_x, spacing_y, constrain_x, constrain_y| {
    let mut document = document_with_isolation();
    document.toolpaths[0].operation = Operation::Panelize(PanelizeParams {
      rows: 3,
      columns: 3,
      spacing_x,
      spacing_y,
      constrain_x,
      constrain_y,
    });
    document
  };
  let tools = vec![tool()];

  // Three 20 mm wide copies 20 mm apart reach 60 mm whichever way the spacing points.
  let error = generate(GenerateRequest {
    document: &panelize(
      Length::from_mm(-20.0),
      Length::from_mm(20.0),
      Some(Length::from_mm(50.0)),
      None,
    ),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a negative spacing must not shrink the requested extent under the cap");
  assert_eq!(
    error,
    GenerateError::PanelizeConstraintExceeded {
      toolpath_id: "TP1".into(),
      axis: "width",
      requested_mm: 60.0,
      maximum_mm: 50.0,
    },
    "{error:?}"
  );

  // The same on Y: three 10 mm tall copies 20 mm apart reach 50 mm, over a 40 mm cap.
  let error = generate(GenerateRequest {
    document: &panelize(
      Length::from_mm(20.0),
      Length::from_mm(-20.0),
      None,
      Some(Length::from_mm(40.0)),
    ),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a negative spacing must not shrink the requested extent under the cap");
  assert_eq!(
    error,
    GenerateError::PanelizeConstraintExceeded {
      toolpath_id: "TP1".into(),
      axis: "height",
      requested_mm: 50.0,
      maximum_mm: 40.0,
    },
    "{error:?}"
  );

  // A cap the real extent fits under still emits: 60 mm and 50 mm exactly.
  let stream = generate(GenerateRequest {
    document: &panelize(
      Length::from_mm(-20.0),
      Length::from_mm(-20.0),
      Some(Length::from_mm(60.0)),
      Some(Length::from_mm(50.0)),
    ),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a grid within its caps emits whatever direction it grows in");
  assert!(stream.move_count() > 0, "the grid's copies exist");
}

/// DEBT-008: the grid is bounded absolutely before the nested loop, so a document with a huge
/// row/column count (or too many copies for its contour count) is refused instead of enqueuing
/// millions of `profile` calls. A grid under the cap still emits.
#[test]
fn a_panelize_grid_over_the_absolute_cap_is_refused_before_it_is_attempted() {
  let panelize = |rows, columns| {
    let mut document = document_with_isolation();
    document.toolpaths[0].operation = Operation::Panelize(PanelizeParams {
      rows,
      columns,
      spacing_x: Length::from_mm(2.0),
      spacing_y: Length::from_mm(2.0),
      constrain_x: None,
      constrain_y: None,
    });
    document
  };
  let tools = vec![tool()];

  // 100 000 x 100 000 cells is ten billion copies of the one cited contour: far past the cap.
  let error = generate(GenerateRequest {
    document: &panelize(100_000, 100_000),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a ten-billion-copy panel is a refusal, not an attempt");
  assert_eq!(
    error,
    GenerateError::PanelizeGridTooLarge {
      toolpath_id: "TP1".into(),
      rows: 100_000,
      columns: 100_000,
      contours: 1,
      cells: 10_000_000_000,
      copies: 10_000_000_000,
      max_cells: 1_000_000,
      max_copies: 10_000,
    },
    "{error:?}"
  );
  let message = error.to_string();
  assert!(message.contains("cap"), "names the cap: {message}");
  assert!(message.contains("100000"), "names rows and columns: {message}");
  assert!(message.contains("10000000000"), "names the requested cells and copies: {message}");

  // 200 x 200 cells fits the cell cap but is 40 000 copies: the copy cap alone refuses it.
  let error = generate(GenerateRequest {
    document: &panelize(200, 200),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("too many copies is a refusal even when the cell count fits");
  assert_eq!(
    error,
    GenerateError::PanelizeGridTooLarge {
      toolpath_id: "TP1".into(),
      rows: 200,
      columns: 200,
      contours: 1,
      cells: 40_000,
      copies: 40_000,
      max_cells: 1_000_000,
      max_copies: 10_000,
    },
    "{error:?}"
  );

  // A grid well under both caps still emits, one approach rapid per copy.
  let stream = generate(GenerateRequest {
    document: &panelize(10, 10),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a 10 x 10 panel is under the cap and emits");
  let approaches = stream.segments[0]
    .moves
    .iter()
    .filter(|motion| {
      matches!(motion, Move::Rapid { to } if (to.z.mm() - stream.safe_z.mm()).abs() < 1.0e-9)
    })
    .count();
  assert_eq!(approaches, 100, "one approach per copy");
}

/// R3-003, as revised: the one operation this generator still has no strategy for is refused in its
/// own words. `NonCopperClear` used to be the third and `Panelize` the second; the clearing tests
/// below hold the former to generating instead, and the panel tests above hold the latter.
#[test]
fn the_unsupported_operation_is_refused_with_its_own_message() {
  let unsupported: [(&str, &str, Operation); 1] = [
    (
      "Paint",
      "paint strategy",
      Operation::Paint(PaintParams {
        overlap: 0.0,
        offset: Length::from_mm(0.0),
        method: FillMethod::Standard,
        connect: false,
        contour: false,
        cut_depth: Length::from_mm(0.1),
      }),
    ),
  ];

  let tools = vec![tool()];
  let mut messages = Vec::new();
  for (name, reason_fragment, operation) in &unsupported {
    let (name, reason_fragment) = (*name, *reason_fragment);
    let mut document = document_with_isolation();
    document.toolpaths[0].operation = operation.clone();
    let error = generate(GenerateRequest {
      document: &document,
      toolpath_id: "TP1",
      tools: Some(&tools),
    })
    .expect_err("an operation this generator cannot compute is a refusal");

    match &error {
      GenerateError::UnsupportedOperation {
        toolpath_id,
        operation,
        reason,
      } => {
        assert_eq!(toolpath_id, "TP1", "the refusal names the toolpath");
        assert_eq!(operation, &name, "the refusal names its own operation");
        assert!(
          reason.contains(reason_fragment),
          "{name} is refused for its own reason: {reason}"
        );
      }
      other => panic!("{name} must be refused as unsupported, got {other:?}"),
    }

    let message = error.to_string();
    assert!(message.contains("TP1"), "message names the toolpath: {message}");
    assert!(
      message.contains(name),
      "message names its own operation: {message}"
    );
    assert!(
      message.contains(reason_fragment),
      "message carries its own reason: {message}"
    );
    for (other_name, _, _) in &unsupported {
      if *other_name != name {
        assert!(
          !message.contains(other_name),
          "{name}'s message must not be the generic one naming {other_name}: {message}"
        );
      }
    }
    messages.push(message);
  }

  assert_eq!(messages.len(), 1);
  // The generator's whole `Paint` sentence is pinned here, so a reworded message breaks a test
  // instead of slipping through on the bare `paint` fragment.
  assert_eq!(
    messages[0],
    "toolpath \"TP1\" uses Paint, which this generator does not compute: cam-ops has no \
     solder-mask paint strategy to call",
    "the generator's Paint sentence is pinned whole"
  );
}

// --- Non-copper clearing: the derivation the CLI applies, reached from the generator ---

/// A rectangle contour, closed, from `(x0, y0)` to `(x1, y1)`.
fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Contour {
  Contour::from_points(
    &[
      Point2::new(x0, y0),
      Point2::new(x1, y0),
      Point2::new(x1, y1),
      Point2::new(x0, y1),
    ],
    true,
  )
  .unwrap()
}

/// A 10 x 8 mm board whose outline layer holds the board rectangle and whose copper layer holds a
/// 3 x 2 mm square, with one non-copper clearing toolpath citing both.
///
/// The outline contour is what the cleared region is derived from; the copper square is what the
/// clearing protects. Both are cited by the toolpath because both are its geometry.
fn document_with_non_copper_clear(margin: Length, copper_offset: Option<Length>) -> Document {
  let mut document = Document::new(Board {
    width: Length::from_mm(10.0),
    height: Length::from_mm(8.0),
    ..board()
  });
  document.layers.push(Layer {
    id: "L1".into(),
    name: "outline".into(),
    role: LayerRole::Outline,
    side: Side::Both,
    color: "#00ff00".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "E1".into(),
      kind: EntityKind::Contour {
        contour: rectangle(0.0, 0.0, 10.0, 8.0),
      },
      source: Provenance::default(),
    }],
  });
  document.layers.push(Layer {
    id: "L2".into(),
    name: "top".into(),
    role: LayerRole::CopperTop,
    side: Side::Top,
    color: "#cc0000".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "E2".into(),
      kind: EntityKind::Contour {
        contour: rectangle(3.0, 3.0, 6.0, 5.0),
      },
      source: Provenance::default(),
    }],
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".into(),
    name: "Non-copper clear".into(),
    entity_ids: vec!["E1".into(), "E2".into()],
    tool_id: Some("G1".into()),
    tool_number: 7,
    operation: Operation::NonCopperClear(NonCopperClearParams {
      overlap: 0.2,
      margin,
      method: FillMethod::Standard,
      connect: false,
      contour: false,
      copper_offset,
      direction: MillingDirection::Climb,
      cut_depth: Length::from_mm(0.1),
      rest: false,
    }),
  });
  document
}

/// A 0.8 mm tool under the id the clearing document binds.
fn clearing_tool() -> StoredTool {
  numbered_tool_cutting("G1", 7, Length::from_mm(0.8))
}

/// Generate the clearing document's toolpath and return every point it moves to.
fn clearing_points(margin: Length, copper_offset: Option<Length>) -> Vec<(f64, f64, f64)> {
  let document = document_with_non_copper_clear(margin, copper_offset);
  let tools = vec![clearing_tool()];
  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a non-copper clearing toolpath generates its motion");
  assert_eq!(stream.segments.len(), 1, "one toolpath, one segment");
  coordinates(&stream)
}

/// The debt this test pays: `NonCopperClear` was refused because the derivation lived in `cam-cli`.
/// It generates now, through the same `cam-ops` entry point the CLI calls, and its motion stays
/// inside the board its outline layer describes.
#[test]
fn a_non_copper_clear_toolpath_generates_motion_inside_the_board() {
  let points = clearing_points(Length::ZERO, None);

  assert!(
    points.len() > 1,
    "clearing a board with copper on it is more than one move: {points:?}"
  );
  let epsilon = 1.0e-6;
  for (x, y, _) in &points {
    assert!(
      *x >= -epsilon && *x <= 10.0 + epsilon && *y >= -epsilon && *y <= 8.0 + epsilon,
      "every clearing move stays inside the 10 x 8 mm board, got ({x}, {y})"
    );
  }
}

/// The margin is the CLI's rule, kept: it insets the region the clearing may enter. A margin of
/// 2 mm confines every move to `2..8` by `2..6`; with no margin the clearing reaches past that box,
/// so the inset is the margin's doing and not the copper's.
///
/// `copper_offset: None` and `copper_offset: Some(0)` are the same distance from the copper, so they
/// must produce the same motion.
#[test]
fn a_non_copper_clear_margin_insets_the_cleared_region() {
  let epsilon = 1.0e-6;
  let inset = clearing_points(Length::from_mm(2.0), None);
  assert!(inset.len() > 1, "the inset region is still cleared: {inset:?}");
  for (x, y, _) in &inset {
    assert!(
      *x >= 2.0 - epsilon && *x <= 8.0 + epsilon && *y >= 2.0 - epsilon && *y <= 6.0 + epsilon,
      "a 2 mm margin confines clearing to the inset board, got ({x}, {y})"
    );
  }

  let uninset = clearing_points(Length::ZERO, None);
  assert!(
    uninset
      .iter()
      .any(|(x, y, _)| *x < 2.0 - epsilon || *x > 8.0 + epsilon || *y < 2.0 - epsilon || *y > 6.0 + epsilon),
    "without a margin the clearing reaches outside the inset box, so the margin is what narrowed it: \
     {uninset:?}"
  );

  assert_eq!(
    clearing_points(Length::ZERO, Some(Length::ZERO)),
    uninset,
    "a copper offset of zero is no offset at all, so the motion is the same"
  );
}

/// R3-003: a toolpath citing an entity of the wrong kind is refused, naming what it found.
#[test]
fn a_toolpath_citing_the_wrong_entity_kind_is_refused_naming_what_it_found() {
  let tools = vec![tool()];

  // A drilling toolpath citing an open contour: it has no centre to drill, so the kind is wrong.
  let mut drilling = document_with_drilling(0.0);
  add_contour_entity(
    &mut drilling,
    "C1",
    Contour::from_points(&[Point2::new(10.0, 10.0), Point2::new(30.0, 10.0)], false).unwrap(),
  );
  drilling.toolpaths[0].entity_ids = vec!["C1".into()];
  let error = generate(GenerateRequest {
    document: &drilling,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a drilling toolpath cannot drill an open contour");
  assert_eq!(
    error,
    GenerateError::WrongEntityKind {
      toolpath_id: "TP1".into(),
      entity_id: "C1".into(),
      expected: "drill hole",
      found: "contour",
    }
  );
  let message = error.to_string();
  assert!(message.contains("C1"), "message names the entity it found: {message}");
  assert!(
    message.contains("drill hole"),
    "message says what the operation needed: {message}"
  );
  assert!(
    message.contains("contour"),
    "message says the kind it found, so the operator need not look C1 up: {message}"
  );

  // A cutting toolpath citing a drill hole.
  let mut isolation = document_with_isolation();
  add_drill_entity(&mut isolation, "D1", Point2::new(20.0, 15.0), 0.8);
  isolation.toolpaths[0].entity_ids = vec!["D1".into()];
  let error = generate(GenerateRequest {
    document: &isolation,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect_err("a cutting toolpath cannot cut a drill hole");
  assert_eq!(
    error,
    GenerateError::WrongEntityKind {
      toolpath_id: "TP1".into(),
      entity_id: "D1".into(),
      expected: "contour",
      found: "drill hole",
    }
  );
  let message = error.to_string();
  assert!(message.contains("D1"), "message names the entity it found: {message}");
  assert!(
    message.contains("contour"),
    "message says what the operation needed: {message}"
  );
  assert!(
    message.contains("drill hole"),
    "message says the kind it found, so the operator need not look D1 up: {message}"
  );
}

/// A scratch directory for one test's round trip, removed by the test that made it.
fn scratch(name: &str) -> std::path::PathBuf {
  let directory = std::env::temp_dir().join(format!(
    "camcraft-generate-{name}-{}-{}",
    std::process::id(),
    std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .expect("time")
      .as_nanos()
  ));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("mkdir");
  directory
}

/// A drill layer holding one hole at each of `holes`, and one drilling toolpath per hole.
fn document_with_holes(holes: &[(&str, f64, f64)]) -> Document {
  let mut document = Document::new(board());
  document.layers.push(Layer {
    id: "L1".into(),
    name: "drill".into(),
    role: LayerRole::Drill,
    side: Side::Top,
    color: "#000000".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: holes
      .iter()
      .map(|(id, x, y)| Entity {
        id: (*id).into(),
        kind: EntityKind::Drill {
          center: Point2::new(*x, *y),
          diameter: Length::from_mm(0.2),
        },
        source: Provenance::default(),
      })
      .collect(),
  });
  document.toolpaths.push(Toolpath {
    id: "TP1".into(),
    name: "Holes".into(),
    entity_ids: vec![holes[0].0.into()],
    tool_id: Some("G1".into()),
    tool_number: 7,
    operation: Operation::Drilling(DrillingParams {
      cut_depth: Length::from_mm(1.6),
      peck_depth: Length::from_mm(0.0),
      dwell: 0.0,
      slot_mode: SlotMode::Drill,
    }),
  });
  document
}

/// Every coordinate the stream moves to, in order, so two streams can be compared as text too.
fn coordinates(stream: &cam_move::MoveStream) -> Vec<(f64, f64, f64)> {
  stream
    .segments
    .iter()
    .flat_map(|segment| segment.moves.iter())
    .map(|motion| {
      let to = motion.destination();
      (to.x.mm(), to.y.mm(), to.z.mm())
    })
    .collect()
}

/// The same document and toolpath must produce the same motion every time it is generated: the app
/// re-generates on every edit and the CLI generates the same document, so a stream that depended on
/// iteration order or on a value the input does not state would make two runs disagree.
#[test]
fn generating_the_same_document_twice_yields_an_identical_move_stream() {
  let document = document_with_isolation();
  let tools = vec![tool()];
  let generate_once = || {
    generate(GenerateRequest {
      document: &document,
      toolpath_id: "TP1",
      tools: Some(&tools),
    })
    .expect("a fully specified tool generates motion")
  };

  let first = generate_once();
  let second = generate_once();

  assert!(!coordinates(&first).is_empty(), "the stream holds motion");
  assert_eq!(
    coordinates(&first),
    coordinates(&second),
    "two generations of one document reach the same coordinates, in the same order"
  );
  assert_eq!(
    first, second,
    "two generations of one document are the same stream, move for move"
  );
}

/// Saving and loading the document is a round trip through the `.cmc` file the app writes, and the
/// motion it generates afterwards must be the one the in-memory document generates: a field the
/// writer drops or reorders would surface here as motion that differs.
#[test]
fn a_save_load_round_trip_yields_an_identical_move_stream() {
  let directory = scratch("round-trip");
  let document = document_with_isolation();
  let tools = vec![tool()];
  let path = directory.join("board.cmc");

  cam_store::document::save_document(&path, &document).expect("the document saves");
  let reloaded = cam_store::document::load_document(&path).expect("the document loads");

  let before = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("the saved document generates motion");
  let after = generate(GenerateRequest {
    document: &reloaded,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("the loaded document generates motion");

  assert!(
    !coordinates(&before).is_empty(),
    "the stream holds motion, so the comparison is not vacuous"
  );
  assert_eq!(
    before, after,
    "the loaded document generates the same stream as the one that was saved"
  );

  let _ = std::fs::remove_dir_all(&directory);
}

/// Re-pointing a toolpath must change the motion, and must change it to the *new* selection: the
/// stream a re-pointed toolpath generates is the new geometry's, not a cache of the old one, and the
/// segment still carries the toolpath's own name.
#[test]
fn a_repointed_toolpath_generates_the_new_selection_not_the_old_one() {
  let mut app = AppState::new(document_with_holes(&[("E1", 10.0, 10.0), ("E2", 40.0, 40.0)]));
  set_toolpath_selection(&mut app, "TP1", Some(&["E2".to_owned()]), None)
    .expect("the toolpath is re-pointed at the other hole");
  let tools = vec![tool()];

  let stream = generate(GenerateRequest {
    document: app.document(),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("the re-pointed toolpath generates motion");

  let landed = coordinates(&stream);
  assert!(
    landed
      .iter()
      .any(|(x, y, _)| (*x - 40.0).abs() < 1e-9 && (*y - 40.0).abs() < 1e-9),
    "the motion reaches the hole the toolpath now names: {landed:?}"
  );
  assert!(
    !landed
      .iter()
      .any(|(x, y, _)| (*x - 10.0).abs() < 1e-9 && (*y - 10.0).abs() < 1e-9),
    "the hole it named before is not cut: {landed:?}"
  );
  assert_eq!(
    stream.segments[0].name, "Holes",
    "the geometry moved, the name did not"
  );
}

// --- O19: Z passes, V-bit depth, and the NCC direction/contour/connect parameters ---

/// The depths a stream's feeds descend to, in order: a feed whose destination Z is below the
/// previous move's is a plunge.
fn plunge_depths_of(stream: &cam_move::MoveStream) -> Vec<f64> {
  let mut depths = Vec::new();
  let mut previous_z = f64::MAX;
  for segment in &stream.segments {
    for motion in &segment.moves {
      let to = motion.destination();
      if matches!(motion, Move::Feed { .. }) && to.z.mm() < previous_z - 1.0e-12 {
        depths.push(to.z.mm());
      }
      previous_z = to.z.mm();
    }
  }
  depths
}

/// The horizontal cutting moves of a stream, grouped per block (a block ends at its retract), as
/// ordered destinations.
fn cutting_blocks_of(stream: &cam_move::MoveStream) -> Vec<Vec<(f64, f64, f64)>> {
  let mut blocks: Vec<Vec<(f64, f64, f64)>> = Vec::new();
  let mut previous_z = f64::MAX;
  for segment in &stream.segments {
    for motion in &segment.moves {
      let to = motion.destination();
      let descends = to.z.mm() < previous_z - 1.0e-12;
      if matches!(motion, Move::Retract { .. }) {
        blocks.push(Vec::new());
      } else if matches!(motion, Move::Feed { .. } | Move::Arc { .. }) && !descends {
        if blocks.is_empty() {
          blocks.push(Vec::new());
        }
        blocks
          .last_mut()
          .expect("a block was just opened")
          .push((to.x.mm(), to.y.mm(), to.z.mm()));
      }
      previous_z = to.z.mm();
    }
  }
  blocks.into_iter().filter(|block| !block.is_empty()).collect()
}

/// The retracts of a stream.
fn retract_count_of(stream: &cam_move::MoveStream) -> usize {
  stream
    .segments
    .iter()
    .flat_map(|segment| segment.moves.iter())
    .filter(|motion| matches!(motion, Move::Retract { .. }))
    .count()
}

/// O19, S11: with an included angle and a tip declared in the library, isolation for a 0.3 mm
/// target width plunges to the depth `vbit_isolation_depth_mm` derives, not the nominal cut depth.
#[test]
fn a_library_v_bit_cuts_to_the_depth_that_produces_the_target_width() {
  let expected = cam_ops::vbit_isolation_depth_mm(0.3, 30.0, 0.2).expect("a reachable width");
  assert!(
    (expected - (0.3 - 0.2) / (2.0 * 15.0f64.to_radians().tan())).abs() < 1.0e-12,
    "sanity: the catalogue formula, got {expected}"
  );

  let mut document = document_with_isolation();
  if let Operation::Isolation(params) = &mut document.toolpaths[0].operation {
    params.cut_depth = Length::from_mm(0.5);
    params.target_width = Some(Length::from_mm(0.3));
  }
  let mut vbit_tool = tool();
  vbit_tool.geometry.tool_type = ToolKind::VBit.raw();
  vbit_tool.geometry.included_angle = Some(cam_units::Angle::from_degrees(30.0));
  vbit_tool.geometry.flat_diameter = Some(Length::from_mm(0.2));
  let tools = vec![vbit_tool];
  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a fully specified V-bit generates motion");

  assert_eq!(
    plunge_depths_of(&stream),
    vec![-expected],
    "the plunge reaches the V-bit depth for the target width, not the nominal 0.5 mm"
  );

  // Without a declared target width, the document's nominal cut depth stands.
  let mut document = document_with_isolation();
  if let Operation::Isolation(params) = &mut document.toolpaths[0].operation {
    params.cut_depth = Length::from_mm(0.5);
  }
  let mut vbit_tool = tool();
  vbit_tool.geometry.included_angle = Some(cam_units::Angle::from_degrees(30.0));
  vbit_tool.geometry.flat_diameter = Some(Length::from_mm(0.2));
  let tools = vec![vbit_tool];
  let stream = generate(GenerateRequest {
    document: &document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("a fully specified V-bit generates motion");
  assert_eq!(
    plunge_depths_of(&stream),
    vec![-0.5],
    "no target width keeps the nominal cut depth"
  );
}

/// A clearing document with two disjoint copper islands, so the fill reaches both and retracts
/// between them: the 10 x 8 mm board and outline layer of [`document_with_non_copper_clear`], a
/// second 2 x 2 mm copper square, and one clearing toolpath with `params`.
fn document_with_non_copper_clear_islands(params: NonCopperClearParams) -> Document {
  let mut document = document_with_non_copper_clear(Length::ZERO, None);
  document.layers[1].entities.push(Entity {
    id: "E3".into(),
    kind: EntityKind::Contour {
      contour: rectangle(7.0, 5.0, 9.0, 7.0),
    },
    source: Provenance::default(),
  });
  document.toolpaths[0].entity_ids.push("E3".into());
  document.toolpaths[0].operation = Operation::NonCopperClear(params);
  document
}

/// The base NCC parameters the O19 tests vary one field of at a time.
fn ncc_params(direction: MillingDirection) -> NonCopperClearParams {
  NonCopperClearParams {
    overlap: 0.2,
    margin: Length::ZERO,
    method: FillMethod::Standard,
    connect: false,
    contour: false,
    copper_offset: None,
    direction,
    cut_depth: Length::from_mm(0.1),
    rest: false,
  }
}

/// The fill contours of the two-island clearing document, through the derivation both the app and
/// the CLI call.
fn cleared_contours(params: NonCopperClearParams) -> Vec<cam_geom::Contour> {
  let document = document_with_non_copper_clear_islands(params);
  let toolpath = &document.toolpaths[0];
  let params = match &toolpath.operation {
    Operation::NonCopperClear(params) => params,
    _ => unreachable!("the fixture holds a clearing toolpath"),
  };
  cam_app::clear_non_copper(
    &document,
    toolpath,
    params,
    Length::from_mm(0.8),
    cam_geom::TolerancePolicy::default(),
    &[],
  )
  .expect("the islands clear")
  .contours
}

/// O19, S12: with `direction: Conventional` every fill contour is traversed the other way round
/// relative to `Climb`, and no other move or block changes.
#[test]
fn conventional_direction_reverses_every_fill_contour_relative_to_climb() {
  let climb = cleared_contours(ncc_params(MillingDirection::Climb));
  let conventional = cleared_contours(ncc_params(MillingDirection::Conventional));

  assert_eq!(
    climb.len(),
    conventional.len(),
    "the same contours, re-sensed"
  );
  for (a, b) in climb.iter().zip(conventional.iter()) {
    assert!(
      a.signed_area() * b.signed_area() < 0.0,
      "each fill contour flips its traversal sense"
    );
  }

  // And through the generator: no other move or block changes.
  let tools = vec![clearing_tool()];
  let climb_stream = generate(GenerateRequest {
    document: &document_with_non_copper_clear_islands(ncc_params(MillingDirection::Climb)),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("climb clears");
  let conventional_stream = generate(GenerateRequest {
    document: &document_with_non_copper_clear_islands(ncc_params(MillingDirection::Conventional)),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("conventional clears");

  assert_eq!(
    climb_stream.segments.len(),
    conventional_stream.segments.len()
  );
  assert_eq!(climb_stream.move_count(), conventional_stream.move_count());
  assert_eq!(
    retract_count_of(&climb_stream),
    retract_count_of(&conventional_stream)
  );
  let climb_blocks = cutting_blocks_of(&climb_stream);
  let conventional_blocks = cutting_blocks_of(&conventional_stream);
  assert_eq!(climb_blocks.len(), conventional_blocks.len());
  let epsilon = 1.0e-6;
  for (climb_block, conventional_block) in climb_blocks.iter().zip(conventional_blocks.iter()) {
    assert_eq!(
      conventional_block.len(),
      climb_block.len(),
      "the same contour, re-sensed"
    );
    // The conventional block is the climb block traversed the other way round: the reversed climb
    // sequence, up to the cyclic rotation a closed ring closes with.
    let climb_reversed: Vec<(f64, f64, f64)> = climb_block.iter().rev().copied().collect();
    let n = conventional_block.len();
    for offset in 0..n {
      let ok = climb_reversed.iter().enumerate().all(|(i, p)| {
        let q = conventional_block[(i + offset) % n];
        (p.0 - q.0).abs() < epsilon && (p.1 - q.1).abs() < epsilon && (p.2 - q.2).abs() < epsilon
      });
      if ok {
        break;
      }
      if offset + 1 == n {
        panic!(
          "each block's cutting points are the climb block's, traversed the other way round: climb {climb_block:?} vs conventional {conventional_block:?}"
        );
      }
    }
  }
}

/// O19, S13: with `contour` on, the program carries, besides the fill, a pass over the cleared
/// boundary; with `connect` on, the retract count between islands drops and no cutting move
/// changes.
#[test]
fn contour_adds_a_boundary_pass_and_connect_drops_inter_island_retracts() {
  let tools = vec![clearing_tool()];
  let fill = generate(GenerateRequest {
    document: &document_with_non_copper_clear_islands(ncc_params(MillingDirection::Climb)),
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("the fill cuts");
  let fill_blocks = cutting_blocks_of(&fill);

  // contour: one added block, appended after the fill, tracing the cleared boundary at the tool's
  // radius inset — the same ring the fill's first pass follows on this fixture, now cut twice.
  let mut contour_document =
    document_with_non_copper_clear_islands(ncc_params(MillingDirection::Climb));
  if let Operation::NonCopperClear(params) = &mut contour_document.toolpaths[0].operation {
    params.contour = true;
  }
  let contour = generate(GenerateRequest {
    document: &contour_document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("the boundary pass cuts");
  let contour_blocks = cutting_blocks_of(&contour);
  assert!(
    contour_blocks.len() > fill_blocks.len(),
    "the boundary pass is added to the fill: {} -> {}",
    fill_blocks.len(),
    contour_blocks.len()
  );
  // The appended blocks trace the cleared boundary: every added point sits on a boundary the
  // cleared region keeps — 0.4 mm in from the 10 x 8 mm board edge, or 0.4 mm off a copper island
  // (the keep-out the tool's edge must hold) — at the cut depth.
  let islands: [(f64, f64, f64, f64); 2] = [(3.0, 3.0, 6.0, 5.0), (7.0, 5.0, 9.0, 7.0)];
  let on_ring = |(x, y, z): &(f64, f64, f64)| -> bool {
    let (x, y) = (*x, *y);
    let inset = (x.min(10.0 - x)).min(y.min(8.0 - y));
    let off_island = islands.iter().any(|(x0, y0, x1, y1)| {
      // The keep-out the tool's edge must hold is the copper grown by the tool radius, so the ring
      // around an island runs on that grown rectangle's perimeter.
      let (gx0, gy0, gx1, gy1) = (x0 - 0.4, y0 - 0.4, x1 + 0.4, y1 + 0.4);
      let on_x_edge = (x - gx0).abs() < 1.0e-6 || (x - gx1).abs() < 1.0e-6;
      let on_y_edge = (y - gy0).abs() < 1.0e-6 || (y - gy1).abs() < 1.0e-6;
      (on_x_edge && y >= gy0 - 1.0e-6 && y <= gy1 + 1.0e-6)
        || (on_y_edge && x >= gx0 - 1.0e-6 && x <= gx1 + 1.0e-6)
    });
    ((inset - 0.4).abs() < 1.0e-6 || off_island) && (z + 0.1).abs() < 1.0e-9
  };
  for block in &contour_blocks[fill_blocks.len()..] {
    assert!(
      !block.is_empty() && block.iter().all(on_ring),
      "every added block traces the cleared boundary ring: {block:?}"
    );
  }

  // connect: fewer retracts, and not one cutting move changes. The fill is already one joined
  // path, so the retract left to drop is the one before the appended boundary pass.
  let mut connect_document = contour_document;
  if let Operation::NonCopperClear(params) = &mut connect_document.toolpaths[0].operation {
    params.connect = true;
  }
  let connect = generate(GenerateRequest {
    document: &connect_document,
    toolpath_id: "TP1",
    tools: Some(&tools),
  })
  .expect("the connected fill cuts");
  let contour_retracts = retract_count_of(&contour);
  assert!(
    retract_count_of(&connect) < contour_retracts,
    "connecting lowers the retract count: {contour_retracts} -> {}",
    retract_count_of(&connect)
  );
  // The blocks join, so compare the cutting moves themselves: every destination, in order.
  let connect_cuts: Vec<(f64, f64, f64)> = cutting_blocks_of(&connect).concat();
  let contour_cuts: Vec<(f64, f64, f64)> = contour_blocks.concat();
  assert_eq!(
    connect_cuts, contour_cuts,
    "connecting changes no cutting move"
  );
}

// --- Rest machining (O20, S14): a second clearing pass on the same layer repeats no move ---

/// A 100 x 60 mm board whose copper holds two slabs with a 2 mm gap between them, and two
/// non-copper clearing toolpaths on the same layer: the coarse one with a 3.0 mm tool, the fine
/// one with a 0.8 mm tool and `rest` on.
///
/// The region to clear is the board minus the two slabs: a wide frame the 3.0 mm tool sweeps, and
/// the 2 mm gap — a channel narrower than the coarse tool's fill can enter (its fill insets the
/// tool radius from each wall), which the 0.8 mm tool clears. The coarse pass therefore leaves the
/// channel, and the rest pass is exactly that remainder.
fn document_with_rest_clearing() -> Document {
  let mut document = Document::new(Board {
    width: Length::from_mm(100.0),
    height: Length::from_mm(60.0),
    ..board()
  });
  document.layers.push(Layer {
    id: "L1".into(),
    name: "outline".into(),
    role: LayerRole::Outline,
    side: Side::Both,
    color: "#00ff00".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![Entity {
      id: "E1".into(),
      kind: EntityKind::Contour {
        contour: rectangle(0.0, 0.0, 100.0, 60.0),
      },
      source: Provenance::default(),
    }],
  });
  document.layers.push(Layer {
    id: "L2".into(),
    name: "top".into(),
    role: LayerRole::CopperTop,
    side: Side::Top,
    color: "#cc0000".into(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![
      Entity {
        id: "E2".into(),
        kind: EntityKind::Contour {
          contour: rectangle(30.0, 10.0, 48.0, 50.0),
        },
        source: Provenance::default(),
      },
      Entity {
        id: "E3".into(),
        kind: EntityKind::Contour {
          contour: rectangle(50.0, 10.0, 70.0, 50.0),
        },
        source: Provenance::default(),
      },
    ],
  });
  for (id, tool_id, tool_number, rest) in [
    ("TP1", "G-coarse", 1, false),
    ("TP2", "G-fine", 2, true),
  ] {
    document.toolpaths.push(Toolpath {
      id: id.into(),
      name: if rest { "Rest clear" } else { "Coarse clear" }.into(),
      entity_ids: vec!["E1".into(), "E2".into(), "E3".into()],
      tool_id: Some(tool_id.into()),
      tool_number,
      operation: Operation::NonCopperClear(NonCopperClearParams {
        overlap: 0.5,
        margin: Length::ZERO,
        method: FillMethod::Standard,
        connect: false,
        contour: false,
        copper_offset: None,
        direction: MillingDirection::Climb,
        cut_depth: Length::from_mm(0.1),
        rest,
      }),
    });
  }
  document
}

/// The rest document's two library tools: a coarse 3 mm mill and a fine 0.8 mm mill.
fn rest_tools() -> Vec<StoredTool> {
  vec![
    numbered_tool_cutting("G-coarse", 1, Length::from_mm(3.0)),
    numbered_tool_cutting("G-fine", 2, Length::from_mm(0.8)),
  ]
}

/// The XY length of every move of a stream, cut and travel alike: the figure the parity baseline
/// calls `path_mm`.
fn path_mm(stream: &cam_move::MoveStream) -> f64 {
  let mut total = 0.0;
  for segment in &stream.segments {
    let mut previous: Option<cam_move::Point3> = None;
    for movement in &segment.moves {
      let to = movement.destination();
      if let Some(from) = previous {
        let a = from.xy();
        let b = to.xy();
        total += ((b.x - a.x) * (b.x - a.x) + (b.y - a.y) * (b.y - a.y)).sqrt();
      }
      previous = Some(to);
    }
  }
  total
}

/// O20, S14 (G-JOB-11): a rest pass on the same layer repeats no move the first pass covered and
/// its `path_mm` is smaller than the first pass's.
#[test]
fn a_rest_pass_repeats_no_move_the_first_pass_covered_and_cuts_less() {
  let generated = generate_document(&document_with_rest_clearing(), Some(&rest_tools()))
    .expect("both clearing toolpaths generate");
  let mut segments = generated.stream.segments.iter();
  let coarse = segments.next().expect("the coarse pass has a segment");
  let fine = segments.next().expect("the rest pass has a segment");

  let coarse_mm = path_mm(&cam_move::MoveStream {
    segments: vec![coarse.clone()],
    safe_z: generated.stream.safe_z,
    home: generated.stream.home,
  });
  let fine_mm = path_mm(&cam_move::MoveStream {
    segments: vec![fine.clone()],
    safe_z: generated.stream.safe_z,
    home: generated.stream.home,
  });
  assert!(
    fine_mm < coarse_mm,
    "the rest pass cuts less than the first pass: coarse {coarse_mm} mm, rest {fine_mm} mm"
  );

  // No repeated coverage: the fine pass's cutting moves stay inside the remainder the coarse pass
  // left — the clearing boundary minus the band the coarse tool swept at its own diameter. The
  // derivation hands that remainder to the fill, so every cutting destination is inside it.
  let coarse_pass = &generated.clears[0];
  let envelope = non_copper_envelope(
    &Region::new(vec![rectangle(0.0, 0.0, 100.0, 60.0)])
      .expect("board region")
      .normalize(TolerancePolicy::default())
      .expect("normalize")
      .region,
    &[
      rectangle(30.0, 10.0, 48.0, 50.0),
      rectangle(50.0, 10.0, 70.0, 50.0),
    ],
    0.0,
    0.0,
    TolerancePolicy::default(),
  )
  .expect("envelope");
  let remainder = ncc_rest_region(
    &envelope,
    &coarse_pass.contours,
    coarse_pass.diameter,
    TolerancePolicy::default(),
  )
  .expect("remainder");
  assert!(
    !remainder.boundaries.is_empty(),
    "a coarse tool leaves a channel the fine tool clears"
  );
  let tolerance = TolerancePolicy::default();
  for movement in &fine.moves {
    if matches!(
      movement,
      cam_move::Move::Feed { .. }
        | cam_move::Move::Arc { .. }
        | cam_move::Move::Helix { .. }
    ) {
      let at = movement.destination().xy();
      assert!(
        remainder.contains(at, tolerance),
        "the rest pass cuts at ({}, {}), outside the remainder the first pass left",
        at.x,
        at.y
      );
    }
  }
}

/// R3-001 + R4-001: a rest pass on another layer — two sides sharing the board outline —
/// subtracts nothing though both toolpaths cite it: the motion is the no-history motion.
#[test]
fn a_rest_pass_ignores_the_passes_of_other_layers() {
  let mut document = Document::new(Board {
    width: Length::from_mm(100.0),
    height: Length::from_mm(60.0),
    ..board()
  });
  let board = || Entity {
    id: String::new(),
    kind: EntityKind::Contour { contour: rectangle(0.0, 0.0, 10.0, 8.0) },
    source: Provenance::default(),
  };
  document.layers = vec![
    Layer { id: "L-outline".into(), name: "outline".into(), role: LayerRole::Outline, side: Side::Both, color: "#888888".into(), visible: true, apertures: Vec::new(), source: Provenance::default(), entities: vec![Entity { id: "E1".into(), ..board() }] },
    Layer { id: "L-top".into(), name: "top".into(), role: LayerRole::CopperTop, side: Side::Top, color: "#cc0000".into(), visible: true, apertures: Vec::new(), source: Provenance::default(), entities: vec![Entity { id: "E2".into(), ..board() }] },
    Layer { id: "L-bottom".into(), name: "bottom".into(), role: LayerRole::CopperBottom, side: Side::Bottom, color: "#0000cc".into(), visible: true, apertures: Vec::new(), source: Provenance::default(), entities: vec![Entity { id: "E3".into(), ..board() }] },
  ];
  let params = || NonCopperClearParams {
    overlap: 0.5,
    margin: Length::ZERO,
    method: FillMethod::Standard,
    connect: false,
    contour: false,
    copper_offset: None,
    direction: MillingDirection::Climb,
    cut_depth: Length::from_mm(0.1),
    rest: false,
  };
  document.toolpaths = vec![
    Toolpath { id: "TP-bottom".into(), name: "bottom".into(), entity_ids: vec!["E1".into(), "E3".into()], tool_id: Some("G1".into()), tool_number: 2, operation: Operation::NonCopperClear(params()) },
    Toolpath { id: "TP-top".into(), name: "top".into(), entity_ids: vec!["E1".into(), "E2".into()], tool_id: Some("G1".into()), tool_number: 2, operation: Operation::NonCopperClear(params()) },
  ];
  let tolerance = cam_geom::TolerancePolicy::default();
  let diameter = Length::from_mm(0.8);
  let clear = |index: usize, rest: bool, prior: &[ClearedPass]| {
    let mut params = params();
    params.rest = rest;
    clear_non_copper(&document, &document.toolpaths[index], &params, diameter, tolerance, prior)
      .expect("the side clears")
  };
  let bottom = clear(0, false, &[]);
  // Prior pass on the other face: its layers include L-bottom, not L-top.
  let prior = &[ClearedPass {
    toolpath_id: "TP-bottom".into(),
    entity_ids: document.toolpaths[0].entity_ids.clone(),
    layer_ids: vec!["L-bottom".into(), "L-outline".into()],
    contours: bottom.contours,
    diameter: diameter.mm(),
  }];
  let held = clear(1, true, prior);
  let alone = clear(1, false, &[]);

  assert_eq!(
    held.moves, alone.moves,
    "a cross-layer prior pass holds nothing back"
  );
}

/// A filled board profile (outer loop) with a large internal cutout (inner loop) is not a stroke
/// band, so the board is the outer loop's interior: clearing must reach the material between the
/// cutout and the outer edge instead of stopping at the cutout.
#[test]
fn a_filled_board_outline_with_a_large_cutout_clears_the_outer_interior() {
  let mut document = document_with_non_copper_clear(Length::ZERO, None);
  document.board = Board {
    width: Length::from_mm(15.275),
    height: Length::from_mm(40.0),
    ..board()
  };
  // Outer 15.275 x 40 (611 mm²) and a 12.7 x 39.3 cutout (~499 mm²): the material left is a
  // ~1 mm band, the area ratio a thin stroke also has, but the cutout is not a stroke.
  document.layers[0].entities = vec![
    Entity {
      id: "E1".into(),
      kind: EntityKind::Contour {
        contour: rectangle(0.0, 0.0, 15.275, 40.0),
      },
      source: Provenance::default(),
    },
    Entity {
      id: "E4".into(),
      kind: EntityKind::Contour {
        contour: rectangle(1.2875, 0.35, 13.9875, 39.65).reverse(),
      },
      source: Provenance::default(),
    },
  ];
  document.toolpaths[0].entity_ids = vec!["E1".into(), "E4".into(), "E2".into()];
  let toolpath = &document.toolpaths[0];
  let Operation::NonCopperClear(params) = &toolpath.operation else {
    unreachable!("the fixture is a clearing toolpath")
  };
  let cleared = clear_non_copper(
    &document,
    toolpath,
    params,
    Length::from_mm(0.135),
    TolerancePolicy::default(),
    &[],
  )
  .expect("the board clears");
  let min_x = cleared
    .contours
    .iter()
    .flat_map(|contour| contour.vertices())
    .map(|vertex| vertex.point.x)
    .fold(f64::INFINITY, f64::min);
  assert!(
    min_x < 1.0,
    "the clear reaches the material between the cutout (x = 1.2875) and the outer edge (x = 0), \
     got min x = {min_x}"
  );
}

/// A filled board profile whose cutout is a uniform inset of the outer loop: every inner vertex
/// sits the same distance from the outer boundary, which the width-ratio test alone reads as a
/// stroke band. It is not one -- a stroke is a fraction of a millimetre wide -- so the board is the
/// outer loop's interior and clearing must reach the material around the cutout.
#[test]
fn a_filled_board_outline_with_a_uniformly_inset_cutout_clears_the_outer_interior() {
  let mut document = document_with_non_copper_clear(Length::ZERO, None);
  document.board = Board {
    width: Length::from_mm(15.275),
    height: Length::from_mm(40.0),
    ..board()
  };
  // Outer 15.275 x 40 (611 mm²) and a uniform 2 mm inset cutout: the material band is ~1.86 mm,
  // wide enough to be a board frame yet inside the 0.9..1.1 width ratio the stroke test allows.
  document.layers[0].entities = vec![
    Entity {
      id: "E1".into(),
      kind: EntityKind::Contour {
        contour: rectangle(0.0, 0.0, 15.275, 40.0),
      },
      source: Provenance::default(),
    },
    Entity {
      id: "E4".into(),
      kind: EntityKind::Contour {
        contour: rectangle(2.0, 2.0, 13.275, 38.0).reverse(),
      },
      source: Provenance::default(),
    },
  ];
  document.layers[1].entities = vec![Entity {
    id: "E2".into(),
    kind: EntityKind::Contour {
      contour: rectangle(6.0, 6.0, 8.0, 8.0),
    },
    source: Provenance::default(),
  }];
  document.toolpaths[0].entity_ids = vec!["E1".into(), "E4".into(), "E2".into()];
  let toolpath = &document.toolpaths[0];
  let Operation::NonCopperClear(params) = &toolpath.operation else {
    unreachable!("the fixture is a clearing toolpath")
  };
  let cleared = clear_non_copper(
    &document,
    toolpath,
    params,
    Length::from_mm(0.135),
    TolerancePolicy::default(),
    &[],
  )
  .expect("the board clears");
  let min_x = cleared
    .contours
    .iter()
    .flat_map(|contour| contour.vertices())
    .map(|vertex| vertex.point.x)
    .fold(f64::INFINITY, f64::min);
  assert!(
    min_x < 1.0,
    "the clear reaches the material between the cutout (x = 2) and the outer edge (x = 0), \
     got min x = {min_x}"
  );
}

/// The corpus top clear must cover the clearable area after the split chains are fixed.
///
/// The clearable area for the tool centre is the board inset by the tool radius minus the
/// protected copper grown by that radius: `non_copper_envelope` with both margins at the radius.
/// A chain that skips a band or loses a lobe leaves measurable material outside the swept band.
#[test]
fn corpus_top_clear_covers_the_clearable_area() {
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
  let imported = cam_import::import_folder(
    &root.join("fixtures/corpus/kicad-2l-simple"),
    &cam_import::ImportOptions { tolerance: 0.01 },
  )
  .expect("the corpus board imports");
  let mut document = imported.document;
  document.setup.safe_z = Length::from_mm(1.0);

  let mut entity_ids = Vec::new();
  for role in [LayerRole::CopperTop, LayerRole::Outline] {
    for layer in document.layers.iter().filter(|layer| layer.role == role) {
      entity_ids.extend(layer.entities.iter().map(|entity| entity.id.clone()));
    }
  }
  document.toolpaths.push(Toolpath {
    id: "TP1".to_owned(),
    name: "Top clear".to_owned(),
    entity_ids: entity_ids.clone(),
    tool_id: None,
    tool_number: 1,
    operation: Operation::NonCopperClear(NonCopperClearParams {
      overlap: 0.6,
      margin: Length::from_mm(0.0),
      method: FillMethod::Standard,
      connect: false,
      contour: false,
      copper_offset: None,
      direction: MillingDirection::Climb,
      cut_depth: Length::from_mm(0.1),
      rest: false,
    }),
  });
  let toolpath = document.toolpaths.last().expect("the clearing toolpath");
  let Operation::NonCopperClear(params) = &toolpath.operation else {
    unreachable!("the toolpath clears non-copper")
  };
  let tol = TolerancePolicy::default();
  let diameter = 0.135;
  let cleared = clear_non_copper(&document, toolpath, params, Length::from_mm(diameter), tol, &[])
    .expect("the corpus top clear completes");
  assert!(
    cleared.degraded.is_none(),
    "the corpus top clear is complete: {:?}",
    cleared.degraded
  );

  let mut board_contours = Vec::new();
  let mut copper = Vec::new();
  for layer in &document.layers {
    let role = if entity_ids
      .iter()
      .any(|id| layer.entities.iter().any(|entity| &entity.id == id))
    {
      Some(layer.role)
    } else {
      None
    };
    for entity in &layer.entities {
      if !entity_ids.contains(&entity.id) {
        continue;
      }
      let Some(contour) = entity.kind.as_contour() else {
        continue;
      };
      if role == Some(LayerRole::Outline) {
        board_contours.push(contour.clone());
      } else {
        copper.push(contour.clone());
      }
    }
  }
  // The corpus outline is a stroked band: the board is its largest boundary's interior.
  let outline = Region::new(board_contours)
    .expect("outline region")
    .normalize(tol)
    .expect("outline normalizes")
    .region;
  let outer = outline
    .boundaries
    .iter()
    .max_by(|a, b| {
      a.signed_area()
        .abs()
        .partial_cmp(&b.signed_area().abs())
        .expect("finite areas")
    })
    .expect("outline has an outer boundary");
  let board = Region::new(vec![outer.clone()]).expect("board region");
  let radius = diameter / 2.0;
  let limit = board
    .offset_retrying_tessellated(radius, tol)
    .expect("the inset clearing limit")
    .region;
  let united = cam_ops::unite_copper(&copper, tol).expect("united copper");
  let clip_keepout = united
    .offset_retrying_tessellated(-radius, tol)
    .expect("the copper keep-out")
    .region;
  let clearable = match cam_geom::boolean::combine(
    &limit,
    &clip_keepout,
    cam_geom::boolean::BooleanOp::Difference,
    tol,
  )
  .expect("the tool-centre clearable region")
  {
    cam_geom::boolean::Combined::Empty => Region::new(Vec::new()).expect("empty region"),
    cam_geom::boolean::Combined::Region { region, .. } => region,
  };
  // Sample the clearable interior: every point inside it must be within one tool radius of a
  // cut path. A skipped band or a lost lobe shows up as a cluster of uncovered points without
  // asking the kernel to arrange thousands of touching swept bands.
  let segments: Vec<Vec<cam_geom::Segment>> = cleared
    .paths
    .iter()
    .map(|contour| contour.segments())
    .collect();
  let grid = cam_ops::ncc_index::SpatialGrid::build(&segments, radius);
  let mut bounds = cam_geom::Bounds::empty();
  for boundary in &clearable.boundaries {
    bounds = bounds.union(boundary.bounds());
  }
  let step = 0.25;
  let mut samples = 0usize;
  let mut uncovered = 0usize;
  let mut y = bounds.min.y + step / 2.0;
  while y < bounds.max.y {
    let mut x = bounds.min.x + step / 2.0;
    while x < bounds.max.x {
      let point = Point2::new(x, y);
      if clearable.contains(point, tol) {
        samples += 1;
        let query = cam_ops::ncc_index::Aabb::from_bounds(cam_geom::Bounds {
          min: Point2::new(x - radius, y - radius),
          max: Point2::new(x + radius, y + radius),
        });
        let near = grid.query_aabb(query).iter().any(|ref_| {
          segments[ref_.contour][ref_.segment].distance_to_point(point) <= radius + 0.005
        });
        if !near {
          uncovered += 1;
        }
      }
      x += step;
    }
    y += step;
  }
  eprintln!(
    "corpus top clear: paths={} moves={} samples={} uncovered={}",
    cleared.paths.len(),
    cleared.moves.len(),
    samples,
    uncovered
  );
  assert!(samples > 1000, "the sample covers the clearable region: {samples}");
  assert!(
    uncovered <= samples / 50,
    "the clear leaves no missed clearing area: {uncovered} of {samples} samples"
  );
}
