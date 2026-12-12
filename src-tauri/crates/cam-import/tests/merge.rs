//! Behaviour tests for `merge_into_document`: the rollback promise that a merge refused by
//! whole-document validation leaves the target exactly as it was.
//!
//! `merge_into_document` appends the source's layers and entities, validates the whole resulting
//! document, and truncates the append again when the document is refused. That last promise — an
//! import that fails changes nothing — is what "import into an open project" rests on, so it is
//! asserted here from the outside: the `Err` returned, the specific refusal it carries, and the
//! target document compared whole before and after.

use cam_geom::{primitive, Point2};
use cam_import::{merge_into_document, ImportError};
use cam_model::{
  Board, Document, Entity, EntityKind, FillMethod, Layer, LayerRole, Operation, PaintParams,
  Provenance, Side, Toolpath,
};
use cam_units::Length;

/// A valid target: one outline layer with one closed contour, one paint toolpath over it, and a
/// tool/post section, so "unchanged" covers layers, ids, names, entities and toolpaths at once.
fn target_document() -> Document {
  let mut board = Board::default_board();
  board.width = Length::from_mm(60.0);
  board.height = Length::from_mm(40.0);
  board.thickness = Length::from_mm(1.6);

  let mut document = Document::new(board);
  document.layers.push(Layer {
    id: "outline".into(),
    name: "outline".into(),
    role: LayerRole::Outline,
    side: Side::Both,
    color: "#112233".into(),
    visible: true,
    apertures: Vec::new(),
    entities: vec![Entity {
      id: "E1".into(),
      kind: EntityKind::Contour {
        contour: primitive::circle(Point2::new(20.0, 20.0), 5.0).expect("circle"),
      },
      source: Provenance::default(),
    }],
    source: Provenance::default(),
  });
  document.toolpaths.push(Toolpath {
    id: "T1".into(),
    name: "profile".into(),
    entity_ids: vec!["E1".into()],
    tool_id: Some("endmill-3mm".into()),
    tool_number: 1,
    operation: Operation::Paint(PaintParams {
      overlap: 0.4,
      offset: Length::from_mm(0.1),
      method: FillMethod::Lines,
      connect: true,
      contour: false,
      cut_depth: Length::from_mm(1.6),
    }),
  });
  document.tools_ref = Some("mill.toml".into());
  document.postp = Some("grbl".into());
  document
}

/// A source the merge can only refuse at *whole-document* validation, not earlier.
///
/// The contradiction is a drill hole of zero diameter: a number the document model stores as plain
/// data (`EntityKind::Drill { diameter: Length }`), so composing or parsing the source raises
/// nothing — only `Document::validate`, which the merge runs on the merged document, refuses it. The
/// source also collides with the target on both of the identifiers the merge rewrites (layer id
/// `outline`, entity id `E1`), so the refusal it provokes names the *post-append* ids `L1` and `E2`:
/// names that exist in neither document on its own, which is what proves the failure came from
/// validating the merged state and not from either input.
fn source_with_an_unusable_drill() -> Document {
  let mut source = Document::new(Board::default_board());
  source.layers.push(Layer {
    id: "outline".into(),
    name: "holes".into(),
    role: LayerRole::Drill,
    side: Side::Both,
    color: "#000000".into(),
    visible: true,
    apertures: Vec::new(),
    entities: vec![Entity {
      id: "E1".into(),
      kind: EntityKind::Drill {
        center: Point2::new(20.0, 20.0),
        diameter: Length::from_mm(0.0),
      },
      source: Provenance::default(),
    }],
    source: Provenance::default(),
  });
  source
}

/// The rollback branch: a merge refused by `target.validate()` returns the refusal and restores the
/// target exactly, with no appended layer, entity or id left behind.
#[test]
fn a_refused_merge_returns_the_validation_error_and_leaves_the_target_unchanged() {
  let mut target = target_document();
  target.validate().expect("the target is valid before the merge");
  let before = target.clone();

  let error = merge_into_document(&mut target, source_with_an_unusable_drill())
    .expect_err("a drill of zero diameter cannot be merged into a valid document");

  // The refusal is the merge's own, naming the appended copy by the ids the merge gave it — `L1`
  // is the fallback layer id the collision with the target's `outline` produced, and `E2` is the
  // entity id the collision with the target's `E1` produced. Neither exists in either input, so
  // this message can only come from validating the merged document.
  assert_eq!(
    error,
    ImportError::Parse {
      format: "document",
      message: "drill entity \"E2\" on layer \"L1\" must have a finite centre and a positive \
                finite diameter, got (20 mm, 20 mm) with diameter 0 mm"
        .to_string(),
      location: None,
    }
  );

  // Nothing of the refused append survives: the target compares equal as a whole document, which
  // covers the schema tag, board, layer ids and names, layer count, entity ids and count, layer
  // order, sources, toolpaths, tools_ref and postp alike.
  assert_eq!(
    target, before,
    "a refused merge must leave the target exactly as it was"
  );
  assert!(
    target.validate().is_ok(),
    "the restored target still validates: {:?}",
    target.validate()
  );
  // Stated separately as well, so a reader sees what "unchanged" means here even if the whole
  // document comparison above ever had to be broadened.
  assert_eq!(target.layers.len(), 1, "no appended layer survives");
  assert_eq!(
    target.entities().count(),
    1,
    "no appended entity survives"
  );
  assert_eq!(target.layers[0].id, "outline");
  assert_eq!(target.layers[0].name, "outline");
  assert_eq!(target.layers[0].effective_name(), "outline");
  assert_eq!(
    target
      .entities()
      .map(|entity| entity.id.as_str())
      .collect::<Vec<_>>(),
    vec!["E1"]
  );
  assert_eq!(
    target
      .toolpaths
      .iter()
      .map(|toolpath| toolpath.id.as_str())
      .collect::<Vec<_>>(),
    vec!["T1"]
  );
}
