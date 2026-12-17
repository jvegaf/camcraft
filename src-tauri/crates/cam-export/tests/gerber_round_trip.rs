//! Gerber round-trip: export contours as RS-274X, parse with `cam-gerber`, image, and compare
//! geometry within tolerance (E5.5 acceptance).

use cam_export::{export_bytes, gerber, Format};
use cam_geom::{Contour, Point2, TolerancePolicy, Vertex};
use cam_model::{Document, Entity, EntityKind, Job, Layer, LayerRole, Provenance, Side};

const TOL: TolerancePolicy = TolerancePolicy::uniform(1.0e-3);

fn document_with_contours(contours: Vec<Contour>) -> Document {
  let mut document = Document::new(Job::default_sheet());
  document.layers.push(Layer {
    id: "copper".to_string(),
    name: "copper".to_string(),
    role: LayerRole::Outline,
    side: Side::Top,
    color: "#000".to_string(),
    visible: true,
    apertures: Vec::new(),
    source: Provenance::default(),
    entities: contours
      .into_iter()
      .enumerate()
      .map(|(i, contour)| Entity {
        id: format!("e{i}"),
        kind: EntityKind::Contour { contour },
        source: Provenance::default(),
      })
      .collect(),
  });
  document
}

fn sample(contours: &[Contour]) -> Vec<Vec<Point2>> {
  contours
    .iter()
    .map(|c| c.tessellate(TOL).to_vec())
    .collect()
}

fn framed(contours: &[Contour]) -> Vec<Vec<Point2>> {
  let sampled = sample(contours);
  let mut min = Point2::new(f64::INFINITY, f64::INFINITY);
  for pts in &sampled {
    for p in pts {
      min = Point2::new(min.x.min(p.x), min.y.min(p.y));
    }
  }
  sampled
    .into_iter()
    .map(|pts| {
      pts
        .into_iter()
        .map(|p| Point2::new(p.x - min.x, p.y - min.y))
        .collect()
    })
    .collect()
}

fn nearest(from: Point2, to: &[Point2]) -> f64 {
  if to.is_empty() {
    return f64::INFINITY;
  }
  let mut best = f64::INFINITY;
  for i in 0..to.len() {
    let a = to[i];
    let b = to[(i + 1) % to.len()];
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len2 = abx * abx + aby * aby;
    let t = if len2 <= 0.0 {
      0.0
    } else {
      (((from.x - a.x) * abx + (from.y - a.y) * aby) / len2).clamp(0.0, 1.0)
    };
    let px = a.x + t * abx;
    let py = a.y + t * aby;
    let d = ((from.x - px).powi(2) + (from.y - py).powi(2)).sqrt();
    if d < best {
      best = d;
    }
  }
  best
}

fn assert_same_shape(written: &[Contour], read: &[Contour], what: &str) {
  assert_eq!(written.len(), read.len(), "{what}: contour count");
  let w = framed(written);
  let r = framed(read);
  for (i, (wp, rp)) in w.iter().zip(r.iter()).enumerate() {
    for p in wp {
      let d = nearest(*p, rp);
      assert!(
        d <= TOL.epsilon * 2.0,
        "{what}/{i}: written point {p:?} is {d:.4}mm from read shape"
      );
    }
    for p in rp {
      let d = nearest(*p, wp);
      assert!(
        d <= TOL.epsilon * 2.0,
        "{what}/{i}: read point {p:?} is {d:.4}mm from written shape"
      );
    }
  }
}

fn round_trip_contours(contours: &[Contour]) -> Vec<Contour> {
  let bytes = gerber::export_contours(contours).expect("export");
  let text = String::from_utf8(bytes).expect("utf8");
  let parsed = cam_gerber::parse(&text).expect("parse");
  let (region, _skipped) = parsed.image_reporting(TOL).expect("image");
  region.boundaries
}

#[test]
fn rectangle_round_trips_through_gerber() {
  let rect = cam_geom::primitive::rectangle(Point2::new(0.0, 0.0), 40.0, 25.0).expect("rect");
  let read = round_trip_contours(std::slice::from_ref(&rect));
  assert_same_shape(&[rect], &read, "rectangle");
}

#[test]
fn circle_round_trips_through_gerber() {
  let circle = cam_geom::primitive::circle(Point2::new(10.0, 10.0), 5.0).expect("circle");
  let read = round_trip_contours(std::slice::from_ref(&circle));
  assert_same_shape(&[circle], &read, "circle");
}

#[test]
fn contour_with_arc_round_trips_through_gerber() {
  let contour = Contour::new(
    vec![
      Vertex::new(Point2::new(0.0, 0.0), 0.0),
      Vertex::new(
        Point2::new(20.0, 0.0),
        (std::f64::consts::FRAC_PI_2 / 4.0).tan(),
      ),
      Vertex::new(Point2::new(20.0, 20.0), 0.0),
    ],
    true,
  )
  .expect("contour");
  let read = round_trip_contours(std::slice::from_ref(&contour));
  assert_same_shape(&[contour], &read, "mixed arc contour");
}

#[test]
fn document_export_gerber_round_trips() {
  let rect = cam_geom::primitive::rectangle(Point2::new(0.0, 0.0), 30.0, 20.0).expect("rect");
  let circle = cam_geom::primitive::circle(Point2::new(50.0, 10.0), 8.0).expect("circle");
  let doc = document_with_contours(vec![rect.clone(), circle.clone()]);
  let bytes = export_bytes(&doc, Format::Gerber).expect("export");
  let text = String::from_utf8(bytes).expect("utf8");
  let parsed = cam_gerber::parse(&text).expect("parse");
  let region = parsed.image(TOL).expect("image");
  assert_same_shape(&[rect, circle], &region.boundaries, "document gerber");
}

// ---------------------------------------------------------------------------------------------
// S12 · G-EXP-14 — an imported Gerber exports its aperture table and its flashes
// ---------------------------------------------------------------------------------------------

/// A directory of this test's own, removed before the test returns.
struct Scratch(std::path::PathBuf);

impl Scratch {
  fn new(name: &str) -> Self {
    let dir = std::env::temp_dir().join(format!(
      "cam-export-gerber-{name}-{}",
      std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    Self(dir)
  }

  fn write(&self, name: &str, contents: &str) -> std::path::PathBuf {
    let path = self.0.join(name);
    std::fs::write(&path, contents).expect("write the scratch gerber");
    path
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = std::fs::remove_dir_all(&self.0);
  }
}

/// Three standard apertures and twelve flashes, four of each aperture, every flash disjoint.
const THREE_APERTURES_TWELVE_FLASHES: &str = "\
%FSLAX46Y46*%
%MOMM*%
%TF.FileFunction,Copper,L1,Top*%
%LPD*%
%ADD10C,1.000000*%
%ADD11R,2.000000X1.000000*%
%ADD12C,0.500000*%
G01*
D10*
X10000000Y10000000D03*
X20000000Y10000000D03*
X30000000Y10000000D03*
X40000000Y10000000D03*
D11*
X10000000Y20000000D03*
X20000000Y20000000D03*
X30000000Y20000000D03*
X40000000Y20000000D03*
D12*
X10000000Y30000000D03*
X20000000Y30000000D03*
X30000000Y30000000D03*
X40000000Y30000000D03*
M02*
";

/// The points of `written` all lie on `read` and the points of `read` all lie on `written`, each
/// within `tolerance` millimetres. Both sets are framed to their own lower-left corner first, because
/// a document import places its geometry at a margin; the framing translates the whole set, so the
/// relative position of a flash and its region is still compared. Boundaries are matched by shape and
/// not by index: a region builder is free to emit the same boundaries in another order.
fn assert_coincident(written: &[Contour], read: &[Contour], what: &str, tolerance: f64) {
  assert_eq!(written.len(), read.len(), "{what}: boundary count");
  let w = framed(written);
  let r = framed(read);
  let nearest_any = |point: Point2, shapes: &[Vec<Point2>]| {
    shapes
      .iter()
      .map(|shape| nearest(point, shape))
      .fold(f64::INFINITY, f64::min)
  };
  for (i, shape) in w.iter().enumerate() {
    for p in shape {
      let d = nearest_any(*p, &r);
      assert!(
        d <= tolerance,
        "{what}/{i}: written point {p:?} is {d:.6}mm from the read shape"
      );
    }
  }
  for (i, shape) in r.iter().enumerate() {
    for p in shape {
      let d = nearest_any(*p, &w);
      assert!(
        d <= tolerance,
        "{what}/{i}: read point {p:?} is {d:.6}mm from the written shape"
      );
    }
  }
}

/// S12 · `G-EXP-14`: a document imported from a file with three apertures and twelve flashes exports
/// a Gerber whose text declares exactly three `%ADD` and twelve `D03`, and whose imaged regions
/// coincide with the original's within 1e-3 mm.
///
/// The source is built inline (the repository's `fixtures/` are read-only and carry no such file) and
/// goes through the real reader: `cam-import` images the flashes into contours and keeps the
/// aperture table, and `cam-export` writes the document back. The imaged comparison is the honest
/// acceptance a writer can have: the exported file is parsed again and both images are compared as
/// shapes.
#[test]
fn an_imported_three_aperture_twelve_flash_layer_exports_three_adds_and_twelve_d03s() {
  let scratch = Scratch::new("apertures");
  let source = scratch.write("inline.gbr", THREE_APERTURES_TWELVE_FLASHES);
  let import = cam_import::import_artifact(&source, &cam_import::ImportOptions::default())
    .expect("the inline source imports");
  let document = import.document;

  let bytes = export_bytes(&document, Format::Gerber).expect("export");
  let text = String::from_utf8(bytes).expect("utf8");
  let adds = text.lines().filter(|line| line.starts_with("%ADD")).count();
  let flashes = text.matches("D03*").count();
  assert_eq!(adds, 3, "three apertures are declared: {text}");
  assert_eq!(flashes, 12, "twelve flashes are stamped: {text}");

  let original = cam_gerber::parse(THREE_APERTURES_TWELVE_FLASHES).expect("parse the source");
  let original = original.image(TOL).expect("image the source");
  let exported = cam_gerber::parse(&text).expect("the exported file parses");
  let exported = exported.image(TOL).expect("image the export");
  assert_coincident(
    &original.boundaries,
    &exported.boundaries,
    "apertures and flashes",
    TOL.epsilon,
  );
}
