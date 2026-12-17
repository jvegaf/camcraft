//! Import of a fabrication folder as a PCB board.
//!
//! Scans a directory for fabrication artefacts (Gerber copper/mask/silk/outline layers and Excellon
//! drill files), detects each file's board role by name and by content, parses it with the
//! corresponding reader, and assembles a [`cam_model::Document`] whose layers carry the correct
//! [`cam_model::LayerRole`] and [`cam_model::Side`].

use std::path::{Path, PathBuf};
use std::time::Instant;

use cam_geom::{Bounds, Point2, Vec2};
use cam_model::{Board, Document, Entity, EntityKind, Layer, LayerRole, Provenance, Side};
use cam_units::Length;

use crate::naming;
use crate::{ImportError, ImportReport, PLACEMENT_MARGIN};

/// The role and side assigned to one fabrication file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardRole {
  /// The layer role.
  pub role: LayerRole,
  /// The board side.
  pub side: Side,
}

impl BoardRole {
  const fn new(role: LayerRole, side: Side) -> Self {
    Self { role, side }
  }
}

/// One file grouped into the fabrication set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupedFile {
  /// Absolute or original path to the file.
  pub path: PathBuf,
  /// File name as seen in the directory.
  pub file_name: String,
  /// Detected board role, if any.
  pub role: Option<BoardRole>,
  /// How the role was decided.
  pub detection: Detection,
}

/// How a file's role was decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detection {
  /// Decided from the file name and/or extension.
  Name,
  /// Decided from the file's content (attributes/signature).
  Content,
  /// Name and content agreed or content confirmed the name.
  NameAndContent,
  /// No fabrication role could be assigned.
  Unrecognized,
}

/// The result of grouping and importing a fabrication folder.
#[derive(Debug, Clone, PartialEq)]
pub struct FolderImport {
  /// The assembled PCB document.
  pub document: Document,
  /// Files that were recognized and imported, in directory order.
  pub imported: Vec<GroupedFile>,
  /// Files present but not assigned to a board role, including files that could not be read.
  pub unrecognized: Vec<PathBuf>,
  /// Non-fatal issues encountered while importing: a file that could not be read, a layer that
  /// failed to parse, geometry this reader could not represent faithfully, and so on. Every one of
  /// them names the file it belongs to.
  pub warnings: Vec<String>,
  /// What the import produced, and every construct it skipped instead of turning into geometry.
  ///
  /// A skipped construct is one shape of one file, reported with the file it came from and the
  /// command inside it. This is the folder's version of the per-file report
  /// [`crate::Imported::report`]: nothing is dropped without an entry here.
  pub report: ImportReport,
  /// How long each fabrication layer took to import, in directory order.
  ///
  /// The measurement a caller needs to attribute the cost of the folder: one entry per layer that
  /// was recognized and attempted, whether it produced geometry or was refused, so a refusal's price
  /// is visible and not an absence of a measurement. Plain wall-clock seconds; nothing is logged from
  /// here and no string has to be parsed to read it.
  pub layer_timings: Vec<LayerTiming>,
}

/// How long one fabrication layer took to import.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerTiming {
  /// File name as seen in the imported directory, so the entry names the layer it measures.
  pub file_name: String,
  /// The role the file was recognized as.
  pub role: BoardRole,
  /// Wall-clock seconds spent parsing and composing this layer, measured around that call alone.
  ///
  /// The elapsed time of the layer's parse and its geometry composition, not of reading the file or
  /// assembling the document. Never negative.
  pub seconds: f64,
}

/// What one Excellon file's tool table and body come to.
///
/// The three counts the corpus harness and FlatCAM both report for a drill file (`tools` and
/// `features`, with the features split into the holes and the slots this reader distinguishes). The
/// document layer carries the geometry; this carries the table the geometry is cut with, which a
/// layer of drill entities has nowhere to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrillTally {
  /// Tools the file declares, in the file's own order.
  pub tools: usize,
  /// Plunge holes the file asks for.
  pub holes: usize,
  /// Routed slots the file asks for.
  pub slots: usize,
}

/// The result of importing one loose fabrication artefact.
///
/// The single-file half of [`FolderImport`], and deliberately the same shape: a board assembled from
/// one Gerber or one Excellon file, what was left out of it, and what the reader made of it. The
/// `file` is the one entry [`FolderImport::imported`] would have had.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtifactImport {
  /// The assembled PCB document: one layer, because one file is one role and one side.
  pub document: Document,
  /// The file that produced it, with the role it was recognized as and how.
  pub file: GroupedFile,
  /// Non-fatal issues the reader raised about this file, each naming it.
  pub warnings: Vec<String>,
  /// What the import produced, and every construct it skipped instead of turning into geometry.
  pub report: ImportReport,
  /// The tool table and the feature counts, when the artefact is an Excellon drill file.
  ///
  /// `None` for a Gerber layer: an aperture table is a different thing (it is the layer's, and it
  /// belongs to `G-IMP-06`), and reporting an empty tally would say "no tools" where the truth is
  /// "no tool table in this file".
  pub drill: Option<DrillTally>,
}

/// Import one loose fabrication artefact — a single Gerber or Excellon file — as a board.
///
/// The counterpart of [`import_folder`] for the person holding one file: the role and side are
/// decided by [`detect_role`] from the name and the content, exactly as they are inside a folder, and
/// the file is read by the same reader, so the two entries cannot disagree about what a file is.
///
/// # Errors
///
/// * [`ImportError::Io`] when the file cannot be read.
/// * [`ImportError::Refused`] when neither the file name nor its `%TF.FileFunction` places it on the
///   board. A document layer carries a [`LayerRole`] and a [`Side`], and guessing them would paint
///   the wrong side of the board; the message names both things that would decide it.
/// * [`ImportError::Refused`] when the reader refuses the file, with the reader's own reason.
/// * [`ImportError::NothingImported`] when the file is recognized but yields no geometry, so a
///   successful call never hands back an empty board.
pub fn import_artifact(
  path: &Path,
  options: &crate::ImportOptions,
) -> Result<ArtifactImport, ImportError> {
  let bytes = std::fs::read(path).map_err(|error| ImportError::Io {
    path: path.display().to_string(),
    message: error.to_string(),
  })?;
  let file_name = path
    .file_name()
    .and_then(|name| name.to_str())
    .unwrap_or_default()
    .to_string();
  let (role, detection) = detect_role(&file_name, &bytes);
  let Some(role) = role else {
    return Err(ImportError::Refused {
      format: "artifact",
      reason: format!(
        "{}: neither the file name nor a %TF.FileFunction identifies a board layer, and every \
         document layer has a role and a side",
        path.display()
      ),
    });
  };
  let grouped = GroupedFile {
    path: path.to_path_buf(),
    file_name,
    role: Some(role),
    detection,
  };
  let format = layer_format(path, role);
  let mut warnings: Vec<String> = Vec::new();
  let mut report = ImportReport::new("artifact", options.tolerance);
  let parsed = parse_layer(path, &bytes, role, options.tolerance, &mut warnings, &mut report)
    .map_err(|message| ImportError::Refused {
      format,
      reason: message,
    })?
    .ok_or_else(|| ImportError::NothingImported {
      format,
      reason: "the file is recognized but produced no geometry".to_string(),
    })?;

  let drill = parsed.drill;
  let document = assemble_document(&[(grouped.clone(), parsed)], options.tolerance)?;
  Ok(ArtifactImport {
    document,
    file: grouped,
    warnings,
    report,
    drill,
  })
}

/// Scan `dir` and import it as a PCB board.
///
/// Recognized fabrication files are grouped by role (`top`/`bottom`/`mask`/`silk`/`outline`/`drill`)
/// using file name and content, parsed (Gerber or Excellon), and assembled into a [`Document`] with
/// correct [`LayerRole`] and [`Side`]. Board dimensions are derived from the outline when present,
/// otherwise from the bounds of all imported geometry.
///
/// # Errors
///
/// Returns [`ImportError::Io`] when the directory cannot be read, and [`ImportError::NothingImported`]
/// when no fabrication layer could be produced.
pub fn import_folder(
  dir: &Path,
  options: &crate::ImportOptions,
) -> Result<FolderImport, ImportError> {
  let entries = read_dir_sorted(dir)?;
  let mut imported: Vec<GroupedFile> = Vec::new();
  let mut unrecognized: Vec<PathBuf> = Vec::new();
  let mut warnings: Vec<String> = Vec::new();
  let mut report = ImportReport::new("folder", options.tolerance);
  let mut pending: Vec<(GroupedFile, ParsedLayer)> = Vec::new();
  let mut layer_timings: Vec<LayerTiming> = Vec::new();

  for path in entries {
    if !path.is_file() {
      continue;
    }
    let file_name = path
      .file_name()
      .and_then(|n| n.to_str())
      .unwrap_or("")
      .to_string();
    let bytes = match std::fs::read(&path) {
      Ok(bytes) => bytes,
      Err(error) => {
        warnings.push(format!("{}: could not be read: {error}", path.display()));
        unrecognized.push(path);
        continue;
      }
    };
    let (role, detection) = detect_role(&file_name, &bytes);
    let grouped = GroupedFile {
      path: path.clone(),
      file_name: file_name.clone(),
      role,
      detection,
    };
    let Some(role) = role else {
      unrecognized.push(path);
      continue;
    };

    let started = Instant::now();
    let outcome = parse_layer(
      &path,
      &bytes,
      role,
      options.tolerance,
      &mut warnings,
      &mut report,
    );
    // Recorded before the outcome is matched, not after: a layer that is refused costs this import
    // real time, and only timing the ones that succeed would attribute that time to nothing.
    layer_timings.push(LayerTiming {
      file_name: file_name.clone(),
      role,
      seconds: started.elapsed().as_secs_f64(),
    });

    match outcome {
      Ok(Some(parsed)) => {
        pending.push((grouped.clone(), parsed));
        imported.push(grouped);
      }
      Ok(None) => {
        warnings.push(format!(
          "{}: recognized as {:?}/{:?} but produced no geometry",
          path.display(),
          role.role,
          role.side
        ));
        imported.push(grouped);
      }
      Err(message) => {
        warnings.push(format!(
          "{}: recognized as {:?}/{:?} but skipped: {message}",
          path.display(),
          role.role,
          role.side
        ));
      }
    }
  }

  if pending.is_empty() {
    return Err(ImportError::NothingImported {
      format: "folder",
      reason: "no fabrication layer could be imported from this folder".to_string(),
    });
  }

  let document = assemble_document(&pending, options.tolerance)?;

  Ok(FolderImport {
    document,
    imported,
    unrecognized,
    warnings,
    report,
    layer_timings,
  })
}

#[derive(Debug, Clone)]
struct ParsedLayer {
  role: BoardRole,
  kinds: Vec<EntityKind>,
  provenance: Provenance,
  /// The aperture table that produced this layer's geometry, in the file's declaration order.
  /// Empty for an Excellon drill file and for a Gerber layer whose file declares none.
  apertures: Vec<cam_model::Aperture>,
  /// The tool table and the feature counts, when this layer came from an Excellon file.
  drill: Option<DrillTally>,
}

fn read_dir_sorted(dir: &Path) -> Result<Vec<PathBuf>, ImportError> {
  let read = std::fs::read_dir(dir).map_err(|error| ImportError::Io {
    path: dir.display().to_string(),
    message: error.to_string(),
  })?;
  let mut paths: Vec<PathBuf> = Vec::new();
  for entry in read {
    let entry = entry.map_err(|error| ImportError::Io {
      path: dir.display().to_string(),
      message: error.to_string(),
    })?;
    paths.push(entry.path());
  }
  paths.sort_by(|a, b| {
    a.file_name()
      .unwrap_or_default()
      .cmp(b.file_name().unwrap_or_default())
  });
  Ok(paths)
}

/// Detect a file's board role from its name and content.
pub fn detect_role(file_name: &str, bytes: &[u8]) -> (Option<BoardRole>, Detection) {
  let name_role = detect_role_by_name(file_name);
  let content_role = detect_role_by_content(bytes);

  match (name_role, content_role) {
    (Some(n), Some(c)) if n == c => (Some(n), Detection::NameAndContent),
    (Some(n), Some(_)) => (Some(n), Detection::Name),
    (Some(n), None) => (Some(n), Detection::Name),
    (None, Some(c)) => (Some(c), Detection::Content),
    (None, None) => (None, Detection::Unrecognized),
  }
}

fn detect_role_by_name(file_name: &str) -> Option<BoardRole> {
  let lower = file_name.to_ascii_lowercase();
  let stem = Path::new(&lower)
    .file_stem()
    .and_then(|s| s.to_str())
    .unwrap_or(&lower);
  let ext = Path::new(&lower)
    .extension()
    .and_then(|s| s.to_str())
    .unwrap_or("");

  // More specific masks/silks before generic top/bottom copper.
  if is_mask_top(stem, ext) {
    return Some(BoardRole::new(LayerRole::Mask, Side::Top));
  }
  if is_mask_bottom(stem, ext) {
    return Some(BoardRole::new(LayerRole::Mask, Side::Bottom));
  }
  if is_silk_top(stem, ext) {
    return Some(BoardRole::new(LayerRole::Silk, Side::Top));
  }
  if is_silk_bottom(stem, ext) {
    return Some(BoardRole::new(LayerRole::Silk, Side::Bottom));
  }
  if is_outline(stem, ext) {
    return Some(BoardRole::new(LayerRole::Outline, Side::Both));
  }
  if is_drill(stem, ext) {
    return Some(BoardRole::new(LayerRole::Drill, Side::Both));
  }
  if is_copper_top(stem, ext) {
    return Some(BoardRole::new(LayerRole::CopperTop, Side::Top));
  }
  if is_copper_bottom(stem, ext) {
    return Some(BoardRole::new(LayerRole::CopperBottom, Side::Bottom));
  }
  if is_copper_inner1(stem, ext) {
    return Some(BoardRole::new(LayerRole::CopperInner1, Side::Both));
  }
  if is_copper_inner2(stem, ext) {
    return Some(BoardRole::new(LayerRole::CopperInner2, Side::Both));
  }

  None
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
  needles.iter().any(|n| haystack.contains(n))
}

fn is_mask_top(stem: &str, ext: &str) -> bool {
  ext == "gts"
    || ext == "stc"
    || contains_any(
      stem,
      &[
        "f_mask",
        "f-mask",
        "f.mask",
        "mask_top",
        "mask-top",
        "top_mask",
        "top-mask",
        "soldermask_top",
        "soldermask-top",
        "soldermask.top",
        "masktop",
        "topmask",
        "tmask",
        "sm_top",
      ],
    )
    || stem == "mask-top"
    || stem == "mask_top"
}

fn is_mask_bottom(stem: &str, ext: &str) -> bool {
  ext == "gbs"
    || ext == "sts"
    || contains_any(
      stem,
      &[
        "b_mask",
        "b-mask",
        "b.mask",
        "mask_bottom",
        "mask-bottom",
        "bottom_mask",
        "bottom-mask",
        "soldermask_bottom",
        "soldermask-bottom",
        "soldermask.bottom",
        "maskbottom",
        "bottommask",
        "bmask",
        "sm_bottom",
      ],
    )
    || stem == "mask-bottom"
    || stem == "mask_bottom"
}

fn is_silk_top(stem: &str, ext: &str) -> bool {
  ext == "gto"
    || ext == "plc"
    || contains_any(
      stem,
      &[
        "f_silks",
        "f-silks",
        "f.silks",
        "f_silk",
        "f-silk",
        "f.silk",
        "silk_top",
        "silk-top",
        "top_silk",
        "top-silk",
        "legend_top",
        "legend-top",
        "silkscreen_top",
        "silkscreen-top",
        "f_silkscreen",
        "f-silkscreen",
        "silktop",
        "topsilk",
      ],
    )
    || stem == "silk-top"
    || stem == "silk_top"
}

fn is_silk_bottom(stem: &str, ext: &str) -> bool {
  ext == "gbo"
    || ext == "pls"
    || contains_any(
      stem,
      &[
        "b_silks",
        "b-silks",
        "b.silks",
        "b_silk",
        "b-silk",
        "b.silk",
        "silk_bottom",
        "silk-bottom",
        "bottom_silk",
        "bottom-silk",
        "legend_bottom",
        "legend-bottom",
        "silkscreen_bottom",
        "silkscreen-bottom",
        "b_silkscreen",
        "b-silkscreen",
        "silkbottom",
        "bottomsilk",
      ],
    )
    || stem == "silk-bottom"
    || stem == "silk_bottom"
}

fn is_outline(stem: &str, ext: &str) -> bool {
  ext == "gm1"
    || ext == "gko"
    || ext == "gml"
    || ext == "outline"
    || contains_any(
      stem,
      &[
        "edge_cuts",
        "edge-cuts",
        "edgecuts",
        "edge.cut",
        "outline",
        "boardoutline",
        "board_outline",
        "board-outline",
        "profile",
        "board_edge",
        "board-edge",
        "boardedge",
      ],
    )
}

fn is_drill(stem: &str, ext: &str) -> bool {
  ext == "drl"
    || ext == "xln"
    || ext == "exc"
    || contains_any(stem, &["drill", "pth", "npth", "hole", "holes"])
}

fn is_copper_top(stem: &str, ext: &str) -> bool {
  ext == "gtl"
    || ext == "cmp"
    || contains_any(
      stem,
      &[
        "f_cu",
        "f-cu",
        "f.cu",
        "top_copper",
        "top-copper",
        "top.copper",
        "copper_top",
        "copper-top",
        "front_copper",
        "front-copper",
      ],
    )
    || stem == "top"
    || stem == "cu_top"
}

fn is_copper_bottom(stem: &str, ext: &str) -> bool {
  ext == "gbl"
    || ext == "sol"
    || contains_any(
      stem,
      &[
        "b_cu",
        "b-cu",
        "b.cu",
        "bottom_copper",
        "bottom-copper",
        "bottom.copper",
        "copper_bottom",
        "copper-bottom",
        "back_copper",
        "back-copper",
      ],
    )
    || stem == "bottom"
    || stem == "cu_bottom"
}

/// Inner copper, first layer between the outer pair.
///
/// KiCad names it `inner1` in the corpus and `-In1_Cu.g1` in its own writer, and the extension alone
/// is `g1`; the spellings here are the ones a fabrication folder uses for that layer. The side is
/// `Both` because an inner layer is on neither outer face.
fn is_copper_inner1(stem: &str, ext: &str) -> bool {
  ext == "g1"
    || contains_any(
      stem,
      &[
        "inner1",
        "inner_1",
        "inner-1",
        "inner.1",
        "in1_cu",
        "in1-cu",
        "in1.cu",
        "inr1",
      ],
    )
}

/// Inner copper, second layer between the outer pair.
fn is_copper_inner2(stem: &str, ext: &str) -> bool {
  ext == "g2"
    || contains_any(
      stem,
      &[
        "inner2",
        "inner_2",
        "inner-2",
        "inner.2",
        "in2_cu",
        "in2-cu",
        "in2.cu",
        "inr2",
      ],
    )
}

fn detect_role_by_content(bytes: &[u8]) -> Option<BoardRole> {
  let head = &bytes[..bytes.len().min(65_536)];
  let text = String::from_utf8_lossy(head);

  // Excellon signature
  let trimmed = text.trim_start();
  if trimmed.starts_with("M48") || text.contains("\nM48") || text.contains("\rM48") {
    // could be drill; confirm with common markers
    if text.contains("METRIC") || text.contains("INCH") || text.contains('T') && text.contains('C')
    {
      return Some(BoardRole::new(LayerRole::Drill, Side::Both));
    }
  }

  // Gerber X2 / TF attributes
  for line in text.lines() {
    let line = line.trim();
    if let Some(inner) = line
      .strip_prefix("%TF.FileFunction,")
      .or_else(|| line.strip_prefix("%TF.FileFunction,"))
      .and_then(|s| s.strip_suffix("*%").or_else(|| s.strip_suffix("%")))
    {
      return file_function_role(inner);
    }
    // Also try to find FileFunction inside attribute blocks
    if let Some(pos) = line.find("FileFunction,") {
      let rest = &line[pos + "FileFunction,".len()..];
      let end = rest
        .find("*%")
        .or_else(|| rest.find('%'))
        .unwrap_or(rest.len());
      if let Some(role) = file_function_role(&rest[..end]) {
        return Some(role);
      }
    }
  }

  None
}

/// The layer number of an inner copper `%TF.FileFunction`, as `Copper,L<n>,Inr` writes it.
fn inner_layer_number(value: &str) -> Option<u32> {
  value
    .split(',')
    .find_map(|part| part.trim().strip_prefix('l')?.parse().ok())
}

fn file_function_role(value: &str) -> Option<BoardRole> {
  let v = value.to_ascii_lowercase();
  if v.starts_with("profile") {
    return Some(BoardRole::new(LayerRole::Outline, Side::Both));
  }
  if v.starts_with("copper") {
    if v.contains("top") || v.contains("l1") {
      return Some(BoardRole::new(LayerRole::CopperTop, Side::Top));
    }
    if v.contains("inr") || v.contains("inner") {
      // An inner layer is named by its position, `Copper,L2,Inr` / `Copper,L3,Inr`. Only the first
      // two inner layers have a role in this model, and an inner layer beyond them is left
      // unrecognized instead of being painted as one of the two that exist.
      return match inner_layer_number(&v) {
        Some(2) => Some(BoardRole::new(LayerRole::CopperInner1, Side::Both)),
        Some(3) => Some(BoardRole::new(LayerRole::CopperInner2, Side::Both)),
        _ => None,
      };
    }
    if v.contains("bot") || v.contains("l2") {
      return Some(BoardRole::new(LayerRole::CopperBottom, Side::Bottom));
    }
  }
  if v.starts_with("soldermask") {
    if v.contains("top") {
      return Some(BoardRole::new(LayerRole::Mask, Side::Top));
    }
    if v.contains("bot") {
      return Some(BoardRole::new(LayerRole::Mask, Side::Bottom));
    }
  }
  if v.starts_with("legend") || v.starts_with("silkscreen") {
    if v.contains("top") {
      return Some(BoardRole::new(LayerRole::Silk, Side::Top));
    }
    if v.contains("bot") {
      return Some(BoardRole::new(LayerRole::Silk, Side::Bottom));
    }
  }
  if v.starts_with("plated") || v.starts_with("nonplated") || v.contains("drill") {
    return Some(BoardRole::new(LayerRole::Drill, Side::Both));
  }
  None
}

/// The reader a file of this name and role is delivered to: its extension decides, and the role
/// decides when the extension says nothing (`docs/planning/flatcam-parity/02-…md` §3, divergence 3).
fn layer_format(path: &Path, role: BoardRole) -> &'static str {
  let extension = path
    .extension()
    .and_then(|extension| extension.to_str())
    .map(|extension| extension.to_ascii_lowercase())
    .unwrap_or_default();
  if matches!(role.role, LayerRole::Drill) || matches!(extension.as_str(), "drl" | "xln" | "exc") {
    "excellon"
  } else {
    "gerber"
  }
}

fn parse_layer(
  path: &Path,
  bytes: &[u8],
  role: BoardRole,
  tolerance: f64,
  warnings: &mut Vec<String>,
  report: &mut ImportReport,
) -> Result<Option<ParsedLayer>, String> {
  let text = String::from_utf8_lossy(bytes);
  let source = path.display().to_string();
  let is_drill = layer_format(path, role) == "excellon";

  let (kinds, drill, apertures) = if is_drill {
    let (kinds, tally) = parse_drill(&text, &source, warnings)?;
    (kinds, Some(tally), Vec::new())
  } else {
    let (kinds, apertures) = parse_gerber(&text, tolerance, &source, report)?;
    (kinds, None, apertures)
  };
  report.contours += kinds.len();

  if kinds.is_empty() {
    return Ok(None);
  }

  let provenance = Provenance {
    file: Some(path.display().to_string()),
    format: Some(if is_drill { "excellon" } else { "gerber" }.to_string()),
    ..Provenance::default()
  };

  Ok(Some(ParsedLayer {
    role,
    kinds,
    provenance,
    apertures,
    drill,
  }))
}

// A malformed construct in a Gerber layer does not lose the layer: the reader skips that construct
// and says which one, so the rest of the copper still imports. The location names the file first,
// because the report belongs to the whole folder and `command 7` alone would not say whose.
fn parse_gerber(
  text: &str,
  tolerance: f64,
  source: &str,
  report: &mut ImportReport,
) -> Result<(Vec<EntityKind>, Vec<cam_model::Aperture>), String> {
  let gerber = cam_gerber::parse(text).map_err(|e| e.to_string())?;
  let (region, skipped) = gerber
    .image_reporting(cam_geom::TolerancePolicy::uniform(tolerance))
    .map_err(|e| e.to_string())?;
  let apertures = produced_apertures(&gerber, &skipped);
  for skip in skipped {
    report.skip(
      skip.construct,
      skip.reason,
      Some(format!("{source}: {}", skip.location)),
    );
  }
  Ok((
    region
      .boundaries
      .into_iter()
      .map(|contour| EntityKind::Contour { contour })
      .collect(),
    apertures,
  ))
}

/// The apertures that produced this layer's geometry, in the file's declaration order, each with the
/// flashes it stamped.
///
/// A table entry is exposed only when a flash, a draw or an arc selected it *and* the image builder
/// turned that construct into geometry. Two kinds of entry are therefore left out, and both are
/// entries a layer does not have: one the file declares and never selects, and one whose only
/// construct is skipped (`Skipped.location` names the command as `command N`, which is the reader's
/// documented format). A draw or an arc inside `G36`/`G37` is a region edge, not a stroke, so it
/// carries no aperture even though one is selected; a flash is built wherever it appears, so it does.
///
/// A flash's position is recorded on the aperture it selected, and only when that flash produced
/// geometry: the imaged contour keeps the shape but loses the fact that it was stamped, and the
/// position is what an export needs to write the `D03` back.
fn produced_apertures(
  gerber: &cam_gerber::Gerber,
  skipped: &[cam_gerber::Skipped],
) -> Vec<cam_model::Aperture> {
  use std::collections::{BTreeMap, BTreeSet};

  let skipped_commands: BTreeSet<usize> = skipped
    .iter()
    .filter_map(|skip| skip.location.strip_prefix("command "))
    .filter_map(|index| index.parse().ok())
    .collect();

  let mut produced: BTreeSet<u32> = BTreeSet::new();
  let mut flashes: BTreeMap<u32, Vec<cam_geom::Point2>> = BTreeMap::new();
  let mut selected: Option<u32> = None;
  let mut in_region = false;
  for (index, command) in gerber.commands.iter().copied().enumerate() {
    match command {
      cam_gerber::Command::SelectAperture(code) => selected = Some(code),
      cam_gerber::Command::RegionBegin => in_region = true,
      cam_gerber::Command::RegionEnd => in_region = false,
      cam_gerber::Command::Flash { at } => {
        if !skipped_commands.contains(&index) {
          if let Some(code) = selected {
            produced.insert(code);
            flashes.entry(code).or_default().push(at);
          }
        }
      }
      cam_gerber::Command::Line { .. } | cam_gerber::Command::Arc { .. } if !in_region => {
        if !skipped_commands.contains(&index) {
          produced.extend(selected);
        }
      }
      cam_gerber::Command::Move { .. }
      | cam_gerber::Command::Line { .. }
      | cam_gerber::Command::Arc { .. }
      | cam_gerber::Command::Polarity(_) => {}
    }
  }

  gerber
    .apertures
    .iter()
    .filter(|aperture| produced.contains(&aperture.code))
    .map(|aperture| cam_model::Aperture {
      code: aperture.code,
      template: aperture.template.clone(),
      parameters: aperture.parameters.clone(),
      flashes: flashes.remove(&aperture.code).unwrap_or_default(),
    })
    .collect()
}

fn parse_drill(
  text: &str,
  source: &str,
  warnings: &mut Vec<String>,
) -> Result<(Vec<EntityKind>, DrillTally), String> {
  let excellon = cam_excellon::parse(text).map_err(|e| e.to_string())?;
  let mut kinds = Vec::new();
  let mut holes = 0;
  let mut slots = 0;
  let tools = excellon.tools;
  for feature in &excellon.features {
    match *feature {
      cam_excellon::Feature::Hole { tool, at } => {
        let Some(diameter) = tool_diameter(&tools, tool) else {
          return Err(undefined_tool(tool));
        };
        let diameter = diameter.max(0.002);
        holes += 1;
        kinds.push(EntityKind::Drill {
          center: at,
          diameter: Length::from_mm(diameter),
        });
      }
      cam_excellon::Feature::Slot { tool, from, to } => {
        let Some(diameter) = tool_diameter(&tools, tool) else {
          return Err(undefined_tool(tool));
        };
        let diameter = diameter.max(0.002);
        let dx = to.x - from.x;
        let dy = to.y - from.y;
        if (dx * dx + dy * dy).sqrt() < 1e-9 {
          // A slot that starts and ends in the same place is a drill hit: the tool's centre at
          // that point is the exact geometry, not an approximation, so it is imported and reported.
          warnings.push(format!(
            "{source}: a zero-length slot is imported as a {diameter:.3} mm hole"
          ));
          let mid = Point2::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
          holes += 1;
          kinds.push(EntityKind::Drill {
            center: mid,
            diameter: Length::from_mm(diameter),
          });
        } else {
          slots += 1;
          kinds.push(EntityKind::Slot {
            start: from,
            end: to,
            width: Length::from_mm(diameter),
          });
        }
      }
    }
  }
  Ok((
    kinds,
    DrillTally {
      tools: tools.len(),
      holes,
      slots,
    },
  ))
}

/// The error a feature that names a tool the file never defines reports.
///
/// The diameter is unknown, and substituting one would invent geometry the file does not describe. The
/// file is refused whole rather than trimmed: a drill layer quietly missing the features whose tool was
/// undefined would reach the machine as a board with holes left out.
fn undefined_tool(tool: u32) -> String {
  format!("a drill feature references undefined tool T{tool}")
}

fn tool_diameter(tools: &[cam_excellon::Tool], number: u32) -> Option<f64> {
  tools
    .iter()
    .find(|t| t.number == number)
    .map(|t| t.diameter.mm())
}

fn assemble_document(
  layers: &[(GroupedFile, ParsedLayer)],
  _tolerance: f64,
) -> Result<Document, ImportError> {
  // Compute overall bounds and outline bounds
  let mut all_bounds = Bounds::empty();
  let mut outline_bounds = Bounds::empty();
  for (_, parsed) in layers {
    for kind in &parsed.kinds {
      let b = entity_kind_bounds(kind);
      all_bounds = all_bounds.union(b);
      if matches!(parsed.role.role, LayerRole::Outline) {
        outline_bounds = outline_bounds.union(b);
      }
    }
  }
  let board_bounds = if outline_bounds.is_empty() {
    all_bounds
  } else {
    outline_bounds
  };
  if board_bounds.is_empty() {
    return Err(ImportError::NothingImported {
      format: "folder",
      reason: "imported layers have no bounds".to_string(),
    });
  }

  let offset = Vec2::new(
    PLACEMENT_MARGIN - board_bounds.min.x,
    PLACEMENT_MARGIN - board_bounds.min.y,
  );

  let mut board = Board::default_board();
  board.width = Length::from_mm(board_bounds.width() + 2.0 * PLACEMENT_MARGIN);
  board.height = Length::from_mm(board_bounds.height() + 2.0 * PLACEMENT_MARGIN);

  let mut document = Document::new(board);
  let mut entity_counter: usize = 1;

  let mut used_names: std::collections::HashSet<String> = std::collections::HashSet::new();
  for (grouped, parsed) in layers {
    let key = (parsed.role.role, parsed.role.side);
    let li = if let Some((idx, _)) = document
      .layers
      .iter()
      .enumerate()
      .find(|(_, l)| l.role == key.0 && l.side == key.1)
    {
      idx
    } else {
      let id = default_layer_id(parsed.role.role, parsed.role.side);
      let base_name = naming::file_stem_name(&grouped.file_name);
      let name = naming::unique_layer_name(&base_name, &used_names);
      used_names.insert(name.clone());
      let layer = Layer {
        id,
        name,
        role: parsed.role.role,
        side: parsed.role.side,
        color: default_color(parsed.role.role, parsed.role.side),
        visible: true,
        apertures: translate_apertures(&parsed.apertures, offset),
        entities: Vec::new(),
        source: parsed.provenance.clone(),
      };
      document.layers.push(layer);
      document.layers.len() - 1
    };

    for kind in &parsed.kinds {
      let kind = translate_entity_kind(kind, offset)
        .map_err(|e| ImportError::parse_plain("folder", e.to_string()))?;
      document.layers[li].entities.push(Entity {
        id: format!("E{entity_counter}"),
        kind,
        source: parsed.provenance.clone(),
      });
      entity_counter += 1;
    }
  }

  document.layers.retain(|l| !l.entities.is_empty());

  document
    .validate()
    .map_err(|e| ImportError::parse_plain("folder", e.to_string()))?;

  Ok(document)
}

fn entity_kind_bounds(kind: &EntityKind) -> Bounds {
  match kind {
    EntityKind::Contour { contour } => contour.bounds(),
    EntityKind::Drill { center, diameter } => {
      let r = diameter.mm() / 2.0;
      Bounds::empty()
        .include(Point2::new(center.x - r, center.y - r))
        .include(Point2::new(center.x + r, center.y + r))
    }
    EntityKind::Slot { start, end, width } => {
      let r = width.mm() / 2.0;
      let mut bounds = Bounds::empty();
      for point in [start, end] {
        bounds = bounds
          .include(Point2::new(point.x - r, point.y - r))
          .include(Point2::new(point.x + r, point.y + r));
      }
      bounds
    }
  }
}

fn translate_entity_kind(
  kind: &EntityKind,
  offset: Vec2,
) -> Result<EntityKind, cam_geom::GeomError> {
  match kind {
    EntityKind::Contour { contour } => Ok(EntityKind::Contour {
      contour: cam_geom::transform::translate(contour, offset)?,
    }),
    EntityKind::Drill { center, diameter } => Ok(EntityKind::Drill {
      center: Point2::new(center.x + offset.x, center.y + offset.y),
      diameter: *diameter,
    }),
    EntityKind::Slot { start, end, width } => Ok(EntityKind::Slot {
      start: Point2::new(start.x + offset.x, start.y + offset.y),
      end: Point2::new(end.x + offset.x, end.y + offset.y),
      width: *width,
    }),
  }
}

/// Put an aperture table's flashes in document coordinates, the same translation its contours get.
///
/// A definition is a size and carries no position, so only the flashes move. Leaving them in source
/// coordinates would re-emit a `D03` somewhere else than the region of the same flash, which is the
/// one thing the export cannot recover from the contours.
fn translate_apertures(
  apertures: &[cam_model::Aperture],
  offset: Vec2,
) -> Vec<cam_model::Aperture> {
  apertures
    .iter()
    .map(|aperture| cam_model::Aperture {
      code: aperture.code,
      template: aperture.template.clone(),
      parameters: aperture.parameters.clone(),
      flashes: aperture
        .flashes
        .iter()
        .map(|at| Point2::new(at.x + offset.x, at.y + offset.y))
        .collect(),
    })
    .collect()
}

fn default_layer_id(role: LayerRole, side: Side) -> String {
  match (role, side) {
    (LayerRole::CopperTop, _) => "copper_top".to_string(),
    (LayerRole::CopperBottom, _) => "copper_bottom".to_string(),
    (LayerRole::CopperInner1, _) => "copper_inner1".to_string(),
    (LayerRole::CopperInner2, _) => "copper_inner2".to_string(),
    (LayerRole::Mask, Side::Top) => "mask_top".to_string(),
    (LayerRole::Mask, Side::Bottom) => "mask_bottom".to_string(),
    (LayerRole::Mask, _) => "mask".to_string(),
    (LayerRole::Silk, Side::Top) => "silk_top".to_string(),
    (LayerRole::Silk, Side::Bottom) => "silk_bottom".to_string(),
    (LayerRole::Silk, _) => "silk".to_string(),
    (LayerRole::Outline, _) => "outline".to_string(),
    (LayerRole::Drill, _) => "drill".to_string(),
    (LayerRole::Keepout, _) => "keepout".to_string(),
  }
}

fn default_color(role: LayerRole, side: Side) -> String {
  match (role, side) {
    (LayerRole::CopperTop, _) => "#c87533".to_string(),
    (LayerRole::CopperBottom, _) => "#3375c8".to_string(),
    (LayerRole::CopperInner1, _) => "#6ec8be".to_string(),
    (LayerRole::CopperInner2, _) => "#aa78dc".to_string(),
    (LayerRole::Mask, Side::Top) => "#2e8b57".to_string(),
    (LayerRole::Mask, Side::Bottom) => "#1e6b47".to_string(),
    (LayerRole::Mask, _) => "#2e8b57".to_string(),
    (LayerRole::Silk, Side::Top) => "#f0f0f0".to_string(),
    (LayerRole::Silk, Side::Bottom) => "#d0d0d0".to_string(),
    (LayerRole::Silk, _) => "#f0f0f0".to_string(),
    (LayerRole::Outline, _) => "#ffff00".to_string(),
    (LayerRole::Drill, _) => "#808080".to_string(),
    (LayerRole::Keepout, _) => "#ff00ff".to_string(),
  }
}


