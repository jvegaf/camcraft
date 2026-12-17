//! Byte-level tests for the PDF print writer (148 T2, S3 · G-EXP-04): a document with two objects
//! prints as a two-page PDF whose geometry matches each object's bounds within 0.1 mm, and the file
//! is a PDF a reader outside can open — a real cross-reference table whose offsets point at their
//! objects, a trailer rooted at the catalog and an `%%EOF` at the end.
//!
//! Every fixture is built in code and every assertion reads the bytes that come out. The geometry
//! comparison reads the **content stream's own coordinates**, not the writer's intent: the numbers a
//! viewer would draw are the ones compared against the bounds, in the points the PDF page uses
//! (`1 mm = 72/25.4 pt`) and the y-up frame the document already is.

use cam_export::pdf;
use cam_export::ExportError;
use cam_geom::{Contour, Point2};
use cam_model::{
  Board, Document, DrillingParams, Entity, EntityKind, Layer, LayerRole, Operation, Provenance,
  Side, SlotMode, Toolpath,
};
use cam_units::Length;

// ---------------------------------------------------------------------------------------------
// Fixtures.
// ---------------------------------------------------------------------------------------------

/// A closed rectangle standing at `(x, y)`: straight segments only, so its bounds are the four
/// corners exactly.
fn rectangle(x: f64, y: f64, width: f64, height: f64) -> Contour {
  Contour::from_points(
    &[
      Point2::new(x, y),
      Point2::new(x + width, y),
      Point2::new(x + width, y + height),
      Point2::new(x, y + height),
    ],
    true,
  )
  .expect("the rectangle is a valid contour")
}

/// A contour entity carrying `contour`.
fn contour_entity(id: &str, contour: Contour) -> Entity {
  Entity {
    id: id.to_owned(),
    kind: EntityKind::Contour { contour },
    source: Provenance::default(),
  }
}

/// A drill entity at `center` with the given diameter, in millimetres.
fn drill_entity(id: &str, center: Point2, diameter_mm: f64) -> Entity {
  Entity {
    id: id.to_owned(),
    kind: EntityKind::Drill {
      center,
      diameter: Length::from_mm(diameter_mm),
    },
    source: Provenance::default(),
  }
}

fn layer(id: &str, entities: Vec<Entity>) -> Layer {
  Layer {
    id: id.to_owned(),
    name: id.to_owned(),
    role: LayerRole::CopperTop,
    side: Side::Top,
    color: "#000000".to_owned(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities,
  }
}

/// A drilling toolpath bound to `entity_ids`: the operation kind is irrelevant to the print, which
/// draws the geometry the toolpath is computed from.
fn toolpath(id: &str, name: &str, entity_ids: &[&str]) -> Toolpath {
  Toolpath {
    id: id.to_owned(),
    name: name.to_owned(),
    entity_ids: entity_ids.iter().map(|id| (*id).to_owned()).collect(),
    tool_id: Some("G1".to_owned()),
    tool_number: 7,
    operation: Operation::Drilling(DrillingParams {
      cut_depth: Length::from_mm(0.5),
      peck_depth: Length::ZERO,
      dwell: 0.0,
      slot_mode: SlotMode::Drill,
    }),
  }
}

fn document(toolpaths: Vec<Toolpath>, layers: Vec<Layer>) -> Document {
  let mut document = Document::new(Board::default_board());
  document.layers = layers;
  document.toolpaths = toolpaths;
  document
}

fn export(document: &Document) -> String {
  let bytes = pdf::export(document).expect("the document prints");
  // The file is pure ASCII, so string indices are byte offsets and the xref assertions can read
  // the table back directly.
  String::from_utf8(bytes).expect("the writer emits text")
}

// ---------------------------------------------------------------------------------------------
// PDF readers, written from the format's own grammar so the assertions see what a viewer sees.
// ---------------------------------------------------------------------------------------------

/// The body of every `N 0 obj … endobj` object, as `(number, body)` in file order.
fn object_bodies(text: &str) -> Vec<(u32, String)> {
  let mut objects = Vec::new();
  let mut cursor = 0;
  while let Some(found) = text[cursor..].find(" 0 obj") {
    let at = cursor + found;
    let number_start = text[..at]
      .rfind('\n')
      .map(|newline| newline + 1)
      .unwrap_or(0);
    let number: u32 = text[number_start..at]
      .trim()
      .parse()
      .expect("the object header carries a number");
    let body_start = at + " 0 obj".len() + 1;
    let end = body_start + text[body_start..].find("endobj").expect("an object closes");
    objects.push((number, text[body_start..end].trim_end().to_owned()));
    cursor = end;
  }
  objects
}

/// The page objects: every object carrying a `MediaBox` (the `Pages` tree never does).
fn page_objects(text: &str) -> Vec<String> {
  object_bodies(text)
    .into_iter()
    .filter(|(_, body)| body.contains("/MediaBox"))
    .map(|(_, body)| body)
    .collect()
}

/// The `MediaBox` of a page object, as `[x0, y0, x1, y1]` in points.
fn media_box(page: &str) -> [f64; 4] {
  let start = page.find("/MediaBox [").expect("a page declares its MediaBox") + "/MediaBox [".len();
  let end = page[start..].find(']').expect("the MediaBox closes") + start;
  let numbers: Vec<f64> = page[start..end]
    .split_whitespace()
    .map(|token| token.parse::<f64>().expect("a MediaBox entry is a number"))
    .collect();
  [numbers[0], numbers[1], numbers[2], numbers[3]]
}

/// The content stream a page object draws: the stream of the object its `/Contents` references,
/// between that object's `stream` and `endstream`.
fn content_stream(text: &str, page: &str) -> String {
  let contents_at = page.find("/Contents ").expect("a page references its contents");
  let reference: u32 = page[contents_at..]
    .trim_start_matches("/Contents ")
    .split(' ')
    .next()
    .expect("the reference")
    .parse()
    .expect("the content object is numbered");
  let body = object_bodies(text)
    .into_iter()
    .find(|(number, _)| *number == reference)
    .expect("the referenced object exists")
    .1;
  let start = body.find("stream\n").expect("a stream opens") + "stream\n".len();
  let end = body[start..].find("\nendstream").expect("a stream closes") + start;
  body[start..end].to_owned()
}

/// The points the content stream draws, as `(x, y)` in points: every coordinate pair a `m` or `l`
/// operator moves to, in the order the stream names them.
fn drawn_points(stream: &str) -> Vec<(f64, f64)> {
  let mut numbers: Vec<f64> = Vec::new();
  let mut points = Vec::new();
  for token in stream.split_whitespace() {
    match token {
      "m" | "l" => {
        let count = numbers.len();
        points.push((numbers[count - 2], numbers[count - 1]));
      }
      _ => {
        if let Ok(value) = token.parse::<f64>() {
          numbers.push(value);
        }
      }
    }
  }
  points
}

/// The byte offset of every object in the file's cross-reference table, in object-number order,
/// plus the `startxref` offset the trailer names.
fn xref_table(text: &str) -> (usize, Vec<usize>) {
  let startxref_label = "startxref\n";
  let startxref_at = text
    .rfind(startxref_label)
    .expect("the trailer names its xref");
  let startxref: usize = text[startxref_at + startxref_label.len()..]
    .lines()
    .next()
    .expect("a startxref value")
    .parse()
    .expect("startxref is a number");

  let xref_at = text.find("xref\n0 ").expect("the xref table opens with a count");
  let count_line_end = xref_at + "xref\n".len();
  let count: usize = text[count_line_end..]
    .lines()
    .next()
    .expect("a count line")
    .strip_prefix("0 ")
    .expect("the free entry precedes the objects")
    .trim()
    .parse()
    .expect("the count is a number");

  let entries_start = text[count_line_end..]
    .lines()
    .next()
    .map(|line| count_line_end + line.len() + 1)
    .expect("the entries follow the count");
  // The first entry is the free object 0; the offsets collected are the objects' own.
  let offsets = text[entries_start..]
    .lines()
    .skip(1)
    .take(count - 1)
    .map(|line| line[..10].trim().parse::<usize>().expect("an offset entry"))
    .collect();
  (startxref, offsets)
}

/// Asserts the `extent` a page draws spans the object's `bounds` within 0.1 mm on every side.
fn assert_spans(bounds: (f64, f64, f64, f64), points: &[(f64, f64)]) {
  let pt_per_mm = 72.0 / 25.4;
  assert!(points.len() >= 2, "the page draws geometry, not nothing");
  let x: Vec<f64> = points.iter().map(|(x, _)| x / pt_per_mm).collect();
  let y: Vec<f64> = points.iter().map(|(_, y)| y / pt_per_mm).collect();
  let drawn = (
    x.iter().cloned().fold(f64::INFINITY, f64::min),
    y.iter().cloned().fold(f64::INFINITY, f64::min),
    x.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    y.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
  );
  for (axis, read, want) in [
    ("x min", drawn.0, bounds.0),
    ("y min", drawn.1, bounds.1),
    ("x max", drawn.2, bounds.2),
    ("y max", drawn.3, bounds.3),
  ] {
    assert!(
      (read - want).abs() <= 0.1,
      "drawn {axis} {read} matches the object's {want} within 0.1 mm"
    );
  }
}

// ---------------------------------------------------------------------------------------------
// The criterion: two objects, two pages, geometry within 0.1 mm.
// ---------------------------------------------------------------------------------------------

/// 148 T2 (S3 · G-EXP-04): two objects — two toolpaths with different geometry — print as a
/// two-page PDF whose page one carries the first toolpath's geometry and bounds and page two the
/// second's, each within 0.1 mm, and whose bytes open in a reader outside.
#[test]
fn two_objects_print_two_pages_whose_geometry_matches_each_bounds_within_a_tenth() {
  // Toolpath one: a rectangle at (10, 10)-(40, 30). Toolpath two: a drill of diameter 8 at (5, 5),
  // whose page is the circle it cuts, spanning (1, 1)-(9, 9).
  let document = document(
    vec![
      toolpath("TP1", "Top", &["E1"]),
      toolpath("TP2", "Hole", &["E2"]),
    ],
    vec![
      layer(
        "top",
        vec![contour_entity("E1", rectangle(10.0, 10.0, 30.0, 20.0))],
      ),
      layer("drill", vec![drill_entity("E2", Point2::new(5.0, 5.0), 8.0)]),
    ],
  );
  let text = export(&document);

  // It is a PDF: the header the readers require and the end-of-file marker they stop at.
  assert!(
    text.starts_with("%PDF"),
    "the file starts with the PDF header: {text}"
  );
  assert!(
    text.trim_end().ends_with("%%EOF"),
    "the file ends with %%EOF"
  );
  // The `Pages` tree also spells `/Type /Pages`, so the page objects are counted through the
  // `/Parent` key only a page object carries.
  assert_eq!(
    text.matches("/Type /Page /Parent").count(),
    2,
    "two objects print two pages: {text}"
  );

  // The xref table a reader outside uses: its `startxref` lands on the table, and every object
  // offset lands exactly on that object's header.
  let (startxref, offsets) = xref_table(&text);
  assert!(
    text[startxref..].starts_with("xref"),
    "startxref points at the xref table"
  );
  assert_eq!(offsets.len(), 6, "catalog, pages and two page pairs");
  for (position, offset) in offsets.iter().enumerate() {
    let header = format!("{} 0 obj", position + 1);
    assert!(
      text[*offset..].starts_with(&header),
      "offset {offset} points at {header}"
    );
  }

  // Each page carries its object's bounds as its MediaBox, in points, and draws geometry that
  // spans the same bounds within 0.1 mm — the comparison the criterion makes, read from the
  // coordinates the stream would draw.
  let pages = page_objects(&text);
  assert_eq!(pages.len(), 2);
  let pt_per_mm = 72.0 / 25.4;
  let want_boxes = [
    [10.0, 10.0, 40.0, 30.0],
    [1.0, 1.0, 9.0, 9.0],
  ];
  let want_bounds = [(10.0, 10.0, 40.0, 30.0), (1.0, 1.0, 9.0, 9.0)];
  for (page, (box_want, bounds_want)) in pages
    .iter()
    .zip(want_boxes.iter().zip(want_bounds.iter()))
  {
    let read = media_box(page);
    for (read, want) in read.iter().zip(box_want.iter()) {
      assert!(
        (read - want * pt_per_mm).abs() < 0.01,
        "the page's MediaBox is the object's bounds in points: {read} vs {}",
        want * pt_per_mm
      );
    }
    let stream = content_stream(&text, page);
    assert_spans(*bounds_want, &drawn_points(&stream));
  }
}

/// The same document prints to the same bytes: a diff between two prints means the document
/// changed, never the writer.
#[test]
fn the_print_is_deterministic() {
  let document = document(
    vec![
      toolpath("TP1", "Top", &["E1"]),
      toolpath("TP2", "Hole", &["E2"]),
    ],
    vec![
      layer(
        "top",
        vec![contour_entity("E1", rectangle(10.0, 10.0, 30.0, 20.0))],
      ),
      layer("drill", vec![drill_entity("E2", Point2::new(5.0, 5.0), 8.0)]),
    ],
  );
  assert_eq!(pdf::export(&document), pdf::export(&document));
}

/// A document with nothing to print is refused by name rather than written as an empty or one-page
/// file that pretends otherwise.
#[test]
fn a_document_without_toolpaths_is_refused_by_name() {
  let error = pdf::export(&document(vec![], vec![layer("top", vec![])]))
    .expect_err("nothing to print is a refusal");
  match &error {
    ExportError::Refused { format, reason } => {
      assert_eq!(format, &"pdf");
      assert!(reason.contains("toolpath"), "the reason names the gap: {reason}");
    }
  }
}

/// A toolpath naming an entity the document does not hold is refused naming both, never printed as
/// a page of nothing.
#[test]
fn a_toolpath_naming_a_missing_entity_is_refused_naming_both() {
  let document = document(
    vec![toolpath("TP1", "Top", &["absent"])],
    vec![layer(
      "top",
      vec![contour_entity("E1", rectangle(10.0, 10.0, 30.0, 20.0))],
    )],
  );
  let error = pdf::export(&document).expect_err("a missing entity is a refusal");
  match &error {
    ExportError::Refused { format, reason } => {
      assert_eq!(format, &"pdf");
      assert!(reason.contains("TP1"), "the toolpath is named: {reason}");
      assert!(reason.contains("absent"), "the entity is named: {reason}");
    }
  }
}

/// A slot prints as the stadium it is: the geometry spans the slot's own bounds within 0.1 mm.
#[test]
fn a_slot_prints_as_its_stadium_within_the_bounds() {
  let slot = Entity {
    id: "E2".to_owned(),
    kind: EntityKind::Slot {
      start: Point2::new(5.0, 5.0),
      end: Point2::new(15.0, 5.0),
      width: Length::from_mm(4.0),
    },
    source: Provenance::default(),
  };
  let document = document(
    vec![toolpath("TP1", "Cut", &["E2"])],
    vec![layer("top", vec![slot])],
  );
  let text = export(&document);
  let pages = page_objects(&text);
  assert_eq!(pages.len(), 1);
  // The stadium of a slot from (5, 5) to (15, 5) of width 4 spans x 5-15 and y 3-7: the radius
  // widens the slot across its travel, never along it.
  let stream = content_stream(&text, &pages[0]);
  assert_spans((5.0, 3.0, 15.0, 7.0), &drawn_points(&stream));
}
