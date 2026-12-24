use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};

use cam_app::AppState;
use cam_model::{Board, Document, OriginCorner};
use cam_store::tool_edit::{
  duplicate_tool, new_tool, next_tool_number, rendered_name, WriteToolError,
};
use cam_store::tools::{StoredTool, ToolKind, ToolLibrary, stored_tool_for_id};
use cam_units::{Angle, Length};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

mod board_geometry;
mod export;
mod gcode;
mod pdf;
mod plan;
mod posts;
mod program;
mod script;
mod simulation;
mod view;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandErrorDto {
  pub code: String,
  pub message: String,
}

impl CommandErrorDto {
  fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
    Self {
      code: code.into(),
      message: message.into(),
    }
  }

  fn state_poisoned() -> Self {
    Self::new("state_poisoned", "runtime state poisoned")
  }
}

const MAX_RECENTS: usize = 10;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecentProjectDto {
  pub name: String,
  pub path: String,
  pub last_opened: String,
}

fn recents_file(data_dir: &Path) -> PathBuf {
  data_dir.join("recents.json")
}

fn read_recents(data_dir: &Path) -> Vec<RecentProjectDto> {
  let path = recents_file(data_dir);
  let text = match fs::read_to_string(&path) {
    Ok(text) => text,
    Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
    Err(_) => return Vec::new(),
  };
  let mut recents = serde_json::from_str::<Vec<RecentProjectDto>>(&text).unwrap_or_default();
  recents.truncate(MAX_RECENTS);
  recents
}

fn write_recents(data_dir: &Path, recents: &[RecentProjectDto]) -> Result<(), CommandErrorDto> {
  fs::create_dir_all(data_dir)
    .map_err(|e| CommandErrorDto::new("recents_dir_failed", e.to_string()))?;
  let path = recents_file(data_dir);
  let tmp = path.with_file_name("recents.json.tmp");
  let mut entries: Vec<RecentProjectDto> = recents.to_vec();
  entries.truncate(MAX_RECENTS);
  let text = serde_json::to_string_pretty(&entries)
    .map_err(|e| CommandErrorDto::new("recents_serialize_failed", e.to_string()))?;
  fs::write(&tmp, text).map_err(|e| CommandErrorDto::new("recents_write_failed", e.to_string()))?;
  fs::rename(&tmp, &path).map_err(|e| {
    let _ = fs::remove_file(&tmp);
    CommandErrorDto::new("recents_rename_failed", e.to_string())
  })
}

fn push_recent(recents: &mut Vec<RecentProjectDto>, path: &Path) {
  let path_str = path.to_string_lossy().into_owned();
  let name = path
    .file_stem()
    .map(|s| s.to_string_lossy().into_owned())
    .unwrap_or_else(|| path_str.clone());
  recents.retain(|r| r.path != path_str);
  recents.insert(
    0,
    RecentProjectDto {
      name,
      path: path_str,
      last_opened: String::new(),
    },
  );
  recents.truncate(MAX_RECENTS);
}

/// The window's outer geometry when it last closed, restored at startup (145 T4, S11).
///
/// Stored physical: a relaunch on the same display lands exactly on the window the operator left. A
/// maximized close is presentation, not the geometry the operator chose, so the flag is kept apart
/// and a maximized close never overwrites the stored normal-state geometry.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowGeometryDto {
  pub x: i32,
  pub y: i32,
  pub width: u32,
  pub height: u32,
  /// Whether the window was maximized when it last closed.
  pub maximized: bool,
}

/// The settings file's version tag (145 T4, S11).
///
/// The tag is what makes the file self-describing: a build that meets a version it does not know
/// refuses the file with its own code instead of silently reading what it can and guessing at the
/// rest. This build writes and accepts exactly this version; a file without a tag is the pre-tag
/// format and loads as this version.
const SETTINGS_VERSION: u32 = 1;

fn default_settings_version() -> u32 {
  SETTINGS_VERSION
}

/// The built-in display settings (145 T6, S16 + S17): absence in the file is these values, and the
/// settings answers carry them so a reader — the settings dialog, the viewport organisms — never
/// guesses what absence means.
const DEFAULT_GRID_MM: f64 = 1.0;
const DEFAULT_SNAP_MAX_MM: f64 = 0.0;
const DEFAULT_UNITS: &str = "mm";
const DEFAULT_UNITS_PRECISION: u32 = 2;
/// The interface language the copy answers in by default (145 T6, S18).
const DEFAULT_LANGUAGE: &str = "en";

/// The display units `update_settings` may write (145 T6, S17). Anything else is refused with its
/// own code before anything is repaired or written.
const DISPLAY_UNITS: [&str; 2] = ["mm", "in"];

/// The interface languages the frontend declares a catalogue for (145 T6, S18). Anything else is
/// refused on write with its own code, like the units; a value already in the file that this list
/// no longer names resolves to English on read — an absent catalogue is not an error.
const LANGUAGES: [&str; 2] = ["en", "es"];

/// The machining values the program dialog remembers between sessions (148 T5, S9 · G-EXP-11).
///
/// Every field is optional on the wire, like the rest of `SettingsDto`: the theme surfaces send
/// only `theme`, and an absent field is "not sent", never a zero. The dialog sends the whole set it
/// shows, so a value it wrote is exactly what the settings file keeps.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MachiningSettingsDto {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub diameter_mm: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub feed_mm_per_min: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub plunge_mm_per_min: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub spindle_rpm: Option<f64>,
}

// `Eq` is gone with the display settings: the grid and snap distances are millimetre floats, and
// nothing keys or sets on settings — every comparison is field-wise.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
  pub theme: String,
  /// Post-processor the operator last chose for `Export G-code`, so the open dialog starts there.
  ///
  /// `None` until a post is chosen: absent is absence, never an empty string. The key is optional on
  /// the way in because the theme surfaces send `SettingsDto` with only `theme` (`src/lib/ds/theme.ts`,
  /// `SettingsDialog`).
  #[serde(default)]
  pub post_processor_path: Option<String>,
  /// The window's outer geometry when it last closed.
  ///
  /// `None` until one close captured it: absent is absence, and a theme-only write carries no
  /// geometry, so the key is optional on the way in and skipped on the way out while nothing has been
  /// captured yet.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub window: Option<WindowGeometryDto>,
  /// Whether the operator let the app write the open document to disk on a timer (145 T5, S14).
  ///
  /// The flag is `Option<bool>`, not `bool`, for the same reason the post path and the window are
  /// options: the theme surfaces send `SettingsDto` with only `theme`, and on a plain defaulted
  /// bool that payload is indistinguishable from an explicit "off" — a theme toggle would silently
  /// stop a running autosave. Absent means off, and the update keeps the stored value when a
  /// partial write carries none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub autosave: Option<bool>,
  /// Spacing of the minor grid lines along X, in millimetres (145 T6, S16).
  ///
  /// Optional on the way in like `autosave`: the theme surfaces send only `theme`, so a partial
  /// write must be distinguishable from "not sent". Absence is the built-in `DEFAULT_GRID_MM`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub grid_x: Option<f64>,
  /// Spacing of the minor grid lines along Y, in millimetres (145 T6, S16). Same option rules.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub grid_y: Option<f64>,
  /// Distance within which a board point snaps to the grid, in millimetres (145 T6, S16).
  ///
  /// `0` — the built-in `DEFAULT_SNAP_MAX_MM` — never snaps.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub snap_max: Option<f64>,
  /// The workspace page the view lays under the board (145 T6, S16).
  ///
  /// Double option (review R1-001/R3-001): "Off" is a value — a present key (even `null`) clears.
  #[serde(default, deserialize_with = "deserialize_workspace_presence")]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub workspace: Option<Option<String>>,
  /// The unit the length readouts name (145 T6, S17).
  ///
  /// Validated on write against `DISPLAY_UNITS` with its own refusal code; the board payload keeps
  /// publishing millimetres whatever this says.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub units: Option<String>,
  /// Decimals of the unit readouts (145 T6, S17).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub units_precision: Option<u32>,
  /// The interface language of the copy (145 T6, S18).
  ///
  /// Optional on the way in like every other display setting: the theme surfaces send only
  /// `theme`, and a partial write must be distinguishable from "not sent". Absence resolves to
  /// `DEFAULT_LANGUAGE`; an unknown value answers English on read — a missing catalogue is not an
  /// error, the interface stays in English and the app keeps working.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub language: Option<String>,
  /// The machining values the program dialog last used (148 T5, S9).
  ///
  /// Optional on the way in like the rest: absent keeps the stored set, so a theme-only write does
  /// not forget what the dialog remembered. Absent is absence, never a set of zeros.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub machining: Option<MachiningSettingsDto>,
  /// The file's version tag, written on every save.
  #[serde(default = "default_settings_version")]
  pub version: u32,
}

impl Default for SettingsDto {
  fn default() -> Self {
    Self {
      theme: "dark".to_string(),
      post_processor_path: None,
      window: None,
      autosave: None,
      grid_x: None,
      grid_y: None,
      snap_max: None,
      workspace: None,
      units: None,
      units_precision: None,
      language: None,
      machining: None,
      version: SETTINGS_VERSION,
    }
  }
}

/// A settings file the operator named: the export target or the import source (148 T5, S10).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsFileRequest {
  pub path: String,
}

fn settings_file(data_dir: &Path) -> PathBuf {
  data_dir.join("settings.json")
}

/// A present key (even `null`) means the caller spoke; a missing key is "not sent" (R1-001).
fn deserialize_workspace_presence<'de, D: serde::Deserializer<'de>>(
  deserializer: D,
) -> Result<Option<Option<String>>, D::Error> {
  Ok(Some(Option::<String>::deserialize(deserializer)?))
}

/// Fill every absent display setting with its built-in value (145 T6, S16 + S17).
///
/// The answers `get_settings` and `update_settings` give carry the effective values, so a reader
/// never has to guess what absence means; an unset page answers as off, never as "unset".
fn resolve_display_defaults(settings: &mut SettingsDto) {
  if settings.grid_x.is_none() {
    settings.grid_x = Some(DEFAULT_GRID_MM);
  }
  if settings.grid_y.is_none() {
    settings.grid_y = Some(DEFAULT_GRID_MM);
  }
  if settings.snap_max.is_none() {
    settings.snap_max = Some(DEFAULT_SNAP_MAX_MM);
  }
  if settings.units.is_none() {
    settings.units = Some(DEFAULT_UNITS.to_string());
  }
  if settings.units_precision.is_none() {
    settings.units_precision = Some(DEFAULT_UNITS_PRECISION);
  }
  if settings.language.is_none() || !LANGUAGES.contains(&settings.language.as_deref().unwrap_or("")) {
    settings.language = Some(DEFAULT_LANGUAGE.to_string());
  }
  if settings.workspace.is_none() {
    settings.workspace = Some(None);
  }
}

/// Refuse an update whose unit is not one the app declares (145 T6, S17).
///
/// A bad value is the caller's mistake, not a value to store beside the good ones: the refusal
/// comes before anything is repaired or written, so the stored settings and the file stay exactly
/// as they were.
fn validate_units(units: Option<&str>) -> Result<(), CommandErrorDto> {
  if let Some(units) = units {
    if !DISPLAY_UNITS.contains(&units) {
      return Err(CommandErrorDto::new(
        "settings_units_invalid",
        format!(
          "units must be one of {} (mm or in), got {:?}",
          DISPLAY_UNITS.join(", "),
          units
        ),
      ));
    }
  }
  Ok(())
}

/// Refuse an update whose language is not one the app declares (145 T6, S18). Same refusal rules
/// as the units: the caller's mistake never reaches the file. An unknown value already stored in
/// the file is a read-time fallback to English, not a refusal.
fn validate_language(language: Option<&str>) -> Result<(), CommandErrorDto> {
  if let Some(language) = language {
    if !LANGUAGES.contains(&language) {
      return Err(CommandErrorDto::new(
        "settings_language_invalid",
        format!(
          "language must be one of {} (en or es), got {:?}",
          LANGUAGES.join(", "),
          language
        ),
      ));
    }
  }
  Ok(())
}

/// What reading the settings file produced.
///
/// The version tag is read before the full schema, and it decides between the last three: a file
/// without one is the pre-tag format this build upgrades from, this build's tag is accepted, and any
/// other tag is refused — never silently read as far as it parses, because the values it carries
/// belong to a format this build does not know. A file that does not even reach a tag is
/// `Unreadable`: it is not "no file", and it is never overwritten.
enum SettingsLoad {
  /// No file: the documented defaults apply, and the only outcome a capture may write over.
  Defaults,
  /// Parsed, and its version tag is this build's.
  Loaded(SettingsDto),
  /// Parsed, but written by a version this build does not know — whether or not the rest of its
  /// schema parses, because a future build may have changed its fields.
  VersionUnsupported {
    /// The tag the file carries.
    found: u32,
  },
  /// A file this build cannot read: not JSON, not an object, or no tag and no parse. It starts the
  /// app on defaults like `Defaults` does, but it is somebody's data this build could not interpret,
  /// so it is never overwritten by a background write.
  Unreadable,
}

fn load_settings(data_dir: &Path) -> SettingsLoad {
  let path = settings_file(data_dir);
  match fs::read_to_string(&path) {
    Ok(text) => load_settings_text(&text),
    // Genuinely no file: the one outcome a capture may write over.
    Err(err) if err.kind() == std::io::ErrorKind::NotFound => SettingsLoad::Defaults,
    // A file that exists but cannot be read — invalid UTF-8, a permission problem, a directory
    // where the file should be — is not absence: it is bytes this build could not interpret, and
    // it is never overwritten.
    Err(_) => SettingsLoad::Unreadable,
  }
}

/// Interpret settings-file text: the one rule the startup read and the preferences import share
/// (148 T5, S10), so an imported file is accepted or refused exactly like the file it replaces.
fn load_settings_text(text: &str) -> SettingsLoad {
  // The tag is inspected before the full deserialization: a file written by a version whose schema
  // changed does not parse as `SettingsDto` any more, and folding that into "no file" is what let a
  // capture write over a future file. What the tag says decides; the body only decides between
  // `Loaded` and `Unreadable`.
  let json = match serde_json::from_str::<serde_json::Value>(&text) {
    Ok(json) => json,
    Err(_) => return SettingsLoad::Unreadable,
  };
  if !json.is_object() {
    return SettingsLoad::Unreadable;
  }
  match json.get("version").and_then(serde_json::Value::as_u64) {
    Some(found) if found != u64::from(SETTINGS_VERSION) => {
      return SettingsLoad::VersionUnsupported {
        found: found as u32,
      };
    }
    _ => {}
  }
  match serde_json::from_str::<SettingsDto>(&text) {
    Ok(settings) if settings.version == SETTINGS_VERSION => SettingsLoad::Loaded(settings),
    Ok(settings) => SettingsLoad::VersionUnsupported {
      found: settings.version,
    },
    Err(_) => SettingsLoad::Unreadable,
  }
}

/// The settings a runtime starts on: the file's values when it is accepted, the defaults otherwise.
///
/// The refusal (`VersionUnsupported`) is not carried in the state on purpose: `get_settings` answers
/// it by reading the same file, so the runtime never holds a second copy of "why" that could drift
/// from what is on disk, and a refused file is left untouched until an explicit write heals it.
fn load_accepted_settings(data_dir: &Path) -> SettingsDto {
  match load_settings(data_dir) {
    SettingsLoad::Loaded(settings) => settings,
    _ => SettingsDto::default(),
  }
}

/// Write `text` to `path` through a sibling temporary and a rename.
///
/// The one atomic write every settings file uses (148 T5, S10): a reader never sees a half-written
/// file, and a failed write leaves the previous bytes in place. The error codes are the caller's,
/// so each command keeps naming its own failures.
fn write_text_atomic(
  path: &Path,
  text: &str,
  dir_code: &str,
  write_code: &str,
  rename_code: &str,
) -> Result<(), CommandErrorDto> {
  if let Some(parent) = path.parent() {
    if !parent.as_os_str().is_empty() {
      fs::create_dir_all(parent).map_err(|e| CommandErrorDto::new(dir_code, e.to_string()))?;
    }
  }
  let file_name = path
    .file_name()
    .ok_or_else(|| CommandErrorDto::new(write_code, format!("{} has no file name", path.display())))?;
  let tmp = path.with_file_name(format!("{}.tmp", file_name.to_string_lossy()));
  fs::write(&tmp, text).map_err(|e| CommandErrorDto::new(write_code, e.to_string()))?;
  fs::rename(&tmp, path).map_err(|e| {
    let _ = fs::remove_file(&tmp);
    CommandErrorDto::new(rename_code, e.to_string())
  })
}

fn write_settings(data_dir: &Path, settings: &SettingsDto) -> Result<(), CommandErrorDto> {
  let path = settings_file(data_dir);
  let text = serde_json::to_string_pretty(settings)
    .map_err(|e| CommandErrorDto::new("settings_serialize_failed", e.to_string()))?;
  write_text_atomic(
    &path,
    &text,
    "settings_dir_failed",
    "settings_write_failed",
    "settings_rename_failed",
  )
}

struct RuntimeState {
  app: AppState,
  path: Option<PathBuf>,
  /// The archive entries this build does not interpret, carried from the last open.
  ///
  /// They belong to the file `path` names, so the two are written as a pair and nowhere else:
  /// `open_document_impl` fills both, `new_document_impl` and a pristine import clear both, and a
  /// save only names a file its entries came from or is about to be written into. There are entries
  /// only while there is a file to write them into, which is what keeps a save from copying one
  /// document's entries into another's archive.
  extras: BTreeMap<String, Vec<u8>>,
  data_dir: Option<PathBuf>,
  recents: Vec<RecentProjectDto>,
  settings: SettingsDto,
}

/// The one runtime the commands share. The second field is the polled import stage
/// ([`ImportStage`]): it lives beside the lock instead of inside it because the progress read must
/// answer without taking the mutex the import itself uses (145 T7, S19) — a stage write or read
/// never holds the lock, and while the lock is held by anyone the stage is still observable.
struct AppRuntime(Mutex<RuntimeState>, AtomicU8);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentStatusDto {
  pub schema: String,
  pub document_schema: String,
  pub dirty: bool,
  pub path: Option<String>,
  pub layer_count: usize,
  pub toolpath_count: usize,
  pub board_width_mm: f64,
  pub board_height_mm: f64,
  pub board_thickness_mm: f64,
}

/// What the About dialog shows (149 T2, S2 · G-UI-18): the Tauri manifest's version and the
/// document schema this build reads and writes.
///
/// Both are answered from their owner instead of being typed in the page: [`tauri_manifest_version`]
/// parses the manifest embedded at build time, and `document_schema` is `cam_model::DOCUMENT_SCHEMA`
/// itself. The frontend never hard-codes either string.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoDto {
  pub schema: String,
  pub version: String,
  pub document_schema: String,
}

/// What the Report a bug dialog shows (149 T3, S3 · G-UI-17): the version the About dialog
/// already shows, the platform this binary runs on, and the panic log file only when it exists.
///
/// The version comes from the same owner as [`AppInfoDto`]'s ([`tauri_manifest_version`]), the
/// platform from the Rust target that compiled this binary (`std::env::consts`), never from the
/// page. `log_path` is `None` when no log has been written, so the page can say that plainly
/// instead of printing a path that would lead nowhere.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BugReportInfoDto {
  pub schema: String,
  pub version: String,
  pub system: String,
  pub log_path: Option<String>,
}

/// The version declared by `src-tauri/tauri.conf.json`, read from the manifest itself.
///
/// `include_str!` embeds the manifest in the binary at build time, so the running app cannot show a
/// version other than the one it was built from. `env!("CARGO_PKG_VERSION")` would answer the crate
/// package version instead: today the two agree, but they are separate sources that can drift, and
/// the criterion names the Tauri manifest. The parse cannot fail in a tested build (the test reads
/// the same file), and a malformed manifest reaches the dialog as a caught command panic rather
/// than as a wrong number.
fn tauri_manifest_version() -> &'static str {
  static VERSION: OnceLock<String> = OnceLock::new();
  VERSION
    .get_or_init(|| {
      let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json"))
          .expect("tauri.conf.json is valid JSON");
      manifest["version"]
        .as_str()
        .expect("tauri.conf.json declares a string version")
        .to_owned()
    })
    .as_str()
}

/// What opening a fabrication folder produced, and what the operator has to be told about it.
///
/// A folder import is not silent: the files it could not recognize and the warnings it raised are
/// counted here, so the page can say how many artefacts entered and how many were left out. The
/// document state travels with them because the import replaces the open document.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSourcesDto {
  pub schema: String,
  pub document: DocumentStatusDto,
  pub imported_count: usize,
  pub unrecognized_count: usize,
  pub warning_count: usize,
}

/// Provenance of a layer's source data, as the frontend receives it.
///
/// Publishes exactly what the layer already stores. No field is invented when the source did not
/// record it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CamContextProvenanceDto {
  pub file: Option<String>,
  pub format: Option<String>,
  pub date: Option<String>,
  pub hash: Option<String>,
}

/// One layer of the open document, described as a project object.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CamContextLayerDto {
  /// Stable identifier, referenced by toolpaths.
  pub id: String,
  /// User-visible name after the model's trim/id-fallback rule.
  pub effective_name: String,
  pub role: cam_model::LayerRole,
  pub side: cam_model::Side,
  /// Display color exactly as the model stores it (`#RRGGBB`). Published, never re-derived: the
  /// layer form reads its fields from `cam_context`, so what the browser shows must be what the
  /// document holds (145 T5, S15).
  pub color: String,
  pub visible: bool,
  /// Number of geometry entities the layer carries.
  pub entity_count: usize,
  /// Operations this layer can carry, in the authoring matrix's order and by the model's own serde
  /// tags (`isolation`, `non_copper_clear`, `cutout`, `drilling`, `panelize`).
  ///
  /// Empty when the layer provides no geometry an authorable operation consumes, and present either
  /// way: an absent list would be indistinguishable from a payload that cannot say. The pairing is
  /// the guard's (`cam_app::authoring::OPERATION_REQUIREMENTS`), so the panel enables an operation
  /// from this list instead of deciding which roles and entity kinds a tool may enter.
  pub authorable_operations: Vec<&'static str>,
  /// Where the layer's data came from; fields are absent from the source when `None`.
  pub provenance: CamContextProvenanceDto,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CamContextDto {
  pub schema: String,
  /// Stable layer identifiers, kept for existing consumers. Prefer `layers[].id`.
  pub layer_names: Vec<String>,
  /// Per-layer project-object descriptions, in document order.
  pub layers: Vec<CamContextLayerDto>,
  pub material: Option<String>,
  pub stock_width_mm: f64,
  pub stock_height_mm: f64,
  pub stock_thickness_mm: f64,
  pub setup_origin: OriginCorner,
  pub setup_side_up: cam_model::BoardSideUp,
}

fn cam_context_impl(runtime: &AppRuntime) -> Result<CamContextDto, CommandErrorDto> {
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  let doc = state.app.document();
  // The stock is the document's board (the model's `Job`), so its dimensions and its setup come from
  // there; nothing here re-derives them.
  let board = &doc.board;
  Ok(CamContextDto {
    schema: "cam-context@2".into(),
    // Stable identifiers, kept for existing consumers. The richer per-layer object below carries
    // the effective name and the rest of the identity.
    layer_names: doc.layers.iter().map(|layer| layer.id.clone()).collect(),
    layers: doc
      .layers
      .iter()
      .map(|layer| CamContextLayerDto {
        id: layer.id.clone(),
        effective_name: layer.effective_name().to_owned(),
        role: layer.role,
        side: layer.side,
        color: layer.color.clone(),
        visible: layer.visible,
        entity_count: layer.entities.len(),
        authorable_operations: cam_app::authoring::authorable_operations_for_layer(layer),
        provenance: CamContextProvenanceDto {
          file: layer.source.file.clone(),
          format: layer.source.format.clone(),
          date: layer.source.date.clone(),
          hash: layer.source.hash.clone(),
        },
      })
      .collect(),
    // The document model stores no material, so none is reported rather than invented.
    material: None,
    stock_width_mm: board.width.mm(),
    stock_height_mm: board.height.mm(),
    stock_thickness_mm: board.thickness.mm(),
    setup_origin: board.origin,
    setup_side_up: board.side_up,
  })
}

/// The open document's board geometry, as the 2D viewport draws it.
///
/// The document is the only source: the same locked `AppState` `cam_context` reads, read per call,
/// with no cached copy that could drift from what the operator has open. The pure conversion lives
/// in [`board_geometry::geometry_for`].
fn board_geometry_impl(document: &Document) -> board_geometry::BoardGeometryDto {
  board_geometry::geometry_for(document)
}

#[tauri::command]
fn board_geometry(
  runtime: State<'_, AppRuntime>,
) -> Result<board_geometry::BoardGeometryDto, CommandErrorDto> {
  catch_command_panics(|| {
    let state = runtime
      .0
      .lock()
      .map_err(|_| CommandErrorDto::state_poisoned())?;
    Ok(board_geometry_impl(state.app.document()))
  })
}

/// One place where a contour crosses or touches itself, as the shell's diagnostics panel shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityIntersectionDto {
  pub x: f64,
  pub y: f64,
  pub first: usize,
  pub second: usize,
}

/// The diagnostics of one entity the shell selected (147 T2, S5).
///
/// The numbers are `cam_geom::validate::inspect`'s — the same call `cam-cli check` prints — so the
/// panel and the CLI agree by construction on the same document: the same open gap in
/// millimetres, the same intersection coordinate and segment pair, the same degenerate indices.
/// The panel formats these numbers itself, to the decimals `check` prints; the command does not
/// carry strings so the numbers cannot drift from the kernel's answer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityCheckDto {
  pub schema: String,
  pub layer_id: String,
  pub entity_id: String,
  /// The gap between the ends of an open contour, in millimetres; `None` when it is closed.
  pub open_gap_mm: Option<f64>,
  pub intersections: Vec<EntityIntersectionDto>,
  /// Indices of the segments shorter than the tolerance.
  pub degenerate_segments: Vec<usize>,
}

/// Which entity the shell asked about: the layer and the entity the selection named, the same ids
/// `board_geometry` publishes and a click selects by.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityCheckRequestDto {
  pub layer_id: String,
  pub entity_id: String,
}

fn entity_check_impl(
  runtime: &AppRuntime,
  request: EntityCheckRequestDto,
) -> Result<EntityCheckDto, CommandErrorDto> {
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  let document = state.app.document();
  let layer = document
    .layers
    .iter()
    .find(|layer| layer.id == request.layer_id)
    .ok_or_else(|| {
      CommandErrorDto::new(
        "entity_check_unknown_layer",
        format!("layer \"{}\" is not in the document", request.layer_id),
      )
    })?;
  let entity = layer
    .entities
    .iter()
    .find(|entity| entity.id == request.entity_id)
    .ok_or_else(|| {
      CommandErrorDto::new(
        "entity_check_unknown_entity",
        format!("entity \"{}\" is not in the layer", request.entity_id),
      )
    })?;
  let cam_model::EntityKind::Contour { contour } = &entity.kind else {
    return Err(CommandErrorDto::new(
      "entity_check_not_a_contour",
      format!("entity \"{}\" has no contour to inspect", entity.id),
    ));
  };
  // The standard policy is exactly what `cam-cli check` inspects under, so a clean panel and a
  // clean CLI answer — and a flagged one — name the same problems with the same numbers.
  let issues = cam_geom::validate::inspect(contour, cam_geom::TolerancePolicy::standard());
  Ok(EntityCheckDto {
    schema: "cam-entity-check@1".into(),
    layer_id: request.layer_id,
    entity_id: request.entity_id,
    open_gap_mm: issues.open,
    intersections: issues
      .intersections
      .into_iter()
      .map(|intersection| EntityIntersectionDto {
        x: intersection.point.x,
        y: intersection.point.y,
        first: intersection.first,
        second: intersection.second,
      })
      .collect(),
    degenerate_segments: issues.degenerate,
  })
}

/// Diagnose one selected entity: open gap, self-intersections and degenerate segments.
#[tauri::command]
fn entity_check(
  runtime: State<'_, AppRuntime>,
  request: EntityCheckRequestDto,
) -> Result<EntityCheckDto, CommandErrorDto> {
  catch_command_panics(|| entity_check_impl(&runtime, request))
}

/// One toolpath of the open document, as the CAM browser lists it and the operation inspector shows
/// it.
///
/// Only what the document model carries is filled in. A `Toolpath` carries no feed, spindle speed,
/// hit count or machine time, so those fields are `None` here rather than sample numbers — the same
/// precedent T1 set for a document's missing material.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CamOperationDto {
  pub id: String,
  /// 1-based position in the document, the artboard's `1 · …` row prefix.
  pub index: usize,
  pub name: String,
  /// The operation's own serde tag: `isolation`, `non_copper_clear`, `cutout`, `paint`, `drilling`
  /// or `panelize`.
  pub operation_type: String,
  /// The tool's stable library id, or its number in `T` notation when the record carries only
  /// that. A `Toolpath` is bound to exactly one tool, so this is one value, not a list.
  pub tool: String,
  /// The operation's cut depth; a `panelize` operation carries none.
  pub z_cut_mm: Option<f64>,
  /// The operation exactly as the model stores it, with its variant's own parameters.
  ///
  /// This is `Operation`'s own serde representation — the same object `toolpath_set_operation`
  /// accepts as its argument — so a page can take this value, edit one parameter and send it back
  /// unedited. `operationType` and `zCutMm` remain the summary they always were.
  pub operation: cam_model::Operation,
  /// Absent: the document carries no feed; feeds live in the tool library, a different store.
  pub plunge_feed_mm_per_min: Option<f64>,
  /// Absent: the document carries no spindle speed; it lives in the tool library.
  pub spindle_rpm: Option<u32>,
  /// Absent: the document carries no hit count (hits are an Excellon import plan figure).
  pub hits: Option<u32>,
  /// Absent: nothing in the document stores or derives a machine time.
  pub duration_s: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CamOperationsDto {
  pub schema: String,
  pub operations: Vec<CamOperationDto>,
}

/// The operation's serde tag, read from the model's own representation so this is not a second list
/// of variants that could drift from `Operation`'s `#[serde(tag = "kind")]`.
///
/// A model operation always serializes a `kind`, so a miss here is a broken invariant rather than a
/// legitimate absence: it fails as a structured command error instead of publishing an empty type.
fn operation_type(operation: &cam_model::Operation) -> Result<String, CommandErrorDto> {
  let value = serde_json::to_value(operation).map_err(|_| operation_type_missing())?;
  operation_type_from_value(&value)
}

/// The same read, from an already serialized operation, so the failure contract can be exercised
/// with a payload no valid `Operation` produces.
fn operation_type_from_value(value: &serde_json::Value) -> Result<String, CommandErrorDto> {
  value
    .get("kind")
    .and_then(|kind| kind.as_str())
    .map(str::to_string)
    .ok_or_else(operation_type_missing)
}

fn operation_type_missing() -> CommandErrorDto {
  CommandErrorDto::new(
    "operation_type_missing",
    "model operation serialized without a kind tag",
  )
}

/// The operation's cut depth. Each variant that cuts carries its own `cut_depth`; `panelize` has
/// none, so its cut Z is absent rather than a made-up zero.
fn operation_cut_depth_mm(operation: &cam_model::Operation) -> Option<f64> {
  match operation {
    cam_model::Operation::Isolation(params) => Some(params.cut_depth.mm()),
    cam_model::Operation::NonCopperClear(params) => Some(params.cut_depth.mm()),
    cam_model::Operation::Cutout(params) => Some(params.cut_depth.mm()),
    cam_model::Operation::Paint(params) => Some(params.cut_depth.mm()),
    cam_model::Operation::Drilling(params) => Some(params.cut_depth.mm()),
    cam_model::Operation::Panelize(_) => None,
  }
}

/// The tool a toolpath is bound to: its library id when the document records one, otherwise the tool
/// number the model always carries, in the machine's `T` notation.
fn tool_identity(toolpath: &cam_model::Toolpath) -> String {
  toolpath
    .tool_id
    .clone()
    .unwrap_or_else(|| format!("T{}", toolpath.tool_number))
}

fn cam_operations_impl(runtime: &AppRuntime) -> Result<CamOperationsDto, CommandErrorDto> {
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  operations(state.app.document())
}

/// The toolpath list of `document`, as the browser and the inspector read it.
///
/// One reading, shared by the command that only publishes the list and by the five that change it:
/// an authoring response is the same payload as a fresh `cam_operations` call, so the page never has
/// to reconcile two spellings of the same list.
fn operations(document: &cam_model::Document) -> Result<CamOperationsDto, CommandErrorDto> {
  let operations = document
    .toolpaths
    .iter()
    .enumerate()
    .map(|(position, toolpath)| {
      Ok(CamOperationDto {
        id: toolpath.id.clone(),
        index: position + 1,
        name: toolpath.name.clone(),
        operation_type: operation_type(&toolpath.operation)?,
        tool: tool_identity(toolpath),
        z_cut_mm: operation_cut_depth_mm(&toolpath.operation),
        operation: toolpath.operation.clone(),
        plunge_feed_mm_per_min: None,
        spindle_rpm: None,
        hits: None,
        duration_s: None,
      })
    })
    .collect::<Result<Vec<_>, CommandErrorDto>>()?;
  Ok(CamOperationsDto {
    schema: "cam-operations@2".into(),
    operations,
  })
}

/// One request to author a toolpath from a selection.
///
/// Every field is required except `toolId`, and each one is the caller's: no default operation, no
/// default tool number and no name this layer would invent. `Operation` deserializes through the
/// model's own serde tags, so the operation a page sends is the one the document stores.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddToolpathRequestDto {
  /// Identifier for the new toolpath; it must be free.
  pub toolpath_id: String,
  /// Display name, chosen by the caller.
  pub name: String,
  /// Entities the toolpath is computed from, as an alternative to `layerId`.
  ///
  /// Exactly one of `entityIds` and `layerId` must be present; a request that gives both or neither
  /// is refused by `cam_app` with its own sentence, not defaulted here. An explicit empty list is
  /// the empty-selection refusal, so absence is `null`, never `[]`.
  #[serde(default)]
  pub entity_ids: Option<Vec<String>>,
  /// Layer whose whole geometry the toolpath is computed from, as an alternative to `entityIds`.
  ///
  /// A PCB toolpath addresses a layer, not individual traces: the server resolves the layer's
  /// entities and applies the authoring guard to each of them.
  #[serde(default)]
  pub layer_id: Option<String>,
  /// Stable tool library identity (geometry id), when the caller has one.
  pub tool_id: Option<String>,
  /// Tool number, matched against the tool library at generation time.
  pub tool_number: u32,
  /// The operation and its parameters.
  pub operation: cam_model::Operation,
}

/// One request to re-point an existing toolpath at a different selection.
///
/// The addressing modes are the ones [`AddToolpathRequestDto`] accepts, for the same reason: a PCB
/// toolpath addresses a layer, and a selection is either that layer or an explicit set of entities.
/// Everything the toolpath already carries — its id, its name, its tool and its operation — is not
/// part of this payload, so a re-point cannot rename the object or renumber its tool, and the
/// resolution and the guard are `cam_app`'s, not this layer's.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetToolpathSelectionRequestDto {
  /// Identifier of the toolpath whose geometry changes.
  pub toolpath_id: String,
  /// Entities the toolpath is computed from, as an alternative to `layerId`.
  #[serde(default)]
  pub entity_ids: Option<Vec<String>>,
  /// Layer whose whole geometry the toolpath is computed from, as an alternative to `entityIds`.
  #[serde(default)]
  pub layer_id: Option<String>,
}

/// One request to move a selection by an explicit delta.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryMoveRequestDto {
  /// Entities to move; at least one and no repeats.
  pub entity_ids: Vec<String>,
  /// Displacement along X, in millimetres.
  pub dx: f64,
  /// Displacement along Y, in millimetres.
  pub dy: f64,
}

/// One request to add a single drilled hole (154 T6, S6 · B5).
///
/// The numbers are document millimetres: `x`/`y` are the hole centre and `diameter` is the finished
/// hole diameter, stored as `EntityKind::Drill` just like an Excellon import does.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryAddDrillRequestDto {
  /// Layer to add the drill entity to.
  pub layer_id: String,
  /// Identifier for the new entity.
  pub entity_id: String,
  /// Hole centre along X, in millimetres.
  pub x: f64,
  /// Hole centre along Y, in millimetres.
  pub y: f64,
  /// Finished hole diameter, in millimetres.
  pub diameter: f64,
}

/// One request to add a circle as two half-turn arcs.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryAddCircleRequestDto {
  /// Layer to add the entity to.
  pub layer_id: String,
  /// Identifier for the new entity.
  pub entity_id: String,
  /// Centre along X, in millimetres.
  pub x: f64,
  /// Centre along Y, in millimetres.
  pub y: f64,
  /// Radius in millimetres.
  pub radius: f64,
}

/// Which coordinate a mirror flips (154 T6, S6 · B5).
///
/// `X` reflects X about the requested `x` (a vertical mirror line, FlatCAM's 2-Sided X mirror),
/// while `Y` reflects Y about the requested `y` (a horizontal mirror line). The axis names the
/// coordinate that changes sign, not the direction of the line, so `X` is not `OriginCorner::TopLeft`
/// (which reflects Y).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum MirrorAxisDto {
  /// Flip X about `x`.
  #[serde(alias = "x")]
  X,
  /// Flip Y about `y`.
  #[serde(alias = "y")]
  Y,
}

/// One request to mirror a selection about a point and an axis as one undo step.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryMirrorRequestDto {
  /// Entities to mirror; at least one and no repeats.
  pub entity_ids: Vec<String>,
  /// X coordinate of a point on the mirror line, in millimetres.
  pub x: f64,
  /// Y coordinate of a point on the mirror line, in millimetres.
  pub y: f64,
  /// Which coordinate to flip.
  pub axis: MirrorAxisDto,
}

/// One request to delete a selection in one undo step.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryDeleteRequestDto {
  /// Entities to remove; at least one and no repeats.
  pub entity_ids: Vec<String>,
}

/// One request to combine closed contours with the kernel's boolean union.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryCombineRequestDto {
  /// Closed contours to combine; at least two and no repeats.
  pub entity_ids: Vec<String>,
  /// Comparison tolerance handed to the kernel, in millimetres.
  pub tolerance_mm: f64,
  /// Number in the first minted additional entity id.
  pub first_entity_index: u32,
}

/// One request to subtract one closed contour from another.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometrySubtractRequestDto {
  /// The contour material is kept from.
  pub minuend_id: String,
  /// The contour whose material is removed.
  pub subtrahend_id: String,
  /// Comparison tolerance handed to the kernel, in millimetres.
  pub tolerance_mm: f64,
  /// Number in the first minted additional entity id.
  pub first_entity_index: u32,
}

/// One request to join a selection into one contour.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryJoinRequestDto {
  /// Entities to join, in selection order; the first one keeps its id and layer.
  pub entity_ids: Vec<String>,
  /// Comparison tolerance handed to the kernel, in millimetres.
  pub tolerance_mm: f64,
}

/// One request to trim one entity with another.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryTrimRequestDto {
  /// The entity the surviving pieces replace.
  pub target_id: String,
  /// The cutting contour; it is never modified.
  pub cutter_id: String,
  /// Comparison tolerance handed to the kernel, in millimetres.
  pub tolerance_mm: f64,
  /// Number in the first minted entity id.
  pub first_entity_index: u32,
}

/// The answer to a geometry edit: the document's state after the one undoable step.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeometryEditDto {
  pub schema: String,
  pub document: DocumentStatusDto,
  pub history_depth: usize,
  pub can_undo: bool,
  pub can_redo: bool,
  /// Entities the operation minted, in creation order.
  pub created_entities: Vec<String>,
  /// Entities the operation consumed, in request order.
  pub removed_entities: Vec<String>,
}

/// Why a geometry edit was refused, as a page receives it.
///
/// The message is the command's own sentence, so the entity and the toolpaths it names cross the
/// boundary unchanged.
fn geometry_error(error: cam_app::CommandError) -> CommandErrorDto {
  let code = match &error {
    cam_app::CommandError::EntityCitedByToolpath { .. } => "geometry_entity_cited",
    cam_app::CommandError::OpenContour(_) => "geometry_entity_open_contour",
    cam_app::CommandError::UnknownEntity(_) => "geometry_entity_unknown",
    _ => "geometry_edit_refused",
  };
  CommandErrorDto::new(code, error.to_string())
}

fn geometry_edit_impl(
  runtime: &AppRuntime,
  command: cam_app::Command,
  removed_entities: Vec<String>,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl_with(runtime, command, removed_entities, geometry_error)
}

fn geometry_edit_impl_with(
  runtime: &AppRuntime,
  command: cam_app::Command,
  removed_entities: Vec<String>,
  map_error: fn(cam_app::CommandError) -> CommandErrorDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  let outcome = state
    .app
    .execute_with_outcome(command)
    .map_err(map_error)?;
  Ok(GeometryEditDto {
    schema: "cam-geometry@1".into(),
    document: snapshot(&state),
    history_depth: state.app.history_depth(),
    can_undo: state.app.can_undo(),
    can_redo: state.app.can_redo(),
    created_entities: outcome.created_entities,
    removed_entities,
  })
}

fn geometry_move_impl(
  runtime: &AppRuntime,
  request: GeometryMoveRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl(
    runtime,
    cam_app::Command::TransformEntities {
      entity_ids: request.entity_ids,
      transform: cam_app::Transform::Translate {
        delta: cam_geom::Vec2::new(request.dx, request.dy),
      },
    },
    Vec::new(),
  )
}

fn geometry_add_drill_impl(
  runtime: &AppRuntime,
  request: GeometryAddDrillRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl(
    runtime,
    cam_app::Command::AddDrill {
      layer_id: request.layer_id,
      entity_id: request.entity_id,
      center: cam_geom::Point2::new(request.x, request.y),
      diameter: request.diameter,
    },
    Vec::new(),
  )
}

fn geometry_add_circle_impl(
  runtime: &AppRuntime,
  request: GeometryAddCircleRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl(
    runtime,
    cam_app::Command::AddCircle {
      layer_id: request.layer_id,
      entity_id: request.entity_id,
      at: cam_geom::Point2::new(request.x, request.y),
      radius: request.radius,
    },
    Vec::new(),
  )
}

fn geometry_mirror_impl(
  runtime: &AppRuntime,
  request: GeometryMirrorRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  let direction = match request.axis {
    MirrorAxisDto::X => cam_geom::Vec2::new(0.0, 1.0),
    MirrorAxisDto::Y => cam_geom::Vec2::new(1.0, 0.0),
  };
  geometry_edit_impl(
    runtime,
    cam_app::Command::TransformEntities {
      entity_ids: request.entity_ids,
      transform: cam_app::Transform::Mirror {
        point: cam_geom::Point2::new(request.x, request.y),
        direction,
      },
    },
    Vec::new(),
  )
}

fn geometry_delete_impl(
  runtime: &AppRuntime,
  request: GeometryDeleteRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl(
    runtime,
    cam_app::Command::DeleteEntities {
      entity_ids: request.entity_ids.clone(),
    },
    request.entity_ids,
  )
}

fn geometry_combine_impl(
  runtime: &AppRuntime,
  request: GeometryCombineRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  let removed_entities = request.entity_ids.iter().skip(1).cloned().collect();
  geometry_edit_impl(
    runtime,
    cam_app::Command::CombineEntities {
      entity_ids: request.entity_ids,
      tolerance: cam_geom::TolerancePolicy::uniform(request.tolerance_mm),
      first_entity_index: request.first_entity_index,
    },
    removed_entities,
  )
}

fn geometry_subtract_impl(
  runtime: &AppRuntime,
  request: GeometrySubtractRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl(
    runtime,
    cam_app::Command::SubtractEntities {
      minuend_id: request.minuend_id,
      subtrahend_id: request.subtrahend_id.clone(),
      tolerance: cam_geom::TolerancePolicy::uniform(request.tolerance_mm),
      first_entity_index: request.first_entity_index,
    },
    vec![request.subtrahend_id],
  )
}

fn geometry_join_impl(
  runtime: &AppRuntime,
  request: GeometryJoinRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  let removed_entities = request.entity_ids.iter().skip(1).cloned().collect();
  geometry_edit_impl(
    runtime,
    cam_app::Command::JoinEntities {
      entity_ids: request.entity_ids,
      tolerance: cam_geom::TolerancePolicy::uniform(request.tolerance_mm),
    },
    removed_entities,
  )
}

fn geometry_trim_impl(
  runtime: &AppRuntime,
  request: GeometryTrimRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl(
    runtime,
    cam_app::Command::TrimEntity {
      target_id: request.target_id.clone(),
      cutter_id: request.cutter_id,
      tolerance: cam_geom::TolerancePolicy::uniform(request.tolerance_mm),
      first_entity_index: request.first_entity_index,
    },
    vec![request.target_id],
  )
}

/// Why a layer-visibility command was refused, as a page receives it.
///
/// Only this command's path gives `UnknownLayer` its own code; every other refusal keeps the
/// geometry mapping the rest of the geometry commands publish.
fn layer_visibility_error(error: cam_app::CommandError) -> CommandErrorDto {
  match &error {
    cam_app::CommandError::UnknownLayer(_) => {
      CommandErrorDto::new("layer_unknown", error.to_string())
    }
    _ => geometry_error(error),
  }
}

fn layer_set_visible_impl(
  runtime: &AppRuntime,
  layer_id: String,
  visible: bool,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl_with(
    runtime,
    cam_app::Command::SetLayerVisible { layer_id, visible },
    Vec::new(),
    layer_visibility_error,
  )
}

/// Move the machine's XY origin to `corner` as one undoable document step (154 T3, S4).
fn board_set_origin_impl(
  runtime: &AppRuntime,
  corner: OriginCorner,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl(
    runtime,
    cam_app::Command::SetOrigin { corner },
    Vec::new(),
  )
}

/// Why a layer-rename command was refused, as a page receives it.
///
/// This command's own refusals get their own codes — the unknown layer, the blank name, and the
/// duplicate the model's validation raises (the variant's own sentence crosses as the message) — and
/// every other refusal keeps the geometry mapping the rest of the geometry commands publish.
fn layer_rename_error(error: cam_app::CommandError) -> CommandErrorDto {
  match &error {
    cam_app::CommandError::UnknownLayer(_) => {
      CommandErrorDto::new("layer_unknown", error.to_string())
    }
    cam_app::CommandError::EmptyLayerName => {
      CommandErrorDto::new("layer_name_empty", error.to_string())
    }
    cam_app::CommandError::Invalid(cam_model::ModelError::DuplicateLayerName { .. }) => {
      CommandErrorDto::new("layer_name_duplicate", error.to_string())
    }
    _ => geometry_error(error),
  }
}

fn layer_rename_impl(
  runtime: &AppRuntime,
  layer_id: String,
  name: String,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl_with(
    runtime,
    cam_app::Command::SetLayerName { layer_id, name },
    Vec::new(),
    layer_rename_error,
  )
}

/// Why a layer-role command was refused, as a page receives it.
///
/// The role crosses as the model's own enum, so the variant cannot hold a value the document
/// rejects; this command's one refusal is the layer, with the same code the other layer commands
/// give an unknown layer. Every other refusal keeps the geometry mapping.
fn layer_role_error(error: cam_app::CommandError) -> CommandErrorDto {
  match &error {
    cam_app::CommandError::UnknownLayer(_) => {
      CommandErrorDto::new("layer_unknown", error.to_string())
    }
    _ => geometry_error(error),
  }
}

fn layer_set_role_impl(
  runtime: &AppRuntime,
  layer_id: String,
  role: cam_model::LayerRole,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl_with(
    runtime,
    cam_app::Command::SetLayerRole { layer_id, role },
    Vec::new(),
    layer_role_error,
  )
}

/// Why a layer-side command was refused, as a page receives it.
///
/// The side crosses as the model's own enum, so the variant cannot hold a value the document
/// rejects; this command's one refusal is the layer, with the same code the other layer commands
/// give an unknown layer. Every other refusal keeps the geometry mapping.
fn layer_side_error(error: cam_app::CommandError) -> CommandErrorDto {
  match &error {
    cam_app::CommandError::UnknownLayer(_) => {
      CommandErrorDto::new("layer_unknown", error.to_string())
    }
    _ => geometry_error(error),
  }
}

fn layer_set_side_impl(
  runtime: &AppRuntime,
  layer_id: String,
  side: cam_model::Side,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl_with(
    runtime,
    cam_app::Command::SetLayerSide { layer_id, side },
    Vec::new(),
    layer_side_error,
  )
}

/// Why a layer-color command was refused, as a page receives it.
///
/// This command's own refusals get their own codes — the unknown layer, and a color that is not
/// `#RRGGBB` (the command's own sentence crosses as the message) — and every other refusal keeps
/// the geometry mapping the rest of the geometry commands publish.
fn layer_color_error(error: cam_app::CommandError) -> CommandErrorDto {
  match &error {
    cam_app::CommandError::UnknownLayer(_) => {
      CommandErrorDto::new("layer_unknown", error.to_string())
    }
    cam_app::CommandError::InvalidLayerColor(_) => {
      CommandErrorDto::new("layer_color_invalid", error.to_string())
    }
    _ => geometry_error(error),
  }
}

fn layer_set_color_impl(
  runtime: &AppRuntime,
  layer_id: String,
  color: String,
) -> Result<GeometryEditDto, CommandErrorDto> {
  geometry_edit_impl_with(
    runtime,
    cam_app::Command::SetLayerColor { layer_id, color },
    Vec::new(),
    layer_color_error,
  )
}

/// Why an authoring command was refused, as a page receives it.
///
/// The message is always the refusal's own words — the same sentence the crate would print — so a
/// wrong selection is reported by the layer that judged it and not paraphrased here.
fn authoring_error(error: cam_app::AuthoringError) -> CommandErrorDto {
  let code = match &error {
    cam_app::AuthoringError::UnknownToolpath { .. } => "toolpath_unknown",
    cam_app::AuthoringError::AmbiguousSelection { .. } => "toolpath_selection_ambiguous",
    cam_app::AuthoringError::MissingSelection { .. } => "toolpath_selection_missing",
    cam_app::AuthoringError::UnknownLayer { .. } => "toolpath_layer_unknown",
    cam_app::AuthoringError::EmptySelection { .. } => "toolpath_selection_empty",
    cam_app::AuthoringError::UnknownEntity { .. } => "toolpath_entity_unknown",
    cam_app::AuthoringError::WrongEntityKind { .. } => "toolpath_entity_kind_mismatch",
    cam_app::AuthoringError::OpenContourNotCuttable { .. } => "toolpath_entity_open_contour",
    cam_app::AuthoringError::UnmachinableLayer { .. } => "toolpath_layer_unmachinable",
    cam_app::AuthoringError::UnsupportedOperation { .. } => "toolpath_operation_unsupported",
    cam_app::AuthoringError::Command(_) => "toolpath_command_refused",
  };
  CommandErrorDto::new(code, error.to_string())
}

fn toolpath_add_impl(
  runtime: &AppRuntime,
  request: AddToolpathRequestDto,
) -> Result<CamOperationsDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  cam_app::add_toolpath(
    &mut state.app,
    cam_app::AddToolpathRequest {
      toolpath_id: request.toolpath_id,
      name: request.name,
      entity_ids: request.entity_ids,
      layer_id: request.layer_id,
      tool_id: request.tool_id,
      tool_number: request.tool_number,
      operation: request.operation,
    },
  )
  .map_err(authoring_error)?;
  operations(state.app.document())
}

fn toolpath_set_selection_impl(
  runtime: &AppRuntime,
  request: SetToolpathSelectionRequestDto,
) -> Result<CamOperationsDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  cam_app::set_toolpath_selection(
    &mut state.app,
    &request.toolpath_id,
    request.entity_ids.as_deref(),
    request.layer_id.as_deref(),
  )
  .map_err(authoring_error)?;
  operations(state.app.document())
}

fn toolpath_set_operation_impl(
  runtime: &AppRuntime,
  toolpath_id: String,
  operation: cam_model::Operation,
) -> Result<CamOperationsDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  cam_app::set_toolpath_operation(&mut state.app, &toolpath_id, operation)
    .map_err(authoring_error)?;
  operations(state.app.document())
}

fn toolpath_set_name_impl(
  runtime: &AppRuntime,
  toolpath_id: String,
  name: String,
) -> Result<CamOperationsDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  cam_app::set_toolpath_name(&mut state.app, &toolpath_id, &name).map_err(authoring_error)?;
  operations(state.app.document())
}

fn toolpath_set_tool_impl(
  runtime: &AppRuntime,
  toolpath_id: String,
  tool_id: Option<String>,
  tool_number: u32,
) -> Result<CamOperationsDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  cam_app::set_toolpath_tool(&mut state.app, &toolpath_id, tool_id, tool_number)
    .map_err(authoring_error)?;
  operations(state.app.document())
}

fn toolpath_delete_impl(
  runtime: &AppRuntime,
  toolpath_id: String,
) -> Result<CamOperationsDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  cam_app::delete_toolpath(&mut state.app, &toolpath_id).map_err(authoring_error)?;
  operations(state.app.document())
}

/// The state of one CAM step the progress panel checks: simulation, and export/post.
///
/// The three answers are three values, not one falsy default: a build that cannot compute the step
/// says so, a build that can but has not says that, and a run carries what it produced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum CamStepStateDto {
  /// Nothing in this build computes the step, so no result exists and none is pending.
  NotAvailableInBuild,
  /// The build computes the step, but nothing has run it for the open document.
  NotRunYet,
  /// The step ran; `summary` is what it reported.
  Ran { summary: String },
}

/// Whether the open document has been simulated and exported/post-processed.
///
/// The simulation is now the host's own: [`simulation::simulate_open_document`] sweeps the same
/// stream `cam_program` emits from, so an open document answers `Ran` with its triangle count and
/// no open document answers `NotRunYet`. Nothing stores the result: the state is computed on each
/// read, never cached beside the document.
///
/// The export/post step still has no producer: `Document` stores no export record, and its `postp`
/// is only the post-processor *filename* the store resolves, which says which post is configured,
/// not that one ran. That step keeps answering `NotAvailableInBuild` rather than a sample outcome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CamOutputDto {
  pub schema: String,
  /// The document's post-processor reference, if it names one: configuration, not a run.
  pub post_processor: Option<String>,
  pub simulation: CamStepStateDto,
  pub export: CamStepStateDto,
}

fn cam_output_impl(runtime: &AppRuntime) -> Result<CamOutputDto, CommandErrorDto> {
  // The simulation is the shared stream swept over the stock (S1/S2). A document that is not open
  // has nothing to run, and a run that could not finish has no result to report, so both read as
  // "not run yet" rather than as a capability this build lacks.
  let simulation = match simulation::simulate_open_document(runtime) {
    Ok(surface) => CamStepStateDto::Ran {
      summary: format!("{} triangles", surface.triangle_count),
    },
    Err(_) => CamStepStateDto::NotRunYet,
  };
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  let doc = state.app.document();
  Ok(CamOutputDto {
    schema: "cam-output@1".into(),
    post_processor: doc.postp.clone(),
    simulation,
    // No producer exists: see `CamOutputDto`'s comment for where the state would have to live.
    export: CamStepStateDto::NotAvailableInBuild,
  })
}

fn snapshot(state: &RuntimeState) -> DocumentStatusDto {
  let doc = state.app.document();
  DocumentStatusDto {
    schema: "cam-document-status@1".into(),
    document_schema: doc.schema.clone(),
    dirty: state.app.is_dirty(),
    path: state
      .path
      .as_ref()
      .map(|p| p.to_string_lossy().into_owned()),
    layer_count: doc.layers.len(),
    toolpath_count: doc.toolpaths.len(),
    board_width_mm: doc.board.width.mm(),
    board_height_mm: doc.board.height.mm(),
    board_thickness_mm: doc.board.thickness.mm(),
  }
}

fn document_status_impl(runtime: &AppRuntime) -> Result<DocumentStatusDto, CommandErrorDto> {
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  Ok(snapshot(&state))
}

fn app_info_impl() -> Result<AppInfoDto, CommandErrorDto> {
  Ok(AppInfoDto {
    schema: "cam-app-info@1".into(),
    version: tauri_manifest_version().to_owned(),
    document_schema: cam_model::DOCUMENT_SCHEMA.to_owned(),
  })
}

fn bug_report_info_impl() -> Result<BugReportInfoDto, CommandErrorDto> {
  Ok(BugReportInfoDto {
    schema: "bug-report-info@1".into(),
    version: tauri_manifest_version().to_owned(),
    system: format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
    log_path: written_log_path(PANIC_LOG_PATH.get().map(PathBuf::as_path)),
  })
}

// The discard barrier (145 T5, S14): the three commands that replace the open document —
// `new_document`, `open_document` and `open_board_sources` — refuse while it has unsaved changes
// and the request did not explicitly confirm the discard. The barrier lives at the command
// boundary, not in a dialog: the command refuses with its own code and writes nothing (document,
// path, extras and history untouched), the page asks the operator, and only a request that carries
// the confirmation proceeds, behaving exactly as it did before.

/// The refusal every document-replacing command answers while the discard is not confirmed.
fn document_unsaved_refusal() -> CommandErrorDto {
  CommandErrorDto::new(
    "document_unsaved",
    "the open document has unsaved changes; the request did not confirm discarding them",
  )
}

/// Whether a document-replacing command may proceed.
fn may_replace_document(state: &RuntimeState, confirmed: bool) -> Result<(), CommandErrorDto> {
  if state.app.is_dirty() && !confirmed {
    return Err(document_unsaved_refusal());
  }
  Ok(())
}

// A new document declares no stock: it is the domain's default board, and the stock a real job uses
// arrives with the document that is imported or opened.
fn new_document_impl(
  runtime: &AppRuntime,
  confirmed: bool,
) -> Result<DocumentStatusDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  may_replace_document(&state, confirmed)?;
  let doc = Document::new(Board::default_board());
  state.app.replace_document(doc);
  // A new document is not made from a file, so it has neither a path nor that file's entries.
  state.path = None;
  state.extras = BTreeMap::new();
  Ok(snapshot(&state))
}

fn open_document_impl(
  runtime: &AppRuntime,
  path: String,
  confirmed: bool,
) -> Result<DocumentStatusDto, CommandErrorDto> {
  // The discard is confirmed against the open document before the file is even read: the refusal is
  // about the state this command would replace, not about the file it would open.
  {
    let state = runtime
      .0
      .lock()
      .map_err(|_| CommandErrorDto::state_poisoned())?;
    may_replace_document(&state, confirmed)?;
  }
  // `DocumentFile::load` and not `load_document`: the entries this build does not interpret are part
  // of the document rather than something to drop on the floor, so the runtime carries them and the
  // next save writes them back under their own names.
  let cam_store::document::DocumentFile {
    document,
    extras: carried,
  } = cam_store::document::DocumentFile::load(&path)
    .map_err(|e| CommandErrorDto::new("document_open_failed", e.to_string()))?;
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  state.app.replace_document(document);
  let pb = PathBuf::from(path);
  state.path = Some(pb.clone());
  state.extras = carried;
  record_recent(&mut state, &pb);
  Ok(snapshot(&state))
}

fn is_pristine_default_document(state: &RuntimeState) -> bool {
  state.path.is_none()
    && !state.app.is_dirty()
    && state.app.document().layers.is_empty()
    && state.app.document().toolpaths.is_empty()
    && state.app.document().nesting.is_none()
}

/// Import board sources: a folder of fabrication files, or one loose Gerber/Excellon artefact.
///
/// `cam_import::import_folder` and `cam_import::import_artifact` are the two public entries that
/// compose a board, and which one runs is decided by what `path` names — so this command is a thin
/// adapter over both, and the shape did not have to change when the second one arrived: a directory
/// dialog and a file dialog both hand the page one string, and `path` is that string (task 141 T1,
/// `G-IMP-02`). Parse before taking the lock, then apply the result.
///
/// - No document open yet (pristine default): preserves the previous behaviour — the imported board
///   replaces the default document, the document has no `.cmc` path, and the result is undoable.
/// - A document is already open: the imported layers are appended into the open document (names and
///   ids disambiguated against it). The open document's path and board are kept; only its content
///   grows. The merge itself is `cam_import::merge_into_document`'s, on a clone of the open document
///   that is validated before it is swapped in, so a validation failure leaves the open document
///   exactly as it was. The document-level naming and id rules live in `cam-import` only, so this
///   layer cannot drift from the importer's.
fn open_board_sources_impl(
  runtime: &AppRuntime,
  path: String,
  confirmed: bool,
) -> Result<BoardSourcesDto, CommandErrorDto> {
  // The discard is confirmed before the import does its work: an unconfirmed request must not even
  // parse the folder, let alone merge it into the open document.
  {
    let state = runtime
      .0
      .lock()
      .map_err(|_| CommandErrorDto::state_poisoned())?;
    may_replace_document(&state, confirmed)?;
  }
  // 145 T7 (S19): the import is long, so its stage is published beside the lock and the parse
  // runs with the lock released — `document_status` and the polled `import_progress` both answer
  // while the folder is being read. A stage write is a lock-free store (see `AppRuntime`).
  runtime.set_import_stage(Some(ImportStage::Reading));
  let target = PathBuf::from(&path);
  // One file is one artefact and is counted as one: `import_artifact` already refuses a file that
  // yields no geometry, so reaching the counts below means the file became a layer.
  let parsed = if target.is_file() {
    cam_import::import_artifact(&target, &cam_import::ImportOptions::default())
      .map(|import| (import.document, 1, 0, import.warnings.len()))
      .map_err(|e| CommandErrorDto::new("board_sources_import_failed", e.to_string()))
  } else {
    cam_import::import_folder(&target, &cam_import::ImportOptions::default())
      .map(|import| {
        (
          import.document,
          import.imported.len(),
          import.unrecognized.len(),
          import.warnings.len(),
        )
      })
      .map_err(|e| CommandErrorDto::new("board_sources_import_failed", e.to_string()))
  };
  let (document, imported_count, unrecognized_count, warning_count) = match parsed {
    Ok(parsed) => parsed,
    // A failed import ends its progress exactly like a successful one: the bar must never stay
    // on a stage of an import that is over.
    Err(error) => {
      runtime.set_import_stage(None);
      return Err(error);
    }
  };
  // The stage advances while the command is still pending: `applying` is published before the
  // lock is taken for the swap, so a poller can observe it while the import parks on the lock.
  runtime.set_import_stage(Some(ImportStage::Applying));
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;

  if is_pristine_default_document(&state) {
    state.app.replace_document_undoable(document);
    // The drawing comes from a folder now, not from the file the state named, so the path and the
    // entries that belong to it go together — exactly as `new_document_impl` leaves them.
    state.path = None;
    state.extras = BTreeMap::new();
  } else {
    let mut merged = state.app.document().clone();
    cam_import::merge_into_document(&mut merged, document)
      .map_err(|e| CommandErrorDto::new("board_sources_import_failed", e.to_string()))?;
    state.app.replace_document_undoable(merged);
    // path is kept: the import landed in the already-open project
  }

  // The import is over: the progress ends cleanly, so the bar never stays on a stage and a later
  // `document_status` is unaffected (145 T7, S19).
  runtime.set_import_stage(None);

  Ok(BoardSourcesDto {
    schema: "cam-board-sources@1".into(),
    document: snapshot(&state),
    imported_count,
    unrecognized_count,
    warning_count,
  })
}

fn record_recent(state: &mut RuntimeState, path: &Path) {
  push_recent(&mut state.recents, path);
  if let Some(dir) = state.data_dir.clone() {
    let _ = write_recents(&dir, &state.recents);
  }
}

/// Write the open document into `target` through the store's atomic writer and record it.
///
/// The one save path every caller shares (145 T5, S14): `save_document` for an explicit save and
/// `autosave_document` for the timer both write through here, so the autosave cannot grow a second
/// writer with different rules. A refused save leaves both the file on disk and the entries in this
/// state exactly as they were, and only a written file clears the dirty flag.
fn save_into(
  state: &mut RuntimeState,
  target: PathBuf,
) -> Result<DocumentStatusDto, CommandErrorDto> {
  // `DocumentFile::save` and not `save_document`: the entries belong to the file the document was
  // opened from, and a writer that does not carry them is a writer that drops them. The store
  // validates the document before it writes and renames a sibling temporary into place, so a
  // refused save leaves both the file on disk and the entries in this state exactly as they were.
  let file = cam_store::document::DocumentFile {
    document: state.app.document().clone(),
    extras: state.extras.clone(),
  };
  file
    .save(&target)
    .map_err(|e| CommandErrorDto::new("document_save_failed", e.to_string()))?;
  state.path = Some(target.clone());
  state.app.mark_saved();
  record_recent(state, &target);
  Ok(snapshot(state))
}

fn save_document_impl(
  runtime: &AppRuntime,
  path: Option<String>,
) -> Result<DocumentStatusDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  let target = path
    .map(PathBuf::from)
    .or_else(|| state.path.clone())
    .ok_or_else(|| {
      CommandErrorDto::new("document_path_missing", "no document path; use save as")
    })?;
  save_into(&mut state, target)
}

/// The autosave tick (145 T5, S14): write the open document to disk when the operator let the app.
///
/// The command saves only when all three hold — autosave is on, the document has unsaved changes
/// and it names a file — and answers the resulting document status, or the unchanged one when it
/// did nothing, so the page can claim an autosave only from a dirty flag that actually went false.
/// A failed write answers its own structured refusal and dirty stays true: nothing here claims
/// "saved" when the write failed.
fn autosave_document_impl(runtime: &AppRuntime) -> Result<DocumentStatusDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  if state.settings.autosave != Some(true) || !state.app.is_dirty() {
    return Ok(snapshot(&state));
  }
  let Some(target) = state.path.clone() else {
    return Ok(snapshot(&state));
  };
  save_into(&mut state, target)
}

fn list_recents_impl(runtime: &AppRuntime) -> Result<Vec<RecentProjectDto>, CommandErrorDto> {
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  Ok(state.recents.clone())
}

fn get_settings_impl(runtime: &AppRuntime) -> Result<SettingsDto, CommandErrorDto> {
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  // The file is the authority, and its version tag is what this command answers: a file written by a
  // version this build does not know is refused with its own code, not silently replaced by the
  // defaults it would parse into. Every other outcome (no file, unreadable, parse failure) keeps the
  // stored settings — a missing file is absence, not a refusal, and an unreadable one answers the
  // defaults without a code of its own.
  if let Some(dir) = state.data_dir.clone() {
    match load_settings(&dir) {
      SettingsLoad::VersionUnsupported { found } => {
        return Err(CommandErrorDto::new(
          "settings_version_unsupported",
          format!(
            "the settings file declares version {found}; this build supports version {SETTINGS_VERSION}"
          ),
        ));
      }
      SettingsLoad::Loaded(mut settings) => {
        // The answer carries the effective values: absence in the file is the built-in default.
        resolve_display_defaults(&mut settings);
        return Ok(settings);
      }
      SettingsLoad::Defaults | SettingsLoad::Unreadable => {}
    }
  }
  let mut settings = state.settings.clone();
  resolve_display_defaults(&mut settings);
  Ok(settings)
}

fn update_settings_impl(
  runtime: &AppRuntime,
  settings: SettingsDto,
) -> Result<SettingsDto, CommandErrorDto> {
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  let mut next = settings;
  // A unit or a language the app does not declare is refused before anything is repaired or
  // written: the stored settings and the file stay exactly as they were (145 T6, S17 + S18).
  validate_units(next.units.as_deref())?;
  validate_language(next.language.as_deref())?;
  // The theme surfaces (`SettingsDialog`, the ribbon toggle) send only `theme`, so an update that
  // carries no post path keeps the stored one; otherwise changing the theme would forget the
  // post-processor `Export G-code` remembered.
  if next.post_processor_path.is_none() {
    next.post_processor_path = state.settings.post_processor_path.clone();
  }
  // The same companionship for the window geometry: a theme-only write carries none, and dropping
  // the stored one would put the next launch's window back on the configured default for no reason.
  if next.window.is_none() {
    next.window = state.settings.window.clone();
  }
  // The same companionship for autosave (145 T5, S14): the theme surfaces send no flag, and
  // dropping the stored one would silently turn a running autosave off.
  if next.autosave.is_none() {
    next.autosave = state.settings.autosave;
  }
  // The display settings travel the same companionship (145 T6, S16 + S17): a write that does not
  // name one keeps the stored one, and a first write materializes the built-in defaults, so the
  // file ends up self-describing for them too.
  if next.grid_x.is_none() {
    next.grid_x = state.settings.grid_x;
  }
  if next.grid_y.is_none() {
    next.grid_y = state.settings.grid_y;
  }
  if next.snap_max.is_none() {
    next.snap_max = state.settings.snap_max;
  }
  if next.workspace.is_none() {
    next.workspace = state.settings.workspace.clone();
  }
  if next.units.is_none() {
    next.units = state.settings.units.clone();
  }
  if next.units_precision.is_none() {
    next.units_precision = state.settings.units_precision;
  }
  if next.language.is_none() {
    next.language = state.settings.language.clone();
  }
  // The machining values travel the same companionship (148 T5, S9): the theme surfaces send no
  // set, and dropping the stored one would forget what the program dialog remembered.
  if next.machining.is_none() {
    next.machining = state.settings.machining.clone();
  }
  resolve_display_defaults(&mut next);
  // Every written file is self-describing, whatever the caller claimed to be writing.
  next.version = SETTINGS_VERSION;
  state.settings = next;
  if let Some(dir) = state.data_dir.clone() {
    write_settings(&dir, &state.settings)?;
  }
  Ok(state.settings.clone())
}

/// Write the current preferences to a file the operator named (148 T5, S10 · G-EXP-12).
///
/// The exported file is the settings file's own format — a `SettingsDto` JSON with its version tag
/// — so it is exactly what a fresh install imports. The answer is the same `get_settings` gives,
/// which is what makes the export reproduce the values the app is using, defaults included.
fn settings_export_impl(runtime: &AppRuntime, path: &Path) -> Result<(), CommandErrorDto> {
  let settings = get_settings_impl(runtime)?;
  let text = serde_json::to_string_pretty(&settings)
    .map_err(|e| CommandErrorDto::new("settings_export_serialize_failed", e.to_string()))?;
  write_text_atomic(
    path,
    &text,
    "settings_export_dir_failed",
    "settings_export_write_failed",
    "settings_export_rename_failed",
  )
}

/// Replace the current preferences with a file the operator named (148 T5, S10 · G-EXP-12).
///
/// The file is validated with [`load_settings_text`] before anything is written or replaced, so an
/// invalid one is refused with its own code and the current settings and their file stay exactly
/// as they were. A valid one is written through the same atomic helper every preference uses, and
/// only after the write succeeds does the runtime change.
fn settings_import_impl(
  runtime: &AppRuntime,
  path: &Path,
) -> Result<SettingsDto, CommandErrorDto> {
  let text = fs::read_to_string(path).map_err(|err| {
    CommandErrorDto::new(
      "settings_import_read_failed",
      format!("{}: {err}", path.display()),
    )
  })?;
  let mut imported = match load_settings_text(&text) {
    SettingsLoad::Loaded(settings) => settings,
    SettingsLoad::VersionUnsupported { found } => {
      return Err(CommandErrorDto::new(
        "settings_import_version_unsupported",
        format!(
          "the imported file declares version {found}; this build supports version {SETTINGS_VERSION}"
        ),
      ));
    }
    SettingsLoad::Defaults | SettingsLoad::Unreadable => {
      return Err(CommandErrorDto::new(
        "settings_import_invalid",
        format!(
          "{} does not hold a settings document this build can read",
          path.display()
        ),
      ));
    }
  };
  // An imported file becomes this build's file, whatever tag a hand-edited one carried.
  imported.version = SETTINGS_VERSION;
  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  if let Some(dir) = state.data_dir.clone() {
    write_settings(&dir, &imported)?;
  }
  state.settings = imported.clone();
  Ok(imported)
}

#[tauri::command]
fn document_status(runtime: State<'_, AppRuntime>) -> Result<DocumentStatusDto, CommandErrorDto> {
  catch_command_panics(|| document_status_impl(&runtime))
}

#[tauri::command]
fn app_info() -> Result<AppInfoDto, CommandErrorDto> {
  catch_command_panics(app_info_impl)
}

#[tauri::command]
fn bug_report_info() -> Result<BugReportInfoDto, CommandErrorDto> {
  catch_command_panics(bug_report_info_impl)
}

#[tauri::command]
fn new_document(
  runtime: State<'_, AppRuntime>,
  confirmed: Option<bool>,
) -> Result<DocumentStatusDto, CommandErrorDto> {
  // Optional on the wire (review R3-001/R4-001): a caller that omits it keeps working, and absence
  // is simply not a confirmation, so a dirty document still gets the `document_unsaved` refusal —
  // the same "absent is absence" convention as the settings fields. `open_document` and
  // `open_board_sources` take the argument the same way.
  catch_command_panics(|| new_document_impl(&runtime, confirmed.unwrap_or(false)))
}

#[tauri::command]
fn open_document(
  runtime: State<'_, AppRuntime>,
  path: String,
  confirmed: Option<bool>,
) -> Result<DocumentStatusDto, CommandErrorDto> {
  // Optional on the wire, as `new_document`'s is.
  catch_command_panics(|| open_document_impl(&runtime, path, confirmed.unwrap_or(false)))
}

#[tauri::command]
fn open_board_sources(
  runtime: State<'_, AppRuntime>,
  path: String,
  confirmed: Option<bool>,
) -> Result<BoardSourcesDto, CommandErrorDto> {
  // Optional on the wire, as `new_document`'s is.
  catch_command_panics(|| open_board_sources_impl(&runtime, path, confirmed.unwrap_or(false)))
}

#[tauri::command]
fn save_document(
  runtime: State<'_, AppRuntime>,
  path: Option<String>,
) -> Result<DocumentStatusDto, CommandErrorDto> {
  catch_command_panics(|| save_document_impl(&runtime, path))
}

/// The autosave tick the page offers on a timer (145 T5, S14); the command's own rules decide
/// whether anything is written.
#[tauri::command]
fn autosave_document(runtime: State<'_, AppRuntime>) -> Result<DocumentStatusDto, CommandErrorDto> {
  catch_command_panics(|| autosave_document_impl(&runtime))
}

#[tauri::command]
fn list_recents(runtime: State<'_, AppRuntime>) -> Result<Vec<RecentProjectDto>, CommandErrorDto> {
  catch_command_panics(|| list_recents_impl(&runtime))
}

#[tauri::command]
fn get_settings(runtime: State<'_, AppRuntime>) -> Result<SettingsDto, CommandErrorDto> {
  catch_command_panics(|| get_settings_impl(&runtime))
}

#[tauri::command]
fn update_settings(
  runtime: State<'_, AppRuntime>,
  settings: SettingsDto,
) -> Result<SettingsDto, CommandErrorDto> {
  catch_command_panics(|| update_settings_impl(&runtime, settings))
}

#[tauri::command]
fn settings_export(
  runtime: State<'_, AppRuntime>,
  request: SettingsFileRequest,
) -> Result<(), CommandErrorDto> {
  catch_command_panics(|| settings_export_impl(&runtime, Path::new(&request.path)))
}

#[tauri::command]
fn settings_import(
  runtime: State<'_, AppRuntime>,
  request: SettingsFileRequest,
) -> Result<SettingsDto, CommandErrorDto> {
  catch_command_panics(|| settings_import_impl(&runtime, Path::new(&request.path)))
}

#[tauri::command]
fn cam_context(runtime: State<'_, AppRuntime>) -> Result<CamContextDto, CommandErrorDto> {
  catch_command_panics(|| cam_context_impl(&runtime))
}

#[tauri::command]
fn cam_operations(runtime: State<'_, AppRuntime>) -> Result<CamOperationsDto, CommandErrorDto> {
  catch_command_panics(|| cam_operations_impl(&runtime))
}

/// Author a toolpath over a selection, refusing one the selection cannot carry.
///
/// The answer is the whole toolpath list after the change, the same payload `cam_operations`
/// publishes, and the change is one undo step because the mutation is
/// [`cam_app::Command::AddToolpath`] and nothing else.
#[tauri::command]
fn toolpath_add(
  runtime: State<'_, AppRuntime>,
  request: AddToolpathRequestDto,
) -> Result<CamOperationsDto, CommandErrorDto> {
  catch_command_panics(|| toolpath_add_impl(&runtime, request))
}

/// Re-point one toolpath at a different selection, refusing one its current operation cannot cut.
///
/// The answer is the whole toolpath list after the change, the same payload `cam_operations`
/// publishes. Only the geometry changes: the toolpath keeps its id and its name, so re-pointing an
/// object never renames it.
#[tauri::command]
fn toolpath_set_selection(
  runtime: State<'_, AppRuntime>,
  request: SetToolpathSelectionRequestDto,
) -> Result<CamOperationsDto, CommandErrorDto> {
  catch_command_panics(|| toolpath_set_selection_impl(&runtime, request))
}

/// Replace one toolpath's operation, refusing one its own selection cannot carry.
#[tauri::command]
fn toolpath_set_operation(
  runtime: State<'_, AppRuntime>,
  toolpath_id: String,
  operation: cam_model::Operation,
) -> Result<CamOperationsDto, CommandErrorDto> {
  catch_command_panics(|| toolpath_set_operation_impl(&runtime, toolpath_id, operation))
}

/// Rename one toolpath; a blank name is refused rather than stored.
#[tauri::command]
fn toolpath_set_name(
  runtime: State<'_, AppRuntime>,
  toolpath_id: String,
  name: String,
) -> Result<CamOperationsDto, CommandErrorDto> {
  catch_command_panics(|| toolpath_set_name_impl(&runtime, toolpath_id, name))
}

/// Rebind one toolpath to another tool number, leaving its geometry and operation alone.
#[tauri::command]
fn toolpath_set_tool(
  runtime: State<'_, AppRuntime>,
  toolpath_id: String,
  tool_id: Option<String>,
  tool_number: u32,
) -> Result<CamOperationsDto, CommandErrorDto> {
  catch_command_panics(|| toolpath_set_tool_impl(&runtime, toolpath_id, tool_id, tool_number))
}

/// Remove one toolpath, leaving its geometry and every other toolpath alone.
#[tauri::command]
fn toolpath_delete(
  runtime: State<'_, AppRuntime>,
  toolpath_id: String,
) -> Result<CamOperationsDto, CommandErrorDto> {
  catch_command_panics(|| toolpath_delete_impl(&runtime, toolpath_id))
}

/// Move a selection by an explicit delta, as one undo step.
#[tauri::command]
fn geometry_move(
  runtime: State<'_, AppRuntime>,
  request: GeometryMoveRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_move_impl(&runtime, request))
}

/// Add one drilled hole as one undoable document step (154 T6, S6 · B5).
#[tauri::command]
fn geometry_add_drill(
  runtime: State<'_, AppRuntime>,
  request: GeometryAddDrillRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_add_drill_impl(&runtime, request))
}

/// Add one circle as one undoable document step.
#[tauri::command]
fn geometry_add_circle(
  runtime: State<'_, AppRuntime>,
  request: GeometryAddCircleRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_add_circle_impl(&runtime, request))
}

/// Mirror a selection about a point and an X or Y axis as one undoable document step (154 T6, S6 · B5).
///
/// The kernel's `Transform::Mirror` does the geometry; the command only chooses the mirror line's
/// direction from the requested axis. `axis: "X"` flips X about `x`, which is the 2-Sided reflection
/// FlatCAM performs when a board is turned over left-to-right.
#[tauri::command]
fn geometry_mirror(
  runtime: State<'_, AppRuntime>,
  request: GeometryMirrorRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_mirror_impl(&runtime, request))
}

/// Delete a selection, refusing an entity a toolpath cites.
#[tauri::command]
fn geometry_delete(
  runtime: State<'_, AppRuntime>,
  request: GeometryDeleteRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_delete_impl(&runtime, request))
}

/// Combine closed contours with the kernel's boolean union.
#[tauri::command]
fn geometry_combine(
  runtime: State<'_, AppRuntime>,
  request: GeometryCombineRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_combine_impl(&runtime, request))
}

/// Subtract one closed contour from another with the kernel's boolean difference.
#[tauri::command]
fn geometry_subtract(
  runtime: State<'_, AppRuntime>,
  request: GeometrySubtractRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_subtract_impl(&runtime, request))
}

/// Join a selection into one contour, replacing the first and removing the rest.
#[tauri::command]
fn geometry_join(
  runtime: State<'_, AppRuntime>,
  request: GeometryJoinRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_join_impl(&runtime, request))
}

/// Trim one entity with another, replacing the target with the pieces that survive.
#[tauri::command]
fn geometry_trim(
  runtime: State<'_, AppRuntime>,
  request: GeometryTrimRequestDto,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| geometry_trim_impl(&runtime, request))
}

/// Hide or show one source layer as one undoable document step.
///
/// The layer's geometry stays in the document and keeps counting towards the board bounds; only
/// its `visible` flag changes, so hiding is not deleting and undo restores it.
#[tauri::command]
fn layer_set_visible(
  runtime: State<'_, AppRuntime>,
  layer_id: String,
  visible: bool,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| layer_set_visible_impl(&runtime, layer_id, visible))
}

/// Move the machine's XY origin to one of the board's corners as one undoable document step.
///
/// `corner` uses the model's own serde spelling (`bottom_left`, `top_left`, `center`), so an unknown
/// string is refused by deserialization before the command touches the document, and the re-read
/// `cam_context` publishes the new value as `setupOrigin`.
#[tauri::command]
fn board_set_origin(
  runtime: State<'_, AppRuntime>,
  corner: OriginCorner,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| board_set_origin_impl(&runtime, corner))
}

/// Rename one layer as one undoable document step (145 T4, S13).
///
/// Only the name moves: the layer's geometry, role, side and id stay where they are, and the answer
/// is the same edit payload the other layer commands publish, so the browser reads the new
/// `effectiveName` from `cam_context`. A duplicate or blank name is refused before anything is
/// written — no history step, no dirty flag — and one undo restores the previous name.
#[tauri::command]
fn layer_rename(
  runtime: State<'_, AppRuntime>,
  layer_id: String,
  name: String,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| layer_rename_impl(&runtime, layer_id, name))
}

/// Change one layer's role as one undoable document step (145 T5, S15).
///
/// The role crosses as the model's own enum, so the layer form offers exactly the values the
/// command can apply. The answer is the same edit payload the other layer commands publish, so the
/// browser reads the new role from the re-read `cam_context`.
#[tauri::command]
fn layer_set_role(
  runtime: State<'_, AppRuntime>,
  layer_id: String,
  role: cam_model::LayerRole,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| layer_set_role_impl(&runtime, layer_id, role))
}

/// Change one layer's side as one undoable document step (145 T5, S15).
#[tauri::command]
fn layer_set_side(
  runtime: State<'_, AppRuntime>,
  layer_id: String,
  side: cam_model::Side,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| layer_set_side_impl(&runtime, layer_id, side))
}

/// Change one layer's display color as one undoable document step (145 T5, S15).
///
/// A color that is not `#RRGGBB` is refused before anything is written — no history step, no dirty
/// flag — and one undo restores the previous color.
#[tauri::command]
fn layer_set_color(
  runtime: State<'_, AppRuntime>,
  layer_id: String,
  color: String,
) -> Result<GeometryEditDto, CommandErrorDto> {
  catch_command_panics(|| layer_set_color_impl(&runtime, layer_id, color))
}

#[tauri::command]
fn cam_output(runtime: State<'_, AppRuntime>) -> Result<CamOutputDto, CommandErrorDto> {
  catch_command_panics(|| cam_output_impl(&runtime))
}

/// The open document's simulated surface, projected for the 3D preview (S2 · G-DOC-11).
///
/// The sweep is the program's own stream over the document's stock; this command only adds the
/// mesh and its projection, and refuses by name when no document is open.
#[tauri::command]
fn cam_simulation(
  runtime: State<'_, AppRuntime>,
) -> Result<simulation::SimulationDto, CommandErrorDto> {
  catch_command_panics(|| simulation::simulate_open_document(&runtime))
}

/// Emit the open document as one G-code program and answer with its text.
///
/// Nothing is written: this is the command a preview or an in-memory check uses, and the text it
/// answers with is exactly what [`cam_program_write`] puts on disk.
#[tauri::command]
fn cam_program(
  runtime: State<'_, AppRuntime>,
  request: program::ProgramRequest,
) -> Result<program::ProgramDto, CommandErrorDto> {
  catch_command_panics(|| program::program_impl(&runtime, request))
}

/// Project the open document's assembled machining stream as a plan of moves, so the window can
/// draw the toolpaths and enable plan generation without holding a geometry engine (S2, B1).
#[tauri::command]
fn cam_plan_generate(runtime: State<'_, AppRuntime>) -> Result<plan::PlanDto, CommandErrorDto> {
  catch_command_panics(|| plan::plan_generate_impl(&runtime))
}

/// Emit the open document and write the program to the path the host's save dialog returned.
#[tauri::command]
fn cam_program_write(
  runtime: State<'_, AppRuntime>,
  request: program::ProgramWriteRequest,
) -> Result<program::ProgramFileDto, CommandErrorDto> {
  catch_command_panics(|| program::program_write_impl(&runtime, request))
}

/// Read an existing G-code program and answer its move count and machine time (148 T7, S13).
///
/// This is not `open_document`: the reader answers a `MoveStream`, not a document, so the command
/// never replaces the open document, and the summary is what the code editor window shows.
#[tauri::command]
fn open_gcode(
  request: gcode::GcodeOpenRequest,
) -> Result<gcode::GcodeSummaryDto, CommandErrorDto> {
  catch_command_panics(|| gcode::open_gcode_impl(request))
}

/// Export the open document as the DXF `cam-cli export --format dxf` writes, into the path the
/// host's save dialog returned (148 T1, S1).
///
/// One producer for both writers: the bytes are [`cam_export::export_bytes`]' own, so the file the
/// window writes and the file the CLI writes over the same document are the same. A document the
/// format does not carry is refused with the CLI's message form, and the destination is untouched.
#[tauri::command]
fn document_export_write(
  runtime: State<'_, AppRuntime>,
  request: export::ExportWriteRequest,
) -> Result<export::ExportFileDto, CommandErrorDto> {
  catch_command_panics(|| export::export_write_impl(&runtime, request))
}

/// Write the view the webview encoded — the canvas's own pixels, no re-render — to the path the
/// host's save dialog returned (148 T1, S2).
///
/// The payload is the base64 `toDataURL` produced, and it is decoded, walked chunk by chunk (length,
/// type, CRC, IHDR first, at least one IDAT, a final IEND) and checked against the size cap before
/// the destination is touched, so a capture that is not a whole PNG never replaces the file the
/// operator chose (DEBT-009).
#[tauri::command]
fn view_image_write(
  request: view::ViewImageWriteRequest,
) -> Result<view::ViewImageDto, CommandErrorDto> {
  catch_command_panics(|| view::view_image_write_impl(request))
}

/// Run a `.cam` script over the open document (148 T3, S5).
///
/// The script is executed by the same engine `cam-cli script` uses, over the document the window
/// already holds. The report is the engine's stdout and a failure carries the engine's `line L:C`
/// diagnostic, so the window shows the same text the CLI would produce for the same file and
/// document.
#[tauri::command]
fn script_run(
  runtime: State<'_, AppRuntime>,
  request: script::ScriptRunRequest,
) -> Result<script::ScriptRunDto, CommandErrorDto> {
  catch_command_panics(|| script::script_run_impl(&runtime, request))
}

/// Run inline script text typed into the console over the open document (154 T7, S7 · B6).
///
/// Same engine, transaction and answer as `script_run`; only the source of the text differs.
#[tauri::command]
fn script_run_inline(
  runtime: State<'_, AppRuntime>,
  request: script::ScriptRunInlineRequest,
) -> Result<script::ScriptRunDto, CommandErrorDto> {
  catch_command_panics(|| script::script_run_inline_impl(&runtime, request))
}

/// Print the open document to PDF, one page per toolpath, into the path the host's save dialog
/// returned (148 T2, S3 · G-EXP-04).
///
/// The bytes are the export crate's own, and a document the print cannot carry is refused before
/// the destination is touched, so the file the operator chose is never replaced by nothing.
#[tauri::command]
fn pdf_print_write(
  runtime: State<'_, AppRuntime>,
  request: pdf::PdfPrintRequest,
) -> Result<pdf::PdfFileDto, CommandErrorDto> {
  catch_command_panics(|| pdf::pdf_print_write_impl(&runtime, request))
}

/// List the posts the window's selector offers: the crate's embedded dialects and every `.pp` in
/// the app's data directory, by file name (148 T2, S4 · G-EXP-05).
#[tauri::command]
fn list_posts(
  runtime: State<'_, AppRuntime>,
) -> Result<posts::PostCatalogDto, CommandErrorDto> {
  catch_command_panics(|| posts::list_posts_impl(&runtime))
}

/// Validate a chosen post with `parse_post` and, only when it parses, make it the current one
/// (148 T2, S4 · G-EXP-05). An invalid `.pp` is refused naming the file, and the current post
/// stays exactly as it was.
#[tauri::command]
fn select_post(
  runtime: State<'_, AppRuntime>,
  request: posts::PostSelectRequest,
) -> Result<SettingsDto, CommandErrorDto> {
  catch_command_panics(|| posts::select_post_impl(&runtime, request))
}

/// The file the application's tool library lives in, inside its own data directory.
///
/// A library belongs to the application and not to any document (the shell already keeps one
/// `tools.sqlite` per installation, `cam-ui/src/tool_library/library.rs`): one set of tools for every
/// document that is open, still there after one is closed. A document may carry a `tools_ref` and
/// `cam-cli` still honours it; these commands do not read it, so the page can never show a different
/// library than the one the next document would edit.
const TOOL_LIBRARY_FILE: &str = "tools.sqlite";

/// The one lock every command that writes the tool library holds across its whole read-modify-write.
///
/// The store does not make this redundant: `cam_store`'s `save_tool` is a transaction over one tool's
/// three rows (`cam-store/src/tool_edit.rs:241`), and its inserts are per-row upserts
/// (`cam-store/src/tools.rs:665`, `:734`), but nothing compares a version, and this crate reads the
/// library through a second, read-only connection (`read_tool_library`) that no write transaction of
/// the store can span. So a save that read a snapshot before another write landed would put the old
/// values of every field it did not edit back, and two creates could derive the same id and the same
/// tool number from one snapshot. The lock closes that window between invocations of this process,
/// which is the only writer of the file; a cross-process writer and a version column inside
/// `cam-store` are a separate task.
static TOOL_LIBRARY_WRITE: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

/// Take a library write lock, or refuse the write with a structured error.
///
/// A poisoned lock is not swallowed and not cleared: a write that took it would be a write into a
/// library whose last reader panicked halfway through, so the command answers with its own code and
/// writes nothing. `lock` is a parameter rather than the static directly so a test can poison a lock
/// of its own instead of the process-wide one every other test shares.
fn lock_or_refuse(lock: &'static Mutex<()>) -> Result<MutexGuard<'static, ()>, CommandErrorDto> {
  lock.lock().map_err(|_| {
    CommandErrorDto::new(
      "tool_library_write_poisoned",
      "the tool library write lock is poisoned, so nothing was written",
    )
  })
}

/// The process-wide guard a command takes before it reads the library it means to write.
fn lock_tool_library() -> Result<MutexGuard<'static, ()>, CommandErrorDto> {
  lock_or_refuse(&TOOL_LIBRARY_WRITE)
}

/// The guard a tool-library read-modify-write holds for its whole critical section.
type ToolLibraryWriteGuard = MutexGuard<'static, ()>;

/// Run one whole library read-modify-write as the critical section of the process-wide write lock.
///
/// The lock is taken before the body runs and released only after it returns, and the body is handed
/// the guard: a body that reads the library cannot be written without one, so the read cannot be
/// hoisted before the lock or moved after it without the code failing to compile. The proof is
/// structural rather than timed — no sleep, no elapsed time, no scheduling assumption: a test enters
/// this function and a plain `TOOL_LIBRARY_WRITE.try_lock()` fails inside the body, which is only
/// possible while the body really runs under the lock.
fn with_tool_library_write<T>(
  write: impl FnOnce(&ToolLibraryWriteGuard) -> Result<T, CommandErrorDto>,
) -> Result<T, CommandErrorDto> {
  let guard = lock_tool_library()?;
  write(&guard)
}

fn tool_library_path(state: &RuntimeState) -> Result<PathBuf, CommandErrorDto> {
  state
    .data_dir
    .as_ref()
    .map(|dir| dir.join(TOOL_LIBRARY_FILE))
    .ok_or_else(|| {
      CommandErrorDto::new(
        "tool_library_path_missing",
        "no application data directory, so the tool library has no location",
      )
    })
}

/// A library that could not be read, as the page receives it.
///
/// This is the code the read commands already publish, kept for every read so a caller that
/// distinguishes a read failure from a write failure never sees a read reported under
/// `tool_library_unwritable`, which is reserved for a write that could not be made.
fn tool_library_read_error(err: cam_store::StoreError) -> CommandErrorDto {
  CommandErrorDto::new("tool_library_unreadable", err.to_string())
}

/// The library read as a snapshot: every tool, in the library's own order.
///
/// Read-only, and never a writer. A library file that does not exist yet is not an error and not a
/// reason to create one, so it reads as the empty library it would be; an older schema version is
/// read tolerantly, without migrating or writing the file, while every refusal the store itself
/// makes — a newer schema version, a WAL library, a file that is not a usable library — is reported
/// as a structured error naming the file and the reason. Validation of a tool is the store's too
/// (`cam_store::tool_edit::validate_tool`, run by `save_tool`), so nothing here repeats it.
fn read_tool_library(runtime: &AppRuntime) -> Result<Vec<StoredTool>, CommandErrorDto> {
  let path = {
    let state = runtime
      .0
      .lock()
      .map_err(|_| CommandErrorDto::state_poisoned())?;
    tool_library_path(&state)?
  };
  match fs::metadata(&path) {
    Ok(_) => {}
    Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
    Err(err) => {
      return Err(CommandErrorDto::new(
        "tool_library_unreadable",
        format!("{}: {err}", path.display()),
      ));
    }
  }
  let library = ToolLibrary::open_read_only(&path).map_err(tool_library_read_error)?;
  library.tools().map_err(tool_library_read_error)
}

/// One row of the tool tree: what the master list shows, and what a selection names.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolRowDto {
  /// The library's stable geometry id, which is what `tool_detail` is asked for.
  pub id: String,
  /// The program number the cutting data records; `None` for a tool the library holds without one.
  /// The page renders the `T` notation, because the model stores a number.
  pub number: Option<u32>,
  /// The display name: the stored `name_format` rendered the way the store renders it for its own
  /// screen, which is the tool's literal name when the record holds a plain string rather than a
  /// template. S9 leaves open whether that name comes from the file or from the template; publishing
  /// the store's own rendering does not decide it.
  pub name: String,
  /// The kind's distinguishing number, derived from the record: see [`row_meta`].
  pub meta: String,
}

/// One kind's group in the tool tree.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolGroupDto {
  /// The kind's file slug, the stable half of `ToolKind`'s vocabulary (`flat-end-mill`).
  pub kind: String,
  /// The kind's own singular word (`Flat end mill`). A plural heading such as `End mills` is page
  /// copy and is not derived here: the model publishes one label per kind and nothing that plurals it.
  pub label: String,
  /// How many tools the group holds.
  pub count: usize,
  pub tools: Vec<ToolRowDto>,
}

/// The tool tree: groups by kind, each with its count and its rows.
///
/// A group appears exactly when the library holds a tool of its kind, and groups appear in
/// first-appearance order in the library's own order rather than in a second ordering table here: the
/// artboard's `End mills`, `Drills`, `V-bits` is what a library numbered in that order produces
/// without anybody hard-coding it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolTreeDto {
  pub schema: String,
  pub groups: Vec<ToolGroupDto>,
}

/// A number a row can show without the zeroes a reader does not need (`1`, `0.1`, `3.175`).
///
/// Three decimals is the precision the store writes, and the same trimming the old shell's rows do;
/// this crate does not link `cam-ui`, so the one-line rule is restated rather than imported.
fn trimmed_number(value: f64) -> String {
  let text = cam_units::Format::fixed(3).apply(value);
  let trimmed = text.trim_end_matches('0').trim_end_matches('.');
  if trimmed.is_empty() {
    "0".to_owned()
  } else {
    trimmed.to_owned()
  }
}

/// An angle in degrees, at the precision the library is written at.
///
/// The model stores an angle in radians, so `degrees()` of a stored `118.0` reads back
/// `118.00000000000001`: the value is the record's, the noise is the unit round trip. Three decimals
/// is the precision the store writes, so that is the number published for a page to put in a box.
fn degrees_at_library_precision(degrees: f64) -> f64 {
  cam_units::Format::fixed(3).round(degrees)
}

/// A row's dim meta: the number that says which tool of its kind this is.
///
/// S9's artboard quotes a different number per kind — `1F` for an end mill, `118°` for a drill, `0.1`
/// for a V-bit — because the number that tells two tools of one kind apart is the kind's own. The rule
/// is read off the record rather than written per kind as a constant: a kind whose tip is a cone is
/// quoted by that cone (a drill by its included angle, a V-bit by the flat at its tip, which is what
/// distinguishes two V-bits of one angle), and every other kind by its flute count. A number the
/// record does not hold falls through to the next, and a record holding none of them is a dash — never
/// an invented zero.
fn row_meta(tool: &StoredTool) -> String {
  let geometry = &tool.geometry;
  let angle = geometry
    .included_angle
    .map(|angle| format!("{}°", trimmed_number(angle.degrees())));
  let flat = geometry.flat_diameter.map(|flat| trimmed_number(flat.mm()));
  let flutes = geometry.num_flutes.map(|flutes| format!("{flutes}F"));
  match ToolKind::of(geometry) {
    ToolKind::Drill => angle.or(flutes).or(flat),
    ToolKind::VBit => flat.or(angle).or(flutes),
    _ => flutes.or(angle).or(flat),
  }
  .unwrap_or_else(|| "—".to_owned())
}

fn tool_tree_impl(runtime: &AppRuntime) -> Result<ToolTreeDto, CommandErrorDto> {
  let tools = read_tool_library(runtime)?;
  let mut groups: Vec<ToolGroupDto> = Vec::new();
  for tool in &tools {
    let kind = ToolKind::of(&tool.geometry);
    let row = ToolRowDto {
      id: tool.geometry.id.clone(),
      number: tool.cutting.tool_number,
      name: rendered_name(tool),
      meta: row_meta(tool),
    };
    match groups.iter_mut().find(|group| group.kind == kind.slug()) {
      Some(group) => {
        group.count += 1;
        group.tools.push(row);
      }
      None => groups.push(ToolGroupDto {
        kind: kind.slug().to_string(),
        label: kind.label().to_string(),
        count: 1,
        tools: vec![row],
      }),
    }
  }
  Ok(ToolTreeDto {
    schema: "tool-tree@1".into(),
    groups,
  })
}

/// One tool's detail, as the two sections of S10 read it.
///
/// Every value is the record's own or the model's own rendering of it; a value the library does not
/// hold is `None`, never a sample number. Which of these the page lets an operator edit is the page's
/// decision (S10 reads it off the artboard's `.ro` rows against its `<input>` rows), so nothing here
/// marks a field writable or read-only.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDetailDto {
  pub schema: String,
  /// The library's stable geometry id, the same one the tree row carries.
  pub id: String,
  /// The display name, rendered from the record's `name_format` exactly as the tree row's name is.
  pub name: String,
  /// The kind's file slug (`flat-end-mill`).
  pub kind: String,
  /// The kind's own word (`Flat end mill`). S10's `Type` also shows a shape word (`flat`): the shape
  /// families are `cam-ui`'s (`ToolFamily`), and this crate does not link that crate, so no shape is
  /// published rather than a second copy of the rule kept here.
  pub kind_label: String,
  pub number: Option<u32>,
  pub diameter_mm: Option<f64>,
  pub flutes: Option<u32>,
  /// The usable flute length, S10's `Cut length`.
  pub cut_length_mm: Option<f64>,
  pub shank_mm: Option<f64>,
  pub overall_length_mm: Option<f64>,
  /// A conical tip's included angle, which S10's `Type` row and a V-bit's or drill's shape need.
  pub included_angle_deg: Option<f64>,
  /// The flat at a V-bit's tip.
  pub flat_diameter_mm: Option<f64>,
  /// The radius at a ball-nose or corner-radius tip, in millimetres.
  pub tip_radius_mm: Option<f64>,
  pub spindle_rpm: Option<u32>,
  pub cut_feed_mm_per_min: Option<f64>,
  pub plunge_feed_mm_per_min: Option<f64>,
  pub stepover_mm: Option<f64>,
  /// Absent, and published as absent: the model stores a stepover as a length in millimetres and
  /// holds no percentage of the diameter, so S10's `40 %` cannot be read off the record and is not
  /// derived here from a basis the model never states.
  pub stepover_percent: Option<f64>,
}

fn tool_detail_of(tool: &StoredTool) -> ToolDetailDto {
  let geometry = &tool.geometry;
  let cutting = &tool.cutting;
  let kind = ToolKind::of(geometry);
  ToolDetailDto {
    schema: "tool-detail@1".into(),
    id: geometry.id.clone(),
    name: rendered_name(tool),
    kind: kind.slug().to_string(),
    kind_label: kind.label().to_string(),
    number: cutting.tool_number,
    diameter_mm: geometry.diameter.map(Length::mm),
    flutes: geometry.num_flutes,
    cut_length_mm: geometry.flute_length.map(Length::mm),
    shank_mm: geometry.shank_diameter.map(Length::mm),
    overall_length_mm: geometry.overall_length.map(Length::mm),
    included_angle_deg: geometry
      .included_angle
      .map(|angle| degrees_at_library_precision(angle.degrees())),
    flat_diameter_mm: geometry.flat_diameter.map(Length::mm),
    tip_radius_mm: geometry.tip_radius.map(Length::mm),
    spindle_rpm: cutting.spindle_speed,
    cut_feed_mm_per_min: cutting.feed_rate,
    plunge_feed_mm_per_min: cutting.plunge_rate,
    stepover_mm: cutting.stepover.map(Length::mm),
    stepover_percent: None,
  }
}

/// One tool's detail, looked up by the geometry id a tree row carries.
///
/// A tool the library no longer holds is `None`, which the frontend receives as `null`: a selection
/// that names nothing is an absence and not an empty tool made of nulls.
fn tool_detail_impl(
  runtime: &AppRuntime,
  id: &str,
) -> Result<Option<ToolDetailDto>, CommandErrorDto> {
  let tools = read_tool_library(runtime)?;
  // The store's own resolver, so a selection resolves to exactly the tool the emitter would.
  Ok(cam_store::tools::stored_tool_for_id(&tools, id).map(tool_detail_of))
}

#[tauri::command]
fn tool_library_tree(runtime: State<'_, AppRuntime>) -> Result<ToolTreeDto, CommandErrorDto> {
  catch_command_panics(|| tool_tree_impl(&runtime))
}

#[tauri::command]
fn tool_detail(
  runtime: State<'_, AppRuntime>,
  id: String,
) -> Result<Option<ToolDetailDto>, CommandErrorDto> {
  catch_command_panics(|| tool_detail_impl(&runtime, &id))
}

/// A tool kind option the frontend can render in the Type selector (S4/S2).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolKindDto {
  pub schema: String,
  pub slug: String,
  pub label: String,
}

fn tool_kinds_impl() -> Vec<ToolKindDto> {
  ToolKind::ALL
    .iter()
    .map(|kind| ToolKindDto {
      schema: "tool-kind@1".into(),
      slug: kind.slug().to_string(),
      label: kind.label().to_string(),
    })
    .collect()
}

#[tauri::command]
fn tool_kinds() -> Result<Vec<ToolKindDto>, CommandErrorDto> {
  // 145 T9 (S21): the same panic boundary as every other command, so the answer type gains the
  // refusal arm; on success the list crosses exactly as it did before.
  catch_command_panics(|| Ok(tool_kinds_impl()))
}

/// The file the application's tool library lives in, for a command that means to write it.
///
/// The same location [`tool_library_path`] answers for reading; this only lifts it out of the lock,
/// because a write opens the library after the lock is released rather than while it is held.
fn tool_library_write_path(runtime: &AppRuntime) -> Result<PathBuf, CommandErrorDto> {
  let state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  tool_library_path(&state)
}

/// The library opened for writing: the **one** place a command may create or migrate the file.
///
/// [`ToolLibrary::open`] creates a library that is not there and runs every pending migration, which is
/// exactly what a save or a create may do and a read may not. Reading keeps
/// [`ToolLibrary::open_read_only`] (`read_tool_library`), so the two paths differ by the store's own
/// constructor and not by a check here: a read never creates a file, never migrates one, and never
/// leaves a `-wal`/`-shm` companion beside it. A refusal to open for writing is a structured error
/// naming the file and the store's reason.
fn open_tool_library_for_write(runtime: &AppRuntime) -> Result<ToolLibrary, CommandErrorDto> {
  let path = tool_library_write_path(runtime)?;
  ToolLibrary::open(&path)
    .map_err(|err| CommandErrorDto::new("tool_library_unwritable", err.to_string()))
}

/// A store refusal, as the page receives it.
///
/// The rules are the store's (`cam_store::tool_edit::validate_tool`, run by `save_tool`), so nothing is
/// re-checked here: a refusal is mapped to one stable code and the store's own sentence, which is the
/// only wording of that rule. A library that could not be written is a different failure and keeps its
/// own code.
fn tool_write_error(err: WriteToolError) -> CommandErrorDto {
  match err {
    WriteToolError::Invalid(problem) => CommandErrorDto::new("tool_invalid", problem.sentence()),
    WriteToolError::Store(store) => {
      CommandErrorDto::new("tool_library_unwritable", store.to_string())
    }
  }
}

/// Tri-state f64 for tool geometry: absent = do not touch, `null` = clear, number = set (S12/S13).
fn deserialize_tri_state_f64<'de, D>(deserializer: D) -> Result<Option<Option<f64>>, D::Error>
where
  D: serde::Deserializer<'de>,
{
  Ok(Some(Option::<f64>::deserialize(deserializer)?))
}

/// The fields of a tool the page lets an operator edit.
///
/// S10 originally limited edits to name/number/flutes/kind; S12 extends Geometry to be editable.
/// Geometry keys are tri-state: an absent key means "do not change"; an explicit `null` means
/// "clear the field"; a number means "set this value". (`Option<f64>` would collapse absent and
/// null, making a deliberate clear impossible.) `deny_unknown_fields` turns an unknown key into a
/// rejected payload instead of a silently ignored one.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolSaveRequest {
  /// The library's stable geometry id, the same one a tree row carries.
  pub id: String,
  /// S10's `Name` box. The store's `name_format` column holds a plain name as readily as a template,
  /// so the box writes the string it shows (see `cam_store::tool_edit::rendered_name`).
  pub name: String,
  /// S10's `Number` box. Absent when the box is cleared, which the store refuses with its own
  /// `NoToolNumber` rather than a rule invented here.
  pub number: Option<u32>,
  /// S10's `Flutes` box. Absent when the box is cleared, which the store refuses with `NoFlutes`.
  pub flutes: Option<u32>,
  /// Kind slug. Absent means "do not change the type" (S4) so existing three-key drafts keep working.
  #[serde(default)]
  pub kind: Option<String>,
  /// Diameter in mm. Absent = no change; null = clear; value = set.
  #[serde(default, deserialize_with = "deserialize_tri_state_f64")]
  pub diameter_mm: Option<Option<f64>>,
  /// Cut/flute length in mm. Absent = no change; null = clear; value = set.
  #[serde(default, deserialize_with = "deserialize_tri_state_f64")]
  pub cut_length_mm: Option<Option<f64>>,
  /// Shank diameter in mm. Absent = no change; null = clear; value = set.
  #[serde(default, deserialize_with = "deserialize_tri_state_f64")]
  pub shank_mm: Option<Option<f64>>,
  /// Overall length in mm. Absent = no change; null = clear; value = set.
  #[serde(default, deserialize_with = "deserialize_tri_state_f64")]
  pub overall_length_mm: Option<Option<f64>>,
  /// Included angle in degrees. Absent = no change; null = clear; value = set.
  #[serde(default, deserialize_with = "deserialize_tri_state_f64")]
  pub included_angle_deg: Option<Option<f64>>,
  /// Flat diameter (tip flat) in mm. Absent = no change; null = clear; value = set.
  #[serde(default, deserialize_with = "deserialize_tri_state_f64")]
  pub flat_diameter_mm: Option<Option<f64>>,
  /// Tip radius in mm. Absent = no change; null = clear; value = set.
  #[serde(default, deserialize_with = "deserialize_tri_state_f64")]
  pub tip_radius_mm: Option<Option<f64>>,
}

/// What a `+ New` tool starts as: a name, and nothing the store already decides.
///
/// The default shape, the flute count and the number come from the store's own starting point
/// (`cam_store::tool_edit::new_tool`, `next_tool_number`), so a new tool carries no dimension, feed or
/// number this command made up.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolCreateRequest {
  /// The name the page shows for the new tool.
  pub name: String,
}

/// Which tool to duplicate: just its id, like the other tool-library requests.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolDuplicateRequest {
  /// The geometry id of the tool to copy.
  pub id: String,
}

/// A stable, unused geometry id for a tool the library does not hold yet.
///
/// The store derives its link ids from the geometry id and has no id generator of its own, so the
/// command owns this one: `tool-1`, `tool-2`, … — the first suffix no record already carries. It is
/// deterministic rather than random so a create is reproducible, and it is a fresh id rather than a
/// reused one because the library lists tools by geometry id.
fn fresh_tool_id(tools: &[StoredTool]) -> String {
  let mut candidate = 1;
  loop {
    let id = format!("tool-{candidate}");
    if !tools.iter().any(|tool| tool.geometry.id == id) {
      return id;
    }
    candidate += 1;
  }
}

/// The next tool number nothing in `tools` carries, checked against the very snapshot the create
/// writes into.
///
/// `next_tool_number` already answers the lowest free number; this states the invariant where the
/// create decides, so a create can never answer with success for a tool that took another tool's
/// number. A number that turns out to be taken steps to the next free one instead of being reused.
fn free_tool_number(tools: &[StoredTool]) -> u32 {
  let mut candidate = next_tool_number(tools);
  while tools
    .iter()
    .any(|tool| tool.cutting.tool_number == Some(candidate))
  {
    candidate += 1;
  }
  candidate
}

/// Save an existing tool's editable fields, answering with the record as it now stands.
///
/// The whole read-modify-write is the critical section [`with_tool_library_write`] runs under the
/// process-wide write lock, and the library is read **inside** that section: a snapshot taken outside
/// it is the lost update the lock exists to close, because the write would put back every field this
/// command did not edit.
///
/// The tool is read through the read-only path, so a save that names nothing the library holds never
/// opens the file for writing — and a refused save changes no byte of it, because the write only
/// starts once the record it merges into exists.
fn tool_library_save_impl(
  runtime: &AppRuntime,
  request: ToolSaveRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  with_tool_library_write(|lock| save_tool_under_write_lock(lock, runtime, request))
}

/// The body of a save: runs only under the library write lock, through [`with_tool_library_write`].
fn save_tool_under_write_lock(
  _lock: &ToolLibraryWriteGuard,
  runtime: &AppRuntime,
  request: ToolSaveRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  let tools = read_tool_library(runtime)?;
  let stored = stored_tool_for_id(&tools, &request.id).ok_or_else(|| {
    CommandErrorDto::new(
      "tool_not_found",
      format!(
        "the tool library holds no tool with id {}, so nothing was saved",
        request.id
      ),
    )
  })?;

  // Only the editable fields are assigned. Everything else is the record the library already
  // holds, which is how a read-only field stays read-only: there is no assignment to reach it.
  let mut tool = stored.clone();
  tool.geometry.name_format = request.name;
  tool.cutting.tool_number = request.number;
  tool.geometry.num_flutes = request.flutes;

  // S13: apply kind change first (it derives, re-seeds and fills dependents), then explicit
  // geometry values on top so a person's value always beats a computed default.
  if let Some(kind_slug) = request.kind.as_deref() {
    let kind = ToolKind::from_slug(kind_slug).ok_or_else(|| {
      CommandErrorDto::new(
        "tool_kind_unknown",
        format!("unknown tool kind slug: {kind_slug}"),
      )
    })?;
    cam_store::tool_edit::apply_kind_change(&mut tool, kind)
      .map_err(|problem| CommandErrorDto::new("tool_invalid", problem.sentence()))?;
  }
  // S12: geometry keys are tri-state — absent = no change, explicit null = clear, value = set.
  if let Some(value) = request.diameter_mm {
    tool.geometry.diameter = value.map(Length::from_mm);
  }
  if let Some(value) = request.cut_length_mm {
    tool.geometry.flute_length = value.map(Length::from_mm);
  }
  if let Some(value) = request.shank_mm {
    tool.geometry.shank_diameter = value.map(Length::from_mm);
  }
  if let Some(value) = request.overall_length_mm {
    tool.geometry.overall_length = value.map(Length::from_mm);
  }
  if let Some(value) = request.included_angle_deg {
    tool.geometry.included_angle = value.map(Angle::from_degrees);
  }
  if let Some(value) = request.flat_diameter_mm {
    tool.geometry.flat_diameter = value.map(Length::from_mm);
  }
  if let Some(value) = request.tip_radius_mm {
    tool.geometry.tip_radius = value.map(Length::from_mm);
  }

  // S13: re-verify kind invariants on the FINAL tool (after kind defaults + explicit overlay).
  // A ball-nose radius is diameter-determined (S5): if diameter was overlaid but radius was not
  // explicitly provided, re-derive radius from the final diameter so the two stay coherent.
  let final_kind = ToolKind::of(&tool.geometry);
  if final_kind == ToolKind::BallNose && request.tip_radius_mm.is_none() {
    if let Some(diameter) = tool.geometry.diameter {
      tool.geometry.tip_radius = Some(Length::from_mm(diameter.mm() / 2.0));
    }
  }
  cam_store::tool_edit::check_kind_invariants(&tool, final_kind)
    .map_err(|problem| CommandErrorDto::new("tool_invalid", problem.sentence()))?;

  // The store's own writer runs the store's own validation and refuses the whole tool atomically, so
  // the fields merged above are written together or not at all.
  let library = open_tool_library_for_write(runtime)?;
  library.save_tool(&tool).map_err(tool_write_error)?;
  Ok(tool_detail_of(&tool))
}

/// Create a tool, answering with the created record so the page can select it.
///
/// The whole read-modify-write is the critical section [`with_tool_library_write`] runs under the
/// process-wide write lock, and the snapshot is read inside it, through the same connection this
/// create writes with: the fresh id and the next tool number are derived from the library as it stands
/// now, so two creates cannot choose the same identity from one stale snapshot.
fn tool_library_create_impl(
  runtime: &AppRuntime,
  request: ToolCreateRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  with_tool_library_write(|lock| create_tool_under_write_lock(lock, runtime, request))
}

/// The body of a create: runs only under the library write lock, through
/// [`with_tool_library_write`].
fn create_tool_under_write_lock(
  _lock: &ToolLibraryWriteGuard,
  runtime: &AppRuntime,
  request: ToolCreateRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  // The write path is the one place a command may create or migrate the file, and reading through it
  // is what makes the identity below the library's current one rather than a second snapshot. A
  // failure to read that snapshot is a read failure and keeps the read code: only a write that could
  // not be made answers `tool_library_unwritable`.
  let library = open_tool_library_for_write(runtime)?;
  let tools = library.tools().map_err(tool_library_read_error)?;
  let tool = new_tool(
    &fresh_tool_id(&tools),
    &request.name,
    free_tool_number(&tools),
  );
  library.save_tool(&tool).map_err(tool_write_error)?;
  Ok(tool_detail_of(&tool))
}

/// Duplicate a tool, answering with the copied record so the page can select it.
///
/// The whole read-modify-write runs under the process-wide write lock, and the snapshot is read
/// inside it through the same write connection: a missing id is a `tool_not_found` refusal and
/// writes nothing, and the fresh id/number are derived from the library as it stands now.
fn tool_library_duplicate_impl(
  runtime: &AppRuntime,
  request: ToolDuplicateRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  with_tool_library_write(|lock| duplicate_tool_under_write_lock(lock, runtime, request))
}

/// The body of a duplicate: runs only under the library write lock.
fn duplicate_tool_under_write_lock(
  _lock: &ToolLibraryWriteGuard,
  runtime: &AppRuntime,
  request: ToolDuplicateRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  let library = open_tool_library_for_write(runtime)?;
  let tools = library.tools().map_err(tool_library_read_error)?;
  let original = stored_tool_for_id(&tools, &request.id).ok_or_else(|| {
    CommandErrorDto::new(
      "tool_not_found",
      format!(
        "the tool library holds no tool with id {}, so nothing was duplicated",
        request.id
      ),
    )
  })?;
  let copy = duplicate_tool(original, &fresh_tool_id(&tools), free_tool_number(&tools));
  library.save_tool(&copy).map_err(tool_write_error)?;
  Ok(tool_detail_of(&copy))
}

#[tauri::command]
fn tool_library_save(
  runtime: State<'_, AppRuntime>,
  request: ToolSaveRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  catch_command_panics(|| tool_library_save_impl(&runtime, request))
}

#[tauri::command]
fn tool_library_create(
  runtime: State<'_, AppRuntime>,
  request: ToolCreateRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  catch_command_panics(|| tool_library_create_impl(&runtime, request))
}

#[tauri::command]
fn tool_library_duplicate(
  runtime: State<'_, AppRuntime>,
  request: ToolDuplicateRequest,
) -> Result<ToolDetailDto, CommandErrorDto> {
  catch_command_panics(|| tool_library_duplicate_impl(&runtime, request))
}

/// How an imported tool-library file is applied (S6).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ToolImportMode {
  /// Add only tools that do not collide by id, name or number.
  Add,
  /// Replace the whole library with the file's tools.
  Replace,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolImportRequest {
  pub path: String,
  pub mode: ToolImportMode,
  /// The fingerprint the operator confirmed when the replace mode is used; a replace over a
  /// non-empty library is refused without it (`tool_import_fingerprint_required`).
  /// When set, the import also refuses if the file no longer matches.
  #[serde(default)]
  pub expected_fingerprint: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolExportRequest {
  pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolLibraryImportDto {
  pub schema: String,
  pub added: usize,
  pub skipped: usize,
  /// Tools the library held before a replace; 0 for an add.
  pub replaced: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolLibraryExportDto {
  pub schema: String,
  pub count: usize,
}

/// Fingerprint of a tool-library file as read (count + stable content hash). Returned by the peek
/// command so a confirmed replace can refuse to import a file that changed after confirmation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolLibraryImportPeekDto {
  pub schema: String,
  pub count: usize,
  pub fingerprint: String,
}

fn tool_file_fingerprint(text: &str) -> String {
  // Stable FNV-1a 64-bit hash of the file bytes; no crypto dependency, just change detection.
  let mut hash: u64 = 0xcbf29ce484222325;
  for byte in text.as_bytes() {
    hash ^= u64::from(*byte);
    hash = hash.wrapping_mul(0x100000001b3);
  }
  format!("{hash:016x}")
}

fn tool_import_read_error(path: &Path, err: std::io::Error) -> CommandErrorDto {
  CommandErrorDto::new(
    "tool_import_unreadable",
    format!("could not read the tool library file {}: {err}", path.display()),
  )
}

fn tool_import_parse_error(err: cam_store::tool_file::ToolFileError) -> CommandErrorDto {
  use cam_store::tool_file::ToolFileError;
  let (code, message) = match &err {
    ToolFileError::Json(_) => (
      "tool_import_malformed_json",
      format!("the tool library file is not valid JSON: {err}"),
    ),
    ToolFileError::NotALibrary { .. } => (
      "tool_import_not_library",
      format!("the file is not a tool library: {err}"),
    ),
    ToolFileError::UnsupportedVersion { .. } => (
      "tool_import_unsupported_version",
      format!("the tool library file version is not supported: {err}"),
    ),
    ToolFileError::UnknownKind { .. } => (
      "tool_import_unknown_kind",
      format!("the tool library file contains an unknown tool kind: {err}"),
    ),
    ToolFileError::Invalid { .. } => (
      "tool_import_invalid_tool",
      format!("the tool library file contains an invalid tool: {err}"),
    ),
    ToolFileError::UnknownDestination { .. } => (
      "tool_import_unknown_destination",
      format!("the tool library file contains an unknown tool destination: {err}"),
    ),
  };
  CommandErrorDto::new(code, message)
}

fn tool_export_write_error(path: &Path, err: std::io::Error) -> CommandErrorDto {
  CommandErrorDto::new(
    "tool_export_write_failed",
    format!("could not write the tool library file {}: {err}", path.display()),
  )
}

fn tool_import_impl(
  runtime: &AppRuntime,
  request: ToolImportRequest,
) -> Result<ToolLibraryImportDto, CommandErrorDto> {
  let path = PathBuf::from(&request.path);
  let text = fs::read_to_string(&path).map_err(|err| tool_import_read_error(&path, err))?;
  // A confirmed replace carries the fingerprint the operator reviewed; refuse a changed file so the
  // destructive confirmation can never apply to contents the user did not see (F2).
  if let Some(expected) = &request.expected_fingerprint {
    let actual = tool_file_fingerprint(&text);
    if &actual != expected {
      return Err(CommandErrorDto::new(
        "tool_import_changed_since_confirm",
        format!(
          "the tool library file {} changed since it was confirmed; review it again before replacing",
          path.display()
        ),
      ));
    }
  }
  // Validate the whole file before touching the library (S6).
  let imported = cam_store::tool_file::from_json(&text).map_err(tool_import_parse_error)?;
  match request.mode {
    ToolImportMode::Replace => with_tool_library_write(|_lock| {
      let library = open_tool_library_for_write(runtime)?;
      let existing = library.tools().map_err(tool_library_read_error)?;
      // A replace that would destroy tools needs the fingerprint the operator reviewed; a caller
      // that skips the peek cannot erase a library nobody reviewed, and an empty or absent library
      // keeps importing without one. The count is read under this same write lock, so it cannot go
      // stale before the write. The refusal touches no tool row and leaves the tools intact, but the
      // open above may already have migrated an older schema (136 S4).
      if !existing.is_empty() && request.expected_fingerprint.is_none() {
        return Err(CommandErrorDto::new(
          "tool_import_fingerprint_required",
          "this replace would destroy the tools the library already holds, but the request carries \
           no fingerprint; peek the file first with tool_library_import_peek and send the \
           fingerprint that was confirmed",
        ));
      }
      let replaced = existing.len();
      library.replace_tools(&imported).map_err(tool_write_error)?;
      Ok(ToolLibraryImportDto {
        schema: "tool-library-import@1".into(),
        added: imported.len(),
        skipped: 0,
        replaced,
      })
    }),
    ToolImportMode::Add => with_tool_library_write(|_lock| {
      let library = open_tool_library_for_write(runtime)?;
      let existing = library.tools().map_err(tool_library_read_error)?;
      let mut merged = existing.clone();
      let mut added = 0usize;
      let mut skipped = 0usize;
      for tool in &imported {
        if cam_store::tool_edit::is_duplicate_import(tool, &merged) {
          skipped += 1;
        } else {
          merged.push(tool.clone());
          added += 1;
        }
      }
      // Write the full set as one transaction (replace_tools), never one tool at a time.
      library.replace_tools(&merged).map_err(tool_write_error)?;
      Ok(ToolLibraryImportDto {
        schema: "tool-library-import@1".into(),
        added,
        skipped,
        replaced: 0,
      })
    }),
  }
}

fn tool_export_impl(
  runtime: &AppRuntime,
  request: ToolExportRequest,
) -> Result<ToolLibraryExportDto, CommandErrorDto> {
  let tools = read_tool_library(runtime)?;
  let text = cam_store::tool_file::to_json(&tools)
    .map_err(|err| CommandErrorDto::new("tool_export_serialize_failed", err.to_string()))?;
  let path = PathBuf::from(&request.path);
  fs::write(&path, text).map_err(|err| tool_export_write_error(&path, err))?;
  Ok(ToolLibraryExportDto {
    schema: "tool-library-export@1".into(),
    count: tools.len(),
  })
}

#[tauri::command]
fn tool_library_import(
  runtime: State<'_, AppRuntime>,
  request: ToolImportRequest,
) -> Result<ToolLibraryImportDto, CommandErrorDto> {
  catch_command_panics(|| tool_import_impl(&runtime, request))
}

#[tauri::command]
fn tool_library_export(
  runtime: State<'_, AppRuntime>,
  request: ToolExportRequest,
) -> Result<ToolLibraryExportDto, CommandErrorDto> {
  catch_command_panics(|| tool_export_impl(&runtime, request))
}

/// Read and validate a tool-library file and return its tool count and fingerprint, without
/// writing anything. Used by the replace confirmation (S6) to name how many tools the file carries
/// and to bind the confirmed import to the exact bytes that were reviewed (F2).
fn tool_import_peek_impl(
  request: &ToolImportRequest,
) -> Result<ToolLibraryImportPeekDto, CommandErrorDto> {
  let path = PathBuf::from(&request.path);
  let text = fs::read_to_string(&path).map_err(|err| tool_import_read_error(&path, err))?;
  let fingerprint = tool_file_fingerprint(&text);
  let imported = cam_store::tool_file::from_json(&text).map_err(tool_import_parse_error)?;
  Ok(ToolLibraryImportPeekDto {
    schema: "tool-library-import-peek@1".into(),
    count: imported.len(),
    fingerprint,
  })
}

#[tauri::command]
fn tool_library_import_peek(
  request: ToolImportRequest,
) -> Result<ToolLibraryImportPeekDto, CommandErrorDto> {
  catch_command_panics(|| tool_import_peek_impl(&request))
}

/// The one panic log file, under the data directory the app already keeps `recents.json`,
/// `settings.json` and `tools.sqlite` in (145 T9, S21).
fn log_file(data_dir: &Path) -> PathBuf {
  data_dir.join("camcraft.log")
}

/// The log file the panic hook and the command refusals share, resolved once at startup.
///
/// It lives outside `RuntimeState` on purpose: a command that panicked may have died holding the
/// runtime lock, so the refusal reporting it cannot depend on that lock being readable to know
/// which file to name. The hook reads the same value, so both always name one file.
static PANIC_LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// The panic log file as a path worth showing: only when it was actually written.
///
/// The path is resolved at startup, but the hook creates the file on the first entry, so before
/// any panic the path exists while the file does not. Reporting it then would send the operator to
/// nothing; `is_file` (not `exists`) also rejects a directory that happens to carry the name.
fn written_log_path(path: Option<&Path>) -> Option<String> {
  path
    .filter(|path| path.is_file())
    .map(|path| path.to_string_lossy().into_owned())
}

/// The panic payload's own text: the message a `panic!` carried, or a sentence saying the payload
/// was not text, so an entry is never empty and a refusal never says nothing.
fn panic_payload_text(payload: &(dyn std::any::Any + Send)) -> String {
  if let Some(text) = payload.downcast_ref::<&str>() {
    (*text).to_owned()
  } else if let Some(text) = payload.downcast_ref::<String>() {
    text.clone()
  } else {
    "a panic payload that is not text".to_owned()
  }
}

/// One log entry: a timestamp, the thread, where the panic happened and its message, one line.
fn format_panic_entry(info: &std::panic::PanicHookInfo<'_>) -> String {
  let location = info
    .location()
    .map(|location| format!("{}:{}:{}", location.file(), location.line(), location.column()))
    .unwrap_or_else(|| "unknown location".to_owned());
  let thread = std::thread::current()
    .name()
    .unwrap_or("<unnamed>")
    .to_owned();
  let seconds = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map(|elapsed| elapsed.as_secs())
    .unwrap_or(0);
  format!(
    "[ts {seconds}] panic in thread '{thread}' at {location}: {}\n",
    panic_payload_text(info.payload())
  )
}

/// Append one entry to the log file, creating the data directory and the file if they are not
/// there yet. The caller decides what a write failure means; nothing here panics or aborts.
fn append_log_line(path: &Path, line: &str) -> std::io::Result<()> {
  if let Some(parent) = path.parent() {
    fs::create_dir_all(parent)?;
  }
  let mut file = fs::OpenOptions::new().create(true).append(true).open(path)?;
  std::io::Write::write_all(&mut file, line.as_bytes())
}

/// Install, once at startup, the process-wide panic hook that appends every panic to the log file
/// under the data dir (145 T9, S21).
///
/// The hook chains the hook that was installed before it, so the shell's own panic reporting stays
/// exactly as it was and the file gains the entry on top. A data dir the host does not provide is
/// silence: the hook is still installed and logs nothing, because a panic inside the panic logger
/// would be a second failure nobody can read. Write failures are silence for the same reason.
fn install_panic_hook(data_dir: Option<&Path>) {
  if let Some(dir) = data_dir {
    let _ = PANIC_LOG_PATH.set(log_file(dir));
  }
  let previous = std::panic::take_hook();
  std::panic::set_hook(Box::new(move |info| {
    previous(info);
    if let Some(path) = PANIC_LOG_PATH.get() {
      let entry = format_panic_entry(info);
      let _ = append_log_line(path, &entry);
    }
  }));
}

/// Run one command body, so a panic inside it reaches the window as a structured refusal instead
/// of dying inside the invoke task (145 T9, S21).
///
/// The panic hook has already put the entry in the log file by the time this runs — it fires when
/// the panic starts, whether it is caught or not — so the refusal only has to name that file. The
/// message carries the panic's own text and the log path, and the page reports both with the
/// refusal display it already has. Without a data dir the refusal still answers with the panic's
/// text and says nothing was logged.
fn catch_command_panics<T>(
  body: impl FnOnce() -> Result<T, CommandErrorDto>,
) -> Result<T, CommandErrorDto> {
  match std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
    Ok(answer) => answer,
    Err(payload) => {
      let mut message =
        format!("the command panicked: {}", panic_payload_text(payload.as_ref()));
      match PANIC_LOG_PATH.get() {
        Some(path) => {
          message.push_str(&format!(". The panic was logged to {}", path.display()));
        }
        None => {
          message.push_str(". No data directory is known, so the panic was not logged");
        }
      }
      Err(CommandErrorDto::new("command_panicked", message))
    }
  }
}

/// The environment variable that moves every user file to another directory (148 T5, S11).
///
/// It is read once, at startup, before `data_dir` is fixed: when it is set and not empty it is the
/// data directory instead of `app_data_dir()/camcraft`, so `settings.json`, `recents.json`,
/// `tools.sqlite` and the log all land there and none in the default one. That is what lets a test
/// install, a portable copy or a second profile run without touching the real one.
const DATA_DIR_ENV: &str = "CAMCRAFT_DATA_DIR";

/// The environment variable an external e2e harness uses to seed the window before it shows.
///
/// Debug builds only: a release binary compiles none of the code that reads it.
#[cfg(debug_assertions)]
const E2E_SCRIPT_ENV: &str = "CAMCRAFT_E2E_SCRIPT";

/// The environment variable an external e2e harness uses to open a board before the window shows.
///
/// It names a fabrication folder or one loose Gerber/Excellon artefact, and it is read before
/// [`E2E_SCRIPT_ENV`] so a script that runs with both set operates on the imported board. Debug
/// builds only, like the script seed.
#[cfg(debug_assertions)]
const E2E_BOARD_ENV: &str = "CAMCRAFT_E2E_BOARD";

/// Choose the data directory once: the environment override, else `app_data_dir()/camcraft`.
///
/// Split from `setup` as a pure decision so the choice is testable without a window or an
/// environment mutation; an empty override is treated as unset.
fn data_dir_from(override_dir: Option<PathBuf>, app_data_dir: Option<PathBuf>) -> Option<PathBuf> {
  match override_dir {
    Some(dir) if !dir.as_os_str().is_empty() => Some(dir),
    _ => app_data_dir.map(|dir| dir.join("camcraft")),
  }
}

/// The script `CAMCRAFT_E2E_SCRIPT` names, if the value is set and not empty.
///
/// Split from the environment read so the unset decision is testable without mutating the
/// process-wide environment other tests share.
#[cfg(debug_assertions)]
fn e2e_script_from(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
  value.filter(|value| !value.is_empty()).map(PathBuf::from)
}

/// Read the e2e seed script from the environment.
#[cfg(debug_assertions)]
fn e2e_script_from_env() -> Option<PathBuf> {
  e2e_script_from(std::env::var_os(E2E_SCRIPT_ENV))
}

/// The board `CAMCRAFT_E2E_BOARD` names, if the value is set and not empty.
///
/// Split from the environment read for the same reason as [`e2e_script_from`].
#[cfg(debug_assertions)]
fn e2e_board_from(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
  value.filter(|value| !value.is_empty()).map(PathBuf::from)
}

/// Read the e2e seed board from the environment.
#[cfg(debug_assertions)]
fn e2e_board_from_env() -> Option<PathBuf> {
  e2e_board_from(std::env::var_os(E2E_BOARD_ENV))
}

/// Import the board `CAMCRAFT_E2E_BOARD` names into `runtime`, and answer whether one is open.
///
/// Debug builds only. `None` (the variable unset) changes nothing and answers `false`. The import is
/// the window's own `open_board_sources` adapter, so a folder and a loose artefact behave exactly as
/// they do from the page, and the imported/unrecognized/warning counts go to stderr. A failed import
/// is reported there too and leaves the runtime's document as it was, so the default document (or a
/// board seeded by an earlier call) survives.
#[cfg(debug_assertions)]
fn seed_from_e2e_board(runtime: &AppRuntime, board: Option<&Path>) -> bool {
  let Some(board) = board else {
    return false;
  };
  match open_board_sources_impl(runtime, board.to_string_lossy().into_owned(), true) {
    Ok(sources) => {
      eprintln!(
        "{E2E_BOARD_ENV} {}: imported {}, unrecognized {}, warnings {}",
        board.display(),
        sources.imported_count,
        sources.unrecognized_count,
        sources.warning_count
      );
      true
    }
    Err(error) => {
      eprintln!("{E2E_BOARD_ENV} {}: {}", board.display(), error.message);
      false
    }
  }
}

/// Run the e2e seed script and install its document into `runtime` before the window shows.
///
/// Debug builds only. `None` (the variable unset) changes nothing. The script runs in the engine's
/// file mode, the one that reads the document from its `open` line, and its reports, notices and
/// any refusal go to stderr. A failed run leaves the runtime on its default document and answers
/// the failure so a caller (or a test) can see it was reported, never silently swallowed.
#[cfg(debug_assertions)]
fn seed_from_e2e_script(runtime: &AppRuntime, script: Option<&Path>) -> Option<cam_cli::Failure> {
  let script = script?;
  let mut reports = Vec::new();
  let mut notices = Vec::new();
  let outcome = e2e_script_document(script, &mut reports, &mut notices);
  eprint!("{}", String::from_utf8_lossy(&reports));
  eprint!("{}", String::from_utf8_lossy(&notices));
  match outcome {
    Ok(document) => {
      if let Ok(mut state) = runtime.0.lock() {
        state.app.replace_document(document);
      }
      None
    }
    Err(failure) => {
      eprintln!("{E2E_SCRIPT_ENV} {}: {failure}", script.display());
      Some(failure)
    }
  }
}

/// Run the e2e seed script on the document already open in `runtime`.
///
/// This is the window's scripting path ([`script::script_run_impl`]), not the file mode
/// [`seed_from_e2e_script`] uses: `open` is a no-op because the board is already open, and `save` is
/// refused because the host owns the document. That is what lets a script operate on a board seeded
/// by [`seed_from_e2e_board`] instead of opening a second document of its own.
#[cfg(debug_assertions)]
fn seed_from_e2e_script_on_open(
  runtime: &AppRuntime,
  script: Option<&Path>,
) -> Option<CommandErrorDto> {
  let script = script?;
  match script::script_run_impl(
    runtime,
    script::ScriptRunRequest {
      script_path: script.to_string_lossy().into_owned(),
    },
  ) {
    Ok(run) => {
      eprint!("{}", run.report);
      eprint!("{}", run.notices);
      None
    }
    Err(error) => {
      eprintln!("{E2E_SCRIPT_ENV} {}: {}", script.display(), error.message);
      Some(error)
    }
  }
}

/// Seed `runtime` from the e2e environment before the window shows.
///
/// Order: `CAMCRAFT_E2E_BOARD` first, then `CAMCRAFT_E2E_SCRIPT`. The board is what the script can
/// operate on, so it has to be open before the script runs: with both set the script runs hosted on
/// the imported board, and with only the script set the existing file-mode seed is unchanged.
#[cfg(debug_assertions)]
fn seed_from_e2e(runtime: &AppRuntime, board: Option<&Path>, script: Option<&Path>) {
  if seed_from_e2e_board(runtime, board) {
    let _ = seed_from_e2e_script_on_open(runtime, script);
  } else {
    let _ = seed_from_e2e_script(runtime, script);
  }
}

/// Run `script` in file mode and answer the document it produced.
///
/// File mode keeps its document private until the script's own `save`, so the script is copied to a
/// scratch directory with one `save` appended: the engine then writes exactly the document the
/// script built, and the harness reads it back with the same loader `open` uses. The scratch
/// directory is removed whether the run succeeded or not.
#[cfg(debug_assertions)]
fn e2e_script_document(
  script: &Path,
  reports: &mut Vec<u8>,
  notices: &mut Vec<u8>,
) -> Result<Document, cam_cli::Failure> {
  let text = fs::read_to_string(script)
    .map_err(|error| cam_cli::Failure::input(format!("{}: {error}", script.display())))?;
  let nanos = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map(|elapsed| elapsed.as_nanos())
    .unwrap_or_default();
  let scratch = std::env::temp_dir().join(format!("camcraft-e2e-{}-{nanos}", std::process::id()));
  fs::create_dir_all(&scratch)
    .map_err(|error| cam_cli::Failure::input(format!("{}: {error}", scratch.display())))?;
  let seeded_script = scratch.join("seed.cam");
  let seeded_document = scratch.join("seed.cmc");
  let mut lines = text;
  if !lines.is_empty() && !lines.ends_with('\n') {
    lines.push('\n');
  }
  lines.push_str(&format!("save \"{}\"\n", seeded_document.display()));
  let outcome = (|| {
    fs::write(&seeded_script, lines).map_err(|error| {
      cam_cli::Failure::input(format!("{}: {error}", seeded_script.display()))
    })?;
    cam_cli::script::run_script_to(&seeded_script, reports, notices)?;
    cam_cli::open(&seeded_document)
  })();
  let _ = fs::remove_dir_all(&scratch);
  outcome
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  let initial = RuntimeState {
    app: AppState::new(Document::new(Board::default_board())),
    path: None,
    extras: BTreeMap::new(),
    data_dir: None,
    recents: Vec::new(),
    settings: SettingsDto::default(),
  };

  tauri::Builder::default()
    .manage(AppRuntime(
      Mutex::new(initial),
      AtomicU8::new(IMPORT_STAGE_IDLE)
    ))
    .setup(|app| {
      // 148 T5 (S11): one decision, read once, before any file is resolved against it.
      let data_dir = data_dir_from(
        std::env::var_os(DATA_DIR_ENV).map(PathBuf::from),
        app.path().app_data_dir().ok(),
      );
      // 145 T9 (S21): the panic hook is installed once, the moment the data dir is known, so a
      // panic anywhere in the process — inside a command or not — leaves its entry in the one
      // log file the command refusals name.
      install_panic_hook(data_dir.as_deref());
      if let Some(dir) = data_dir.clone() {
        let recents = read_recents(&dir);
        let settings = load_accepted_settings(&dir);
        let runtime = app.state::<AppRuntime>();
        if let Ok(mut state) = runtime.0.lock() {
          state.data_dir = Some(dir);
          state.recents = recents;
          state.settings = settings;
        }
      }
      // Debug-only e2e seed: an external harness opens the window in a state it chose, with no
      // user input. A release build compiles this block away, so the variable is ignored there.
      #[cfg(debug_assertions)]
      {
        let runtime = app.state::<AppRuntime>();
        seed_from_e2e(
          &runtime,
          e2e_board_from_env().as_deref(),
          e2e_script_from_env().as_deref(),
        );
      }
      // 145 T4 (S11): the window opens where the last session closed it, and the theme it closed
      // with was already restored through `get_settings` by the page. A geometry that is absent or
      // unusable leaves the configured default; nothing on this path can fail the launch.
      if let Some(window) = app.get_webview_window("main") {
        let stored = {
          let runtime = app.state::<AppRuntime>();
          runtime
            .0
            .lock()
            .ok()
            .and_then(|state| state.settings.window.clone())
        };
        if let Some(geometry) = stored {
          restore_window_geometry(&window, &geometry);
        }
        // The close is when the window's geometry is final: capture it there, into the one
        // settings file, through the same atomic write every preference already uses.
        let closing = window.clone();
        window.on_window_event(move |event| {
          if let tauri::WindowEvent::CloseRequested { .. } = event {
            persist_window_geometry(&closing);
          }
        });
      }
      Ok(())
    })
    .plugin(
      tauri_plugin_log::Builder::new()
        .level(tauri_plugin_log::log::LevelFilter::Info)
        .build(),
    )
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_dialog::init())
    .invoke_handler(invoke_handler())
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}

/// The IPC commands this app serves.
///
/// One list, read by [`run`] and by the tests that drive the commands over IPC: a command missing
/// from here is a command the shell cannot call, so the tests invoke the same registration the app
/// ships rather than a copy of it that could drift.
fn invoke_handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static
{
  tauri::generate_handler![
    document_status,
    app_info,
    bug_report_info,
    new_document,
    open_document,
    open_board_sources,
    save_document,
    list_recents,
    get_settings,
    update_settings,
    settings_export,
    settings_import,
    cam_context,
    board_geometry,
    entity_check,
    cam_operations,
    toolpath_add,
    toolpath_set_selection,
    toolpath_set_operation,
    toolpath_set_name,
    toolpath_set_tool,
    toolpath_delete,
    geometry_move,
    geometry_add_drill,
    geometry_add_circle,
    geometry_mirror,
    geometry_delete,
    geometry_combine,
    geometry_subtract,
    geometry_join,
    geometry_trim,
    layer_set_visible,
    board_set_origin,
    cam_output,
    cam_simulation,
    cam_plan_generate,
    cam_program,
    cam_program_write,
    open_gcode,
    document_export_write,
    view_image_write,
    script_run,
    script_run_inline,
    pdf_print_write,
    list_posts,
    select_post,
    tool_library_tree,
    tool_detail,
    tool_library_save,
    tool_library_create,
    tool_library_duplicate,
    tool_library_import,
    tool_library_import_peek,
    tool_library_export,
    tool_kinds,
    window_set_fullscreen,
    vbit_isolation_depth,
    layer_rename,
    autosave_document,
    layer_set_role,
    layer_set_side,
    layer_set_color,
    import_progress
  ]
}

/// Depth a V-bit must cut for a requested isolation width (149 T1, S1 · G-UI-22).
///
/// The number is the CLI's own derivation, [`cam_cli::vbit_isolation_depth_mm`] — the function
/// `cam-cli isolate` applies to `--diameter` with `--vbit-angle`/`--vbit-tip` (O19, `G-JOB-12`) —
/// never a second formula in the window. A refusal is the operation's sentence, unchanged.
#[tauri::command]
fn vbit_isolation_depth(
  target_diameter_mm: f64,
  included_angle_deg: f64,
  tip_diameter_mm: f64,
) -> Result<f64, CommandErrorDto> {
  catch_command_panics(|| {
    vbit_isolation_depth_impl(target_diameter_mm, included_angle_deg, tip_diameter_mm)
  })
}

fn vbit_isolation_depth_impl(
  target_diameter_mm: f64,
  included_angle_deg: f64,
  tip_diameter_mm: f64,
) -> Result<f64, CommandErrorDto> {
  cam_cli::vbit_isolation_depth_mm(target_diameter_mm, included_angle_deg, tip_diameter_mm)
    .map_err(|error| CommandErrorDto::new("vbit_depth_refused", error.to_string()))
}

/// Enter or leave fullscreen (145 T2, S7).
///
/// The state belongs to the window, never to the document: this command takes no `AppRuntime`, so it
/// has no path to a document write, a history step or a preference file, and it answers the state it
/// applied so the ribbon mirrors the window instead of its own guess. A window manager that refuses
/// the change crosses the boundary as a refusal the status line reports.
#[tauri::command]
fn window_set_fullscreen<R: tauri::Runtime>(
  window: tauri::WebviewWindow<R>,
  fullscreen: bool,
) -> Result<bool, CommandErrorDto> {
  catch_command_panics(|| {
    window.set_fullscreen(fullscreen).map_err(|error| {
      CommandErrorDto::new(
        "window_fullscreen_failed",
        format!("the window did not change fullscreen: {error}"),
      )
    })?;
    Ok(fullscreen)
  })
}

/// Put the window back where the last session closed it (145 T4, S11).
///
/// The geometry is stored physical, so a relaunch on the same display lands exactly on the window
/// the operator left; a DPI change between sessions is accepted drift, not a bug this code chases.
/// A stored geometry without a usable size is ignored: restoring is a convenience, never an error
/// the operator reads, and the configured default stays untouched.
fn restore_window_geometry<R: tauri::Runtime>(
  window: &tauri::WebviewWindow<R>,
  geometry: &WindowGeometryDto,
) {
  if geometry.width == 0 || geometry.height == 0 {
    return;
  }
  let _ = window.set_size(tauri::PhysicalSize::new(geometry.width, geometry.height));
  let _ = window.set_position(tauri::PhysicalPosition::new(geometry.x, geometry.y));
  if geometry.maximized {
    let _ = window.maximize();
  }
}

/// Merge one captured geometry into the runtime's settings and persist them.
///
/// Split from the window-event capture so the write into the operator's preferences file — the part
/// the criterion is about — is testable without a window. A settings file this build refuses (an
/// unknown version) or cannot read is the operator's data: a capture never overwrites either, so
/// both stay untouched until an explicit write heals them. A current-version file gets its geometry
/// updated from the file's own settings — not from the runtime's, which may be stale relative to
/// disk — so the capture writes the geometry and nothing else changes; a file this build has no
/// record of (absent) is written from the runtime's defaults. `false` means the write did not
/// happen, which on the exit path nobody can be answered, so the callers treat it as silence.
fn persist_captured_geometry(state: &mut RuntimeState, geometry: WindowGeometryDto) -> bool {
  let dir = match state.data_dir.clone() {
    Some(dir) => dir,
    None => return false,
  };
  let mut next = match load_settings(&dir) {
    // The file on disk is the truth for its own fields: the capture only moves the geometry.
    SettingsLoad::Loaded(file) => file,
    SettingsLoad::Defaults => state.settings.clone(),
    // A file this build cannot fully understand is never overwritten by a background write.
    SettingsLoad::VersionUnsupported { .. } | SettingsLoad::Unreadable => return false,
  };
  next.window = Some(geometry);
  write_settings(&dir, &next).is_ok()
}

/// Whether a window's own outer bounds are presentation, not geometry the operator chose.
///
/// A fullscreen, maximized or minimized window reports its monitor's size or placeholder offscreen
/// bounds, none of which is the normal-state geometry a relaunch should restore: those keep the
/// stored normal-state geometry and move only the maximized flag. Extracted as a pure decision so
/// the close-time rule is testable without a window; the queries that feed it (`is_fullscreen`,
/// `is_maximized`, `is_minimized`) are window-manager calls the mock runtime cannot answer.
fn presentation_only_window(fullscreen: bool, maximized: bool, minimized: bool) -> bool {
  fullscreen || maximized || minimized
}

/// Capture the window's outer geometry into the settings and persist them at close time.
///
/// A fullscreen, maximized or minimized window reports monitor or placeholder bounds, which is
/// presentation the operator did not choose: those keep the stored normal-state geometry and move
/// only the maximized flag. A poisoned lock, a missing data directory or an unreadable window are
/// silence on the exit path, where an error could not be answered to anyone.
fn persist_window_geometry<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
  let maximized = window.is_maximized().unwrap_or(false);
  let minimized = window.is_minimized().unwrap_or(false);
  let presentation_only =
    presentation_only_window(window.is_fullscreen().unwrap_or(false), maximized, minimized);
  let (size, position) = if presentation_only {
    (None, None)
  } else {
    match (window.outer_size(), window.outer_position()) {
      (Ok(size), Ok(position)) => (Some(size), Some(position)),
      _ => (None, None),
    }
  };
  let state = window.state::<AppRuntime>();
  let Ok(mut state) = state.0.lock() else {
    return;
  };
  let geometry = match (size, position) {
    (Some(size), Some(position)) => Some(WindowGeometryDto {
      x: position.x,
      y: position.y,
      width: size.width,
      height: size.height,
      maximized: false,
    }),
    _ => state.settings.window.as_ref().map(|stored| {
      let mut stored = stored.clone();
      stored.maximized = maximized;
      stored
    }),
  };
  if let Some(geometry) = geometry {
    let _ = persist_captured_geometry(&mut state, geometry);
  }
}

/// Answer the import progress the page polls while its import promise is pending (145 T7, S19).
#[tauri::command]
fn import_progress(runtime: State<'_, AppRuntime>) -> Result<ImportProgressDto, CommandErrorDto> {
  catch_command_panics(|| import_progress_impl(&runtime))
}

// 145 T7 (S19): the import's progress is polled, not emitted.

/// The idle code of the polled import stage: no import is running.
/// `pub(crate)`: `program.rs`'s test helper constructs the whole `AppRuntime`, so it has to name
/// the same initializer every other construction site uses.
pub(crate) const IMPORT_STAGE_IDLE: u8 = 0;

/// One stage of a board-sources import, published while the import command is still running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImportStage {
  /// The folder or artefact is being read and parsed, with the runtime lock released.
  Reading,
  /// The parsed board is being applied to the open one, under the runtime lock.
  Applying,
}

impl ImportStage {
  fn code(self) -> u8 {
    match self {
      Self::Reading => 1,
      Self::Applying => 2,
    }
  }

  fn from_code(code: u8) -> Option<Self> {
    match code {
      1 => Some(Self::Reading),
      2 => Some(Self::Applying),
      _ => None,
    }
  }

  fn name(self) -> &'static str {
    match self {
      Self::Reading => "reading",
      Self::Applying => "applying",
    }
  }
}

impl AppRuntime {
  /// The running import's stage, or `None` between imports.
  ///
  /// Read and written without the runtime lock: the progress must answer while the import holds
  /// or waits for that lock, and a stage write must never hold it. The orderings only have to
  /// publish one byte a page renders; `SeqCst` is the conservative choice for a single flag.
  fn import_stage(&self) -> Option<ImportStage> {
    ImportStage::from_code(self.1.load(Ordering::SeqCst))
  }

  fn set_import_stage(&self, stage: Option<ImportStage>) {
    self
      .1
      .store(stage.map_or(IMPORT_STAGE_IDLE, ImportStage::code), Ordering::SeqCst);
  }
}

/// The polled progress of a board-sources import (145 T7, S19).
///
/// Not emitted: the page reads it while its import promise is pending, so there is no event
/// channel, no listener and no new dependency — one command, one byte behind it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgressDto {
  pub schema: String,
  pub active: bool,
  pub stage: Option<&'static str>,
}

fn import_progress_impl(runtime: &AppRuntime) -> Result<ImportProgressDto, CommandErrorDto> {
  let stage = runtime.import_stage();
  Ok(ImportProgressDto {
    schema: "cam-import-progress@1".into(),
    active: stage.is_some(),
    stage: stage.map(ImportStage::name),
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::posts::{list_posts_impl, select_post_impl, PostCatalogDto, PostSelectRequest};
  use std::fs;
  use std::sync::Arc;
  use std::time::{Duration, Instant};

  fn temp_path(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!(
      "camcraft-tauri-{name}-{}-{}.cmc",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    p
  }

  fn runtime() -> AppRuntime {
    runtime_with(Document::new(Board::default_board()))
  }

  fn runtime_with(document: Document) -> AppRuntime {
    AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(document),
      path: None,
      extras: BTreeMap::new(),
      data_dir: None,
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE))
  }

  #[test]
  fn snapshot_reports_default_document() {
    let rt = runtime();
    let dto = document_status_impl(&rt).expect("status");
    assert_eq!(dto.schema, "cam-document-status@1");
    assert_eq!(dto.document_schema, cam_model::DOCUMENT_SCHEMA);
    assert!(!dto.dirty);
    assert_eq!(dto.path, None);
    assert_eq!(dto.layer_count, 0);
    assert_eq!(dto.toolpath_count, 0);
    assert!(dto.board_width_mm > 0.0);
  }

  // 149 T2 (S2 · G-UI-18): both About values come from their owners, never from a literal in this
  // file. The version is read from the Tauri manifest itself and the schema from the model
  // constant, so a hand-typed string would fail here.
  #[test]
  fn app_info_reports_the_manifest_version_and_the_model_schema() {
    let dto = app_info_impl().expect("app info");
    let manifest: serde_json::Value = serde_json::from_str(
      &fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json"))
        .expect("read the Tauri manifest"),
    )
    .expect("the Tauri manifest is JSON");
    assert_eq!(dto.schema, "cam-app-info@1");
    assert_eq!(
      dto.version,
      manifest["version"]
        .as_str()
        .expect("the manifest declares a version")
    );
    assert_eq!(dto.document_schema, cam_model::DOCUMENT_SCHEMA);
  }

  // 149 T3 (S3 · G-UI-17): the report carries the version from the same owner the About dialog
  // reads, the platform this binary actually runs on, and the log path only when the file exists.
  #[test]
  fn bug_report_info_reports_the_manifest_version_and_the_platform() {
    let dto = bug_report_info_impl().expect("bug report info");
    let manifest: serde_json::Value = serde_json::from_str(
      &fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json"))
        .expect("read the Tauri manifest"),
    )
    .expect("the Tauri manifest is JSON");
    assert_eq!(dto.schema, "bug-report-info@1");
    assert_eq!(
      dto.version,
      manifest["version"]
        .as_str()
        .expect("the manifest declares a version")
    );
    assert_eq!(
      dto.system,
      format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH)
    );
  }

  #[test]
  fn written_log_path_names_only_a_file_that_exists() {
    let dir = archive_dir("bug-report-log");
    let path = dir.join("camcraft.log");
    assert_eq!(written_log_path(None), None);
    assert_eq!(
      written_log_path(Some(path.as_path())),
      None,
      "a path nobody wrote to is not a log to open"
    );
    fs::write(&path, "panic entry\n").expect("write the log");
    assert_eq!(
      written_log_path(Some(path.as_path())),
      Some(path.to_string_lossy().into_owned())
    );
    let _ = fs::remove_dir_all(&dir);
  }

  fn layer(id: &str, role: cam_model::LayerRole) -> cam_model::Layer {
    cam_model::Layer {
      id: id.to_string(),
      name: id.to_string(),
      role,
      side: cam_model::Side::Top,
      color: "#dc5a5a".to_string(),
      visible: true,
      apertures: Vec::new(),
      entities: Vec::new(),
      source: cam_model::Provenance::default(),
    }
  }

  fn layer_with(
    id: &str,
    role: cam_model::LayerRole,
    entities: Vec<cam_model::Entity>,
  ) -> cam_model::Layer {
    let mut layer = layer(id, role);
    layer.entities = entities;
    layer
  }

  fn contour_entity(id: &str, closed: bool) -> cam_model::Entity {
    cam_model::Entity {
      id: id.to_string(),
      kind: cam_model::EntityKind::Contour {
        contour: cam_geom::Contour::from_points(
          &[
            cam_geom::Point2::new(10.0, 10.0),
            cam_geom::Point2::new(30.0, 10.0),
            cam_geom::Point2::new(30.0, 20.0),
            cam_geom::Point2::new(10.0, 20.0),
          ],
          closed,
        )
        .expect("the square is a valid contour"),
      },
      source: cam_model::Provenance::default(),
    }
  }

  fn hole_entity(id: &str) -> cam_model::Entity {
    cam_model::Entity {
      id: id.to_string(),
      kind: cam_model::EntityKind::Drill {
        center: cam_geom::Point2::new(20.0, 15.0),
        diameter: cam_units::Length::from_mm(0.8),
      },
      source: cam_model::Provenance::default(),
    }
  }

  /// The `isolation` operation as a page sends it: the model's own `kind` tag and field names.
  fn isolation_json() -> serde_json::Value {
    serde_json::json!({
      "kind": "isolation",
      "passes": 1,
      "overlap": 0.5,
      "direction": "climb",
      "isolation_kind": "full",
      "cut_depth": 0.1,
      "keep_pours": false,
    })
  }

  /// The `cutout` operation as a page sends it.
  fn cutout_json() -> serde_json::Value {
    serde_json::json!({
      "kind": "cutout",
      "margin": 0.0,
      "tabs": [],
      "tab_kind": "straight",
      "pass_depth": 0.0,
      "cut_depth": 1.6,
      "cut_interiors": false,
    })
  }

  /// A document with one copper layer holding the closed contour `E1` and the open contour `E2`, a
  /// drill layer holding the hole `E3`, and a keepout layer holding the closed contour `E4`.
  fn authoring_document() -> Document {
    let mut doc = Document::new(Board::default_board());
    doc.layers = vec![
      layer_with(
        "top",
        cam_model::LayerRole::CopperTop,
        vec![contour_entity("E1", true), contour_entity("E2", false)],
      ),
      layer_with("drill", cam_model::LayerRole::Drill, vec![hole_entity("E3")]),
      layer_with(
        "keepout",
        cam_model::LayerRole::Keepout,
        vec![contour_entity("E4", true)],
      ),
    ];
    doc
  }

  /// The requested add payload as a page sends it, with `operation` and `entity_ids` supplied.
  fn add_payload(operation: serde_json::Value, entity_ids: &[&str]) -> serde_json::Value {
    serde_json::json!({
      "toolpathId": "TP1",
      "name": "Top isolation",
      "entityIds": entity_ids,
      "toolNumber": 1,
      "operation": operation,
    })
  }

  /// The same request addressing a layer instead of naming entities.
  fn add_layer_payload(operation: serde_json::Value, layer_id: &str) -> serde_json::Value {
    serde_json::json!({
      "toolpathId": "TP1",
      "name": "Drill layer",
      "layerId": layer_id,
      "toolNumber": 1,
      "operation": operation,
    })
  }

  /// Deserialize a payload the way the command wrapper does, then run the command.
  fn add_from_payload(
    runtime: &AppRuntime,
    payload: serde_json::Value,
  ) -> Result<CamOperationsDto, CommandErrorDto> {
    let request: AddToolpathRequestDto =
      serde_json::from_value(payload).expect("the page payload deserializes into the request DTO");
    toolpath_add_impl(runtime, request)
  }

  /// The operations payload as the page receives it.
  fn operations_json(result: Result<CamOperationsDto, CommandErrorDto>) -> serde_json::Value {
    serde_json::to_value(result.expect("the command answers with the toolpath list")).expect("json")
  }

  /// The refusal as the page receives it: the stable code and the refusal's own sentence.
  fn refusal_json(result: Result<CamOperationsDto, CommandErrorDto>) -> serde_json::Value {
    let err = result.expect_err("the command must refuse");
    serde_json::to_value(&err).expect("json")
  }

  #[test]
  fn cam_context_reports_document_layers_material_and_setup() {
    let mut board = Board::default_board();
    board.width = cam_units::Length::from_mm(300.0);
    board.height = cam_units::Length::from_mm(200.0);
    board.thickness = cam_units::Length::from_mm(4.0);
    let mut doc = Document::new(board);
    doc.layers = vec![
      layer("top-copper", cam_model::LayerRole::CopperTop),
      layer("drill", cam_model::LayerRole::Drill),
    ];

    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(doc),
      path: None,
      extras: BTreeMap::new(),
      data_dir: None,
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));

    let dto = cam_context_impl(&rt).expect("cam context");
    assert_eq!(dto.schema, "cam-context@2");
    assert_eq!(
      dto.layer_names,
      vec!["top-copper".to_string(), "drill".to_string()]
    );
    // The document model stores no material, so the command reports that it has none instead of
    // inventing one.
    assert_eq!(dto.material, None);
    assert_eq!(dto.stock_width_mm, 300.0);
    assert_eq!(dto.stock_height_mm, 200.0);
    assert_eq!(dto.stock_thickness_mm, 4.0);
    assert_eq!(dto.setup_origin, OriginCorner::BottomLeft);
    assert_eq!(dto.setup_side_up, cam_model::BoardSideUp::Top);

    // The payload as the frontend receives it: every key it reads, in serde's casing, and the enum
    // encodings too, so a rename cannot silently break the consumer. `layerNames` stays for
    // existing consumers; `layers` carries the per-object description.
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({
        "schema": "cam-context@2",
        "layerNames": ["top-copper", "drill"],
        "layers": [
          {
            "id": "top-copper",
            "effectiveName": "top-copper",
            "role": "copper_top",
            "side": "top",
            "color": "#dc5a5a",
            "visible": true,
            "entityCount": 0,
            "authorableOperations": [],
            "provenance": { "file": null, "format": null, "date": null, "hash": null }
          },
          {
            "id": "drill",
            "effectiveName": "drill",
            "role": "drill",
            "side": "top",
            "color": "#dc5a5a",
            "visible": true,
            "entityCount": 0,
            "authorableOperations": [],
            "provenance": { "file": null, "format": null, "date": null, "hash": null }
          }
        ],
        "material": null,
        "stockWidthMm": 300.0,
        "stockHeightMm": 200.0,
        "stockThicknessMm": 4.0,
        "setupOrigin": "bottom_left",
        "setupSideUp": "top"
      })
    );
  }

  #[test]
  fn cam_context_layers_publish_identity_name_role_side_visibility_count_and_provenance() {
    let board = Board::default_board();
    let mut doc = Document::new(board);

    let mut named = layer("layer-1", cam_model::LayerRole::CopperTop);
    named.name = "  Top Copper  ".to_string();
    named.side = cam_model::Side::Bottom;
    named.visible = false;
    named.entities = vec![cam_model::Entity {
      id: "e1".to_string(),
      kind: cam_model::EntityKind::Drill {
        center: cam_geom::Point2::new(1.0, 2.0),
        diameter: cam_units::Length::from_mm(0.8),
      },
      source: cam_model::Provenance::default(),
    }];
    named.source = cam_model::Provenance {
      file: Some("board-F_Cu.gbr".to_string()),
      format: Some("gerber".to_string()),
      date: Some("2026-05-15".to_string()),
      hash: Some("abc123".to_string()),
    };

    // Pre-name document shape: empty name falls back to the stable id.
    let mut legacy = layer("legacy-drill", cam_model::LayerRole::Drill);
    legacy.name = String::new();
    legacy.source = cam_model::Provenance::default();

    doc.layers = vec![named, legacy];

    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(doc),
      path: None,
      extras: BTreeMap::new(),
      data_dir: None,
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));

    let dto = cam_context_impl(&rt).expect("cam context");
    assert_eq!(dto.schema, "cam-context@2");
    assert_eq!(
      dto.layer_names,
      vec!["layer-1".to_string(), "legacy-drill".to_string()]
    );
    let layers = serde_json::to_value(&dto.layers).expect("layers json");
    assert_eq!(
      layers,
      serde_json::json!([
        {
          "id": "layer-1",
          "effectiveName": "Top Copper",
          "role": "copper_top",
          "side": "bottom",
          "color": "#dc5a5a",
          "visible": false,
          "entityCount": 1,
          "authorableOperations": ["drilling"],
          "provenance": {
            "file": "board-F_Cu.gbr",
            "format": "gerber",
            "date": "2026-05-15",
            "hash": "abc123"
          }
        },
        {
          "id": "legacy-drill",
          "effectiveName": "legacy-drill",
          "role": "drill",
          "side": "top",
          "color": "#dc5a5a",
          "visible": true,
          "entityCount": 0,
          "authorableOperations": [],
          "provenance": { "file": null, "format": null, "date": null, "hash": null }
        }
      ])
    );
  }

  /// 129 T3 (S7): the guard's own operation matrix, published per layer so the panel enables an
  /// operation by what the object provides instead of by what it draws. A layer the guard would
  /// refuse the operation over publishes nothing, and the field is present either way: absence would
  /// be indistinguishable from a payload that cannot say.
  #[test]
  fn cam_context_publishes_the_operations_each_layer_can_carry() {
    let mut doc = Document::new(Board::default_board());
    doc.layers = vec![
      layer_with(
        "top",
        cam_model::LayerRole::CopperTop,
        vec![contour_entity("c1", true)],
      ),
      layer_with("drill", cam_model::LayerRole::Drill, vec![hole_entity("h1")]),
      layer_with(
        "keepout",
        cam_model::LayerRole::Keepout,
        vec![contour_entity("c2", true)],
      ),
      // An empty layer provides nothing, and a layer mixing the two kinds provides neither: the
      // guard refuses an operation over an entity of the other kind.
      layer("empty", cam_model::LayerRole::CopperBottom),
      layer_with(
        "mixed",
        cam_model::LayerRole::CopperBottom,
        vec![contour_entity("c3", true), hole_entity("h2")],
      ),
      // 129 T3b (S7): the printed roles are not machining sources, so closed contours are not enough
      // to make them carry an operation; the outline is, because `cutout` follows it to cut the board
      // out.
      layer_with(
        "silk",
        cam_model::LayerRole::Silk,
        vec![contour_entity("c4", true)],
      ),
      layer_with(
        "mask",
        cam_model::LayerRole::Mask,
        vec![contour_entity("c5", true)],
      ),
      layer_with(
        "outline",
        cam_model::LayerRole::Outline,
        vec![contour_entity("c6", true)],
      ),
    ];

    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(doc),
      path: None,
      extras: BTreeMap::new(),
      data_dir: None,
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));

    let dto = cam_context_impl(&rt).expect("cam context");
    let layers = serde_json::to_value(&dto.layers).expect("layers json");
    let published = |index: usize| -> serde_json::Value {
      layers[index]
        .get("authorableOperations")
        .cloned()
        .unwrap_or_else(|| panic!("layer {index} publishes no authorableOperations"))
    };

    assert_eq!(
      published(0),
      serde_json::json!(["isolation", "non_copper_clear", "cutout", "panelize"]),
      "a copper layer of closed contours carries the four operations that cut contours"
    );
    assert_eq!(
      published(1),
      serde_json::json!(["drilling"]),
      "a layer of drill holes carries drilling and nothing else"
    );
    assert_eq!(published(2), serde_json::json!([]), "a keepout layer carries nothing");
    assert_eq!(published(3), serde_json::json!([]), "an empty layer carries nothing");
    assert_eq!(
      published(4),
      serde_json::json!([]),
      "a layer mixing contours and holes carries nothing: the guard refuses either operation over \
       the other kind"
    );
    assert_eq!(
      published(5),
      serde_json::json!([]),
      "a silkscreen layer carries nothing: it is printed, not cut"
    );
    assert_eq!(
      published(6),
      serde_json::json!([]),
      "a solder-mask layer carries nothing: it is printed, not cut"
    );
    assert_eq!(
      published(7),
      serde_json::json!(["isolation", "non_copper_clear", "cutout", "panelize"]),
      "the outline stays a machining source: cutout follows the board edge to cut the board out"
    );
  }

  #[test]
  fn cam_context_layer_with_empty_provenance_publishes_null_fields() {
    let mut doc = Document::new(Board::default_board());
    let mut l = layer("outline", cam_model::LayerRole::Outline);
    l.name = "Board outline".to_string();
    l.source = cam_model::Provenance::default(); // nothing recorded
    doc.layers = vec![l];

    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(doc),
      path: None,
      extras: BTreeMap::new(),
      data_dir: None,
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));

    let dto = cam_context_impl(&rt).expect("cam context");
    let layers = serde_json::to_value(&dto.layers).expect("layers json");
    assert_eq!(
      layers,
      serde_json::json!([
        {
          "id": "outline",
          "effectiveName": "Board outline",
          "role": "outline",
          "side": "top",
          "color": "#dc5a5a",
          "visible": true,
          "entityCount": 0,
          "authorableOperations": [],
          "provenance": { "file": null, "format": null, "date": null, "hash": null }
        }
      ])
    );
  }

  #[test]
  fn cam_context_publishes_the_default_documents_setup_and_stock() {
    let rt = runtime();
    let dto = cam_context_impl(&rt).expect("cam context");
    // A default document's setup is the model's default origin corner and side up: publishing it
    // does not fix a second source of truth nor change the job.
    assert!(dto.layer_names.is_empty());
    assert!(dto.layers.is_empty());
    assert_eq!(dto.setup_origin, OriginCorner::BottomLeft);
    assert_eq!(dto.setup_side_up, cam_model::BoardSideUp::Top);
    // The stock is the open document's board, so the dimensions are the default board's.
    assert_eq!(dto.stock_width_mm, 1219.0);
    assert_eq!(dto.stock_height_mm, 2438.0);
    assert_eq!(dto.stock_thickness_mm, 18.0);
  }

  /// A layer holding an open contour: a line from `(0, 0)` to `(10, 0)`, then a quarter circle of
  /// radius 10 centred at the origin, ending at `(0, 10)`.
  fn quarter_circle_contour() -> cam_geom::Contour {
    let bulge = (std::f64::consts::FRAC_PI_2 / 4.0).tan();
    cam_geom::Contour::new(
      vec![
        cam_geom::Vertex::corner(cam_geom::Point2::new(0.0, 0.0)),
        cam_geom::Vertex::new(cam_geom::Point2::new(10.0, 0.0), bulge),
        cam_geom::Vertex::corner(cam_geom::Point2::new(0.0, 10.0)),
      ],
      false,
    )
    .expect("the bulge is a valid quarter arc")
  }

  fn quarter_circle_arc() -> cam_geom::Arc {
    let bulge = (std::f64::consts::FRAC_PI_2 / 4.0).tan();
    cam_geom::Arc::from_endpoints_bulge(
      cam_geom::Point2::new(10.0, 0.0),
      cam_geom::Point2::new(0.0, 10.0),
      bulge,
    )
    .expect("quarter arc")
  }

  fn contour_entity_of(contour: cam_geom::Contour) -> cam_model::Entity {
    cam_model::Entity {
      id: "contour-1".to_string(),
      kind: cam_model::EntityKind::Contour { contour },
      source: cam_model::Provenance::default(),
    }
  }

  #[test]
  fn board_geometry_reports_schema_units_and_an_empty_document() {
    let dto = super::board_geometry_impl(&Document::new(Board::default_board()));
    assert_eq!(dto.schema, "cam-board-geometry@1");
    assert_eq!(dto.units, "mm");
    assert_eq!(dto.bounds, None);
    assert!(dto.layers.is_empty());
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({
        "schema": "cam-board-geometry@1",
        "units": "mm",
        "bounds": null,
        "layers": []
      })
    );
  }

  #[test]
  fn board_geometry_publishes_camel_case_layer_identity_and_bounds() {
    let mut doc = Document::new(Board::default_board());
    let mut drill_layer = layer("drill", cam_model::LayerRole::Drill);
    drill_layer.name = "Drill".to_string();
    drill_layer.color = "#bebec8".to_string();
    drill_layer.entities = vec![cam_model::Entity {
      id: "h1".to_string(),
      kind: cam_model::EntityKind::Drill {
        center: cam_geom::Point2::new(1.0, 2.0),
        diameter: cam_units::Length::from_mm(1.0),
      },
      source: cam_model::Provenance::default(),
    }];
    doc.layers = vec![drill_layer];

    let dto = super::board_geometry_impl(&doc);
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({
        "schema": "cam-board-geometry@1",
        "units": "mm",
        "bounds": { "minX": 0.5, "minY": 1.5, "maxX": 1.5, "maxY": 2.5 },
        "layers": [
          {
            "id": "drill",
            "name": "Drill",
            "role": "drill",
            "side": "top",
            "visible": true,
            "color": "#bebec8",
            "bounds": { "minX": 0.5, "minY": 1.5, "maxX": 1.5, "maxY": 2.5 },
            "contours": [],
            "drills": [{ "id": "h1", "x": 1.0, "y": 2.0, "diameter": 1.0 }],
            "slots": []
          }
        ]
      })
    );
  }

  #[test]
  fn board_geometry_flattens_arcs_and_reports_every_primitive_per_layer() {
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.name = "  Top Copper  ".to_string();
    copper.color = "#dc5a5a".to_string();
    copper.entities = vec![
      contour_entity_of(quarter_circle_contour()),
      cam_model::Entity {
        id: "h1".to_string(),
        kind: cam_model::EntityKind::Drill {
          center: cam_geom::Point2::new(2.0, 3.0),
          diameter: cam_units::Length::from_mm(1.0),
        },
        source: cam_model::Provenance::default(),
      },
      cam_model::Entity {
        id: "s1".to_string(),
        kind: cam_model::EntityKind::Slot {
          start: cam_geom::Point2::new(5.0, 5.0),
          end: cam_geom::Point2::new(9.0, 5.0),
          width: cam_units::Length::from_mm(2.0),
        },
        source: cam_model::Provenance::default(),
      },
    ];
    // Every layer is published, including one with no entities, so the identity set matches
    // `cam_context` one to one.
    let mut empty = layer("silkscreen", cam_model::LayerRole::Silk);
    empty.name = "Silkscreen".to_string();
    empty.side = cam_model::Side::Bottom;
    empty.visible = false;
    doc.layers = vec![copper, empty];

    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(doc.clone()),
      path: None,
      extras: BTreeMap::new(),
      data_dir: None,
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));
    let context = cam_context_impl(&rt).expect("cam context");
    let dto = super::board_geometry_impl(&doc);

    assert_eq!(dto.schema, "cam-board-geometry@1");
    assert_eq!(dto.units, "mm");
    assert_eq!(
      dto.layers.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(),
      context.layer_names.iter().map(String::as_str).collect::<Vec<_>>()
    );

    let copper = &dto.layers[0];
    assert_eq!(copper.name, "Top Copper");
    assert_eq!(copper.role, cam_model::LayerRole::CopperTop);
    assert_eq!(copper.side, cam_model::Side::Top);
    assert!(copper.visible);
    assert_eq!(copper.color, "#dc5a5a");

    assert_eq!(copper.contours.len(), 1);
    let contour = &copper.contours[0];
    assert!(!contour.closed);
    // 1 contour start + 1 line end + 18 arc samples (the pinned count for radius 10 mm at the
    // arc's 0.01 mm chord tolerance).
    assert_eq!(contour.points.len(), 20 * 2);
    let point = |index: usize| (contour.points[2 * index], contour.points[2 * index + 1]);
    assert_eq!(point(0), (0.0, 0.0));
    assert_eq!(point(1), (10.0, 0.0));
    // The last sample is the arc's own end point, not an approximation of it.
    let arc_end = quarter_circle_arc().end_point();
    assert_eq!(point(19), (arc_end.x, arc_end.y));
    for index in 2..20 {
      let (x, y) = point(index);
      let radius = (x * x + y * y).sqrt();
      assert!((radius - 10.0).abs() < 1.0e-9, "sample {index} off the arc");
    }

    assert_eq!(copper.drills.len(), 1);
    assert_eq!(
      (copper.drills[0].x, copper.drills[0].y, copper.drills[0].diameter),
      (2.0, 3.0, 1.0)
    );
    assert_eq!(copper.slots.len(), 1);
    assert_eq!(
      (
        copper.slots[0].x1,
        copper.slots[0].y1,
        copper.slots[0].x2,
        copper.slots[0].y2,
        copper.slots[0].width
      ),
      (5.0, 5.0, 9.0, 5.0, 2.0)
    );
    // The contour spans 0..10 in both axes (the arc's computed end is within a rounding step of
    // y = 10), the drill adds 2.5..3.5 and the slot 4..10 x 4..6.
    let bounds = copper.bounds.as_ref().expect("copper bounds");
    for (actual, expected) in [
      (bounds.min_x, 0.0),
      (bounds.min_y, 0.0),
      (bounds.max_x, 10.0),
      (bounds.max_y, 10.0),
    ] {
      assert!((actual - expected).abs() < 1.0e-9, "{actual} != {expected}");
    }

    let empty = &dto.layers[1];
    assert_eq!(empty.id, "silkscreen");
    assert_eq!(empty.name, "Silkscreen");
    assert_eq!(empty.role, cam_model::LayerRole::Silk);
    assert_eq!(empty.side, cam_model::Side::Bottom);
    assert!(!empty.visible);
    assert!(empty.contours.is_empty());
    assert!(empty.drills.is_empty());
    assert!(empty.slots.is_empty());
    assert_eq!(empty.bounds, None);

    // The global bounds are the union of every layer that has geometry.
    assert_eq!(dto.bounds, copper.bounds);
  }

  #[test]
  fn board_geometry_unions_layer_bounds_into_one_global_box() {
    let mut doc = Document::new(Board::default_board());
    let mut holes = layer("holes", cam_model::LayerRole::Drill);
    holes.entities = vec![cam_model::Entity {
      id: "h1".to_string(),
      kind: cam_model::EntityKind::Drill {
        center: cam_geom::Point2::new(0.0, 0.0),
        diameter: cam_units::Length::from_mm(2.0),
      },
      source: cam_model::Provenance::default(),
    }];
    let mut slots = layer("slots", cam_model::LayerRole::Drill);
    slots.entities = vec![cam_model::Entity {
      id: "s1".to_string(),
      kind: cam_model::EntityKind::Slot {
        start: cam_geom::Point2::new(10.0, 10.0),
        end: cam_geom::Point2::new(20.0, 10.0),
        width: cam_units::Length::from_mm(4.0),
      },
      source: cam_model::Provenance::default(),
    }];
    doc.layers = vec![holes, slots];

    let dto = super::board_geometry_impl(&doc);
    assert_eq!(
      dto.layers[0].bounds,
      Some(super::board_geometry::BoundsDto {
        min_x: -1.0,
        min_y: -1.0,
        max_x: 1.0,
        max_y: 1.0,
      })
    );
    assert_eq!(
      dto.layers[1].bounds,
      Some(super::board_geometry::BoundsDto {
        min_x: 8.0,
        min_y: 8.0,
        max_x: 22.0,
        max_y: 12.0,
      })
    );
    assert_eq!(
      dto.bounds,
      Some(super::board_geometry::BoundsDto {
        min_x: -1.0,
        min_y: -1.0,
        max_x: 22.0,
        max_y: 12.0,
      })
    );
  }

  #[test]
  fn board_geometry_arc_flattening_is_deterministic_and_pinned() {
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.entities = vec![contour_entity_of(quarter_circle_contour())];
    doc.layers = vec![copper];

    // Same document, same output: the arc is flattened by a fixed rule, not by whatever the
    // running platform's trig happens to return at a different sample count.
    let first = super::board_geometry_impl(&doc);
    let second = super::board_geometry_impl(&doc);
    assert_eq!(first.layers[0].contours, second.layers[0].contours);
    assert_eq!(first.layers[0].contours[0].points.len(), 20 * 2);
  }

  #[test]
  fn board_geometry_is_registered_and_answers_over_ipc() {
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.entities = vec![contour_entity_of(quarter_circle_contour())];
    doc.layers = vec![copper];
    let app = toolpath_app(runtime_with(doc));
    let webview = mock_webview(&app);

    let answer = invoke(&webview, "board_geometry", serde_json::json!({}))
      .expect("the registered command answers");
    assert_eq!(answer["schema"], serde_json::json!("cam-board-geometry@1"));
    assert_eq!(answer["units"], serde_json::json!("mm"));
    assert_eq!(answer["layers"][0]["id"], serde_json::json!("top-copper"));
    assert_eq!(answer["layers"][0]["contours"][0]["closed"], serde_json::json!(false));
  }

  // 147 T2 (S5): the shell's per-entity diagnostics answer the same
  // `cam_geom::validate::inspect` `cam-cli check` prints, so the numbers the panel shows are the
  // ones the CLI writes for the same document — same gap in millimetres, same intersection
  // coordinate and segment pair, same degenerate indices — by construction, never by a second
  // implementation of the rules.

  /// The crossing bow-tie the cam-cli check tests use: four sides that meet again at the centre,
  /// so `check` prints `E1 self-intersection at 5.000, 5.000 (segments 0, 2)`.
  fn figure_eight_contour() -> cam_geom::Contour {
    cam_geom::Contour::from_points(
      &[
        cam_geom::Point2::new(0.0, 0.0),
        cam_geom::Point2::new(10.0, 10.0),
        cam_geom::Point2::new(10.0, 0.0),
        cam_geom::Point2::new(0.0, 10.0),
      ],
      true,
    )
    .expect("figure eight")
  }

  fn entity_with_id(id: &str, contour: cam_geom::Contour) -> cam_model::Entity {
    cam_model::Entity {
      id: id.to_string(),
      kind: cam_model::EntityKind::Contour { contour },
      source: cam_model::Provenance::default(),
    }
  }

  fn entity_check_request(layer_id: &str, entity_id: &str) -> EntityCheckRequestDto {
    EntityCheckRequestDto {
      layer_id: layer_id.to_string(),
      entity_id: entity_id.to_string(),
    }
  }

  #[test]
  fn entity_check_reports_the_intersection_cam_cli_check_prints() {
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.entities = vec![entity_with_id("E1", figure_eight_contour())];
    doc.layers = vec![copper];
    let rt = runtime_with(doc);

    let answer =
      serde_json::to_value(entity_check_impl(&rt, entity_check_request("top-copper", "E1"))
        .expect("entity_check answers"))
      .expect("serialise");
    assert_eq!(answer["schema"], serde_json::json!("cam-entity-check@1"));
    // The contour is closed, so there is no gap; the panel's numbers are the ones `check` prints
    // at three decimals for this exact contour.
    assert_eq!(answer["openGapMm"], serde_json::json!(null));
    assert_eq!(
      answer["intersections"],
      serde_json::json!([{ "x": 5.0, "y": 5.0, "first": 0, "second": 2 }])
    );
    assert_eq!(answer["degenerateSegments"], serde_json::json!([]));
  }

  #[test]
  fn entity_check_reports_an_open_gap_in_the_millimetres_cam_cli_prints() {
    // The open contour the cam-cli check test uses, whose gap `check` prints as
    // `E1 open: gap 10.7703 mm` at four decimals.
    let open = cam_geom::Contour::from_points(
      &[
        cam_geom::Point2::new(0.0, 0.0),
        cam_geom::Point2::new(10.0, 0.0),
        cam_geom::Point2::new(10.0, 4.0),
      ],
      false,
    )
    .expect("open contour");
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.entities = vec![entity_with_id("E1", open)];
    doc.layers = vec![copper];
    let rt = runtime_with(doc);

    let answer = entity_check_impl(&rt, entity_check_request("top-copper", "E1"))
      .expect("entity_check answers");
    let gap = answer.open_gap_mm.expect("the contour is open");
    // The panel formats the same f64 `check` prints, to the same four decimals.
    assert_eq!(format!("{gap:.4}"), "10.7703");
    assert!(answer.intersections.is_empty());
    assert!(answer.degenerate_segments.is_empty());
  }

  #[test]
  fn entity_check_answers_no_issues_for_a_valid_contour() {
    let rectangle = cam_geom::Contour::from_points(
      &[
        cam_geom::Point2::new(0.0, 0.0),
        cam_geom::Point2::new(10.0, 0.0),
        cam_geom::Point2::new(10.0, 5.0),
        cam_geom::Point2::new(0.0, 5.0),
      ],
      true,
    )
    .expect("a valid rectangle");
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.entities = vec![entity_with_id("E1", rectangle)];
    doc.layers = vec![copper];
    let rt = runtime_with(doc);

    let answer = entity_check_impl(&rt, entity_check_request("top-copper", "E1"))
      .expect("entity_check answers");
    assert_eq!(answer.open_gap_mm, None);
    assert!(answer.intersections.is_empty());
    assert!(answer.degenerate_segments.is_empty());
  }

  #[test]
  fn entity_check_refuses_an_unknown_layer_and_an_unknown_entity_by_name() {
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.entities = vec![entity_with_id("E1", figure_eight_contour())];
    doc.layers = vec![copper];
    let rt = runtime_with(doc);

    let unknown_layer =
      entity_check_impl(&rt, entity_check_request("bottom-copper", "E1"))
        .expect_err("an unknown layer is refused");
    assert_eq!(unknown_layer.code, "entity_check_unknown_layer");
    assert_eq!(
      unknown_layer.message,
      "layer \"bottom-copper\" is not in the document"
    );

    let unknown_entity =
      entity_check_impl(&rt, entity_check_request("top-copper", "E9"))
        .expect_err("an unknown entity is refused");
    assert_eq!(unknown_entity.code, "entity_check_unknown_entity");
    assert_eq!(
      unknown_entity.message,
      "entity \"E9\" is not in the layer"
    );
  }

  #[test]
  fn entity_check_says_when_the_entity_has_no_contour_to_inspect() {
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.entities = vec![cam_model::Entity {
      id: "E1".to_string(),
      kind: cam_model::EntityKind::Drill {
        center: cam_geom::Point2::new(0.0, 0.0),
        diameter: cam_units::Length::from_mm(2.0),
      },
      source: cam_model::Provenance::default(),
    }];
    doc.layers = vec![copper];
    let rt = runtime_with(doc);

    let refusal = entity_check_impl(&rt, entity_check_request("top-copper", "E1"))
      .expect_err("a drill has no contour");
    assert_eq!(refusal.code, "entity_check_not_a_contour");
    assert_eq!(
      refusal.message,
      "entity \"E1\" has no contour to inspect"
    );
  }

  #[test]
  fn entity_check_is_registered_and_answers_over_ipc() {
    let mut doc = Document::new(Board::default_board());
    let mut copper = layer("top-copper", cam_model::LayerRole::CopperTop);
    copper.entities = vec![entity_with_id("E1", figure_eight_contour())];
    doc.layers = vec![copper];
    let app = toolpath_app(runtime_with(doc));
    let webview = mock_webview(&app);

    let answer = invoke(
      &webview,
      "entity_check",
      request_body(serde_json::json!({
        "layerId": "top-copper",
        "entityId": "E1"
      })),
    )
    .expect("the registered command answers");
    assert_eq!(answer["schema"], serde_json::json!("cam-entity-check@1"));
    assert_eq!(
      answer["intersections"][0]["second"],
      serde_json::json!(2)
    );
  }

  fn toolpath(
    id: &str,
    name: &str,
    tool_id: Option<&str>,
    tool_number: u32,
    operation: cam_model::Operation,
  ) -> cam_model::Toolpath {
    cam_model::Toolpath {
      id: id.to_string(),
      name: name.to_string(),
      entity_ids: Vec::new(),
      tool_id: tool_id.map(str::to_string),
      tool_number,
      operation,
    }
  }

  fn isolation(cut_depth_mm: f64) -> cam_model::Operation {
    cam_model::Operation::Isolation(cam_model::IsolationParams {
      passes: 1,
      overlap: 0.5,
      direction: cam_model::MillingDirection::Climb,
      kind: cam_model::IsolationKind::Full,
      cut_depth: cam_units::Length::from_mm(cut_depth_mm),
      pass_depth: Length::ZERO,
      target_width: None,
      keep_pours: false,
    })
  }

  fn drilling(cut_depth_mm: f64) -> cam_model::Operation {
    cam_model::Operation::Drilling(cam_model::DrillingParams {
      cut_depth: cam_units::Length::from_mm(cut_depth_mm),
      peck_depth: cam_units::Length::from_mm(0.0),
      dwell: 0.0,
      slot_mode: cam_model::SlotMode::Drill,
    })
  }

  fn panelize() -> cam_model::Operation {
    cam_model::Operation::Panelize(cam_model::PanelizeParams {
      rows: 2,
      columns: 2,
      spacing_x: cam_units::Length::from_mm(5.0),
      spacing_y: cam_units::Length::from_mm(5.0),
      constrain_x: None,
      constrain_y: None,
    })
  }

  #[test]
  fn cam_operations_reports_document_toolpaths_with_their_detail() {
    let mut doc = Document::new(Board::default_board());
    doc.toolpaths = vec![
      toolpath(
        "tp-isolation",
        "Isolation top",
        Some("flat-0.8"),
        1,
        isolation(1.8),
      ),
      toolpath("tp-drill", "Drill 0.8 / 1.0", None, 2, drilling(1.6)),
      toolpath("tp-panel", "Panel 2x2", None, 3, panelize()),
    ];
    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(doc),
      path: None,
      extras: BTreeMap::new(),
      data_dir: None,
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));

    let dto = cam_operations_impl(&rt).expect("cam operations");
    assert_eq!(dto.schema, "cam-operations@2");
    assert_eq!(dto.operations.len(), 3);

    let first = &dto.operations[0];
    assert_eq!(first.id, "tp-isolation");
    assert_eq!(first.index, 1);
    assert_eq!(first.name, "Isolation top");
    assert_eq!(first.operation_type, "isolation");
    assert_eq!(first.tool, "flat-0.8");
    assert_eq!(first.z_cut_mm, Some(1.8));
    // The document model carries no feed, spindle, hit count or time estimate on a toolpath, so
    // those are published as absent instead of being invented from sample values.
    assert_eq!(first.plunge_feed_mm_per_min, None);
    assert_eq!(first.spindle_rpm, None);
    assert_eq!(first.hits, None);
    assert_eq!(first.duration_s, None);

    let second = &dto.operations[1];
    assert_eq!(second.id, "tp-drill");
    assert_eq!(second.index, 2);
    assert_eq!(second.name, "Drill 0.8 / 1.0");
    assert_eq!(second.operation_type, "drilling");
    // Without a `tool_id`, the tool is the number the model also carries.
    assert_eq!(second.tool, "T2");
    assert_eq!(second.z_cut_mm, Some(1.6));

    let third = &dto.operations[2];
    assert_eq!(third.index, 3);
    assert_eq!(third.operation_type, "panelize");
    // A panelize operation carries no cut depth in the model: absent, not zero.
    assert_eq!(third.z_cut_mm, None);

    // The payload as the frontend receives it: every key it reads, in serde's casing. One toolpath
    // carries exactly one tool, so there is one `tool` key and no plural duplicate of it; the
    // operation type is the model's own tag and the enums it carries are pinned by their encoding.
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({
        "schema": "cam-operations@2",
        "operations": [
          {
            "id": "tp-isolation",
            "index": 1,
            "name": "Isolation top",
            "operationType": "isolation",
            "tool": "flat-0.8",
            "zCutMm": 1.8,
            "operation": serde_json::to_value(isolation(1.8)).expect("json"),
            "plungeFeedMmPerMin": null,
            "spindleRpm": null,
            "hits": null,
            "durationS": null
          },
          {
            "id": "tp-drill",
            "index": 2,
            "name": "Drill 0.8 / 1.0",
            "operationType": "drilling",
            "tool": "T2",
            "zCutMm": 1.6,
            "operation": serde_json::to_value(drilling(1.6)).expect("json"),
            "plungeFeedMmPerMin": null,
            "spindleRpm": null,
            "hits": null,
            "durationS": null
          },
          {
            "id": "tp-panel",
            "index": 3,
            "name": "Panel 2x2",
            "operationType": "panelize",
            "tool": "T3",
            "zCutMm": null,
            "operation": serde_json::to_value(panelize()).expect("json"),
            "plungeFeedMmPerMin": null,
            "spindleRpm": null,
            "hits": null,
            "durationS": null
          }
        ]
      })
    );
  }

  #[test]
  fn cam_operations_of_an_empty_document_is_an_empty_list() {
    let rt = runtime();
    let dto = cam_operations_impl(&rt).expect("cam operations");
    assert_eq!(dto.schema, "cam-operations@2");
    assert!(dto.operations.is_empty());
  }

  #[test]
  fn cam_operations_publishes_the_operation_object_toolpath_set_operation_accepts() {
    let rt = runtime_with(authoring_document());
    add_from_payload(&rt, add_payload(isolation_json(), &["E1"])).expect("the toolpath is added");

    // The published object is the model's own representation, not a summary: reading it back as
    // the command's argument must reproduce exactly the operation the document stores.
    let published = operations_json(cam_operations_impl(&rt))["operations"][0]["operation"].clone();
    assert_eq!(published, isolation_json());

    let operation: cam_model::Operation = serde_json::from_value(published.clone())
      .expect("the published operation is the shape toolpath_set_operation accepts");
    let answered = operations_json(toolpath_set_operation_impl(&rt, "TP1".to_owned(), operation));
    assert_eq!(
      answered["operations"][0]["operation"], published,
      "an unedited read payload sent back changes nothing"
    );

    // The point of publishing it: the page edits one of the operation's own parameters and sends
    // the whole object back, and the document records the edited value.
    let mut edited = published;
    edited["passes"] = serde_json::json!(3);
    let operation: cam_model::Operation =
      serde_json::from_value(edited).expect("the edited operation still deserializes");
    let answered = operations_json(toolpath_set_operation_impl(&rt, "TP1".to_owned(), operation));
    assert_eq!(answered["operations"][0]["operation"]["passes"], serde_json::json!(3));
    let state = rt.0.lock().expect("state");
    assert_eq!(
      serde_json::to_value(&state.app.document().toolpaths[0].operation).expect("json")["passes"],
      serde_json::json!(3)
    );
  }

  #[test]
  fn operation_type_without_a_kind_tag_is_a_structured_error() {
    // A model operation always serializes a `kind`, so this payload is what a broken model would
    // produce. Driving the value-level helper with it reaches the branch a valid `Operation`
    // cannot, which is the only way to prove the failure contract: no valid input can. Nothing in
    // production changes to make it testable.
    let payload = serde_json::json!({ "passes": 2, "overlap": 0.5, "keep_pours": false });
    let err = operation_type_from_value(&payload)
      .expect_err("an operation payload without a kind tag is an error, not an empty type");

    // The failure as the frontend receives it: the stable code and its message, never an empty
    // `operationType` string.
    assert_eq!(err.code, "operation_type_missing");
    assert_eq!(
      serde_json::to_value(&err).expect("json"),
      serde_json::json!({
        "code": "operation_type_missing",
        "message": "model operation serialized without a kind tag"
      })
    );

    // The same helper still reads a real operation's own tag, so the branch above is not dead code.
    assert_eq!(operation_type(&isolation(1.8)).expect("type"), "isolation");
    assert_eq!(operation_type(&panelize()).expect("type"), "panelize");
  }

  #[test]
  fn cam_output_reports_simulation_and_export_state_without_running_them() {
    let rt = runtime();
    let dto = cam_output_impl(&rt).expect("cam output");
    // The simulation is computable in this build (it sweeps the same stream the program emits) but
    // no document is open here, so it has not run; the export/post step still has no producer.
    assert_eq!(dto.schema, "cam-output@1");
    assert_eq!(dto.post_processor, None);
    assert_eq!(dto.simulation, CamStepStateDto::NotRunYet);
    assert_eq!(dto.export, CamStepStateDto::NotAvailableInBuild);

    // The three answers are three values a frontend can tell apart: this build cannot compute the
    // step, this build can but has not run it, and a run has an outcome.
    assert_eq!(
      serde_json::to_value(CamStepStateDto::NotAvailableInBuild).expect("json"),
      serde_json::json!({ "state": "notAvailableInBuild" })
    );
    assert_eq!(
      serde_json::to_value(CamStepStateDto::NotRunYet).expect("json"),
      serde_json::json!({ "state": "notRunYet" })
    );
    assert_eq!(
      serde_json::to_value(CamStepStateDto::Ran {
        summary: "gouged 0.0 mm3, uncut 0.0 mm3".to_string(),
      })
      .expect("json"),
      serde_json::json!({ "state": "ran", "summary": "gouged 0.0 mm3, uncut 0.0 mm3" })
    );

    // Every field of the payload, as the frontend receives it.
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({
        "schema": "cam-output@1",
        "postProcessor": null,
        "simulation": { "state": "notRunYet" },
        "export": { "state": "notAvailableInBuild" }
      })
    );

    // A post reference the document holds is published as the reference it is, not as a run.
    let mut doc = Document::new(Board::default_board());
    doc.postp = Some("grbl.h".to_string());
    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(doc),
      path: None,
      extras: BTreeMap::new(),
      data_dir: None,
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));
    let dto = cam_output_impl(&rt).expect("cam output");
    assert_eq!(dto.post_processor.as_deref(), Some("grbl.h"));
    assert_eq!(dto.simulation, CamStepStateDto::NotRunYet);
    assert_eq!(dto.export, CamStepStateDto::NotAvailableInBuild);
  }

  /// S2 · G-DOC-11: once a document is open, the simulation runs and `cam_output` reports it as a
  /// result, not as a missing build capability. The fixture import is the document the criterion
  /// names; its stock alone already meshes to more than zero triangles.
  #[test]
  fn cam_output_reports_the_simulated_surface_of_an_open_document() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    assert!(
      corpus.is_dir(),
      "fixtures/corpus is part of the repository: {} is missing",
      corpus.display()
    );
    let rt = runtime();
    open_board_sources_impl(&rt, corpus.to_string_lossy().into_owned(), true)
      .expect("import board sources");

    let dto = cam_output_impl(&rt).expect("cam output");
    let CamStepStateDto::Ran { summary } = &dto.simulation else {
      panic!(
        "an open document is simulated, not left unrun: {:?}",
        dto.simulation
      );
    };
    let count: usize = summary
      .split_whitespace()
      .next()
      .and_then(|count| count.parse().ok())
      .unwrap_or_else(|| panic!("the summary names a triangle count: {summary}"));
    assert!(count > 0, "the open document's surface has triangles: {summary}");
    assert_eq!(dto.export, CamStepStateDto::NotAvailableInBuild);
  }

  /// S2 · G-DOC-11: the host publishes the simulated surface of the open document as a mesh of
  /// projected vertices and triangles. The fixture import is the document; its stock is meshed at
  /// the 3D preview's stride, every triangle indexes a projected vertex, and the count is the mesh's.
  #[test]
  fn the_simulation_command_projects_the_open_document_surface() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    let rt = runtime();
    open_board_sources_impl(&rt, corpus.to_string_lossy().into_owned(), true)
      .expect("import board sources");

    let dto = simulation::simulate_open_document(&rt).expect("the simulation runs");
    assert_eq!(dto.schema, "cam-simulation@1");
    assert!(!dto.triangles.is_empty(), "the surface has triangles");
    assert_eq!(dto.triangle_count, dto.triangles.len());
    for triangle in &dto.triangles {
      for index in triangle {
        assert!(*index < dto.vertices.len(), "triangle index {index} is in range");
      }
    }
    for vertex in &dto.vertices {
      assert!(vertex.x.is_finite() && vertex.y.is_finite() && vertex.depth.is_finite());
    }
    assert!(dto.stream_time_s >= 0.0);
  }

  /// The command needs a document: with none open it refuses by name instead of meshing the
  /// default stock, and `cam_output` reports that as `NotRunYet` rather than a run.
  #[test]
  fn the_simulation_command_refuses_without_a_document() {
    let rt = runtime();
    let refusal = simulation::simulate_open_document(&rt).expect_err("no document to simulate");
    assert_eq!(refusal.code, "no_document");
  }

  /// The command must not hold the global runtime mutex through the sweep, meshing and projection:
  /// a probe at that point can take the lock, so another state-dependent command can run while the
  /// 3D preview is being computed.
  #[test]
  fn the_simulation_does_not_hold_the_runtime_lock_while_it_simulates() {
    let mut doc = Document::new(Board {
      width: Length::from_mm(20.0),
      height: Length::from_mm(20.0),
      thickness: Length::from_mm(1.6),
      origin: OriginCorner::BottomLeft,
      side_up: cam_model::BoardSideUp::Top,
    });
    doc
      .layers
      .push(layer_with("top", cam_model::LayerRole::CopperTop, vec![]));
    let rt = runtime_with(doc);

    let dto = simulation::simulate_open_document_probed(&rt, || {
      assert!(
        rt.0.try_lock().is_ok(),
        "the runtime lock is free while the simulation runs"
      );
    })
    .expect("the document simulates");
    assert!(!dto.triangles.is_empty());
  }

  #[test]
  fn new_document_replaces_state_and_clears_path() {
    let rt = runtime();
    {
      let mut state = rt.0.lock().expect("lock");
      state.path = Some(PathBuf::from("/tmp/old.cmc"));
    }
    // No request: the new document is the domain's default board, as the model defines it.
    let dto = new_document_impl(&rt, true).expect("new document");
    let default_board = Board::default_board();
    assert_eq!(dto.board_width_mm, default_board.width.mm());
    assert_eq!(dto.board_height_mm, default_board.height.mm());
    assert_eq!(dto.board_thickness_mm, default_board.thickness.mm());
    assert_eq!(dto.path, None);
    assert!(!dto.dirty);
  }

  // 145 T5 (S14): the discard barrier lives at the command boundary. `new_document`,
  // `open_document` and `open_board_sources` replace the open document, so each one first asks
  // whether the request confirmed the discard: while the document is dirty and `confirmed` is
  // false, the command refuses with its own code and writes nothing — document, path, extras and
  // history stay exactly as they were. The page asks the operator; only an explicit confirmation
  // reaches the command again, and then the command behaves exactly as it did before.

  /// A runtime whose open document carries unsaved changes: the barrier's subject. The path is set
  /// too, because the refusal must protect it along with everything else the document cycle owns.
  fn dirty_runtime() -> AppRuntime {
    let rt = runtime();
    {
      let mut state = rt.0.lock().expect("state");
      state.path = Some(PathBuf::from("/tmp/open.cmc"));
      // One undoable change is what an edit leaves behind: dirty, with the previous document in
      // history. The replacement is a copy of what is open, so the content itself is unchanged and
      // an assertion on it reads as "the barrier wrote nothing".
      let previous = state.app.document().clone();
      state.app.replace_document_undoable(previous);
    }
    rt
  }

  /// The observable state the barrier must leave untouched.
  fn barrier_state(rt: &AppRuntime) -> (serde_json::Value, bool, Option<PathBuf>, usize) {
    let state = rt.0.lock().expect("state");
    (
      state.app.document_json(),
      state.app.is_dirty(),
      state.path.clone(),
      state.app.history_depth(),
    )
  }

  #[test]
  fn new_document_with_unsaved_changes_refuses_and_writes_nothing() {
    let rt = dirty_runtime();
    let before = barrier_state(&rt);

    let refusal = new_document_impl(&rt, false).expect_err("the discard is not confirmed");
    assert_eq!(refusal.code, "document_unsaved");

    let after = barrier_state(&rt);
    assert_eq!(after, before, "an unconfirmed new document changes nothing");
  }

  #[test]
  fn a_confirmed_new_document_replaces_the_dirty_one() {
    let rt = dirty_runtime();

    let dto = new_document_impl(&rt, true).expect("the discard was confirmed");
    assert!(!dto.dirty, "the replacement starts clean");
    assert_eq!(dto.path, None);
    let state = rt.0.lock().expect("state");
    assert_eq!(state.app.history_depth(), 0, "a replacement clears the history");
  }

  #[test]
  fn open_document_with_unsaved_changes_refuses_and_writes_nothing() {
    let directory = archive_dir("open-refused");
    let path = directory.join("other.cmc");
    write_archive_with_entry(&path, "assets/other.png", b"other bytes");

    let rt = dirty_runtime();
    let before = barrier_state(&rt);

    let refusal = open_document_impl(&rt, path.to_string_lossy().into_owned(), false)
      .expect_err("the discard is not confirmed");
    assert_eq!(refusal.code, "document_unsaved");

    let after = barrier_state(&rt);
    assert_eq!(after, before, "an unconfirmed open changes nothing");
    let state = rt.0.lock().expect("state");
    assert!(state.recents.is_empty(), "the refused file is not a recent");

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn a_confirmed_open_document_replaces_the_dirty_one() {
    let directory = archive_dir("open-confirmed");
    let path = directory.join("other.cmc");
    write_archive_with_entry(&path, "assets/other.png", b"other bytes");

    let rt = dirty_runtime();
    let opened = open_document_impl(&rt, path.to_string_lossy().into_owned(), true)
      .expect("the discard was confirmed");
    assert_eq!(opened.path.as_deref(), path.to_str());
    assert!(!opened.dirty);
    let state = rt.0.lock().expect("state");
    assert_eq!(
      state.extras.get("assets/other.png").map(Vec::as_slice),
      Some(b"other bytes".as_slice()),
      "the confirmed open carries the entries like any other"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn open_board_sources_with_unsaved_changes_refuses_and_writes_nothing() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
      .join("../fixtures/gerber/pour-with-clears.gbr");
    assert!(fixture.is_file(), "gerber fixture missing");

    let rt = dirty_runtime();
    let before = barrier_state(&rt);

    let refusal = open_board_sources_impl(&rt, fixture.to_string_lossy().into_owned(), false)
      .expect_err("the discard is not confirmed");
    assert_eq!(refusal.code, "document_unsaved");

    let after = barrier_state(&rt);
    assert_eq!(after, before, "an unconfirmed import changes nothing");
  }

  #[test]
  fn the_discard_barrier_answers_over_ipc() {
    let app = toolpath_app(dirty_runtime());
    let webview = mock_webview(&app);

    let refusal = invoke(&webview, "new_document", serde_json::json!({ "confirmed": false }))
      .expect_err("a dirty document refuses an unconfirmed new document");
    assert_eq!(refusal["code"], "document_unsaved");
  }

  // The confirmation argument is optional on the wire: a caller that omits it keeps working, and
  // on a dirty document absence is simply not a confirmation — the barrier still answers.
  #[test]
  fn a_new_document_without_a_confirmation_argument_answers_or_refuses_over_ipc() {
    let webview = mock_webview(&toolpath_app(runtime()));
    let fresh = invoke(&webview, "new_document", serde_json::json!({}))
      .expect("a caller that omits the confirmation still gets a new document");
    assert_eq!(fresh["dirty"], false);
    assert_eq!(fresh["path"], serde_json::Value::Null);

    let webview = mock_webview(&toolpath_app(dirty_runtime()));
    let refusal = invoke(&webview, "new_document", serde_json::json!({}))
      .expect_err("absent is not a confirmation");
    assert_eq!(refusal["code"], "document_unsaved");
  }

  // 145 T5 (S14): autosave is one command that reuses the one save path. It writes only when
  // autosave is on, the document is dirty and it names a file; otherwise it answers the unchanged
  // status, so the page can claim an autosave only from a dirty flag that actually went false.

  #[test]
  fn autosave_document_saves_a_dirty_pathed_document_when_the_flag_is_on() {
    let directory = archive_dir("autosave");
    let path = directory.join("project.cmc");
    write_archive_with_entry(&path, "assets/logo.png", b"bytes");

    let rt = runtime();
    open_document_impl(&rt, path.to_string_lossy().into_owned(), true).expect("open");
    {
      let mut state = rt.0.lock().expect("state");
      state.settings.autosave = Some(true);
      let mut edited = state.app.document().clone();
      edited.board.width = cam_units::Length::from_mm(321.0);
      state.app.replace_document_undoable(edited);
    }

    let status = autosave_document_impl(&rt).expect("the tick saves");
    assert!(!status.dirty, "a written tick clears the dirty flag");
    assert_eq!(status.path.as_deref(), path.to_str());

    let saved = cam_store::document::DocumentFile::load(&path).expect("the archive loads");
    assert_eq!(saved.document.board.width, cam_units::Length::from_mm(321.0));
    assert_eq!(
      saved.extras.get("assets/logo.png").map(Vec::as_slice),
      Some(b"bytes".as_slice()),
      "the autosave goes through the same archive writer, entries included"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn autosave_document_writes_nothing_without_the_flag_or_the_path_or_changes() {
    let directory = archive_dir("autosave-off");
    let path = directory.join("project.cmc");
    write_archive_with_entry(&path, "assets/logo.png", b"bytes");

    // (a) Autosave off: a dirty document with a path stays dirty and the file is untouched.
    let rt = runtime();
    open_document_impl(&rt, path.to_string_lossy().into_owned(), true).expect("open");
    {
      let mut state = rt.0.lock().expect("state");
      let previous = state.app.document().clone();
      state.app.replace_document_undoable(previous);
    }
    let status = autosave_document_impl(&rt).expect("the tick answers anyway");
    assert!(status.dirty, "no flag, no write");
    {
      let state = rt.0.lock().expect("state");
      assert!(state.app.is_dirty());
    }

    // (b) Autosave on but the document is clean: still no write.
    {
      let mut state = rt.0.lock().expect("state");
      state.settings.autosave = Some(true);
      state.app.mark_saved();
    }
    let status = autosave_document_impl(&rt).expect("the tick answers anyway");
    assert!(!status.dirty);

    // (c) Autosave on, dirty, but no path: there is no file to write into, so nothing is written.
    let bare = dirty_runtime();
    {
      let mut state = bare.0.lock().expect("state");
      state.path = None;
      state.settings.autosave = Some(true);
    }
    let status = autosave_document_impl(&bare).expect("the tick answers anyway");
    assert!(status.dirty, "no path, no write");
    assert!(status.path.is_none());

    // The file the first two cases could have rewritten is exactly as the archive writer left it.
    let saved = cam_store::document::DocumentFile::load(&path).expect("the archive loads");
    assert_eq!(
      saved.extras.get("assets/logo.png").map(Vec::as_slice),
      Some(b"bytes".as_slice())
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn save_and_open_round_trip_document() {
    let path = temp_path("roundtrip");
    let _ = fs::remove_file(&path);

    let rt = runtime();
    {
      // Give the document a stock of its own so the round trip has something distinct to carry.
      let mut board = Board::default_board();
      board.width = cam_units::Length::from_mm(321.0);
      board.height = cam_units::Length::from_mm(654.0);
      board.thickness = cam_units::Length::from_mm(5.0);
      let mut state = rt.0.lock().expect("lock");
      state.app.replace_document(Document::new(board));
    }

    let saved = save_document_impl(&rt, Some(path.to_string_lossy().into_owned())).expect("save");
    assert_eq!(saved.path.as_deref(), path.to_str());
    assert!(!saved.dirty);

    let reopened_rt = runtime();
    let opened =
      open_document_impl(&reopened_rt, path.to_string_lossy().into_owned(), true).expect("open");
    assert_eq!(opened.board_width_mm, 321.0);
    assert_eq!(opened.board_height_mm, 654.0);
    assert_eq!(opened.board_thickness_mm, 5.0);
    assert!(!opened.dirty);

    let _ = fs::remove_file(&path);
  }

  #[test]
  fn save_without_path_returns_structured_error() {
    let rt = runtime();
    let err = save_document_impl(&rt, None).expect_err("missing path");
    assert_eq!(err.code, "document_path_missing");
  }

  /// A directory of this test's own for the archives it writes, removed by the test that made it.
  fn archive_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
      "camcraft-tauri-extras-{name}-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
  }

  /// The .cmc a newer build would produce: a valid document archive plus one entry this build does
  /// not interpret, written by the store's own writer so the file is a real document.
  fn write_archive_with_entry(path: &Path, name: &str, bytes: &[u8]) {
    let mut file = cam_store::document::DocumentFile {
      document: Document::new(Board::default_board()),
      extras: BTreeMap::new(),
    };
    file.extras.insert(name.to_owned(), bytes.to_vec());
    file
      .save(path)
      .expect("the archive with its entry is written");
  }

  /// The entries a saved archive carries, read back through the store's own loader.
  fn saved_extras(path: &Path) -> BTreeMap<String, Vec<u8>> {
    cam_store::document::DocumentFile::load(path)
      .expect("the saved archive loads")
      .extras
  }

  #[test]
  fn opening_and_saving_keeps_the_archive_entries_this_build_does_not_interpret() {
    let directory = archive_dir("kept");

    let asset: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0xff];
    let path = directory.join("project.cmc");
    write_archive_with_entry(&path, "assets/logo.png", &asset);

    // The window's cycle: the open command, then the save command without a path of its own.
    let rt = runtime();
    open_document_impl(&rt, path.to_string_lossy().into_owned(), true).expect("open");
    save_document_impl(&rt, None).expect("save");

    let saved = cam_store::document::DocumentFile::load(&path).expect("the saved archive loads");
    assert_eq!(
      saved.extras.get("assets/logo.png"),
      Some(&asset),
      "saving a .cmc from the window must keep an entry this build does not interpret"
    );

    // Save As writes the same document to another file, and the entries belong to the document.
    let copy = directory.join("copy.cmc");
    save_document_impl(&rt, Some(copy.to_string_lossy().into_owned())).expect("save as");
    let copied = cam_store::document::DocumentFile::load(&copy).expect("the save-as archive loads");
    assert_eq!(
      copied.extras.get("assets/logo.png"),
      Some(&asset),
      "a save as must keep the entries the document carries"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn a_refused_save_writes_nothing_and_keeps_no_archive_entry_of_its_own() {
    let directory = archive_dir("refused-save");

    let asset: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let path = directory.join("project.cmc");
    write_archive_with_entry(&path, "assets/logo.png", &asset);

    let rt = runtime();
    open_document_impl(&rt, path.to_string_lossy().into_owned(), true).expect("open");
    let before_bytes = fs::read(&path).expect("the file as it was before the save");

    // The model refuses this document, and no command can produce one — that is the point — so the
    // break is written into the state the commands read. The runtime still holds the path and the
    // entries of the file it opened, exactly as a save of an invalid document would find them.
    let mut broken = {
      let state = rt.0.lock().expect("lock");
      state.app.document().clone()
    };
    broken.schema = "c2d/document@1".to_owned();
    {
      let mut state = rt.0.lock().expect("lock");
      state.app.replace_document(broken);
    }

    let in_place = save_document_impl(&rt, None).expect_err("an invalid document must not save");
    assert_eq!(in_place.code, "document_save_failed");
    assert_eq!(
      fs::read(&path).expect("the file as it was after the refused save"),
      before_bytes,
      "a refused save edits nothing on disk"
    );

    let never_written = directory.join("never-written.cmc");
    let elsewhere = save_document_impl(&rt, Some(never_written.to_string_lossy().into_owned()))
      .expect_err("an invalid document must not save anywhere");
    assert_eq!(elsewhere.code, "document_save_failed");
    assert!(
      !never_written.exists(),
      "a refused save must not create the file it was pointed at"
    );

    let mut names: Vec<String> = fs::read_dir(&directory)
      .expect("the directory lists")
      .filter_map(|entry| entry.ok())
      .map(|entry| entry.file_name().to_string_lossy().into_owned())
      .collect();
    names.sort();
    assert_eq!(
      names,
      vec!["project.cmc".to_owned()],
      "a refused save leaves no temporary and writes no archive"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  /// Opening a file that carries no entries must drop the ones the previous file left in the state:
  /// otherwise the next save copies one archive's entries into another's archive.
  #[test]
  fn opening_a_file_without_entries_clears_the_entries_of_the_previous_file() {
    let directory = archive_dir("open-clears");

    let asset: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let carrying = directory.join("carrying.cmc");
    write_archive_with_entry(&carrying, "assets/logo.png", &asset);

    // A plain .cmc written by this build: a valid document with no entry it does not interpret.
    let plain = directory.join("plain.cmc");
    cam_store::document::DocumentFile {
      document: Document::new(Board::default_board()),
      extras: BTreeMap::new(),
    }
    .save(&plain)
    .expect("the plain archive is written");

    let rt = runtime();
    open_document_impl(&rt, carrying.to_string_lossy().into_owned(), true)
      .expect("open the carrying file");
    open_document_impl(&rt, plain.to_string_lossy().into_owned(), true).expect("open the plain file");

    // Saving the document just opened under a new name must carry only that document's entries,
    // which are none.
    let saved = directory.join("saved.cmc");
    save_document_impl(&rt, Some(saved.to_string_lossy().into_owned())).expect("save as");
    let entries = saved_extras(&saved);
    assert!(
      entries.is_empty(),
      "the entries of the file opened before must not follow the open: {entries:?}"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  /// A new document is not made from a file, so it carries neither that file's path nor its
  /// entries: a save as after it must write a clean archive, never the one opened before.
  #[test]
  fn a_new_document_clears_the_path_and_the_entries_of_the_file_opened_before_it() {
    let directory = archive_dir("new-document");

    let asset: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let path = directory.join("project.cmc");
    write_archive_with_entry(&path, "assets/logo.png", &asset);

    let rt = runtime();
    open_document_impl(&rt, path.to_string_lossy().into_owned(), true).expect("open");
    let fresh = new_document_impl(&rt, true).expect("new document");
    assert_eq!(fresh.path, None, "a new document has no path");

    let saved = directory.join("fresh.cmc");
    save_document_impl(&rt, Some(saved.to_string_lossy().into_owned()))
      .expect("a new document saves under a path of its own");
    let entries = saved_extras(&saved);
    assert!(
      entries.is_empty(),
      "a new document must not carry the entries of the file opened before it: {entries:?}"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  // 145 T4 (S12): what the new-document command installs, as document_status and board_geometry
  // publish it. The default document's emptiness was already pinned on the pristine runtime; this
  // pins it after the command, which is what the criterion reads.
  #[test]
  fn new_document_installs_an_empty_document_and_the_status_commands_agree() {
    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);

    let fresh = invoke(&webview, "new_document", serde_json::json!({ "confirmed": true }))
      .expect("new_document answers");
    assert_eq!(fresh["dirty"], false);
    assert_eq!(fresh["path"], serde_json::Value::Null);
    assert_eq!(fresh["layerCount"], 0);
    assert_eq!(fresh["toolpathCount"], 0);
    assert!(fresh["boardWidthMm"].as_f64().expect("width") > 0.0);
    assert!(fresh["boardHeightMm"].as_f64().expect("height") > 0.0);
    assert!(fresh["boardThicknessMm"].as_f64().expect("thickness") > 0.0);

    let status = invoke(&webview, "document_status", serde_json::json!({}))
      .expect("document_status answers");
    assert_eq!(status["dirty"], false);
    assert_eq!(status["path"], serde_json::Value::Null);
    assert_eq!(status["layerCount"], 0);
    assert_eq!(status["toolpathCount"], 0);

    let geometry = invoke(&webview, "board_geometry", serde_json::json!({}))
      .expect("board_geometry answers");
    assert_eq!(geometry["layers"], serde_json::json!([]));
    assert_eq!(geometry["bounds"], serde_json::Value::Null);
  }

  /// A pristine import replaces the drawing with one that came from a folder, so the path and the
  /// entries go together: a save under a new path must carry nothing from the file opened before.
  #[test]
  fn a_pristine_board_import_clears_the_path_and_the_entries_together() {
    let directory = archive_dir("pristine-import");

    // The pristine branch needs a runtime with no path, and no command leaves one holding entries,
    // so the pairing is broken in the state directly: the import still has to clear them.
    let asset: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let rt = runtime();
    {
      let mut state = rt.0.lock().expect("lock");
      state
        .extras
        .insert("assets/logo.png".to_owned(), asset.clone());
    }

    // `kicad-2l-simple` is the fixture the existing pristine-import test uses.
    let sources =
      PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    let imported = open_board_sources_impl(&rt, sources.to_string_lossy().into_owned(), true)
      .expect("import board sources");
    assert_eq!(
      imported.document.path, None,
      "an imported drawing has no file of its own"
    );

    let saved = directory.join("imported.cmc");
    save_document_impl(&rt, Some(saved.to_string_lossy().into_owned())).expect("save as");
    let entries = saved_extras(&saved);
    assert!(
      entries.is_empty(),
      "an import must not carry the entries of the file that was open before: {entries:?}"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  /// A refused save must not consume the entries: the file it refused to rewrite still owns them,
  /// so the valid save that follows writes them back.
  #[test]
  fn a_refused_save_keeps_the_entries_for_the_next_valid_save() {
    let directory = archive_dir("refused-save-keeps");

    let asset: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let path = directory.join("project.cmc");
    write_archive_with_entry(&path, "assets/logo.png", &asset);

    let rt = runtime();
    open_document_impl(&rt, path.to_string_lossy().into_owned(), true).expect("open");

    // The model refuses this document, and no command can produce one — that is the point — so the
    // break is written into the state the commands read, as the refused-save test above does.
    let valid = {
      let state = rt.0.lock().expect("lock");
      state.app.document().clone()
    };
    let mut broken = valid.clone();
    broken.schema = "c2d/document@1".to_owned();
    {
      let mut state = rt.0.lock().expect("lock");
      state.app.replace_document(broken);
    }

    let refusal = save_document_impl(&rt, None).expect_err("an invalid document must not save");
    assert_eq!(refusal.code, "document_save_failed");

    // The valid document is back (an undo, in practice): the same save now succeeds.
    {
      let mut state = rt.0.lock().expect("lock");
      state.app.replace_document(valid);
    }
    save_document_impl(&rt, None).expect("the valid document saves");

    let entries = saved_extras(&path);
    assert_eq!(
      entries.get("assets/logo.png"),
      Some(&asset),
      "a refused save must keep the entries for the next valid save"
    );

    let _ = fs::remove_dir_all(&directory);
  }

  #[test]
  fn open_board_sources_appends_into_an_already_open_document() {
    let fixture =
      PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/gerber/pour-with-clears.gbr");
    assert!(
      fixture.is_file(),
      "gerber fixture missing: {}",
      fixture.display()
    );

    let tmp = std::env::temp_dir().join(format!(
      "camcraft-tauri-import-append-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&tmp);
    let dir_top = tmp.join("top");
    let dir_bottom = tmp.join("bottom");
    fs::create_dir_all(&dir_top).expect("mkdir top");
    fs::create_dir_all(&dir_bottom).expect("mkdir bottom");
    fs::copy(&fixture, dir_top.join("top.gtl")).expect("copy top");
    fs::copy(&fixture, dir_bottom.join("bottom.gbl")).expect("copy bottom");

    let rt = runtime();
    // A saved .cmc means a document is already open (not the pristine default).
    let cmc_path = tmp.join("project.cmc");
    save_document_impl(&rt, Some(cmc_path.to_string_lossy().into_owned())).expect("save project");

    let first = open_board_sources_impl(&rt, dir_top.to_string_lossy().into_owned(), true)
      .expect("first import");
    assert_eq!(first.imported_count, 1);
    assert_eq!(first.document.layer_count, 1);
    // Lands in the open project: the path is kept.
    assert_eq!(
      first.document.path,
      Some(cmc_path.to_string_lossy().into_owned())
    );
    assert!(first.document.dirty);

    let before_entities: usize = {
      let state = rt.0.lock().expect("lock");
      state.app.document().entities().count()
    };
    assert!(before_entities > 0, "fixture must produce entities");

    let second = open_board_sources_impl(&rt, dir_bottom.to_string_lossy().into_owned(), true)
      .expect("second import");
    assert_eq!(second.imported_count, 1);
    assert_eq!(
      second.document.layer_count, 2,
      "second import must append, not replace"
    );
    assert_eq!(
      second.document.path,
      Some(cmc_path.to_string_lossy().into_owned())
    );
    assert!(second.document.dirty);

    let state = rt.0.lock().expect("lock");
    let doc = state.app.document();
    assert_eq!(doc.layers.len(), 2);
    assert!(doc.layers.iter().any(
      |l| l.role == cam_model::LayerRole::CopperTop && l.side == cam_model::Side::Top
    ));
    assert!(doc.layers.iter().any(
      |l| l.role == cam_model::LayerRole::CopperBottom && l.side == cam_model::Side::Bottom
    ));
    assert!(doc.entities().count() > before_entities);
    doc.validate().expect("merged document validates");

    let _ = fs::remove_dir_all(&tmp);
  }

  #[test]
  fn open_board_sources_failed_import_leaves_open_document_untouched() {
    let fixture =
      PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/gerber/pour-with-clears.gbr");
    assert!(
      fixture.is_file(),
      "gerber fixture missing: {}",
      fixture.display()
    );

    let tmp = std::env::temp_dir().join(format!(
      "camcraft-tauri-import-fail-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&tmp);
    let dir_good = tmp.join("good");
    let dir_empty = tmp.join("empty");
    fs::create_dir_all(&dir_good).expect("mkdir good");
    fs::create_dir_all(&dir_empty).expect("mkdir empty");
    fs::copy(&fixture, dir_good.join("top.gtl")).expect("copy top");
    fs::write(dir_empty.join("notes.txt"), "not a gerber").expect("write");

    let rt = runtime();
    // A saved .cmc means a document is already open.
    let cmc_path = tmp.join("project.cmc");
    save_document_impl(&rt, Some(cmc_path.to_string_lossy().into_owned())).expect("save project");
    open_board_sources_impl(&rt, dir_good.to_string_lossy().into_owned(), true).expect("initial import");

    let (before_layers, before_entities, before_dirty, before_path) = {
      let state = rt.0.lock().expect("lock");
      let doc = state.app.document();
      (
        doc.layers.len(),
        doc.entities().count(),
        state.app.is_dirty(),
        state.path.clone(),
      )
    };
    assert_eq!(before_layers, 1);
    assert_eq!(before_path, Some(cmc_path.clone()));

    let err = open_board_sources_impl(&rt, dir_empty.to_string_lossy().into_owned(), true)
      .expect_err("empty folder must fail");
    assert_eq!(err.code, "board_sources_import_failed");

    let state = rt.0.lock().expect("lock");
    let doc = state.app.document();
    assert_eq!(doc.layers.len(), before_layers, "layer count unchanged");
    assert_eq!(
      doc.entities().count(),
      before_entities,
      "entities unchanged"
    );
    assert_eq!(state.app.is_dirty(), before_dirty, "dirty flag unchanged");
    assert_eq!(state.path, before_path, "path unchanged");
    assert!(doc.layers.iter().any(
      |l| l.role == cam_model::LayerRole::CopperTop && l.side == cam_model::Side::Top
    ));
    doc.validate().expect("document still validates");

    let _ = fs::remove_dir_all(&tmp);
  }

  #[test]
  fn open_board_sources_on_pristine_default_replaces_and_clears_path() {
    // `kicad-2l-simple` is the smallest board in `fixtures/corpus` (456 KB), so it is the one this
    // debug build can import without turning a functional test into a benchmark.
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    assert!(
      dir.is_dir(),
      "fixtures/corpus is part of the repository: {} is missing",
      dir.display()
    );

    // Pristine default: no document open yet, so the existing replace behaviour is preserved.
    let rt = runtime();

    let started = std::time::Instant::now();
    let dto = open_board_sources_impl(&rt, dir.to_string_lossy().into_owned(), true)
      .expect("import board sources");
    eprintln!(
      "kicad-2l-simple imported through open_board_sources in {:.2} s (debug)",
      started.elapsed().as_secs_f64()
    );

    assert_eq!(dto.schema, "cam-board-sources@1");
    // The folder carries eight fabrication artefacts plus two metadata JSON files, and every file is
    // accounted for: nothing is dropped silently.
    assert_eq!(dto.imported_count, 8);
    assert_eq!(dto.unrecognized_count, 2);
    assert_eq!(dto.warning_count, 0);
    assert_eq!(dto.document.layer_count, 8);
    assert!(dto.document.board_width_mm > 0.0);
    assert!(dto.document.board_height_mm > 0.0);
    // No document was open before this import, so the folder import keeps the old behaviour: it
    // becomes the document and there is no `.cmc` path.
    assert_eq!(dto.document.path, None);
    assert!(dto.document.dirty);

    let state = rt.0.lock().expect("lock");
    let layers: Vec<(cam_model::LayerRole, cam_model::Side)> = state
      .app
      .document()
      .layers
      .iter()
      .map(|layer| (layer.role, layer.side))
      .collect();
    for (role, side) in [
      (cam_model::LayerRole::CopperTop, cam_model::Side::Top),
      (cam_model::LayerRole::CopperBottom, cam_model::Side::Bottom),
      (cam_model::LayerRole::Mask, cam_model::Side::Top),
      (cam_model::LayerRole::Mask, cam_model::Side::Bottom),
      (cam_model::LayerRole::Silk, cam_model::Side::Top),
      (cam_model::LayerRole::Silk, cam_model::Side::Bottom),
      (cam_model::LayerRole::Outline, cam_model::Side::Both),
      (cam_model::LayerRole::Drill, cam_model::Side::Both),
    ] {
      assert!(
        layers.contains(&(role, side)),
        "{role:?}/{side:?} is part of the imported board: {layers:?}"
      );
    }
  }

  /// Task 141 T1 (S1): the command takes one loose artefact, and not only a folder.
  ///
  /// `path` is one string and stays one string: a picker that returns a directory and a picker that
  /// returns a file both hand over exactly that, so the shape the page already calls does not move —
  /// the page's folder dialog and a file dialog reach the same command. What a file produces is the
  /// same [`BoardSourcesDto`] a folder produces, counted the same way (one artefact imported, nothing
  /// unrecognized), so the status bar needs no second code path.
  #[test]
  fn open_board_sources_accepts_a_single_loose_artefact() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    let drill = corpus.join("drill.drl");
    assert!(
      drill.is_file(),
      "fixtures/corpus is part of the repository: {} is missing",
      drill.display()
    );

    let rt = runtime();
    let dto = open_board_sources_impl(&rt, drill.to_string_lossy().into_owned(), true)
      .expect("a loose drill file imports");
    assert_eq!(dto.schema, "cam-board-sources@1");
    assert_eq!(dto.imported_count, 1, "one file, one imported artefact");
    assert_eq!(dto.unrecognized_count, 0);
    assert_eq!(dto.warning_count, 0);
    assert_eq!(dto.document.layer_count, 1);

    let state = rt.0.lock().expect("lock");
    let layers = &state.app.document().layers;
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].role, cam_model::LayerRole::Drill);
    assert_eq!(layers[0].side, cam_model::Side::Both);
    assert_eq!(
      layers[0].entities.len(),
      88,
      "the file's 88 features are the layer's"
    );
  }

  /// The other half of the same contract: a Gerber layer, and the role it lands on is the file's own.
  #[test]
  fn open_board_sources_puts_a_loose_gerber_on_its_role_and_side() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    let mask = corpus.join("mask-top.gbr");
    assert!(
      mask.is_file(),
      "fixtures/corpus is part of the repository: {} is missing",
      mask.display()
    );

    let rt = runtime();
    let dto = open_board_sources_impl(&rt, mask.to_string_lossy().into_owned(), true)
      .expect("a loose Gerber imports");
    assert_eq!(dto.imported_count, 1);
    assert_eq!(dto.unrecognized_count, 0);
    assert_eq!(dto.warning_count, 0);
    assert_eq!(dto.document.layer_count, 1);

    let state = rt.0.lock().expect("lock");
    let layers = &state.app.document().layers;
    assert_eq!(layers[0].role, cam_model::LayerRole::Mask);
    assert_eq!(layers[0].side, cam_model::Side::Top);
    assert_eq!(layers[0].entities.len(), 126);
  }

  #[test]
  fn save_and_open_record_recents() {
    let dir = std::env::temp_dir().join(format!(
      "camcraft-tauri-recents-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");

    let path = dir.join("board.cmc");
    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(Document::new(Board::default_board())),
      path: None,
      extras: BTreeMap::new(),
      data_dir: Some(dir.clone()),
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));

    save_document_impl(&rt, Some(path.to_string_lossy().into_owned())).expect("save");
    let recents = list_recents_impl(&rt).expect("recents");
    assert_eq!(recents.len(), 1);
    assert_eq!(recents[0].path, path.to_string_lossy());

    let rt2 = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(Document::new(Board::default_board())),
      path: None,
      extras: BTreeMap::new(),
      data_dir: Some(dir.clone()),
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));
    open_document_impl(&rt2, path.to_string_lossy().into_owned(), true).expect("open");
    let recents2 = list_recents_impl(&rt2).expect("recents");
    assert_eq!(recents2.len(), 1);
    assert_eq!(recents2[0].name, "board");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn settings_round_trip_and_persist() {
    let dir = std::env::temp_dir().join(format!(
      "camcraft-tauri-settings-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");

    let rt = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(Document::new(Board::default_board())),
      path: None,
      extras: BTreeMap::new(),
      data_dir: Some(dir.clone()),
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));

    let got = get_settings_impl(&rt).expect("get");
    assert_eq!(got.theme, "dark");

    let updated = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        post_processor_path: None,
        ..SettingsDto::default()
      },
    )
    .expect("update");
    assert_eq!(updated.theme, "light");

    let rt2 = AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(Document::new(Board::default_board())),
      path: None,
      extras: BTreeMap::new(),
      data_dir: Some(dir.clone()),
      recents: Vec::new(),
      settings: load_accepted_settings(&dir),
    }), AtomicU8::new(IMPORT_STAGE_IDLE));
    let got2 = get_settings_impl(&rt2).expect("get2");
    assert_eq!(got2.theme, "light");

    let _ = fs::remove_dir_all(&dir);
  }

  /// A settings directory of this test's own, removed by the test that made it.
  fn settings_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
      "camcraft-tauri-settings-{name}-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
  }

  /// A runtime whose settings file is the one on disk, which is how a new window starts.
  fn runtime_with_settings(dir: &Path) -> AppRuntime {
    AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(Document::new(Board::default_board())),
      path: None,
      extras: BTreeMap::new(),
      data_dir: Some(dir.to_path_buf()),
      recents: Vec::new(),
      settings: load_accepted_settings(dir),
    }), AtomicU8::new(IMPORT_STAGE_IDLE))
  }

  #[test]
  fn settings_post_processor_path_round_trips() {
    let dir = settings_dir("post");
    let rt = runtime_with_settings(&dir);

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        post_processor_path: Some("/posts/grbl.pp".to_string()),
        ..SettingsDto::default()
      },
    )
    .expect("update");

    // A fresh window reads the file back, which is the only place the value survives a restart.
    let reopened = runtime_with_settings(&dir);
    let got = get_settings_impl(&reopened).expect("get");
    assert_eq!(got.post_processor_path.as_deref(), Some("/posts/grbl.pp"));

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn settings_without_a_post_processor_stay_absent() {
    let dir = settings_dir("post-absent");
    // A `settings.json` written before the field existed: the key is not there at all.
    fs::write(settings_file(&dir), r#"{"theme":"dark"}"#).expect("write");

    let rt = runtime_with_settings(&dir);
    assert_eq!(get_settings_impl(&rt).expect("get").post_processor_path, None);

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        post_processor_path: None,
        ..SettingsDto::default()
      },
    )
    .expect("update");

    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    assert!(
      !text.contains("\"postProcessorPath\": \"\""),
      "an absent post is not an empty string: {text}"
    );
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert!(stored["postProcessorPath"].is_null(), "{text}");

    let _ = fs::remove_dir_all(&dir);
  }

  // 148 T5 (S9 · G-EXP-11): the program dialog's machining values are ordinary stored settings,
  // so a restart reads back exactly what the operator wrote and a theme-only write keeps them.
  #[test]
  fn the_machining_values_round_trip_through_the_settings_file() {
    let dir = settings_dir("machining");
    let rt = runtime_with_settings(&dir);
    let machining = MachiningSettingsDto {
      diameter_mm: Some(1.5),
      feed_mm_per_min: Some(420.0),
      plunge_mm_per_min: Some(120.0),
      spindle_rpm: Some(18000.0),
    };
    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        machining: Some(machining.clone()),
        ..SettingsDto::default()
      },
    )
    .expect("update");

    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(stored["machining"]["diameterMm"], 1.5, "{text}");
    assert_eq!(stored["machining"]["spindleRpm"], 18000.0, "{text}");

    // A restart reads the same values back: the file is the only place they survive.
    let reopened = runtime_with_settings(&dir);
    assert_eq!(
      get_settings_impl(&reopened).expect("get").machining,
      Some(machining)
    );

    // A theme-only write keeps them, like every other companion field.
    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        ..SettingsDto::default()
      },
    )
    .expect("theme");
    let after = runtime_with_settings(&dir);
    assert_eq!(
      get_settings_impl(&after).expect("get").machining,
      Some(MachiningSettingsDto {
        diameter_mm: Some(1.5),
        feed_mm_per_min: Some(420.0),
        plunge_mm_per_min: Some(120.0),
        spindle_rpm: Some(18000.0),
      })
    );

    let _ = fs::remove_dir_all(&dir);
  }

  // PRESERVE: a settings file written before the machining fields existed reads as absence, and
  // nothing is invented for it.
  #[test]
  fn a_settings_file_without_machining_reads_absence() {
    let dir = settings_dir("machining-absent");
    fs::write(settings_file(&dir), r#"{"theme":"dark"}"#).expect("write");
    let rt = runtime_with_settings(&dir);
    assert_eq!(get_settings_impl(&rt).expect("get").machining, None);
    let _ = fs::remove_dir_all(&dir);
  }

  // 148 T5 (S10 · G-EXP-12): preferences travel as the settings file's own format, so exporting
  // them and importing them on a fresh install reproduces the same values without editing JSON.
  #[test]
  fn preferences_export_and_import_reproduce_the_same_values_on_a_fresh_install() {
    let source = settings_dir("prefs-export-source");
    let rt = runtime_with_settings(&source);
    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        post_processor_path: Some("/posts/grbl.pp".to_string()),
        autosave: Some(true),
        grid_x: Some(0.5),
        units: Some("in".to_string()),
        language: Some("es".to_string()),
        machining: Some(MachiningSettingsDto {
          diameter_mm: Some(1.5),
          feed_mm_per_min: Some(420.0),
          plunge_mm_per_min: Some(120.0),
          spindle_rpm: Some(18000.0),
        }),
        ..SettingsDto::default()
      },
    )
    .expect("seed");

    let exported = source.join("exported-settings.json");
    settings_export_impl(&rt, &exported).expect("export");

    // The file is the settings file's own format: a `SettingsDto` JSON with its version tag.
    let text = fs::read_to_string(&exported).expect("read");
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(stored["version"], 1, "{text}");
    assert_eq!(stored["theme"], "light", "{text}");
    assert_eq!(stored["machining"]["feedMmPerMin"], 420.0, "{text}");

    // A fresh install imports it and reads the same values back.
    let fresh = settings_dir("prefs-export-fresh");
    let fresh_rt = runtime_with_settings(&fresh);
    let imported = settings_import_impl(&fresh_rt, &exported).expect("import");
    assert_eq!(imported.theme, "light");

    let reopened = runtime_with_settings(&fresh);
    let got = get_settings_impl(&reopened).expect("get");
    assert_eq!(got.theme, "light");
    assert_eq!(got.post_processor_path.as_deref(), Some("/posts/grbl.pp"));
    assert_eq!(got.autosave, Some(true));
    assert_eq!(got.grid_x, Some(0.5));
    assert_eq!(got.units.as_deref(), Some("in"));
    assert_eq!(got.language.as_deref(), Some("es"));
    assert_eq!(
      got.machining,
      Some(MachiningSettingsDto {
        diameter_mm: Some(1.5),
        feed_mm_per_min: Some(420.0),
        plunge_mm_per_min: Some(120.0),
        spindle_rpm: Some(18000.0),
      })
    );

    let _ = fs::remove_dir_all(&source);
    let _ = fs::remove_dir_all(&fresh);
  }

  // 148 T5 (S10 · G-EXP-12): an invalid file is refused before anything is written, so the current
  // settings and the file that holds them stay exactly as they were.
  #[test]
  fn an_invalid_preferences_file_is_refused_and_leaves_the_current_settings_untouched() {
    let dir = settings_dir("prefs-import-invalid");
    let rt = runtime_with_settings(&dir);
    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        grid_x: Some(0.5),
        ..SettingsDto::default()
      },
    )
    .expect("seed");
    let before = fs::read_to_string(settings_file(&dir)).expect("read");
    let bad = dir.join("bad-settings.json");

    // A version this build does not serve is refused with its own code.
    fs::write(&bad, r#"{"version": 99, "theme": "dark"}"#).expect("write");
    let refusal = settings_import_impl(&rt, &bad).expect_err("the version is refused");
    assert_eq!(refusal.code, "settings_import_version_unsupported");
    assert!(refusal.message.contains("99"), "{}", refusal.message);

    // Bytes that are not a settings document are refused as invalid.
    fs::write(&bad, "not json").expect("write");
    let refusal = settings_import_impl(&rt, &bad).expect_err("invalid json is refused");
    assert_eq!(refusal.code, "settings_import_invalid");

    assert_eq!(
      fs::read_to_string(settings_file(&dir)).expect("read"),
      before,
      "a refused import leaves the settings file exactly as it was"
    );
    assert_eq!(get_settings_impl(&rt).expect("get").theme, "light");
    assert_eq!(get_settings_impl(&rt).expect("get").grid_x, Some(0.5));

    let _ = fs::remove_dir_all(&dir);
  }

  // 145 T5 (S14): autosave is one flag of `SettingsDto`. Absence is off, a write echoes the flag
  // it stored, and — like the post path and the window geometry — a theme-only write (the surfaces
  // in `src/lib/ds/theme.ts` send no flag) keeps the stored one instead of silently turning a
  // running autosave off. An explicit `false` is a real choice and is written as one.
  #[test]
  fn settings_autosave_round_trips_and_a_theme_only_write_keeps_it() {
    let dir = settings_dir("autosave");
    let rt = runtime_with_settings(&dir);
    assert_eq!(
      get_settings_impl(&rt).expect("get").autosave,
      None,
      "absence is off"
    );

    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        autosave: Some(true),
        ..SettingsDto::default()
      },
    )
    .expect("update");
    assert_eq!(echoed.autosave, Some(true), "the write echoes the flag");

    // A fresh window reads the file back, which is the only place the flag survives a restart.
    let reopened = runtime_with_settings(&dir);
    assert_eq!(get_settings_impl(&reopened).expect("get").autosave, Some(true));

    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        ..SettingsDto::default()
      },
    )
    .expect("theme-only write");
    assert_eq!(
      echoed.autosave,
      Some(true),
      "a partial write keeps a running autosave on"
    );
    let reopened = runtime_with_settings(&dir);
    assert_eq!(get_settings_impl(&reopened).expect("get").autosave, Some(true));

    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        autosave: Some(false),
        ..SettingsDto::default()
      },
    )
    .expect("explicit off");
    assert_eq!(
      echoed.autosave,
      Some(false),
      "an explicit false is a real choice, not absence"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  // 145 T6 (S16 + S17): the display settings — the grid the viewport draws and snaps to, the
  // workspace page it can lay under the board, and the units its readouts use. Absence is the
  // built-in default, `get_settings` answers the effective values so a reader never guesses them,
  // and a theme-only write keeps the stored ones like every other partial write.
  #[test]
  fn settings_declare_grid_snap_workspace_and_units_with_effective_defaults() {
    let dir = settings_dir("display-defaults");
    let rt = runtime_with_settings(&dir);

    let got = get_settings_impl(&rt).expect("get");
    assert_eq!(got.grid_x, Some(1.0), "the built-in grid is 1 mm");
    assert_eq!(got.grid_y, Some(1.0), "the built-in grid is 1 mm");
    assert_eq!(got.snap_max, Some(0.0), "the built-in snap distance is off");
    assert!(matches!(got.workspace, Some(None)), "no page is laid by default");
    assert_eq!(got.units.as_deref(), Some("mm"));
    assert_eq!(got.units_precision, Some(2));

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn display_settings_round_trip_and_a_theme_only_write_keeps_them() {
    let dir = settings_dir("display-round-trip");
    let rt = runtime_with_settings(&dir);

    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        grid_x: Some(0.5),
        grid_y: Some(2.0),
        snap_max: Some(0.05),
        workspace: Some(Some("A4".to_string())),
        units: Some("in".to_string()),
        units_precision: Some(3),
        ..SettingsDto::default()
      },
    )
    .expect("update");
    assert_eq!(echoed.grid_x, Some(0.5), "the write echoes what it stored");
    assert_eq!(echoed.units.as_deref(), Some("in"));

    // A fresh window reads the file back, which is the only place the value survives a restart.
    let reopened = runtime_with_settings(&dir);
    let got = get_settings_impl(&reopened).expect("get");
    assert_eq!(got.grid_x, Some(0.5));
    assert_eq!(got.grid_y, Some(2.0));
    assert_eq!(got.snap_max, Some(0.05));
    assert!(matches!(got.workspace, Some(Some(ref w)) if w == "A4"));
    assert_eq!(got.units.as_deref(), Some("in"));
    assert_eq!(got.units_precision, Some(3));

    // The theme surfaces send only the theme: the display settings survive it like the rest.
    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        ..SettingsDto::default()
      },
    )
    .expect("theme-only write");
    assert_eq!(echoed.grid_x, Some(0.5));
    assert_eq!(echoed.units.as_deref(), Some("in"));

    let _ = fs::remove_dir_all(&dir);
  }

  // 145 T6 (S18): the interface language is a settings field. Absence resolves to "en" — the
  // built-in — and an unknown value is a display preference like the units: it is refused with its
  // own code instead of being stored beside the good ones, and the frontend falls back to English
  // without an error whatever the stored file says.
  #[test]
  fn settings_declare_a_language_with_the_built_in_default() {
    let dir = settings_dir("language-defaults");
    let rt = runtime_with_settings(&dir);

    let got = get_settings_impl(&rt).expect("get");
    assert_eq!(got.language.as_deref(), Some("en"), "the built-in language is English");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn language_round_trips_and_a_theme_only_write_keeps_it() {
    let dir = settings_dir("language-round-trip");
    let rt = runtime_with_settings(&dir);

    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        language: Some("es".to_string()),
        ..SettingsDto::default()
      },
    )
    .expect("update");
    assert_eq!(echoed.language.as_deref(), Some("es"), "the write echoes what it stored");

    let reopened = runtime_with_settings(&dir);
    let got = get_settings_impl(&reopened).expect("get");
    assert_eq!(got.language.as_deref(), Some("es"));

    // The theme surfaces send only the theme: the language survives it like the rest.
    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        ..SettingsDto::default()
      },
    )
    .expect("theme-only write");
    assert_eq!(echoed.language.as_deref(), Some("es"));

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn an_update_with_an_unknown_language_is_refused_and_writes_nothing() {
    let dir = settings_dir("language-refusal");
    let rt = runtime_with_settings(&dir);

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        language: Some("es".to_string()),
        ..SettingsDto::default()
      },
    )
    .expect("seed");
    let before = fs::read_to_string(settings_file(&dir)).expect("read");

    let refusal = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        language: Some("fr".to_string()),
        ..SettingsDto::default()
      },
    )
    .expect_err("an unknown language is refused");
    assert_eq!(refusal.code, "settings_language_invalid");
    assert!(refusal.message.contains("fr"));

    let after = fs::read_to_string(settings_file(&dir)).expect("read");
    assert_eq!(after, before, "a refused write leaves the file exactly as it was");
    let got = get_settings_impl(&runtime_with_settings(&dir)).expect("get");
    assert_eq!(got.language.as_deref(), Some("es"), "the stored language is untouched");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_settings_file_with_an_unknown_language_leaves_the_app_on_english() {
    // The criterion's own guard: an unknown language is not a refusal at the boundary of the file —
    // it is a preference the app does not declare, so the read resolves to English and the app
    // keeps working; the frontend catalogue does the same fallback.
    let dir = settings_dir("language-unknown-file");
    fs::write(settings_file(&dir), r#"{"theme":"dark","language":"xx"}"#).expect("write");
    let rt = runtime_with_settings(&dir);

    let got = get_settings_impl(&rt).expect("get");
    assert_eq!(got.language.as_deref(), Some("en"), "an unknown language answers English");

    let _ = fs::remove_dir_all(&dir);
  }

  // 145 T6 (S16, review R1-001/R3-001): "Off" is a value, not an absence; null clears, omission keeps.
  #[test]
  fn an_explicit_null_workspace_clears_the_stored_page() {
    let dir = settings_dir("workspace-clear");
    fs::write(settings_file(&dir), r#"{"theme":"dark","workspace":"A4"}"#).expect("write");
    let rt = runtime_with_settings(&dir);
    let payload: SettingsDto =
      serde_json::from_str(r#"{"theme":"dark","workspace":null}"#).expect("payload");
    let echoed = update_settings_impl(&rt, payload).expect("update");
    assert!(matches!(echoed.workspace, Some(None)), "the answer says cleared");
    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    assert!(!text.contains("A4"), "the file still carries the page: {text}");
    let got = get_settings_impl(&runtime_with_settings(&dir)).expect("get");
    assert!(matches!(got.workspace, Some(None)), "the read agrees");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_workspace_the_payload_omits_keeps_the_stored_page() {
    let dir = settings_dir("workspace-keep");
    fs::write(settings_file(&dir), r#"{"theme":"dark","workspace":"A4"}"#).expect("write");
    let rt = runtime_with_settings(&dir);
    let payload: SettingsDto =
      serde_json::from_str(r#"{"theme":"light"}"#).expect("payload");
    let echoed = update_settings_impl(&rt, payload).expect("update");
    assert!(matches!(echoed.workspace, Some(Some(ref w)) if w == "A4"));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn an_update_with_an_unknown_unit_is_refused_and_writes_nothing() {
    let dir = settings_dir("units-refusal");
    let rt = runtime_with_settings(&dir);

    // Seed a stored value so the refusal can prove it survived untouched.
    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        grid_x: Some(0.5),
        ..SettingsDto::default()
      },
    )
    .expect("seed");
    let before = fs::read_to_string(settings_file(&dir)).expect("read");

    let refusal = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        units: Some("cm".to_string()),
        ..SettingsDto::default()
      },
    )
    .expect_err("an unknown unit is refused");
    assert_eq!(refusal.code, "settings_units_invalid");
    assert!(
      refusal.message.contains("cm"),
      "the refusal names the value: {}",
      refusal.message
    );

    let after = fs::read_to_string(settings_file(&dir)).expect("read");
    assert_eq!(
      after,
      before,
      "a refused write leaves the file exactly as it was"
    );
    let reopened = runtime_with_settings(&dir);
    let got = get_settings_impl(&reopened).expect("get");
    assert_eq!(got.grid_x, Some(0.5), "the stored settings are untouched");
    assert_eq!(got.units.as_deref(), Some("mm"), "no unit was written");

    let _ = fs::remove_dir_all(&dir);
  }

  // 145 T6 (S17): the units setting is a display preference for the readouts. The board payload
  // keeps publishing millimetres — the document coordinates never change with a display unit.
  #[test]
  fn board_geometry_keeps_publishing_millimetres_whatever_the_units_setting_says() {
    let dir = settings_dir("units-payload");
    let rt = runtime_with_settings(&dir);

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        units: Some("in".to_string()),
        ..SettingsDto::default()
      },
    )
    .expect("update");
    assert_eq!(
      rt.0.lock().expect("state").settings.units.as_deref(),
      Some("in")
    );

    let dto = super::board_geometry_impl(&Document::new(Board::default_board()));
    assert_eq!(dto.units, "mm");
    let json = serde_json::to_value(&dto).expect("json");
    assert_eq!(json["units"], "mm");

    let _ = fs::remove_dir_all(&dir);
  }

  /// The theme surfaces (`src/lib/ds/theme.ts`, `SettingsDialog`) send `SettingsDto` with only
  /// `theme`, so an update that carries no post path keeps the one `Export G-code` remembered.
  #[test]
  fn a_theme_only_update_keeps_the_stored_post_processor() {
    let dir = settings_dir("post-kept");
    let rt = runtime_with_settings(&dir);

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        post_processor_path: Some("/posts/grbl.pp".to_string()),
        ..SettingsDto::default()
      },
    )
    .expect("seed");

    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        post_processor_path: None,
        ..SettingsDto::default()
      },
    )
    .expect("theme");
    assert_eq!(echoed.theme, "light");
    assert_eq!(echoed.post_processor_path.as_deref(), Some("/posts/grbl.pp"));

    let reopened = runtime_with_settings(&dir);
    let got = get_settings_impl(&reopened).expect("get");
    assert_eq!(got.post_processor_path.as_deref(), Some("/posts/grbl.pp"));

    let _ = fs::remove_dir_all(&dir);
  }

  // 145 T4 (S11): the settings file carries a version tag, and a tag this build does not know is
  // refused with its own code instead of being ignored — the values a refused file carries belong to
  // a format this build does not understand, so the app starts on the documented defaults and
  // `get_settings` answers why.
  #[test]
  fn a_settings_file_with_an_unknown_version_makes_get_settings_answer_the_version_code() {
    let dir = settings_dir("version-unsupported");
    fs::write(
      settings_file(&dir),
      r#"{"version": 99, "theme": "light"}"#,
    )
    .expect("write");
    let before = fs::read_to_string(settings_file(&dir)).expect("read");

    let rt = runtime_with_settings(&dir);
    let refusal = get_settings_impl(&rt).expect_err("an unknown version is refused");
    assert_eq!(refusal.code, "settings_version_unsupported");
    assert_eq!(
      refusal.message,
      "the settings file declares version 99; this build supports version 1"
    );

    let after = fs::read_to_string(settings_file(&dir)).expect("read");
    assert_eq!(after, before, "a refused file is left exactly as it was");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn an_unknown_settings_version_starts_the_app_on_the_defaults() {
    let dir = settings_dir("version-defaults");
    fs::write(
      settings_file(&dir),
      r#"{"version": 99, "theme": "light", "postProcessorPath": "/posts/grbl.pp"}"#,
    )
    .expect("write");

    // A runtime whose file was refused holds the defaults, never the values it could not version.
    let rt = runtime_with_settings(&dir);
    let state = rt.0.lock().expect("runtime state");
    assert_eq!(
      state.settings,
      SettingsDto::default(),
      "a refused file must not hand the app values it cannot version"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn written_settings_carry_the_version_tag() {
    let dir = settings_dir("version-tag");
    let rt = runtime_with_settings(&dir);

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        post_processor_path: None,
        ..SettingsDto::default()
      },
    )
    .expect("update");

    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(stored["version"], 1, "the file is always self-describing: {text}");

    // A fresh window reads the tagged file back and gets the stored values.
    let reopened = runtime_with_settings(&dir);
    assert_eq!(get_settings_impl(&reopened).expect("get").theme, "light");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn an_update_claiming_its_own_version_is_pinned_to_the_builds_version() {
    let dir = settings_dir("version-pinned");
    let rt = runtime_with_settings(&dir);

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        post_processor_path: None,
        version: 99,
        ..SettingsDto::default()
      },
    )
    .expect("update");

    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(
      stored["version"], 1,
      "no caller writes a version this build does not serve: {text}"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_next_write_heals_a_refused_settings_file() {
    let dir = settings_dir("version-heal");
    fs::write(settings_file(&dir), r#"{"version": 99, "theme": "light"}"#)
      .expect("write");
    let rt = runtime_with_settings(&dir);
    assert!(
      get_settings_impl(&rt).is_err(),
      "the refused file is refused until something writes it"
    );

    let healed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        post_processor_path: None,
        ..SettingsDto::default()
      },
    )
    .expect("write");
    assert_eq!(healed.theme, "light");

    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(stored["version"], 1, "{text}");

    // A fresh window reads the healed file and `get_settings` answers again.
    let reopened = runtime_with_settings(&dir);
    assert_eq!(get_settings_impl(&reopened).expect("get").theme, "light");

    let _ = fs::remove_dir_all(&dir);
  }

  /// The window's geometry travels inside the one settings file, next to the theme it already
  /// carried: a second store would be a second format to keep self-describing.
  #[test]
  fn the_window_geometry_round_trips_through_the_settings_file() {
    let dir = settings_dir("window-geometry");
    let rt = runtime_with_settings(&dir);
    let geometry = WindowGeometryDto {
      x: 40,
      y: 30,
      width: 1024,
      height: 768,
      maximized: false,
    };

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        post_processor_path: None,
        window: Some(geometry.clone()),
        ..SettingsDto::default()
      },
    )
    .expect("update");

    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(stored["window"]["width"], 1024, "{text}");
    assert_eq!(stored["version"], 1, "{text}");

    let reopened = runtime_with_settings(&dir);
    assert_eq!(get_settings_impl(&reopened).expect("get").window, Some(geometry));

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_theme_only_update_keeps_the_stored_window_geometry() {
    let dir = settings_dir("window-kept");
    let rt = runtime_with_settings(&dir);
    let geometry = WindowGeometryDto {
      x: 12,
      y: 24,
      width: 800,
      height: 600,
      maximized: true,
    };

    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "dark".to_string(),
        post_processor_path: None,
        window: Some(geometry.clone()),
        ..SettingsDto::default()
      },
    )
    .expect("seed");

    let echoed = update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        post_processor_path: None,
        ..SettingsDto::default()
      },
    )
    .expect("theme");
    assert_eq!(
      echoed.window,
      Some(geometry),
      "a theme-only write must not forget where the window stood"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_captured_window_geometry_is_persisted_into_the_settings_file() {
    let dir = settings_dir("window-capture");
    let rt = runtime_with_settings(&dir);
    let geometry = WindowGeometryDto {
      x: -8,
      y: 40,
      width: 1280,
      height: 720,
      maximized: false,
    };

    let wrote = {
      let mut state = rt.0.lock().expect("runtime state");
      persist_captured_geometry(&mut state, geometry.clone())
    };
    assert!(wrote, "a runtime with a data directory persists the capture");

    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(stored["window"]["x"], -8, "{text}");
    assert_eq!(stored["window"]["maximized"], false, "{text}");
    assert_eq!(stored["version"], 1, "{text}");

    // A relaunch reads it back through the same load path.
    let reopened = runtime_with_settings(&dir);
    let state = reopened.0.lock().expect("runtime state");
    assert_eq!(state.settings.window, Some(geometry));

    let _ = fs::remove_dir_all(&dir);
  }

  /// One geometry a capture may write, for the refusal tests.
  fn capture_geometry() -> WindowGeometryDto {
    WindowGeometryDto {
      x: 0,
      y: 0,
      width: 800,
      height: 600,
      maximized: false,
    }
  }

  // A capture never overwrites a settings file this build refuses, whatever the reason it cannot be
  // read: the values in it belong to a version this build does not know, or to a format it cannot
  // parse, and "could not read it" is not "may discard it".
  #[test]
  fn a_version_99_file_is_never_overwritten_by_a_geometry_capture() {
    let dir = settings_dir("capture-refuses-99");
    let file = settings_file(&dir);
    fs::write(&file, r#"{"version": 99, "theme": "light"}"#).expect("write");
    let before = fs::read(&file).expect("read");
    let rt = runtime_with_settings(&dir);

    let wrote = {
      let mut state = rt.0.lock().expect("runtime state");
      persist_captured_geometry(&mut state, capture_geometry())
    };

    assert!(!wrote, "a refused file is never written over");
    assert_eq!(fs::read(&file).expect("read"), before, "the refused file must be byte-for-byte unchanged");

    let _ = fs::remove_dir_all(&dir);
  }

  // A future build may have changed its schema, so a versioned file can fail to parse as this
  // build's `SettingsDto` while its tag still says everything: the tag is read before the body,
  // and the tag refuses the file.
  #[test]
  fn a_future_file_whose_schema_changed_is_refused_by_its_version_tag() {
    let dir = settings_dir("capture-refuses-schema");
    let file = settings_file(&dir);
    fs::write(&file, r#"{"version": 99, "themeName": "light"}"#).expect("write");
    let before = fs::read(&file).expect("read");
    let rt = runtime_with_settings(&dir);

    // The tag answers before the schema is even attempted: `get_settings` names the version.
    let refusal = get_settings_impl(&rt).expect_err("the tag refuses the file");
    assert_eq!(refusal.code, "settings_version_unsupported");
    assert_eq!(
      refusal.message,
      "the settings file declares version 99; this build supports version 1"
    );

    let wrote = {
      let mut state = rt.0.lock().expect("runtime state");
      persist_captured_geometry(&mut state, capture_geometry())
    };
    assert!(!wrote, "a refused file is never written over");
    assert_eq!(fs::read(&file).expect("read"), before, "the refused file must be byte-for-byte unchanged");

    let _ = fs::remove_dir_all(&dir);
  }

  // A file this build cannot read at all is not "no file": the app starts on defaults, but the
  // capture must not treat it as an empty slate it may discard.
  #[test]
  fn an_unreadable_file_starts_on_defaults_and_is_never_overwritten() {
    let dir = settings_dir("capture-refuses-broken");
    let file = settings_file(&dir);
    fs::write(&file, r#"{"version": 1, "theme": "#).expect("write");
    let before = fs::read(&file).expect("read");
    let rt = runtime_with_settings(&dir);

    // No new code for this one: an unreadable file still answers the defaults.
    assert_eq!(get_settings_impl(&rt).expect("get").theme, "dark");

    let wrote = {
      let mut state = rt.0.lock().expect("runtime state");
      persist_captured_geometry(&mut state, capture_geometry())
    };
    assert!(!wrote, "a file this build cannot read is never discarded");
    assert_eq!(fs::read(&file).expect("read"), before, "the unreadable file must be byte-for-byte unchanged");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_minimized_window_is_presentation_only_like_a_maximized_one() {
    // A minimized window reports placeholder outer bounds, so it must not overwrite the stored
    // normal-state geometry; the flag that moves is the maximized one, exactly as for a maximized
    // or fullscreen close.
    assert!(presentation_only_window(false, false, true), "minimized");
    assert!(presentation_only_window(true, false, false), "fullscreen");
    assert!(presentation_only_window(false, true, false), "maximized");
    assert!(!presentation_only_window(false, false, false), "normal");
  }

  // A capture updates an existing, current-version file's geometry and leaves its other fields
  // exactly as they were: refusing it would mean the window never persists for anyone who already
  // has settings, which defeats the restore the criterion asks for.
  #[test]
  fn a_valid_current_version_file_gets_its_geometry_updated_by_a_capture() {
    let dir = settings_dir("capture-updates-loaded");
    fs::write(
      settings_file(&dir),
      r#"{"version": 1, "theme": "light", "postProcessorPath": "/posts/grbl.pp"}"#,
    )
    .expect("write");
    let rt = runtime_with_settings(&dir);
    let geometry = WindowGeometryDto {
      x: 96,
      y: 64,
      width: 1152,
      height: 864,
      maximized: false,
    };

    let wrote = {
      let mut state = rt.0.lock().expect("runtime state");
      persist_captured_geometry(&mut state, geometry.clone())
    };

    assert!(wrote, "a valid current-version file is written, not refused");
    let text = fs::read_to_string(settings_file(&dir)).expect("read");
    let stored: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(stored["window"]["x"], 96, "{text}");
    assert_eq!(stored["window"]["height"], 864, "{text}");
    assert_eq!(
      stored["theme"], "light",
      "the capture must not clobber the file's theme: {text}"
    );
    assert_eq!(
      stored["postProcessorPath"], "/posts/grbl.pp",
      "the capture must not clobber the file's post: {text}"
    );
    assert_eq!(stored["version"], 1, "{text}");

    // A relaunch reads the file's own settings, geometry included.
    let reopened = runtime_with_settings(&dir);
    assert_eq!(reopened.0.lock().expect("runtime state").settings.window, Some(geometry));

    let _ = fs::remove_dir_all(&dir);
  }

  // A genuinely absent file is "no settings": the only outcome a capture may write over. Any other
  // read failure — invalid UTF-8, a permission problem, a directory where the file should be — is a
  // file this build cannot read, not an absent one, so it is `Unreadable` and never overwritten.
  #[test]
  fn a_genuinely_absent_file_gives_defaults_and_is_writable_by_a_capture() {
    let dir = settings_dir("absent-is-defaults");
    let rt = runtime_with_settings(&dir);
    assert!(matches!(load_settings(&dir), SettingsLoad::Defaults));

    let wrote = {
      let mut state = rt.0.lock().expect("runtime state");
      persist_captured_geometry(&mut state, capture_geometry())
    };
    assert!(wrote, "no file is the one outcome a capture may create");

    let _ = fs::remove_dir_all(&dir);
  }

  // A file that exists but cannot be read is not "no file": the capture must refuse it, not write
  // defaults and geometry over bytes this build could not interpret.
  #[test]
  fn a_non_utf8_file_is_unreadable_and_never_overwritten_by_a_capture() {
    let dir = settings_dir("unreadable-bytes");
    let file = settings_file(&dir);
    let bytes: Vec<u8> = vec![0xFF, 0xFE, 0x00, 0x01];
    fs::write(&file, &bytes).expect("write");
    let rt = runtime_with_settings(&dir);

    assert!(
      matches!(load_settings(&dir), SettingsLoad::Unreadable),
      "a failed read is not absence"
    );

    let wrote = {
      let mut state = rt.0.lock().expect("runtime state");
      persist_captured_geometry(&mut state, capture_geometry())
    };
    assert!(!wrote, "an unreadable file is never written over");
    assert_eq!(
      fs::read(&file).expect("read"),
      bytes,
      "the unreadable file must be byte-for-byte unchanged"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  /// A scratch directory for one test's library, removed by the test that made it.
  fn library_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
      "camcraft-tauri-{name}-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
  }

  /// A runtime whose application data directory holds the tool library, which is how the window
  /// finds it: `data_dir/tools.sqlite`.
  fn runtime_with_data_dir(dir: &Path) -> AppRuntime {
    AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(Document::new(Board::default_board())),
      path: None,
      extras: BTreeMap::new(),
      data_dir: Some(dir.to_path_buf()),
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE))
  }

  // 148 T5 (S11 · G-EXP-13): an alternative data directory is chosen before anything resolves a
  // file against it, and the three user files all land there while the default one holds none.
  // The real `app_data_dir` cannot be redirected in-process, so this drives the same decision
  // `setup` makes (`data_dir_from`) and the same writers the commands use.
  #[test]
  fn an_alternative_data_directory_holds_the_three_files_and_the_default_holds_none() {
    let root = library_dir("data-dir");
    let default_root = root.join("default");
    let alternative = root.join("alternative");
    fs::create_dir_all(&default_root).expect("mkdir");
    fs::create_dir_all(&alternative).expect("mkdir");

    // What `setup` decides: the override wins over `app_data_dir()/camcraft`.
    let resolved = data_dir_from(Some(alternative.clone()), Some(default_root.clone()))
      .expect("a data directory");
    assert_eq!(resolved, alternative);

    // The writers each user file goes through, against the resolved directory.
    let rt = runtime_with_data_dir(&resolved);
    update_settings_impl(
      &rt,
      SettingsDto {
        theme: "light".to_string(),
        ..SettingsDto::default()
      },
    )
    .expect("settings");
    write_recents(
      &resolved,
      &[RecentProjectDto {
        name: "board".to_string(),
        path: "/tmp/board.cmc".to_string(),
        last_opened: String::new(),
      }],
    )
    .expect("recents");
    drop(open_tool_library_for_write(&rt).expect("library"));

    for name in ["settings.json", "recents.json", TOOL_LIBRARY_FILE] {
      assert!(
        resolved.join(name).exists(),
        "{name} must live in the alternative directory"
      );
    }
    let default_dir = default_root.join("camcraft");
    for name in ["settings.json", "recents.json", TOOL_LIBRARY_FILE] {
      assert!(
        !default_dir.join(name).exists(),
        "{name} must not be written to the default directory"
      );
    }

    let _ = fs::remove_dir_all(&root);
  }

  /// One stored tool with the fields every command reads; each test sets what it needs on top.
  fn library_tool(
    id: &str,
    name: &str,
    kind: cam_store::tools::ToolKind,
    number: Option<u32>,
  ) -> cam_store::tools::StoredTool {
    cam_store::tools::StoredTool {
      geometry: cam_store::tools::ToolGeometry {
        id: id.to_string(),
        name_format: name.to_string(),
        tool_type: kind.raw(),
        units: cam_units::UnitSystem::Mm,
        diameter: Some(Length::from_mm(1.0)),
        included_angle: None,
        flat_diameter: None,
        num_flutes: Some(1),
        flute_length: None,
        tip_radius: None,
        shank_diameter: None,
        overall_length: None,
        custom_attributes: None,
       tol_min: None,
       tol_max: None,
       destination: None,
      },
      cutting: cam_store::tools::CuttingData {
        id: format!("{id}-cut"),
        rate_units: cam_units::UnitSystem::Mm,
        feed_rate: None,
        plunge_rate: None,
        spindle_speed: None,
        stepdown: None,
        stepover: None,
        clear_stepover: None,
        tool_number: number,
        notes: None,
      },
    }
  }

  /// Write a real library file through the store's own writer, in `dir`, and close it.
  fn seed_library(dir: &Path, tools: &[cam_store::tools::StoredTool]) {
    let library = cam_store::tools::ToolLibrary::open(dir.join("tools.sqlite"))
      .expect("the owner writes the library");
    for (position, tool) in tools.iter().enumerate() {
      library.put_geometry(&tool.geometry).expect("geometry");
      library.put_cutting_data(&tool.cutting).expect("cutting");
      library
        .link(
          &format!("link-{position}"),
          &tool.geometry.id,
          &tool.cutting.id,
          None,
          None,
        )
        .expect("link");
    }
  }

  #[test]
  fn tool_tree_of_an_empty_library_reports_no_groups() {
    let dir = library_dir("tool-tree-empty");
    let rt = runtime_with_data_dir(&dir);

    // No library file yet. Reading a library must not create one, so the tree is empty rather than
    // an error and the file is still absent afterwards.
    let dto = tool_tree_impl(&rt).expect("tree");
    assert_eq!(dto.schema, "tool-tree@1");
    assert!(dto.groups.is_empty());
    assert!(
      fs::metadata(dir.join("tools.sqlite")).is_err(),
      "a read command never creates the library it reads"
    );
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({ "schema": "tool-tree@1", "groups": [] })
    );

    // A library that exists and holds nothing reads the same way: empty groups, no invented heading.
    seed_library(&dir, &[]);
    assert_eq!(
      serde_json::to_value(tool_tree_impl(&rt).expect("tree")).expect("json"),
      serde_json::json!({ "schema": "tool-tree@1", "groups": [] })
    );

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_tree_groups_tools_by_kind_with_a_count_and_a_derived_meta() {
    let dir = library_dir("tool-tree");

    let mut flat_one = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat_one.geometry.num_flutes = Some(1);

    let mut flat_two = library_tool(
      "flat-2",
      "Flat 2.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(2),
    );
    flat_two.geometry.diameter = Some(Length::from_mm(2.0));
    flat_two.geometry.num_flutes = Some(2);

    // A record the library holds without a number and without a flute count: both are published as
    // absent, a `null` number and a dash meta, never as an invented zero.
    let mut flat_bare = library_tool(
      "flat-bare",
      "End mill 3.175 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      None,
    );
    flat_bare.geometry.diameter = Some(Length::from_mm(3.175));
    flat_bare.geometry.num_flutes = None;

    let mut drill = library_tool(
      "drill-08",
      "Drill 0.8 mm",
      cam_store::tools::ToolKind::Drill,
      Some(4),
    );
    drill.geometry.diameter = Some(Length::from_mm(0.8));
    drill.geometry.included_angle = Some(cam_units::Angle::from_degrees(118.0));

    let mut vbit = library_tool(
      "vbit-30",
      "V-bit 30°",
      cam_store::tools::ToolKind::VBit,
      Some(6),
    );
    vbit.geometry.included_angle = Some(cam_units::Angle::from_degrees(30.0));
    vbit.geometry.flat_diameter = Some(Length::from_mm(0.1));

    seed_library(&dir, &[flat_one, flat_two, flat_bare, drill, vbit]);
    let rt = runtime_with_data_dir(&dir);

    let dto = tool_tree_impl(&rt).expect("tree");
    assert_eq!(dto.schema, "tool-tree@1");
    assert_eq!(dto.groups.len(), 3, "one group per kind the library holds");
    assert_eq!(dto.groups[0].count, 3);
    assert_eq!(dto.groups[1].count, 1);
    assert_eq!(dto.groups[2].count, 1);

    // The payload as the frontend receives it: every key, the group order the library's own order
    // produces, and the meta of each kind derived from the record instead of a per-kind constant.
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({
        "schema": "tool-tree@1",
        "groups": [
          {
            "kind": "flat-end-mill",
            "label": "Flat end mill",
            "count": 3,
            "tools": [
              { "id": "flat-1", "number": 1, "name": "Flat 1.0 mm", "meta": "1F" },
              { "id": "flat-2", "number": 2, "name": "Flat 2.0 mm", "meta": "2F" },
              { "id": "flat-bare", "number": null, "name": "End mill 3.175 mm", "meta": "—" }
            ]
          },
          {
            "kind": "drill",
            "label": "Drill",
            "count": 1,
            "tools": [
              { "id": "drill-08", "number": 4, "name": "Drill 0.8 mm", "meta": "118°" }
            ]
          },
          {
            "kind": "v-bit",
            "label": "V-bit",
            "count": 1,
            "tools": [
              { "id": "vbit-30", "number": 6, "name": "V-bit 30°", "meta": "0.1" }
            ]
          }
        ]
      })
    );

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_detail_reports_the_geometry_and_feeds_the_library_holds() {
    let dir = library_dir("tool-detail");

    let mut flat = library_tool(
      "flat-1",
      "End mill 1.0 mm - 3.175 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(22),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.num_flutes = Some(1);
    flat.geometry.flute_length = Some(Length::from_mm(8.0));
    flat.geometry.shank_diameter = Some(Length::from_mm(3.175));
    flat.geometry.overall_length = Some(Length::from_mm(38.0));
    flat.cutting.spindle_speed = Some(18_000);
    flat.cutting.feed_rate = Some(800.0);
    flat.cutting.plunge_rate = Some(200.0);
    flat.cutting.stepover = Some(Length::from_mm(0.4));

    let mut drill = library_tool(
      "drill-08",
      "Drill 0.8 mm",
      cam_store::tools::ToolKind::Drill,
      Some(4),
    );
    drill.geometry.diameter = Some(Length::from_mm(0.8));
    drill.geometry.included_angle = Some(cam_units::Angle::from_degrees(118.0));

    seed_library(&dir, &[flat, drill]);
    let rt = runtime_with_data_dir(&dir);

    let dto = tool_detail_impl(&rt, "flat-1")
      .expect("the query runs")
      .expect("the library holds flat-1");
    assert_eq!(dto.schema, "tool-detail@1");
    assert_eq!(dto.number, Some(22));

    // The payload as the frontend receives it. `stepoverPercent` is an explicit absence: the model
    // stores a stepover as a length in millimetres and holds no percentage, so no percentage is
    // published for the page to echo as if the library had said it.
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({
        "schema": "tool-detail@1",
        "id": "flat-1",
        "name": "End mill 1.0 mm - 3.175 mm",
        "kind": "flat-end-mill",
        "kindLabel": "Flat end mill",
        "number": 22,
        "diameterMm": 1.0,
        "flutes": 1,
        "cutLengthMm": 8.0,
        "shankMm": 3.175,
        "overallLengthMm": 38.0,
        "includedAngleDeg": null,
        "flatDiameterMm": null,
        "tipRadiusMm": null,
        "spindleRpm": 18000,
        "cutFeedMmPerMin": 800.0,
        "plungeFeedMmPerMin": 200.0,
        "stepoverMm": 0.4,
        "stepoverPercent": null
      })
    );

    // The lookup resolves the tool the caller named, not its neighbour, and a drill's own numbers
    // read back where a mill's are absent.
    let drill = tool_detail_impl(&rt, "drill-08")
      .expect("the query runs")
      .expect("the library holds drill-08");
    assert_eq!(drill.kind, "drill");
    assert_eq!(drill.included_angle_deg, Some(118.0));
    assert_eq!(drill.flutes, Some(1));
    assert_eq!(drill.cut_feed_mm_per_min, None);
    assert_eq!(drill.stepover_mm, None);

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_detail_of_a_tool_the_library_does_not_hold_is_absent() {
    let dir = library_dir("tool-detail-missing");
    seed_library(
      &dir,
      &[library_tool(
        "flat-1",
        "Flat 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(1),
      )],
    );
    let rt = runtime_with_data_dir(&dir);

    // A selection the library no longer holds is an absence, not a made-up empty tool.
    let dto = tool_detail_impl(&rt, "no-such-tool").expect("the query runs");
    assert_eq!(dto, None);
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!(null)
    );

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_detail_reports_tip_radius_when_present_and_absent_when_missing() {
    let dir = library_dir("tool-detail-tip-radius");

    let mut ball = library_tool(
      "ball-1",
      "Ball 1.0 mm",
      cam_store::tools::ToolKind::BallNose,
      Some(10),
    );
    ball.geometry.diameter = Some(Length::from_mm(1.0));
    ball.geometry.tip_radius = Some(Length::from_mm(0.5));

    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(11),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.tip_radius = None;

    seed_library(&dir, &[ball, flat]);
    let rt = runtime_with_data_dir(&dir);

    let ball_dto = tool_detail_impl(&rt, "ball-1")
      .expect("the query runs")
      .expect("the library holds ball-1");
    assert_eq!(ball_dto.tip_radius_mm, Some(0.5));
    assert_eq!(
      serde_json::to_value(&ball_dto)
        .expect("json")
        .get("tipRadiusMm")
        .cloned(),
      Some(serde_json::json!(0.5))
    );

    let flat_dto = tool_detail_impl(&rt, "flat-1")
      .expect("the query runs")
      .expect("the library holds flat-1");
    assert_eq!(flat_dto.tip_radius_mm, None);
    assert_eq!(
      serde_json::to_value(&flat_dto)
        .expect("json")
        .get("tipRadiusMm")
        .cloned(),
      Some(serde_json::json!(null))
    );

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_writes_the_editable_fields_and_the_change_lands() {
    let dir = library_dir("tool-save");

    // S10's editor: `Name`, `Number` and `Flutes` are inputs; the geometry's other numbers and all
    // of `Feeds & speeds` are read-only rows. The seed holds every one of them so the save can be
    // proved to leave them alone.
    let mut flat = library_tool(
      "flat-22",
      "End mill 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(22),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.num_flutes = Some(1);
    flat.geometry.flute_length = Some(Length::from_mm(8.0));
    flat.geometry.shank_diameter = Some(Length::from_mm(3.175));
    flat.geometry.overall_length = Some(Length::from_mm(38.0));
    flat.cutting.spindle_speed = Some(18_000);
    flat.cutting.feed_rate = Some(800.0);
    flat.cutting.plunge_rate = Some(200.0);
    flat.cutting.stepover = Some(Length::from_mm(0.4));
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);

    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-22".to_string(),
        name: "End mill 1.0 mm - 3.175 mm".to_string(),
        number: Some(7),
        flutes: Some(3),
        kind: None,
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("the store accepts an edited tool");

    // The payload as the frontend receives it: the record it now holds, reusing the detail contract
    // the page already reads. The read-only fields are the ones the library held, untouched.
    assert_eq!(
      serde_json::to_value(&saved).expect("json"),
      serde_json::json!({
        "schema": "tool-detail@1",
        "id": "flat-22",
        "name": "End mill 1.0 mm - 3.175 mm",
        "kind": "flat-end-mill",
        "kindLabel": "Flat end mill",
        "number": 7,
        "diameterMm": 1.0,
        "flutes": 3,
        "cutLengthMm": 8.0,
        "shankMm": 3.175,
        "overallLengthMm": 38.0,
        "includedAngleDeg": null,
        "flatDiameterMm": null,
        "tipRadiusMm": null,
        "spindleRpm": 18000,
        "cutFeedMmPerMin": 800.0,
        "plungeFeedMmPerMin": 200.0,
        "stepoverMm": 0.4,
        "stepoverPercent": null
      })
    );

    // The persisted effect, read back through T1's own read command: the three editable fields
    // changed and the read-only ones did not move.
    let read_back = tool_detail_impl(&rt, "flat-22")
      .expect("the query runs")
      .expect("the library still holds flat-22");
    assert_eq!(read_back.name, "End mill 1.0 mm - 3.175 mm");
    assert_eq!(read_back.number, Some(7));
    assert_eq!(read_back.flutes, Some(3));
    assert_eq!(read_back.diameter_mm, Some(1.0));
    assert_eq!(read_back.cut_length_mm, Some(8.0));
    assert_eq!(read_back.shank_mm, Some(3.175));
    assert_eq!(read_back.overall_length_mm, Some(38.0));
    assert_eq!(read_back.spindle_rpm, Some(18_000));
    assert_eq!(read_back.cut_feed_mm_per_min, Some(800.0));
    assert_eq!(read_back.plunge_feed_mm_per_min, Some(200.0));
    assert_eq!(read_back.stepover_mm, Some(0.4));

    // The tree reads the saved name and number too, so the master list and the detail agree.
    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups.len(), 1);
    assert_eq!(tree.groups[0].tools[0].name, "End mill 1.0 mm - 3.175 mm");
    assert_eq!(tree.groups[0].tools[0].number, Some(7));

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_create_writes_a_new_tool_and_returns_it() {
    let dir = library_dir("tool-create");
    let rt = runtime_with_data_dir(&dir);
    let path = dir.join("tools.sqlite");
    assert!(
      fs::metadata(&path).is_err(),
      "nothing has written the library yet"
    );

    let created = tool_library_create_impl(
      &rt,
      ToolCreateRequest {
        name: "End mill 1.0 mm".to_string(),
      },
    )
    .expect("the store accepts a new tool");

    // The created record, so the page can select it: the store's own `new_tool` starting point, with
    // the number the store's `next_tool_number` picks and no invented feeds.
    assert_eq!(
      serde_json::to_value(&created).expect("json"),
      serde_json::json!({
        "schema": "tool-detail@1",
        "id": "tool-1",
        "name": "End mill 1.0 mm",
        "kind": "flat-end-mill",
        "kindLabel": "Flat end mill",
        "number": 1,
        "diameterMm": 6.0,
        "flutes": 2,
        "cutLengthMm": null,
        "shankMm": null,
        "overallLengthMm": null,
        "includedAngleDeg": null,
        "flatDiameterMm": null,
        "tipRadiusMm": null,
        "spindleRpm": null,
        "cutFeedMmPerMin": null,
        "plungeFeedMmPerMin": null,
        "stepoverMm": null,
        "stepoverPercent": null
      })
    );

    // The write path is the one place a command may create the library, and it did.
    assert!(
      fs::metadata(&path).is_ok(),
      "the write command created the library"
    );

    // The persisted effect, read back through the read commands.
    let read_back = tool_detail_impl(&rt, "tool-1")
      .expect("the query runs")
      .expect("the library holds the created tool");
    assert_eq!(read_back.name, "End mill 1.0 mm");
    assert_eq!(read_back.number, Some(1));
    assert_eq!(read_back.flutes, Some(2));
    assert_eq!(
      serde_json::to_value(&tool_tree_impl(&rt).expect("tree")).expect("json"),
      serde_json::json!({
        "schema": "tool-tree@1",
        "groups": [{
          "kind": "flat-end-mill",
          "label": "Flat end mill",
          "count": 1,
          "tools": [{ "id": "tool-1", "number": 1, "name": "End mill 1.0 mm", "meta": "2F" }]
        }]
      })
    );

    // A second `New` gets the next free identity and number rather than overwriting the first.
    let second = tool_library_create_impl(
      &rt,
      ToolCreateRequest {
        name: "End mill 2.0 mm".to_string(),
      },
    )
    .expect("the store accepts a second tool");
    assert_eq!(second.id, "tool-2");
    assert_eq!(second.number, Some(2));
    assert_eq!(tool_tree_impl(&rt).expect("tree").groups[0].count, 2);

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_refusal_is_structured_and_leaves_the_library_untouched() {
    let dir = library_dir("tool-save-refused");
    seed_library(
      &dir,
      &[library_tool(
        "flat-22",
        "End mill 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(22),
      )],
    );
    let rt = runtime_with_data_dir(&dir);
    let path = dir.join("tools.sqlite");
    let before = fs::read(&path).expect("the seeded library reads");

    // A tool number of zero is one of the store's own refusals. The command maps it to a stable code
    // and carries the store's sentence, which is the only wording of the rule.
    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-22".to_string(),
        name: "End mill 1.0 mm".to_string(),
        number: Some(0),
        flutes: Some(1),
        kind: None,
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("T0 is refused by the store");
    assert_eq!(err.code, "tool_invalid");
    assert_eq!(
      serde_json::to_value(&err).expect("json"),
      serde_json::json!({
        "code": "tool_invalid",
        "message": "A tool number has to be at least 1, because no program uses T0."
      })
    );

    // A cleared `Flutes` box is the same gate, not a second copy of it.
    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-22".to_string(),
        name: "End mill 1.0 mm".to_string(),
        number: Some(22),
        flutes: Some(0),
        kind: None,
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("a tool with no cuts is refused by the store");
    assert_eq!(err.code, "tool_invalid");
    assert_eq!(
      err.message,
      "A tool needs at least one cut, because a tool with none cannot cut."
    );

    // The rejected write left the library file byte-for-byte as it was, and the read command agrees.
    assert_eq!(
      fs::read(&path).expect("the library still reads"),
      before,
      "a refused save never writes the library"
    );
    let read_back = tool_detail_impl(&rt, "flat-22")
      .expect("the query runs")
      .expect("the library still holds flat-22");
    assert_eq!(read_back.name, "End mill 1.0 mm");
    assert_eq!(read_back.number, Some(22));
    assert_eq!(read_back.flutes, Some(1));

    // The payload carries only the editable fields by construction, so a caller cannot even express
    // a change to a read-only one such as `Diameter` or to the absent `stepoverPercent`.
    let forged = serde_json::json!({
      "id": "flat-22",
      "name": "End mill 1.0 mm",
      "number": 22,
      "flutes": 1,
      "diameterMm": 9.9,
      "stepoverPercent": 40.0
    });
    assert!(
      serde_json::from_value::<ToolSaveRequest>(forged).is_err(),
      "a save payload names the editable fields and nothing else"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_of_a_tool_the_library_does_not_hold_is_an_absent_target() {
    let dir = library_dir("tool-save-missing");
    seed_library(
      &dir,
      &[library_tool(
        "flat-1",
        "Flat 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(1),
      )],
    );
    let rt = runtime_with_data_dir(&dir);

    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "no-such-tool".to_string(),
        name: "x".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: None,
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("a save names a tool the library holds");
    assert_eq!(
      serde_json::to_value(&err).expect("json"),
      serde_json::json!({
        "code": "tool_not_found",
        "message": "the tool library holds no tool with id no-such-tool, so nothing was saved"
      })
    );

    // The library is unchanged: the tool the payload did not name is the only one it holds.
    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups.len(), 1);
    assert_eq!(tree.groups[0].count, 1);
    assert_eq!(tree.groups[0].tools[0].id, "flat-1");

    let _ = fs::remove_dir_all(&dir);
  }

  /// The lock-before-read property, proved structurally instead of through elapsed time.
  ///
  /// A `try_lock()` that fails *inside* the critical section can only fail because the section really
  /// holds the same static: no sleep, no thread, no timeout, and therefore no scheduling assumption
  /// that a lock-less implementation could slip through. This is the proof the previous timing test
  /// only approximated.
  #[test]
  fn with_tool_library_write_runs_its_body_while_the_write_lock_is_held() {
    let free = with_tool_library_write(|_lock| {
      let probe = TOOL_LIBRARY_WRITE.try_lock();
      let free = probe.is_ok();
      drop(probe);
      Ok::<bool, CommandErrorDto>(free)
    })
    .expect("the write lock is free");
    assert!(
      !free,
      "the tool library critical section ran without the write lock"
    );
  }

  /// A save reads the library inside the critical section, which is where the lost update lived.
  ///
  /// The body is entered through the same function the command uses and cannot re-take the lock, so it
  /// runs while the process-wide guard is held; the read it merges into then sees the library as it
  /// stands, and the field the payload cannot name keeps its stored value.
  #[test]
  fn tool_library_save_reads_the_library_under_the_write_lock() {
    let dir = library_dir("tool-lock-save");
    let mut flat = library_tool(
      "flat-22",
      "End mill 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(22),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);

    let saved = with_tool_library_write(|lock| {
      let probe = TOOL_LIBRARY_WRITE.try_lock();
      let free = probe.is_ok();
      drop(probe);
      assert!(!free, "a save read the library outside the write lock");
      save_tool_under_write_lock(
        lock,
        &rt,
        ToolSaveRequest {
          id: "flat-22".to_string(),
          name: "End mill 1.0 mm - 3.175 mm".to_string(),
          number: Some(7),
          flutes: Some(3),
                kind: None,
                diameter_mm: None,
                cut_length_mm: None,
                shank_mm: None,
                overall_length_mm: None,
                included_angle_deg: None,
                flat_diameter_mm: None,
                tip_radius_mm: None,
      },
      )
    })
    .expect("the save runs under the lock");

    assert_eq!(saved.name, "End mill 1.0 mm - 3.175 mm");
    assert_eq!(saved.number, Some(7));
    assert_eq!(saved.flutes, Some(3));
    // The read happened under the lock, so the write merged into the stored record rather than into a
    // stale snapshot: the diameter the payload cannot name is the one the library holds.
    assert_eq!(saved.diameter_mm, Some(1.0));
    let read_back = tool_detail_impl(&rt, "flat-22")
      .expect("the query runs")
      .expect("the library still holds flat-22");
    assert_eq!(read_back.diameter_mm, Some(1.0));
    assert_eq!(read_back.name, "End mill 1.0 mm - 3.175 mm");

    let _ = fs::remove_dir_all(&dir);
  }

  /// A create derives its id and its number from a snapshot it reads inside the critical section.
  ///
  /// Same deterministic mechanism as the save: the body is entered through
  /// [`with_tool_library_write`], so it cannot run without the process-wide guard, and the probe shows
  /// the guard is the one this section holds rather than a second lock invented for the test.
  #[test]
  fn tool_library_create_reads_the_library_under_the_write_lock() {
    let dir = library_dir("tool-lock-create");
    seed_library(
      &dir,
      &[library_tool(
        "tool-1",
        "Flat 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(1),
      )],
    );
    let rt = runtime_with_data_dir(&dir);

    let created = with_tool_library_write(|lock| {
      let probe = TOOL_LIBRARY_WRITE.try_lock();
      let free = probe.is_ok();
      drop(probe);
      assert!(!free, "a create read the library outside the write lock");
      create_tool_under_write_lock(
        lock,
        &rt,
        ToolCreateRequest {
          name: "End mill 3.0 mm".to_string(),
        },
      )
    })
    .expect("the store accepts the new tool");

    // The seeded tool owns `tool-1` and number 1, so a create that read the library under the lock
    // takes the next free identity instead of colliding with it.
    assert_eq!(created.id, "tool-2");
    assert_eq!(created.number, Some(2));
    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups[0].count, 2);
    let numbers: Vec<Option<u32>> = tree.groups[0].tools.iter().map(|row| row.number).collect();
    assert_eq!(numbers, vec![Some(1), Some(2)]);

    let _ = fs::remove_dir_all(&dir);
  }

  /// A read failure keeps the read code and a write that cannot even open the library keeps the write
  /// code, so a caller that distinguishes them is never told a read went wrong as a write.
  #[test]
  fn tool_library_read_and_write_failures_keep_their_own_codes() {
    // The read side is the one mapping every read of the library uses, so the create path cannot
    // answer a read failure under the write-specific code.
    let read = tool_library_read_error(cam_store::StoreError::ToolLibrary {
      path: "tools.sqlite".to_string(),
      reason: "it is in WAL journal mode".to_string(),
    });
    assert_eq!(
      serde_json::to_value(&read).expect("json"),
      serde_json::json!({
        "code": "tool_library_unreadable",
        "message": "tool library tools.sqlite cannot be used: it is in WAL journal mode"
      })
    );

    // The write side, through the command: a file the write path cannot open as a library is a write
    // failure, and it keeps the write-specific code.
    let dir = library_dir("tool-create-unwritable");
    fs::write(dir.join("tools.sqlite"), b"this is not a tool library").expect("seed the bad file");
    let rt = runtime_with_data_dir(&dir);
    let err = tool_library_create_impl(
      &rt,
      ToolCreateRequest {
        name: "End mill 1.0 mm".to_string(),
      },
    )
    .expect_err("a file that is not a library cannot be written");
    assert_eq!(err.code, "tool_library_unwritable");
    assert!(
      err.message.contains("tools.sqlite"),
      "the write failure names the library: {}",
      err.message
    );

    let _ = fs::remove_dir_all(&dir);
  }

  /// Two creates in sequence keep distinct ids and distinct numbers, and neither overwrites the other.
  #[test]
  fn two_creates_in_sequence_cannot_share_an_id_or_a_number() {
    let dir = library_dir("tool-create-sequence");
    let rt = runtime_with_data_dir(&dir);

    let first = tool_library_create_impl(
      &rt,
      ToolCreateRequest {
        name: "End mill 1.0 mm".to_string(),
      },
    )
    .expect("the store accepts the first tool");
    let second = tool_library_create_impl(
      &rt,
      ToolCreateRequest {
        name: "End mill 2.0 mm".to_string(),
      },
    )
    .expect("the store accepts the second tool");

    assert_ne!(first.id, second.id);
    assert_ne!(first.number, second.number);
    assert!(first.number.is_some() && second.number.is_some());
    // Both records are still there: a create that reused an identity would have replaced one.
    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups.len(), 1);
    assert_eq!(tree.groups[0].count, 2);
    let ids: Vec<&str> = tree.groups[0]
      .tools
      .iter()
      .map(|row| row.id.as_str())
      .collect();
    assert_eq!(ids, vec![first.id.as_str(), second.id.as_str()]);
    let numbers: Vec<Option<u32>> = tree.groups[0].tools.iter().map(|row| row.number).collect();
    assert_eq!(numbers, vec![first.number, second.number]);

    let _ = fs::remove_dir_all(&dir);
  }

  /// A create derives its id and its number from the library as it stands, so a number already taken
  /// by a tool of another id is stepped over instead of being handed to the new tool.
  #[test]
  fn tool_library_create_never_takes_a_number_the_library_already_uses() {
    let dir = library_dir("tool-create-numbers");
    seed_library(
      &dir,
      &[
        library_tool(
          "tool-1",
          "Flat 1.0 mm",
          cam_store::tools::ToolKind::FlatEndMill,
          Some(1),
        ),
        library_tool(
          "tool-2",
          "Flat 2.0 mm",
          cam_store::tools::ToolKind::FlatEndMill,
          Some(3),
        ),
      ],
    );
    let rt = runtime_with_data_dir(&dir);

    let created = tool_library_create_impl(
      &rt,
      ToolCreateRequest {
        name: "End mill 3.0 mm".to_string(),
      },
    )
    .expect("the store accepts the new tool");

    // The ids `tool-1`/`tool-2` and the numbers 1 and 3 are taken, so the new tool gets the lowest
    // free number, 2, and the next free id.
    assert_eq!(created.id, "tool-3");
    assert_eq!(created.number, Some(2));
    // Nothing was overwritten: three tools are in the library, the two seeded ones untouched.
    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups[0].count, 3);
    let numbers: Vec<Option<u32>> = tree.groups[0].tools.iter().map(|row| row.number).collect();
    assert_eq!(numbers, vec![Some(1), Some(3), Some(2)]);
    let created_row = tree.groups[0]
      .tools
      .iter()
      .find(|row| row.id == "tool-3")
      .expect("the created tool is listed");
    assert_eq!(created_row.number, Some(2));
    let seeded = tool_detail_impl(&rt, "tool-1")
      .expect("the query runs")
      .expect("tool-1 is still there");
    assert_eq!(seeded.number, Some(1));
    assert_eq!(seeded.name, "Flat 1.0 mm");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_duplicate_copies_a_tool_with_a_fresh_id_and_number() {
    let dir = library_dir("tool-duplicate");
    seed_library(
      &dir,
      &[library_tool(
        "flat-22",
        "End mill 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(22),
      )],
    );
    let rt = runtime_with_data_dir(&dir);

    let copy = tool_library_duplicate_impl(
      &rt,
      ToolDuplicateRequest {
        id: "flat-22".to_string(),
      },
    )
    .expect("the store accepts the duplicate");

    assert_ne!(copy.id, "flat-22");
    assert_ne!(copy.number, Some(22));
    assert_eq!(copy.name, "End mill 1.0 mm (copy)");
    assert_eq!(copy.kind, "flat-end-mill");
    assert_eq!(copy.diameter_mm, Some(1.0));
    assert_eq!(copy.flutes, Some(1));

    // The original is unchanged.
    let original = tool_detail_impl(&rt, "flat-22")
      .expect("query")
      .expect("original still there");
    assert_eq!(original.name, "End mill 1.0 mm");
    assert_eq!(original.number, Some(22));

    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups[0].count, 2);
    let ids: Vec<&str> = tree.groups[0].tools.iter().map(|r| r.id.as_str()).collect();
    assert!(ids.contains(&"flat-22"));
    assert!(ids.contains(&copy.id.as_str()));

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_kinds_returns_all_seven_in_catalogue_order() {
    let kinds = tool_kinds_impl();
    let slugs: Vec<&str> = kinds.iter().map(|k| k.slug.as_str()).collect();
    let labels: Vec<&str> = kinds.iter().map(|k| k.label.as_str()).collect();
    assert_eq!(
      slugs,
      vec![
        "flat-end-mill",
        "ball-nose",
        "corner-radius",
        "v-bit",
        "engraving",
        "drill",
        "isolation-mill"
      ]
    );
    assert_eq!(
      labels,
      vec![
        "Flat end mill",
        "Ball nose",
        "Corner radius",
        "V-bit",
        "Engraving",
        "Drill",
        "Isolation mill"
      ]
    );
    assert!(kinds.iter().all(|k| k.schema == "tool-kind@1"));
  }

  #[test]
  fn tool_library_save_kind_change_ball_nose_derives_radius_and_refuses_without_diameter() {
    let dir = library_dir("tool-save-kind-ball-radius");
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.tip_radius = Some(Length::from_mm(3.0)); // wrong for 1.0 mm; must be overwritten
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);

    let _saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: Some("ball-nose".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("ball-nose derives radius from diameter");
    let library = cam_store::tools::ToolLibrary::open(dir.join("tools.sqlite")).expect("open");
    let tools = library.tools().expect("tools");
    let stored = cam_store::tools::stored_tool_for_id(&tools, "flat-1").expect("stored");
    assert_eq!(stored.geometry.tip_radius.map(|length| length.mm()), Some(0.5));

    // No diameter => refuse, no write.
    let dir2 = library_dir("tool-save-kind-ball-no-diameter");
    let mut no_diameter = library_tool(
      "flat-2",
      "Flat no diameter",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(2),
    );
    no_diameter.geometry.diameter = None;
    seed_library(&dir2, &[no_diameter]);
    let rt2 = runtime_with_data_dir(&dir2);
    let before = fs::read(dir2.join("tools.sqlite")).expect("seeded");
    let err = tool_library_save_impl(
      &rt2,
      ToolSaveRequest {
        id: "flat-2".to_string(),
        name: "Flat no diameter".to_string(),
        number: Some(2),
        flutes: Some(1),
        kind: Some("ball-nose".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("ball-nose without diameter must be refused");
    assert_eq!(err.code, "tool_invalid");
    let after = fs::read(dir2.join("tools.sqlite")).expect("still there");
    assert_eq!(before, after);
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir2);
  }

  #[test]
  fn tool_library_save_kind_change_vbit_incompatible_flat_diameter_is_refused_and_writes_nothing() {
    let dir = library_dir("tool-save-kind-vbit-incompatible");
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.flat_diameter = Some(Length::from_mm(1.0));
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");

    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: Some("v-bit".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("v-bit flat diameter >= diameter must be refused");
    assert_eq!(err.code, "tool_invalid");
    let after = fs::read(dir.join("tools.sqlite")).expect("still there");
    assert_eq!(before, after, "refused kind change writes nothing");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_corner_radius_rejects_incompatible_catalogue_default() {
    let dir = library_dir("tool-save-kind-corner-incompatible");
    let mut flat = library_tool(
      "flat-03",
      "Flat 0.3 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(3),
    );
    flat.geometry.diameter = Some(Length::from_mm(0.3));
    flat.geometry.tip_radius = None;
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");

    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-03".to_string(),
        name: "Flat 0.3 mm".to_string(),
        number: Some(3),
        flutes: Some(1),
        kind: Some("corner-radius".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("catalogue corner radius exceeds half diameter for 0.3mm tool");
    assert_eq!(err.code, "tool_invalid");
    let after = fs::read(dir.join("tools.sqlite")).expect("still there");
    assert_eq!(before, after, "refused kind change writes nothing");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_reseeds_angle_across_round_trip() {
    let dir = library_dir("tool-save-kind-round-trip");
    let mut drill = library_tool(
      "drill-1",
      "Drill 1.0 mm",
      cam_store::tools::ToolKind::Drill,
      Some(7),
    );
    drill.geometry.diameter = Some(Length::from_mm(1.0));
    drill.geometry.included_angle = Some(cam_units::Angle::from_degrees(118.0));
    drill.geometry.flat_diameter = None;
    seed_library(&dir, &[drill]);
    let rt = runtime_with_data_dir(&dir);

    // drill -> flat-end-mill: angle kept (not cleared)
    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "drill-1".to_string(),
        name: "Drill 1.0 mm".to_string(),
        number: Some(7),
        flutes: Some(1),
        kind: Some("flat-end-mill".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("switch to flat-end-mill");
    assert_eq!(saved.kind, "flat-end-mill");
    assert_eq!(saved.included_angle_deg, Some(118.0));

    // flat-end-mill -> v-bit: the angle is re-seeded from the target kind (S15), and the missing
    // flat diameter is filled from the catalogue.
    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "drill-1".to_string(),
        name: "Drill 1.0 mm".to_string(),
        number: Some(7),
        flutes: Some(1),
        kind: Some("v-bit".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("switch to v-bit");
    assert_eq!(saved.kind, "v-bit");
    assert_eq!(saved.included_angle_deg, Some(90.0), "v-bit angle comes from the target kind");
    assert_eq!(saved.flat_diameter_mm, Some(0.2), "missing v-bit flat diameter filled from catalogue");

    // round trip back to drill re-seeds the drill's angle
    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "drill-1".to_string(),
        name: "Drill 1.0 mm".to_string(),
        number: Some(7),
        flutes: Some(1),
        kind: Some("drill".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("switch back to drill");
    assert_eq!(saved.kind, "drill");
    assert_eq!(saved.included_angle_deg, Some(118.0));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_reseeds_vbit_angle_from_target_kind() {
    let dir = library_dir("tool-save-vbit-angle-reseed");
    let mut drill = library_tool(
      "drill-1",
      "Drill 1.0 mm",
      cam_store::tools::ToolKind::Drill,
      Some(7),
    );
    drill.geometry.diameter = Some(Length::from_mm(1.0));
    drill.geometry.included_angle = Some(cam_units::Angle::from_degrees(118.0));
    drill.geometry.flat_diameter = None;
    seed_library(&dir, &[drill]);
    let rt = runtime_with_data_dir(&dir);

    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "drill-1".to_string(),
        name: "Drill 1.0 mm".to_string(),
        number: Some(7),
        flutes: Some(2),
        kind: Some("v-bit".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("switch drill to v-bit");
    assert_eq!(saved.kind, "v-bit");
    assert_eq!(
      saved.included_angle_deg,
      Some(90.0),
      "a v-bit takes the v-bit catalogue angle, not the drill's 118°"
    );

    let read_back = tool_detail_impl(&rt, "drill-1").expect("query").expect("exists");
    assert_eq!(read_back.included_angle_deg, Some(90.0));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_explicit_angle_wins_over_reseed() {
    let dir = library_dir("tool-save-vbit-angle-explicit");
    let mut drill = library_tool(
      "drill-1",
      "Drill 1.0 mm",
      cam_store::tools::ToolKind::Drill,
      Some(7),
    );
    drill.geometry.diameter = Some(Length::from_mm(1.0));
    drill.geometry.included_angle = Some(cam_units::Angle::from_degrees(118.0));
    drill.geometry.flat_diameter = None;
    seed_library(&dir, &[drill]);
    let rt = runtime_with_data_dir(&dir);

    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "drill-1".to_string(),
        name: "Drill 1.0 mm".to_string(),
        number: Some(7),
        flutes: Some(2),
        kind: Some("v-bit".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: Some(Some(45.0)),
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("explicit angle beats the re-seeded default");
    assert_eq!(saved.kind, "v-bit");
    assert_eq!(saved.included_angle_deg, Some(45.0));

    let read_back = tool_detail_impl(&rt, "drill-1").expect("query").expect("exists");
    assert_eq!(read_back.included_angle_deg, Some(45.0));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_same_kind_keeps_a_persons_angle() {
    let dir = library_dir("tool-save-same-kind-angle");
    let mut vbit = library_tool(
      "vbit-1",
      "V-bit 60",
      cam_store::tools::ToolKind::VBit,
      Some(1),
    );
    vbit.geometry.diameter = Some(Length::from_mm(3.175));
    vbit.geometry.included_angle = Some(cam_units::Angle::from_degrees(60.0));
    vbit.geometry.flat_diameter = Some(Length::from_mm(0.2));
    seed_library(&dir, &[vbit]);
    let rt = runtime_with_data_dir(&dir);

    // The save path applies the kind it was sent on every save. Naming the kind the tool already
    // has must not re-seed the person's angle.
    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "vbit-1".to_string(),
        name: "V-bit 60 renamed".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: Some("v-bit".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("save without changing the kind");
    assert_eq!(saved.kind, "v-bit");
    assert_eq!(saved.included_angle_deg, Some(60.0), "same kind must not reset the angle");

    let read_back = tool_detail_impl(&rt, "vbit-1").expect("query").expect("exists");
    assert_eq!(read_back.included_angle_deg, Some(60.0));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_fills_missing_dependent_from_catalogue() {
    let dir = library_dir("tool-save-kind-defaults");
    // A 1.0 mm flat tool switched to ball-nose derives tip radius = diameter / 2 (S5).
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.tip_radius = None;
    flat.geometry.included_angle = None;
    flat.geometry.flat_diameter = None;
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);

    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: Some("ball-nose".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("ball-nose derives tip radius from diameter");
    assert_eq!(saved.kind, "ball-nose");
    assert_eq!(saved.diameter_mm, Some(1.0));
    assert_eq!(saved.flutes, Some(1));

    let library = cam_store::tools::ToolLibrary::open(dir.join("tools.sqlite")).expect("open");
    let tools = library.tools().expect("tools");
    let stored = cam_store::tools::stored_tool_for_id(&tools, "flat-1").expect("stored");
    assert_eq!(
      stored.geometry.tip_radius.map(|length| length.mm()),
      Some(0.5),
      "ball-nose tip radius must be derived as diameter/2, not copied from catalogue"
    );
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_refuses_invalid_result_and_writes_nothing() {
    let dir = library_dir("tool-save-kind-refusal-nowrite");
    seed_library(
      &dir,
      &[library_tool(
        "flat-2",
        "Flat 2.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(5),
      )],
    );
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");

    // flutes=0 is invalid; kind change must not persist a tool that fails validation.
    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-2".to_string(),
        name: "Flat 2.0 mm".to_string(),
        number: Some(5),
        flutes: Some(0),
        kind: Some("drill".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("invalid kind-changed tool must be refused");
    assert_eq!(err.code, "tool_invalid");

    let after = fs::read(dir.join("tools.sqlite")).expect("still there");
    assert_eq!(before, after, "refused kind change writes nothing");
    let read_back = tool_detail_impl(&rt, "flat-2").expect("query").expect("exists");
    assert_eq!(read_back.kind, "flat-end-mill");
    assert_eq!(read_back.flutes, Some(1));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_geometry_round_trips_and_absent_key_preserves() {
    let dir = library_dir("tool-save-geom-roundtrip");
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.flute_length = Some(Length::from_mm(5.0));
    flat.geometry.shank_diameter = Some(Length::from_mm(3.175));
    flat.geometry.overall_length = Some(Length::from_mm(38.0));
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);

    // Set some geometry keys; omit others (absent = no change).
    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(2),
        kind: None,
        diameter_mm: Some(Some(2.0)),
        cut_length_mm: Some(Some(10.0)),
        shank_mm: None,          // absent: keep existing
        overall_length_mm: None, // absent: keep existing
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("geometry save");

    assert_eq!(saved.diameter_mm, Some(2.0));
    assert_eq!(saved.cut_length_mm, Some(10.0));
    assert_eq!(saved.shank_mm, Some(3.175), "absent key must leave shank untouched");
    assert_eq!(saved.overall_length_mm, Some(38.0), "absent key must leave overall untouched");
    assert_eq!(saved.flutes, Some(2));

    // Persisted.
    let read_back = tool_detail_impl(&rt, "flat-1").expect("query").expect("exists");
    assert_eq!(read_back.diameter_mm, Some(2.0));
    assert_eq!(read_back.cut_length_mm, Some(10.0));
    assert_eq!(read_back.shank_mm, Some(3.175));
    assert_eq!(read_back.overall_length_mm, Some(38.0));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_geometry_explicit_null_clears_optional_field() {
    let dir = library_dir("tool-save-geom-clear");
    let mut vbit = library_tool(
      "vbit-1",
      "V-bit 30",
      cam_store::tools::ToolKind::VBit,
      Some(1),
    );
    vbit.geometry.diameter = Some(Length::from_mm(3.175));
    vbit.geometry.included_angle = Some(cam_units::Angle::from_degrees(30.0));
    vbit.geometry.flat_diameter = Some(Length::from_mm(0.2));
    vbit.geometry.flute_length = Some(Length::from_mm(10.0));
    seed_library(&dir, &[vbit]);
    let rt = runtime_with_data_dir(&dir);

    // Explicit null clears an optional field (tri-state: null != absent). cut_length is
    // genuinely optional for a v-bit; flat_diameter is not (S13 invariant).
    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "vbit-1".to_string(),
        name: "V-bit 30".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: None,
        diameter_mm: None,       // absent
        cut_length_mm: Some(None), // explicit null: clear
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None, // absent: keep 30
        flat_diameter_mm: None,   // absent: keep 0.2 (required by v-bit invariant)
        tip_radius_mm: None,
      },
    )
    .expect("clear cut length");

    assert_eq!(saved.cut_length_mm, None, "explicit null must clear cut_length");
    assert_eq!(saved.included_angle_deg, Some(30.0), "absent must not clear included_angle");
    assert_eq!(saved.flat_diameter_mm, Some(0.2), "absent must not clear flat_diameter");
    assert_eq!(saved.diameter_mm, Some(3.175));

    let read_back = tool_detail_impl(&rt, "vbit-1").expect("query").expect("exists");
    assert_eq!(read_back.cut_length_mm, None);
    assert_eq!(read_back.included_angle_deg, Some(30.0));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_explicit_geometry_survives_and_result_is_coherent() {
    let dir = library_dir("tool-save-geom-precedence");
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.included_angle = None;
    flat.geometry.flat_diameter = None;
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);

    // Outcome pin (S13): a kind change and explicit geometry sent in the same save produce a
    // coherent stored tool — the kind changes, the explicit values survive over kind defaults,
    // and an absent field (diameter) is preserved.
    //
    // This does NOT prove internal application order (kind-default fill before explicit overlay
    // vs. the reverse). `apply_kind_change` keeps dependents that are already present, so this
    // same end state would hold either way, and the save path re-derives a ball-nose radius from
    // the final diameter by design, so ordering is not observable from outside here.
    //
    // The safety property — a kind change plus explicit values that yield an incoherent final
    // tool is refused and writes nothing — is pinned by the refusal cases:
    // `tool_library_save_kind_change_refuses_invalid_result_and_writes_nothing`,
    // `tool_library_save_kind_change_vbit_rejects_explicit_flat_diameter_larger_than_diameter`,
    // `tool_library_save_kind_change_vbit_rejects_explicit_null_angle`, and
    // `tool_library_save_kind_change_ball_nose_rejects_explicit_tip_radius_not_half_diameter`.
    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: Some("v-bit".to_string()),
        diameter_mm: None, // absent, keep 1.0
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: Some(Some(45.0)),  // explicit beats catalogue default (90.0)
        flat_diameter_mm: Some(Some(0.15)),    // explicit beats catalogue default (0.2)
        tip_radius_mm: None,
      },
    )
    .expect("kind change + explicit geometry");

    assert_eq!(saved.kind, "v-bit");
    assert_eq!(saved.included_angle_deg, Some(45.0), "explicit angle must beat kind default");
    assert_eq!(saved.flat_diameter_mm, Some(0.15), "explicit flat diameter must beat kind default");
    assert_eq!(saved.diameter_mm, Some(1.0), "absent diameter preserved");

    let read_back = tool_detail_impl(&rt, "flat-1").expect("query").expect("exists");
    assert_eq!(read_back.included_angle_deg, Some(45.0));
    assert_eq!(read_back.flat_diameter_mm, Some(0.15));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_vbit_rejects_explicit_flat_diameter_larger_than_diameter() {
    // A (S13): kind=v-bit with an explicit flatDiameterMm that violates the invariant (>= diameter).
    // The explicit value overlays the kind default, but the FINAL tool must still satisfy the
    // v-bit invariant (0 < flat < diameter). Refused, library byte-identical, stored tool unchanged.
    let dir = library_dir("tool-save-vbit-flat-too-large");
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");

    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: Some("v-bit".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: Some(Some(90.0)),
        flat_diameter_mm: Some(Some(999.0)), // breaks 0 < flat < diameter
        tip_radius_mm: None,
      },
    )
    .expect_err("incoherent v-bit must be refused");

    assert_eq!(err.code, "tool_invalid");
    assert!(
      err.message.contains("flat diameter"),
      "message must name the flat-diameter invariant: {}",
      err.message
    );
    let after = fs::read(dir.join("tools.sqlite")).expect("still there");
    assert_eq!(before, after, "refused save must not write a single byte");
    let read_back = tool_detail_impl(&rt, "flat-1").expect("query").expect("exists");
    assert_eq!(read_back.kind, "flat-end-mill", "stored kind unchanged");
    assert_eq!(read_back.flat_diameter_mm, None, "stored flat diameter unchanged");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_vbit_rejects_explicit_null_angle() {
    // B (S13): kind=v-bit with explicit includedAngleDeg=null clears the angle, but v-bit requires
    // a present angle in (0, 180). The final tool is incoherent => refused, library byte-identical.
    let dir = library_dir("tool-save-vbit-null-angle");
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.included_angle = None;
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");

    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: Some("v-bit".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: Some(None), // explicit null clears the required angle
        flat_diameter_mm: Some(Some(0.1)),
        tip_radius_mm: None,
      },
    )
    .expect_err("v-bit with no angle must be refused");

    assert_eq!(err.code, "tool_invalid");
    assert!(
      err.message.contains("included angle") || err.message.contains("angle"),
      "message must name the missing-angle invariant: {}",
      err.message
    );
    let after = fs::read(dir.join("tools.sqlite")).expect("still there");
    assert_eq!(before, after, "refused save must not write a single byte");
    let read_back = tool_detail_impl(&rt, "flat-1").expect("query").expect("exists");
    assert_eq!(read_back.kind, "flat-end-mill", "stored kind unchanged");
    assert_eq!(read_back.included_angle_deg, None, "stored angle unchanged");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_change_ball_nose_rejects_explicit_tip_radius_not_half_diameter() {
    // C (S13): kind=ball-nose with an explicit tipRadiusMm that is not diameter/2. Ball-nose
    // radius is determined by diameter (= diameter/2). An explicit wrong radius is refused;
    // library byte-identical, stored tool unchanged.
    let dir = library_dir("tool-save-ballnose-bad-radius");
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.tip_radius = None;
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");

    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: Some("ball-nose".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: Some(Some(99.0)), // not diameter/2 (should be 0.5)
      },
    )
    .expect_err("ball nose with wrong radius must be refused");

    assert_eq!(err.code, "tool_invalid");
    assert!(
      err.message.contains("half the tool diameter") || err.message.contains("tip radius"),
      "message must name the ball-nose radius invariant: {}",
      err.message
    );
    let after = fs::read(dir.join("tools.sqlite")).expect("still there");
    assert_eq!(before, after, "refused save must not write a single byte");
    let read_back = tool_detail_impl(&rt, "flat-1").expect("query").expect("exists");
    assert_eq!(read_back.kind, "flat-end-mill", "stored kind unchanged");
    assert_eq!(read_back.tip_radius_mm, None, "stored tip radius unchanged");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_invalid_geometry_refused_and_writes_nothing() {
    let dir = library_dir("tool-save-geom-invalid");
    let mut flat = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");

    // Negative diameter is invalid; validate_tool must refuse and write nothing.
    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-1".to_string(),
        name: "Flat 1.0 mm".to_string(),
        number: Some(1),
        flutes: Some(1),
        kind: None,
        diameter_mm: Some(Some(-1.0)),
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("negative diameter must be refused");
    assert_eq!(err.code, "tool_invalid");

    let after = fs::read(dir.join("tools.sqlite")).expect("still there");
    assert_eq!(before, after, "refused invalid geometry writes nothing");
    let read_back = tool_detail_impl(&rt, "flat-1").expect("query").expect("exists");
    assert_eq!(read_back.diameter_mm, Some(1.0), "original diameter preserved");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_changes_kind_and_applies_defaults_atomically() {
    let dir = library_dir("tool-save-kind-vbit");
    let mut flat = library_tool(
      "flat-22",
      "End mill 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(22),
    );
    flat.geometry.diameter = Some(Length::from_mm(1.0));
    flat.geometry.num_flutes = Some(1);
    flat.geometry.flute_length = Some(Length::from_mm(8.0));
    flat.geometry.shank_diameter = Some(Length::from_mm(3.175));
    flat.geometry.overall_length = Some(Length::from_mm(38.0));
    flat.cutting.spindle_speed = Some(18_000);
    flat.cutting.feed_rate = Some(800.0);
    flat.cutting.plunge_rate = Some(200.0);
    flat.cutting.stepover = Some(Length::from_mm(0.4));
    seed_library(&dir, &[flat]);
    let rt = runtime_with_data_dir(&dir);

    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-22".to_string(),
        name: "End mill 1.0 mm".to_string(),
        number: Some(22),
        flutes: Some(1),
        kind: Some("v-bit".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("kind change is accepted");

    assert_eq!(saved.kind, "v-bit");
    assert_eq!(saved.kind_label, "V-bit");
    // V-bit defaults from factory catalogue include included_angle and flat_diameter.
    assert!(saved.included_angle_deg.is_some(), "v-bit must have included angle");
    assert!(saved.flat_diameter_mm.is_some(), "v-bit must have flat diameter");
    // untouched fields (S4)
    assert_eq!(saved.diameter_mm, Some(1.0));
    assert_eq!(saved.cut_length_mm, Some(8.0));
    assert_eq!(saved.shank_mm, Some(3.175));
    assert_eq!(saved.overall_length_mm, Some(38.0));
    assert_eq!(saved.spindle_rpm, Some(18_000));
    assert_eq!(saved.cut_feed_mm_per_min, Some(800.0));
    assert_eq!(saved.plunge_feed_mm_per_min, Some(200.0));
    assert_eq!(saved.stepover_mm, Some(0.4));
    assert_eq!(saved.number, Some(22));
    assert_eq!(saved.flutes, Some(1));

    // persisted
    let read_back = tool_detail_impl(&rt, "flat-22").expect("query").expect("exists");
    assert_eq!(read_back.kind, "v-bit");
    assert_eq!(read_back.included_angle_deg, saved.included_angle_deg);
    assert_eq!(read_back.flat_diameter_mm, saved.flat_diameter_mm);

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_kind_omitted_leaves_type_untouched() {
    let dir = library_dir("tool-save-kind-omitted");
    let mut drill = library_tool(
      "drill-08",
      "Drill 0.8 mm",
      cam_store::tools::ToolKind::Drill,
      Some(4),
    );
    drill.geometry.included_angle = Some(cam_units::Angle::from_degrees(118.0));
    seed_library(&dir, &[drill]);
    let rt = runtime_with_data_dir(&dir);

    let saved = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "drill-08".to_string(),
        name: "Drill 0.8 mm renamed".to_string(),
        number: Some(4),
        flutes: Some(1),
        kind: None,
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect("save without kind works");
    assert_eq!(saved.kind, "drill");
    assert_eq!(saved.name, "Drill 0.8 mm renamed");

    // also works when kind key absent from JSON (existing three-key draft)
    let forged = serde_json::json!({
      "id": "drill-08",
      "name": "Drill 0.8 mm renamed 2",
      "number": 4,
      "flutes": 1
    });
    let req: ToolSaveRequest = serde_json::from_value(forged).expect("three-key request still parses");
    let saved2 = tool_library_save_impl(&rt, req).expect("save");
    assert_eq!(saved2.kind, "drill");
    assert_eq!(saved2.name, "Drill 0.8 mm renamed 2");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_save_unknown_kind_is_refused_and_writes_nothing() {
    let dir = library_dir("tool-save-kind-unknown");
    seed_library(
      &dir,
      &[library_tool(
        "flat-22",
        "End mill 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(22),
      )],
    );
    let rt = runtime_with_data_dir(&dir);
    let path = dir.join("tools.sqlite");
    let before = fs::read(&path).expect("seeded");

    let err = tool_library_save_impl(
      &rt,
      ToolSaveRequest {
        id: "flat-22".to_string(),
        name: "End mill 1.0 mm".to_string(),
        number: Some(22),
        flutes: Some(1),
        kind: Some("laser".to_string()),
        diameter_mm: None,
        cut_length_mm: None,
        shank_mm: None,
        overall_length_mm: None,
        included_angle_deg: None,
        flat_diameter_mm: None,
        tip_radius_mm: None,
      },
    )
    .expect_err("unknown kind must fail");
    assert_eq!(err.code, "tool_kind_unknown");
    assert!(err.message.contains("laser"), "message names slug: {}", err.message);

    let after = fs::read(&path).expect("still there");
    assert_eq!(before, after, "refused kind change writes nothing");
    let read_back = tool_detail_impl(&rt, "flat-22").expect("query").expect("exists");
    assert_eq!(read_back.kind, "flat-end-mill");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_duplicate_unknown_id_is_not_found_and_writes_nothing() {
    let dir = library_dir("tool-duplicate-missing");
    seed_library(
      &dir,
      &[library_tool(
        "flat-22",
        "End mill 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(22),
      )],
    );
    let rt = runtime_with_data_dir(&dir);
    let path = dir.join("tools.sqlite");
    let before = fs::read(&path).expect("seeded");

    let err = tool_library_duplicate_impl(
      &rt,
      ToolDuplicateRequest {
        id: "missing".to_string(),
      },
    )
    .expect_err("unknown id must fail");
    assert_eq!(err.code, "tool_not_found");
    assert!(
      err.message.contains("missing"),
      "the refusal names the id: {}",
      err.message
    );

    let after = fs::read(&path).expect("still there");
    assert_eq!(before, after, "a refused duplicate writes nothing");
    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups[0].count, 1);

    let _ = fs::remove_dir_all(&dir);
  }

  /// A poisoned write lock is a structured refusal, not a write attempted anyway and not a panic.
  #[test]
  fn tool_library_write_of_a_poisoned_lock_is_structured() {
    // A lock of this test's own, so poisoning it leaves the process-wide one the other tests take
    // healthy; what is under test is the mapping a write does when its guard cannot be taken.
    static POISONED: Mutex<()> = Mutex::new(());
    let poisoned = std::panic::catch_unwind(|| {
      let _guard = POISONED.lock().expect("the scratch lock is fresh");
      panic!("poison the tool library write lock");
    });
    assert!(poisoned.is_err(), "the scratch lock is poisoned");

    let err = lock_or_refuse(&POISONED).expect_err("a poisoned lock refuses the write");
    assert_eq!(err.code, "tool_library_write_poisoned");
    assert_eq!(
      serde_json::to_value(&err).expect("json"),
      serde_json::json!({
        "code": "tool_library_write_poisoned",
        "message": "the tool library write lock is poisoned, so nothing was written"
      })
    );
  }

  #[test]
  fn toolpath_add_command_deserializes_the_page_payload_and_answers_with_the_operations_list() {
    // The payload a page sends over IPC: camelCase keys on the request DTO and the model's own
    // `kind` tag inside the operation. Deserializing it here is the argument step the command
    // wrapper performs, and the answer below is the payload the page receives.
    let rt = runtime_with(authoring_document());
    let operations = operations_json(add_from_payload(
      &rt,
      add_payload(isolation_json(), &["E1"]),
    ));
    assert_eq!(
      operations,
      serde_json::json!({
        "schema": "cam-operations@2",
        "operations": [{
          "id": "TP1",
          "index": 1,
          "name": "Top isolation",
          "operationType": "isolation",
          "tool": "T1",
          "zCutMm": 0.1,
          "operation": isolation_json(),
          "plungeFeedMmPerMin": null,
          "spindleRpm": null,
          "hits": null,
          "durationS": null
        }]
      })
    );

    // The change landed in the document the runtime holds, not only in the answer.
    let state = rt.0.lock().expect("state");
    assert_eq!(state.app.document().toolpaths.len(), 1);
    assert_eq!(state.app.document().toolpaths[0].entity_ids, vec!["E1".to_owned()]);
  }

  #[test]
  fn toolpath_add_command_accepts_a_layer_id_and_refuses_both_or_neither_mode() {
    let rt = runtime_with(authoring_document());

    // A layer is one addressing mode: the drill layer's hole is what the drilling toolpath gets,
    // resolved by `cam_app` rather than by the page.
    let drilling = serde_json::to_value(drilling(1.6)).expect("json");
    let operations = operations_json(add_from_payload(
      &rt,
      add_layer_payload(drilling.clone(), "drill"),
    ));
    assert_eq!(operations["operations"][0]["id"], serde_json::json!("TP1"));
    assert_eq!(
      operations["operations"][0]["operation"], drilling,
      "the answer carries the operation object too"
    );
    {
      let state = rt.0.lock().expect("state");
      assert_eq!(
        state.app.document().toolpaths[0].entity_ids,
        vec!["E3".to_owned()],
        "the layer resolves to its entities on the server"
      );
    }

    // Both modes name the selection twice, so the request is refused before anything is written.
    let mut both = add_layer_payload(isolation_json(), "top");
    both["toolpathId"] = serde_json::json!("TP2");
    both["entityIds"] = serde_json::json!(["E1"]);
    assert_eq!(
      refusal_json(add_from_payload(&rt, both)),
      serde_json::json!({
        "code": "toolpath_selection_ambiguous",
        "message": "toolpath \"TP2\" was given both a layer and explicit entities: name one, not both"
      })
    );

    // Neither mode names nothing at all.
    let mut neither = add_layer_payload(isolation_json(), "top");
    neither["toolpathId"] = serde_json::json!("TP2");
    neither
      .as_object_mut()
      .expect("the payload is an object")
      .remove("layerId");
    assert_eq!(
      refusal_json(add_from_payload(&rt, neither)),
      serde_json::json!({
        "code": "toolpath_selection_missing",
        "message": "toolpath \"TP2\" was given no selection: name a layer or explicit entities"
      })
    );

    // The guard runs over the layer's entities: an open contour on top copper is named.
    let mut open = add_layer_payload(isolation_json(), "top");
    open["toolpathId"] = serde_json::json!("TP2");
    assert_eq!(
      refusal_json(add_from_payload(&rt, open)),
      serde_json::json!({
        "code": "toolpath_entity_open_contour",
        "message": "toolpath \"TP2\" cannot cut entity \"E2\": it is an open contour, and \
                    cutting needs a closed contour"
      })
    );

    let state = rt.0.lock().expect("state");
    assert_eq!(state.app.document().toolpaths.len(), 1, "only the layer add landed");
  }

  #[test]
  fn toolpath_add_command_refusal_carries_its_code_and_message_and_writes_nothing() {
    let rt = runtime_with(authoring_document());

    // A cutting operation over a drill hole: the guard's own kind refusal, not the model's.
    assert_eq!(
      refusal_json(add_from_payload(
        &rt,
        add_payload(cutout_json(), &["E3"]),
      )),
      serde_json::json!({
        "code": "toolpath_entity_kind_mismatch",
        "message": "toolpath \"TP1\" cites entity \"E3\", which is a drill hole, not a contour"
      })
    );

    // A cutting operation over an open contour: the closedness refusal.
    assert_eq!(
      refusal_json(add_from_payload(
        &rt,
        add_payload(isolation_json(), &["E2"]),
      )),
      serde_json::json!({
        "code": "toolpath_entity_open_contour",
        "message": "toolpath \"TP1\" cannot cut entity \"E2\": it is an open contour, and cutting \
                    needs a closed contour"
      })
    );

    // A contour on the keepout layer: the role refusal.
    assert_eq!(
      refusal_json(add_from_payload(
        &rt,
        add_payload(isolation_json(), &["E4"]),
      )),
      serde_json::json!({
        "code": "toolpath_layer_unmachinable",
        "message": "toolpath \"TP1\" cannot machine entity \"E4\": it is on layer \"keepout\", \
                    whose role Keepout the tool must not enter"
      })
    );

    // Three refusals, no toolpath and no unsaved change: nothing was written.
    let state = rt.0.lock().expect("state");
    assert!(state.app.document().toolpaths.is_empty());
    assert!(!state.app.is_dirty());
  }

  /// 129 T3b (S7): the role policy S7's example names reaches the page as the guard's own code. A
  /// silkscreen layer is printed, not cut, so an isolation over it is refused with
  /// `toolpath_layer_unmachinable` and the model's word for the role — the example, closed at the IPC
  /// boundary and not only in the guard.
  #[test]
  fn toolpath_add_command_refuses_a_silkscreen_layer_by_code() {
    let mut doc = authoring_document();
    doc.layers.push(layer_with(
      "silk",
      cam_model::LayerRole::Silk,
      vec![contour_entity("E5", true)],
    ));
    let rt = runtime_with(doc);

    assert_eq!(
      refusal_json(add_from_payload(
        &rt,
        add_payload(isolation_json(), &["E5"]),
      )),
      serde_json::json!({
        "code": "toolpath_layer_unmachinable",
        "message": "toolpath \"TP1\" cannot machine entity \"E5\": it is on layer \"silk\", \
                    whose role Silk the tool must not enter"
      })
    );
    let state = rt.0.lock().expect("state");
    assert!(state.app.document().toolpaths.is_empty());
    assert!(!state.app.is_dirty());
  }

  #[test]
  fn toolpath_set_operation_command_answers_with_the_operations_list_and_refuses_by_code() {
    let rt = runtime_with(authoring_document());
    add_from_payload(&rt, add_payload(isolation_json(), &["E1"])).expect("the toolpath is added");

    // The operation argument as the page sends it, deserialized through the model's own tags.
    let operation: cam_model::Operation =
      serde_json::from_value(cutout_json()).expect("the operation deserializes");
    let operations = operations_json(toolpath_set_operation_impl(&rt, "TP1".to_owned(), operation));
    assert_eq!(
      operations,
      serde_json::json!({
        "schema": "cam-operations@2",
        "operations": [{
          "id": "TP1",
          "index": 1,
          "name": "Top isolation",
          "operationType": "cutout",
          "tool": "T1",
          "zCutMm": 1.6,
          "operation": cutout_json(),
          "plungeFeedMmPerMin": null,
          "spindleRpm": null,
          "hits": null,
          "durationS": null
        }]
      })
    );

    // A refusal from the same command: the stored selection is a closed contour, and a drilling
    // toolpath cannot be driven from it.
    let drilling: cam_model::Operation = serde_json::from_value(serde_json::json!({
      "kind": "drilling",
      "cut_depth": 1.6,
      "peck_depth": 0.0,
      "dwell": 0.0,
    }))
    .expect("the drilling operation deserializes");
    assert_eq!(
      refusal_json(toolpath_set_operation_impl(&rt, "TP1".to_owned(), drilling.clone())),
      serde_json::json!({
        "code": "toolpath_entity_kind_mismatch",
        "message": "toolpath \"TP1\" cites entity \"E1\", which is a contour, not a drill hole"
      })
    );
    assert_eq!(
      refusal_json(toolpath_set_operation_impl(&rt, "TP9".to_owned(), drilling)),
      serde_json::json!({
        "code": "toolpath_unknown",
        "message": "toolpath \"TP9\" is not in the document"
      })
    );
  }

  #[test]
  fn toolpath_set_operation_command_refuses_a_keepout_selection_by_code() {
    // A toolpath the document already holds over keepout geometry: the guard reads the stored
    // selection, so editing the operation is refused by the role's own name.
    let mut doc = authoring_document();
    doc.toolpaths = vec![cam_model::Toolpath {
      id: "TP1".to_string(),
      name: "Keepout".to_string(),
      entity_ids: vec!["E4".to_string()],
      tool_id: None,
      tool_number: 1,
      operation: isolation(0.1),
    }];
    let rt = runtime_with(doc);

    assert_eq!(
      refusal_json(toolpath_set_operation_impl(
        &rt,
        "TP1".to_owned(),
        isolation(0.2)
      )),
      serde_json::json!({
        "code": "toolpath_layer_unmachinable",
        "message": "toolpath \"TP1\" cannot machine entity \"E4\": it is on layer \"keepout\", \
                    whose role Keepout the tool must not enter"
      })
    );
    let state = rt.0.lock().expect("state");
    assert_eq!(state.app.document().toolpaths[0].operation, isolation(0.1));
  }

  #[test]
  fn toolpath_set_name_command_answers_with_the_operations_list_and_refuses_by_code() {
    let rt = runtime_with(authoring_document());
    add_from_payload(&rt, add_payload(isolation_json(), &["E1"])).expect("the toolpath is added");

    let operations = operations_json(toolpath_set_name_impl(
      &rt,
      "TP1".to_owned(),
      "Rough".to_owned(),
    ));
    assert_eq!(operations["operations"][0]["name"], serde_json::json!("Rough"));

    assert_eq!(
      refusal_json(toolpath_set_name_impl(&rt, "TP1".to_owned(), "  ".to_owned())),
      serde_json::json!({
        "code": "toolpath_command_refused",
        "message": "a toolpath's name must not be empty"
      })
    );
    let state = rt.0.lock().expect("state");
    assert_eq!(state.app.document().toolpaths[0].name, "Rough");
  }

  #[test]
  fn toolpath_set_tool_command_answers_with_the_operations_list_and_refuses_by_code() {
    let rt = runtime_with(authoring_document());
    add_from_payload(&rt, add_payload(isolation_json(), &["E1"])).expect("the toolpath is added");

    let operations = operations_json(toolpath_set_tool_impl(
      &rt,
      "TP1".to_owned(),
      Some("G7".to_owned()),
      7,
    ));
    assert_eq!(operations["operations"][0]["tool"], serde_json::json!("G7"));

    assert_eq!(
      refusal_json(toolpath_set_tool_impl(&rt, "TP9".to_owned(), None, 3)),
      serde_json::json!({
        "code": "toolpath_unknown",
        "message": "toolpath \"TP9\" is not in the document"
      })
    );
    let state = rt.0.lock().expect("state");
    assert_eq!(state.app.document().toolpaths[0].tool_number, 7);
  }

  #[test]
  fn toolpath_delete_command_answers_with_the_operations_list_and_refuses_by_code() {
    let rt = runtime_with(authoring_document());
    add_from_payload(&rt, add_payload(isolation_json(), &["E1"])).expect("the toolpath is added");

    assert_eq!(
      operations_json(toolpath_delete_impl(&rt, "TP1".to_owned())),
      serde_json::json!({ "schema": "cam-operations@2", "operations": [] })
    );

    assert_eq!(
      refusal_json(toolpath_delete_impl(&rt, "TP1".to_owned())),
      serde_json::json!({
        "code": "toolpath_unknown",
        "message": "toolpath \"TP1\" is not in the document"
      })
    );
    let state = rt.0.lock().expect("state");
    assert!(state.app.document().toolpaths.is_empty());
  }

  /// The IPC body for a command whose single argument is the parameter named `request`: Tauri
  /// deserializes the arguments by parameter name, so the request DTO crosses the boundary nested
  /// under that name rather than flat.
  fn request_body(payload: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "request": payload })
  }

  /// The app `run` serves, with `invoke_handler()`'s registration and nothing else: a mock runtime
  /// instead of a windowed one, so the commands are reached the way the shell reaches them.
  fn toolpath_app(
    runtime: AppRuntime,
  ) -> tauri::App<tauri::test::MockRuntime> {
    tauri::test::mock_builder()
      .manage(runtime)
      .invoke_handler(invoke_handler())
      .build(tauri::test::mock_context(tauri::test::noop_assets()))
      .expect("the mock app builds")
  }

  /// An app that registers one command, so the harness can be shown refusing another.
  fn app_with_one_command(
    runtime: AppRuntime,
  ) -> tauri::App<tauri::test::MockRuntime> {
    tauri::test::mock_builder()
      .manage(runtime)
      .invoke_handler(tauri::generate_handler![cam_operations])
      .build(tauri::test::mock_context(tauri::test::noop_assets()))
      .expect("the mock app builds")
  }

  fn mock_webview(app: &tauri::App<tauri::test::MockRuntime>) -> tauri::WebviewWindow<tauri::test::MockRuntime> {
    tauri::WebviewWindowBuilder::new(app, "main", Default::default())
      .build()
      .expect("the mock webview builds")
  }

  /// Send one IPC message and answer with the payload the page would receive, or the rejection.
  fn invoke(
    webview: &tauri::WebviewWindow<tauri::test::MockRuntime>,
    cmd: &str,
    body: serde_json::Value,
  ) -> Result<serde_json::Value, serde_json::Value> {
    tauri::test::get_ipc_response(
      webview,
      tauri::webview::InvokeRequest {
        cmd: cmd.to_string(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        // The local origin the shell's webview runs on, so the request is not treated as remote
        // content that has to pass the ACL gate.
        url: "tauri://localhost".parse().expect("the origin is a url"),
        body: tauri::ipc::InvokeBody::Json(body),
        headers: Default::default(),
        invoke_key: tauri::test::INVOKE_KEY.to_string(),
      },
    )
    .map(|body| {
      body
        .deserialize::<serde_json::Value>()
        .expect("the command answers JSON")
    })
  }

  #[test]
  fn toolpath_add_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(authoring_document()));
    let webview = mock_webview(&app);

    assert_eq!(
      invoke(
        &webview,
        "toolpath_add",
        request_body(add_payload(isolation_json(), &["E1"])),
      )
      .expect("the registered command answers"),
      serde_json::json!({
        "schema": "cam-operations@2",
        "operations": [{
          "id": "TP1",
          "index": 1,
          "name": "Top isolation",
          "operationType": "isolation",
          "tool": "T1",
          "zCutMm": 0.1,
          "operation": isolation_json(),
          "plungeFeedMmPerMin": null,
          "spindleRpm": null,
          "hits": null,
          "durationS": null
        }]
      })
    );

    // The refusal crosses the boundary with its own code and sentence too.
    assert_eq!(
      invoke(&webview, "toolpath_add", request_body(add_payload(cutout_json(), &["E3"])))
        .expect_err("a drill hole cannot carry a cutout"),
      serde_json::json!({
        "code": "toolpath_entity_kind_mismatch",
        "message": "toolpath \"TP1\" cites entity \"E3\", which is a drill hole, not a contour"
      })
    );

    // A payload missing a required field is the wrapper's deserialization refusal, not a command's:
    // proof that the arguments really cross the boundary as the page sends them.
    let mut incomplete = add_payload(isolation_json(), &["E1"]);
    incomplete
      .as_object_mut()
      .expect("the payload is an object")
      .remove("toolpathId");
    let rejected = invoke(&webview, "toolpath_add", request_body(incomplete))
      .expect_err("a payload without toolpathId is refused");
    assert!(
      rejected.to_string().contains("toolpathId"),
      "the refusal names the missing argument, got {rejected}"
    );
  }

  /// The unknown-layer refusal as the page receives it: the code `authoring_error` maps, not only
  /// the sentence the crate writes. A wrong arm in that mapping answers a different code here.
  #[test]
  fn toolpath_add_refuses_an_unknown_layer_by_its_own_code_over_ipc() {
    use tauri::Manager;

    let app = toolpath_app(runtime_with(authoring_document()));
    let webview = mock_webview(&app);

    assert_eq!(
      invoke(
        &webview,
        "toolpath_add",
        request_body(add_layer_payload(isolation_json(), "L99")),
      )
      .expect_err("a layer the document does not hold is refused"),
      serde_json::json!({
        "code": "toolpath_layer_unknown",
        "message": "toolpath \"TP1\" cites layer \"L99\", which is not in the document"
      })
    );

    let runtime = app.state::<AppRuntime>();
    let state = runtime.0.lock().expect("state");
    assert!(
      state.app.document().toolpaths.is_empty(),
      "the refusal wrote nothing"
    );
  }

  #[test]
  fn toolpath_set_operation_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(authoring_document()));
    let webview = mock_webview(&app);
    invoke(
      &webview,
      "toolpath_add",
      request_body(add_payload(isolation_json(), &["E1"])),
    )
    .expect("the toolpath is added");

    assert_eq!(
      invoke(
        &webview,
        "toolpath_set_operation",
        serde_json::json!({ "toolpathId": "TP1", "operation": cutout_json() }),
      )
      .expect("the registered command answers"),
      serde_json::json!({
        "schema": "cam-operations@2",
        "operations": [{
          "id": "TP1",
          "index": 1,
          "name": "Top isolation",
          "operationType": "cutout",
          "tool": "T1",
          "zCutMm": 1.6,
          "operation": cutout_json(),
          "plungeFeedMmPerMin": null,
          "spindleRpm": null,
          "hits": null,
          "durationS": null
        }]
      })
    );

    assert_eq!(
      invoke(
        &webview,
        "toolpath_set_operation",
        serde_json::json!({ "toolpathId": "TP9", "operation": isolation_json() }),
      )
      .expect_err("an absent toolpath is refused"),
      serde_json::json!({
        "code": "toolpath_unknown",
        "message": "toolpath \"TP9\" is not in the document"
      })
    );
  }

  #[test]
  fn toolpath_set_name_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(authoring_document()));
    let webview = mock_webview(&app);
    invoke(
      &webview,
      "toolpath_add",
      request_body(add_payload(isolation_json(), &["E1"])),
    )
    .expect("the toolpath is added");

    let renamed = invoke(
      &webview,
      "toolpath_set_name",
      serde_json::json!({ "toolpathId": "TP1", "name": "Rough" }),
    )
    .expect("the registered command answers");
    assert_eq!(renamed["operations"][0]["name"], serde_json::json!("Rough"));

    assert_eq!(
      invoke(
        &webview,
        "toolpath_set_name",
        serde_json::json!({ "toolpathId": "TP1", "name": "  " }),
      )
      .expect_err("a blank name is refused"),
      serde_json::json!({
        "code": "toolpath_command_refused",
        "message": "a toolpath's name must not be empty"
      })
    );
  }

  #[test]
  fn toolpath_set_tool_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(authoring_document()));
    let webview = mock_webview(&app);
    invoke(
      &webview,
      "toolpath_add",
      request_body(add_payload(isolation_json(), &["E1"])),
    )
    .expect("the toolpath is added");

    let retooled = invoke(
      &webview,
      "toolpath_set_tool",
      serde_json::json!({ "toolpathId": "TP1", "toolId": "G7", "toolNumber": 7 }),
    )
    .expect("the registered command answers");
    assert_eq!(retooled["operations"][0]["tool"], serde_json::json!("G7"));

    assert_eq!(
      invoke(
        &webview,
        "toolpath_set_tool",
        serde_json::json!({ "toolpathId": "TP9", "toolNumber": 3 }),
      )
      .expect_err("an absent toolpath is refused"),
      serde_json::json!({
        "code": "toolpath_unknown",
        "message": "toolpath \"TP9\" is not in the document"
      })
    );
  }

  #[test]
  fn toolpath_delete_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(authoring_document()));
    let webview = mock_webview(&app);
    invoke(
      &webview,
      "toolpath_add",
      request_body(add_payload(isolation_json(), &["E1"])),
    )
    .expect("the toolpath is added");

    assert_eq!(
      invoke(
        &webview,
        "toolpath_delete",
        serde_json::json!({ "toolpathId": "TP1" }),
      )
      .expect("the registered command answers"),
      serde_json::json!({ "schema": "cam-operations@2", "operations": [] })
    );

    assert_eq!(
      invoke(
        &webview,
        "toolpath_delete",
        serde_json::json!({ "toolpathId": "TP1" }),
      )
      .expect_err("the toolpath is gone"),
      serde_json::json!({
        "code": "toolpath_unknown",
        "message": "toolpath \"TP1\" is not in the document"
      })
    );
  }

  #[test]
  fn a_command_the_app_does_not_register_is_refused_by_the_ipc_harness() {
    // The negative that gives the registrations above their teeth: the same request, the same
    // payload, answered by an app whose handler does not list `toolpath_add`.
    let app = app_with_one_command(runtime_with(authoring_document()));
    let webview = mock_webview(&app);

    let rejected = invoke(
      &webview,
      "toolpath_add",
      request_body(add_payload(isolation_json(), &["E1"])),
    )
    .expect_err("an unregistered command is refused");
    assert_eq!(
      rejected,
      serde_json::json!("Command toolpath_add not found")
    );

    // The command the app does register still answers, so the refusal above is about registration
    // and not a harness that refuses everything.
    invoke(&webview, "cam_operations", serde_json::Value::Null)
      .expect("the registered command answers");
  }

  /// The document `authoring_document` plus a second copper layer, so a toolpath has somewhere else
  /// to be re-pointed: a re-point needs geometry the document did not hold when it was authored.
  fn document_with_a_second_copper_layer() -> Document {
    let mut doc = authoring_document();
    doc.layers.push(layer_with(
      "top2",
      cam_model::LayerRole::CopperTop,
      vec![contour_entity("E5", true)],
    ));
    doc
  }

  /// The re-point payload as a page sends it, naming entities.
  fn repoint_payload(entity_ids: &[&str]) -> serde_json::Value {
    serde_json::json!({ "toolpathId": "TP1", "entityIds": entity_ids })
  }

  /// The same request addressing a layer instead.
  fn repoint_layer_payload(layer_id: &str) -> serde_json::Value {
    serde_json::json!({ "toolpathId": "TP1", "layerId": layer_id })
  }

  /// Deserialize a payload the way the command wrapper does, then run the command.
  fn repoint_from_payload(
    runtime: &AppRuntime,
    payload: serde_json::Value,
  ) -> Result<CamOperationsDto, CommandErrorDto> {
    let request: SetToolpathSelectionRequestDto = serde_json::from_value(payload)
      .expect("the page payload deserializes into the request DTO");
    toolpath_set_selection_impl(runtime, request)
  }

  /// Re-pointing is an addressed selection change like authoring: both modes, neither mode, an
  /// unknown layer and a selection the guard refuses all cross the boundary with their own code, and
  /// the toolpath keeps the name and id it was authored under.
  #[test]
  fn toolpath_set_selection_is_registered_and_answers_over_ipc() {
    use tauri::Manager;

    let app = toolpath_app(runtime_with(document_with_a_second_copper_layer()));
    let webview = mock_webview(&app);
    invoke(
      &webview,
      "toolpath_add",
      request_body(add_payload(isolation_json(), &["E1"])),
    )
    .expect("the toolpath is added");

    // The answer is the same list `cam_operations` publishes, and the name the object was authored
    // under is still there: a re-point is not a rename.
    let answered = invoke(
      &webview,
      "toolpath_set_selection",
      request_body(repoint_payload(&["E5"])),
    )
    .expect("the registered command answers");
    assert_eq!(answered["schema"], serde_json::json!("cam-operations@2"));
    assert_eq!(answered["operations"][0]["id"], serde_json::json!("TP1"));
    assert_eq!(
      answered["operations"][0]["name"],
      serde_json::json!("Top isolation")
    );
    {
      let runtime = app.state::<AppRuntime>();
      let state = runtime.0.lock().expect("state");
      assert_eq!(
        state.app.document().toolpaths[0].entity_ids,
        vec!["E5".to_owned()],
        "the geometry followed the new selection"
      );
    }

    // The other addressing mode: a layer, resolved by `cam_app` rather than by the page.
    invoke(
      &webview,
      "toolpath_set_selection",
      request_body(repoint_layer_payload("top2")),
    )
    .expect("a layer whose entities carry the operation is a legal selection");
    {
      let runtime = app.state::<AppRuntime>();
      let state = runtime.0.lock().expect("state");
      assert_eq!(
        state.app.document().toolpaths[0].entity_ids,
        vec!["E5".to_owned()],
        "the layer resolves to all of its entities"
      );
    }

    // Back to explicit entities: the two modes address the same selection the same way.
    invoke(
      &webview,
      "toolpath_set_selection",
      request_body(repoint_payload(&["E1"])),
    )
    .expect("an explicit entity is the other addressing mode");

    // A re-point the guard refuses is the same refusal authoring gives, with the same code, and it
    // leaves the toolpath on the selection it already had.
    assert_eq!(
      invoke(
        &webview,
        "toolpath_set_selection",
        request_body(repoint_payload(&["E2"])),
      )
      .expect_err("an open contour cannot be cut"),
      serde_json::json!({
        "code": "toolpath_entity_open_contour",
        "message": "toolpath \"TP1\" cannot cut entity \"E2\": it is an open contour, and \
                    cutting needs a closed contour"
      })
    );

    let mut both = repoint_layer_payload("top2");
    both["entityIds"] = serde_json::json!(["E5"]);
    assert_eq!(
      invoke(&webview, "toolpath_set_selection", request_body(both))
        .expect_err("both addressing modes name the selection twice"),
      serde_json::json!({
        "code": "toolpath_selection_ambiguous",
        "message": "toolpath \"TP1\" was given both a layer and explicit entities: name one, not both"
      })
    );

    let mut neither = repoint_payload(&["E5"]);
    neither
      .as_object_mut()
      .expect("the payload is an object")
      .remove("entityIds");
    assert_eq!(
      invoke(&webview, "toolpath_set_selection", request_body(neither))
        .expect_err("neither addressing mode names nothing"),
      serde_json::json!({
        "code": "toolpath_selection_missing",
        "message": "toolpath \"TP1\" was given no selection: name a layer or explicit entities"
      })
    );

    assert_eq!(
      invoke(
        &webview,
        "toolpath_set_selection",
        request_body(repoint_layer_payload("L99")),
      )
      .expect_err("a layer the document does not hold is refused"),
      serde_json::json!({
        "code": "toolpath_layer_unknown",
        "message": "toolpath \"TP1\" cites layer \"L99\", which is not in the document"
      })
    );

    let runtime = app.state::<AppRuntime>();
    let state = runtime.0.lock().expect("state");
    let stored = &state.app.document().toolpaths[0];
    assert_eq!(
      stored.entity_ids,
      vec!["E1".to_owned()],
      "every refused re-point left the selection it held"
    );
    assert_eq!(stored.name, "Top isolation", "and never renamed the object");
  }

  /// The closed square of [`contour_entity`], translated by `dx` millimetres, so two contours in one
  /// document are genuinely different geometry rather than the same square under two ids.
  fn translated_contour_entity(id: &str, dx: f64) -> cam_model::Entity {
    cam_model::Entity {
      id: id.to_string(),
      kind: cam_model::EntityKind::Contour {
        contour: cam_geom::Contour::from_points(
          &[
            cam_geom::Point2::new(10.0 + dx, 10.0),
            cam_geom::Point2::new(30.0 + dx, 10.0),
            cam_geom::Point2::new(30.0 + dx, 20.0),
            cam_geom::Point2::new(10.0 + dx, 20.0),
          ],
          true,
        )
        .expect("the square is a valid contour"),
      },
      source: cam_model::Provenance::default(),
    }
  }

  /// A library tool with every measured cutting field, so a toolpath resolves and its program is
  /// motion rather than a refusal.
  fn measured_tool() -> cam_store::tools::StoredTool {
    let mut tool = library_tool(
      "G1",
      "{Diameter}",
      cam_store::tools::ToolKind::IsolationMill,
      Some(7),
    );
    tool.geometry.diameter = Some(Length::from_mm(0.2));
    tool.cutting.feed_rate = Some(100.0);
    tool.cutting.plunge_rate = Some(30.0);
    tool.cutting.spindle_speed = Some(18_000);
    tool
  }

  /// One resolvable document: a closed contour on top copper and the isolation toolpath that cuts it.
  fn program_document() -> Document {
    let mut doc = Document::new(Board::default_board());
    doc.layers = vec![layer_with(
      "top",
      cam_model::LayerRole::CopperTop,
      vec![contour_entity("E1", true)],
    )];
    let mut path = toolpath("TP1", "Top isolation", Some("G1"), 7, isolation(0.1));
    path.entity_ids = vec!["E1".to_owned()];
    doc.toolpaths = vec![path];
    doc
  }

  fn program_runtime(dir: &Path, document: Document) -> AppRuntime {
    AppRuntime(Mutex::new(RuntimeState {
      app: AppState::new(document),
      path: None,
      extras: BTreeMap::new(),
      data_dir: Some(dir.to_path_buf()),
      recents: Vec::new(),
      settings: SettingsDto::default(),
    }), AtomicU8::new(IMPORT_STAGE_IDLE))
  }

  /// A real post-processor on disk, the file the host's dialog would have returned.
  fn write_post(dir: &Path) -> PathBuf {
    let path = dir.join("grbl.pp");
    fs::write(&path, cam_post::GRBL_POST).expect("the post writes");
    path
  }

  /// The program the app emits for the runtime's open document, as text.
  fn program_text(runtime: &AppRuntime, post: &Path) -> String {
    program::program_impl(
      runtime,
      program::ProgramRequest {
        post_path: Some(post.to_string_lossy().into_owned()),
      },
    )
    .expect("the program emits")
    .text
  }

  /// Determinism through the path the app actually emits by: generation (`cam_app::generate`) and
  /// emission (`cam_post::emit`), with the real post. The same document must produce byte-identical
  /// program text every time, because everything downstream — a preview, a file, a report — is
  /// compared to the program a previous run emitted.
  #[test]
  fn the_same_document_emits_byte_identical_program_text_twice() {
    let dir = library_dir("program-determinism");
    seed_library(&dir, &[measured_tool()]);
    let rt = program_runtime(&dir, program_document());
    let post = write_post(&dir);

    let first = program_text(&rt, &post);
    let second = program_text(&rt, &post);

    assert!(!first.is_empty(), "the program has text");
    assert!(first.contains("G1"), "the cut is in the program:\n{first}");
    assert_eq!(
      first.as_bytes(),
      second.as_bytes(),
      "two emissions of one document are byte-identical"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  /// A save/load round trip is the same document: the program the reopened runtime emits must be the
  /// program the saved runtime emits, so a field the `.cmc` writer drops or reorders would surface
  /// here as different motion rather than as a silent change on the next run.
  #[test]
  fn a_save_load_round_trip_emits_the_same_program() {
    let dir = library_dir("program-round-trip");
    seed_library(&dir, &[measured_tool()]);
    let rt = program_runtime(&dir, program_document());
    let post = write_post(&dir);
    let document_path = dir.join("board.cmc");

    // The save is the app's own path, and it is what gives the program its header metadata: both
    // runtimes below therefore name the same document file.
    save_document_impl(&rt, Some(document_path.to_string_lossy().into_owned()))
      .expect("the document saves");
    let before = program_text(&rt, &post);

    let reopened = program_runtime(&dir, Document::new(Board::default_board()));
    open_document_impl(&reopened, document_path.to_string_lossy().into_owned(), true)
      .expect("the document loads");
    let after = program_text(&reopened, &post);

    assert!(before.contains("G1"), "the cut is in the program:\n{before}");
    assert_eq!(
      before, after,
      "the reopened document emits the program the saved one emitted"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  /// Re-pointing and re-generating must not rename the object, and re-running generation must not
  /// change the text: the name is the toolpath's own, and the program is a function of the document.
  #[test]
  fn repointing_and_regenerating_keep_the_name_and_the_program_text() {
    let dir = library_dir("program-repoint");
    seed_library(&dir, &[measured_tool()]);
    let mut document = program_document();
    document.layers.push(layer_with(
      "top2",
      cam_model::LayerRole::CopperTop,
      vec![translated_contour_entity("E2", 40.0)],
    ));
    let rt = program_runtime(&dir, document);
    let post = write_post(&dir);
    let before = program_text(&rt, &post);

    repoint_from_payload(&rt, repoint_payload(&["E2"])).expect("the toolpath is re-pointed");
    let after = program_text(&rt, &post);

    assert_eq!(
      after.as_bytes(),
      program_text(&rt, &post).as_bytes(),
      "re-generating the re-pointed toolpath produces the same text"
    );
    assert_ne!(
      before.as_bytes(),
      after.as_bytes(),
      "the program moved with the geometry, so the re-point is in the emitted text"
    );
    let state = rt.0.lock().expect("state");
    let stored = &state.app.document().toolpaths[0];
    assert_eq!(stored.name, "Top isolation", "the re-point did not rename it");
    assert_eq!(stored.id, "TP1");
    assert_eq!(stored.entity_ids, vec!["E2".to_owned()]);

    let _ = fs::remove_dir_all(&dir);
  }

  /// S2 · B1: the backend exposes the machining plan of the open document as the very stream
  /// `cam_program` emits from — same moves, same document coordinates, same time and distances.
  #[test]
  fn plan_generate_projects_the_open_document_and_matches_the_program() {
    let dir = library_dir("plan-generate");
    seed_library(&dir, &[measured_tool()]);
    let rt = program_runtime(&dir, program_document());
    let post = write_post(&dir);
    let program = program::program_impl(
      &rt,
      program::ProgramRequest {
        post_path: Some(post.to_string_lossy().into_owned()),
      },
    )
    .expect("the program emits");
    let plan = plan::plan_generate_impl(&rt).expect("the plan generates");

    assert_eq!(plan.schema, "cam-plan@1");
    assert_eq!(plan.time_s, program.total_time_s);
    assert_eq!(plan.cut_mm, program.cut_mm);
    assert_eq!(plan.travel_mm, program.travel_mm);
    assert_eq!(plan.segments.len(), 1);
    assert_eq!(plan.segments[0].name, "Top isolation");
    assert_eq!(plan.segments[0].tool_number, 7);
    assert!(
      !plan.segments[0].moves.is_empty(),
      "the plan carries motion"
    );

    // Every move starts where the previous one ended, beginning at the stream's entry point, and
    // its coordinates are the document's millimetres rather than screen or mesh coordinates.
    let (document, tools) = {
      let state = rt.0.lock().expect("state");
      (state.app.document().clone(), vec![measured_tool()])
    };
    let stream = program::assembled_stream(&document, &tools).expect("the assembled stream");
    let mut from = [stream.home.x, stream.home.y, stream.safe_z.mm()];
    let mut saw_cut = false;
    for (segment_dto, segment) in plan.segments.iter().zip(&stream.segments) {
      assert_eq!(segment_dto.name, segment.name);
      assert_eq!(segment_dto.tool_number, segment.tool_number);
      assert_eq!(segment_dto.moves.len(), segment.moves.len());
      for (move_dto, movement) in segment_dto.moves.iter().zip(&segment.moves) {
        let to = [
          movement.destination().x.mm(),
          movement.destination().y.mm(),
          movement.destination().z.mm(),
        ];
        assert_eq!(move_dto.from, from);
        assert_eq!(move_dto.to, to);
        assert!(to.iter().all(|value| value.is_finite()));
        if move_dto.kind == plan::PlanMoveKind::Cut {
          saw_cut = true;
          assert!(
            (9.0..=31.0).contains(&to[0]) && (9.0..=21.0).contains(&to[1]),
            "cutting stays on the document's 10..30 x 10..20 square: {to:?}"
          );
        }
        from = to;
      }
    }
    assert!(saw_cut, "the plan has cutting motion on the square");

    let _ = fs::remove_dir_all(&dir);
  }

  /// S2 · B1: a document with layers but no toolpath has no plan, and the default empty document
  /// has none either — both refuse with the command's own stable codes.
  #[test]
  fn plan_generate_refuses_without_a_document_or_toolpaths() {
    let dir = library_dir("plan-no-toolpaths");
    let mut doc = Document::new(Board::default_board());
    doc
      .layers
      .push(layer_with("top", cam_model::LayerRole::CopperTop, vec![]));
    let rt = program_runtime(&dir, doc);
    let refusal = plan::plan_generate_impl(&rt).expect_err("no toolpath to generate");
    assert_eq!(
      serde_json::to_value(&refusal).expect("json"),
      serde_json::json!({
        "code": "no_toolpaths",
        "message": "the document holds no toolpath, so there is no program to emit"
      })
    );
    let _ = fs::remove_dir_all(&dir);

    let refusal = plan::plan_generate_impl(&runtime()).expect_err("no document is open");
    assert_eq!(
      serde_json::to_value(&refusal).expect("json"),
      serde_json::json!({
        "code": "no_document",
        "message": "no document is open, so there is no machining plan to generate"
      })
    );
    assert_eq!(
      serde_json::to_value(
        simulation::simulate_open_document(&runtime()).expect_err("no document")
      )
      .expect("json"),
      serde_json::json!({
        "code": "no_document",
        "message": "no document is open, so there is no surface to simulate"
      })
    );
  }

  /// S2 · B1: the plan crosses the boundary with the exact camelCase keys the window reads.
  #[test]
  fn plan_dto_serializes_with_camel_case_keys() {
    let dto = plan::PlanDto {
      schema: plan::PLAN_SCHEMA.to_owned(),
      segments: vec![plan::PlanSegmentDto {
        name: "Top isolation".to_owned(),
        tool_number: 7,
        moves: vec![
          plan::PlanMoveDto {
            kind: plan::PlanMoveKind::Rapid,
            from: [0.0, 0.0, 5.0],
            to: [10.0, 10.0, 5.0],
            arc: None,
          },
          plan::PlanMoveDto {
            kind: plan::PlanMoveKind::Cut,
            from: [10.0, 10.0, -0.1],
            to: [20.0, 10.0, -0.1],
            arc: Some(plan::PlanArcDto {
              center: [15.0, 15.0],
              ccw: true,
            }),
          },
          plan::PlanMoveDto {
            kind: plan::PlanMoveKind::Retract,
            from: [20.0, 10.0, -0.1],
            to: [20.0, 10.0, 5.0],
            arc: None,
          },
        ],
      }],
      time_s: 1.5,
      cut_mm: 10.0,
      travel_mm: 20.0,
    };
    assert_eq!(
      serde_json::to_value(&dto).expect("json"),
      serde_json::json!({
        "schema": "cam-plan@1",
        "segments": [{
          "name": "Top isolation",
          "toolNumber": 7,
          "moves": [
            { "kind": "rapid", "from": [0.0, 0.0, 5.0], "to": [10.0, 10.0, 5.0], "arc": null },
            { "kind": "cut", "from": [10.0, 10.0, -0.1], "to": [20.0, 10.0, -0.1], "arc": { "center": [15.0, 15.0], "ccw": true } },
            { "kind": "retract", "from": [20.0, 10.0, -0.1], "to": [20.0, 10.0, 5.0], "arc": null }
          ]
        }],
        "timeS": 1.5,
        "cutMm": 10.0,
        "travelMm": 20.0
      })
    );
  }

  /// S2 · B1: `cam_plan_generate` is registered in `invoke_handler()`, so the shell reaches it
  /// over IPC and receives the same plan and refusals as the library body.
  #[test]
  fn cam_plan_generate_is_registered_and_answers_over_ipc() {
    let dir = library_dir("plan-ipc");
    seed_library(&dir, &[measured_tool()]);
    let app = toolpath_app(program_runtime(&dir, program_document()));
    let webview = mock_webview(&app);

    let answer = invoke(&webview, "cam_plan_generate", serde_json::json!({}))
      .expect("the registered command answers");
    assert_eq!(answer["schema"], "cam-plan@1");
    assert_eq!(answer["segments"][0]["toolNumber"], 7);
    assert!(
      !answer["segments"][0]["moves"]
        .as_array()
        .expect("moves")
        .is_empty()
    );
    assert!(answer["timeS"].as_f64().expect("timeS") > 0.0);

    let _ = fs::remove_dir_all(&dir);

    let empty = toolpath_app(runtime_with(Document::new(Board::default_board())));
    let webview = mock_webview(&empty);
    let refusal = invoke(&webview, "cam_plan_generate", serde_json::json!({}))
      .expect_err("no document refuses over IPC");
    assert_eq!(refusal["code"], "no_document");
  }

  fn line_entity(id: &str, from: cam_geom::Point2, to: cam_geom::Point2) -> cam_model::Entity {
    cam_model::Entity {
      id: id.to_string(),
      kind: cam_model::EntityKind::Contour {
        contour: cam_geom::Contour::from_points(&[from, to], false)
          .expect("the line is a valid contour"),
      },
      source: cam_model::Provenance::default(),
    }
  }

  fn rectangle_entity(id: &str, x: f64, y: f64, width: f64, height: f64) -> cam_model::Entity {
    cam_model::Entity {
      id: id.to_string(),
      kind: cam_model::EntityKind::Contour {
        contour: cam_geom::Contour::from_points(
          &[
            cam_geom::Point2::new(x, y),
            cam_geom::Point2::new(x + width, y),
            cam_geom::Point2::new(x + width, y + height),
            cam_geom::Point2::new(x, y + height),
          ],
          true,
        )
        .expect("the rectangle is a valid contour"),
      },
      source: cam_model::Provenance::default(),
    }
  }

  fn geometry_document() -> Document {
    let mut doc = Document::new(Board::default_board());
    doc.layers = vec![layer_with(
      "top",
      cam_model::LayerRole::CopperTop,
      vec![
        rectangle_entity("E1", 0.0, 0.0, 10.0, 10.0),
        rectangle_entity("E2", 5.0, 0.0, 10.0, 10.0),
      ],
    )];
    doc
  }

  #[test]
  fn geometry_move_and_delete_are_registered_and_answer_over_ipc() {
    let rt = runtime_with(geometry_document());
    let app = toolpath_app(rt);
    let webview = mock_webview(&app);

    let moved = invoke(
      &webview,
      "geometry_move",
      request_body(serde_json::json!({
        "entityIds": ["E1"],
        "dx": 3.0,
        "dy": 4.0,
      })),
    )
    .expect("geometry_move answers");
    assert_eq!(moved["schema"], "cam-geometry@1");
    assert_eq!(moved["historyDepth"], 1);
    assert_eq!(moved["canUndo"], true);

    let deleted = invoke(
      &webview,
      "geometry_delete",
      request_body(serde_json::json!({ "entityIds": ["E2"] })),
    )
    .expect("geometry_delete answers");
    assert_eq!(deleted["schema"], "cam-geometry@1");
    assert_eq!(
      deleted["removedEntities"],
      serde_json::json!(["E2"]),
      "the answer names what it consumed"
    );
  }

  /// A small board with one copper rectangle and one alignment drill, as 154 T6 (S6, gap B5) works on.
  fn geometry_drill_document() -> Document {
    let mut doc = geometry_document();
    doc.layers.push(layer_with(
      "drill",
      cam_model::LayerRole::Drill,
      vec![cam_model::Entity {
        id: "D1".to_owned(),
        kind: cam_model::EntityKind::Drill {
          center: cam_geom::Point2::new(-25.0, 20.0),
          diameter: cam_units::Length::from_mm(0.3),
        },
        source: cam_model::Provenance::default(),
      }],
    ));
    doc
  }

  #[test]
  fn geometry_add_drill_creates_a_drill_entity_visible_in_cam_context_as_one_undo_step() {
    let app = toolpath_app(runtime_with(geometry_drill_document()));
    let webview = mock_webview(&app);
    let before = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(before["layers"][1]["entityCount"], 1);

    let added = invoke(
      &webview,
      "geometry_add_drill",
      request_body(serde_json::json!({
        "layerId": "drill",
        "entityId": "D2",
        "x": 25.0,
        "y": 20.0,
        "diameter": 0.5,
      })),
    )
    .expect("geometry_add_drill is registered and answers");
    assert_eq!(added["schema"], "cam-geometry@1");
    assert_eq!(added["historyDepth"], 1);
    assert_eq!(added["canUndo"], true);
    assert_eq!(added["canRedo"], false);
    assert_eq!(added["document"]["dirty"], true);
    assert_eq!(added["createdEntities"], serde_json::json!([]));
    assert_eq!(added["removedEntities"], serde_json::json!([]));

    let after = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(after["layers"][1]["entityCount"], 2);

    let runtime = app.state::<AppRuntime>();
    let mut state = runtime.0.lock().expect("runtime state");
    let entity = state
      .app
      .document()
      .entity("D2")
      .expect("the added drill is in the document");
    assert_eq!(
      entity.kind,
      cam_model::EntityKind::Drill {
        center: cam_geom::Point2::new(25.0, 20.0),
        diameter: cam_units::Length::from_mm(0.5),
      }
    );
    assert!(state.app.undo(), "adding a drill is one undo step");
    assert!(state.app.document().entity("D2").is_none());
    assert_eq!(state.app.history_depth(), 0);
  }

  #[test]
  fn geometry_add_circle_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);

    let added = invoke(
      &webview,
      "geometry_add_circle",
      request_body(serde_json::json!({
        "layerId": "top",
        "entityId": "E3",
        "x": 20.0,
        "y": 20.0,
        "radius": 2.5,
      })),
    )
    .expect("geometry_add_circle is registered and answers");
    assert_eq!(added["schema"], "cam-geometry@1");
    assert_eq!(added["historyDepth"], 1);
    assert_eq!(added["canUndo"], true);

    let context = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(context["layers"][0]["entityCount"], 3);

    let runtime = app.state::<AppRuntime>();
    let mut state = runtime.0.lock().expect("runtime state");
    let contour = state
      .app
      .document()
      .entity("E3")
      .and_then(|entity| entity.kind.as_contour())
      .expect("the added circle is a contour");
    assert!(contour.is_closed() && contour.has_arcs());
    let bounds = contour.bounds();
    assert!((bounds.min.x - 17.5).abs() < 1.0e-9);
    assert!((bounds.max.x - 22.5).abs() < 1.0e-9);
    assert!((bounds.min.y - 17.5).abs() < 1.0e-9);
    assert!((bounds.max.y - 22.5).abs() < 1.0e-9);
    assert!(state.app.undo(), "adding a circle is one undo step");
    assert!(state.app.document().entity("E3").is_none());
  }

  #[test]
  fn geometry_mirror_flips_coordinates_about_the_requested_axis_and_is_undoable() {
    let app = toolpath_app(runtime_with(geometry_drill_document()));
    let webview = mock_webview(&app);

    let mirrored = invoke(
      &webview,
      "geometry_mirror",
      request_body(serde_json::json!({
        "entityIds": ["D1", "E1"],
        "x": 0.0,
        "y": 0.0,
        "axis": "X",
      })),
    )
    .expect("geometry_mirror is registered and answers");
    assert_eq!(mirrored["schema"], "cam-geometry@1");
    assert_eq!(mirrored["historyDepth"], 1);
    assert_eq!(mirrored["canUndo"], true);
    assert_eq!(mirrored["createdEntities"], serde_json::json!([]));
    assert_eq!(mirrored["removedEntities"], serde_json::json!([]));

    {
      let runtime = app.state::<AppRuntime>();
      let mut state = runtime.0.lock().expect("runtime state");
      let drill = state.app.document().entity("D1").expect("the drill");
      assert_eq!(
        drill.kind.as_drill(),
        Some((
          cam_geom::Point2::new(25.0, 20.0),
          cam_units::Length::from_mm(0.3)
        )),
        "axis X flips x about x = 0 and leaves y and the diameter alone"
      );
      let bounds = state
        .app
        .document()
        .entity("E1")
        .and_then(|entity| entity.kind.as_contour())
        .expect("the rectangle")
        .bounds();
      assert!((bounds.min.x + 10.0).abs() < 1.0e-9);
      assert!(bounds.max.x.abs() < 1.0e-9);
      assert!(state.app.undo(), "the mirror is one undo step");
      assert_eq!(state.app.history_depth(), 0);
      let restored = state.app.document().entity("D1").expect("the drill");
      assert_eq!(
        restored.kind.as_drill(),
        Some((
          cam_geom::Point2::new(-25.0, 20.0),
          cam_units::Length::from_mm(0.3)
        ))
      );
      let bounds = state
        .app
        .document()
        .entity("E1")
        .and_then(|entity| entity.kind.as_contour())
        .expect("the rectangle")
        .bounds();
      assert!(bounds.min.x.abs() < 1.0e-9);
      assert!((bounds.max.x - 10.0).abs() < 1.0e-9);
    }

    let mirrored_y = invoke(
      &webview,
      "geometry_mirror",
      request_body(serde_json::json!({
        "entityIds": ["D1", "E1"],
        "x": 0.0,
        "y": 0.0,
        "axis": "Y",
      })),
    )
    .expect("axis Y mirror answers");
    assert_eq!(mirrored_y["historyDepth"], 1);
    {
      let runtime = app.state::<AppRuntime>();
      let mut state = runtime.0.lock().expect("runtime state");
      let drill = state.app.document().entity("D1").expect("the drill");
      assert_eq!(
        drill.kind.as_drill(),
        Some((
          cam_geom::Point2::new(-25.0, -20.0),
          cam_units::Length::from_mm(0.3)
        )),
        "axis Y flips y about y = 0"
      );
      assert!(state.app.undo(), "the Y mirror is undoable");
    }

    let mirrored_offset = invoke(
      &webview,
      "geometry_mirror",
      request_body(serde_json::json!({
        "entityIds": ["D1"],
        "x": 5.0,
        "y": 0.0,
        "axis": "X",
      })),
    )
    .expect("offset mirror answers");
    assert_eq!(mirrored_offset["historyDepth"], 1);
    let runtime = app.state::<AppRuntime>();
    let state = runtime.0.lock().expect("runtime state");
    assert_eq!(
      state
        .app
        .document()
        .entity("D1")
        .and_then(|entity| entity.kind.as_drill()),
      Some((
        cam_geom::Point2::new(35.0, 20.0),
        cam_units::Length::from_mm(0.3)
      )),
      "the mirror point sets the reflection axis, not just the origin"
    );
  }

  #[test]
  fn geometry_add_drill_and_geometry_mirror_refuse_unknown_layer_or_entity_before_touching_the_document() {
    let app = toolpath_app(runtime_with(geometry_drill_document()));
    let webview = mock_webview(&app);
    let before = {
      let runtime = app.state::<AppRuntime>();
      let state = runtime.0.lock().expect("runtime state");
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
        state.app.is_dirty(),
      )
    };

    let unknown_layer = invoke(
      &webview,
      "geometry_add_drill",
      request_body(serde_json::json!({
        "layerId": "missing",
        "entityId": "D2",
        "x": 1.0,
        "y": 2.0,
        "diameter": 0.5,
      })),
    )
    .expect_err("an unknown layer is refused");
    assert_eq!(unknown_layer["code"], "geometry_edit_refused");
    assert_eq!(
      unknown_layer["message"],
      "layer \"missing\" does not exist"
    );

    let unknown_entity = invoke(
      &webview,
      "geometry_mirror",
      request_body(serde_json::json!({
        "entityIds": ["D1", "missing"],
        "x": 0.0,
        "y": 0.0,
        "axis": "X",
      })),
    )
    .expect_err("an unknown entity is refused");
    assert_eq!(unknown_entity["code"], "geometry_entity_unknown");
    assert!(unknown_entity["message"].as_str().unwrap().contains("missing"));

    let runtime = app.state::<AppRuntime>();
    let state = runtime.0.lock().expect("runtime state");
    assert_eq!(
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
        state.app.is_dirty(),
      ),
      before,
      "a refusal leaves the document, history and dirty flag untouched"
    );
  }

  #[test]
  fn geometry_combine_and_subtract_reach_the_kernel_over_ipc() {
    let combined = {
      let rt = runtime_with(geometry_document());
      let app = toolpath_app(rt);
      let webview = mock_webview(&app);
      invoke(
        &webview,
        "geometry_combine",
        request_body(serde_json::json!({
          "entityIds": ["E1", "E2"],
          "toleranceMm": 0.01,
          "firstEntityIndex": 10,
        })),
      )
      .expect("geometry_combine answers")
    };
    assert_eq!(combined["schema"], "cam-geometry@1");
    assert_eq!(combined["removedEntities"], serde_json::json!(["E2"]));
    assert_eq!(combined["createdEntities"], serde_json::json!([]));

    let subtracted = {
      let mut doc = Document::new(Board::default_board());
      doc.layers = vec![layer_with(
        "top",
        cam_model::LayerRole::CopperTop,
        vec![
          rectangle_entity("E1", 0.0, 0.0, 10.0, 10.0),
          rectangle_entity("E2", 5.0, 5.0, 10.0, 10.0),
        ],
      )];
      let app = toolpath_app(runtime_with(doc));
      let webview = mock_webview(&app);
      invoke(
        &webview,
        "geometry_subtract",
        request_body(serde_json::json!({
          "minuendId": "E1",
          "subtrahendId": "E2",
          "toleranceMm": 0.01,
          "firstEntityIndex": 10,
        })),
      )
      .expect("geometry_subtract answers")
    };
    assert_eq!(subtracted["schema"], "cam-geometry@1");
    assert_eq!(subtracted["removedEntities"], serde_json::json!(["E2"]));
  }

  #[test]
  fn geometry_join_is_registered_and_answers_over_ipc() {
    let mut doc = Document::new(Board::default_board());
    doc.layers = vec![layer_with(
      "top",
      cam_model::LayerRole::CopperTop,
      vec![
        line_entity(
          "E1",
          cam_geom::Point2::new(0.0, 0.0),
          cam_geom::Point2::new(10.0, 0.0),
        ),
        line_entity(
          "E2",
          cam_geom::Point2::new(10.0, 0.0),
          cam_geom::Point2::new(10.0, 10.0),
        ),
      ],
    )];
    let rt = runtime_with(doc);
    let app = toolpath_app(rt);
    let webview = mock_webview(&app);

    let joined = invoke(
      &webview,
      "geometry_join",
      request_body(serde_json::json!({
        "entityIds": ["E1", "E2"],
        "toleranceMm": 0.000001,
      })),
    )
    .expect("geometry_join answers");

    assert_eq!(joined["schema"], "cam-geometry@1");
    assert_eq!(joined["historyDepth"], 1);
    assert_eq!(joined["canUndo"], true);
    assert_eq!(
      joined["removedEntities"],
      serde_json::json!(["E2"]),
      "the answer names every selected entity but the first"
    );
    assert_eq!(
      joined["createdEntities"],
      serde_json::json!([]),
      "a join mints nothing: the first selected entity keeps its id"
    );
  }

  #[test]
  fn geometry_trim_is_registered_and_answers_over_ipc() {
    let mut doc = Document::new(Board::default_board());
    doc.layers = vec![layer_with(
      "top",
      cam_model::LayerRole::CopperTop,
      vec![
        line_entity(
          "E1",
          cam_geom::Point2::new(0.0, 0.0),
          cam_geom::Point2::new(10.0, 0.0),
        ),
        rectangle_entity("E2", 4.0, -1.0, 2.0, 2.0),
      ],
    )];
    let rt = runtime_with(doc);
    let app = toolpath_app(rt);
    let webview = mock_webview(&app);

    let trimmed = invoke(
      &webview,
      "geometry_trim",
      request_body(serde_json::json!({
        "targetId": "E1",
        "cutterId": "E2",
        "toleranceMm": 0.000001,
        "firstEntityIndex": 5,
      })),
    )
    .expect("geometry_trim answers");

    assert_eq!(trimmed["schema"], "cam-geometry@1");
    assert_eq!(trimmed["historyDepth"], 1);
    assert_eq!(trimmed["canUndo"], true);
    assert_eq!(
      trimmed["removedEntities"],
      serde_json::json!(["E1"]),
      "the answer names the target it replaced"
    );
    assert_eq!(
      trimmed["createdEntities"],
      serde_json::json!(["E5", "E6"]),
      "the pieces are minted from firstEntityIndex, one per kept piece"
    );
  }

  #[test]
  fn deleting_a_cited_entity_over_ipc_names_the_toolpath_and_writes_nothing() {
    let rt = runtime_with(geometry_document());
    toolpath_add_impl(
      &rt,
      AddToolpathRequestDto {
        toolpath_id: "TP1".to_owned(),
        name: "TP1".to_owned(),
        entity_ids: Some(vec!["E1".to_owned()]),
        layer_id: None,
        tool_id: None,
        tool_number: 1,
        operation: cam_model::Operation::Isolation(cam_model::IsolationParams {
          passes: 1,
          overlap: 0.5,
          direction: cam_model::MillingDirection::Climb,
          kind: cam_model::IsolationKind::Full,
          cut_depth: Length::from_mm(0.1),
          pass_depth: Length::ZERO,
          target_width: None,
          keep_pours: false,
        }),
      },
    )
    .expect("the toolpath is added");
    let app = toolpath_app(rt);
    let webview = mock_webview(&app);

    let refusal = invoke(
      &webview,
      "geometry_delete",
      request_body(serde_json::json!({ "entityIds": ["E1"] })),
    )
    .expect_err("a cited entity cannot be deleted");

    assert_eq!(refusal["code"], "geometry_entity_cited");
    assert_eq!(
      refusal["message"],
      "entity \"E1\" is cited by toolpath [\"TP1\"]; re-point or delete the toolpath first"
    );
  }

  #[test]
  fn a_geometry_edit_targeting_an_unknown_layer_still_answers_geometry_edit_refused() {
    let rt = runtime_with(geometry_document());

    let refusal = geometry_edit_impl(
      &rt,
      cam_app::Command::AddRectangle {
        layer_id: "missing".to_owned(),
        entity_id: "E9".to_owned(),
        at: cam_geom::Point2::ORIGIN,
        width: 10.0,
        height: 10.0,
      },
      Vec::new(),
    )
    .expect_err("an unknown layer is refused");

    assert_eq!(refusal.code, "geometry_edit_refused");
    assert_eq!(refusal.message, "layer \"missing\" does not exist");
  }

  #[test]
  fn layer_set_visible_hides_and_shows_again_as_undoable_steps() {
    let rt = runtime_with(geometry_document());

    let hidden = layer_set_visible_impl(&rt, "top".to_owned(), false).expect("hide the layer");
    assert_eq!(hidden.schema, "cam-geometry@1");
    assert_eq!(hidden.history_depth, 1);
    assert!(hidden.can_undo);
    assert!(!hidden.can_redo);
    assert!(hidden.created_entities.is_empty());
    assert!(hidden.removed_entities.is_empty());
    {
      let state = rt.0.lock().expect("runtime state");
      assert!(!state.app.document().layers[0].visible);
    }

    let shown = layer_set_visible_impl(&rt, "top".to_owned(), true).expect("show the layer");
    assert_eq!(shown.history_depth, 2);
    assert!(shown.can_undo);
    {
      let mut state = rt.0.lock().expect("runtime state");
      assert!(state.app.document().layers[0].visible);
      assert!(state.app.undo(), "the show is an undoable step");
      assert!(!state.app.document().layers[0].visible);
      assert!(state.app.undo(), "the hide is an undoable step");
      assert!(state.app.document().layers[0].visible);
    }
  }

  #[test]
  fn layer_set_visible_refuses_an_unknown_layer_without_touching_the_document() {
    let rt = runtime_with(geometry_document());
    let (before, depth) = {
      let state = rt.0.lock().expect("runtime state");
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
      )
    };

    let refusal = layer_set_visible_impl(&rt, "missing".to_owned(), false)
      .expect_err("an unknown layer is refused");

    assert_eq!(refusal.code, "layer_unknown");
    assert_eq!(refusal.message, "layer \"missing\" does not exist");
    let state = rt.0.lock().expect("runtime state");
    assert_eq!(
      serde_json::to_string(state.app.document()).expect("the document serialises"),
      before,
      "a refusal must not touch the document"
    );
    assert_eq!(
      state.app.history_depth(),
      depth,
      "a refusal must not grow the undo history"
    );
  }

  // 145 T4 (S13): a rename is one undoable step that answers its own refusals. A duplicate name is
  // the model's own `DuplicateLayerName` (its uniqueness rule is by effective, trimmed name), a
  // blank name is refused the way a toolpath's blank name is, and a refusal writes nothing.
  #[test]
  fn layer_rename_changes_the_name_as_one_undoable_step() {
    let rt = runtime_with(geometry_document());

    let renamed = layer_rename_impl(&rt, "top".to_owned(), "front copper".to_owned())
      .expect("rename the layer");
    assert_eq!(renamed.schema, "cam-geometry@1");
    assert_eq!(renamed.history_depth, 1);
    assert!(renamed.can_undo);
    assert!(!renamed.can_redo);
    assert!(renamed.created_entities.is_empty());
    assert!(renamed.removed_entities.is_empty());
    {
      let state = rt.0.lock().expect("runtime state");
      assert_eq!(state.app.document().layers[0].name, "front copper");
    }
    let context = cam_context_impl(&rt).expect("context");
    assert_eq!(context.layers[0].effective_name, "front copper");

    // One undo restores the previous name, exactly like any other document step.
    let mut state = rt.0.lock().expect("runtime state");
    assert!(state.app.undo(), "the rename is an undoable step");
    assert_eq!(state.app.document().layers[0].name, "top");
  }

  #[test]
  fn layer_rename_refuses_a_duplicate_name_without_touching_the_document() {
    let mut doc = geometry_document();
    doc
      .layers
      .push(layer("bottom", cam_model::LayerRole::CopperBottom));
    let rt = runtime_with(doc);
    let (before, depth) = {
      let state = rt.0.lock().expect("runtime state");
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
      )
    };

    let refusal = layer_rename_impl(&rt, "bottom".to_owned(), "top".to_owned())
      .expect_err("a duplicate name is refused");

    assert_eq!(refusal.code, "layer_name_duplicate");
    assert_eq!(
      refusal.message,
      "the command was refused: two layers share the name \"top\"; layer names must be unique"
    );
    let state = rt.0.lock().expect("runtime state");
    assert_eq!(
      serde_json::to_string(state.app.document()).expect("the document serialises"),
      before,
      "a refusal must not touch the document"
    );
    assert_eq!(
      state.app.history_depth(),
      depth,
      "a refusal must not grow the undo history"
    );
  }

  #[test]
  fn layer_rename_refuses_a_blank_name_without_touching_the_document() {
    let rt = runtime_with(geometry_document());
    let (before, depth) = {
      let state = rt.0.lock().expect("runtime state");
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
      )
    };

    let refusal = layer_rename_impl(&rt, "top".to_owned(), "   ".to_owned())
      .expect_err("a blank name is refused");

    assert_eq!(refusal.code, "layer_name_empty");
    assert_eq!(refusal.message, "a layer's name must not be empty");
    let state = rt.0.lock().expect("runtime state");
    assert_eq!(
      serde_json::to_string(state.app.document()).expect("the document serialises"),
      before,
      "a refusal must not touch the document"
    );
    assert_eq!(
      state.app.history_depth(),
      depth,
      "a refusal must not grow the undo history"
    );
  }

  #[test]
  fn layer_rename_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);

    let renamed = invoke(
      &webview,
      "layer_rename",
      serde_json::json!({ "layerId": "top", "name": "front copper" }),
    )
    .expect("layer_rename answers");
    assert_eq!(renamed["schema"], "cam-geometry@1");
    assert_eq!(renamed["historyDepth"], 1);
    assert_eq!(renamed["canUndo"], true);

    let context = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(context["layers"][0]["effectiveName"], "front copper");

    let unknown = invoke(
      &webview,
      "layer_rename",
      serde_json::json!({ "layerId": "missing", "name": "front copper" }),
    )
    .expect_err("an unknown layer is refused");
    assert_eq!(unknown["code"], "layer_unknown");
  }

  #[test]
  fn layer_rename_answers_a_duplicate_refusal_over_ipc() {
    let mut doc = geometry_document();
    doc
      .layers
      .push(layer("bottom", cam_model::LayerRole::CopperBottom));
    let app = toolpath_app(runtime_with(doc));
    let webview = mock_webview(&app);

    let refusal = invoke(
      &webview,
      "layer_rename",
      serde_json::json!({ "layerId": "bottom", "name": "top" }),
    )
    .expect_err("a duplicate name is refused");
    assert_eq!(refusal["code"], "layer_name_duplicate");

    let status = invoke(&webview, "document_status", serde_json::json!({}))
      .expect("document_status answers");
    assert!(!status["dirty"].as_bool().expect("dirty"), "a refusal must not dirty the document");
  }

  // 145 T2 (S7): the window command is served by the same registration the app ships, answers the
  // state it applied, and leaves the document exactly as it found it. The mock runtime reports no
  // window state of its own, so what this pins is the command's contract: the answered value and the
  // absence of any document write, not a query back from the window manager.
  #[test]
  fn window_set_fullscreen_is_registered_and_leaves_the_document_alone() {
    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);
    let status_before = invoke(&webview, "document_status", serde_json::json!({}))
      .expect("document_status answers");
    let context_before = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");

    assert_eq!(
      invoke(
        &webview,
        "window_set_fullscreen",
        serde_json::json!({ "fullscreen": true }),
      )
      .expect("window_set_fullscreen answers"),
      serde_json::json!(true)
    );
    assert_eq!(
      invoke(
        &webview,
        "window_set_fullscreen",
        serde_json::json!({ "fullscreen": false }),
      )
      .expect("window_set_fullscreen answers"),
      serde_json::json!(false)
    );

    assert_eq!(
      invoke(&webview, "document_status", serde_json::json!({}))
        .expect("document_status answers"),
      status_before,
      "fullscreen is window state: the document status must not move"
    );
    assert_eq!(
      invoke(&webview, "cam_context", serde_json::json!({}))
        .expect("cam_context answers"),
      context_before,
      "fullscreen is window state: no layer may change"
    );
  }

  #[test]
  fn layer_set_visible_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);

    let hidden = invoke(
      &webview,
      "layer_set_visible",
      serde_json::json!({ "layerId": "top", "visible": false }),
    )
    .expect("layer_set_visible answers");
    assert_eq!(hidden["schema"], "cam-geometry@1");
    assert_eq!(hidden["historyDepth"], 1);
    assert_eq!(hidden["canUndo"], true);

    let context = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(context["layers"][0]["visible"], false);

    let refusal = invoke(
      &webview,
      "layer_set_visible",
      serde_json::json!({ "layerId": "missing", "visible": false }),
    )
    .expect_err("an unknown layer is refused");
    assert_eq!(refusal["code"], "layer_unknown");
  }

  // 154 T3 (S4, gap B3): the setup origin is a one-step undoable document edit published in
  // `cam_context` as `setupOrigin`, using the model's own serde spelling on the wire.
  #[test]
  fn board_set_origin_changes_setup_origin_as_one_undoable_step() {
    let rt = runtime_with(geometry_document());
    let context = cam_context_impl(&rt).expect("context");
    assert_eq!(context.setup_origin, OriginCorner::BottomLeft);

    let changed = board_set_origin_impl(&rt, OriginCorner::TopLeft).expect("set the origin");
    assert_eq!(changed.schema, "cam-geometry@1");
    assert_eq!(changed.history_depth, 1);
    assert!(changed.can_undo);
    assert!(!changed.can_redo);
    assert!(changed.created_entities.is_empty());
    assert!(changed.removed_entities.is_empty());
    assert!(changed.document.dirty);
    assert_eq!(
      cam_context_impl(&rt).expect("context").setup_origin,
      OriginCorner::TopLeft
    );

    let mut state = rt.0.lock().expect("runtime state");
    assert!(state.app.undo(), "setting the origin is one undo step");
    assert_eq!(state.app.document().board.origin, OriginCorner::BottomLeft);
  }

  #[test]
  fn board_set_origin_refuses_an_unknown_corner_before_touching_the_document() {
    let unknown = serde_json::json!("upper_left");
    assert!(
      serde_json::from_value::<OriginCorner>(unknown).is_err(),
      "the model's own deserialization refuses an unknown corner"
    );

    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);
    let refusal = invoke(
      &webview,
      "board_set_origin",
      serde_json::json!({ "corner": "upper_left" }),
    )
    .expect_err("an unknown corner is refused by deserialization");
    assert!(
      refusal.to_string().contains("upper_left"),
      "the deserialization error names the bad corner: {refusal}"
    );

    let status = invoke(&webview, "document_status", serde_json::json!({}))
      .expect("document_status answers");
    assert_eq!(status["dirty"], false);
    let context = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(context["setupOrigin"], "bottom_left");
  }

  #[test]
  fn board_set_origin_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);

    let changed = invoke(
      &webview,
      "board_set_origin",
      serde_json::json!({ "corner": "top_left" }),
    )
    .expect("board_set_origin answers");
    assert_eq!(changed["schema"], "cam-geometry@1");
    assert_eq!(changed["historyDepth"], 1);
    assert_eq!(changed["canUndo"], true);

    let context = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(context["setupOrigin"], "top_left");
  }

  // 145 T5 (S15): the three layer-property commands are registered and answer over IPC, the
  // re-read `cam_context` carries the value written, and each command's refusal keeps its own code.
  #[test]
  fn layer_set_role_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);

    let changed = invoke(
      &webview,
      "layer_set_role",
      serde_json::json!({ "layerId": "top", "role": "drill" }),
    )
    .expect("layer_set_role answers");
    assert_eq!(changed["schema"], "cam-geometry@1");
    assert_eq!(changed["historyDepth"], 1);
    assert_eq!(changed["canUndo"], true);

    let context = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(context["layers"][0]["role"], "drill");

    let refusal = invoke(
      &webview,
      "layer_set_role",
      serde_json::json!({ "layerId": "missing", "role": "drill" }),
    )
    .expect_err("an unknown layer is refused");
    assert_eq!(refusal["code"], "layer_unknown");
  }

  #[test]
  fn layer_set_side_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);

    let changed = invoke(
      &webview,
      "layer_set_side",
      serde_json::json!({ "layerId": "top", "side": "bottom" }),
    )
    .expect("layer_set_side answers");
    assert_eq!(changed["schema"], "cam-geometry@1");
    assert_eq!(changed["historyDepth"], 1);
    assert_eq!(changed["canUndo"], true);

    let context = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(context["layers"][0]["side"], "bottom");

    let refusal = invoke(
      &webview,
      "layer_set_side",
      serde_json::json!({ "layerId": "missing", "side": "bottom" }),
    )
    .expect_err("an unknown layer is refused");
    assert_eq!(refusal["code"], "layer_unknown");
  }

  #[test]
  fn layer_set_color_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime_with(geometry_document()));
    let webview = mock_webview(&app);

    // The refusal check runs on the pristine document, so a clean status after it is proof the
    // refusal wrote nothing.
    let refusal = invoke(
      &webview,
      "layer_set_color",
      serde_json::json!({ "layerId": "top", "color": "red" }),
    )
    .expect_err("a color that is not #RRGGBB is refused");
    assert_eq!(refusal["code"], "layer_color_invalid");

    let status = invoke(&webview, "document_status", serde_json::json!({}))
      .expect("document_status answers");
    assert!(!status["dirty"].as_bool().expect("dirty"), "a refusal must not dirty the document");

    let changed = invoke(
      &webview,
      "layer_set_color",
      serde_json::json!({ "layerId": "top", "color": "#12ab34" }),
    )
    .expect("layer_set_color answers");
    assert_eq!(changed["schema"], "cam-geometry@1");
    assert_eq!(changed["historyDepth"], 1);
    assert_eq!(changed["canUndo"], true);

    let context = invoke(&webview, "cam_context", serde_json::json!({}))
      .expect("cam_context answers");
    assert_eq!(context["layers"][0]["color"], "#12ab34");
  }

  // 145 T5 (S15): the layer form reads every property from `cam_context`, so the per-layer DTO
  // publishes the color the model stores — never a derived value and never a default.
  #[test]
  fn cam_context_publishes_each_layer_color_from_the_model() {
    let rt = runtime_with(geometry_document());

    let context = cam_context_impl(&rt).expect("context");
    assert_eq!(context.layers[0].color, "#dc5a5a");
  }

  // 145 T5 (S15): a layer's role, side and color are writable properties. Each is one undoable
  // document step served by its own command, and each refusal — an unknown layer, or a color that
  // is not `#RRGGBB` — writes nothing: no history step, no dirty change.
  #[test]
  fn layer_set_role_changes_the_role_as_one_undoable_step() {
    let rt = runtime_with(geometry_document());

    let changed = layer_set_role_impl(&rt, "top".to_owned(), cam_model::LayerRole::Drill)
      .expect("change the layer role");
    assert_eq!(changed.schema, "cam-geometry@1");
    assert_eq!(changed.history_depth, 1);
    assert!(changed.can_undo);
    assert!(!changed.can_redo);
    assert!(changed.created_entities.is_empty());
    assert!(changed.removed_entities.is_empty());
    let context = cam_context_impl(&rt).expect("context");
    assert_eq!(context.layers[0].role, cam_model::LayerRole::Drill);

    let mut state = rt.0.lock().expect("runtime state");
    assert!(state.app.undo(), "the role change is an undoable step");
    assert_eq!(
      state.app.document().layers[0].role,
      cam_model::LayerRole::CopperTop
    );
  }

  #[test]
  fn layer_set_role_refuses_an_unknown_layer_without_touching_the_document() {
    let rt = runtime_with(geometry_document());
    let (before, depth) = {
      let state = rt.0.lock().expect("runtime state");
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
      )
    };

    let refusal = layer_set_role_impl(&rt, "missing".to_owned(), cam_model::LayerRole::Drill)
      .expect_err("an unknown layer is refused");

    assert_eq!(refusal.code, "layer_unknown");
    assert_eq!(refusal.message, "layer \"missing\" does not exist");
    let state = rt.0.lock().expect("runtime state");
    assert_eq!(
      serde_json::to_string(state.app.document()).expect("the document serialises"),
      before,
      "a refusal must not touch the document"
    );
    assert_eq!(
      state.app.history_depth(),
      depth,
      "a refusal must not grow the undo history"
    );
  }

  #[test]
  fn layer_set_side_changes_the_side_as_one_undoable_step() {
    let rt = runtime_with(geometry_document());

    let changed = layer_set_side_impl(&rt, "top".to_owned(), cam_model::Side::Bottom)
      .expect("change the layer side");
    assert_eq!(changed.schema, "cam-geometry@1");
    assert_eq!(changed.history_depth, 1);
    assert!(changed.can_undo);
    assert!(!changed.can_redo);
    let context = cam_context_impl(&rt).expect("context");
    assert_eq!(context.layers[0].side, cam_model::Side::Bottom);

    let mut state = rt.0.lock().expect("runtime state");
    assert!(state.app.undo(), "the side change is an undoable step");
    assert_eq!(state.app.document().layers[0].side, cam_model::Side::Top);
  }

  #[test]
  fn layer_set_side_refuses_an_unknown_layer_without_touching_the_document() {
    let rt = runtime_with(geometry_document());
    let (before, depth) = {
      let state = rt.0.lock().expect("runtime state");
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
      )
    };

    let refusal = layer_set_side_impl(&rt, "missing".to_owned(), cam_model::Side::Bottom)
      .expect_err("an unknown layer is refused");

    assert_eq!(refusal.code, "layer_unknown");
    let state = rt.0.lock().expect("runtime state");
    assert_eq!(
      serde_json::to_string(state.app.document()).expect("the document serialises"),
      before,
      "a refusal must not touch the document"
    );
    assert_eq!(
      state.app.history_depth(),
      depth,
      "a refusal must not grow the undo history"
    );
  }

  #[test]
  fn layer_set_color_changes_the_color_as_one_undoable_step() {
    let rt = runtime_with(geometry_document());

    let changed = layer_set_color_impl(&rt, "top".to_owned(), "#12ab34".to_owned())
      .expect("change the layer color");
    assert_eq!(changed.schema, "cam-geometry@1");
    assert_eq!(changed.history_depth, 1);
    assert!(changed.can_undo);
    assert!(!changed.can_redo);
    let context = cam_context_impl(&rt).expect("context");
    assert_eq!(context.layers[0].color, "#12ab34");

    let mut state = rt.0.lock().expect("runtime state");
    assert!(state.app.undo(), "the color change is an undoable step");
    assert_eq!(state.app.document().layers[0].color, "#dc5a5a");
  }

  #[test]
  fn layer_set_color_refuses_a_color_that_is_not_rrggbb_without_touching_the_document() {
    let rt = runtime_with(geometry_document());
    let (before, depth) = {
      let state = rt.0.lock().expect("runtime state");
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
      )
    };

    for color in ["", "red", "#abc", "#12345", "#1234567", "#12Gg34"] {
      let refusal = layer_set_color_impl(&rt, "top".to_owned(), color.to_owned())
        .expect_err("a color that is not #RRGGBB is refused");
      assert_eq!(refusal.code, "layer_color_invalid", "color {color:?}");
      assert_eq!(
        refusal.message,
        format!("a layer's color must be #RRGGBB, got {color:?}"),
        "color {color:?}"
      );
    }
    let state = rt.0.lock().expect("runtime state");
    assert_eq!(
      serde_json::to_string(state.app.document()).expect("the document serialises"),
      before,
      "a refusal must not touch the document"
    );
    assert_eq!(
      state.app.history_depth(),
      depth,
      "a refusal must not grow the undo history"
    );
  }

  #[test]
  fn layer_set_color_refuses_an_unknown_layer_without_touching_the_document() {
    let rt = runtime_with(geometry_document());
    let (before, depth) = {
      let state = rt.0.lock().expect("runtime state");
      (
        serde_json::to_string(state.app.document()).expect("the document serialises"),
        state.app.history_depth(),
      )
    };

    let refusal = layer_set_color_impl(&rt, "missing".to_owned(), "#12ab34".to_owned())
      .expect_err("an unknown layer is refused");

    assert_eq!(refusal.code, "layer_unknown");
    let state = rt.0.lock().expect("runtime state");
    assert_eq!(
      serde_json::to_string(state.app.document()).expect("the document serialises"),
      before,
      "a refusal must not touch the document"
    );
    assert_eq!(
      state.app.history_depth(),
      depth,
      "a refusal must not grow the undo history"
    );
  }

  fn write_import_file(dir: &Path, name: &str, tools: &[cam_store::tools::StoredTool]) -> PathBuf {
    let path = dir.join(name);
    let text = cam_store::tool_file::to_json(tools).expect("serialize");
    fs::write(&path, text).expect("write import file");
    path
  }

  #[test]
  fn tool_library_import_add_skips_duplicates_and_reports_counts() {
    let dir = library_dir("tool-import-add");
    let mut existing = library_tool(
      "flat-1",
      "Flat 1.0 mm",
      cam_store::tools::ToolKind::FlatEndMill,
      Some(1),
    );
    existing.geometry.num_flutes = Some(1);
    seed_library(&dir, std::slice::from_ref(&existing));
    let rt = runtime_with_data_dir(&dir);

    // Collides by id (different name/number), by name (case/whitespace, different id/number), by number.
    let mut by_id = library_tool("flat-1", "Other name", cam_store::tools::ToolKind::FlatEndMill, Some(99));
    by_id.geometry.num_flutes = Some(1);
    let mut by_name = library_tool("other-id", "  flat 1.0 MM  ", cam_store::tools::ToolKind::FlatEndMill, Some(98));
    by_name.geometry.num_flutes = Some(1);
    let mut by_number = library_tool("third-id", "Third", cam_store::tools::ToolKind::FlatEndMill, Some(1));
    by_number.geometry.num_flutes = Some(1);
    let mut fresh = library_tool("fresh-1", "Fresh 2.0 mm", cam_store::tools::ToolKind::FlatEndMill, Some(2));
    fresh.geometry.num_flutes = Some(2);
    fresh.geometry.diameter = Some(Length::from_mm(2.0));

    let file = write_import_file(&dir, "import.json", &[by_id, by_name, by_number, fresh.clone()]);
    let result = tool_import_impl(
      &rt,
      ToolImportRequest {
        path: file.to_string_lossy().into_owned(),
        mode: ToolImportMode::Add,
        expected_fingerprint: None,
      },
    )
    .expect("import add");

    assert_eq!(result.added, 1);
    assert_eq!(result.skipped, 3);
    assert_eq!(result.replaced, 0);

    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups[0].count, 2);
    let names: Vec<String> = tree.groups[0].tools.iter().map(|t| t.name.clone()).collect();
    assert!(names.contains(&"Flat 1.0 mm".to_string()));
    assert!(names.contains(&"Fresh 2.0 mm".to_string()));

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_import_replace_swaps_library_and_reports_replaced_count() {
    let dir = library_dir("tool-import-replace");
    seed_library(
      &dir,
      &[
        library_tool("a", "A", cam_store::tools::ToolKind::FlatEndMill, Some(1)),
        library_tool("b", "B", cam_store::tools::ToolKind::Drill, Some(2)),
      ],
    );
    let rt = runtime_with_data_dir(&dir);
    let replacement = vec![library_tool(
      "c",
      "C",
      cam_store::tools::ToolKind::VBit,
      Some(5),
    )];
    let file = write_import_file(&dir, "replace.json", &replacement);

    // A replace that destroys tools carries the fingerprint the operator reviewed (135 S3).
    let peek = tool_import_peek_impl(&ToolImportRequest {
      path: file.to_string_lossy().into_owned(),
      mode: ToolImportMode::Replace,
      expected_fingerprint: None,
    })
    .expect("peek");
    let result = tool_import_impl(
      &rt,
      ToolImportRequest {
        path: file.to_string_lossy().into_owned(),
        mode: ToolImportMode::Replace,
        expected_fingerprint: Some(peek.fingerprint),
      },
    )
    .expect("replace");

    assert_eq!(result.added, 1);
    assert_eq!(result.skipped, 0);
    assert_eq!(result.replaced, 2);

    let tree = tool_tree_impl(&rt).expect("tree");
    assert_eq!(tree.groups.len(), 1);
    assert_eq!(tree.groups[0].kind, "v-bit");
    assert_eq!(tree.groups[0].tools[0].id, "c");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_import_replace_without_fingerprint_is_refused_over_a_library_with_tools() {
    let dir = library_dir("tool-import-fingerprint-required");
    seed_library(
      &dir,
      &[
        library_tool("a", "A", cam_store::tools::ToolKind::FlatEndMill, Some(1)),
        library_tool("b", "B", cam_store::tools::ToolKind::Drill, Some(2)),
      ],
    );
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");
    let file = write_import_file(
      &dir,
      "replace.json",
      &[library_tool(
        "c",
        "C",
        cam_store::tools::ToolKind::VBit,
        Some(5),
      )],
    );

    // The confirmation of a destructive replace lives in the interface; a caller that skips the
    // peek cannot erase the library it never reviewed (135 S3/S4).
    let err = tool_import_impl(
      &rt,
      ToolImportRequest {
        path: file.to_string_lossy().into_owned(),
        mode: ToolImportMode::Replace,
        expected_fingerprint: None,
      },
    )
    .expect_err("a replace without a fingerprint must not destroy tools");
    assert_eq!(err.code, "tool_import_fingerprint_required");
    assert!(err.message.contains("no fingerprint"));
    assert!(err.message.contains("tool_library_import_peek"));

    // Refused before writing: not a byte of the library changed and the tools are still the old ones.
    assert_eq!(fs::read(dir.join("tools.sqlite")).expect("after refusal"), before);
    let tree = tool_tree_impl(&rt).expect("tree");
    let ids: Vec<String> = tree
      .groups
      .iter()
      .flat_map(|g| g.tools.iter().map(|t| t.id.clone()))
      .collect();
    assert_eq!(ids, vec!["a".to_string(), "b".to_string()]);

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_import_replace_over_an_existing_empty_library_needs_no_fingerprint() {
    let dir = library_dir("tool-import-empty-library");
    // An existing library file, created and migrated by the store's own writer, holding no tools:
    // the export→import flow on a fresh installation that the absent-library test does not cover.
    seed_library(&dir, &[]);
    let path = dir.join("tools.sqlite");
    assert!(path.is_file(), "the empty library exists on disk");
    let rt = runtime_with_data_dir(&dir);
    let file = write_import_file(
      &dir,
      "replace.json",
      &[library_tool(
        "c",
        "C",
        cam_store::tools::ToolKind::VBit,
        Some(5),
      )],
    );

    // An empty library has nothing to lose, so the fingerprint stays optional (135 S3): the replace
    // succeeds and reports what it did, with `replaced` counting the tools it never held.
    let result = tool_import_impl(
      &rt,
      ToolImportRequest {
        path: file.to_string_lossy().into_owned(),
        mode: ToolImportMode::Replace,
        expected_fingerprint: None,
      },
    )
    .expect("an empty library has nothing to lose");
    assert_eq!(result.added, 1);
    assert_eq!(result.skipped, 0);
    assert_eq!(result.replaced, 0);

    let tree = tool_tree_impl(&rt).expect("tree");
    let ids: Vec<String> = tree
      .groups
      .iter()
      .flat_map(|g| g.tools.iter().map(|t| t.id.clone()))
      .collect();
    assert_eq!(ids, vec!["c".to_string()]);

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_import_invalid_file_leaves_library_unchanged_for_add_and_replace() {
    let dir = library_dir("tool-import-invalid");
    seed_library(
      &dir,
      &[library_tool(
        "flat-1",
        "Flat 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(1),
      )],
    );
    let rt = runtime_with_data_dir(&dir);
    let path = dir.join("tools.sqlite");
    let before = fs::read(&path).expect("seeded");

    let bad = dir.join("bad.json");
    fs::write(&bad, "{ not json").expect("write bad file");

    let err_add = tool_import_impl(
      &rt,
      ToolImportRequest {
        path: bad.to_string_lossy().into_owned(),
        mode: ToolImportMode::Add,
        expected_fingerprint: None,
      },
    )
    .expect_err("invalid json must fail");
    assert_eq!(err_add.code, "tool_import_malformed_json");
    assert_eq!(fs::read(&path).expect("after add"), before);

    let err_replace = tool_import_impl(
      &rt,
      ToolImportRequest {
        path: bad.to_string_lossy().into_owned(),
        mode: ToolImportMode::Replace,
        expected_fingerprint: None,
      },
    )
    .expect_err("invalid json must fail");
    assert_eq!(err_replace.code, "tool_import_malformed_json");
    assert_eq!(fs::read(&path).expect("after replace"), before);

    // A structurally valid JSON but unknown kind is also refused and leaves library untouched.
    let bad_kind = dir.join("bad-kind.json");
    fs::write(
      &bad_kind,
      r#"{"format":"campilot-tool-library","version":1,"tools":[{"id":"x","name":"X","kind":"laser","diameter_mm":1.0,"flutes":1,"tool_number":1}]}"#,
    )
    .expect("write");
    let err_kind = tool_import_impl(
      &rt,
      ToolImportRequest {
        path: bad_kind.to_string_lossy().into_owned(),
        mode: ToolImportMode::Add,
        expected_fingerprint: None,
      },
    )
    .expect_err("unknown kind must fail");
    assert_eq!(err_kind.code, "tool_import_unknown_kind");
    assert_eq!(fs::read(&path).expect("after bad kind"), before);

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_import_peek_reports_count_and_fingerprint_and_writes_nothing() {
    let dir = library_dir("tool-import-peek");
    seed_library(
      &dir,
      &[
        library_tool("a", "A", cam_store::tools::ToolKind::FlatEndMill, Some(1)),
        library_tool("b", "B", cam_store::tools::ToolKind::Drill, Some(2)),
      ],
    );
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");
    let file = write_import_file(
      &dir,
      "peek.json",
      &[library_tool(
        "c",
        "C",
        cam_store::tools::ToolKind::VBit,
        Some(5),
      )],
    );

    let peek = tool_import_peek_impl(&ToolImportRequest {
      path: file.to_string_lossy().into_owned(),
      mode: ToolImportMode::Replace,
      expected_fingerprint: None,
    })
    .expect("peek");

    assert_eq!(peek.count, 1);
    assert_eq!(peek.fingerprint, tool_file_fingerprint(&fs::read_to_string(&file).unwrap()));
    // Peek must not touch the library.
    assert_eq!(fs::read(dir.join("tools.sqlite")).expect("after peek"), before);

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_import_replace_refuses_mismatched_fingerprint_and_leaves_library_unchanged() {
    let dir = library_dir("tool-import-stale-fingerprint");
    seed_library(
      &dir,
      &[library_tool(
        "flat-1",
        "Flat 1.0 mm",
        cam_store::tools::ToolKind::FlatEndMill,
        Some(1),
      )],
    );
    let rt = runtime_with_data_dir(&dir);
    let before = fs::read(dir.join("tools.sqlite")).expect("seeded");
    let file = write_import_file(
      &dir,
      "replace.json",
      &[library_tool(
        "c",
        "C",
        cam_store::tools::ToolKind::VBit,
        Some(5),
      )],
    );
    let peek = tool_import_peek_impl(&ToolImportRequest {
      path: file.to_string_lossy().into_owned(),
      mode: ToolImportMode::Replace,
      expected_fingerprint: None,
    })
    .expect("peek");

    // Change the file after it was reviewed.
    let changed = library_tool("d", "D", cam_store::tools::ToolKind::Drill, Some(9));
    fs::write(&file, cam_store::tool_file::to_json(&[changed]).expect("serialize"))
      .expect("rewrite");

    let err = tool_import_impl(
      &rt,
      ToolImportRequest {
        path: file.to_string_lossy().into_owned(),
        mode: ToolImportMode::Replace,
        expected_fingerprint: Some(peek.fingerprint),
      },
    )
    .expect_err("changed file must be refused");
    assert_eq!(err.code, "tool_import_changed_since_confirm");
    assert!(err.message.contains("changed since it was confirmed"));
    // The library is byte-identical: nothing was written.
    assert_eq!(fs::read(dir.join("tools.sqlite")).expect("after refusal"), before);

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn tool_library_export_then_import_into_empty_library_reproduces_ids_and_count() {
    let dir = library_dir("tool-export-roundtrip");
    let mut t1 = library_tool("flat-1", "Flat 1.0 mm", cam_store::tools::ToolKind::FlatEndMill, Some(1));
    t1.geometry.num_flutes = Some(2);
    let mut t2 = library_tool("drill-1", "Drill 0.8 mm", cam_store::tools::ToolKind::Drill, Some(2));
    t2.geometry.diameter = Some(Length::from_mm(0.8));
    t2.geometry.included_angle = Some(cam_units::Angle::from_degrees(118.0));
    t2.geometry.num_flutes = Some(2);
    seed_library(&dir, &[t1, t2]);
    let rt = runtime_with_data_dir(&dir);
    let export_path = dir.join("export.json");

    let exported = tool_export_impl(
      &rt,
      ToolExportRequest {
        path: export_path.to_string_lossy().into_owned(),
      },
    )
    .expect("export");
    assert_eq!(exported.count, 2);

    let dir2 = library_dir("tool-export-roundtrip-target");
    let rt2 = runtime_with_data_dir(&dir2);
    let imported = tool_import_impl(
      &rt2,
      ToolImportRequest {
        path: export_path.to_string_lossy().into_owned(),
        mode: ToolImportMode::Replace,
        expected_fingerprint: None,
      },
    )
    .expect("import");
    assert_eq!(imported.added, 2);
    assert_eq!(imported.replaced, 0);

    let tree = tool_tree_impl(&rt2).expect("tree");
    let mut ids: Vec<String> = tree
      .groups
      .iter()
      .flat_map(|g| g.tools.iter().map(|t| t.id.clone()))
      .collect();
    ids.sort();
    assert_eq!(ids, vec!["drill-1".to_string(), "flat-1".to_string()]);

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir2);
  }

  // 145 T7 (S19): the import publishes a polled progress instead of blocking the readers. The
  // stage is carried beside the runtime lock (see `AppRuntime`), so a progress read answers
  // without taking the lock and can never be delayed by the import itself.
  #[test]
  fn import_progress_answers_inactive_when_no_import_is_running() {
    let rt = runtime();

    let progress = import_progress_impl(&rt).expect("progress");
    assert_eq!(progress.schema, "cam-import-progress@1");
    assert!(!progress.active);
    assert_eq!(progress.stage, None);
  }

  // The barrier refuses before anything is parsed, so a refused import never reports progress:
  // the bar must not say "importing" about an import that never started.
  #[test]
  fn import_progress_never_starts_when_the_discard_barrier_refuses() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
      .join("../fixtures/gerber/pour-with-clears.gbr");
    assert!(fixture.is_file(), "gerber fixture missing");

    let rt = dirty_runtime();
    let refusal = open_board_sources_impl(&rt, fixture.to_string_lossy().into_owned(), false)
      .expect_err("the discard is not confirmed");
    assert_eq!(refusal.code, "document_unsaved");

    let progress = import_progress_impl(&rt).expect("progress");
    assert!(!progress.active, "a refused import never reports progress");
    assert_eq!(progress.stage, None);
  }

  // A failed import ends the progress the same way a successful one does: inactive. A later
  // `document_status` must be unaffected — the document is exactly as it was.
  #[test]
  fn import_progress_is_cleared_after_a_failed_import() {
    let missing = std::env::temp_dir().join(format!(
      "camcraft-import-progress-missing-{}",
      std::process::id()
    ));

    let rt = runtime();
    let refusal = open_board_sources_impl(&rt, missing.to_string_lossy().into_owned(), true)
      .expect_err("a missing folder cannot be imported");
    assert_eq!(refusal.code, "board_sources_import_failed");

    let progress = import_progress_impl(&rt).expect("progress");
    assert!(!progress.active, "a failed import must not leave progress active");
    assert_eq!(progress.stage, None);
    let status = document_status_impl(&rt).expect("status");
    assert_eq!(status.layer_count, 0, "the failed import wrote nothing");
  }

  // The command the page polls is served over the same registration every other command uses.
  #[test]
  fn import_progress_answers_over_ipc() {
    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);

    let progress = invoke(&webview, "import_progress", serde_json::json!({}))
      .expect("the command the shell polls must be registered");
    assert_eq!(progress["active"], serde_json::Value::Bool(false));
    assert_eq!(progress["stage"], serde_json::Value::Null);
  }

  // The criterion's own import, `fixtures/corpus/kicad-2l-simple`, must not block the readers
  // while it runs: `document_status` answers before the import command finishes, and the polled
  // stage advances from `reading` to `applying` within that same import.
  //
  // What makes this a handshake and not a timing test: the stage is read beside the runtime lock,
  // so the observations below never collide with the worker's own lock use, and the runtime lock
  // itself is the gate — once this thread holds it, the import cannot finish, so what it
  // publishes while parked is observed as a fact, not as a race winner. The one measured margin
  // is between this thread seeing the `reading` stage and holding the lock: the corpus takes
  // seconds to parse in this profile (the pristine-import test prints it) and the handshake takes
  // microseconds.
  #[test]
  fn document_status_answers_while_the_import_is_running_and_the_stage_advances() {
    let dir =
      PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    assert!(
      dir.is_dir(),
      "fixtures/corpus is part of the repository: {} is missing",
      dir.display()
    );

    let rt = Arc::new(runtime());
    let worker = {
      let rt = Arc::clone(&rt);
      std::thread::spawn(move || {
        open_board_sources_impl(&rt, dir.to_string_lossy().into_owned(), true)
      })
    };

    // Handshake: the import has started reading.
    let reading_deadline = Instant::now() + Duration::from_secs(60);
    loop {
      if rt.import_stage() == Some(ImportStage::Reading) {
        break;
      }
      assert!(
        Instant::now() < reading_deadline,
        "timed out waiting for the import to reach the reading stage"
      );
      std::thread::sleep(Duration::from_millis(1));
    }

    // While the import command is still running, `document_status` answers — with the document
    // the import has not replaced yet.
    let status = document_status_impl(&rt).expect("document_status must answer during the import");
    assert_eq!(status.layer_count, 0, "the import has not been applied yet");

    // The proof that the answer above landed before the import finished: with the runtime lock
    // held, the import cannot finish, and its stage is still `reading` — set before the parse,
    // cleared only after the apply.
    let state = rt.0.lock().expect("runtime lock");
    assert_eq!(
      rt.import_stage(),
      Some(ImportStage::Reading),
      "document_status answered while the import was still running"
    );

    // The stage advances while the import is parked at the apply gate: with the lock held, the
    // worker can only finish the parse and publish `applying`, never complete the import.
    let applying_deadline = Instant::now() + Duration::from_secs(60);
    loop {
      if rt.import_stage() == Some(ImportStage::Applying) {
        break;
      }
      assert!(
        Instant::now() < applying_deadline,
        "timed out waiting for the import to reach the applying stage"
      );
      std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
      state.app.document().layers.len(),
      0,
      "the apply has not run while the stage says applying"
    );
    drop(state);

    let result = worker.join().expect("the import thread did not panic");
    let dto = result.expect("the corpus import succeeds");
    assert_eq!(dto.imported_count, 8);
    assert_eq!(dto.document.layer_count, 8);

    // The progress ends cleanly: a later read is inactive and `document_status` is unaffected.
    let progress = import_progress_impl(&rt).expect("progress after the import");
    assert!(!progress.active);
    assert_eq!(progress.stage, None);
    let status = document_status_impl(&rt).expect("status after the import");
    assert_eq!(status.layer_count, 8);
  }

  /// `tool_kinds` gained the panic boundary like every other command (145 T9, S21), which made
  /// its answer type a `Result`: over the boundary a success still crosses as the bare list the
  /// Type selector reads, not an envelope, and the slugs are unchanged.
  #[test]
  fn tool_kinds_still_answers_the_bare_list_over_ipc() {
    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);
    let answer = invoke(&webview, "tool_kinds", serde_json::json!({})).expect("the list");
    let kinds = answer
      .as_array()
      .expect("the answer is the bare list, not a refusal envelope");
    let slugs: Vec<&str> = kinds
      .iter()
      .map(|kind| kind["slug"].as_str().expect("a slug"))
      .collect();
    assert_eq!(
      slugs,
      vec![
        "flat-end-mill",
        "ball-nose",
        "corner-radius",
        "v-bit",
        "engraving",
        "drill",
        "isolation-mill"
      ]
    );
  }

  /// 145 T9 (S21) — the test-only command the panic test drives: a body that panics on purpose,
  /// wrapped by the same [`catch_command_panics`] every shipped command body runs inside, so the
  /// test exercises the real refusal path without a deliberate panic in production code.
  #[tauri::command]
  fn panic_probe() -> Result<(), CommandErrorDto> {
    catch_command_panics(|| -> Result<(), CommandErrorDto> {
      panic!("forced panic for the test");
    })
  }

  /// An app that registers the panic probe, so the test drives it the way the shell drives a
  /// command: the same mock-runtime IPC harness the registered-command tests use.
  fn app_with_panic_probe(
    runtime: AppRuntime,
  ) -> tauri::App<tauri::test::MockRuntime> {
    tauri::test::mock_builder()
      .manage(runtime)
      .invoke_handler(tauri::generate_handler![panic_probe])
      .build(tauri::test::mock_context(tauri::test::noop_assets()))
      .expect("the mock app builds")
  }

  /// Puts the hook that was installed before the test back, even when an assertion fails: the
  /// panic hook is process-wide, and the harness's own hook has to keep reporting the panics of
  /// every other test after this one is done.
  struct RestoreHook(Option<Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send>>);

  impl Drop for RestoreHook {
    fn drop(&mut self) {
      if let Some(previous) = self.0.take() {
        std::panic::set_hook(previous);
      }
    }
  }

  /// 145 T9 (S21): a provoked panic in a command leaves an entry with its message in the log file
  /// under the data dir, and the refusal the window receives carries the panic's text and the
  /// path of that same file.
  #[test]
  fn a_panicking_command_leaves_a_log_entry_and_answers_a_refusal_naming_it() {
    let dir = archive_dir("panic-log");
    let restore = RestoreHook(Some(std::panic::take_hook()));
    install_panic_hook(Some(dir.as_path()));
    let log_path = log_file(&dir);
    assert_eq!(
      PANIC_LOG_PATH.get(),
      Some(&log_path),
      "the hook and the refusal name the one log file"
    );

    let app = app_with_panic_probe(runtime());
    let webview = mock_webview(&app);
    let refusal = invoke(&webview, "panic_probe", serde_json::json!({}))
      .expect_err("a provoked panic is a refusal, not a crashed invoke");
    assert_eq!(refusal["code"], serde_json::json!("command_panicked"));
    let message = refusal["message"].as_str().expect("the refusal says why");
    assert!(
      message.contains("forced panic for the test"),
      "the refusal names the panic: {message}"
    );
    assert!(
      message.contains(log_path.to_string_lossy().as_ref()),
      "the refusal names the log file: {message}"
    );

    let log = fs::read_to_string(&log_path).expect("the panic left a log entry");
    assert!(
      log.contains("forced panic for the test"),
      "the entry carries the message: {log}"
    );

    drop(restore);
    let _ = fs::remove_dir_all(&dir);
  }

  // -------------------------------------------------------------------------------------------
  // 148 T1 (S1 · G-EXP-02 + S2 · G-EXP-03): the document export and the view capture the window
  // reaches over IPC. The export writes the same bytes `cam-cli export --format dxf` writes over
  // the same document — both call the one producer, `cam_export::export_bytes`
  // (`cam-cli/src/commands/export.rs`) — and the capture writes the PNG bytes the webview encoded.
  // -------------------------------------------------------------------------------------------

  /// A real 1×1 RGBA PNG: the smallest file an image reader opens, so the write test is about the
  /// bytes crossing the boundary, not about the encoder.
  const ONE_BY_ONE_PNG: [u8; 70] = [
    137, 80, 78, 71, 13, 10, 26, 10, // signature
    0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, // IHDR
    0, 0, 0, 13, 73, 68, 65, 84, 120, 218, 99, 100, 96, 248, 95, 15, 0, 2, 135, 1, 128, 235, 71,
    186, 146, // IDAT
    0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130, // IEND
  ];

  /// The same image as the webview hands it over: the base64 `toDataURL` spells, decoded by the
  /// command. The write test checks the two spellings agree, since the file it reads back is
  /// `ONE_BY_ONE_PNG`.
  const ONE_BY_ONE_PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

  fn unique_temporary(extension: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .expect("time")
      .as_nanos();
    std::env::temp_dir().join(format!(
      "camcraft-148-{extension}-{}-{nanos}.{extension}",
      std::process::id()
    ))
  }

  #[test]
  fn document_export_write_is_registered_and_writes_the_cli_dxf_bytes_over_ipc() {
    let app = toolpath_app(runtime_with(authoring_document()));
    let webview = mock_webview(&app);
    let out = unique_temporary("dxf");

    let answer = invoke(
      &webview,
      "document_export_write",
      request_body(serde_json::json!({
        "outPath": out.to_string_lossy(),
      })),
    )
    .expect("the registered export command answers");

    let expected = cam_export::export_bytes(&authoring_document(), cam_export::Format::Dxf)
      .expect("the document exports");
    assert_eq!(
      answer,
      serde_json::json!({
        "schema": "cam-export-file@1",
        "path": out.to_string_lossy(),
        "bytes": expected.len(),
      })
    );
    // The file the window wrote is byte for byte the file the CLI writes over the same document:
    // one producer, so a diff between the two exports means the document changed, never the writer.
    assert_eq!(
      fs::read(&out).expect("the export wrote the file"),
      expected,
      "the window's DXF is the CLI's DXF"
    );
    let _ = fs::remove_file(&out);
  }

  #[test]
  fn document_export_write_refuses_by_code_names_the_reason_and_writes_nothing_over_ipc() {
    // A layer id the DXF reader would silently alter: the control character the format's writer
    // refuses (`cam-export/src/dxf.rs`), the same refusal the CLI prints for the same document.
    let mut document = authoring_document();
    document.layers[0].id = "top\u{7}".into();
    let app = toolpath_app(runtime_with(document));
    let webview = mock_webview(&app);
    let out = unique_temporary("dxf");
    // A file already sitting at the destination the operator chose: a refusal is before the write,
    // so what the window refuses must never cost that file one byte.
    std::fs::write(&out, b"not a drawing\n").expect("the sentinel writes");

    let refused = {
      let mut document = authoring_document();
      document.layers[0].id = "top\u{7}".into();
      cam_export::export_bytes(&document, cam_export::Format::Dxf)
        .expect_err("the document should be refused")
        .to_string()
    };
    let rejection = invoke(
      &webview,
      "document_export_write",
      request_body(serde_json::json!({
        "outPath": out.to_string_lossy(),
      })),
    )
    .expect_err("a document the format does not carry is refused");

    assert_eq!(
      rejection,
      serde_json::json!({
        "code": "export_refused",
        // The message is the CLI's own form for the same refusal, verbatim.
        "message": refused,
      })
    );
    assert_eq!(
      fs::read(&out).expect("the sentinel survives"),
      b"not a drawing\n",
      "a refused export writes no file"
    );
    let _ = fs::remove_file(&out);
  }

  #[test]
  fn view_image_write_is_registered_and_writes_the_captured_png_bytes_over_ipc() {
    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);
    let out = unique_temporary("png");

    let answer = invoke(
      &webview,
      "view_image_write",
      request_body(serde_json::json!({
        "outPath": out.to_string_lossy(),
        "pngBase64": ONE_BY_ONE_PNG_BASE64,
      })),
    )
    .expect("the registered view-capture command answers");

    assert_eq!(
      answer,
      serde_json::json!({
        "schema": "cam-view-image@1",
        "path": out.to_string_lossy(),
        "bytes": ONE_BY_ONE_PNG.len(),
      })
    );
    assert_eq!(
      fs::read(&out).expect("the capture wrote the file"),
      ONE_BY_ONE_PNG,
      "the file holds the PNG the webview encoded, byte for byte"
    );
    let _ = fs::remove_file(&out);
  }

  #[test]
  fn view_image_write_refuses_bytes_that_are_not_a_png_and_writes_nothing() {
    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);
    let out = unique_temporary("png");
    std::fs::write(&out, b"not an image\n").expect("the sentinel writes");

    let rejection = invoke(
      &webview,
      "view_image_write",
      request_body(serde_json::json!({
        "outPath": out.to_string_lossy(),
        // base64 of [1, 2, 3]: decodes, and is not a PNG.
        "pngBase64": "AQID",
      })),
    )
    .expect_err("payload that is not a PNG is refused");

    assert_eq!(
      rejection,
      serde_json::json!({
        "code": "view_bytes_invalid",
        "message": "the captured view is not a PNG image (its signature is not a PNG's), so no file was written",
      })
    );
    assert_eq!(
      fs::read(&out).expect("the sentinel survives"),
      b"not an image\n",
      "a refused capture writes no file"
    );
    let _ = fs::remove_file(&out);
  }

  // --------------------------------------------------------------------------------------------
  // 148 T2 (S4 · G-EXP-05): the post-processor catalog. A `.pp` copied into the app's data dir
  // appears in the selector without its path being typed, the chosen file is validated with
  // `parse_post` before it is used, and an invalid `.pp` is refused naming the file while the
  // current post stays exactly as it was.
  // --------------------------------------------------------------------------------------------

  /// A data directory of this test's own for the posts it writes, removed by the test that made it.
  fn posts_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
      "camcraft-tauri-posts-{name}-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
  }

  /// The catalog as the page receives it.
  fn catalog_json(result: Result<PostCatalogDto, CommandErrorDto>) -> serde_json::Value {
    serde_json::to_value(result.expect("the catalog answers")).expect("json")
  }

  /// The refusal as the page receives it: the stable code and the refusal's own sentence.
  fn post_refusal_json(
    result: Result<SettingsDto, CommandErrorDto>,
  ) -> serde_json::Value {
    let err = result.expect_err("the command must refuse");
    serde_json::to_value(&err).expect("json")
  }

  /// A runtime whose data dir is `dir`, which is how the host finds the posts it catalogs.
  fn runtime_with_posts(dir: &Path) -> AppRuntime {
    AppRuntime(
      Mutex::new(RuntimeState {
        app: AppState::new(Document::new(Board::default_board())),
        path: None,
        extras: BTreeMap::new(),
        data_dir: Some(dir.to_path_buf()),
        recents: Vec::new(),
        settings: SettingsDto::default(),
      }),
      AtomicU8::new(IMPORT_STAGE_IDLE),
    )
  }

  /// A `.pp` copied into the data dir appears in the catalog without its path being typed, next to
  /// the posts the crate embeds; an invalid `.pp` is listed too, named by its file, because the
  /// refusal the criterion asks for happens when it is chosen, not when it is listed.
  #[test]
  fn list_posts_lists_the_builtin_posts_and_every_pp_in_the_data_dir() {
    let dir = posts_dir("catalog");
    fs::write(dir.join("my-post.pp"), cam_post::GRBL_POST).expect("the valid post writes");
    fs::write(dir.join("broken.pp"), "this is not a post").expect("the invalid post writes");
    fs::write(dir.join("notes.txt"), "not a post at all").expect("the non-post writes");
    let rt = runtime_with_posts(&dir);

    let catalog = catalog_json(list_posts_impl(&rt));
    assert_eq!(catalog["schema"], "cam-post-catalog@1");
    let posts = catalog["posts"].as_array().expect("the post list");

    // The embedded posts come first, in the crate's own order, named as the dialect names itself.
    let names: Vec<&str> = posts
      .iter()
      .map(|post| post["name"].as_str().expect("a name"))
      .collect();
    let builtin_count = posts
      .iter()
      .filter(|post| post["builtin"].as_bool().expect("a builtin flag"))
      .count();
    assert_eq!(builtin_count, 3, "the three embedded posts are listed");
    assert!(
      names.iter().take(builtin_count).all(|name| !name.is_empty()),
      "the embedded posts carry the dialect's POST_NAME: {names:?}"
    );

    // The copied file is there, named by its dialect — and no path was typed anywhere. The name
    // is the POST_NAME the file itself declares, not the file name. (The entries after the
    // built-ins are in file-name order, so the file is looked up by its path.)
    let copied = posts
      .iter()
      .find(|post| {
        post["path"].as_str().expect("a path")
          == dir.join("my-post.pp").to_str().expect("a plain path")
      })
      .expect("the copied .pp is listed");
    assert_eq!(copied["builtin"], false);
    assert_eq!(
      copied["name"],
      "GRBL (mm) (*.nc)",
      "the copied .pp is named by its dialect"
    );

    // The invalid file is listed too, named by its file so the selector can offer it and the
    // choice-time refusal can name it.
    let broken = posts
      .iter()
      .find(|post| post["path"].as_str().expect("a path").contains("broken.pp"))
      .expect("the invalid file is listed");
    assert_eq!(broken["name"], "broken.pp");

    // And a file that is not a post at all is not listed.
    assert!(
      !catalog.to_string().contains("notes.txt"),
      "only .pp files are listed"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  /// With no data dir or an empty one, the catalog is the embedded posts alone.
  #[test]
  fn list_posts_without_a_data_dir_answers_the_builtin_posts() {
    let rt = AppRuntime(
      Mutex::new(RuntimeState {
        app: AppState::new(Document::new(Board::default_board())),
        path: None,
        extras: BTreeMap::new(),
        data_dir: None,
        recents: Vec::new(),
        settings: SettingsDto::default(),
      }),
      AtomicU8::new(IMPORT_STAGE_IDLE),
    );
    let catalog = catalog_json(list_posts_impl(&rt));
    let posts = catalog["posts"].as_array().expect("the post list");
    assert_eq!(posts.len(), 3, "the three embedded posts are listed");
    for post in posts {
      assert_eq!(post["builtin"], true);
      assert!(
        post["path"].as_str().expect("a path").starts_with("builtin:"),
        "an embedded post is addressed by its builtin id, not a file path"
      );
    }
  }

  /// Choosing a valid `.pp` validates it with `parse_post` and stores it as the current post, in
  /// the runtime and in the one settings file every preference already uses.
  #[test]
  fn select_post_validates_with_parse_post_and_stores_the_choice() {
    let dir = posts_dir("select-valid");
    let path = dir.join("my-post.pp");
    fs::write(&path, cam_post::MARLIN_POST).expect("the post writes");
    let rt = runtime_with_posts(&dir);

    let settings = select_post_impl(
      &rt,
      PostSelectRequest {
        path: path.to_string_lossy().into_owned(),
      },
    )
    .expect("a valid post is accepted");
    assert_eq!(
      settings.post_processor_path,
      Some(path.to_string_lossy().into_owned()),
      "the chosen file is the current post"
    );

    // The choice survives on disk, where the next window reads it.
    let stored = fs::read_to_string(settings_file(&dir)).expect("the settings file exists");
    assert!(
      stored.contains(path.to_str().expect("a plain path")),
      "the settings file carries the chosen post: {stored}"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  /// Choosing a builtin post stores its builtin id, which the program commands resolve back to the
  /// embedded text without a file on disk.
  #[test]
  fn select_post_stores_a_builtin_choice_by_its_id() {
    let dir = posts_dir("select-builtin");
    let rt = runtime_with_posts(&dir);
    let settings = select_post_impl(
      &rt,
      PostSelectRequest {
        path: "builtin:grbl".to_owned(),
      },
    )
    .expect("a builtin post is accepted");
    assert_eq!(settings.post_processor_path, Some("builtin:grbl".to_owned()));

    // The settings file was written with the choice in it.
    let stored = fs::read_to_string(settings_file(&dir)).expect("the settings file exists");
    assert!(stored.contains("builtin:grbl"), "stored: {stored}");

    let _ = fs::remove_dir_all(&dir);
  }

  /// An invalid `.pp` is refused naming the file, and the current post stays exactly as it was —
  /// in the runtime and in the settings file on disk.
  #[test]
  fn select_post_refuses_an_invalid_pp_naming_the_file_and_keeps_the_current_post() {
    let dir = posts_dir("select-invalid");
    let broken = dir.join("broken.pp");
    fs::write(&broken, "this is not a post").expect("the invalid post writes");
    let rt = runtime_with_posts(&dir);
    // The current post is already chosen: this is the state a refusal must leave untouched.
    let current = dir.join("current.pp");
    fs::write(&current, cam_post::GRBL_POST).expect("the current post writes");
    select_post_impl(
      &rt,
      PostSelectRequest {
        path: current.to_string_lossy().into_owned(),
      },
    )
    .expect("the current post is valid");
    let before = fs::read(settings_file(&dir)).expect("the settings file exists");

    let refusal = post_refusal_json(select_post_impl(
      &rt,
      PostSelectRequest {
        path: broken.to_string_lossy().into_owned(),
      },
    ));
    assert_eq!(refusal["code"], "post_invalid");
    assert_eq!(
      refusal["message"].as_str().expect("a message"),
      format!(
        "{}: line 1:1: output line \"this is not a post\" appears before any begin block",
        broken.to_str().expect("a plain path")
      )
    );

    // Nothing about the current post changed: not in the runtime, not on disk.
    let settings = get_settings_impl(&rt).expect("get");
    assert_eq!(
      settings.post_processor_path,
      Some(current.to_str().expect("a plain path").to_owned()),
      "the refusal leaves the current post in place"
    );
    assert_eq!(
      fs::read(settings_file(&dir)).expect("the settings file survives"),
      before,
      "a refused choice writes no settings"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  /// A file that cannot be read at all is refused with the unreadable code, naming the file.
  #[test]
  fn select_post_refuses_an_unreadable_file_naming_it() {
    let dir = posts_dir("select-unreadable");
    let rt = runtime_with_posts(&dir);
    let refusal = post_refusal_json(select_post_impl(
      &rt,
      PostSelectRequest {
        path: dir.join("absent.pp").to_string_lossy().into_owned(),
      },
    ));
    assert_eq!(refusal["code"], "post_unreadable");
    assert!(
      refusal["message"]
        .as_str()
        .expect("a message")
        .contains("absent.pp"),
      "the refusal names the file: {refusal}"
    );
    let _ = fs::remove_dir_all(&dir);
  }

  /// An unknown builtin id is refused by name; it is a malformed selector payload, not a dialect.
  #[test]
  fn select_post_refuses_an_unknown_builtin_id() {
    let dir = posts_dir("select-builtin-unknown");
    let rt = runtime_with_posts(&dir);
    let refusal = post_refusal_json(select_post_impl(
      &rt,
      PostSelectRequest {
        path: "builtin:nope".to_owned(),
      },
    ));
    assert_eq!(refusal["code"], "post_invalid");
    assert!(
      refusal["message"]
        .as_str()
        .expect("a message")
        .contains("builtin:nope"),
      "the refusal names the id: {refusal}"
    );
    let _ = fs::remove_dir_all(&dir);
  }

  /// The program commands resolve a builtin choice back to the embedded dialect: the same text
  /// the same post emits from its file, without any file on disk.
  #[test]
  fn the_program_commands_resolve_a_builtin_choice_to_the_embedded_dialect() {
    let dir = library_dir("builtin-emit");
    seed_library(&dir, &[measured_tool()]);
    let rt = program_runtime(&dir, program_document());
    let from_file = program_text(&rt, &write_post(&dir));

    let from_builtin = program::program_impl(
      &rt,
      program::ProgramRequest {
        post_path: Some("builtin:grbl".to_owned()),
      },
    )
    .expect("the builtin choice emits")
    .text;

    assert_eq!(
      from_builtin, from_file,
      "the builtin choice emits the same program the same post from its file emits"
    );

    let _ = fs::remove_dir_all(&dir);
  }

  /// The catalog and the choice are reachable the way the window reaches them: over IPC, through
  /// the registration the shell serves.
  #[test]
  fn list_posts_and_select_post_are_registered_and_answer_over_ipc() {
    let dir = posts_dir("ipc");
    let app = toolpath_app(runtime_with_posts(&dir));
    let webview = mock_webview(&app);

    let answer = invoke(&webview, "list_posts", serde_json::json!({}))
      .expect("the registered catalog command answers");
    assert_eq!(answer["schema"], "cam-post-catalog@1");

    let broken = dir.join("broken.pp");
    fs::write(&broken, "this is not a post").expect("the invalid post writes");
    let rejection = invoke(
      &webview,
      "select_post",
      request_body(serde_json::json!({ "path": broken.to_string_lossy() })),
    )
    .expect_err("an invalid .pp is refused over IPC");
    assert_eq!(rejection["code"], "post_invalid");
    assert!(
      rejection["message"]
        .as_str()
        .expect("a message")
        .contains("broken.pp"),
      "the IPC refusal names the file: {rejection}"
    );
    // And the refusal left no choice behind.
    let settings = invoke(&webview, "get_settings", serde_json::json!({}))
      .expect("settings answer");
    assert_eq!(settings["postProcessorPath"], serde_json::Value::Null);

    let _ = fs::remove_dir_all(&dir);
  }

  /// The print command is reachable the way the window reaches it: over IPC, through the
  /// registration the shell serves, and it writes a real PDF (148 T2, S3 · G-EXP-04).
  #[test]
  fn pdf_print_write_is_registered_and_writes_a_real_pdf_over_ipc() {
    let app = toolpath_app(runtime_with(program_document()));
    let webview = mock_webview(&app);
    let out = unique_temporary("pdf");

    let answer = invoke(
      &webview,
      "pdf_print_write",
      request_body(serde_json::json!({
        "outPath": out.to_string_lossy(),
      })),
    )
    .expect("the registered print command answers");
    assert_eq!(answer["schema"], "cam-pdf-file@1");

    let bytes = fs::read(&out).expect("the print wrote the file");
    assert!(bytes.starts_with(b"%PDF"), "the file is a real PDF");
    let _ = fs::remove_file(&out);
  }

  // 149 T1 (S1 · G-UI-22): the V-bit depth calculator. Its number is the CLI's derivation, so the
  // tests below prove two things: the command crosses the boundary with that one number (or the
  // operation's refusal), and the number is what `cam-cli isolate` derives from the same data.

  /// A document with one copper square and one Isolation toolpath: the fixture the CLI derives
  /// from below, so both routes are given identical numbers.
  fn vbit_isolation_document() -> Document {
    let mut doc = Document::new(Board::default_board());
    doc.layers = vec![layer_with(
      "top",
      cam_model::LayerRole::CopperTop,
      vec![contour_entity("E1", true)],
    )];
    doc.toolpaths.push(cam_model::Toolpath {
      id: "TP1".to_string(),
      name: "Top isolation".to_string(),
      entity_ids: vec!["E1".to_string()],
      tool_id: None,
      tool_number: 1,
      operation: cam_model::Operation::Isolation(cam_model::IsolationParams {
        passes: 1,
        overlap: 0.5,
        direction: cam_model::MillingDirection::Climb,
        kind: cam_model::IsolationKind::Full,
        cut_depth: Length::from_mm(0.1),
        pass_depth: Length::ZERO,
        target_width: None,
        keep_pours: false,
      }),
    });
    doc
  }

  /// A fresh scratch directory under the system temp dir, unique to this run.
  fn unique_temporary_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
      "camcraft-vbit-{name}-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    fs::create_dir_all(&path).expect("the scratch directory is created");
    path
  }

  /// The deepest Z a program descends to, as a positive depth in millimetres.
  fn deepest_z(program: &str) -> f64 {
    program
      .lines()
      .flat_map(|line| line.split('Z').skip(1))
      .filter_map(|tail| {
        let number: String = tail
          .chars()
          .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
          .collect();
        number.parse::<f64>().ok()
      })
      .fold(0.0_f64, |deepest, z| deepest.max(-z))
  }

  #[test]
  fn vbit_isolation_depth_is_registered_and_answers_over_ipc() {
    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);

    let answer = invoke(
      &webview,
      "vbit_isolation_depth",
      serde_json::json!({
        "targetDiameterMm": 1.0,
        "includedAngleDeg": 30.0,
        "tipDiameterMm": 0.2,
      }),
    )
    .expect("the registered calculator answers");
    let depth = answer.as_f64().expect("the answer is a number");
    // The value `cam-cli isolate` prints for the same data at four decimals (cam-cli/tests/isolate.rs).
    assert_eq!(format!("{depth:.4}"), "1.4928", "depth {depth}");

    // A refusal crosses the boundary with the operation's own code and sentence.
    let refusal = invoke(
      &webview,
      "vbit_isolation_depth",
      serde_json::json!({
        "targetDiameterMm": 1.0,
        "includedAngleDeg": 180.0,
        "tipDiameterMm": 0.2,
      }),
    )
    .expect_err("an angle outside (0, 180) is refused");
    assert_eq!(
      refusal,
      serde_json::json!({
        "code": "vbit_depth_refused",
        "message": "edit refused: a V-bit isolation depth needs an included angle in (0, 180) degrees",
      })
    );

    // Nothing is defaulted: a missing argument is refused at the boundary, never read as zero.
    assert!(
      invoke(
        &webview,
        "vbit_isolation_depth",
        serde_json::json!({ "targetDiameterMm": 1.0, "includedAngleDeg": 30.0 }),
      )
      .is_err()
    );
  }

  #[test]
  fn vbit_isolation_depth_refuses_a_non_finite_input() {
    let err = vbit_isolation_depth_impl(f64::NAN, 30.0, 0.2).expect_err("NaN is refused");
    assert_eq!(err.code, "vbit_depth_refused");
    assert!(err.message.contains("finite"), "message: {}", err.message);

    let err = vbit_isolation_depth_impl(1.0, f64::INFINITY, 0.2).expect_err("infinity is refused");
    assert_eq!(err.code, "vbit_depth_refused");
    assert!(err.message.contains("finite"), "message: {}", err.message);
  }

  /// The criterion of S1: for the same diameter, angle and tip, the number the calculator command
  /// answers is the number `cam-cli isolate` derives. Both are driven through their public entries
  /// here: the command over IPC and the CLI through `cam_cli::run`, whose emitted program carries
  /// the derived depth.
  #[test]
  fn calculator_depth_matches_the_depth_cam_cli_isolate_derives() {
    let directory = unique_temporary_dir("depth");
    let document_path = directory.join("board.cmc");
    cam_store::document::save_document(&document_path, &vbit_isolation_document())
      .expect("the isolation document saves");
    let post_path = directory.join("grbl.pp");
    fs::write(&post_path, cam_post::GRBL_POST).expect("the post writes");
    let out_path = directory.join("vbit.nc");

    cam_cli::run(&[
      "isolate".to_string(),
      document_path.to_string_lossy().into_owned(),
      "--diameter".to_string(),
      "1.0".to_string(),
      "--post".to_string(),
      post_path.to_string_lossy().into_owned(),
      "--out".to_string(),
      out_path.to_string_lossy().into_owned(),
      "--vbit-angle".to_string(),
      "30".to_string(),
      "--vbit-tip".to_string(),
      "0.2".to_string(),
    ])
    .expect("cam-cli isolate derives the V-bit depth and emits the program");

    let program = fs::read_to_string(&out_path).expect("the program is written");
    let derived = deepest_z(&program);
    let answered = vbit_isolation_depth_impl(1.0, 30.0, 0.2).expect("the calculator answers");

    // The program prints Z with the post's three decimals, so half of the last digit is the most
    // the two can differ and still be the same number.
    assert!(
      (derived - answered).abs() <= 0.0005,
      "cam-cli derived Z-{derived}, the calculator answered {answered}"
    );
    let _ = fs::remove_dir_all(&directory);
  }

  /// Write one `.cam` script into `dir` and answer its path.
  fn e2e_script_file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(format!("{name}.cam"));
    fs::write(&path, text).expect("the e2e script is written");
    path
  }

  /// Save the document the e2e script opens, and answer its path.
  fn e2e_seed_document(dir: &Path) -> PathBuf {
    let path = dir.join("seed.cmc");
    cam_store::document::save_document(&path, &Document::new(Board::default_board()))
      .expect("the seed document is saved");
    path
  }

  #[test]
  fn e2e_script_seeds_the_runtime_with_the_document_it_built() {
    let dir = unique_temporary_dir("e2e-seed");
    let document_path = e2e_seed_document(&dir);
    let script_path = e2e_script_file(
      &dir,
      "seed",
      &format!("open \"{}\"\nsheet 100 50\n", document_path.display()),
    );

    let rt = runtime();
    let failure = seed_from_e2e_script(&rt, Some(&script_path));
    assert!(failure.is_none(), "the seed script runs: {failure:?}");

    let state = rt.0.lock().expect("state");
    let nesting = state
      .app
      .document()
      .nesting
      .as_ref()
      .expect("the script authored nesting");
    assert_eq!(nesting.sheets.len(), 1);
    assert_eq!(nesting.sheets[0].width, Length::from_mm(100.0));
    assert_eq!(nesting.sheets[0].height, Length::from_mm(50.0));
    drop(state);
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn e2e_script_unset_changes_nothing() {
    assert_eq!(e2e_script_from(None), None);
    assert_eq!(e2e_script_from(Some(std::ffi::OsString::new())), None);

    let rt = runtime();
    let before = serde_json::to_value(rt.0.lock().expect("state").app.document())
      .expect("the document serializes");
    assert!(seed_from_e2e_script(&rt, None).is_none());
    let after = serde_json::to_value(rt.0.lock().expect("state").app.document())
      .expect("the document serializes");
    assert_eq!(before, after);
  }

  #[test]
  fn a_failing_e2e_script_reports_and_leaves_the_default_document() {
    let dir = unique_temporary_dir("e2e-failure");
    let document_path = e2e_seed_document(&dir);
    let script_path = e2e_script_file(
      &dir,
      "failure",
      &format!(
        "open \"{}\"\nsheet 100 50\nnot_a_command\n",
        document_path.display()
      ),
    );

    let rt = runtime();
    let before = serde_json::to_value(rt.0.lock().expect("state").app.document())
      .expect("the document serializes");
    let failure =
      seed_from_e2e_script(&rt, Some(&script_path)).expect("the failure is reported");
    assert!(failure.message.starts_with("line 3:1:"), "{}", failure.message);
    assert!(
      failure.message.contains("unknown script command"),
      "{}",
      failure.message
    );
    let after = serde_json::to_value(rt.0.lock().expect("state").app.document())
      .expect("the document serializes");
    assert_eq!(before, after);
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn e2e_board_seeds_the_runtime_with_the_folder_layers() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    assert!(
      corpus.is_dir(),
      "fixtures/corpus is part of the repository: {} is missing",
      corpus.display()
    );

    let rt = runtime();
    assert!(seed_from_e2e_board(&rt, Some(&corpus)), "the board folder imports");

    let state = rt.0.lock().expect("state");
    assert_eq!(
      state.app.document().layers.len(),
      8,
      "every imported fabrication artefact is a layer"
    );
  }

  #[test]
  fn e2e_board_unset_changes_nothing() {
    assert_eq!(e2e_board_from(None), None);
    assert_eq!(e2e_board_from(Some(std::ffi::OsString::new())), None);

    let rt = runtime();
    let before = serde_json::to_value(rt.0.lock().expect("state").app.document())
      .expect("the document serializes");
    assert!(!seed_from_e2e_board(&rt, None));
    let after = serde_json::to_value(rt.0.lock().expect("state").app.document())
      .expect("the document serializes");
    assert_eq!(before, after);
  }

  #[test]
  fn a_bad_e2e_board_path_reports_and_leaves_the_default_document() {
    let dir = unique_temporary_dir("e2e-board-missing");
    let missing = dir.join("not-a-board");

    let rt = runtime();
    let before = serde_json::to_value(rt.0.lock().expect("state").app.document())
      .expect("the document serializes");
    assert!(
      !seed_from_e2e_board(&rt, Some(&missing)),
      "a missing board does not seed"
    );
    let after = serde_json::to_value(rt.0.lock().expect("state").app.document())
      .expect("the document serializes");
    assert_eq!(before, after);
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn e2e_board_is_seeded_before_the_script_so_the_script_sees_it() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/corpus/kicad-2l-simple");
    assert!(
      corpus.is_dir(),
      "fixtures/corpus is part of the repository: {} is missing",
      corpus.display()
    );
    let dir = unique_temporary_dir("e2e-board-script");
    // Hosted on the open board: no `open` of its own, and the mutation lands on the board.
    let script_path = e2e_script_file(&dir, "on-board", "sheet 100 50\n");

    let rt = runtime();
    seed_from_e2e(&rt, Some(&corpus), Some(&script_path));

    let state = rt.0.lock().expect("state");
    assert_eq!(
      state.app.document().layers.len(),
      8,
      "the script ran on the imported board instead of replacing it"
    );
    assert!(
      state.app.document().nesting.is_some(),
      "the script authored nesting on the board"
    );
    drop(state);
    let _ = fs::remove_dir_all(&dir);
  }

  // S7 · B6: the console's inline script text runs over the open document through the same
  // in-memory engine as `script_run`, and reaches the window over IPC.
  #[test]
  fn script_run_inline_is_registered_and_runs_text_over_the_open_document() {
    use tauri::Manager;

    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);

    let answer = invoke(
      &webview,
      "script_run_inline",
      request_body(serde_json::json!({ "text": "sheet 300 200\nvalidate\n" })),
    )
    .expect("the registered inline script command answers");
    assert_eq!(
      answer,
      serde_json::json!({
        "schema": "cam-script-run@1",
        "report": "valid: 0 layer(s), 0 entity(ies), 0 toolpath(s)\n",
        "notices": "",
      })
    );

    let runtime = app.state::<AppRuntime>();
    let state = runtime.0.lock().expect("state");
    let nesting = state
      .app
      .document()
      .nesting
      .as_ref()
      .expect("the inline script authored nesting on the open document");
    assert_eq!(nesting.sheets.len(), 1);
    assert_eq!(nesting.sheets[0].width, Length::from_mm(300.0));
    assert_eq!(nesting.sheets[0].height, Length::from_mm(200.0));
  }

  #[test]
  fn script_run_inline_refuses_a_bad_line_and_leaves_the_document_untouched() {
    use tauri::Manager;

    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);
    let before = serde_json::to_value(app.state::<AppRuntime>().0.lock().expect("state").app.document())
      .expect("the document serializes");

    let refusal = invoke(
      &webview,
      "script_run_inline",
      request_body(serde_json::json!({ "text": "sheet 300 200\nnope\n" })),
    )
    .expect_err("an unknown command refuses the run");
    assert_eq!(refusal["code"], "script_failed");
    assert!(
      refusal["message"].as_str().expect("a message").starts_with("line 2:1:"),
      "the engine's located diagnostic is carried untouched: {refusal}"
    );
    assert!(
      refusal["message"].as_str().expect("a message").contains("unknown script command \"nope\""),
      "{refusal}"
    );

    let state = app.state::<AppRuntime>();
    let runtime = state.0.lock().expect("state");
    let after = serde_json::to_value(runtime.app.document()).expect("the document serializes");
    assert_eq!(before, after, "the earlier accepted line does not survive the refusal");
    drop(runtime);
    let status = invoke(&webview, "document_status", serde_json::json!({}))
      .expect("document_status answers");
    assert_eq!(status["dirty"], false, "a refused run does not dirty the document");
  }

  /// The file-based command shares the inline command's transaction plumbing: pin its previous
  /// behavior so the extraction cannot change what a `.cam` file run answers or writes.
  #[test]
  fn script_run_is_registered_and_runs_a_file_over_the_open_document() {
    use tauri::Manager;

    let dir = unique_temporary_dir("script-run");
    let script = dir.join("console.cam");
    fs::write(&script, "sheet 300 200\nvalidate\n").expect("the script is written");
    let app = toolpath_app(runtime());
    let webview = mock_webview(&app);

    let answer = invoke(
      &webview,
      "script_run",
      request_body(serde_json::json!({ "scriptPath": script.to_string_lossy() })),
    )
    .expect("the registered script command answers");
    assert_eq!(
      answer,
      serde_json::json!({
        "schema": "cam-script-run@1",
        "report": "valid: 0 layer(s), 0 entity(ies), 0 toolpath(s)\n",
        "notices": "",
      })
    );
    let runtime = app.state::<AppRuntime>();
    assert!(
      runtime.0.lock().expect("state").app.document().nesting.is_some(),
      "the .cam file authored nesting on the open document"
    );
    let _ = fs::remove_dir_all(&dir);
  }
}
