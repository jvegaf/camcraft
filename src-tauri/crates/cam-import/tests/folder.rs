//! Tests for fabrication folder import (E1.3 / W2c).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use cam_import::{detect_role, import_folder, merge_into_document, Detection, ImportOptions};
use cam_model::{LayerRole, Side};

static TMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn corpus_dir(name: &str) -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name)
}

fn temp_dir(name: &str) -> PathBuf {
  let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
  let dir = std::env::temp_dir().join(format!(
    "cam-import-folder-{name}-{}-{n}",
    std::process::id()
  ));
  fs::create_dir_all(&dir).expect("create temp dir");
  dir
}

fn gerber_square(x0: i64, y0: i64, x1: i64, y1: i64) -> String {
  format!(
    "%FSLAX36Y36*%\n%MOMM*%\n%LPD*%\n%ADD10C,0.100*%\nD10*\n\
     X{x0:09}Y{y0:09}D02*\nG36*\n\
     X{x1:09}Y{y0:09}D01*\nX{x1:09}Y{y1:09}D01*\n\
     X{x0:09}Y{y1:09}D01*\nX{x0:09}Y{y0:09}D01*\n\
     G37*\nM02*\n"
  )
}

fn simple_drill() -> String {
  "M48\nMETRIC\nT1C0.800\n%\nT1\nX5.000Y5.000\nX15.000Y10.000\nM30\n".to_string()
}

fn write_file(dir: &Path, name: &str, content: &str) {
  fs::write(dir.join(name), content).expect("write file");
}

fn write_simple_kicad_folder(dir: &Path) {
  // 20x15 mm board outline, with geometry inside for each layer.
  write_file(
    dir,
    "outline.gbr",
    &gerber_square(0, 0, 20_000_000, 15_000_000),
  );
  write_file(
    dir,
    "top.gbr",
    &gerber_square(2_000_000, 2_000_000, 18_000_000, 13_000_000),
  );
  write_file(
    dir,
    "bottom.gbr",
    &gerber_square(2_000_000, 2_000_000, 18_000_000, 13_000_000),
  );
  write_file(
    dir,
    "mask-top.gbr",
    &gerber_square(1_000_000, 1_000_000, 19_000_000, 14_000_000),
  );
  write_file(
    dir,
    "mask-bottom.gbr",
    &gerber_square(1_000_000, 1_000_000, 19_000_000, 14_000_000),
  );
  write_file(
    dir,
    "silk-top.gbr",
    &gerber_square(3_000_000, 3_000_000, 8_000_000, 5_000_000),
  );
  write_file(
    dir,
    "silk-bottom.gbr",
    &gerber_square(3_000_000, 3_000_000, 8_000_000, 5_000_000),
  );
  write_file(dir, "drill.drl", &simple_drill());
}

#[test]
fn detect_roles_by_simplified_kicad_names() {
  let cases = [
    ("top.gbr", LayerRole::CopperTop, Side::Top),
    ("bottom.gbr", LayerRole::CopperBottom, Side::Bottom),
    ("mask-top.gbr", LayerRole::Mask, Side::Top),
    ("mask-bottom.gbr", LayerRole::Mask, Side::Bottom),
    ("silk-top.gbr", LayerRole::Silk, Side::Top),
    ("silk-bottom.gbr", LayerRole::Silk, Side::Bottom),
    ("outline.gbr", LayerRole::Outline, Side::Both),
    ("drill.drl", LayerRole::Drill, Side::Both),
  ];
  for (name, role, side) in cases {
    let (detected, how) = detect_role(name, b"");
    let detected = detected.unwrap_or_else(|| panic!("{name} should be recognized"));
    assert_eq!(detected.role, role, "{name} role");
    assert_eq!(detected.side, side, "{name} side");
    assert!(
      matches!(how, Detection::Name | Detection::NameAndContent),
      "{name} should be detected by name, got {how:?}"
    );
  }
}

#[test]
fn detect_roles_by_standard_kicad_names() {
  let cases = [
    ("board-F_Cu.gtl", LayerRole::CopperTop, Side::Top),
    ("board-B_Cu.gbl", LayerRole::CopperBottom, Side::Bottom),
    ("board-F_Mask.gts", LayerRole::Mask, Side::Top),
    ("board-B_Mask.gbs", LayerRole::Mask, Side::Bottom),
    ("board-F_Silkscreen.gto", LayerRole::Silk, Side::Top),
    ("board-B_Silkscreen.gbo", LayerRole::Silk, Side::Bottom),
    ("board-Edge_Cuts.gm1", LayerRole::Outline, Side::Both),
    ("board-PTH.drl", LayerRole::Drill, Side::Both),
  ];
  for (name, role, side) in cases {
    let (detected, _) = detect_role(name, b"");
    let detected = detected.unwrap_or_else(|| panic!("{name} should be recognized"));
    assert_eq!((detected.role, detected.side), (role, side), "{name}");
  }
}

#[test]
fn detect_drill_by_excellon_content() {
  let content = b"M48\nMETRIC,TZ\nT1C0.80\n%\nT1\nX010Y010\nM30\n";
  let (detected, how) = detect_role("unknown_file.txt", content);
  let detected = detected.expect("excellon content should be recognized as drill");
  assert_eq!(detected.role, LayerRole::Drill);
  assert_eq!(detected.side, Side::Both);
  assert_eq!(how, Detection::Content);
}

#[test]
fn detect_gerber_role_by_filefunction_content() {
  let top_cu = b"%TF.FileFunction,Copper,L1,Top*%\n%FSLAX46Y46*%\nM02*\n";
  let (detected, how) = detect_role("mystery.gbr", top_cu);
  let detected = detected.expect("FileFunction Copper Top should be recognized");
  assert_eq!(detected.role, LayerRole::CopperTop);
  assert_eq!(detected.side, Side::Top);
  assert_eq!(how, Detection::Content);

  let outline = b"%TF.FileFunction,Profile,NP*%\n%FSLAX46Y46*%\nM02*\n";
  let (detected, _) = detect_role("mystery.gbr", outline);
  let detected = detected.expect("FileFunction Profile should be recognized");
  assert_eq!(detected.role, LayerRole::Outline);

  let mask_bot = b"%TF.FileFunction,Soldermask,Bot*%\nM02*\n";
  let (detected, _) = detect_role("mystery.gbr", mask_bot);
  let detected = detected.expect("Soldermask Bot should be recognized");
  assert_eq!(
    (detected.role, detected.side),
    (LayerRole::Mask, Side::Bottom)
  );

  let silk_top = b"%TF.FileFunction,Legend,Top*%\nM02*\n";
  let (detected, _) = detect_role("mystery.gbr", silk_top);
  let detected = detected.expect("Legend Top should be recognized");
  assert_eq!((detected.role, detected.side), (LayerRole::Silk, Side::Top));

  let copper_bot = b"%TF.FileFunction,Copper,L2,Bot*%\nM02*\n";
  let (detected, _) = detect_role("mystery.gbr", copper_bot);
  let detected = detected.expect("Copper Bot should be recognized");
  assert_eq!(
    (detected.role, detected.side),
    (LayerRole::CopperBottom, Side::Bottom)
  );
}

#[test]
fn detect_inner_copper_by_filefunction_content() {
  // An inner layer is placed by its position in the stack, `Copper,L<n>,Inr`. The two inner roles
  // the model has are the second and third layer; a deeper inner layer has no role to be painted
  // with, and is left unrecognized rather than guessed as one of the two.
  for (value, role) in [
    ("%TF.FileFunction,Copper,L2,Inr*%\nM02*\n", LayerRole::CopperInner1),
    ("%TF.FileFunction,Copper,L3,Inr*%\nM02*\n", LayerRole::CopperInner2),
  ] {
    let (detected, how) = detect_role("mystery.gbr", value.as_bytes());
    let detected = detected.unwrap_or_else(|| panic!("{value:?} should be recognized"));
    assert_eq!(
      (detected.role, detected.side),
      (role, Side::Both),
      "{value:?}"
    );
    assert_eq!(how, Detection::Content);
  }

  let (deeper, _) = detect_role("mystery.gbr", b"%TF.FileFunction,Copper,L4,Inr*%\nM02*\n");
  assert!(
    deeper.is_none(),
    "a third inner layer has no role and is not mislabelled as an existing one"
  );
}

#[test]
fn unrecognized_files_are_not_assigned_a_role() {
  let (detected, how) = detect_role("readme.txt", b"hello world");
  assert!(detected.is_none());
  assert_eq!(how, Detection::Unrecognized);
}

#[test]
fn a_recognized_file_that_fails_to_parse_is_warned_but_not_imported() {
  let dir = temp_dir("failed-layer");
  // The outline imports, so the folder as a whole succeeds.
  write_file(
    &dir,
    "outline.gbr",
    &gerber_square(0, 0, 20_000_000, 15_000_000),
  );
  // Recognized as top copper by name, but the content is not a Gerber file.
  write_file(&dir, "top.gbr", "this is not a gerber file\n");

  let result = import_folder(&dir, &ImportOptions::default()).expect("import folder");

  assert!(
    result
      .warnings
      .iter()
      .any(|warning| warning.contains("top.gbr")),
    "the failed layer is reported as a warning: {:?}",
    result.warnings
  );
  assert!(
    result
      .imported
      .iter()
      .all(|file| file.file_name != "top.gbr"),
    "a layer that failed to parse is not reported as imported: {:?}",
    result
      .imported
      .iter()
      .map(|file| &file.file_name)
      .collect::<Vec<_>>()
  );
  assert!(
    result
      .imported
      .iter()
      .any(|file| file.file_name == "outline.gbr"),
    "the layer that parsed is reported as imported: {:?}",
    result
      .imported
      .iter()
      .map(|file| &file.file_name)
      .collect::<Vec<_>>()
  );
  let failed = result
    .layer_timings
    .iter()
    .find(|timing| timing.file_name == "top.gbr")
    .expect("the layer that failed is timed too, or a refusal's cost is invisible");
  assert!(
    failed.seconds.is_finite() && failed.seconds >= 0.0,
    "the refused layer is measured, not skipped: {} s",
    failed.seconds
  );

  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_gerber_region_that_cannot_be_built_is_reported_and_the_rest_of_the_layer_imports() {
  // E1.7 (task 060, S2/S7a) at the folder level: a construct inside a Gerber layer is skipped with
  // its construct, reason and location, and the layer is not lost. The location names the file,
  // because a folder import reads many and `command 6` alone would not say whose.
  let dir = temp_dir("broken-gerber-region");
  write_file(
    &dir,
    "outline.gbr",
    &gerber_square(0, 0, 20_000_000, 15_000_000),
  );
  // A 10x10 square, then a second region whose arc has no derivable centre (I and J are zero).
  write_file(
    &dir,
    "top.gbr",
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\nD10*\n%LPD*%\n\
     X000000000Y000000000D02*\nG36*\n\
     X010000000Y000000000D01*\nX010000000Y010000000D01*\n\
     X000000000Y010000000D01*\nX000000000Y000000000D01*\nG37*\n\
     X012000000Y000000000D02*\nG36*\nG03*\n\
     X013000000Y010000000I000000000J000000000D01*\n\
     G01*\nX013000000Y000000000D01*\nX012000000Y000000000D01*\nG37*\nM02*\n",
  );

  let result = import_folder(&dir, &ImportOptions::default()).expect("the folder still imports");

  assert_eq!(
    result.report.skipped.len(),
    1,
    "{:?}",
    result.report.skipped
  );
  let skipped = &result.report.skipped[0];
  assert_eq!(skipped.construct, "a region");
  let location = skipped.location.as_deref().unwrap_or_default();
  assert!(
    location.contains("top.gbr"),
    "the location names the file: {location}"
  );
  assert!(
    location.contains("command"),
    "the location names the command: {location}"
  );
  assert!(
    skipped.reason.contains("centre cannot be derived"),
    "the reason names what failed: {}",
    skipped.reason
  );
  assert!(
    result.report.render().contains("top.gbr"),
    "the rendered report names the file: {}",
    result.report.render()
  );

  let copper = result
    .document
    .layers
    .iter()
    .find(|layer| layer.role == LayerRole::CopperTop)
    .expect("the top copper layer survives the broken region");
  assert_eq!(
    copper.entities.len(),
    1,
    "the valid square is still the layer's geometry: {:?}",
    copper.entities
  );

  let _ = fs::remove_dir_all(&dir);
}

fn drill_entity_count(result: &cam_import::FolderImport) -> usize {
  result
    .document
    .layers
    .iter()
    .filter(|layer| layer.role == LayerRole::Drill)
    .map(|layer| layer.entities.len())
    .sum()
}

#[test]
fn a_drill_naming_an_undefined_tool_is_skipped_without_losing_the_folder() {
  let dir = temp_dir("undefined-tool");
  write_file(
    &dir,
    "outline.gbr",
    &gerber_square(0, 0, 20_000_000, 15_000_000),
  );
  // T2 is selected but never given a diameter, so the whole drill file is refused: no feature of it
  // can be measured, and inventing a diameter would describe geometry the file does not contain.
  write_file(
    &dir,
    "drill.drl",
    "M48\nMETRIC\nT1C0.800\n%\nT1\nX5.000Y5.000\nT2\nX10.000Y10.000\nM30\n",
  );

  let result = import_folder(&dir, &ImportOptions::default()).expect("import folder");

  assert!(
    result
      .warnings
      .iter()
      .any(|w| w.contains("drill.drl") && w.contains("skipped")),
    "the unreadable drill file is reported and named: {:?}",
    result.warnings
  );
  assert!(
    result
      .document
      .layers
      .iter()
      .all(|layer| layer.role != LayerRole::Drill),
    "no drill layer is built from it: {:?}",
    result.warnings
  );
  assert!(
    result
      .document
      .layers
      .iter()
      .any(|layer| layer.role == LayerRole::Outline),
    "the rest of the folder still imports"
  );

  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_zero_length_slot_is_imported_as_a_hole_and_reported() {
  let dir = temp_dir("zero-slot");
  write_file(
    &dir,
    "outline.gbr",
    &gerber_square(0, 0, 20_000_000, 15_000_000),
  );
  write_file(
    &dir,
    "drill.drl",
    "M48\nMETRIC\nT1C0.800\n%\nT1\nX5.000Y5.000G85X5.000Y5.000\nM30\n",
  );

  let result = import_folder(&dir, &ImportOptions::default()).expect("import folder");

  assert!(
    result
      .warnings
      .iter()
      .any(|w| w.contains("zero-length slot")),
    "the degenerate slot is reported: {:?}",
    result.warnings
  );
  assert_eq!(
    drill_entity_count(&result),
    1,
    "the zero-length slot lands as one hole: {:?}",
    result.warnings
  );

  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn import_simplified_kicad_folder_as_complete_board_with_correct_roles() {
  let dir = temp_dir("simple-kicad");
  write_simple_kicad_folder(&dir);

  let result = import_folder(&dir, &ImportOptions::default()).expect("import folder");
  let doc = &result.document;

  let has = |role: LayerRole, side: Side| {
    doc
      .layers
      .iter()
      .any(|l| l.role == role && l.side == side && !l.entities.is_empty())
  };
  assert!(
    has(LayerRole::CopperTop, Side::Top),
    "missing top copper: warnings={:?} layers={:?}",
    result.warnings,
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::CopperBottom, Side::Bottom),
    "missing bottom copper: warnings={:?} layers={:?}",
    result.warnings,
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Mask, Side::Top),
    "missing top mask: warnings={:?} layers={:?}",
    result.warnings,
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Mask, Side::Bottom),
    "missing bottom mask: warnings={:?} layers={:?}",
    result.warnings,
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Silk, Side::Top),
    "missing top silk: warnings={:?} layers={:?}",
    result.warnings,
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Silk, Side::Bottom),
    "missing bottom silk: warnings={:?} layers={:?}",
    result.warnings,
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Outline, Side::Both),
    "missing outline: warnings={:?} layers={:?}",
    result.warnings,
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Drill, Side::Both),
    "missing drill: warnings={:?} layers={:?}",
    result.warnings,
    layer_summary(doc)
  );

  assert!(doc.board.width.mm() > 0.0);
  assert!(doc.board.height.mm() > 0.0);
  assert_eq!(
    result.imported.len(),
    8,
    "all 8 fabrication files imported: {:?}",
    result
      .imported
      .iter()
      .map(|f| &f.file_name)
      .collect::<Vec<_>>()
  );
  assert!(
    result.unrecognized.is_empty(),
    "no unrecognized files expected: {:?}",
    result.unrecognized
  );

  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn imported_folder_layers_are_named_from_file_stem_and_collisions_are_deterministic() {
  let dir = temp_dir("stem-names");
  std::fs::create_dir_all(&dir).expect("create dir");
  // Same stem "panel", different extensions -> different roles (top/bottom copper).
  write_file(&dir, "panel.gtl", &gerber_square(0, 0, 1000, 1000));
  write_file(&dir, "panel.gbl", &gerber_square(0, 0, 1000, 1000));

  let result = import_folder(&dir, &ImportOptions::default()).expect("import folder");
  let mut names: Vec<(String, String)> = result
    .document
    .layers
    .iter()
    .map(|layer| (layer.name.clone(), layer.id.clone()))
    .collect();
  names.sort();
  // Sorted by file name: panel.gbl before panel.gtl, so bottom copper is created first.
  assert_eq!(
    names,
    vec![
      ("panel".to_owned(), "copper_bottom".to_owned()),
      ("panel (2)".to_owned(), "copper_top".to_owned()),
    ],
    "names come from file stem; collisions get a deterministic suffix: {names:?}"
  );

  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_folder_import_records_one_elapsed_time_per_layer() {
  // Task 119 (S2): the import says where its time went, layer by layer, measured rather than
  // printed from inside the library. This asserts the shape of that measurement -- one entry per
  // layer, in directory order, aligned with the files that were imported, and never negative -- and
  // nothing about its magnitude: the point is to attribute the cost, not to gate it.
  let dir = temp_dir("layer-timings");
  write_simple_kicad_folder(&dir);

  let result = import_folder(&dir, &ImportOptions::default()).expect("import folder");

  assert_eq!(
    result.layer_timings.len(),
    result.imported.len(),
    "one timing per imported layer: {:?}",
    result.layer_timings
  );
  assert_eq!(
    result.layer_timings.len(),
    8,
    "the fixture has eight fabrication layers, one timing each: {:?}",
    result.layer_timings
  );
  for (timing, file) in result.layer_timings.iter().zip(&result.imported) {
    assert_eq!(
      timing.file_name, file.file_name,
      "timings stay aligned with the layers: {:?}",
      result.layer_timings
    );
    assert_eq!(
      Some(timing.role),
      file.role,
      "{} remembers the role it was imported as",
      timing.file_name
    );
    assert!(
      timing.seconds.is_finite() && timing.seconds >= 0.0,
      "{}: elapsed seconds are a non-negative measurement, got {}",
      timing.file_name,
      timing.seconds
    );
  }

  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn import_folder_groups_by_content_when_names_are_generic() {
  let dir = temp_dir("by-content");
  // Generic names, roles determined by content (FileFunction / Excellon signature).
  let outline = format!(
    "%TF.FileFunction,Profile,NP*%\n{}",
    gerber_square(0, 0, 20_000_000, 15_000_000)
  );
  let top = format!(
    "%TF.FileFunction,Copper,L1,Top*%\n{}",
    gerber_square(2_000_000, 2_000_000, 18_000_000, 13_000_000)
  );
  let bottom = format!(
    "%TF.FileFunction,Copper,L2,Bot*%\n{}",
    gerber_square(2_000_000, 2_000_000, 18_000_000, 13_000_000)
  );
  let mask_t = format!(
    "%TF.FileFunction,Soldermask,Top*%\n{}",
    gerber_square(1_000_000, 1_000_000, 19_000_000, 14_000_000)
  );
  let mask_b = format!(
    "%TF.FileFunction,Soldermask,Bot*%\n{}",
    gerber_square(1_000_000, 1_000_000, 19_000_000, 14_000_000)
  );
  let silk_t = format!(
    "%TF.FileFunction,Legend,Top*%\n{}",
    gerber_square(3_000_000, 3_000_000, 8_000_000, 5_000_000)
  );
  let silk_b = format!(
    "%TF.FileFunction,Legend,Bot*%\n{}",
    gerber_square(3_000_000, 3_000_000, 8_000_000, 5_000_000)
  );
  let drill = "M48\nMETRIC,TZ\nT1C0.8\n%\nT1\nX5.000Y5.000\nM30\n".to_string();

  write_file(&dir, "layer_a.gbr", &top);
  write_file(&dir, "layer_b.gbr", &bottom);
  write_file(&dir, "layer_c.gbr", &mask_t);
  write_file(&dir, "layer_d.gbr", &mask_b);
  write_file(&dir, "layer_e.gbr", &silk_t);
  write_file(&dir, "layer_f.gbr", &silk_b);
  write_file(&dir, "layer_g.gbr", &outline);
  write_file(&dir, "layer_h.txt", &drill);
  // an unrelated file should be reported as unrecognized
  write_file(&dir, "notes.txt", "this is not a fabrication file\n");

  let result = import_folder(&dir, &ImportOptions::default()).expect("import folder");
  let doc = &result.document;

  let has = |role: LayerRole, side: Side| {
    doc
      .layers
      .iter()
      .any(|l| l.role == role && l.side == side && !l.entities.is_empty())
  };
  assert!(
    has(LayerRole::CopperTop, Side::Top),
    "top by content: {:?}",
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::CopperBottom, Side::Bottom),
    "bottom by content: {:?}",
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Mask, Side::Top),
    "mask top by content: {:?}",
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Mask, Side::Bottom),
    "mask bottom by content: {:?}",
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Silk, Side::Top),
    "silk top by content: {:?}",
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Silk, Side::Bottom),
    "silk bottom by content: {:?}",
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Outline, Side::Both),
    "outline by content: {:?}",
    layer_summary(doc)
  );
  assert!(
    has(LayerRole::Drill, Side::Both),
    "drill by content: {:?}",
    layer_summary(doc)
  );

  // layer_h.txt was recognized as drill by content; notes.txt is unrecognized
  assert!(
    result
      .unrecognized
      .iter()
      .any(|p| p.file_name().and_then(|n| n.to_str()) == Some("notes.txt")),
    "notes.txt should be unrecognized: {:?}",
    result.unrecognized
  );
  assert!(
    result
      .imported
      .iter()
      .any(|f| f.detection == Detection::Content),
    "at least some files should be detected by content: {:?}",
    result
      .imported
      .iter()
      .map(|f| (&f.file_name, f.detection))
      .collect::<Vec<_>>()
  );

  let _ = fs::remove_dir_all(&dir);
}

/// What the eight layers of `kicad-2l-simple` cost to import at the app's floor, measured in
/// **release** on 2026-12-04: `top` 2.06 s, `bottom` 2.39 s, `silk-bottom` 1.68 s, `mask-bottom`
/// 0.86 s, `silk-top` 0.53 s, `mask-top` 0.37 s, `outline` 0.01 s, `drill` 0.00 s. Three consecutive
/// release runs of this test that day summed to **7.89 / 7.61 / 7.36 s** of layer time, and 7.61 s is
/// the median of the three, which is the pin.
///
/// The number this replaces was **13.84 s** (2026-12-01), carried with a **17.30 s** ceiling — 2.2×
/// what the board costs today, wide enough to hide a doubling. What moved it is task 122's work: the
/// arrangement fallback no longer applies the rest of a rejected batch one construct at a time (fewer
/// trees are built, and the recovered region is reused instead of rebuilt), and the single-combine
/// index (`d4be18f`) stopped rebuilding the snap closure and sweeping the boundary once per probe.
/// The per-layer breakdown above, from the 7.89 s run, is the evidence of where the remaining time
/// sits: the two copper layers are 4.45 s of it (56 %) and the two silk layers 2.21 s (28 %), so no
/// other layer on this board is worth attributing.
///
/// `MEASURED_BOARD_SECONDS` is a **sum of per-layer parse-plus-compose times** that `import_folder`
/// records in `layer_timings`, not a per-layer compose baseline: `cam-geom/tests/board_compose_time.rs`
/// measures a different quantity — one layer's compose, against its own `TOP_COMPOSE_BASELINE` and
/// `BOTTOM_COMPOSE_BASELINE` — so the two gates share a factor and nothing else.
///
/// The sum covers both layers that import and layers the folder refuses: the document build after them
/// costs 0.01 s on this board (176.62 s of layers against 176.63 s of test, L4), so this is the whole
/// of the import's cost.
///
/// The constants and the assertion are release-only, so in debug they do not exist and nothing warns
/// about them; the test body says why. Two things hold the line in the default profile instead, where
/// `just check` and CI's `gate` run: the count next door
/// (`each_copper_layer_applies_exactly_once_and_not_one_per_construct`) pins the applies this
/// board's copper costs, which is the property the clock only proxies and has no host in it; and the
/// release half of this guard now runs under a named gate, `scripts/perf-board-compose.sh` (`just
/// perf`, CI's `perf` job), which measures this test's own line against this ceiling. It is not in the
/// default suite because it is a quiet-host bound, and `ALLOWED_BOARD_FACTOR` says what that costs.
#[cfg(not(debug_assertions))]
const MEASURED_BOARD_SECONDS: f64 = 7.61;

/// What the board may cost before this test fails: **1.25×** the measurement above — **9.51 s**.
///
/// S5 proposed 2×, adjustable when the measurement shows more noise than that. The factor is kept
/// unchanged from the re-pin before this one, where it was **re-derived** from the measured numbers
/// rather than carried over from 32.30 s; it is the same factor as the per-layer gate in
/// `cam-geom/tests/board_compose_time.rs`, over a different quantity (that file argues the factor):
///
/// - **The band, measured.** The three release runs behind this pin on 2026-12-04 spanned 7.36–7.89 s
///   around the 7.61 s pin, a 1.07× min-to-max spread that is the host's ambient load and not the
///   board. The widest of them sits 21 % under the 9.51 s ceiling.
/// - **What it must catch, measured.** Undoing the near-miss index put `top` at 18.0 s and `bottom`
///   at 23.2 s in release (task 119 L7), 8.7× and 9.7× of today's per-layer times. Either one alone
///   lands the board at ≥ 23.55 s and both together at ~44.7 s, against this 9.51 s ceiling: a
///   `top`-only undo fails it by 148 % and a full one by 365 %. The 17.30 s ceiling this one replaces
///   would not have redded until the board cost 2.27× the 7.61 s now measured, and the 40.38 s before
///   it not until 5.3× — which is the regression the re-pin is for.
/// - **Why 1.25 and not 2.** Below 1.25 the 9.51 s wall starts to sit inside this host's own
///   min-to-max band, against a pin that can only be one number; above it the regressions measured
///   here stay caught (≥ 23.55 s either way), so 1.25 is as tight as a wall clock measured on a loaded
///   host can be while still clearing today's widest run by 21 %.
/// - **What it costs, said plainly.** A board 21 % above the widest run measured so far reds out with
///   no code change in it. That is why the assertion is release-only and why the CI gate next to it
///   (`scripts/perf-board-compose.sh`) is dispatch-only and prints its host: a uniform shift on
///   another CPU class is an honest red, and the answer is to measure on the reference host, never to
///   widen the factor.
/// - **The same wall under load, measured on this 16-core host with this release binary.** At load
///   average 1.7–2.0 the board measured 7.28 / 7.49 / 7.32 s and cleared the 9.51 s ceiling by
///   1.27–1.31×; at 3.5–4.05 it measured 8.96 s and passed with 5.8 % left; at 7.57–9.14 it measured
///   16.14 s and **failed by 70 %** with no code change. So the factor is a quiet-host bound, and the
///   failure it can produce is a red with no regression in it. Whoever wires this test into an
///   automatic release run has to loosen the factor or the pin first.
#[cfg(not(debug_assertions))]
const ALLOWED_BOARD_FACTOR: f64 = 1.25;

#[test]
fn a_corpus_board_imports_through_the_folder_import_at_the_floor() {
  let dir = corpus_dir("kicad-2l-simple");
  assert!(
    dir.is_dir(),
    "fixtures/corpus is part of the repository: {} is missing",
    dir.display()
  );
  let options = ImportOptions::default();
  assert_eq!(
    options.tolerance, 0.01,
    "the app path runs at the floor; this test is about that number and not another"
  );
  let result = import_folder(&dir, &options)
    .expect("a corpus board is a folder this reader imports at the floor");

  // Evidence for task 119 (S2), and deliberately left in: a `--nocapture` run of this test prints
  // the board's per-layer breakdown, which is how the cost of this import gets attributed layer by
  // layer, happy path and refusal path separately. It is not the leftover diagnostic that was
  // removed before.
  let measured: f64 = result
    .layer_timings
    .iter()
    .map(|timing| timing.seconds)
    .sum();
  eprintln!(
    "kicad-2l-simple at tolerance {:.4} mm: {measured:.2} s of layer import across {} files",
    options.tolerance,
    result.layer_timings.len()
  );
  for timing in &result.layer_timings {
    eprintln!(
      "  {:>10.2} s  {:?}/{:<6?}  {}",
      timing.seconds, timing.role.role, timing.role.side, timing.file_name
    );
  }

  // Task 119 S6: the import may not get slower than the release measurement plus the declared factor,
  // whatever it does to get there. Release only, and the constants above say why both numbers hold.
  // In debug the same import measured 140.21 s before the index of task 122 removed the time (L8),
  // and it is the compiler, not the product; a ceiling there would measure the build, and an assertion
  // that fails for that reason is the first one anyone deletes.
  #[cfg(not(debug_assertions))]
  {
    let ceiling = MEASURED_BOARD_SECONDS * ALLOWED_BOARD_FACTOR;
    eprintln!(
      "board: {measured:.2} s against a {ceiling:.2} s ceiling ({MEASURED_BOARD_SECONDS:.2} s measured \
       in release on 2026-12-04 x {ALLOWED_BOARD_FACTOR})"
    );
    assert!(
      measured < ceiling,
      "kicad-2l-simple imports in {measured:.2} s of layer time, past the {ceiling:.2} s ceiling: \
       {MEASURED_BOARD_SECONDS:.2} s measured in release on 2026-12-04 x {ALLOWED_BOARD_FACTOR}, the \
       factor task 119 S5 allows (the constants above say why 1.25 and not 2)"
    );
  }

  let skipped: Vec<&String> = result
    .warnings
    .iter()
    .filter(|warning| warning.contains("but skipped"))
    .collect();
  assert!(
    skipped.is_empty(),
    "no layer of this board is refused at the floor: {skipped:#?}"
  );
  for (role, side) in [
    (LayerRole::CopperTop, Side::Top),
    (LayerRole::CopperBottom, Side::Bottom),
    (LayerRole::Silk, Side::Top),
  ] {
    let layer = result
      .document
      .layers
      .iter()
      .find(|layer| layer.role == role && layer.side == side)
      .unwrap_or_else(|| panic!("{role:?}/{side:?} is built from the folder"));
    assert!(
      !layer.entities.is_empty(),
      "{role:?}/{side:?} carries the board's geometry, not an empty layer"
    );
  }
}

/// The board-scale form of task 122 S2's count: each copper layer of `kicad-2l-simple` composes in
/// **exactly one** apply, not one per construct.
///
/// An *apply* is one merge into the accumulated image, and one per construct is what the fallback this
/// task removed did: task 122 measured **2,214** applies where three were needed on
/// `kicad-large-pours/silk-top`, from a single refused union (L2). That count is the strong invariant
/// the board's ceiling above only proxies, and it is the half of that guard the **default profile** can
/// hold. The ceiling is a wall clock: this checkout measures that board at **53.73 s** in the default
/// profile against **7.05 s** in release (7.6×, 2026-12-04), and the same file records **16.14 s** on a
/// loaded host with no code change, so a debug seconds ceiling would red a box for being slow; the
/// release ceiling stays a quiet-host bound and runs under `just perf`, which prints its host. A count
/// has no host in it, so `just check` and CI's `gate`, which run this suite in the default profile,
/// can assert it — and did not assert anything about this board before this test existed.
///
/// One apply each is measured, not chosen: `top` and `bottom` are the layers 56 % of the board's
/// release import sits in (2.07 s each of 7.05 s), and both are composed from a single dark batch. The
/// boundary counts beside the applies are the same ones `cam-geom/tests/board_compose_time.rs` pins
/// (`35` and `64`), so a count of one on an empty or mis-read layer cannot pass for the property.
#[test]
fn each_copper_layer_applies_exactly_once_and_not_one_per_construct() {
  const APPLIES: [(&str, usize, usize); 2] = [("top", 1, 35), ("bottom", 1, 64)];

  let tolerance = ImportOptions::default().tolerance;
  let policy = cam_geom::TolerancePolicy::uniform(tolerance);
  for (layer, expected, boundaries) in APPLIES {
    let path = corpus_dir("kicad-2l-simple").join(format!("{layer}.gbr"));
    let text = fs::read_to_string(&path).unwrap_or_else(|error| {
      panic!(
        "fixtures/corpus is part of the repository: {} is missing: {error}",
        path.display()
      )
    });
    let gerber = cam_gerber::parse(&text).expect("the layer parses");
    let started = Instant::now();
    let (region, applies) = gerber
      .image_applying(policy)
      .unwrap_or_else(|refusal| panic!("{layer} composes at the floor: {refusal}"));
    let seconds = started.elapsed().as_secs_f64();
    println!(
      "{layer}: {applies} applies, {} boundaries, {seconds:.2} s",
      region.boundaries.len()
    );
    assert_eq!(
      region.boundaries.len(),
      boundaries,
      "{layer} is the layer this count is about, so it composes to its {boundaries} boundaries"
    );
    assert_eq!(
      applies, expected,
      "{layer} composes in {applies} applies, and it costs {expected}: one apply per construct is \
       the one-at-a-time fallback task 122 S2 removed (2,214 applies for a batch of two thousand \
       constructs, L2)"
    );
  }
}

#[test]
fn kicad_corpus_folder_groups_all_fabrication_roles_by_name() {
  // Real KiCad corpus folders may contain gerber/excellon constructs the current parsers cannot yet
  // fully evaluate (parsing content depends on W2a/W2b; see waves.md). Grouping/detection is the
  // core of E1.3 and must correctly identify every fabrication role in a KiCad folder.
  let dir = corpus_dir("kicad-2l-simple");
  assert!(
    dir.is_dir(),
    "fixtures/corpus is part of the repository: {} is missing",
    dir.display()
  );
  let mut entries: Vec<_> = fs::read_dir(&dir)
    .unwrap()
    .map(|e| e.unwrap().path())
    .collect();
  entries.sort();
  let mut roles: Vec<(LayerRole, Side)> = Vec::new();
  for path in entries {
    if !path.is_file() {
      continue;
    }
    let name = path.file_name().unwrap().to_str().unwrap().to_string();
    if name == "parity.json" || name == "provenance.json" {
      continue;
    }
    let bytes = fs::read(&path).unwrap();
    let (role, _) = detect_role(&name, &bytes);
    if let Some(r) = role {
      roles.push((r.role, r.side));
    }
  }
  let has = |role: LayerRole, side: Side| roles.iter().any(|&(ro, si)| ro == role && si == side);
  assert!(
    has(LayerRole::CopperTop, Side::Top),
    "top copper not detected in corpus folder: {roles:?}"
  );
  assert!(
    has(LayerRole::CopperBottom, Side::Bottom),
    "bottom copper not detected: {roles:?}"
  );
  assert!(
    has(LayerRole::Mask, Side::Top),
    "mask top not detected: {roles:?}"
  );
  assert!(
    has(LayerRole::Mask, Side::Bottom),
    "mask bottom not detected: {roles:?}"
  );
  assert!(
    has(LayerRole::Silk, Side::Top),
    "silk top not detected: {roles:?}"
  );
  assert!(
    has(LayerRole::Silk, Side::Bottom),
    "silk bottom not detected: {roles:?}"
  );
  assert!(
    has(LayerRole::Outline, Side::Both),
    "outline not detected: {roles:?}"
  );
  assert!(
    has(LayerRole::Drill, Side::Both),
    "drill not detected: {roles:?}"
  );
}

fn layer_summary(doc: &cam_model::Document) -> Vec<(String, LayerRole, Side, usize)> {
  doc
    .layers
    .iter()
    .map(|l| (l.id.clone(), l.role, l.side, l.entities.len()))
    .collect()
}

/// S7 · `G-IMP-05`: no fabrication artefact of the four-layer corpus folder is left `unrecognized`.
///
/// The two inner files are the corpus' own `inner1.gbr` and `inner2.gbr`, which carry no
/// `%TF.FileFunction`: before this criterion they were detected by neither half and fell into
/// `unrecognized`, so a four-layer board silently arrived with two layers. The only files left over
/// are the board's own metadata, which is not a layer and never becomes one.
#[test]
fn a_four_layer_corpus_folder_leaves_no_fabrication_artefact_unrecognized() {
  let dir = corpus_dir("kicad-4l-pours");
  assert!(
    dir.is_dir(),
    "fixtures/corpus is part of the repository: {} is missing",
    dir.display()
  );
  let result = import_folder(&dir, &ImportOptions::default())
    .expect("a four-layer corpus folder is a board this reader imports");

  let unrecognized: Vec<String> = result
    .unrecognized
    .iter()
    .map(|path| {
      path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_owned()
    })
    .collect();
  eprintln!("unrecognized: {unrecognized:?}");
  eprintln!(
    "recognized: {:?}",
    result
      .imported
      .iter()
      .map(|file| (&file.file_name, file.role, file.detection))
      .collect::<Vec<_>>()
  );
  eprintln!("layers: {:?}", layer_summary(&result.document));
  eprintln!("warnings: {:?}", result.warnings);

  assert_eq!(
    unrecognized,
    vec!["parity.json".to_owned(), "provenance.json".to_owned()],
    "no fabrication artefact is left unrecognized, and the two metadata files are the only files \
     that are not layers"
  );
}

/// S7 · `G-IMP-05`: each inner copper artefact is recognized under a role of its own.
///
/// `inner1` and `inner2` are the two copper layers between the outer pair, and the model needs a
/// role that carries that place: under `CopperTop`/`CopperBottom` the two files would be the same
/// layer as the outer copper, and under no role they would be `unrecognized` (the first test). The
/// side is `Both` because an inner layer is on neither outer face.
#[test]
fn inner_copper_artefacts_carry_their_own_role() {
  let dir = corpus_dir("kicad-4l-pours");
  for (file, role) in [
    ("inner1.gbr", LayerRole::CopperInner1),
    ("inner2.gbr", LayerRole::CopperInner2),
  ] {
    let path = dir.join(file);
    let bytes = fs::read(&path)
      .unwrap_or_else(|error| panic!("fixtures/corpus is incomplete: {}: {error}", path.display()));
    let (detected, how) = detect_role(file, &bytes);
    let detected = detected.unwrap_or_else(|| panic!("{file} should be recognized"));
    assert_eq!(
      (detected.role, detected.side),
      (role, Side::Both),
      "{file} is inner copper and belongs to neither outer side"
    );
    assert!(
      matches!(how, Detection::Name | Detection::NameAndContent),
      "{file} is recognized by its name, not guessed: {how:?}"
    );
  }
}

/// S7 · `G-IMP-05`: the two inner artefacts become one layer each, under the roles they carry.
///
/// The corpus' own inner layers are refused by the geometry kernel before they reach the document
/// (`G-IMP-04`, task 141 T4), so the role-to-layer mapping is proved on the same names with
/// geometry this reader composes: a folder whose two inner files are ordinary Gerbers. Grouping is
/// by `(role, side)`, so the two must not collapse into one layer, and the layer id must not collide
/// with the outer copper pair either.
#[test]
fn two_inner_copper_artefacts_become_two_layers_with_their_own_roles() {
  let dir = temp_dir("inner-layers");
  write_file(
    &dir,
    "outline.gbr",
    &gerber_square(0, 0, 20_000_000, 15_000_000),
  );
  write_file(
    &dir,
    "inner1.gbr",
    &gerber_square(2_000_000, 2_000_000, 12_000_000, 13_000_000),
  );
  write_file(
    &dir,
    "inner2.gbr",
    &gerber_square(4_000_000, 4_000_000, 10_000_000, 11_000_000),
  );

  let result = import_folder(&dir, &ImportOptions::default()).expect("import folder");
  let layers = &result.document.layers;
  for (id, role, name) in [
    ("copper_inner1", LayerRole::CopperInner1, "inner1"),
    ("copper_inner2", LayerRole::CopperInner2, "inner2"),
  ] {
    let layer = layers
      .iter()
      .find(|layer| layer.role == role)
      .unwrap_or_else(|| panic!("no layer carries {role:?}: {:?}", layer_summary(&result.document)));
    assert_eq!(layer.side, Side::Both, "{role:?} is neither outer face");
    assert_eq!(layer.id, id, "{role:?} has its own stable id");
    assert_eq!(layer.name, name, "{role:?} is named from its file stem");
    assert!(
      !layer.entities.is_empty(),
      "{role:?} carries its file's geometry"
    );
  }
  assert_eq!(
    layers.len(),
    3,
    "two inner layers and the outline, nothing merged: {:?}",
    layer_summary(&result.document)
  );
  result
    .document
    .validate()
    .expect("the imported four-layer document validates");

  let _ = fs::remove_dir_all(&dir);
}

/// R3-001: the same folder imported twice into one document must disambiguate everything at once.
///
/// This is the central case of the append feature and it was unproved: the app-layer append test
/// imports two *different*, non-colliding sources, so no test ever merged a source into a document
/// that already held that same source. Here every layer name collides (`top` vs `top`), every layer
/// id collides (`copper_top` vs `copper_top`) and every entity id collides (`E1` vs `E1`).
#[test]
fn merging_the_same_source_twice_disambiguates_names_and_ids() {
  let dir = temp_dir("merge-same-source");
  write_file(
    &dir,
    "outline.gbr",
    &gerber_square(0, 0, 20_000_000, 15_000_000),
  );
  write_file(
    &dir,
    "top.gbr",
    &gerber_square(2_000_000, 2_000_000, 18_000_000, 13_000_000),
  );

  let first = import_folder(&dir, &ImportOptions::default())
    .expect("first import")
    .document;
  let second = import_folder(&dir, &ImportOptions::default())
    .expect("second import")
    .document;

  let mut merged = first.clone();
  merge_into_document(&mut merged, second).expect("merging the same source twice is not an error");

  merged
    .validate()
    .expect("the merged document validates: layer and entity ids are unique");

  // Pre-existing material is untouched: the original layers keep their names, ids and order.
  assert_eq!(
    merged.layers[..first.layers.len()],
    first.layers[..],
    "the merge must not rename, re-id or reorder the layers already in the document"
  );

  let names: Vec<String> = merged
    .layers
    .iter()
    .map(|layer| layer.effective_name().to_owned())
    .collect();
  assert!(
    names.iter().any(|name| name == "top"),
    "the first copy keeps its name: {names:?}"
  );
  assert!(
    names.iter().any(|name| name == "top (2)"),
    "the second copy gets the deterministic suffix: {names:?}"
  );
  assert_eq!(
    names.len(),
    first.layers.len() * 2,
    "nothing was merged away: {names:?}"
  );

  let layer_ids: std::collections::HashSet<&str> =
    merged.layers.iter().map(|layer| layer.id.as_str()).collect();
  assert_eq!(
    layer_ids.len(),
    merged.layers.len(),
    "layer ids are unique across the whole merged document: {:?}",
    merged.layers.iter().map(|l| &l.id).collect::<Vec<_>>()
  );
  let entity_ids: Vec<&str> = merged.entities().map(|entity| entity.id.as_str()).collect();
  let unique_entity_ids: std::collections::HashSet<&str> = entity_ids.iter().copied().collect();
  assert_eq!(
    unique_entity_ids.len(),
    entity_ids.len(),
    "entity ids are unique across the whole merged document: {entity_ids:?}"
  );

  let _ = fs::remove_dir_all(&dir);
}
