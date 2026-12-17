//! The document printed to PDF: one page per object, no new dependency.
//!
//! # What an object is, and what each page carries
//!
//! The document's print objects are its **toolpaths** (148 T2, S3 · G-EXP-04): a toolpath is the
//! unit the operator works in — one machining operation bound to its geometry — so one page per
//! toolpath is one page per object, and a document with two toolpaths prints two pages. A page
//! draws the geometry the toolpath is computed from: the contours of the entities it names, with a
//! drill drawn as the circle it cuts and a slot as the stadium it is, so every kind of toolpath
//! prints instead of the drilling ones refusing. The bounds the criterion holds the pages to are
//! the union of that geometry's own exact per-segment bounds.
//!
//! # The PDF is written by hand, in points, y-up
//!
//! PDF user space is y-up, like the document's millimetres, so the map is one scale and no
//! reflection: a document point `(x, y)` is drawn at `(x, y) · 72/25.4` pt. Each page's `MediaBox`
//! is the object's own bounds in points, so the page *is* the bounds; the geometry is sampled at
//! the kernel's canonical chord error (`0.01` mm, the strictest tolerance this kernel uses) into
//! the `m`/`l` polyline the stream draws, which keeps every drawn coordinate within `0.01` mm of
//! the bounds — an order of magnitude inside the `0.1` mm the criterion allows. Only a page whose
//! object has no extent along an axis (a single straight segment, a point) is widened
//! symmetrically to the smallest page a PDF may carry; the geometry itself is never moved.
//!
//! The file is assembled by hand — header, catalog, page tree, one page object and one content
//! stream per object, cross-reference table, trailer — because a print out of this app needs no
//! fonts, images or compression, and every external crate that writes PDFs would add a dependency
//! to the binary for bytes this small. The cross-reference offsets are measured against the real
//! bytes, so a reader outside can open the file: that property is pinned by the writer's own
//! tests, which parse the table back.
//!
//! # What a print cannot carry
//!
//! A toolpath naming an entity the document does not hold, or one whose geometry has no drawable
//! contour (a non-finite coordinate, a drill of no diameter, a slot whose stadium cannot be built)
//! is **refused** naming the toolpath, the entity and the layer — the crate's own rule that a
//! lossy approximation the caller never asked for is not written.

use cam_geom::{primitive, Bounds, Contour, TolerancePolicy};
use cam_model::{Document, Entity, EntityKind, Layer};

use crate::ExportError;

/// The format name every error in this module carries.
const FORMAT: &str = "pdf";

/// The point, in millimetres: PDF user space is measured in points, `72` to the inch.
const PT_PER_MM: f64 = 72.0 / 25.4;

/// The smallest page extent, in millimetres, along an axis the object's geometry does not span.
///
/// A PDF page needs a positive width and height, so a straight line — whose bounds have no height —
/// still needs a page to be drawn on. The box is widened symmetrically, so the geometry stays in
/// the middle of it and never moves.
const MINIMUM_PAGE_EXTENT: f64 = 1.0;

/// The stroke width of every drawn contour, in points. A print is read on paper, where hairlines
/// vanish; half a point reads at every scale.
const LINE_WIDTH: f64 = 0.5;

/// Export `document` as the PDF its print is.
///
/// The bytes depend on the document and on nothing else: toolpaths in document order, one page and
/// one content stream each, and numbers in their fixed three-decimal point form, so two prints of
/// one document are equal.
pub fn export(document: &Document) -> Result<Vec<u8>, ExportError> {
  let pages = collect_pages(document)?;
  if pages.is_empty() {
    return Err(refused(
      "the document holds no toolpath, so there is nothing to print",
    ));
  }
  let mut file = File::new();
  // Object 1: the catalog, rooted at the single page tree object 2.
  file.object(
    1,
    "<< /Type /Catalog /Pages 2 0 R >>",
  );
  // Object 2: the page tree, one kid per printed object.
  let kids: Vec<String> = (0..pages.len())
    .map(|page| format!("{} 0 R", 3 + 2 * page))
    .collect();
  file.object(
    2,
    &format!(
      "<< /Type /Pages /Kids [{}] /Count {} >>",
      kids.join(" "),
      pages.len()
    ),
  );
  for (index, page) in pages.iter().enumerate() {
    let page_object = 3 + 2 * index;
    let content_object = 4 + 2 * index;
    file.object(
      page_object,
      &format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [{}] /Resources << >> /Contents {content_object} 0 R >>",
        media_box(&page.bounds)
      ),
    );
    let stream = content_stream(page);
    file.object(
      content_object,
      &format!(
        "<< /Length {} >>\nstream\n{}\nendstream",
        stream.len(),
        stream
      ),
    );
  }
  file.finish();
  Ok(file.bytes)
}

/// The geometry of one printed object: its exact bounds and the contours a page draws.
struct PageGeometry {
  /// The union of the contours' own bounds, in millimetres.
  bounds: Bounds,
  /// The contours to draw, one per entity the toolpath names.
  contours: Vec<Contour>,
}

/// Collect one page per toolpath, in document order.
///
/// Every refusal happens here, before a byte of the file exists, the way every other writer in
/// this crate refuses before it writes.
fn collect_pages(document: &Document) -> Result<Vec<PageGeometry>, ExportError> {
  let mut pages = Vec::with_capacity(document.toolpaths.len());
  for toolpath in &document.toolpaths {
    if toolpath.entity_ids.is_empty() {
      return Err(refused(format!(
        "toolpath {:?} names no entity, so it has no geometry to print",
        toolpath.id
      )));
    }
    let mut bounds = Bounds::empty();
    let mut contours = Vec::with_capacity(toolpath.entity_ids.len());
    for entity_id in &toolpath.entity_ids {
      let Some((layer, entity)) = entity_with_layer(document, entity_id) else {
        return Err(refused(format!(
          "toolpath {:?} names entity {:?}, which the document does not hold",
          toolpath.id, entity_id
        )));
      };
      let contour = entity_contour(&layer.id, entity)?;
      for vertex in contour.vertices() {
        let finite =
          vertex.point.x.is_finite() && vertex.point.y.is_finite() && vertex.bulge.is_finite();
        if !finite {
          return Err(refused(format!(
            "entity {:?} on layer {:?} carries a coordinate or a bulge that is not a finite \
             number, which the print cannot place",
            entity.id, layer.id
          )));
        }
      }
      bounds = bounds.union(contour.bounds());
      contours.push(contour);
    }
    if bounds.is_empty() {
      return Err(refused(format!(
        "toolpath {:?} carries no drawable geometry, so it has no page to print on",
        toolpath.id
      )));
    }
    pages.push(PageGeometry { bounds, contours });
  }
  Ok(pages)
}

/// The entity named `id` together with the layer that holds it, for refusals that name both.
fn entity_with_layer<'a>(document: &'a Document, id: &str) -> Option<(&'a Layer, &'a Entity)> {
  document.layers.iter().find_map(|layer| {
    layer
      .entities
      .iter()
      .find(|entity| entity.id == id)
      .map(|entity| (layer, entity))
  })
}

/// The contour one entity prints as: itself, or the circle or stadium the entity is.
fn entity_contour(layer_id: &str, entity: &Entity) -> Result<Contour, ExportError> {
  match &entity.kind {
    EntityKind::Contour { contour } => Ok(contour.clone()),
    EntityKind::Drill { center, diameter } => {
      let radius = diameter.mm() / 2.0;
      if !(radius > 0.0 && radius.is_finite()) {
        return Err(refused(format!(
          "entity {:?} on layer {:?} is a drill whose diameter is not a finite positive number, \
           which the print cannot draw",
          entity.id, layer_id
        )));
      }
      primitive::circle(*center, radius).map_err(|error| {
        refused(format!(
          "entity {:?} on layer {:?} is a drill whose circle cannot be drawn: {error}",
          entity.id, layer_id
        ))
      })
    }
    EntityKind::Slot { start, end, width } => {
      let radius = width.mm() / 2.0;
      if !(radius > 0.0 && radius.is_finite()) {
        return Err(refused(format!(
          "entity {:?} on layer {:?} is a slot whose width is not a finite positive number, \
           which the print cannot draw",
          entity.id, layer_id
        )));
      }
      crate::svg::slot_contour(*start, *end, radius).ok_or_else(|| {
        refused(format!(
          "entity {:?} on layer {:?} is a slot whose stadium cannot be built from its endpoints \
           and width, and omitting it would lose geometry the document holds",
          entity.id, layer_id
        ))
      })
    }
  }
}

/// The page box for `bounds`, as `[x0 y0 x1 y1]` in points.
///
/// The box is the bounds themselves; only an axis the geometry does not span is widened
/// symmetrically to the smallest page a PDF may carry, so the geometry stays where it is.
fn media_box(bounds: &Bounds) -> String {
  let mut min = bounds.min;
  let mut max = bounds.max;
  if max.x - min.x < MINIMUM_PAGE_EXTENT {
    let center = (min.x + max.x) / 2.0;
    min.x = center - MINIMUM_PAGE_EXTENT / 2.0;
    max.x = center + MINIMUM_PAGE_EXTENT / 2.0;
  }
  if max.y - min.y < MINIMUM_PAGE_EXTENT {
    let center = (min.y + max.y) / 2.0;
    min.y = center - MINIMUM_PAGE_EXTENT / 2.0;
    max.y = center + MINIMUM_PAGE_EXTENT / 2.0;
  }
  format!(
    "{:.3} {:.3} {:.3} {:.3}",
    min.x * PT_PER_MM,
    min.y * PT_PER_MM,
    max.x * PT_PER_MM,
    max.y * PT_PER_MM
  )
}

/// The content stream one page draws: its contours sampled at the kernel's canonical chord error
/// into `m`/`l` polylines, stroked once each.
///
/// The coordinates are the document's own points — PDF user space is y-up like the millimetres —
/// written in fixed three-decimal form, which is finer than the `0.01` mm sampling error by a
/// factor of three and keeps two prints of one document byte-equal.
fn content_stream(page: &PageGeometry) -> String {
  let mut stream = String::new();
  stream.push_str(&format!("{:.3} w\n", LINE_WIDTH));
  for contour in &page.contours {
    let points = contour.tessellate(TolerancePolicy::standard());
    for (index, point) in points.iter().enumerate() {
      let operator = if index == 0 { " m\n" } else { " l\n" };
      stream.push_str(&format!(
        "{:.3} {:.3}{}",
        point.x * PT_PER_MM,
        point.y * PT_PER_MM,
        operator
      ));
    }
    stream.push_str("S\n");
  }
  stream
}

/// The PDF file under assembly: the bytes so far and the byte offset of every object written.
struct File {
  /// The bytes so far.
  bytes: Vec<u8>,
  /// The offset of object `n`'s header, indexed by `n - 1`.
  offsets: Vec<usize>,
}

impl File {
  /// A file opened on the header every reader starts at, followed by a comment line. The spec's
  /// binary marker is optional and this file is deliberately pure ASCII — no fonts, no images, no
  /// compressed streams — so every offset is also a character offset and the tests can read the
  /// table back with plain string indices.
  fn new() -> Self {
    let bytes = b"%PDF-1.4\n% Camcraft PDF print\n".to_vec();
    Self {
      bytes,
      offsets: Vec::new(),
    }
  }

  /// Write object `number` with the dictionary body `body`, recording its offset.
  fn object(&mut self, number: usize, body: &str) {
    debug_assert_eq!(self.offsets.len() + 1, number, "objects are written in order");
    self.offsets.push(self.bytes.len());
    self.bytes
      .extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
  }

  /// Close the file: the cross-reference table measured against the real bytes, the trailer rooted
  /// at the catalog, and the end-of-file marker.
  fn finish(&mut self) {
    let count = self.offsets.len() + 1;
    let xref_offset = self.bytes.len();
    let mut table = format!("xref\n0 {count}\n");
    table.push_str("0000000000 65535 f\r\n");
    for offset in &self.offsets {
      table.push_str(&format!("{offset:010} 00000 n\r\n"));
    }
    self.bytes.extend_from_slice(table.as_bytes());
    self.bytes.extend_from_slice(
      format!(
        "trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
      )
      .as_bytes(),
    );
  }
}

/// A refusal in this module's format.
fn refused(reason: impl Into<String>) -> ExportError {
  ExportError::refused(FORMAT, reason)
}
