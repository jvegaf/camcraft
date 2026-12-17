//! The open document printed to PDF: one page per toolpath, written whole or not at all.
//!
//! The bytes are [`cam_export::pdf::export`]'s own — the writer the crate tests by reading its
//! cross-reference table and its content streams back — so the file the window's `Print (PDF)`
//! action writes and the bytes the export crate certifies are the same by construction (148 T2,
//! S3 · G-EXP-04).
//!
//! # Paths come from the caller
//!
//! The destination is the path the host's save dialog returned — nothing is derived or defaulted
//! here, the way `program.rs` never invents a path. Every refusal the print makes happens before
//! the destination is touched, so a refused print writes no file, and the write itself is whole or
//! not at all, through the same atomic write the program write uses.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::CommandErrorDto;

/// What the print command needs: the destination the host's save dialog returned.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PdfPrintRequest {
  /// Destination of the PDF, as chosen in the host's save dialog.
  pub out_path: String,
}

/// What a print wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfFileDto {
  /// Payload schema tag.
  pub schema: String,
  /// The file that now holds the print.
  pub path: String,
  /// Bytes the print produced.
  pub bytes: usize,
}

/// Print the open document to `out_path`, one page per toolpath.
///
/// The bytes are produced before the destination is touched: a document with nothing to print, or
/// with a toolpath whose geometry the print cannot carry, is refused with the code `pdf_refused`
/// and the export crate's message form for the same refusal ([`cam_export::ExportError`]'s own
/// display, `"pdf refused: <reason>"`), and nothing is written. The window shows that message
/// verbatim, which is why it is not re-worded here.
pub fn pdf_print_write_impl(
  runtime: &crate::AppRuntime,
  request: PdfPrintRequest,
) -> Result<PdfFileDto, CommandErrorDto> {
  // The document is read under the runtime lock, like every other command that reads it; the
  // print is a pure computation over it, so the lock is held only for the read-plus-produce,
  // never across the write.
  let bytes = {
    let state = runtime
      .0
      .lock()
      .map_err(|_| CommandErrorDto::state_poisoned())?;
    cam_export::pdf::export(state.app.document())
      .map_err(|error| CommandErrorDto::new("pdf_refused", error.to_string()))?
  };
  let destination = Path::new(&request.out_path);
  crate::program::write_whole(destination, &bytes).map_err(|error| {
    CommandErrorDto::new(
      "pdf_write_failed",
      format!("{}: {error}", destination.display()),
    )
  })?;
  Ok(PdfFileDto {
    schema: "cam-pdf-file@1".to_owned(),
    path: request.out_path,
    bytes: bytes.len(),
  })
}
