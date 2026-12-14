//! The open document's board, published as 2D primitives per layer.
//!
//! The viewport draws what the operator imported, so every number here comes from the document: the
//! layer identity the model stores and the geometry it holds, converted to millimetres. Nothing is
//! re-derived from a stock box, a demo job or a camera.

use cam_geom::{Arc, Contour, Point2, Segment};
use cam_model::{Document, EntityKind, Layer, LayerRole, Side};
use serde::Serialize;

/// Maximum chord error, in millimetres, when an arc is flattened into straight samples.
///
/// The value is a property of the published payload, not of the geometry kernel: a viewer that
/// draws the samples instead of the arc must stay within a hundredth of a millimetre of the true
/// curve, the same order as the kernel's own comparison tolerance. An arc is never flattened into
/// fewer than [`MIN_ARC_SEGMENTS`] samples, so even a tiny arc keeps a recognisable shape, and a
/// full-circle arc is handled by the same rule because the sample count is derived from the arc's
/// absolute sweep rather than from any assumption that it is a fraction of a turn.
pub const ARC_FLATTEN_TOLERANCE_MM: f64 = 0.01;

/// Fewest straight samples any arc is flattened into, whatever its radius.
const MIN_ARC_SEGMENTS: usize = 8;

/// An axis-aligned box in millimetres, in document coordinates.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundsDto {
  pub min_x: f64,
  pub min_y: f64,
  pub max_x: f64,
  pub max_y: f64,
}

/// A contour flattened to a polyline: `x0, y0, x1, y1, …` in millimetres, document coordinates.
///
/// A closed contour does not repeat its first point at the end; `closed` carries that fact instead.
/// `id` is the model's own entity id, so a viewer can address one entity — the id a delete command
/// refuses and removes by.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContourDto {
  pub id: String,
  pub points: Vec<f64>,
  pub closed: bool,
}

/// A drilled hole at the document's own coordinates, carrying its entity id (see [`ContourDto`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrillDto {
  pub id: String,
  pub x: f64,
  pub y: f64,
  pub diameter: f64,
}

/// A routed slot: its two endpoints and its finished width, carrying its entity id (see
/// [`ContourDto`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotDto {
  pub id: String,
  pub x1: f64,
  pub y1: f64,
  pub x2: f64,
  pub y2: f64,
  pub width: f64,
}

/// One layer of the open document, with everything the viewport needs to draw it.
///
/// `role` and `side` are the model's own enums with the same serde tags `cam_context` publishes, so
/// there is one layer vocabulary rather than a second one for drawing.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerGeometryDto {
  pub id: String,
  pub name: String,
  pub role: LayerRole,
  pub side: Side,
  pub visible: bool,
  pub color: String,
  /// Bounds of this layer's own primitives; absent when it holds no geometry.
  pub bounds: Option<BoundsDto>,
  pub contours: Vec<ContourDto>,
  pub drills: Vec<DrillDto>,
  pub slots: Vec<SlotDto>,
}

/// The open document's board geometry, ready to draw.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardGeometryDto {
  pub schema: String,
  pub units: String,
  /// Union of every layer's bounds; absent when no layer has geometry.
  pub bounds: Option<BoundsDto>,
  /// Every layer of the document, in document order, including ones with no entities.
  pub layers: Vec<LayerGeometryDto>,
}

/// Publish the document's board geometry.
pub fn geometry_for(document: &Document) -> BoardGeometryDto {
  let layers: Vec<LayerGeometryDto> = document.layers.iter().map(layer_geometry).collect();
  let mut bounds = BoundingBox::default();
  for layer in &layers {
    if let Some(layer_bounds) = &layer.bounds {
      bounds.include_box(layer_bounds);
    }
  }
  BoardGeometryDto {
    schema: "cam-board-geometry@1".into(),
    units: "mm".into(),
    bounds: bounds.into_option(),
    layers,
  }
}

fn layer_geometry(layer: &Layer) -> LayerGeometryDto {
  let mut contours = Vec::new();
  let mut drills = Vec::new();
  let mut slots = Vec::new();
  let mut bounds = BoundingBox::default();

  for entity in &layer.entities {
    match &entity.kind {
      EntityKind::Contour { contour } => {
        let dto = flatten_contour(&entity.id, contour);
        for point in dto.points.chunks(2) {
          if let [x, y] = point {
            bounds.include_point(*x, *y);
          }
        }
        contours.push(dto);
      }
      EntityKind::Drill { center, diameter } => {
        let half = diameter.mm() / 2.0;
        bounds.include_point(center.x - half, center.y - half);
        bounds.include_point(center.x + half, center.y + half);
        drills.push(DrillDto {
          id: entity.id.clone(),
          x: center.x,
          y: center.y,
          diameter: diameter.mm(),
        });
      }
      EntityKind::Slot {
        start,
        end,
        width,
      } => {
        let half = width.mm() / 2.0;
        bounds.include_point(start.x - half, start.y - half);
        bounds.include_point(start.x + half, start.y + half);
        bounds.include_point(end.x - half, end.y - half);
        bounds.include_point(end.x + half, end.y + half);
        slots.push(SlotDto {
          id: entity.id.clone(),
          x1: start.x,
          y1: start.y,
          x2: end.x,
          y2: end.y,
          width: width.mm(),
        });
      }
    }
  }

  LayerGeometryDto {
    id: layer.id.clone(),
    name: layer.effective_name().to_owned(),
    role: layer.role,
    side: layer.side,
    visible: layer.visible,
    color: layer.color.clone(),
    bounds: bounds.into_option(),
    contours,
    drills,
    slots,
  }
}

/// Flatten one contour, keeping straight segments exact and sampling arcs. The flattened shape is
/// published under the entity's own id, so a viewer addresses the entity, not the polyline.
fn flatten_contour(entity_id: &str, contour: &Contour) -> ContourDto {
  let mut points: Vec<f64> = Vec::new();
  let Some(first) = contour.vertices().first() else {
    return ContourDto {
      id: entity_id.to_owned(),
      points,
      closed: contour.is_closed(),
    };
  };
  let start = first.point;
  push_point(&mut points, start);

  for segment in contour.segments() {
    match segment {
      Segment::Line(line) => push_point(&mut points, line.end),
      Segment::Arc(arc) => flatten_arc(arc, &mut points),
    }
  }

  // A closed contour must not repeat its first point: a duplicated vertex becomes a zero-length
  // segment downstream, the same reason the model's own tessellation drops it. The closing point is
  // compared with the arc chord tolerance because an arc's end is computed, not stored verbatim.
  if contour.is_closed() && points.len() > 4 {
    let last = Point2::new(points[points.len() - 2], points[points.len() - 1]);
    if last.distance_to(start) <= ARC_FLATTEN_TOLERANCE_MM {
      points.truncate(points.len() - 2);
    }
  }

  ContourDto {
    id: entity_id.to_owned(),
    points,
    closed: contour.is_closed(),
  }
}

/// Append an arc's samples, ending exactly on the arc's own end point.
fn flatten_arc(arc: Arc, points: &mut Vec<f64>) {
  let segments = arc_segment_count(arc);
  for index in 1..=segments {
    let point = if index == segments {
      arc.end_point()
    } else {
      arc.point_at_fraction(index as f64 / segments as f64)
    };
    push_point(points, point);
  }
}

/// How many chords an arc is flattened into: enough that each chord's sagitta stays within
/// [`ARC_FLATTEN_TOLERANCE_MM`], and never fewer than [`MIN_ARC_SEGMENTS`].
///
/// The chord that subtends `step` radians on a circle of radius `r` deviates from the arc by
/// `r * (1 - cos(step / 2))`, so the step that exactly meets the tolerance is
/// `2 * acos(1 - tolerance / r)`. The count follows from the arc's absolute sweep, which is why a
/// full-circle arc (`sweep == 2π`) needs no special case.
fn arc_segment_count(arc: Arc) -> usize {
  let radius = arc.radius();
  let half_step = (1.0 - ARC_FLATTEN_TOLERANCE_MM / radius).clamp(-1.0, 1.0).acos();
  let step = 2.0 * half_step;
  let sweep = arc.sweep().abs();
  let required = (sweep / step).ceil();
  if !required.is_finite() || required < MIN_ARC_SEGMENTS as f64 {
    MIN_ARC_SEGMENTS
  } else {
    required as usize
  }
}

fn push_point(points: &mut Vec<f64>, point: Point2) {
  points.push(point.x);
  points.push(point.y);
}

/// An accumulating box that stays absent until something is included in it.
#[derive(Default)]
struct BoundingBox(Option<BoundsDto>);

impl BoundingBox {
  fn include_point(&mut self, x: f64, y: f64) {
    match &mut self.0 {
      Some(bounds) => {
        bounds.min_x = bounds.min_x.min(x);
        bounds.min_y = bounds.min_y.min(y);
        bounds.max_x = bounds.max_x.max(x);
        bounds.max_y = bounds.max_y.max(y);
      }
      None => {
        self.0 = Some(BoundsDto {
          min_x: x,
          min_y: y,
          max_x: x,
          max_y: y,
        })
      }
    }
  }

  fn include_box(&mut self, bounds: &BoundsDto) {
    self.include_point(bounds.min_x, bounds.min_y);
    self.include_point(bounds.max_x, bounds.max_y);
  }

  fn into_option(self) -> Option<BoundsDto> {
    self.0
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use cam_geom::Vertex;
  use cam_model::{Board, Entity, Provenance};
  use cam_units::Length;
  use std::f64::consts::TAU;
  use std::path::PathBuf;

  /// A real Gerber/Excellon folder, through the same importer `open_board_sources` uses.
  ///
  /// The hand-built document the other tests use proves the conversion; this one proves the payload
  /// is drawable when the geometry comes from files rather than from a fixture written for the test.
  /// `kicad-2l-simple` is the board the crate's own folder-import test already opens (top and bottom
  /// copper, two masks, two silks, outline and drill), so the corpus covers every role a viewport
  /// has to draw.
  #[test]
  fn a_real_kicad_folder_publishes_a_drawable_board() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    assert!(
      dir.is_dir(),
      "fixtures/corpus is part of the repository: {} is missing",
      dir.display()
    );
    let import = cam_import::import_folder(&dir, &cam_import::ImportOptions::default())
      .expect("import the corpus board");
    let geometry = geometry_for(&import.document);

    assert_eq!(geometry.schema, "cam-board-geometry@1");
    assert_eq!(geometry.units, "mm");

    // The board is more than an outline: most of the roles the folder carries draw something.
    let drawing_layers = geometry
      .layers
      .iter()
      .filter(|layer| {
        !layer.contours.is_empty() || !layer.drills.is_empty() || !layer.slots.is_empty()
      })
      .count();
    assert!(
      drawing_layers >= 5,
      "a full two-layer board draws at least five layers, got {drawing_layers}: {:?}",
      geometry
        .layers
        .iter()
        .map(|layer| (&layer.name, layer.contours.len(), layer.drills.len()))
        .collect::<Vec<_>>()
    );

    for layer in &geometry.layers {
      assert!(!layer.id.is_empty(), "every layer has an id");
      assert!(!layer.name.is_empty(), "every layer has an effective name");
      assert!(
        is_hex_color(&layer.color),
        "layer {} publishes #RRGGBB, got {:?}",
        layer.id,
        layer.color
      );

      let bounds = layer.bounds.as_ref();
      assert_eq!(
        bounds.is_some(),
        !layer.contours.is_empty() || !layer.drills.is_empty() || !layer.slots.is_empty(),
        "layer {} has bounds exactly when it has primitives",
        layer.id
      );

      for contour in &layer.contours {
        assert!(
          contour.points.len() % 2 == 0 && contour.points.len() >= 4,
          "layer {} publishes an even run of at least two points per contour, got {}",
          layer.id,
          contour.points.len()
        );
        for point in contour.points.chunks_exact(2) {
          let [x, y] = point else { unreachable!() };
          assert!(x.is_finite() && y.is_finite(), "finite contour point");
          let bounds = bounds.expect("a layer with a contour has bounds");
          assert!(
            *x >= bounds.min_x && *x <= bounds.max_x && *y >= bounds.min_y && *y <= bounds.max_y,
            "layer {} keeps ({x}, {y}) inside its own bounds {bounds:?}",
            layer.id
          );
        }
      }

      for drill in &layer.drills {
        assert!(
          drill.diameter > 0.0 && drill.diameter.is_finite(),
          "drill diameter is a positive length, got {}",
          drill.diameter
        );
        assert!(drill.x.is_finite() && drill.y.is_finite(), "finite drill centre");
      }

      for slot in &layer.slots {
        assert!(
          slot.width > 0.0 && slot.width.is_finite(),
          "slot width is a positive length, got {}",
          slot.width
        );
        assert!(
          slot.x1.is_finite() && slot.y1.is_finite() && slot.x2.is_finite() && slot.y2.is_finite(),
          "finite slot endpoints"
        );
      }
    }

    // The drill layer is the reason the board is manufacturable, so it must not arrive empty.
    assert!(
      geometry.layers.iter().any(|layer| !layer.drills.is_empty()),
      "the excellon file publishes drills"
    );

    let bounds = geometry.bounds.as_ref().expect("a board has bounds");
    for value in [bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y] {
      assert!(value.is_finite(), "global bounds are finite, got {bounds:?}");
    }
    assert!(
      bounds.min_x < bounds.max_x && bounds.min_y < bounds.max_y,
      "global bounds are ordered, got {bounds:?}"
    );
    // A real two-layer KiCad board: bigger than a millimetre, far smaller than a metre. An exact
    // value would pin this to one revision of the fixture and to one parser's rounding.
    let width = bounds.max_x - bounds.min_x;
    let height = bounds.max_y - bounds.min_y;
    for (axis, span) in [("width", width), ("height", height)] {
      assert!(
        (1.0..1000.0).contains(&span),
        "{axis} is plausible for a real board, got {span} mm"
      );
    }
    // Fit-to-bounds must show every layer: a layer's own box can never escape the global one.
    for layer in &geometry.layers {
      let Some(layer_bounds) = &layer.bounds else {
        continue;
      };
      assert!(
        layer_bounds.min_x >= bounds.min_x
          && layer_bounds.min_y >= bounds.min_y
          && layer_bounds.max_x <= bounds.max_x
          && layer_bounds.max_y <= bounds.max_y,
        "layer {} is inside the global bounds",
        layer.id
      );
    }

    // The viewport receives one JSON payload; the same document must always flatten the same way.
    let first = serde_json::to_string(&geometry).expect("serialise");
    let second = serde_json::to_string(&geometry_for(&import.document)).expect("serialise again");
    assert_eq!(first, second, "flattening is deterministic");
  }

  fn is_hex_color(value: &str) -> bool {
    value.len() == 7
      && value.starts_with('#')
      && value[1..].chars().all(|c| c.is_ascii_hexdigit())
  }

  #[test]
  fn a_full_circle_arc_is_flattened_into_a_full_turn_of_chords() {
    let arc = Arc::new(Point2::new(0.0, 0.0), 10.0, 0.0, TAU).expect("full circle");
    let mut points = Vec::new();
    flatten_arc(arc, &mut points);
    assert_eq!(points.len(), 2 * arc_segment_count(arc));
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for point in points.chunks(2) {
      let [x, y] = point else { continue };
      let radius = (x * x + y * y).sqrt();
      assert!((radius - 10.0).abs() < 1.0e-9, "sample off the circle");
      min_y = min_y.min(*y);
      max_y = max_y.max(*y);
    }
    // The samples span the whole turn, not just the half a sign error would produce.
    assert!((max_y - 10.0).abs() < ARC_FLATTEN_TOLERANCE_MM);
    assert!((min_y + 10.0).abs() < ARC_FLATTEN_TOLERANCE_MM);
  }

  fn layer(id: &str, entities: Vec<Entity>) -> Layer {
    Layer {
      id: id.to_string(),
      name: id.to_string(),
      role: LayerRole::CopperTop,
      side: Side::Top,
      color: "#dc5a5a".to_string(),
      visible: true,
      apertures: Vec::new(),
      entities,
      source: Provenance::default(),
    }
  }

  fn contour_entity(contour: Contour) -> Entity {
    Entity {
      id: "c1".to_string(),
      kind: EntityKind::Contour { contour },
      source: Provenance::default(),
    }
  }

  fn assert_contained(layers: &[LayerGeometryDto], global: &Option<BoundsDto>) {
    for layer in layers {
      let own = layer.bounds.as_ref().expect("layer with primitives has bounds");
      for contour in &layer.contours {
        assert_eq!(contour.points.len() % 2, 0, "even run of coordinates");
        for p in contour.points.chunks_exact(2) {
          assert!(
            p[0] >= own.min_x - 1e-12
              && p[0] <= own.max_x + 1e-12
              && p[1] >= own.min_y - 1e-12
              && p[1] <= own.max_y + 1e-12,
            "contour point ({}, {}) escapes layer bounds {:?}",
            p[0],
            p[1],
            own
          );
          if let Some(g) = global {
            assert!(
              p[0] >= g.min_x - 1e-12
                && p[0] <= g.max_x + 1e-12
                && p[1] >= g.min_y - 1e-12
                && p[1] <= g.max_y + 1e-12,
              "contour point ({}, {}) escapes global bounds {:?}",
              p[0],
              p[1],
              g
            );
          }
        }
      }
      if let Some(g) = global {
        assert!(
          own.min_x >= g.min_x - 1e-12
            && own.min_y >= g.min_y - 1e-12
            && own.max_x <= g.max_x + 1e-12
            && own.max_y <= g.max_y + 1e-12,
          "layer bounds {:?} escape global {:?}",
          own,
          g
        );
      }
    }
  }

  /// Holds the closing-segment regression: a closed contour publishes its corners once, not a
  /// repeated start vertex, because the renderer closes the path from `closed`.
  #[test]
  fn a_closed_contour_does_not_republish_the_implicit_closing_vertex() {
    // The model rejects a stored duplicate vertex (`consecutive vertices coincide`), so the only
    // duplicate start is the one the closing segment itself produces.
    let mut doc = Document::new(Board::default_board());
    let triangle = Contour::new(
      vec![
        Vertex::corner(Point2::new(0.0, 0.0)),
        Vertex::corner(Point2::new(10.0, 0.0)),
        Vertex::corner(Point2::new(0.0, 20.0)),
      ],
      true,
    )
    .expect("a closed triangle");
    doc.layers = vec![layer("triangle", vec![contour_entity(triangle)])];

    let dto = geometry_for(&doc);
    let contour = &dto.layers[0].contours[0];
    assert!(contour.closed);
    // Three corners, and the closing point is not repeated even though the closing segment ends on it.
    assert_eq!(contour.points.len(), 6, "three corners, no duplicate start");
    assert_ne!(
      (contour.points[0], contour.points[1]),
      (contour.points[4], contour.points[5])
    );
    assert_eq!(
      dto.layers[0].bounds,
      Some(BoundsDto { min_x: 0.0, min_y: 0.0, max_x: 10.0, max_y: 20.0 })
    );
    assert_eq!(dto.bounds, dto.layers[0].bounds);
    assert_contained(&dto.layers, &dto.bounds);
  }

  /// Holds the full-turn regression: two semicircles are one closed circle, flattened into samples
  /// on the radius across the whole turn of the board's extent.
  #[test]
  fn a_closed_circle_of_two_semicircles_publishes_the_whole_turn() {
    let mut doc = Document::new(Board::default_board());
    // Two vertices, each with bulge 1.0 (a half turn): the whole circle, as the kernel represents it.
    let circle = Contour::new(
      vec![
        Vertex::new(Point2::new(50.0, 0.0), 1.0),
        Vertex::new(Point2::new(60.0, 0.0), 1.0),
      ],
      true,
    )
    .expect("a closed circle out of two semicircles");
    doc.layers = vec![layer("circle", vec![contour_entity(circle)])];

    let dto = geometry_for(&doc);
    let contour = &dto.layers[0].contours[0];
    let bounds = dto.layers[0].bounds.as_ref().expect("circle bounds");
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in contour.points.chunks_exact(2) {
      let centre = 55.0;
      let radius = ((p[0] - centre).powi(2) + p[1].powi(2)).sqrt();
      assert!((radius - 5.0).abs() < 1e-9, "sample off the circle: {radius}");
      min_x = min_x.min(p[0]);
      max_x = max_x.max(p[0]);
      min_y = min_y.min(p[1]);
      max_y = max_y.max(p[1]);
    }
    // The published box must sit within the declared chord tolerance of the true circle's extent, or a
    // fit-to-bounds crops the real board.
    for (actual, expected, axis) in [
      (bounds.min_x, 50.0, "min_x"),
      (bounds.max_x, 60.0, "max_x"),
      (bounds.min_y, -5.0, "min_y"),
      (bounds.max_y, 5.0, "max_y"),
      (min_x, 50.0, "sample min_x"),
      (max_x, 60.0, "sample max_x"),
      (min_y, -5.0, "sample min_y"),
      (max_y, 5.0, "sample max_y"),
    ] {
      assert!(
        (actual - expected).abs() <= 0.01 + 1e-12,
        "{axis}: {actual} is more than one chord tolerance from {expected}"
      );
    }
    assert_contained(&dto.layers, &dto.bounds);
  }

  /// Holds S8's bounds invariant: hiding a layer removes none of its geometry from the payload, and
  /// the global box keeps covering it. The layer hidden here defines part of the board extent, while
  /// another layer still carries geometry, so a bounds computation that started filtering on
  /// `visible` would visibly shrink the global box instead of passing unnoticed.
  #[test]
  fn hiding_a_layer_keeps_global_and_layer_bounds_and_primitives() {
    fn rectangle(id: &str, x: f64, y: f64) -> Entity {
      let contour = Contour::from_points(
        &[
          Point2::new(x, y),
          Point2::new(x + 10.0, y),
          Point2::new(x + 10.0, y + 10.0),
          Point2::new(x, y + 10.0),
        ],
        true,
      )
      .expect("a valid rectangle");
      Entity {
        id: id.to_string(),
        kind: EntityKind::Contour { contour },
        source: Provenance::default(),
      }
    }

    let mut doc = Document::new(Board::default_board());
    doc.layers = vec![
      layer("kept", vec![rectangle("kept-1", 0.0, 0.0)]),
      layer("hidden", vec![rectangle("hidden-1", 100.0, 100.0)]),
    ];
    let mut app = cam_app::AppState::new(doc);

    let baseline = geometry_for(app.document());
    let baseline_bounds = baseline.bounds.clone().expect("both layers draw");
    let baseline_hidden = baseline
      .layers
      .iter()
      .find(|layer| layer.id == "hidden")
      .expect("the hidden layer is published before hiding")
      .bounds
      .clone()
      .expect("the hidden layer has geometry");
    assert_eq!(
      baseline_bounds,
      BoundsDto { min_x: 0.0, min_y: 0.0, max_x: 110.0, max_y: 110.0 }
    );

    app
      .execute(cam_app::Command::SetLayerVisible {
        layer_id: "hidden".to_owned(),
        visible: false,
      })
      .expect("the layer is hidden");

    let hidden = geometry_for(app.document());
    assert_eq!(
      serde_json::to_string(&hidden.bounds).expect("serialise hidden bounds"),
      serde_json::to_string(&baseline.bounds).expect("serialise baseline bounds"),
      "hiding must not move or shrink the global bounds"
    );

    let hidden_layer = hidden
      .layers
      .iter()
      .find(|layer| layer.id == "hidden")
      .expect("a hidden layer stays in the payload");
    assert!(!hidden_layer.visible, "the layer reports itself hidden");
    assert!(!hidden_layer.contours.is_empty(), "its primitives stay published");
    assert_eq!(
      hidden_layer.bounds,
      Some(baseline_hidden),
      "its own bounds are unchanged"
    );
  }

  /// Holds S20's addressing half: the viewport has to name one entity to delete it, so every
  /// published primitive carries the model's own entity id — the exact id `geometry_delete`
  /// refuses and deletes by.
  #[test]
  fn every_published_primitive_carries_its_own_entity_id() {
    let mut doc = Document::new(Board::default_board());
    let rectangle = Contour::from_points(
      &[
        Point2::new(0.0, 0.0),
        Point2::new(10.0, 0.0),
        Point2::new(10.0, 10.0),
        Point2::new(0.0, 10.0),
      ],
      true,
    )
    .expect("a valid rectangle");
    let mut copper = layer("top", Vec::new());
    copper.entities = vec![
      contour_entity(rectangle),
      Entity {
        id: "h1".to_string(),
        kind: EntityKind::Drill {
          center: Point2::new(-5.0, -5.0),
          diameter: Length::from_mm(2.0),
        },
        source: Provenance::default(),
      },
      Entity {
        id: "s1".to_string(),
        kind: EntityKind::Slot {
          start: Point2::new(0.0, 20.0),
          end: Point2::new(4.0, 20.0),
          width: Length::from_mm(2.0),
        },
        source: Provenance::default(),
      },
    ];
    doc.layers = vec![copper];

    let dto = geometry_for(&doc);
    let copper = &dto.layers[0];
    assert_eq!(copper.contours[0].id, "c1");
    assert_eq!(copper.drills[0].id, "h1");
    assert_eq!(copper.slots[0].id, "s1");
  }

  /// Holds the slot-extent regression: a slot's bounds grow by half its width past both endpoints,
  /// so a fit-to-bounds does not crop the round-capped ends.
  #[test]
  fn a_slot_extent_expands_by_half_its_width_on_both_ends() {
    let mut doc = Document::new(Board::default_board());
    let mut slots = layer("slots", Vec::new());
    slots.entities = vec![
      Entity {
        id: "s1".to_string(),
        kind: EntityKind::Slot {
          start: Point2::new(0.0, 0.0),
          end: Point2::new(1.0, 1.0),
          width: Length::from_mm(10.0),
        },
        source: Provenance::default(),
      },
      Entity {
        id: "h1".to_string(),
        kind: EntityKind::Drill {
          center: Point2::new(-20.0, -30.0),
          diameter: Length::from_mm(4.0),
        },
        source: Provenance::default(),
      },
    ];
    doc.layers = vec![slots];

    let dto = geometry_for(&doc);
    // A 10 mm slot from (0,0) to (1,1) reaches 5 mm past each end in every direction; a 4 mm drill at
    // (-20,-30) reaches 2 mm past its centre.
    assert_eq!(
      dto.layers[0].bounds,
      Some(BoundsDto { min_x: -22.0, min_y: -32.0, max_x: 6.0, max_y: 6.0 })
    );
    assert_eq!(dto.layers[0].slots[0].width, 10.0);
    assert_eq!(dto.layers[0].drills[0].diameter, 4.0);
    assert_contained(&dto.layers, &dto.bounds);
  }
}
