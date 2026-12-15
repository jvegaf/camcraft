//! Behaviour of the toolpath generator: a `Toolpath` becomes motion, or a refusal that says why.

use cam_app::generate::{generate, GenerateError, GenerateRequest};
use cam_app::{set_toolpath_selection, AppState};
use cam_geom::{Contour, Point2, Vertex};
use cam_model::{
  Board, BoardSideUp, CutoutParams, Document, DrillingParams, Entity, EntityKind, FillMethod,
  IsolationKind, IsolationParams, Layer, LayerRole, MillingDirection, NonCopperClearParams,
  Operation, OriginCorner, PaintParams, PanelizeParams, Provenance, Side, Tab, TabKind, Toolpath,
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
      keep_pours: false,
    }),
  });
  document
}

fn document_with_drilling(dwell: f64) -> Document {
  document_with_drilling_hole(0.2, dwell)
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
    extras.len() % 3,
    0,
    "each bite is rapid-to-centre, plunge, retract: {extras:?}"
  );
  let mut centres = Vec::new();
  for bite in extras.chunks(3) {
    let (Move::Rapid { to: rapid }, Move::Feed { to: plunge }, Move::Retract { to: retract }) =
      (bite[0], bite[1], bite[2])
    else {
      panic!("a bite is a rapid, a plunge and a retract, saw {bite:?}");
    };
    assert!(
      (rapid.z.mm() - with_bites.safe_z.mm()).abs() < 1.0e-9,
      "the bite approaches at clearance: {rapid:?}"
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

/// R3-003, as revised: the two operations this generator still has no strategy for are each
/// refused in their own words. `NonCopperClear` used to be the third; the clearing tests below
/// hold it to generating instead.
#[test]
fn each_unsupported_operation_is_refused_with_its_own_message() {
  let unsupported: [(&str, &str, Operation); 2] = [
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
    (
      "Panelize",
      "panelizing is outside the workflow this generator serves",
      Operation::Panelize(PanelizeParams {
        rows: 2,
        columns: 2,
        spacing_x: Length::from_mm(0.0),
        spacing_y: Length::from_mm(0.0),
        constrain_x: None,
        constrain_y: None,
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

  assert_eq!(messages.len(), 2);
  // The command layer pins its `Panelize` twin verbatim
  // (`a_panelize_operation_the_generator_cannot_compute_is_refused` in `toolpath_authoring.rs`);
  // this pins the generator's whole sentence and its framing the same way, so a reworded message
  // breaks a test here instead of slipping through on the bare `panelizing` fragment. `messages` is
  // in table order: `Paint` first, `Panelize` second.
  assert_eq!(
    messages[1],
    "toolpath \"TP1\" uses Panelize, which this generator does not compute: panelizing is outside \
     the workflow this generator serves",
    "the generator's Panelize sentence is pinned whole"
  );
  for left in 0..messages.len() {
    for right in (left + 1)..messages.len() {
      assert_ne!(
        messages[left], messages[right],
        "each unsupported operation has its own message, not one shared refusal"
      );
    }
  }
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
