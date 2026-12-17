//! The open document as one interchange file: the DXF `cam-cli export --format dxf` writes.
//!
//! The bytes are the producer's own — [`cam_export::export_bytes`], the exact call the CLI's
//! `export` subcommand makes (`cam-cli/src/commands/export.rs`) — so the file the window's export
//! dialog writes and the file the CLI writes over the same document are the same bytes by
//! construction, not by convention (148 T1, S1 · G-EXP-02). One format is written today, DXF; the
//! other formats [`cam_export::Format`] carries arrive with the waves that specify them.
//!
//! # Paths come from the caller
//!
//! The destination is the path the host's save dialog returned — nothing is derived or defaulted
//! here, the way `program.rs` never invents a path. Every refusal the format makes happens before
//! the destination is touched, so a refused export writes no file, and the write itself is whole or
//! not at all, through the same atomic write the program write uses.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::CommandErrorDto;

/// The format the dialog writes today: the DXF the CLI's `export --format dxf` writes.
const FORMAT: cam_export::Format = cam_export::Format::Dxf;

/// What the document-export command needs: the destination the host's save dialog returned.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportWriteRequest {
  /// Destination of the DXF, as chosen in the host's save dialog.
  pub out_path: String,
}

/// What a document export wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFileDto {
  /// Payload schema tag.
  pub schema: String,
  /// The file that now holds the export.
  pub path: String,
  /// Bytes the export produced.
  pub bytes: usize,
}

/// Export the open document as DXF and write it to `out_path`.
///
/// The bytes are produced before the destination is touched: a document the format does not carry —
/// a layer id the reader would silently alter, geometry a DXF cannot spell — is refused with the
/// code `export_refused` and the CLI's message form for the same refusal,
/// [`cam_export::ExportError`]'s own display (`"dxf refused: <reason>"`), and nothing is written.
/// The window shows that message verbatim, which is why it is not re-worded here.
pub fn export_write_impl(
  runtime: &crate::AppRuntime,
  request: ExportWriteRequest,
) -> Result<ExportFileDto, CommandErrorDto> {
  // The document is read under the runtime lock, like every other command that reads it; the export
  // is a pure computation over it, so the lock is held only for the read-plus-produce, never across
  // the write.
  let bytes = {
    let state = runtime
      .0
      .lock()
      .map_err(|_| CommandErrorDto::state_poisoned())?;
    cam_export::export_bytes(state.app.document(), FORMAT)
      .map_err(|error| CommandErrorDto::new("export_refused", error.to_string()))?
  };
  let destination = Path::new(&request.out_path);
  crate::program::write_whole(destination, &bytes).map_err(|error| {
    CommandErrorDto::new(
      "export_write_failed",
      format!("{}: {error}", destination.display()),
    )
  })?;
  Ok(ExportFileDto {
    schema: "cam-export-file@1".to_owned(),
    path: request.out_path,
    bytes: bytes.len(),
  })
}
