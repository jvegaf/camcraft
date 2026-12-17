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
//! # What the boundary checks, and why each check is there (DEBT-009)
//!
//! The signature alone is not a PNG: eight matching bytes followed by garbage is a file no image
//! reader opens, and writing it would replace the file the operator chose with nothing usable. So
//! the payload is walked chunk by chunk: every length, type and CRC is checked, the IHDR must come
//! first and be well formed, at least one IDAT must carry the image, and the file must end exactly
//! at a final IEND. A payload over [`MAX_VIEW_IMAGE_BYTES`] is refused before it is decoded. And the
//! capture travels as the base64 string `toDataURL` already produced instead of a JSON array of
//! numbers, so the IPC hop carries 4/3 bytes per byte rather than a decimal number and a comma for
//! each one.
//!
//! The command reads no runtime state and writes nothing of the document: a view capture is window
//! state, like the fullscreen toggle, never a document step.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::CommandErrorDto;

/// The signature every PNG file starts with. An image reader refuses anything else, so the write
/// refuses it too rather than putting a file nothing would open under the name the operator chose.
const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// The largest capture this command accepts, in decoded bytes: 64 MiB.
///
/// The canvas is at most twice the CSS viewport (`BoardCanvas` caps the device pixel ratio at 2),
/// so a 1920×1080 window captures 3840×2160 pixels, 33 MB of raw RGBA, and a 4K window captures
/// 7680×4320, 133 MB. A board drawing is flat fills and thin strokes over a uniform background,
/// which PNG compresses far below its raw size, so 64 MiB is about twice the raw size of the
/// ordinary window and half of the 4K one: every real capture fits with room to spare, and the
/// hundreds of megabytes a runaway payload would make the UI thread allocate do not.
const MAX_VIEW_IMAGE_BYTES: usize = 64 * 1024 * 1024;

/// What the view-capture command needs: the destination the host's save dialog returned and the
/// bytes the webview encoded.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ViewImageWriteRequest {
  /// Destination of the image, as chosen in the host's save dialog.
  pub out_path: String,
  /// The PNG the webview encoded from the canvas's own pixels, base64 as `toDataURL` spells it
  /// after the `data:image/png;base64,` prefix. A string, not an array of numbers: the webview
  /// already has these characters and the host decodes them once.
  pub png_base64: String,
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
/// A payload that is not a PNG — not base64, truncated, a chunk whose CRC does not match, or no
/// IEND at the end — is refused with the code `view_bytes_invalid` before the destination is
/// touched, so the file the operator chose is never replaced by bytes no image reader would open.
/// A payload over [`MAX_VIEW_IMAGE_BYTES`] is refused with `view_bytes_too_large`, also before
/// anything is allocated for it. What the browser encoded is written verbatim: nothing is
/// re-encoded, rescaled or trimmed here.
pub fn view_image_write_impl(
  request: ViewImageWriteRequest,
) -> Result<ViewImageDto, CommandErrorDto> {
  let bytes = decode_capture(&request.png_base64, MAX_VIEW_IMAGE_BYTES).map_err(|refusal| {
    match refusal {
      CaptureRefusal::Malformed(reason) => CommandErrorDto::new(
        "view_bytes_invalid",
        format!("the captured view is not a PNG image ({reason}), so no file was written"),
      ),
      CaptureRefusal::TooLarge(size) => CommandErrorDto::new(
        "view_bytes_too_large",
        format!(
          "the captured view is {size} bytes, over the {MAX_VIEW_IMAGE_BYTES}-byte limit, so no file was written"
        ),
      ),
    }
  })?;
  validate_png(&bytes).map_err(|reason| {
    CommandErrorDto::new(
      "view_bytes_invalid",
      format!("the captured view is not a PNG image ({reason}), so no file was written"),
    )
  })?;
  let destination = Path::new(&request.out_path);
  crate::program::write_whole(destination, &bytes).map_err(|error| {
    CommandErrorDto::new(
      "view_write_failed",
      format!("{}: {error}", destination.display()),
    )
  })?;
  Ok(ViewImageDto {
    schema: "cam-view-image@1".to_owned(),
    path: request.out_path,
    bytes: bytes.len(),
  })
}

/// Why a capture's payload was refused before it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
enum CaptureRefusal {
  /// The payload is not base64, and the sentence says what is wrong with it.
  Malformed(&'static str),
  /// The payload decodes to this many bytes, past the limit.
  TooLarge(usize),
}

/// Decode the standard base64 alphabet (`A–Z a–z 0–9 + /`, padded with `=`), refusing anything
/// else and anything that would decode past `limit`.
///
/// The whole string is checked for shape and its exact decoded length is computed **before** the
/// output is allocated: a payload past the limit costs its own characters and not one byte more,
/// which is the point of the limit.
fn decode_capture(text: &str, limit: usize) -> Result<Vec<u8>, CaptureRefusal> {
  let raw = text.as_bytes();
  if raw.len() % 4 != 0 {
    return Err(CaptureRefusal::Malformed(
      "its base64 length is not a multiple of four",
    ));
  }
  let padding = match raw {
    [.., b'=', b'='] => 2,
    [.., b'='] => 1,
    _ => 0,
  };
  for (index, &byte) in raw.iter().enumerate() {
    if byte == b'=' {
      if index < raw.len() - padding {
        return Err(CaptureRefusal::Malformed(
          "its base64 padding is not at the end",
        ));
      }
    } else if base64_value(byte).is_none() {
      return Err(CaptureRefusal::Malformed(
        "its base64 carries a character outside the alphabet",
      ));
    }
  }
  let decoded_len = raw.len() / 4 * 3 - padding;
  if decoded_len > limit {
    return Err(CaptureRefusal::TooLarge(decoded_len));
  }
  let mut bytes = Vec::with_capacity(decoded_len);
  for group in raw.chunks_exact(4) {
    let [first, second, third, fourth] = [
      base64_value(group[0]).expect("checked above"),
      base64_value(group[1]).expect("checked above"),
      base64_value(group[2]).unwrap_or(0),
      base64_value(group[3]).unwrap_or(0),
    ];
    bytes.push((first << 2 | second >> 4) as u8);
    if group[2] != b'=' {
      bytes.push((second << 4 | third >> 2) as u8);
    }
    if group[3] != b'=' {
      bytes.push((third << 6 | fourth) as u8);
    }
  }
  Ok(bytes)
}

/// The six bits one base64 character carries, or `None` for a character outside the alphabet
/// (including the `=` padding).
fn base64_value(byte: u8) -> Option<u32> {
  match byte {
    b'A'..=b'Z' => Some(u32::from(byte - b'A')),
    b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
    b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
    b'+' => Some(62),
    b'/' => Some(63),
    _ => None,
  }
}

/// Walk the PNG's chunks and refuse anything an image reader would refuse, with the reason.
///
/// The walk is the format's own framing: after the signature, each chunk is a big-endian length, a
/// four-letter type, that many data bytes and a CRC-32 over type and data. The first chunk must be
/// a well-formed IHDR (13 bytes, non-zero dimensions), at least one IDAT must follow it, and the
/// file must end at an IEND of length zero with no byte after it. A signature alone, a truncated
/// chunk, a corrupt CRC or trailing garbage each get their own sentence.
fn validate_png(bytes: &[u8]) -> Result<(), String> {
  if bytes.len() < PNG_SIGNATURE.len() || bytes[..PNG_SIGNATURE.len()] != PNG_SIGNATURE {
    return Err("its signature is not a PNG's".to_owned());
  }
  let mut offset = PNG_SIGNATURE.len();
  let mut header = false;
  let mut image_data = false;
  loop {
    let rest = &bytes[offset..];
    if rest.len() < 8 {
      return Err(format!("its chunk header at byte {offset} is truncated"));
    }
    let length =
      u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
    let kind = &rest[4..8];
    let name = String::from_utf8_lossy(kind).into_owned();
    if !kind.iter().all(u8::is_ascii_alphabetic) {
      return Err(format!("its chunk at byte {offset} has no four-letter type"));
    }
    let data_end = offset
      .checked_add(8)
      .and_then(|start| start.checked_add(length))
      .ok_or_else(|| {
        format!("its {name} chunk at byte {offset} declares an impossible length")
      })?;
    let end = data_end
      .checked_add(4)
      .ok_or_else(|| {
        format!("its {name} chunk at byte {offset} declares an impossible length")
      })?;
    if end > bytes.len() {
      return Err(format!("its {name} chunk at byte {offset} is truncated"));
    }
    let stored = u32::from_be_bytes([
      bytes[data_end],
      bytes[data_end + 1],
      bytes[data_end + 2],
      bytes[data_end + 3],
    ]);
    let computed = crc32(&bytes[offset + 4..data_end]);
    if stored != computed {
      return Err(format!(
        "its {name} chunk at byte {offset} has CRC {stored:08x}, not {computed:08x}"
      ));
    }
    match kind {
      b"IHDR" => {
        if header || offset != PNG_SIGNATURE.len() {
          return Err("its IHDR is not the first chunk".to_owned());
        }
        if length != 13 {
          return Err(format!("its IHDR is {length} bytes, not 13"));
        }
        let dimensions = &bytes[offset + 8..offset + 16];
        let width = u32::from_be_bytes([
          dimensions[0],
          dimensions[1],
          dimensions[2],
          dimensions[3],
        ]);
        let height = u32::from_be_bytes([
          dimensions[4],
          dimensions[5],
          dimensions[6],
          dimensions[7],
        ]);
        if width == 0 || height == 0 {
          return Err(format!("its IHDR is {width}×{height} pixels"));
        }
        header = true;
      }
      b"IDAT" => {
        if !header {
          return Err("its image data comes before the IHDR".to_owned());
        }
        image_data = true;
      }
      b"IEND" => {
        if length != 0 {
          return Err("its IEND carries data".to_owned());
        }
        if !image_data {
          return Err("its IEND comes before any image data".to_owned());
        }
        if end != bytes.len() {
          let trailing = bytes.len() - end;
          return Err(format!("it carries {trailing} bytes after its IEND"));
        }
        return Ok(());
      }
      _ => {}
    }
    if !header {
      return Err("its first chunk is not an IHDR".to_owned());
    }
    offset = end;
  }
}

/// The CRC-32 PNG chunks carry: the reflected IEEE polynomial, initial value all ones and a final
/// inversion. Twelve lines instead of a dependency for the one place the host checks it.
fn crc32(bytes: &[u8]) -> u32 {
  let mut crc = 0xFFFF_FFFFu32;
  for &byte in bytes {
    crc ^= u32::from(byte);
    for _ in 0..8 {
      let mask = (crc & 1).wrapping_neg();
      crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
    }
  }
  !crc
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::fs;

  /// The 1×1 RGBA PNG the webview's encoder produces: the smallest file an image reader opens.
  const ONE_BY_ONE_PNG: [u8; 70] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
    0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 218, 99, 100, 96, 248, 95, 15,
    0, 2, 135, 1, 128, 235, 71, 186, 146, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
  ];

  /// The same image as the webview sends it: `toDataURL('image/png')` minus its prefix.
  const ONE_BY_ONE_PNG_BASE64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

  /// The sentinel a refused capture must leave exactly as it was.
  const SENTINEL: &[u8] = b"the file the operator already had\n";

  /// A path in the system temp directory of this test's own, removed by the test that made it.
  fn temporary(name: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .expect("time")
      .as_nanos();
    std::env::temp_dir().join(format!(
      "camcraft-view-{name}-{}-{nanos}.png",
      std::process::id()
    ))
  }

  /// A destination holding the sentinel, so a refusal can be told from a write.
  fn guarded(name: &str) -> std::path::PathBuf {
    let out = temporary(name);
    fs::write(&out, SENTINEL).expect("the sentinel writes");
    out
  }

  fn request(out: &std::path::Path, png_base64: impl Into<String>) -> ViewImageWriteRequest {
    ViewImageWriteRequest {
      out_path: out.to_string_lossy().into_owned(),
      png_base64: png_base64.into(),
    }
  }

  #[test]
  fn a_real_png_is_written_byte_for_byte() {
    let out = temporary("valid");

    let written = view_image_write_impl(request(&out, ONE_BY_ONE_PNG_BASE64))
      .expect("the smallest real PNG writes");

    assert_eq!(written.bytes, ONE_BY_ONE_PNG.len());
    assert_eq!(fs::read(&out).expect("the capture wrote the file"), ONE_BY_ONE_PNG);
    let _ = fs::remove_file(&out);
  }

  #[test]
  fn a_signature_only_payload_is_refused_and_the_destination_is_untouched() {
    let out = guarded("signature-only");
    // Eight signature bytes and nothing behind them: base64 of `PNG_SIGNATURE`.
    let error = view_image_write_impl(request(&out, "iVBORw0KGgo="))
      .expect_err("a signature with no chunk behind it is not a PNG");

    assert_eq!(error.code, "view_bytes_invalid");
    assert!(
      error.message.contains("truncated"),
      "the refusal names the missing chunk: {}",
      error.message
    );
    assert_eq!(fs::read(&out).expect("the sentinel survives"), SENTINEL);
    let _ = fs::remove_file(&out);
  }

  #[test]
  fn a_chunk_with_a_corrupt_crc_is_refused() {
    let mut bytes = ONE_BY_ONE_PNG;
    // One bit of IDAT's payload flipped: the signature still matches and the chunk no longer is
    // the image the webview encoded.
    bytes[45] ^= 0x01;

    let error = validate_png(&bytes).expect_err("a chunk whose CRC does not match is not a PNG");

    assert!(error.contains("IDAT"), "the refusal names the chunk: {error}");
    assert!(error.contains("CRC"), "the refusal names the CRC: {error}");
  }

  #[test]
  fn trailing_bytes_after_the_iend_are_refused() {
    let mut bytes = ONE_BY_ONE_PNG.to_vec();
    bytes.extend_from_slice(b"junk");

    let error = validate_png(&bytes).expect_err("a PNG ends at its IEND");

    assert!(error.contains("after its IEND"), "{error}");
  }

  #[test]
  fn a_payload_over_the_cap_is_refused_without_writing() {
    let out = guarded("over-cap");
    // Valid base64 of a length that decodes to just over the cap: refused before it is decoded.
    let oversized = "A".repeat(MAX_VIEW_IMAGE_BYTES / 3 * 4 + 4);

    let error = view_image_write_impl(request(&out, oversized))
      .expect_err("a capture over the cap is refused");

    assert_eq!(error.code, "view_bytes_too_large");
    assert!(
      error.message.contains(&MAX_VIEW_IMAGE_BYTES.to_string()),
      "the refusal names the limit: {}",
      error.message
    );
    assert_eq!(fs::read(&out).expect("the sentinel survives"), SENTINEL);
    let _ = fs::remove_file(&out);
  }

  #[test]
  fn base64_outside_the_alphabet_is_refused() {
    let out = guarded("bad-base64");

    let error = view_image_write_impl(request(&out, "not base64!!"))
      .expect_err("a payload that is not base64 is refused");

    assert_eq!(error.code, "view_bytes_invalid");
    assert_eq!(fs::read(&out).expect("the sentinel survives"), SENTINEL);
    let _ = fs::remove_file(&out);
  }
}
