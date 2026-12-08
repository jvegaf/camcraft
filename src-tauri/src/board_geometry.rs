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
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContourDto {
  pub points: Vec<f64>,
  pub closed: bool,
}

/// A drilled hole at the document's own coordinates.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrillDto {
  pub x: f64,
  pub y: f64,
  pub diameter: f64,
}

/// A routed slot: its two endpoints and its finished width.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotDto {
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
        let dto = flatten_contour(contour);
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

/// Flatten one contour, keeping straight segments exact and sampling arcs.
fn flatten_contour(contour: &Contour) -> ContourDto {
  let mut points: Vec<f64> = Vec::new();
  let Some(first) = contour.vertices().first() else {
    return ContourDto {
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
  use std::f64::consts::TAU;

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
}
