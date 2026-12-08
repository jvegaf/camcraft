//! Behaviour tests for the import spine: format detection, the report and document assembly (M3
//! A1–A3, A14).

use std::path::Path;

use cam_geom::{primitive, Contour, Point2};
use cam_import::{
  detect, import_into_document, into_document, into_document_with, Format, ImportError,
  ImportOptions, ImportReport, Imported, ImportedLayer, PLACEMENT_MARGIN,
};

fn report_with_counts() -> ImportReport {
  let mut report = ImportReport::new("dxf", 0.01);
  report.count("LINE", 4);
  report.count("LWPOLYLINE", 2);
  report.flatten(3);
  report.unit_scale = 25.4;
  report.contours = 6;
  report.skip(
    "TEXT",
    "text is not vector geometry",
    Some("line 412".into()),
  );
  report.warn("no $INSUNITS: millimetres assumed");
  report
}

#[test]
fn the_extension_decides_the_format_first() {
  for (name, format) in [
    ("part.dxf", Format::Dxf),
    ("PART.DXF", Format::Dxf),
    ("logo.svg", Format::Svg),
  ] {
    assert_eq!(
      detect(Path::new(name), b"ignored").expect("detect"),
      format,
      "{name}"
    );
  }
}

#[test]
fn content_signatures_identify_a_format_with_no_known_extension() {
  let cases: [(&str, &[u8], Format); 2] = [
    ("logo", b"<?xml version=\"1.0\"?>\n<svg/>", Format::Svg),
    ("drawing", b"0\nSECTION\n2\nENTITIES\n0\nEOF\n", Format::Dxf),
  ];
  for (name, bytes, format) in cases {
    assert_eq!(
      detect(Path::new(name), bytes).expect("detect"),
      format,
      "{name}"
    );
  }
}

#[test]
fn an_unreadable_format_is_refused_naming_the_supported_set() {
  let error = detect(Path::new("part.dwg"), b"whatever").expect_err("refused");
  assert_eq!(
    error,
    ImportError::Unsupported {
      extension: "dwg".into(),
      supported: cam_import::SUPPORTED_EXTENSIONS,
    }
  );
  assert_eq!(
    error.to_string(),
    "unsupported format dwg; supported formats are dxf, svg"
  );
}

#[test]
fn a_file_with_no_extension_and_no_signature_is_refused() {
  let error = detect(Path::new("noext"), b"just words").expect_err("refused");
  assert!(matches!(
    error,
    ImportError::Unsupported { ref extension, .. } if extension == "<none>"
  ));
}

#[test]
fn the_report_renders_the_same_text_every_time() {
  let rendered = report_with_counts().render();
  let expected = [
    "format: dxf",
    "tolerance: 0.010 mm",
    "unit scale: 25.400000",
    "contours: 6",
    "flattened curves: 3",
    "sources: LINE=4 LWPOLYLINE=2",
    "skipped: 1",
    "  - TEXT at line 412: text is not vector geometry",
    "warnings:",
    "  - no $INSUNITS: millimetres assumed",
    "",
  ]
  .join("\n");
  assert_eq!(rendered, expected);
  assert_eq!(rendered, report_with_counts().render());
  assert!(ImportReport::new("svg", 0.01)
    .render()
    .contains("sources: none\nskipped: 0\n"));
}

#[test]
fn assembly_places_the_geometry_with_its_margin_and_mints_ordered_ids() {
  let imported = Imported {
    format: Format::Dxf,
    layers: vec![
      ImportedLayer {
        name: "OUTSIDE".into(),
        contours: vec![
          primitive::rectangle(Point2::new(50.0, 40.0), 100.0, 50.0).expect("rect"),
          primitive::circle(Point2::new(80.0, 60.0), 5.0).expect("circle"),
        ],
      },
      ImportedLayer {
        name: "HOLES".into(),
        contours: vec![primitive::circle(Point2::new(120.0, 70.0), 2.0).expect("circle")],
      },
    ],
    report: ImportReport::new("dxf", 0.01),
    source_name: None,
  };

  let document = into_document(&imported, None).expect("document");
  assert_eq!(document.layers.len(), 2);
  assert_eq!(document.layers[0].id, "OUTSIDE");
  assert_eq!(document.layers[0].role, cam_model::LayerRole::Outline);
  assert_eq!(document.layers[1].id, "HOLES");
  assert_eq!(document.layers[1].role, cam_model::LayerRole::Keepout);
  let ids: Vec<&str> = document
    .entities()
    .map(|entity| entity.id.as_str())
    .collect();
  assert_eq!(ids, vec!["E1", "E2", "E3"]);

  // The bounds start at the margin, and the job is the bounds plus a margin on each side.
  let bounds = document
    .layers
    .iter()
    .flat_map(|layer| layer.entities.iter())
    .filter_map(|entity| entity.kind.as_contour())
    .fold(cam_geom::Bounds::empty(), |bounds, contour| {
      bounds.union(contour.bounds())
    });
  assert!((bounds.min.x - PLACEMENT_MARGIN).abs() < 1e-9);
  assert!((bounds.min.y - PLACEMENT_MARGIN).abs() < 1e-9);
  assert!((document.board.width.mm() - (bounds.width() + 2.0 * PLACEMENT_MARGIN)).abs() < 1e-9);
  assert!((document.board.height.mm() - (bounds.height() + 2.0 * PLACEMENT_MARGIN)).abs() < 1e-9);
}

#[test]
fn a_single_layer_import_keeps_every_contour_in_one_named_layer() {
  let imported = Imported {
    format: Format::Svg,
    layers: vec![
      ImportedLayer {
        name: "a".into(),
        contours: vec![primitive::circle(Point2::ORIGIN, 1.0).expect("circle")],
      },
      ImportedLayer {
        name: "b".into(),
        contours: vec![primitive::circle(Point2::new(10.0, 0.0), 1.0).expect("circle")],
      },
    ],
    report: ImportReport::new("svg", 0.01),
    source_name: None,
  };

  let document = into_document(&imported, Some("Imported")).expect("document");
  assert_eq!(document.layers.len(), 1);
  assert_eq!(document.layers[0].id, "Imported");
  assert_eq!(document.layers[0].entities.len(), 2);
}

#[test]
fn the_default_tolerance_is_one_hundredth_of_a_millimetre() {
  assert_eq!(ImportOptions::default().tolerance, 0.01);
}

/// A contour is comparable when we round-trip it through the format that stores it.
#[test]
fn an_imported_contour_survives_its_document_round_trip() {
  let contour: Contour = primitive::circle(Point2::new(5.0, 5.0), 2.5).expect("circle");
  let text = serde_json::to_string(&contour).expect("serialise");
  let back: Contour = serde_json::from_str(&text).expect("deserialise");
  assert_eq!(contour, back);
}

#[test]
fn imported_layers_are_named_from_source_file_stem_and_collisions_are_deterministic() {
  let imported = Imported {
    format: Format::Dxf,
    layers: vec![
      ImportedLayer {
        name: "OUTSIDE".into(),
        contours: vec![primitive::rectangle(Point2::new(50.0, 40.0), 100.0, 50.0).expect("rect")],
      },
      ImportedLayer {
        name: "HOLES".into(),
        contours: vec![primitive::circle(Point2::new(120.0, 70.0), 2.0).expect("circle")],
      },
    ],
    report: ImportReport::new("dxf", 0.01),
    source_name: Some("top.gbr".to_owned()),
  };

  let document = into_document(&imported, None).expect("document");
  assert_eq!(document.layers[0].name, "top");
  assert_eq!(document.layers[1].name, "top (2)");
  // ids keep their existing source-layer-based scheme
  assert_eq!(document.layers[0].id, "OUTSIDE");
  assert_eq!(document.layers[1].id, "HOLES");
}

#[test]
fn import_bytes_carries_source_name_and_into_document_uses_file_stem() {
  let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="0" y="0" width="10" height="10"/></svg>"#;
  let imported =
    cam_import::import_bytes("top.svg", svg, &ImportOptions::default()).expect("import");
  assert_eq!(imported.source_name.as_deref(), Some("top.svg"));
  let document = into_document(&imported, None).expect("document");
  assert_eq!(document.layers[0].name, "top");
}

#[test]
fn single_layer_import_uses_the_explicit_name() {
  let imported = Imported {
    format: Format::Svg,
    layers: vec![ImportedLayer {
      name: "a".into(),
      contours: vec![primitive::circle(Point2::ORIGIN, 1.0).expect("circle")],
    }],
    report: ImportReport::new("svg", 0.01),
    source_name: Some("board.svg".to_owned()),
  };

  let document = into_document(&imported, Some("outline")).expect("document");
  assert_eq!(document.layers[0].name, "outline");
}

#[test]
fn dxf_svg_import_can_assign_role_and_side() {
  let imported = Imported {
    format: Format::Dxf,
    layers: vec![ImportedLayer {
      name: "Copper".to_string(),
      contours: vec![Contour::from_points(
        &[
          Point2::new(0.0, 0.0),
          Point2::new(10.0, 0.0),
          Point2::new(10.0, 10.0),
          Point2::new(0.0, 10.0),
        ],
        true,
      )
      .expect("square")],
    }],
    report: ImportReport::new("dxf", 0.01),
    source_name: None,
  };
  let document = into_document_with(
    &imported,
    None,
    Some(cam_model::LayerRole::CopperTop),
    Some(cam_model::Side::Top),
  )
  .expect("document");
  assert_eq!(document.layers.len(), 1);
  assert_eq!(document.layers[0].role, cam_model::LayerRole::CopperTop);
  assert_eq!(document.layers[0].side, cam_model::Side::Top);
  assert_eq!(document.layers[0].entities.len(), 1);
  assert!(document.layers[0].entities[0].source.format.is_some());
}

#[test]
fn importing_the_same_file_twice_into_one_document_yields_distinguishable_layers_and_validates() {
  let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="0" y="0" width="10" height="10"/></svg>"#;
  let imported = cam_import::import_bytes("top.svg", svg, &ImportOptions::default()).expect("import");

  let mut document = into_document(&imported, None).expect("first import");
  import_into_document(&mut document, &imported, None).expect("second import");

  let names: Vec<&str> = document.layers.iter().map(|l| l.name.as_str()).collect();
  assert_eq!(names, vec!["top", "top (2)"]);
  document.validate().expect("merged document validates");
}

#[test]
fn importing_into_existing_document_keeps_preexisting_layer_untouched() {
  let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="0" y="0" width="10" height="10"/></svg>"#;
  let imported = cam_import::import_bytes("top.svg", svg, &ImportOptions::default()).expect("import");

  let mut document = into_document(&imported, None).expect("first import");
  let before = document.layers[0].clone();

  let other =
    cam_import::import_bytes("other.svg", svg, &ImportOptions::default()).expect("import other");
  import_into_document(&mut document, &other, None).expect("second import");

  assert_eq!(document.layers[0], before);
  assert_eq!(document.layers[0].id, before.id);
  assert_eq!(document.layers[0].name, before.name);
}

#[test]
fn importing_into_existing_document_keeps_ids_unique_across_the_merged_document() {
  let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="0" y="0" width="10" height="10"/></svg>"#;
  let imported = cam_import::import_bytes("top.svg", svg, &ImportOptions::default()).expect("import");

  let mut document = into_document(&imported, None).expect("first import");
  import_into_document(&mut document, &imported, None).expect("second import");

  let mut layer_ids = std::collections::BTreeSet::new();
  for layer in &document.layers {
    assert!(
      layer_ids.insert(layer.id.as_str()),
      "duplicate layer id {}",
      layer.id
    );
  }
  let mut entity_ids = std::collections::BTreeSet::new();
  for entity in document.entities() {
    assert!(
      entity_ids.insert(entity.id.as_str()),
      "duplicate entity id {}",
      entity.id
    );
  }
}

#[test]
fn importing_into_existing_document_disambiguates_against_effective_name() {
  let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="0" y="0" width="10" height="10"/></svg>"#;
  let imported = cam_import::import_bytes("top.svg", svg, &ImportOptions::default()).expect("import");

  let mut document = into_document(&imported, None).expect("first import");
  // Simulate a pre-name layer whose effective name falls back to its id.
  document.layers[0].name.clear();
  document.layers[0].id = "top".to_string();
  assert_eq!(document.layers[0].effective_name(), "top");

  let fresh = cam_import::import_bytes("top.svg", svg, &ImportOptions::default()).expect("import");
  import_into_document(&mut document, &fresh, None).expect("second import");

  let names: Vec<String> = document
    .layers
    .iter()
    .map(|l| l.effective_name().to_owned())
    .collect();
  assert_eq!(names, vec!["top", "top (2)"]);
  document.validate().expect("merged document validates");
}
