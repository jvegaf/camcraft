//! The view the window shows, as the PNG the webview encoded.
//!
//! # The bytes come from the browser
//!
//! The webview encodes the canvas's own pixels — `toDataURL('image/png')` on the mounted canvas —
//! so the framing inside the file is the framing on screen at the moment of saving by construction,
//! and this command adds no second renderer and no image crate (148 T1, S2 · G-EXP-03). The host's
//! part is the trust boundary: it refuses what is not a PNG, then writes the bytes it was handed
//! whole or not at all, through the same atomic write every other host file write uses.
//!
//! The command reads no runtime state and writes nothing of the document: a view capture is window
//! state, like the fullscreen toggle, never a document step.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::CommandErrorDto;

/// The signature every PNG file starts with. An image reader refuses anything else, so the write
/// refuses it too rather than putting a file nothing would open under the name the operator chose.
const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// What the view-capture command needs: the destination the host's save dialog returned and the
/// bytes the webview encoded.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ViewImageWriteRequest {
  /// Destination of the image, as chosen in the host's save dialog.
  pub out_path: String,
  /// The PNG bytes the webview encoded from the canvas's own pixels.
  pub bytes: Vec<u8>,
}

/// What a view capture wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewImageDto {
  /// Payload schema tag.
  pub schema: String,
  /// The file that now holds the image.
  pub path: String,
  /// Bytes the capture wrote.
  pub bytes: usize,
}

/// Write the captured view to `out_path`.
///
/// A payload that is not a PNG — truncated, or not this encoder's output at all — is refused with
/// the code `view_bytes_invalid` before the destination is touched, so the file the operator chose
/// is never replaced by bytes no image reader would open. What the browser encoded is written
/// verbatim: nothing is re-encoded, rescaled or trimmed here.
pub fn view_image_write_impl(
  request: ViewImageWriteRequest,
) -> Result<ViewImageDto, CommandErrorDto> {
  if request.bytes.len() < PNG_SIGNATURE.len()
    || request.bytes[..PNG_SIGNATURE.len()] != PNG_SIGNATURE
  {
    return Err(CommandErrorDto::new(
      "view_bytes_invalid",
      "the captured view is not a PNG image, so no file was written",
    ));
  }
  let destination = Path::new(&request.out_path);
  crate::program::write_whole(destination, &request.bytes).map_err(|error| {
    CommandErrorDto::new(
      "view_write_failed",
      format!("{}: {error}", destination.display()),
    )
  })?;
  Ok(ViewImageDto {
    schema: "cam-view-image@1".to_owned(),
    path: request.out_path,
    bytes: request.bytes.len(),
  })
}
