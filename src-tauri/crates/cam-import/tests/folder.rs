//! Tests for fabrication folder import (E1.3 / W2c).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use cam_import::{detect_role, import_folder, Detection, ImportOptions};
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
/// **release** on 2026-12-01: `top` 5.00 s, `bottom` 4.92 s, `silk-bottom` 2.28 s, `silk-top`
/// 0.69 s, `mask-bottom` 0.81 s, `mask-top` 0.44 s, `outline` 0.01 s, `drill` 0.00 s. Fourteen release
/// runs of this test were taken on 2026-12-01 and spanned 9.79–14.15 s; 13.84 s is the median of the
/// first ten, which is the pin.
///
/// The number this replaces was **32.30 s** from task 119 L8 (2026-11-29), and it moved for two
/// reasons, neither of them a change of policy. The first removed the time: the arrangement stopped
/// rebuilding its snap closure and sweeping its boundary once per probe (`d4be18f`, task 122), which
/// took its log-log slope from 2.27 to 1.24 and 2.9× off each copper layer. The second added
/// geometry, as the task that opened at 176.62 s in debug (L4) planned: the reader strokes the arc a
/// `D01` walks (task 114), so the constructs it used to skip on the two copper layers are composed.
/// The same import that task pinned at 32.30 s now costs 13.84 s, without losing a layer.
///
/// The sum is of `layer_timings`, which the folder import records per layer, both layers that import
/// and layers it refuses: the document build after them costs 0.01 s on this board (176.62 s of layers
/// against 176.63 s of test, L4), so this is the whole of the import's cost.
///
/// The constants and the assertion are release-only for the reason the previous paragraph gives: in
/// debug they do not exist, so nothing warns about them.
#[cfg(not(debug_assertions))]
const MEASURED_BOARD_SECONDS: f64 = 13.84;

/// What the board may cost before this test fails: **1.25×** the measurement above — 17.30 s.
///
/// S5 proposed 2×, adjustable when the measurement shows more noise than that. The factor is
/// **re-derived** here from the re-pinned numbers rather than carried over from 32.30 s, and it is the
/// same factor and the same window as the per-layer gate in `cam-geom/tests/board_compose_time.rs`,
/// which argues it at length:
///
/// - **The band, measured.** Fourteen release runs of this test on 2026-12-01 spanned 9.79–14.15 s
///   around the 13.84 s pin, a 1.45× min-to-max spread that is the host's ambient load and not the
///   board (the two copper layers are 70 % of it and inherit their own spread of the same size;
///   nineteen runs of each of them put their widest at 1.12× and 1.16× of their per-layer pins).
/// - **What it must catch, measured.** Undoing the near-miss index put `top` at 18.0 s and `bottom`
///   at 23.2 s in release (task 119 L7), 3.9× and 4.7× of today's per-layer pins. Either one alone
///   lands the board at ≥ 27 s and both together at ~45 s, against this 17.30 s ceiling: a
///   `top`-only undo fails it by 57 % and a full one by 163 %. The 40.38 s this ceiling was would have
///   passed the `top`-only undo outright, and would not have redded until the board cost 2.9× the
///   13.84 s now measured — which is the regression the re-pin is for.
/// - **Why 1.25 and not 2.** At 2× (27.68 s) the `top`-only undo (27.24 s) would pass by 1.6 %; the
///   1.25 wall is the one that fails on the regression this task removed. Below 1.25 the ceiling
///   starts to sit in the host's own 1.45× min-to-max band, against a pin that can only be one
///   number, so 1.25 is as tight as a wall clock measured on a loaded host can be.
/// - **What it costs, said plainly.** A board 22 % above the widest run measured so far reds out with
///   no code change in it. That is why the assertion is release-only and why the CI gate next to it
///   (`scripts/perf-board-compose.sh`) is dispatch-only and prints its host: a uniform shift on
///   another CPU class is an honest red, and the answer is to measure on the reference host, never to
///   widen the factor.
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
  let measured: f64 = result.layer_timings.iter().map(|timing| timing.seconds).sum();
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
       in release on 2026-12-01 x {ALLOWED_BOARD_FACTOR})"
    );
    assert!(
      measured < ceiling,
      "kicad-2l-simple imports in {measured:.2} s of layer time, past the {ceiling:.2} s ceiling: \
       {MEASURED_BOARD_SECONDS:.2} s measured in release on 2026-12-01 x {ALLOWED_BOARD_FACTOR}, the \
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
