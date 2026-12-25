//! Behaviour of toolpath authoring: the guard that decides a selection can carry an operation, and
//! the `cam_app` command each authoring step reaches (S7, S4).
//!
//! Every test drives the authoring entry points, not the document: what a caller (the shell's
//! toolpath form or its inspector) can do is exactly what is proven here.

use cam_app::authoring::{
  add_toolpath, authorable_operations_for_layer, delete_toolpath, operation_row,
  set_toolpath_name, set_toolpath_operation, set_toolpath_selection, set_toolpath_tool,
  AddToolpathRequest, AuthoringError, OPERATION_REQUIREMENTS,
};
use cam_app::{generate, AppState, GenerateRequest};
use cam_geom::{Contour, Point2};
use cam_model::{
  CutoutParams, Document, DrillingParams, Entity, EntityKind, FillMethod, IsolationKind,
  IsolationParams, Job, Layer, LayerRole, MillingDirection, NonCopperClearParams, Operation,
  Provenance, Side, SlotMode, TabKind,
};
use cam_store::tools::{CuttingData, StoredTool, ToolGeometry, ToolKind};
use cam_units::{Length, UnitSystem};

/// A square contour, closed, on the copper layer.
fn square(id: &str) -> Entity {
  Entity {
    id: id.to_owned(),
    kind: EntityKind::Contour {
      contour: Contour::from_points(
        &[
          Point2::new(10.0, 10.0),
          Point2::new(30.0, 10.0),
          Point2::new(30.0, 20.0),
          Point2::new(10.0, 20.0),
        ],
        true,
      )
      .expect("the square is a valid contour"),
    },
    source: Provenance::default(),
  }
}

fn hole(id: &str) -> Entity {
  Entity {
    id: id.to_owned(),
    kind: EntityKind::Drill {
      center: Point2::new(20.0, 15.0),
      diameter: Length::from_mm(0.8),
    },
    source: Provenance::default(),
  }
}

fn slot(id: &str) -> Entity {
  Entity {
    id: id.to_owned(),
    kind: EntityKind::Slot {
      start: Point2::new(40.0, 10.0),
      end: Point2::new(50.0, 10.0),
      width: Length::from_mm(0.5),
    },
    source: Provenance::default(),
  }
}

fn layer(id: &str, role: LayerRole, side: Side, entities: Vec<Entity>) -> Layer {
  Layer {
    id: id.to_owned(),
    name: id.to_owned(),
    role,
    side,
    color: "#000000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities,
  }
}

/// A document with one copper layer holding a closed contour, one drill layer holding a hole, and a
/// slot on the copper layer, plus whatever layers a test needs on top of them.
fn state_with(extra: Vec<Layer>) -> AppState {
  let mut document = Document::new(Job::default_sheet());
  document.layers.push(layer(
    "L1",
    LayerRole::CopperTop,
    Side::Top,
    vec![square("E1"), slot("E3")],
  ));
  document.layers.push(layer("L2", LayerRole::Drill, Side::Top, vec![hole("E2")]));
  document.layers.extend(extra);
  AppState::new(document)
}

fn state() -> AppState {
  state_with(Vec::new())
}

/// The same square as [`square`], left open.
fn open_square(id: &str) -> Entity {
  Entity {
    id: id.to_owned(),
    kind: EntityKind::Contour {
      contour: Contour::from_points(
        &[
          Point2::new(60.0, 10.0),
          Point2::new(80.0, 10.0),
          Point2::new(80.0, 20.0),
          Point2::new(60.0, 20.0),
        ],
        false,
      )
      .expect("the open square is a valid contour"),
    },
    source: Provenance::default(),
  }
}

fn document_text(app: &AppState) -> String {
  serde_json::to_string(&app.document_json()).expect("the document serialises")
}

fn isolation() -> Operation {
  Operation::Isolation(IsolationParams {
    passes: 1,
    overlap: 0.5,
    direction: MillingDirection::Climb,
    kind: IsolationKind::Full,
    cut_depth: Length::from_mm(0.1),
    pass_depth: Length::ZERO,
    target_width: None,
    keep_pours: false,
  })
}

fn cutout() -> Operation {
  Operation::Cutout(CutoutParams {
    margin: Length::ZERO,
    tabs: Vec::new(),
    tab_kind: TabKind::Straight,
    pass_depth: Length::ZERO,
    cut_depth: Length::from_mm(1.6),
    cut_interiors: false,
    extracut_length: Length::ZERO,
    mouse_bite_diameter: Length::from_mm(0.8),
    mouse_bite_pitch: Length::from_mm(1.6),
  })
}

fn drilling() -> Operation {
  Operation::Drilling(DrillingParams {
    cut_depth: Length::from_mm(1.6),
    peck_depth: Length::ZERO,
    dwell: 0.0,
    slot_mode: SlotMode::Drill,
  })
}

fn request(
  toolpath_id: &str,
  entity_ids: &[&str],
  operation: Operation,
) -> AddToolpathRequest {
  AddToolpathRequest {
    toolpath_id: toolpath_id.to_owned(),
    name: format!("{toolpath_id} name"),
    entity_ids: Some(entity_ids.iter().map(|id| (*id).to_owned()).collect()),
    layer_id: None,
    tool_id: Some("G1".to_owned()),
    tool_number: 1,
    operation,
  }
}

/// The same request, addressing a layer by id instead of naming entities.
fn layer_request(
  toolpath_id: &str,
  layer_id: &str,
  operation: Operation,
) -> AddToolpathRequest {
  AddToolpathRequest {
    entity_ids: None,
    layer_id: Some(layer_id.to_owned()),
    ..request(toolpath_id, &[], operation)
  }
}

/// Apply the authoring step, require a refusal, and prove it left no trace.
fn refusal(
  app: &mut AppState,
  step: impl FnOnce(&mut AppState) -> Result<(), AuthoringError>,
) -> AuthoringError {
  let before = document_text(app);
  let depth = app.history_depth();
  let error = step(app).expect_err("the authoring step must be refused");
  assert_eq!(document_text(app), before, "the refusal changed the document");
  assert_eq!(app.history_depth(), depth, "the refusal added an undo step");
  error
}

#[test]
fn adding_a_toolpath_from_a_valid_selection_validates_and_undoes() {
  let mut app = state();
  let before = document_text(&app);

  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");

  app
    .document()
    .validate()
    .expect("the document with the new toolpath validates");
  let stored = app
    .document()
    .toolpaths
    .first()
    .expect("the toolpath is stored");
  assert_eq!(stored.id, "TP1");
  assert_eq!(stored.name, "TP1 name");
  assert_eq!(stored.entity_ids, vec!["E1".to_owned()]);
  assert_eq!(stored.tool_id.as_deref(), Some("G1"));
  assert_eq!(stored.tool_number, 1);
  assert_eq!(stored.operation, isolation());

  assert!(app.is_dirty(), "authoring marks the document dirty");
  assert!(app.undo(), "the add is undoable");
  assert_eq!(document_text(&app), before, "undo restores the document");
  assert!(app.document().toolpaths.is_empty());
  assert!(app.redo(), "the add is redoable");
  assert_eq!(app.document().toolpaths.len(), 1);
}

#[test]
fn a_drilling_toolpath_over_drill_holes_is_authorable() {
  let mut app = state();

  add_toolpath(&mut app, request("TP1", &["E2"], drilling())).expect("the drilling toolpath is added");

  app
    .document()
    .validate()
    .expect("the document with the drilling toolpath validates");
  assert_eq!(app.document().toolpaths[0].operation, drilling());
}

#[test]
fn a_drilling_toolpath_over_a_contour_is_refused_naming_the_entity_and_kind() {
  let mut app = state();
  let error = refusal(&mut app, |app| {
    add_toolpath(app, request("TP1", &["E1"], drilling()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E1\", which is a contour, not a drill hole"
  );
  assert!(app.document().toolpaths.is_empty());
}

#[test]
fn a_cutting_toolpath_over_a_drill_hole_is_refused_naming_the_entity_and_kind() {
  let mut app = state();
  let error = refusal(&mut app, |app| {
    add_toolpath(app, request("TP1", &["E2"], cutout()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E2\", which is a drill hole, not a contour"
  );
  assert!(app.document().toolpaths.is_empty());
}

#[test]
fn a_cutting_toolpath_over_a_slot_is_refused_naming_the_entity_and_kind() {
  let mut app = state();
  let error = refusal(&mut app, |app| {
    add_toolpath(app, request("TP1", &["E3"], isolation()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E3\", which is a slot, not a contour"
  );
}

#[test]
fn an_empty_selection_is_refused() {
  let mut app = state();
  let error = refusal(&mut app, |app| {
    add_toolpath(app, request("TP1", &[], isolation()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given nothing to cut: the selection is empty"
  );
}

#[test]
fn an_unknown_entity_id_is_refused_naming_it() {
  let mut app = state();
  let error = refusal(&mut app, |app| {
    add_toolpath(app, request("TP1", &["E99"], isolation()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E99\", which is not in the document"
  );
}

#[test]
fn a_toolpath_with_an_empty_name_is_refused() {
  let mut app = state();
  let mut request = request("TP1", &["E1"], isolation());
  request.name = "  ".to_owned();
  let error = refusal(&mut app, |app| add_toolpath(app, request));
  assert_eq!(error.to_string(), "a toolpath's name must not be empty");
}

/// `Panelize` is a matrix row now (O21, S18): it is authored over a closed contour like the cutting
/// operations, and the agreement test below drives its row like any other.
///
/// The selection is the closed copper contour `E1`, which a cutting operation is authored over by the
/// first test in this file, so the guard's kind pairing is what lets this through.
#[test]
fn a_panelize_operation_is_authored_over_a_closed_contour() {
  let mut app = state();
  let mut request = request("TP1", &["E1"], isolation());
  request.operation = panelize();
  add_toolpath(&mut app, request)
    .expect("panelize is authored over a closed contour");
}

/// The one refusal `consumes` still carries: `Paint` has no strategy at all, so it is refused in its
/// own name before the selection is looked at — a paint operation over a perfectly good copper
/// contour still stops at the missing strategy, and that is the sentence a caller reads.
#[test]
fn a_paint_operation_the_generator_cannot_compute_is_refused() {
  let mut app = state();
  let mut request = request("TP1", &["E1"], isolation());
  request.operation = Operation::Paint(cam_model::PaintParams {
    overlap: 0.5,
    offset: Length::ZERO,
    method: FillMethod::Standard,
    connect: false,
    contour: false,
    cut_depth: Length::from_mm(0.1),
  });
  let error = refusal(&mut app, |app| add_toolpath(app, request));
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" uses Paint, which cannot be authored here: cam-ops has no solder-mask paint \
     strategy to call"
  );
}

/// The reversal of one clause of R3-003: clearing used to be unauthorable because the generator had
/// no strategy for it. It has one now — the derivation `cam-app` owns — so a clearing operation over
/// closed copper contours is accepted like every other operation it can compute.
#[test]
fn a_clearing_operation_can_be_authored_over_copper_contours() {
  let mut app = state();
  let mut request = request("TP1", &["E1"], isolation());
  request.operation = Operation::NonCopperClear(NonCopperClearParams {
    overlap: 0.2,
    margin: Length::from_mm(0.5),
    method: FillMethod::Standard,
    connect: false,
    contour: false,
    copper_offset: Some(Length::from_mm(0.1)),
    direction: MillingDirection::Climb,
    cut_depth: Length::from_mm(0.1),
    rest: false,
  });

  add_toolpath(&mut app, request).expect("a clearing operation the generator computes is authorable");
  assert_eq!(
    app.document().toolpaths[0].operation,
    Operation::NonCopperClear(NonCopperClearParams {
      overlap: 0.2,
      margin: Length::from_mm(0.5),
      method: FillMethod::Standard,
      connect: false,
      contour: false,
      copper_offset: Some(Length::from_mm(0.1)),
      direction: MillingDirection::Climb,
      cut_depth: Length::from_mm(0.1),
    rest: false,
    })
  );
}

/// A `non_copper_clear` authored from a layer must cite the document's Outline contours alongside
/// that layer, so `cam_app::ncc` derives the board interior from the stroke-derived outline instead
/// of falling back to the plain board rectangle.
#[test]
fn a_non_copper_clear_authored_by_layer_cites_the_outline_too() {
  let mut app = state_with(vec![
    layer("L3", LayerRole::CopperTop, Side::Top, vec![square("E4")]),
    layer(
      "O1",
      LayerRole::Outline,
      Side::Both,
      vec![square("E5"), square("E6")],
    ),
  ]);

  add_toolpath(&mut app, layer_request("TP1", "L3", clearing()))
    .expect("a clearing toolpath over a copper layer is authorable");

  app
    .document()
    .validate()
    .expect("the document with the new toolpath validates");
  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec!["E4".to_owned(), "E5".to_owned(), "E6".to_owned()],
    "the outline is cited alongside the selected copper layer, in document order"
  );
}

/// An empty copper layer addressed for non-copper clearing is still an empty selection: the outline
/// is cited only alongside geometry the layer actually holds, never on its own, so an empty layer
/// cannot become an outline-only clearing of the whole board interior.
#[test]
fn a_non_copper_clear_authored_by_an_empty_layer_is_refused_as_an_empty_selection() {
  let mut app = state_with(vec![
    layer("L3", LayerRole::CopperTop, Side::Top, Vec::new()),
    layer("O1", LayerRole::Outline, Side::Both, vec![square("E5")]),
  ]);
  let error = refusal(&mut app, |app| {
    add_toolpath(app, layer_request("TP1", "L3", clearing()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given nothing to cut: the selection is empty"
  );
  assert!(app.document().toolpaths.is_empty());
}

/// Re-pointing a clearing toolpath at an empty layer is refused by the same rule as authoring.
#[test]
fn repointing_a_non_copper_clear_by_an_empty_layer_is_refused() {
  let mut app = state_with(vec![
    layer("L3", LayerRole::CopperTop, Side::Top, Vec::new()),
    layer("O1", LayerRole::Outline, Side::Both, vec![square("E5")]),
  ]);
  add_toolpath(&mut app, request("TP1", &["E1"], clearing()))
    .expect("the toolpath is added");

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", None, Some("L3"))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given nothing to cut: the selection is empty"
  );
  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec!["E1".to_owned()],
    "the refused re-point left the selection untouched"
  );
}

/// Re-pointing a clearing toolpath resolves by the same rule as authoring, including the outline and
/// deduplicating ids when the outline itself is the addressed layer.
#[test]
fn repointing_a_non_copper_clear_by_layer_cites_the_outline_without_duplicates() {
  let mut app = state_with(vec![
    layer("L3", LayerRole::CopperTop, Side::Top, vec![square("E4")]),
    layer("O1", LayerRole::Outline, Side::Both, vec![square("E5")]),
  ]);
  add_toolpath(&mut app, request("TP1", &["E1"], clearing())).expect("the toolpath is added");

  set_toolpath_selection(&mut app, "TP1", None, Some("L3"))
    .expect("a copper layer with an outline is a legal clearing selection");
  assert_eq!(app.document().toolpaths[0].entity_ids, vec!["E4", "E5"]);

  set_toolpath_selection(&mut app, "TP1", None, Some("O1"))
    .expect("the outline layer alone is a legal clearing selection");
  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec!["E5"],
    "the outline is deduplicated by id"
  );
}

/// An explicit selection is the caller's exact choice: adding a clearing toolpath over named
/// contours must not silently widen it with the document's outline.
#[test]
fn a_non_copper_clear_with_explicit_entities_cites_only_those_entities() {
  let mut app = state_with(vec![
    layer("L3", LayerRole::CopperTop, Side::Top, vec![square("E4")]),
    layer(
      "O1",
      LayerRole::Outline,
      Side::Both,
      vec![square("E5"), square("E6")],
    ),
  ]);

  add_toolpath(&mut app, request("TP1", &["E4"], clearing()))
    .expect("a clearing toolpath over named contours is authorable");

  app
    .document()
    .validate()
    .expect("the document with the new toolpath validates");
  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec!["E4".to_owned()],
    "an explicit selection stays exactly what the caller named"
  );
}

/// Repointing resolves by the same rule as authoring, so explicit ids stay explicit here too.
#[test]
fn repointing_a_non_copper_clear_with_explicit_entities_cites_only_those_entities() {
  let mut app = state_with(vec![
    layer("L3", LayerRole::CopperTop, Side::Top, vec![square("E4")]),
    layer(
      "O1",
      LayerRole::Outline,
      Side::Both,
      vec![square("E5"), square("E6")],
    ),
  ]);
  add_toolpath(&mut app, layer_request("TP1", "L3", clearing()))
    .expect("the toolpath is added");

  set_toolpath_selection(&mut app, "TP1", Some(&["E4".to_owned()]), None)
    .expect("named contours are a legal clearing selection");
  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec!["E4"],
    "an explicit re-point stays exactly what the caller named"
  );
}

#[test]
fn editing_an_operation_takes_effect_and_undoes() {
  let mut app = state();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");
  let before = document_text(&app);

  set_toolpath_operation(&mut app, "TP1", cutout()).expect("the operation is replaced");

  app
    .document()
    .validate()
    .expect("the document with the new operation validates");
  assert_eq!(app.document().toolpaths[0].operation, cutout());
  assert!(app.undo(), "the edit is undoable");
  assert_eq!(document_text(&app), before, "undo restores the operation");
  assert_eq!(app.document().toolpaths[0].operation, isolation());
}

#[test]
fn editing_an_operation_the_selection_cannot_carry_is_refused_naming_the_entity() {
  let mut app = state();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");
  let error = refusal(&mut app, |app| {
    set_toolpath_operation(app, "TP1", drilling())
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E1\", which is a contour, not a drill hole"
  );
  assert_eq!(app.document().toolpaths[0].operation, isolation());
}

#[test]
fn renaming_a_toolpath_takes_effect_and_undoes() {
  let mut app = state();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");
  let before = document_text(&app);

  set_toolpath_name(&mut app, "TP1", "Top isolation").expect("the toolpath is renamed");

  assert_eq!(app.document().toolpaths[0].name, "Top isolation");
  assert!(app.undo(), "the rename is undoable");
  assert_eq!(document_text(&app), before, "undo restores the name");
}

#[test]
fn changing_a_toolpaths_tool_takes_effect_and_undoes() {
  let mut app = state();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");
  let before = document_text(&app);

  set_toolpath_tool(&mut app, "TP1", Some("G7".to_owned()), 7).expect("the tool is replaced");

  let stored = &app.document().toolpaths[0];
  assert_eq!(stored.tool_id.as_deref(), Some("G7"));
  assert_eq!(stored.tool_number, 7);
  assert!(app.undo(), "the retool is undoable");
  assert_eq!(document_text(&app), before, "undo restores the tool");
}

#[test]
fn deleting_a_toolpath_removes_it_and_undoes() {
  let mut app = state();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");
  let before = document_text(&app);

  delete_toolpath(&mut app, "TP1").expect("the toolpath is deleted");

  assert!(app.document().toolpaths.is_empty(), "the toolpath is gone");
  assert!(app.undo(), "the delete is undoable");
  assert_eq!(document_text(&app), before, "undo restores the toolpath");
}

#[test]
fn a_cutting_toolpath_over_an_open_contour_is_refused_naming_the_entity() {
  let mut app = state_with(vec![layer(
    "L3",
    LayerRole::CopperTop,
    Side::Top,
    vec![open_square("E4")],
  )]);
  for operation in [isolation(), cutout()] {
    let error = refusal(&mut app, |app| {
      add_toolpath(app, request("TP1", &["E4"], operation.clone()))
    });
    assert_eq!(
      error.to_string(),
      "toolpath \"TP1\" cannot cut entity \"E4\": it is an open contour, and cutting needs a \
       closed contour"
    );
  }
  assert!(app.document().toolpaths.is_empty());
}

#[test]
fn a_cutting_toolpath_over_an_entity_on_a_keepout_layer_is_refused_naming_the_role() {
  let mut app = state_with(vec![layer(
    "K1",
    LayerRole::Keepout,
    Side::Top,
    vec![square("E5")],
  )]);
  let error = refusal(&mut app, |app| {
    add_toolpath(app, request("TP1", &["E5"], isolation()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cannot machine entity \"E5\": it is on layer \"K1\", whose role \
     Keepout the tool must not enter"
  );
  assert!(app.document().toolpaths.is_empty());
}

#[test]
fn a_drilling_toolpath_over_a_hole_on_a_keepout_layer_is_refused_naming_the_role() {
  let mut app = state_with(vec![layer(
    "K1",
    LayerRole::Keepout,
    Side::Top,
    vec![hole("E6")],
  )]);
  let error = refusal(&mut app, |app| {
    add_toolpath(app, request("TP1", &["E6"], drilling()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cannot machine entity \"E6\": it is on layer \"K1\", whose role \
     Keepout the tool must not enter"
  );
  assert!(app.document().toolpaths.is_empty());
}

#[test]
fn a_role_the_model_marks_unmachinable_is_refused_and_the_outline_stays_authorable() {
  // 129 T3b (S7): silk and solder mask are not machining sources — a screen print and a mask opening
  // are printed, not cut — so an `Isolation` over a silkscreen layer is the example S7 named, closed
  // here in the guard that asks the model. The refusal is the role's, and it names the layer and the
  // role in the model's own word.
  for (layer_id, role, role_word) in [
    ("S1", LayerRole::Silk, "Silk"),
    ("M1", LayerRole::Mask, "Mask"),
  ] {
    let mut app = state_with(vec![layer(layer_id, role, Side::Top, vec![square("E7")])]);
    let error = refusal(&mut app, |app| {
      add_toolpath(app, request("TP1", &["E7"], isolation()))
    });
    assert!(matches!(error, AuthoringError::UnmachinableLayer { .. }));
    assert_eq!(
      error.to_string(),
      format!(
        "toolpath \"TP1\" cannot machine entity \"E7\": it is on layer {layer_id:?}, whose role \
         {role_word} the tool must not enter"
      )
    );
  }

  // The other half of the model's answer, and the reason the old test existed: the outline is still
  // authorable, because `cutout` follows the board edge to cut the board out. The guard refuses only
  // what the model marks as unmachinable, and it keeps the model's answer for that role.
  let outline = layer("O1", LayerRole::Outline, Side::Both, vec![square("E8")]);
  let mut app = state_with(vec![outline]);
  add_toolpath(&mut app, request("TP1", &["E8"], cutout()))
    .expect("the outline is a machining source: cutout cuts the board out along it");
  app
    .document()
    .validate()
    .expect("the document with the new toolpath validates");
  assert_eq!(app.document().toolpaths[0].entity_ids, vec!["E8".to_owned()]);
}

#[test]
fn naming_an_absent_toolpath_is_refused_naming_it() {
  let mut app = state();
  for error in [
    refusal(&mut app, |app| set_toolpath_name(app, "TP9", "orphan")),
    refusal(&mut app, |app| {
      set_toolpath_operation(app, "TP9", isolation())
    }),
    refusal(&mut app, |app| delete_toolpath(app, "TP9")),
    refusal(&mut app, |app| set_toolpath_tool(app, "TP9", None, 3)),
  ] {
    assert_eq!(error.to_string(), "toolpath \"TP9\" is not in the document");
  }
}

#[test]
fn adding_a_toolpath_from_a_layer_resolves_all_of_its_entities_in_order() {
  let mut app = state_with(vec![layer(
    "L3",
    LayerRole::CopperTop,
    Side::Top,
    vec![square("E4"), square("E5")],
  )]);

  add_toolpath(&mut app, layer_request("TP1", "L3", isolation()))
    .expect("a layer whose entities carry the operation is authorable");

  app
    .document()
    .validate()
    .expect("the document with the new toolpath validates");
  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec!["E4".to_owned(), "E5".to_owned()],
    "the layer resolves to all of its entities, in the layer's order"
  );
}

#[test]
fn a_layer_whose_entities_cannot_serve_the_operation_is_refused_naming_the_entity() {
  // L1 holds a closed contour and a slot; an isolation cuts contours, so the slot is the entity
  // that cannot serve it and the guard names it.
  let mut app = state();
  let error = refusal(&mut app, |app| {
    add_toolpath(app, layer_request("TP1", "L1", isolation()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E3\", which is a slot, not a contour"
  );
  assert!(app.document().toolpaths.is_empty());
}

#[test]
fn a_layer_with_no_entities_is_refused_as_an_empty_selection() {
  let mut app = state_with(vec![layer(
    "L3",
    LayerRole::CopperTop,
    Side::Top,
    Vec::new(),
  )]);
  let error = refusal(&mut app, |app| {
    add_toolpath(app, layer_request("TP1", "L3", isolation()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given nothing to cut: the selection is empty"
  );
}

#[test]
fn a_request_that_gives_both_addressing_modes_is_refused() {
  let mut app = state();
  let mut request = request("TP1", &["E1"], isolation());
  request.layer_id = Some("L1".to_owned());
  let error = refusal(&mut app, |app| add_toolpath(app, request));
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given both a layer and explicit entities: name one, not both"
  );
}

#[test]
fn a_request_that_gives_no_addressing_mode_is_refused() {
  let mut app = state();
  let mut request = request("TP1", &["E1"], isolation());
  request.entity_ids = None;
  let error = refusal(&mut app, |app| add_toolpath(app, request));
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given no selection: name a layer or explicit entities"
  );
}

#[test]
fn a_request_naming_an_absent_layer_is_refused_naming_it() {
  let mut app = state();
  let error = refusal(&mut app, |app| {
    add_toolpath(app, layer_request("TP1", "L99", isolation()))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites layer \"L99\", which is not in the document"
  );
}

/// A second closed contour on its own copper layer, so a toolpath can be re-pointed at geometry the
/// document did not hold when it was authored.
fn state_with_a_second_square() -> AppState {
  state_with(vec![layer(
    "L3",
    LayerRole::CopperTop,
    Side::Top,
    vec![square("E4")],
  )])
}

#[test]
fn repointing_a_toolpath_changes_its_geometry_and_keeps_its_name_and_id() {
  let mut app = state_with_a_second_square();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");
  let authored = app.document().toolpaths[0].clone();

  set_toolpath_selection(&mut app, "TP1", Some(&["E4".to_owned()]), None)
    .expect("the toolpath is re-pointed at the other contour");

  let stored = &app.document().toolpaths[0];
  assert_eq!(stored.entity_ids, vec!["E4".to_owned()], "the geometry followed the selection");
  assert_eq!(stored.id, authored.id, "re-pointing does not mint a new id");
  assert_eq!(stored.name, authored.name, "re-pointing does not rename the object");
  assert_eq!(stored.operation, authored.operation, "the operation is untouched");
  assert_eq!(stored.tool_number, authored.tool_number, "the tool is untouched");
  app
    .document()
    .validate()
    .expect("the document with the re-pointed toolpath validates");
}

#[test]
fn repointing_a_toolpath_by_layer_resolves_the_layer_entities_in_order() {
  let mut app = state_with_a_second_square();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");

  set_toolpath_selection(&mut app, "TP1", None, Some("L3"))
    .expect("a layer whose entities carry the operation is a legal selection");

  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec!["E4".to_owned()],
    "the layer resolves to its entities on the server, exactly as authoring resolves them"
  );
}

#[test]
fn repointing_a_toolpath_is_one_undo_step() {
  let mut app = state_with_a_second_square();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");
  let before = document_text(&app);
  let depth = app.history_depth();

  set_toolpath_selection(&mut app, "TP1", Some(&["E4".to_owned()]), None)
    .expect("the toolpath is re-pointed");

  assert_eq!(app.history_depth(), depth + 1, "the re-point is one undo step");
  assert!(app.undo(), "the re-point is undoable");
  assert_eq!(document_text(&app), before, "undo restores the previous selection");
  assert_eq!(app.document().toolpaths[0].entity_ids, vec!["E1".to_owned()]);
}

#[test]
fn a_repointing_the_guard_refuses_leaves_the_toolpath_untouched() {
  let mut app = state_with(vec![
    layer("L3", LayerRole::CopperTop, Side::Top, vec![square("E4")]),
    layer("L4", LayerRole::CopperTop, Side::Top, vec![open_square("E5")]),
    layer("K1", LayerRole::Keepout, Side::Top, vec![square("E6")]),
    layer("L5", LayerRole::CopperTop, Side::Top, Vec::new()),
  ]);
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", Some(&["E5".to_owned()]), None)
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cannot cut entity \"E5\": it is an open contour, and cutting needs a \
     closed contour"
  );

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", Some(&["E2".to_owned()]), None)
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E2\", which is a drill hole, not a contour"
  );

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", Some(&["E6".to_owned()]), None)
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cannot machine entity \"E6\": it is on layer \"K1\", whose role \
     Keepout the tool must not enter"
  );

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", Some(&["E99".to_owned()]), None)
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E99\", which is not in the document"
  );

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", Some(&[]), None)
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given nothing to cut: the selection is empty"
  );

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", None, Some("L5"))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given nothing to cut: the selection is empty"
  );

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", None, Some("L99"))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites layer \"L99\", which is not in the document"
  );

  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec!["E1".to_owned()],
    "every refused re-point left the selection it was authored with"
  );
  assert_eq!(app.document().toolpaths[0].name, "TP1 name");
}

#[test]
fn a_repointing_with_both_or_neither_addressing_mode_is_refused() {
  let mut app = state_with_a_second_square();
  add_toolpath(&mut app, request("TP1", &["E1"], isolation())).expect("the toolpath is added");

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", Some(&["E4".to_owned()]), Some("L3"))
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given both a layer and explicit entities: name one, not both"
  );

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", None, None)
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" was given no selection: name a layer or explicit entities"
  );
}

#[test]
fn repointing_an_absent_toolpath_is_refused_naming_it() {
  let mut app = state_with_a_second_square();
  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP9", Some(&["E4".to_owned()]), None)
  });
  assert_eq!(error.to_string(), "toolpath \"TP9\" is not in the document");
}

#[test]
fn a_repointing_is_refused_when_the_toolpaths_own_operation_cannot_cut_the_new_selection() {
  // The operation stays as authored, so the guard runs the *current* operation over the new
  // geometry: a drilling toolpath re-pointed at a contour is refused, not silently kept.
  let mut app = state_with_a_second_square();
  add_toolpath(&mut app, request("TP1", &["E2"], drilling())).expect("the drilling toolpath is added");

  let error = refusal(&mut app, |app| {
    set_toolpath_selection(app, "TP1", Some(&["E4".to_owned()]), None)
  });
  assert_eq!(
    error.to_string(),
    "toolpath \"TP1\" cites entity \"E4\", which is a contour, not a drill hole"
  );
  assert_eq!(app.document().toolpaths[0].entity_ids, vec!["E2".to_owned()]);
}

// --- 129 T3 (S7): the matrix the payload publishes and the guard are one rule ----------------------
//
// The panel may not decide which operation a layer enables: `cam_context` publishes the list, and
// this test is what stops that list from drifting away from the guard that refuses at submit time.
// It walks every role the model defines, every shape a layer can hold, and every operation the
// matrix names, and requires the two verdicts to agree in both directions.

/// Every role the model defines, so the matrix is proven over all of them and not over a sample.
const ROLES: [LayerRole; 7] = [
  LayerRole::CopperTop,
  LayerRole::CopperBottom,
  LayerRole::Mask,
  LayerRole::Silk,
  LayerRole::Outline,
  LayerRole::Drill,
  LayerRole::Keepout,
];

/// A clearing operation, the fourth row of the matrix.
fn clearing() -> Operation {
  Operation::NonCopperClear(NonCopperClearParams {
    overlap: 0.2,
    margin: Length::from_mm(0.5),
    method: FillMethod::Standard,
    connect: false,
    contour: false,
    copper_offset: Some(Length::from_mm(0.1)),
    direction: MillingDirection::Climb,
    cut_depth: Length::from_mm(0.1),
    rest: false,
  })
}

/// The operation a matrix row names, built at its simplest, so the row's tag can be turned back into
/// a real operation the guard accepts. An unknown tag is a matrix row this test cannot drive.
fn operation_for(tag: &str) -> Operation {
  match tag {
    "isolation" => isolation(),
    "non_copper_clear" => clearing(),
    "cutout" => cutout(),
    "drilling" => drilling(),
    "panelize" => panelize(),
    other => panic!("the matrix names {other:?}, which this test has no operation for"),
  }
}

/// The shapes a layer can hold, as the selection a layer-addressed toolpath resolves to. Every kind
/// the model stores appears alone and in the mixture that matters: a layer either provides what the
/// operation consumes or it does not.
fn layer_shapes() -> Vec<(&'static str, Vec<Entity>)> {
  vec![
    ("no entities", Vec::new()),
    ("one closed contour", vec![square("E1")]),
    ("two closed contours", vec![square("E1"), square("E2")]),
    ("one open contour", vec![open_square("E1")]),
    ("one drill hole", vec![hole("E1")]),
    ("two drill holes", vec![hole("E1"), hole("E2")]),
    ("one slot", vec![slot("E1")]),
    ("a closed contour and a drill hole", vec![square("E1"), hole("E2")]),
    ("an open contour and a drill hole", vec![open_square("E1"), hole("E2")]),
  ]
}

/// The document with one layer holding `entities`, and the layer itself for the matrix to judge.
fn document_with_one_layer(role: LayerRole, entities: Vec<Entity>) -> (Document, Layer) {
  let mut document = Document::new(Job::default_sheet());
  let layer = layer("L1", role, Side::Top, entities);
  document.layers.push(layer.clone());
  (document, layer)
}

#[test]
fn the_published_matrix_offers_an_operation_exactly_when_the_guard_accepts_it() {
  for role in ROLES {
    for (shape, entities) in layer_shapes() {
      let (document, layer) = document_with_one_layer(role, entities);
      let published = authorable_operations_for_layer(&layer);

      for requirement in OPERATION_REQUIREMENTS {
        let offered = requirement.can_carry(&layer);
        let mut app = AppState::new(document.clone());
        let verdict = add_toolpath(
          &mut app,
          layer_request("TP1", "L1", operation_for(requirement.operation)),
        );
        let case = format!("{:?} over {role:?} holding {shape}", requirement.operation);

        match verdict {
          Ok(()) => assert!(
            offered,
            "the matrix withholds {} but the guard accepts it: {} was authored",
            requirement.operation,
            case
          ),
          Err(error) => {
            assert!(
              !offered,
              "the matrix offers {} but the guard refuses it: {case}: {error}",
              requirement.operation
            );
            // A withheld pair is refused for its role, its entity kind or its closedness — the
            // three rules the matrix restates — never for an unrelated reason.
            assert!(
              matches!(
                error,
                AuthoringError::WrongEntityKind { .. }
                  | AuthoringError::UnmachinableLayer { .. }
                  | AuthoringError::OpenContourNotCuttable { .. }
                  | AuthoringError::EmptySelection { .. }
              ),
              "the refusal for {case} is not one the matrix describes: {error}"
            );
          }
        }

        // The list `cam_context` publishes is the matrix projected onto this layer, so the panel
        // offers exactly the rows the guard accepts and never a fourth judgement of its own.
        assert_eq!(
          published.contains(&requirement.operation),
          offered,
          "the published list and the matrix disagree about {}: {case}",
          requirement.operation
        );
      }
    }
  }
}

#[test]
fn the_matrix_names_each_operation_with_the_models_own_serde_tag() {
  // The tag is what `cam_context` publishes and what the panel keys its form on, so it has to be the
  // word the model itself writes: a matrix row spelled differently would enable nothing.
  for requirement in OPERATION_REQUIREMENTS {
    let published = serde_json::to_value(operation_for(requirement.operation))
      .expect("the operation serialises");
    assert_eq!(
      published.get("kind").and_then(serde_json::Value::as_str),
      Some(requirement.operation),
      "the matrix row is not the model's serde tag"
    );
  }
}

/// A solder-mask paint operation: the first of the two the matrix does not name.
fn paint() -> Operation {
  Operation::Paint(cam_model::PaintParams {
    overlap: 0.5,
    offset: Length::ZERO,
    method: FillMethod::Standard,
    connect: false,
    contour: false,
    cut_depth: Length::from_mm(0.1),
  })
}

/// A panelize operation: a matrix row over contours (O21, S18).
fn panelize() -> Operation {
  Operation::Panelize(cam_model::PanelizeParams {
    rows: 1,
    columns: 1,
    spacing_x: Length::ZERO,
    spacing_y: Length::ZERO,
    constrain_x: None,
    constrain_y: None,
  })
}

/// Every operation the model can hold, paired with the name a refusal answers with: the Rust variant,
/// which is the word the refusal's sentence carries.
///
/// The list is the only place an operation is named, and the match inside the macro is generated
/// from it: one arm per entry, no wildcard. A variant the list does not name leaves that match
/// non-exhaustive, so the property below cannot silently stop covering a new variant; an entry the
/// model does not have is a compile error too. The witness also checks the pair's name is the
/// variant's own, since that word is what a refusal's sentence carries.
macro_rules! every_operation {
  ($($variant:ident => $sample:expr),* $(,)?) => {{
    let operations: Vec<(&'static str, Operation)> = vec![
      $((stringify!($variant), $sample)),*
    ];
    fn witnessed(operation: &Operation) -> &'static str {
      match operation {
        $(Operation::$variant(_) => stringify!($variant)),*
      }
    }
    for (name, operation) in &operations {
      assert_eq!(witnessed(operation), *name);
    }
    operations
  }};
}

fn every_operation() -> Vec<(&'static str, Operation)> {
  every_operation![
    Isolation => isolation(),
    NonCopperClear => clearing(),
    Cutout => cutout(),
    Drilling => drilling(),
    Paint => paint(),
    Panelize => panelize(),
  ]
}

/// Every operation resolves to the matrix row its own serde tag names, never a sibling's (R2-1).
///
/// Four rows consume the same kind (isolation, clearing, cutout and panelize all cut contours), so a
/// variant wired to a sibling row still compiles and still agrees with the guard. The tag comes from
/// the model's serialisation of the variant, never from a word written beside the row, so the wiring
/// and the row cannot be changed together.
#[test]
fn every_operation_resolves_to_the_matrix_row_its_own_serde_tag_names() {
  for (name, operation) in every_operation() {
    let tag = serde_json::to_value(&operation)
      .expect("the operation serialises")
      .get("kind")
      .and_then(serde_json::Value::as_str)
      .expect("the operation carries its serde tag")
      .to_owned();
    let named_by_the_matrix = OPERATION_REQUIREMENTS
      .iter()
      .any(|requirement| requirement.operation == tag);

    match operation_row(&operation) {
      Some(row) => {
        assert_eq!(
          row.operation, tag,
          "{name} is wired to the {:?} row, not its own",
          row.operation
        );
        assert!(
          named_by_the_matrix,
          "{name} is wired to the {:?} row, which the published matrix does not hold",
          row.operation
        );
      }
      None => assert!(
        !named_by_the_matrix,
        "{name} has no row but the matrix names {tag:?}"
      ),
    }
  }
}

/// The corpus board's top clear authored from `copper_top` alone composes like `cam-cli ncc`, which
/// cites `copper_top` + `outline`: the selection carries the outline, and generating it over the
/// corpus geometry completes instead of hitting the unchainable rectangle arrangement.
#[test]
fn authoring_a_corpus_top_clear_by_layer_generates_motion() {
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
  let imported = cam_import::import_folder(
    &root.join("fixtures/corpus/kicad-2l-simple"),
    &cam_import::ImportOptions { tolerance: 0.01 },
  )
  .expect("the corpus board imports");
  let mut document = imported.document;
  document.setup.safe_z = Length::from_mm(1.0);
  let copper_top = document
    .layers
    .iter()
    .find(|layer| layer.role == LayerRole::CopperTop)
    .expect("the corpus board has a copper-top layer")
    .id
    .clone();
  let mut expected = Vec::new();
  for role in [LayerRole::CopperTop, LayerRole::Outline] {
    for layer in document.layers.iter().filter(|layer| layer.role == role) {
      expected.extend(layer.entities.iter().map(|entity| entity.id.clone()));
    }
  }

  let mut app = AppState::new(document);
  add_toolpath(
    &mut app,
    layer_request(
      "TP-TOP-CLEAR",
      &copper_top,
      Operation::NonCopperClear(NonCopperClearParams {
        overlap: 0.6,
        margin: Length::ZERO,
        method: FillMethod::Standard,
        connect: false,
        contour: false,
        copper_offset: None,
        direction: MillingDirection::Climb,
        cut_depth: Length::from_mm(0.1),
        rest: false,
      }),
    ),
  )
  .expect("the corpus top clear is authorable from the copper-top layer alone");

  let stored = &app.document().toolpaths[0];
  assert_eq!(
    stored.entity_ids, expected,
    "the authored selection cites copper_top + outline exactly like the corpus test"
  );

  let tools = vec![StoredTool {
    geometry: ToolGeometry {
      id: "G1".into(),
      name_format: "{Diameter}".into(),
      tool_type: ToolKind::IsolationMill.raw(),
      units: UnitSystem::Mm,
      diameter: Some(Length::from_mm(0.135)),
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
      feed_rate: Some(120.0),
      plunge_rate: Some(25.0),
      spindle_speed: Some(1000),
      stepdown: None,
      stepover: None,
      clear_stepover: None,
      tool_number: Some(1),
      notes: None,
    },
  }];
  let stream = generate(GenerateRequest {
    document: app.document(),
    toolpath_id: "TP-TOP-CLEAR",
    tools: Some(&tools),
  })
  .expect("the authored corpus clear generates motion");
  assert!(stream.move_count() > 0, "the clear emits cutting moves");
}

/// Every operation either resolves to its matrix row or is refused in its own name, never in a
/// sibling's (R2-002).
///
/// There is no RED for this: the defect was latent — no operation reached the fallback — and the fix
/// is a compile-time shape, so this test passes before it and after it. What it pins is the property
/// both shapes have to keep, which is the one R2-002 described: a future operation refused as
/// `Panelize` names the wrong operation and costs a diagnosis session.
#[test]
fn every_operation_either_resolves_to_its_matrix_row_or_is_refused_in_its_own_name() {
  for (name, operation) in every_operation() {
    let tag = serde_json::to_value(&operation)
      .expect("the operation serialises")
      .get("kind")
      .and_then(serde_json::Value::as_str)
      .expect("the operation carries its serde tag")
      .to_owned();
    let named_by_the_matrix = OPERATION_REQUIREMENTS
      .iter()
      .any(|requirement| requirement.operation == tag);

    let mut app = state();
    match add_toolpath(&mut app, request("TP1", &["E1"], operation)) {
      // Authored: the matrix has to name the operation, or the panel could never offer it.
      Ok(()) => assert!(
        named_by_the_matrix,
        "the guard authored {tag:?}, which the matrix does not name"
      ),
      // A refusal that looks at the geometry means `consumes` resolved the operation to its row and
      // the guard then judged the selection: the same resolution, one step later.
      Err(AuthoringError::UnsupportedOperation {
        operation: refused_as,
        reason,
        ..
      }) => {
        assert!(
          !named_by_the_matrix,
          "the matrix names {tag:?} but the guard refused it as uncomputable: {reason}"
        );
        assert_eq!(
          refused_as, name,
          "{tag:?} is refused in another operation's name"
        );
      }
      Err(other) => assert!(
        named_by_the_matrix,
        "the guard refused {tag:?} before the matrix named it: {other}"
      ),
    }
  }
}
