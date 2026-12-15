//! Behaviour tests for editing imported geometry: move, delete, combine and subtract (T7, S1/S5).
//!
//! Every test drives the public `AppState`/`Command` surface and checks the document through its
//! public accessors, so a command's refusal and its undo step are observed the way the shell sees
//! them.

use cam_app::{AppState, Command, CommandError, Transform};
use cam_geom::{Point2, TolerancePolicy, Vec2};
use cam_model::{
  Document, Entity, EntityKind, IsolationKind, IsolationParams, Job, Layer, LayerRole,
  MillingDirection, Operation, Provenance,
};
use cam_units::Length;

fn state_with_layer() -> AppState {
  let mut document = Document::new(Job::default_sheet());
  document.layers.push(Layer {
    id: "L1".to_owned(),
    name: "L1".to_owned(),
    role: LayerRole::Outline,
    side: cam_model::Side::Top,
    color: "#000000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: cam_model::Provenance::default(),
    entities: Vec::new(),
  });
  AppState::new(document)
}

fn document_text(app: &AppState) -> String {
  serde_json::to_string(&app.document_json()).expect("the document serialises")
}

fn draw_rectangle(app: &mut AppState, at: Point2, width: f64, height: f64) -> String {
  let id = app.next_entity_id();
  app
    .execute(Command::AddRectangle {
      layer_id: "L1".to_owned(),
      entity_id: id.clone(),
      at,
      width,
      height,
    })
    .expect("the rectangle is drawn");
  id
}

fn draw_line(app: &mut AppState, from: Point2, to: Point2) -> String {
  let id = app.next_entity_id();
  app
    .execute(Command::AddLine {
      layer_id: "L1".to_owned(),
      entity_id: id.clone(),
      from,
      to,
    })
    .expect("the line is drawn");
  id
}

fn isolation_op() -> Operation {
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

fn cite_with_toolpath(app: &mut AppState, entity_id: &str) {
  app
    .execute(Command::AddToolpath {
      toolpath_id: "TP1".to_owned(),
      name: "TP1".to_owned(),
      entity_ids: vec![entity_id.to_owned()],
      tool_id: None,
      tool_number: 1,
      operation: isolation_op(),
    })
    .expect("the toolpath is added");
}

fn contour_bounds(app: &AppState, id: &str) -> cam_geom::Bounds {
  app
    .document()
    .entity(id)
    .and_then(|entity| entity.kind.as_contour())
    .expect("the entity is a contour")
    .bounds()
}

fn contour_area(app: &AppState, id: &str) -> f64 {
  app
    .document()
    .entity(id)
    .and_then(|entity| entity.kind.as_contour())
    .expect("the entity is a contour")
    .signed_area()
    .abs()
}

fn assert_refused_atomically(app: &mut AppState, command: Command) -> CommandError {
  let before = document_text(app);
  let depth = app.history_depth();
  let error = app
    .execute(command)
    .expect_err("the command must be refused");
  assert_eq!(
    before,
    document_text(app),
    "a refusal must leave the document byte-identical"
  );
  assert_eq!(
    depth,
    app.history_depth(),
    "a refusal must not grow the undo history"
  );
  error
}

#[test]
fn moving_a_selection_changes_every_coordinate_and_is_one_undo_step() {
  let mut app = state_with_layer();
  let first = draw_rectangle(&mut app, Point2::ORIGIN, 10.0, 10.0);
  let second = draw_rectangle(&mut app, Point2::new(20.0, 0.0), 10.0, 10.0);
  let before = document_text(&app);
  let depth = app.history_depth();

  app
    .execute(Command::TransformEntities {
      entity_ids: vec![first.clone(), second.clone()],
      transform: Transform::Translate {
        delta: Vec2::new(5.0, 7.0),
      },
    })
    .expect("the selection moves");

  let first_bounds = contour_bounds(&app, &first);
  let second_bounds = contour_bounds(&app, &second);
  assert_eq!((first_bounds.min.x, first_bounds.min.y), (5.0, 7.0));
  assert_eq!((first_bounds.max.x, first_bounds.max.y), (15.0, 17.0));
  assert_eq!((second_bounds.min.x, second_bounds.min.y), (25.0, 7.0));
  assert_eq!(app.history_depth(), depth + 1);

  assert!(app.undo(), "one undo must be available");
  assert_eq!(before, document_text(&app));
}

#[test]
fn deleting_a_selection_removes_every_entity_in_one_undo_step() {
  let mut app = state_with_layer();
  let first = draw_rectangle(&mut app, Point2::ORIGIN, 10.0, 10.0);
  let second = draw_rectangle(&mut app, Point2::new(20.0, 0.0), 10.0, 10.0);
  let before = document_text(&app);
  let depth = app.history_depth();

  app
    .execute(Command::DeleteEntities {
      entity_ids: vec![first.clone(), second.clone()],
    })
    .expect("the selection is deleted");

  assert!(app.document().entity(&first).is_none());
  assert!(app.document().entity(&second).is_none());
  assert_eq!(app.history_depth(), depth + 1);
  assert!(app.undo(), "one undo must be available");
  assert_eq!(before, document_text(&app));
}

#[test]
fn combining_closed_contours_replaces_the_inputs_with_one_contour() {
  let mut app = state_with_layer();
  let first = draw_rectangle(&mut app, Point2::ORIGIN, 10.0, 10.0);
  let second = draw_rectangle(&mut app, Point2::new(5.0, 0.0), 10.0, 10.0);
  let before = document_text(&app);
  let depth = app.history_depth();

  let outcome = app
    .execute_with_outcome(Command::CombineEntities {
      entity_ids: vec![first.clone(), second.clone()],
      tolerance: TolerancePolicy::standard(),
      first_entity_index: 10,
    })
    .expect("the contours combine");

  assert!(app.document().entity(&first).is_some());
  assert!(
    app.document().entity(&second).is_none(),
    "the second input is consumed"
  );
  assert_eq!(app.document().entities().count(), 1);
  let area = contour_area(&app, &first);
  assert!(
    (area - 150.0).abs() < 1.0e-6,
    "the union of two 10x10 rectangles overlapping by 5 mm is 150 mm^2, got {area}"
  );
  assert!(outcome.created_entities.is_empty());
  assert_eq!(app.history_depth(), depth + 1);
  assert!(app.undo(), "one undo must be available");
  assert_eq!(before, document_text(&app));
}

#[test]
fn subtracting_one_contour_from_another_produces_the_difference() {
  let mut app = state_with_layer();
  let minuend = draw_rectangle(&mut app, Point2::ORIGIN, 10.0, 10.0);
  let subtrahend = draw_rectangle(&mut app, Point2::new(5.0, 5.0), 10.0, 10.0);
  let before = document_text(&app);
  let depth = app.history_depth();

  app
    .execute(Command::SubtractEntities {
      minuend_id: minuend.clone(),
      subtrahend_id: subtrahend.clone(),
      tolerance: TolerancePolicy::standard(),
      first_entity_index: 10,
    })
    .expect("the subtraction applies");

  assert!(app.document().entity(&minuend).is_some());
  assert!(
    app.document().entity(&subtrahend).is_none(),
    "the subtrahend is consumed"
  );
  let area = contour_area(&app, &minuend);
  assert!(
    (area - 75.0).abs() < 1.0e-6,
    "10x10 minus the overlapping half is 75 mm^2, got {area}"
  );
  assert_eq!(app.history_depth(), depth + 1);
  assert!(app.undo(), "one undo must be available");
  assert_eq!(before, document_text(&app));
}

#[test]
fn deleting_a_cited_entity_is_refused_naming_the_toolpaths_and_leaves_the_document_alone() {
  let mut app = state_with_layer();
  let cited = draw_rectangle(&mut app, Point2::ORIGIN, 10.0, 10.0);
  cite_with_toolpath(&mut app, &cited);

  let error = assert_refused_atomically(
    &mut app,
    Command::DeleteEntities {
      entity_ids: vec![cited.clone()],
    },
  );

  assert_eq!(
    error,
    CommandError::EntityCitedByToolpath {
      entity: cited.clone(),
      toolpaths: vec!["TP1".to_owned()],
    },
    "{error:?}"
  );
  assert_eq!(
    error.to_string(),
    format!(
      "entity {cited:?} is cited by toolpath [\"TP1\"]; re-point or delete the toolpath first"
    )
  );
  assert!(
    app.document().entity(&cited).is_some(),
    "the cited entity stays"
  );
}

#[test]
fn combining_an_open_contour_is_refused_naming_the_entity() {
  let mut app = state_with_layer();
  let closed = draw_rectangle(&mut app, Point2::ORIGIN, 10.0, 10.0);
  let open = draw_line(&mut app, Point2::new(20.0, 0.0), Point2::new(30.0, 0.0));

  let error = assert_refused_atomically(
    &mut app,
    Command::CombineEntities {
      entity_ids: vec![closed, open.clone()],
      tolerance: TolerancePolicy::standard(),
      first_entity_index: 10,
    },
  );

  assert_eq!(error, CommandError::OpenContour(open.clone()), "{error:?}");
  assert_eq!(
    error.to_string(),
    format!("entity {open:?} is open; a closed contour is required")
  );
}

#[test]
fn combining_keeps_the_first_inputs_provenance() {
  let source = Provenance {
    file: Some("top.gbr".to_owned()),
    format: Some("gerber".to_owned()),
    date: None,
    hash: None,
  };
  let rectangle = |id: &str, x: f64, source: Provenance| Entity {
    id: id.to_owned(),
    kind: EntityKind::Contour {
      contour: cam_geom::Contour::from_points(
        &[
          Point2::new(x, 0.0),
          Point2::new(x + 10.0, 0.0),
          Point2::new(x + 10.0, 10.0),
          Point2::new(x, 10.0),
        ],
        true,
      )
      .expect("the rectangle is a valid contour"),
    },
    source,
  };
  let mut document = Document::new(Job::default_sheet());
  document.layers.push(Layer {
    id: "L1".to_owned(),
    name: "L1".to_owned(),
    role: LayerRole::Outline,
    side: cam_model::Side::Top,
    color: "#000000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: vec![
      rectangle("E1", 0.0, source.clone()),
      rectangle(
        "E2",
        5.0,
        Provenance {
          file: Some("other.gbr".to_owned()),
          ..Provenance::default()
        },
      ),
    ],
  });
  let mut app = AppState::new(document);

  app
    .execute(Command::CombineEntities {
      entity_ids: vec!["E1".to_owned(), "E2".to_owned()],
      tolerance: TolerancePolicy::standard(),
      first_entity_index: 10,
    })
    .expect("the contours combine");

  let merged = app
    .document()
    .entity("E1")
    .expect("the merged entity stays");
  assert_eq!(
    merged.source, source,
    "the result keeps the first input's provenance"
  );
}

#[test]
fn subtract_naming_an_entity_that_is_not_a_contour_is_refused_naming_it() {
  let mut document = Document::new(Job::default_sheet());
  document.layers.push(Layer {
    id: "L1".to_owned(),
    name: "L1".to_owned(),
    role: LayerRole::Outline,
    side: cam_model::Side::Top,
    color: "#000000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: cam_model::Provenance::default(),
    entities: vec![Entity {
      id: "D1".to_owned(),
      kind: EntityKind::Drill {
        center: Point2::new(5.0, 5.0),
        diameter: Length::from_mm(0.8),
      },
      source: cam_model::Provenance::default(),
    }],
  });
  let mut app = AppState::new(document);
  let minuend = draw_rectangle(&mut app, Point2::ORIGIN, 10.0, 10.0);

  let error = assert_refused_atomically(
    &mut app,
    Command::SubtractEntities {
      minuend_id: minuend,
      subtrahend_id: "D1".to_owned(),
      tolerance: TolerancePolicy::standard(),
      first_entity_index: 10,
    },
  );

  let CommandError::Geometry(message) = &error else {
    panic!("expected a geometry refusal, got {error:?}");
  };
  assert!(
    message.contains("D1") && message.contains("not a contour"),
    "the refusal does not name the entity and what it is: {message}"
  );
}

// ---------------------------------------------------------------------------------------------
// Join and trim (T7): the two verbs the IPC surface was missing.
// ---------------------------------------------------------------------------------------------

fn panelize_op() -> Operation {
  Operation::Panelize(cam_model::PanelizeParams {
    rows: 1,
    columns: 1,
    spacing_x: Length::ZERO,
    spacing_y: Length::ZERO,
    constrain_x: None,
    constrain_y: None,
  })
}

/// Cite `entity_id` from a toolpath whose operation tolerates an open contour.
///
/// A join is meaningful on open entities, and a cutting operation refuses one (`cam-model`'s
/// `OpenContourNotCuttable`), so the toolpath that cites them is a panelize.
fn cite_with_panelize_toolpath(app: &mut AppState, entity_id: &str) {
  app
    .execute(Command::AddToolpath {
      toolpath_id: "TP1".to_owned(),
      name: "TP1".to_owned(),
      entity_ids: vec![entity_id.to_owned()],
      tool_id: None,
      tool_number: 1,
      operation: panelize_op(),
    })
    .expect("the panelize toolpath is added");
}

#[test]
fn joining_open_entities_keeps_the_first_and_removes_the_rest_in_one_undo_step() {
  let mut app = state_with_layer();
  let first = draw_line(&mut app, Point2::ORIGIN, Point2::new(10.0, 0.0));
  let second = draw_line(&mut app, Point2::new(10.0, 0.0), Point2::new(10.0, 10.0));
  let before = document_text(&app);
  let depth = app.history_depth();

  let outcome = app
    .execute_with_outcome(Command::JoinEntities {
      entity_ids: vec![first.clone(), second.clone()],
      tolerance: TolerancePolicy::uniform(1.0e-6),
    })
    .expect("the two lines join");

  assert!(
    app.document().entity(&first).is_some(),
    "the first selected entity keeps its id"
  );
  assert!(
    app.document().entity(&second).is_none(),
    "every other selected entity is removed"
  );
  assert_eq!(
    app.document().entities().count(),
    1,
    "the join replaces the selection instead of adding to it"
  );
  assert!(
    outcome.created_entities.is_empty(),
    "a join mints nothing: it reuses the first id"
  );
  assert_eq!(contour_bounds(&app, &first).max.x, 10.0);
  assert_eq!(contour_bounds(&app, &first).max.y, 10.0);
  assert_eq!(app.history_depth(), depth + 1, "a join is one undo step");
  assert!(app.undo(), "one undo must be available");
  assert_eq!(before, document_text(&app));
}

#[test]
fn trimming_a_target_replaces_it_with_its_pieces_in_one_undo_step() {
  let mut app = state_with_layer();
  let target = draw_rectangle(&mut app, Point2::ORIGIN, 20.0, 10.0);
  let cutter = draw_line(&mut app, Point2::new(10.0, -5.0), Point2::new(10.0, 15.0));
  let before = document_text(&app);
  let depth = app.history_depth();

  let outcome = app
    .execute_with_outcome(Command::TrimEntity {
      target_id: target.clone(),
      cutter_id: cutter.clone(),
      tolerance: TolerancePolicy::uniform(1.0e-6),
      first_entity_index: 3,
    })
    .expect("the rectangle is trimmed");

  assert!(
    app.document().entity(&target).is_none(),
    "the target is removed and replaced by its pieces"
  );
  assert_eq!(
    outcome.created_entities,
    vec!["E3".to_owned()],
    "one entity per kept piece, minted from firstEntityIndex"
  );
  for id in &outcome.created_entities {
    assert!(
      app.document().entity(id).is_some(),
      "the piece {id} is stored"
    );
  }
  assert!(
    app.document().entity(&cutter).is_some(),
    "the cutter is never touched"
  );
  assert_eq!(app.history_depth(), depth + 1, "a trim is one undo step");
  assert!(app.undo(), "one undo must be available");
  assert_eq!(before, document_text(&app));
}

/// A trim frees its target's id: the store releases the id with the entity, so another entity may
/// take it afterwards.
///
/// `docs/api/tauri-ipc.md` states that the target's id is freed, and this is the store fact behind
/// the sentence. The same id is refused **before** the trim, so the test proves the id was taken and
/// then released, not that nothing ever held it.
#[test]
fn a_trim_frees_the_targets_id_for_another_entity() {
  let mut app = state_with_layer();
  let target = draw_rectangle(&mut app, Point2::ORIGIN, 20.0, 10.0);
  let cutter = draw_line(&mut app, Point2::new(10.0, -5.0), Point2::new(10.0, 15.0));
  let elsewhere = Point2::new(40.0, 0.0);

  // The id is taken while the target holds it, so a free id after the trim is the removal's doing.
  let error = assert_refused_atomically(
    &mut app,
    Command::AddRectangle {
      layer_id: "L1".to_owned(),
      entity_id: target.clone(),
      at: elsewhere,
      width: 5.0,
      height: 5.0,
    },
  );
  assert_eq!(
    error,
    CommandError::DuplicateEntity(target.clone()),
    "{error:?}"
  );

  app
    .execute(Command::TrimEntity {
      target_id: target.clone(),
      cutter_id: cutter.clone(),
      tolerance: TolerancePolicy::uniform(1.0e-6),
      first_entity_index: 3,
    })
    .expect("the rectangle is trimmed");
  assert!(
    app.document().entity(&target).is_none(),
    "the target is removed"
  );

  app
    .execute(Command::AddRectangle {
      layer_id: "L1".to_owned(),
      entity_id: target.clone(),
      at: elsewhere,
      width: 5.0,
      height: 5.0,
    })
    .expect("the freed id is free again");

  let stored = app
    .document()
    .entity(&target)
    .expect("the new entity holds the recycled id");
  assert!(
    matches!(stored.kind, EntityKind::Contour { .. }),
    "the recycled id belongs to the entity just authored"
  );
  assert_eq!(
    contour_bounds(&app, &target).min.x,
    elsewhere.x,
    "the recycled id is the new rectangle, not a leftover of the trimmed one"
  );
  assert!(
    app.document().entity(&cutter).is_some(),
    "the cutter keeps its id and its geometry"
  );
}

#[test]
fn trimming_an_imported_entity_mints_pieces_that_keep_its_provenance() {
  let source = Provenance {
    file: Some("top.gbr".to_owned()),
    format: Some("gerber".to_owned()),
    date: Some("2024-01-01".to_owned()),
    hash: None,
  };
  let mut document = Document::new(Job::default_sheet());
  document.layers.push(Layer {
    id: "L1".to_owned(),
    name: "top".to_owned(),
    role: LayerRole::CopperTop,
    side: cam_model::Side::Top,
    color: "#000000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: source.clone(),
    entities: vec![
      Entity {
        id: "E1".to_owned(),
        kind: EntityKind::Contour {
          contour: cam_geom::Contour::from_points(
            &[Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)],
            false,
          )
          .expect("the line is a valid contour"),
        },
        source: source.clone(),
      },
      Entity {
        id: "E2".to_owned(),
        kind: EntityKind::Contour {
          contour: cam_geom::Contour::from_points(
            &[
              Point2::new(4.0, -1.0),
              Point2::new(6.0, -1.0),
              Point2::new(6.0, 1.0),
              Point2::new(4.0, 1.0),
            ],
            true,
          )
          .expect("the cutter is a valid contour"),
        },
        source: Provenance::default(),
      },
    ],
  });
  let mut app = AppState::new(document);

  let outcome = app
    .execute_with_outcome(Command::TrimEntity {
      target_id: "E1".to_owned(),
      cutter_id: "E2".to_owned(),
      tolerance: TolerancePolicy::uniform(1.0e-6),
      first_entity_index: 3,
    })
    .expect("the imported line is trimmed");

  assert_eq!(
    outcome.created_entities,
    vec!["E3".to_owned(), "E4".to_owned()],
    "the line is cut in the middle, so both ends survive"
  );
  for id in &outcome.created_entities {
    let piece = app.document().entity(id).expect("the piece is stored");
    assert_eq!(
      piece.source, source,
      "the piece {id} is the imported entity's geometry, so it carries its provenance"
    );
  }
  assert_eq!(
    app.document().entity("E2").expect("the cutter stays").source,
    Provenance::default(),
    "the cutter keeps its own provenance"
  );
}

#[test]
fn joining_an_entity_a_toolpath_cites_is_refused_naming_the_toolpaths() {
  let mut app = state_with_layer();
  let first = draw_line(&mut app, Point2::ORIGIN, Point2::new(10.0, 0.0));
  let second = draw_line(&mut app, Point2::new(10.0, 0.0), Point2::new(10.0, 10.0));
  cite_with_panelize_toolpath(&mut app, &second);

  let error = assert_refused_atomically(
    &mut app,
    Command::JoinEntities {
      entity_ids: vec![first.clone(), second.clone()],
      tolerance: TolerancePolicy::uniform(1.0e-6),
    },
  );

  assert_eq!(
    error,
    CommandError::EntityCitedByToolpath {
      entity: second.clone(),
      toolpaths: vec!["TP1".to_owned()],
    },
    "{error:?}"
  );
  assert_eq!(
    error.to_string(),
    format!(
      "entity {second:?} is cited by toolpath [\"TP1\"]; re-point or delete the toolpath first"
    )
  );
  assert!(
    app.document().entity(&second).is_some(),
    "the cited entity stays"
  );
  assert_eq!(
    app.document().entities().count(),
    2,
    "a refused join removes nothing"
  );
}

#[test]
fn trimming_an_entity_a_toolpath_cites_is_refused_naming_the_toolpaths() {
  let mut app = state_with_layer();
  let target = draw_rectangle(&mut app, Point2::ORIGIN, 20.0, 10.0);
  let cutter = draw_line(&mut app, Point2::new(10.0, -5.0), Point2::new(10.0, 15.0));
  cite_with_toolpath(&mut app, &target);

  let error = assert_refused_atomically(
    &mut app,
    Command::TrimEntity {
      target_id: target.clone(),
      cutter_id: cutter,
      tolerance: TolerancePolicy::uniform(1.0e-6),
      first_entity_index: 3,
    },
  );

  assert_eq!(
    error,
    CommandError::EntityCitedByToolpath {
      entity: target.clone(),
      toolpaths: vec!["TP1".to_owned()],
    },
    "{error:?}"
  );
  assert_eq!(
    error.to_string(),
    format!(
      "entity {target:?} is cited by toolpath [\"TP1\"]; re-point or delete the toolpath first"
    )
  );
  assert!(
    app.document().entity(&target).is_some(),
    "the cited target stays"
  );
  assert!(
    app.document().entity("E3").is_none(),
    "a refused trim mints nothing"
  );
}

/// The deliberate side of the guard above: `trim_entity` refuses a cited **target** and not a cited
/// **cutter**, because a trim modifies only the target.
///
/// A toolpath that cites the cutter therefore does not block the trim: the target is replaced by its
/// pieces, and the still-cited cutter keeps its geometry untouched, which is what makes the
/// asymmetry safe. Pinned so that guarding both arguments has to argue with a test instead of
/// silently refusing a legal trim.
#[test]
fn trimming_a_target_whose_cutter_a_toolpath_cites_is_allowed() {
  let mut app = state_with_layer();
  let target = draw_rectangle(&mut app, Point2::ORIGIN, 20.0, 10.0);
  let cutter = draw_line(&mut app, Point2::new(10.0, -5.0), Point2::new(10.0, 15.0));
  cite_with_panelize_toolpath(&mut app, &cutter);
  let cutter_kind = app
    .document()
    .entity(&cutter)
    .expect("the cutter is stored")
    .kind
    .clone();

  let outcome = app
    .execute_with_outcome(Command::TrimEntity {
      target_id: target.clone(),
      cutter_id: cutter.clone(),
      tolerance: TolerancePolicy::uniform(1.0e-6),
      first_entity_index: 3,
    })
    .expect("a toolpath citing the cutter does not block the trim");

  assert!(
    app.document().entity(&target).is_none(),
    "the target is removed and replaced by its pieces"
  );
  assert_eq!(
    outcome.created_entities,
    vec!["E3".to_owned()],
    "the trim mints the target's kept piece"
  );
  assert_eq!(
    app
      .document()
      .entity(&cutter)
      .expect("the cited cutter stays")
      .kind,
    cutter_kind,
    "the cutter is never modified, which is why it needs no guard"
  );
  assert_eq!(
    app.document().toolpaths[0].entity_ids,
    vec![cutter.clone()],
    "the citing toolpath still cites the cutter, unchanged"
  );
  app
    .document()
    .validate()
    .expect("the document stays valid: the entity a toolpath cites is still stored");
}

#[test]
fn an_offset_still_stores_a_fresh_entity_without_provenance() {
  let mut app = state_with_layer();
  let source = draw_rectangle(&mut app, Point2::ORIGIN, 10.0, 10.0);

  let outcome = app
    .execute_with_outcome(Command::OffsetContour {
      entity_id: source,
      distance: 1.0,
      first_entity_index: 2,
    })
    .expect("the rectangle is offset");

  let created = app
    .document()
    .entity(&outcome.created_entities[0])
    .expect("the offset entity is stored");
  assert_eq!(
    created.source,
    Provenance::default(),
    "offset shares trim's storage path but is not part of T7: it keeps minting without provenance"
  );
}
