//! Run a `.cam` script or inline script text over the open document, through the same engine
//! `cam-cli script` uses (148 T3, S5; 154 T7, S7 · B6).
//!
//! The window picks a script file — or types commands into its console — and runs them on the
//! document it already holds. Execution is the CLI's own hosted entry point
//! ([`cam_cli::script::run_script_on_open`] / [`cam_cli::script::run_script_text_on_open`]):
//! `open` is a no-op because the document is already the one, `save` is refused because the host owns
//! the document, and the report / `line L:C` diagnostic are the engine's own — so the window shows
//! the same text the CLI would produce over the same script and document, not a second
//! interpretation of it.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::CommandErrorDto;

/// What the window needs to run a script: the `.cam` file the operator picked.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScriptRunRequest {
  /// Path to the `.cam` script file.
  pub script_path: String,
}

/// What the console needs to run inline script text: the commands the operator typed.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScriptRunInlineRequest {
  /// Script text, in the same line-oriented language as a `.cam` file.
  pub text: String,
}

/// The report a successful script run produced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptRunDto {
  /// Payload schema tag.
  pub schema: String,
  /// The report text, exactly as the script engine wrote it to stdout.
  pub report: String,
  /// Notice text the engine wrote to stderr (e.g. nothing for an in-memory run).
  pub notices: String,
}

/// Run `script_path` over the open document.
///
/// The script runs as one transaction over a copy; the open document is replaced only when the run
/// succeeds and actually changed it. On failure the open document is untouched and the error carries
/// the engine's `line L:C` diagnostic message (the same string `cam-cli script` prints).
pub fn script_run_impl(
  runtime: &crate::AppRuntime,
  request: ScriptRunRequest,
) -> Result<ScriptRunDto, CommandErrorDto> {
  script_run_transaction(runtime, |document, document_path, reports, notices| {
    cam_cli::script::run_script_on_open(
      Path::new(&request.script_path),
      document,
      document_path,
      reports,
      notices,
    )
  })
}

/// Run inline script `text` over the open document (154 T7, S7 · B6).
///
/// Same transaction and DTO as [`script_run_impl`], with the text coming from the console instead of
/// a `.cam` file.
pub fn script_run_inline_impl(
  runtime: &crate::AppRuntime,
  request: ScriptRunInlineRequest,
) -> Result<ScriptRunDto, CommandErrorDto> {
  script_run_transaction(runtime, |document, document_path, reports, notices| {
    cam_cli::script::run_script_text_on_open(
      &request.text,
      document,
      document_path,
      reports,
      notices,
    )
  })
}

/// The shared transaction for hosted script runs: copy the open document, let the engine run over
/// the copy, and replace the open document (undoably) only on success when it actually changed.
fn script_run_transaction(
  runtime: &crate::AppRuntime,
  run: impl FnOnce(
    &mut cam_model::Document,
    Option<&Path>,
    &mut Vec<u8>,
    &mut Vec<u8>,
  ) -> Result<(), cam_cli::Failure>,
) -> Result<ScriptRunDto, CommandErrorDto> {
  let mut reports = Vec::new();
  let mut notices = Vec::new();

  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;

  let before = serde_json::to_value(state.app.document()).ok();
  let mut document = state.app.document().clone();
  let document_path = state.path.clone();

  run(
    &mut document,
    document_path.as_deref(),
    &mut reports,
    &mut notices,
  )
  .map_err(|failure| CommandErrorDto::new("script_failed", failure.to_string()))?;

  let after = serde_json::to_value(&document).ok();
  if before != after {
    state.app.replace_document_undoable(document);
  }

  Ok(ScriptRunDto {
    schema: "cam-script-run@1".to_owned(),
    report: String::from_utf8_lossy(&reports).into_owned(),
    notices: String::from_utf8_lossy(&notices).into_owned(),
  })
}
