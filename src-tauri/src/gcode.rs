//! Opening an existing G-code program: read it, rebuild its move stream and report it.
//!
//! "Open" for a G-code file is not opening a document: the reader answers a [`cam_move::MoveStream`],
//! not a [`cam_model::Document`], so this command never replaces the open document. It reports the
//! summary of the program it read (its move count and the machine time those moves cost) and leaves
//! the document exactly as it was. The code editor window is where the summary is shown.

use std::fs;

use cam_post::{read_gcode, ReadError};
use serde::{Deserialize, Serialize};

use crate::CommandErrorDto;

/// The request: the `.gcode` path the host's open dialog returned.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GcodeOpenRequest {
  /// The program file to read.
  pub path: String,
}

/// What opening a program produced: the summary of the stream the reader rebuilt.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GcodeSummaryDto {
  /// Payload schema tag.
  pub schema: String,
  /// The file that was read.
  pub path: String,
  /// Number of moves the program describes.
  pub moves: usize,
  /// The machine time the moves cost, in seconds, as [`cam_move::MoveStream::seconds_for`] computes it.
  pub seconds: f64,
}

/// Read the program at `request.path` and answer its summary.
///
/// The file is read whole and parsed whole: a line the reader does not understand refuses the
/// program by number and text, and no partial stream is answered. A file that cannot be read at all
/// is refused with its path.
pub fn open_gcode_impl(request: GcodeOpenRequest) -> Result<GcodeSummaryDto, CommandErrorDto> {
  let text = fs::read_to_string(&request.path).map_err(|error| {
    CommandErrorDto::new(
      "gcode_unreadable",
      format!("{}: {error}", request.path),
    )
  })?;
  let stream =
    read_gcode(&text).map_err(|error| gcode_invalid(&request.path, &error))?;
  Ok(GcodeSummaryDto {
    schema: "cam-gcode@1".to_owned(),
    path: request.path,
    moves: stream.move_count(),
    seconds: stream.seconds_for(),
  })
}

/// The refusal a program the reader cannot follow crosses the boundary with: the path, then the
/// reader's own `line N: … : <text>` diagnostic.
fn gcode_invalid(path: &str, error: &ReadError) -> CommandErrorDto {
  CommandErrorDto::new("gcode_invalid", format!("{path}: {error}"))
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::{Path, PathBuf};

  fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
      "camcraft-gcode-{name}-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos()
    ));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("mkdir");
    directory
  }

  fn write(directory: &Path, name: &str, text: &str) -> PathBuf {
    let path = directory.join(name);
    fs::write(&path, text).expect("write");
    path
  }

  /// A tiny program with one rapid, one plunge, one cut and one retract.
  const PROGRAM: &str = "\
G21 G90 G94 G17
M3 S12000
G0X10.000Y10.000Z5.000
G1Z-1.000F30.0
G1X20.000F100.0
G0Z5.000
M5
M30
";

  #[test]
  fn opening_a_program_answers_its_move_count_and_time() {
    let directory = scratch("open");
    let path = write(&directory, "part.gcode", PROGRAM);
    let summary = open_gcode_impl(GcodeOpenRequest {
      path: path.to_string_lossy().into_owned(),
    })
    .expect("the program reads");
    assert_eq!(summary.moves, 4, "rapid, plunge, cut and retract");
    // The same figure the stream itself costs: (entry rapid + plunge + cut + retract) at the
    // segment's rates, in seconds.
    let mut expected = 0.0;
    let entry = ((10.0f64 * 10.0) + (10.0 * 10.0) + (5.0 * 5.0)).sqrt();
    expected += entry / 100.0 * 60.0;
    expected += 6.0 / 30.0 * 60.0;
    expected += 10.0 / 100.0 * 60.0;
    expected += 6.0 / 100.0 * 60.0;
    assert!((summary.seconds - expected).abs() < 1.0e-9, "{}", summary.seconds);
    fs::remove_dir_all(&directory).expect("cleanup");
  }

  #[test]
  fn a_line_the_reader_does_not_understand_refuses_the_program_by_number_and_text() {
    let directory = scratch("invalid");
    let path = write(&directory, "broken.gcode", "G0 X1 Y2 Z3\nG28 X0 Y0\n");
    let error = open_gcode_impl(GcodeOpenRequest {
      path: path.to_string_lossy().into_owned(),
    })
    .expect_err("G28 is not understood");
    assert_eq!(error.code, "gcode_invalid");
    assert!(error.message.contains("line 2"), "{}", error.message);
    assert!(error.message.contains("G28 X0 Y0"), "{}", error.message);
    fs::remove_dir_all(&directory).expect("cleanup");
  }

  #[test]
  fn a_missing_file_is_refused_by_path() {
    let directory = scratch("missing");
    let path = directory.join("absent.gcode");
    let error = open_gcode_impl(GcodeOpenRequest {
      path: path.to_string_lossy().into_owned(),
    })
    .expect_err("the file does not exist");
    assert_eq!(error.code, "gcode_unreadable");
    assert!(error.message.contains("absent.gcode"), "{}", error.message);
    fs::remove_dir_all(&directory).expect("cleanup");
  }
}
