//! The five writer dialects of `G-IMP-08` (task 141 T1, S2).
//!
//! The criterion names them: `FSTAX`, the OrCAD form, Allegro's `%FS…MO`, the obsolete `G70`/`G71`
//! unit codes, and a file with no `%FS` and no `%MO`. What each one means is not guessed here: the
//! reference implementation's parser is the source (`flatcam:appParsers/ParseGerber.py:186-191,258`,
//! cited by `docs/planning/flatcam-parity/02-importacion-de-fabricacion.md:226-228`), and the three
//! shapes it accepts are
//!
//! * `%FS([LTD])?([AI])X24Y24*%` — the ordinary format statement, with any of the three zero
//!   suppressions (`L`, `T` and `D`), which is where `FSTAX` comes from;
//! * `%FS…X24Y24*MO(IN|MM)*%` — format and units in **one** extended block, which is what Allegro
//!   writes (`ParseGerber.py:187`);
//! * `(G\d+)*\**%FS…X24Y24*%` — G-codes in front of the same block, which is the OrCAD form
//!   (`ParseGerber.py:188`);
//!
//! plus `G70`/`G71` as unit declarations (`ParseGerber.py:258`) and a file that declares neither
//! `%FS` nor `%MO`.
//!
//! Every case below draws the **same** board: a 10 × 10 mm dark square with a 2 mm dark circle at
//! (5, 5) inside it. The circle unions into the square, so the one thing all five must produce is a
//! single boundary of exactly 100 mm² at the same place — the dialects are five spellings of one
//! file, and a reader that answers differently per spelling is measuring its own arithmetic.
//!
//! What a dialect may **not** do is invent a scale. `docs/planning/flatcam-parity/02-…md` §5.3 is
//! explicit: without units, or without a digit format for a coordinate that carries no decimal
//! point, the reader refuses instead of assuming `IN`/`L` or `2:4`. That is why the fifth case
//! declares its units with `G71` and writes its coordinates with decimal points: the file states
//! both facts, just not with the modern statements, so nothing is assumed. The refusal that the
//! rule asks for is pinned separately in [`a_coordinate_without_a_point_and_without_fs_is_refused`].

use cam_geom::TolerancePolicy;
use cam_gerber::Skipped;

const TOLERANCE: TolerancePolicy = TolerancePolicy::standard();

/// The sum of the absolute areas of the image's boundaries: the harness' `contour_area_mm2`, and the
/// number FlatCAM reports under the same name.
fn contour_area(image: &cam_geom::region::Region) -> f64 {
  image
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum()
}

fn assert_the_same_board(text: &str, dialect: &str, side: f64) {
  let gerber = cam_gerber::parse(text).unwrap_or_else(|error| panic!("{dialect} refused: {error}"));
  let (image, skipped): (cam_geom::region::Region, Vec<Skipped>) = gerber
    .image_reporting(TOLERANCE)
    .unwrap_or_else(|error| panic!("{dialect} did not compose: {error}"));
  assert!(
    skipped.is_empty(),
    "{dialect} skipped {} construct(s): {skipped:?}",
    skipped.len()
  );
  assert_eq!(
    image.boundaries.len(),
    1,
    "{dialect}: the circle is inside the square and unions into it: {:?}",
    image.boundaries
  );
  let area = contour_area(&image);
  assert!(
    (area - side * side).abs() < 1.0e-9 * side * side,
    "{dialect}: area {area} is not the {side} × {side} mm square"
  );
  let bounds = image
    .boundaries
    .iter()
    .fold(cam_geom::Bounds::empty(), |bounds, boundary| {
      bounds.union(boundary.bounds())
    });
  for (got, want, what) in [
    (bounds.min.x, 0.0, "min x"),
    (bounds.min.y, 0.0, "min y"),
    (bounds.max.x, side, "max x"),
    (bounds.max.y, side, "max y"),
  ] {
    assert!(
      (got - want).abs() < 1.0e-9,
      "{dialect}: {what} is {got} and not {want}"
    );
  }
}

/// `%FSTAX…`: trailing zeros omitted, so a coordinate is the number with its zeros *cut off the
/// right* and the format supplying them back. 10.0000 mm in 2.4 is `10`, and 5.0000 mm is `05`.
#[test]
fn the_fstax_dialect_imports_the_board() {
  assert_the_same_board(
    "%FSTAX24Y24*%\n%MOMM*%\n%ADD10C,2.000000*%\nD10*\n%LPD*%\n\
     X0Y0D02*\nG36*\nX10Y0D01*\nX10Y10D01*\nX0Y10D01*\nX0Y0D01*\nG37*\n\
     X05Y05D03*\nM02*\n",
    "FSTAX", 10.0,
  );
}

/// `%FSDAX…`: no suppression — every coordinate is written at full width. The reference reads `D` as
/// the ordinary scaled integer (`ParseGerber.py:2818`), which is what makes this dialect cheap: it
/// is the `L` arithmetic with a declaration that no zero was dropped.
#[test]
fn the_no_zero_suppression_dialect_imports_the_board() {
  assert_the_same_board(
    "%FSDAX24Y24*%\n%MOMM*%\n%ADD10C,2.000000*%\nD10*\n%LPD*%\n\
     X000000Y000000D02*\nG36*\nX100000Y000000D01*\nX100000Y100000D01*\n\
     X000000Y100000D01*\nX000000Y000000D01*\nG37*\n\
     X050000Y050000D03*\nM02*\n",
    "FSDA (no suppression)", 10.0,
  );
}

/// Allegro: the units ride in the same extended block as the format (`ParseGerber.py:187`).
#[test]
fn the_allegro_combined_format_and_mode_dialect_imports_the_board() {
  assert_the_same_board(
    "%FSLAX24Y24*MOMM*%\n%ADD10C,2.000000*%\nD10*\n%LPD*%\n\
     X000000Y000000D02*\nG36*\nX100000Y000000D01*\nX100000Y100000D01*\n\
     X000000Y100000D01*\nX000000Y000000D01*\nG37*\n\
     X050000Y050000D03*\nM02*\n",
    "Allegro %FS…MO", 10.0,
  );
}

/// OrCAD: G-codes in front of the same block, on one line (`ParseGerber.py:188`). The G-code is the
/// quadrant declaration the block is glued behind, so the reader has to see both without a newline
/// between them.
#[test]
fn the_orcad_g_code_prefixed_format_dialect_imports_the_board() {
  assert_the_same_board(
    "G75*%FSLAX24Y24*%\n%MOMM*%\n%ADD10C,2.000000*%\nD10*\n%LPD*%\n\
     X000000Y000000D02*\nG36*\nX100000Y000000D01*\nX100000Y100000D01*\n\
     X000000Y100000D01*\nX000000Y000000D01*\nG37*\n\
     X050000Y050000D03*\nM02*\n",
    "OrCAD", 10.0,
  );
}

/// The obsolete unit codes: `G71` is millimetres and `G70` inches (`ParseGerber.py:258`). Same board
/// twice, so a reader that confuses the two cannot pass on one of them.
#[test]
fn the_obsolete_g70_g71_unit_codes_import_the_board() {
  assert_the_same_board(
    "%FSLAX24Y24*%\nG71*\n%ADD10C,2.000000*%\nD10*\n%LPD*%\n\
     X000000Y000000D02*\nG36*\nX100000Y000000D01*\nX100000Y100000D01*\n\
     X000000Y100000D01*\nX000000Y000000D01*\nG37*\n\
     X050000Y050000D03*\nM02*\n",
    "G71 (metric)", 10.0,
  );
  // The inch case is one inch on a side, and not ten millimetres: 10 mm is not a whole number of
  // 2.4 inches, and a fixture that rounded it would be measuring the rounding.
  assert_the_same_board(
    "%FSLAX24Y24*%\nG70*\n%ADD10C,2.000000*%\nD10*\n%LPD*%\n\
     X000000Y000000D02*\nG36*\nX010000Y000000D01*\nX010000Y010000D01*\n\
     X000000Y010000D01*\nX000000Y000000D01*\nG37*\n\
     X005000Y005000D03*\nM02*\n",
    "G70 (inch)",
    25.4,
  );
}

/// A file that declares neither `%FS` nor `%MO`, and declares its scale the other way: a decimal
/// point in every coordinate, and `G71` for the units. Nothing here is assumed — the number carries
/// its own digits and the file names its unit, which is exactly what §5.3 asks for.
#[test]
fn a_file_with_no_fs_and_no_mo_whose_coordinates_carry_their_own_point_imports_the_board() {
  assert_the_same_board(
    "G71*\n%ADD10C,2.000000*%\nD10*\n%LPD*%\n\
     X0.0Y0.0D02*\nG36*\nX10.0Y0.0D01*\nX10.0Y10.0D01*\n\
     X0.0Y10.0D01*\nX0.0Y0.0D01*\nG37*\n\
     X5.0Y5.0D03*\nM02*\n",
    "no %FS and no %MO", 10.0,
  );
}

/// The other half of §5.3, pinned so that accepting the case above does not quietly accept this one:
/// without a `%FS`, a coordinate with no decimal point has no declared scale, and the file is refused
/// by name rather than read as `2:4`.
#[test]
fn a_coordinate_without_a_point_and_without_fs_is_refused() {
  let error = cam_gerber::parse("G71*\n%ADD10C,2.000000*%\nD10*\nX0Y0D02*\nX100000Y0D01*\nM02*\n")
    .expect_err("an undeclared digit format for a coordinate with no point is a refusal");
  let message = error.to_string();
  assert!(
    message.contains("decimal point"),
    "the refusal names what is missing: {message}"
  );
}
