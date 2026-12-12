//! Behaviour tests for the Gerber RS-274X reader.

use cam_geom::{Arc, Point2, Segment};
use cam_gerber::{
  parse, Command, Format, GerberError, MacroPrimitive, Polarity, Units, ZeroSuppression,
};

const KICAD_EXCERPT: &str = "\
%TF.GenerationSoftware,KiCad,Pcbnew,10.0.7*%
%FSLAX46Y46*%
G04 Gerber Fmt 4.6, Leading zero omitted, Abs format (unit mm)*
%MOMM*%
%LPD*%
G01*
%AMRoundRect*
0 Rectangle with rounded corners*
0 $1 Rounding radius*
0 $2 $3 $4 $5 $6 $7 $8 $9 X,Y pos of 4 corners*
0 Add a 4 corners polygon primitive as box body*
4,1,4,$2,$3,$4,$5,$6,$7,$8,$9,$2,$3,0*
0 Add four circle primitives for the rounded corners*
1,1,$1+$1,$2,$3*
1,1,$1+$1,$4,$5*
1,1,$1+$1,$6,$7*
1,1,$1+$1,$8,$9*
0 Add four rect primitives between the rounded corners*
20,1,$1+$1,$2,$3,$4,$5,0*
20,1,$1+$1,$4,$5,$6,$7,0*
20,1,$1+$1,$6,$7,$8,$9,0*
20,1,$1+$1,$8,$9,$2,$3,0*%
%ADD10RoundRect,0.250000X-0.574524X-0.097227X-0.097227X-0.574524X0.574524X0.097227X0.097227X0.574524X0*%
%ADD11O,3.000000X7.000000*%
%ADD14C,0.660400*%
D10*
X-11528623Y12798623D03*
X-17267400Y2027700D02*
G75*
G02*
X-796519Y17414890I17240020J-1945160D01*
G01*
G36*
X413825Y19511607D02*
G01*
X1261081Y19474615D01*
X1263790Y19474437D01*
G37*
M02*
";

fn close_point(actual: Point2, expected: (f64, f64)) -> bool {
  (actual.x - expected.0).abs() < 1.0e-9 && (actual.y - expected.1).abs() < 1.0e-9
}

#[test]
fn parses_format_units_first_command_and_dark_polarity() {
  let file = parse(KICAD_EXCERPT).expect("fixture parses");
  assert_eq!(
    file.format,
    Format {
      zero_suppression: ZeroSuppression::Leading,
      integer_digits: 4,
      decimal_digits: 6,
    }
  );
  assert_eq!(file.units, Units::Millimetre);
  // Polarity is state, so it is a command and it comes before the first draw.
  assert_eq!(
    file.commands.first().copied(),
    Some(Command::Polarity(Polarity::Dark)),
    "the polarity command precedes the first draw, because it is state"
  );
  assert_eq!(
    file.commands.get(1).copied(),
    Some(Command::SelectAperture(10))
  );
  // And it is no longer merely text in the attribute stream.
  assert!(
    !file.attributes.iter().any(|a| a.contains("LP")),
    "polarity left the attribute stream: {:?}",
    file.attributes
  );
}

#[test]
fn parses_clear_polarity_as_a_command() {
  let file = parse("%FSLAX46Y46*%\n%MOMM*%\n%LPC*%\nM02*\n").expect("clear polarity parses");
  assert_eq!(
    file.commands.first().copied(),
    Some(Command::Polarity(Polarity::Clear)),
    "clear polarity is the same command carrying the other state"
  );
}

#[test]
fn refuses_a_polarity_it_does_not_implement() {
  // `%LPI*%` is a real Gerber statement (inverted polarity). Naming it is honest;
  // guessing at dark would cut material the file never asked to cut.
  let err = parse("%FSLAX46Y46*%\n%MOMM*%\n%LPI*%\nM02*\n").expect_err("LPI is not supported");
  let text = format!("{err}");
  assert!(
    text.contains("LPI"),
    "the refusal names the statement it cannot honour: {text}"
  );
}

#[test]
fn parses_three_apertures_with_templates_and_parameters() {
  let file = parse(KICAD_EXCERPT).expect("fixture parses");
  assert_eq!(file.apertures.len(), 3);
  let a10 = file
    .apertures
    .iter()
    .find(|a| a.code == 10)
    .expect("aperture 10");
  assert_eq!(a10.template, "RoundRect");
  assert_eq!(a10.parameters.len(), 10);
  assert!((a10.parameters[0] - 0.25).abs() < 1.0e-12);

  let a11 = file
    .apertures
    .iter()
    .find(|a| a.code == 11)
    .expect("aperture 11");
  assert_eq!(a11.template, "O");
  assert_eq!(a11.parameters, vec![3.0, 7.0]);

  let a14 = file
    .apertures
    .iter()
    .find(|a| a.code == 14)
    .expect("aperture 14");
  assert_eq!(a14.template, "C");
  assert_eq!(a14.parameters.len(), 1);
  assert!((a14.parameters[0] - 0.6604).abs() < 1.0e-12);
}

#[test]
fn parses_roundrect_macro_primitives_in_order_without_comment_lines() {
  let file = parse(KICAD_EXCERPT).expect("fixture parses");
  assert_eq!(file.macros.len(), 1);
  let m = &file.macros[0];
  assert_eq!(m.name, "RoundRect");
  let codes: Vec<u32> = m
    .primitives
    .iter()
    .map(|p: &MacroPrimitive| p.code)
    .collect();
  assert_eq!(codes, vec![4, 1, 1, 1, 1, 20, 20, 20, 20]);
}

#[test]
fn parses_flash_move_and_arc_with_expected_coordinates() {
  let file = parse(KICAD_EXCERPT).expect("fixture parses");
  // flash at (-11.528623, 12.798623)
  let flash = file
    .commands
    .iter()
    .find_map(|c| match *c {
      Command::Flash { at } => Some(at),
      _ => None,
    })
    .expect("flash");
  assert!(
    close_point(flash, (-11.528623, 12.798623)),
    "flash {flash:?}"
  );
  // move at (-17.2674, 2.0277)
  let moves: Vec<Point2> = file
    .commands
    .iter()
    .filter_map(|c| match *c {
      Command::Move { to } => Some(to),
      _ => None,
    })
    .collect();
  assert!(
    moves.iter().any(|p| close_point(*p, (-17.2674, 2.0277))),
    "moves {moves:?}"
  );
  // arc ends at (-0.796519, 17.41489) with offset (17.24002, -1.94516) clockwise true
  let arc = file
    .commands
    .iter()
    .find_map(|c| match *c {
      Command::Arc {
        to,
        offset,
        clockwise,
      } => Some((to, offset, clockwise)),
      _ => None,
    })
    .expect("arc");
  assert!(
    close_point(arc.0, (-0.796519, 17.41489)),
    "arc to {:?}",
    arc.0
  );
  assert!(
    (arc.1 .0 - 17.24002).abs() < 1.0e-9 && (arc.1 .1 - (-1.94516)).abs() < 1.0e-9,
    "arc offset {:?}",
    arc.1
  );
  assert!(arc.2, "arc clockwise");
}

#[test]
fn parses_region_with_exactly_two_lines_inside() {
  let file = parse(KICAD_EXCERPT).expect("fixture parses");
  let mut in_region = false;
  let mut region_lines: Vec<Point2> = Vec::new();
  let mut region_count = 0;
  for cmd in &file.commands {
    match *cmd {
      Command::RegionBegin => {
        in_region = true;
        region_count += 1;
      }
      Command::RegionEnd => {
        in_region = false;
      }
      Command::Line { to } if in_region => region_lines.push(to),
      _ => {}
    }
  }
  assert_eq!(region_count, 1);
  assert_eq!(region_lines.len(), 2, "region lines: {region_lines:?}");
  assert!(
    close_point(region_lines[0], (1.261081, 19.474615)),
    "{:?}",
    region_lines[0]
  );
  assert!(
    close_point(region_lines[1], (1.26379, 19.474437)),
    "{:?}",
    region_lines[1]
  );
}

// Task 141 T1 (S2): the zero-suppression letter stopped being a refusal. `FSTAX` is one of the five
// writer dialects `G-IMP-08` names, and `tests/dialects.rs` holds the reader to it (and to `FSDAX`)
// against the same board. What stays a refusal on the same statement is the coordinate **mode**: this
// reader has no incremental arithmetic, so a relative format is refused by name and by line instead
// of being read as if it were absolute.
#[test]
fn refuses_incremental_coordinates_naming_its_line() {
  let err = parse("%FSLIX24Y24*%\n%MOMM*%\n").expect_err("incremental coordinates refused");
  assert!(
    matches!(err, GerberError::Unsupported { line: 1, .. }),
    "{err:?}"
  );
  let msg = err.to_string();
  assert!(msg.contains("incremental"), "{msg}");
}

#[test]
fn refuses_g74_single_quadrant_naming_its_line() {
  let err = parse("%FSLAX46Y46*%\n%MOMM*%\nG74*\n").expect_err("G74 refused");
  assert!(
    matches!(err, GerberError::Unsupported { line: 3, .. }),
    "{err:?}"
  );
  assert!(err.to_string().contains("G74"), "{err}");
}

#[test]
fn refuses_d03_with_no_aperture_selected_naming_its_line() {
  let err = parse("%FSLAX46Y46*%\n%MOMM*%\nX0Y0D03*\n").expect_err("no aperture");
  assert!(
    matches!(err, GerberError::NoApertureSelected { line: 3 }),
    "{err:?}"
  );
}

#[test]
fn refuses_d01_outside_a_region_with_no_aperture_selected_naming_its_line() {
  // A draw outside a region is a stroke swept by the selected aperture, so the selection is
  // required there. Only a region draws without one (E1.4, task 061).
  let err = parse("%FSLAX46Y46*%\n%MOMM*%\nX0Y0D01*\n").expect_err("no aperture");
  assert!(
    matches!(err, GerberError::NoApertureSelected { line: 3 }),
    "{err:?}"
  );
}

#[test]
fn a_region_filled_before_any_aperture_is_selected_needs_no_aperture() {
  // KiCad emits a polygon pour as a G36/G37 region with no `Dnn*` selection in front of it, because
  // a region is filled between its own boundary and has no aperture: the file defines the table and
  // then goes straight to `G36*`. Requiring a selection there refuses two corpus mask layers whole.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\nG01*\n\
     G36*\nX000000000Y000000000D02*\n\
     X010000000Y000000000D01*\nX010000000Y010000000D01*\n\
     X000000000Y010000000D01*\nX000000000Y000000000D01*\n\
     G37*\nM02*\n",
  )
  .expect("a region needs no aperture");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(image.boundaries.len(), 1, "one boundary");
  assert!(image.boundaries[0].is_closed(), "the boundary is closed");
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - 0.0).abs() < 1.0e-9, "min x {bounds:?}");
  assert!((bounds.min.y - 0.0).abs() < 1.0e-9, "min y {bounds:?}");
  assert!((bounds.max.x - 10.0).abs() < 1.0e-9, "max x {bounds:?}");
  assert!((bounds.max.y - 10.0).abs() < 1.0e-9, "max y {bounds:?}");
}

#[test]
fn refuses_d99_undefined_aperture_naming_its_line() {
  let text = "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,1.0*%\nD99*\n";
  let err = parse(text).expect_err("undefined aperture");
  assert!(
    matches!(
      err,
      GerberError::UnknownAperture {
        line: 4,
        aperture: 99
      }
    ),
    "{err:?}"
  );
  assert!(err.to_string().contains("99"), "{err}");
}

#[test]
fn a_format_whose_digits_are_not_digits_is_refused_rather_than_panicking() {
  // "AA" has the right length and matches itself, so the shape checks pass; the characters are not
  // digits. Before this test the reader unwrapped that conversion and panicked on untrusted input.
  let error = parse("%FSLAXAAYAA*%\n%MOMM*%\nM02*\n").expect_err("AA is not a format");
  assert!(matches!(error, GerberError::Invalid { .. }), "{error:?}");
  assert!(error.to_string().contains("FSLAXAAYAA"), "{error}");
}

#[test]
fn a_file_that_ends_inside_an_extended_block_is_refused() {
  // The second block never closes, so its contents were never processed. Returning Ok here would
  // hand the caller a document missing whatever that block defined, with no diagnostic at all.
  let error = parse("%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.25*%\n%ADD11C,0.5")
    .expect_err("the block never closes");
  assert!(matches!(error, GerberError::Invalid { .. }), "{error:?}");
  assert!(error.to_string().contains("never closed"), "{error}");
}

const TOLERANCE: cam_geom::TolerancePolicy = cam_geom::TolerancePolicy::uniform(1.0e-6);

#[test]
fn a_region_square_becomes_one_closed_boundary_of_four_lines_with_expected_bounds() {
  // A G36/G37 square drawn as four D01 lines is one boundary, closed, and line-only.
  // FSLAX36Y36 => 3 integer and 6 decimal digits, so 10.0 mm is 010000000.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
     X000000000Y000000000D02*\nG36*\n\
     X010000000Y000000000D01*\nX010000000Y010000000D01*\n\
     X000000000Y010000000D01*\nX000000000Y000000000D01*\n\
     G37*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(image.boundaries.len(), 1, "one boundary");
  let boundary = &image.boundaries[0];
  assert!(boundary.is_closed(), "the boundary is closed");
  let segments = boundary.segments();
  assert_eq!(segments.len(), 4, "four segments");
  assert!(
    segments
      .iter()
      .all(|segment| matches!(segment, cam_geom::Segment::Line(_))),
    "every segment is a line: {segments:?}"
  );
  let bounds = boundary.bounds();
  assert!((bounds.min.x - 0.0).abs() < 1.0e-9, "min x {:?}", bounds);
  assert!((bounds.min.y - 0.0).abs() < 1.0e-9, "min y {:?}", bounds);
  assert!((bounds.max.x - 10.0).abs() < 1.0e-9, "max x {:?}", bounds);
  assert!((bounds.max.y - 10.0).abs() < 1.0e-9, "max y {:?}", bounds);
}

#[test]
fn a_dark_square_minus_a_smaller_clear_square_yields_outer_and_inner_hole_boundaries() {
  // Polarity is applied at RegionEnd: dark unions material, clear subtracts it, leaving a hole.
  // FSLAX36Y36 => 3 integer and 6 decimal digits.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
     %LPD*%\nX000000000Y000000000D02*\nG36*\n\
     X020000000Y000000000D01*\nX020000000Y020000000D01*\n\
     X000000000Y020000000D01*\nX000000000Y000000000D01*\nG37*\n\
     %LPC*%\nX005000000Y005000000D02*\nG36*\n\
     X015000000Y005000000D01*\nX015000000Y015000000D01*\n\
     X005000000Y015000000D01*\nX005000000Y005000000D01*\nG37*\n\
     M02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    image.boundaries.len(),
    2,
    "the outer boundary plus the inner hole: {:?}",
    image.boundaries
  );
  let outer = image
    .boundaries
    .iter()
    .find(|boundary| (boundary.bounds().max.x - 20.0).abs() < 1.0e-9)
    .expect("outer boundary present");
  let hole = image
    .boundaries
    .iter()
    .find(|boundary| (boundary.bounds().max.x - 15.0).abs() < 1.0e-9)
    .expect("inner hole boundary present");
  let hole_bounds = hole.bounds();
  assert!((hole_bounds.min.x - 5.0).abs() < 1.0e-9, "hole min x");
  assert!((hole_bounds.min.y - 5.0).abs() < 1.0e-9, "hole min y");
  assert!((hole_bounds.max.y - 15.0).abs() < 1.0e-9, "hole max y");
  assert!(
    !image.contains(cam_geom::Point2::new(10.0, 10.0), TOLERANCE),
    "the centre of the clear window is not material"
  );
  assert!(
    image.contains(cam_geom::Point2::new(2.0, 10.0), TOLERANCE),
    "a point inside the outer ring is material"
  );
  assert!(
    !image.contains(cam_geom::Point2::new(25.0, 10.0), TOLERANCE),
    "outside the outer boundary is not material"
  );
  let _ = outer;
}

#[test]
fn a_region_arc_is_kept_as_a_segment_arc_not_flattened() {
  // S4: an arc of Gerber enters the region as an arc, never sampled into lines.
  // A quarter circle: centre (0,0), radius 10, from (10,0) to (0,10) counter-clockwise (G03).
  // I,J are offsets from start to centre: (-10, 0). FSLAX36Y36 => 10.0 mm is 010000000.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
     X010000000Y000000000D02*\nG36*\n\
     G03*\nX000000000Y010000000I-010000000J000000000D01*\n\
     G01*\nX000000000Y000000000D01*\nX010000000Y000000000D01*\n\
     G37*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(image.boundaries.len(), 1);
  let segments = image.boundaries[0].segments();
  let arcs: Vec<_> = segments
    .iter()
    .filter_map(|segment| match segment {
      cam_geom::Segment::Arc(arc) => Some(arc),
      _ => None,
    })
    .collect();
  assert_eq!(
    arcs.len(),
    1,
    "exactly one arc segment survives: {segments:?}"
  );
  let arc = arcs[0];
  assert!(
    (arc.radius() - 10.0).abs() < 1.0e-6,
    "radius {:?}",
    arc.radius()
  );
  assert!(
    (arc.sweep().abs() - std::f64::consts::FRAC_PI_2).abs() < 1.0e-6,
    "quarter-turn sweep {:?}",
    arc.sweep()
  );
  assert!(
    arc.is_ccw(),
    "counter-clockwise arc, got sweep {:?}",
    arc.sweep()
  );
}

#[test]
fn a_multi_quadrant_arc_sweeps_the_long_way_round() {
  // The dialect is G75 multi-quadrant: the arc travels in the commanded direction,
  // so it may sweep more than half a turn. Centre (0,0), radius 10, from (0,10)
  // clockwise to (-10,0) covers 270 degrees. A reader that took the shorter way
  // between the same endpoints would produce 90 and still look plausible.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
     X000000000Y010000000D02*\nG36*\n\
     G02*\nX-010000000Y000000000I000000000J-010000000D01*\n\
     G01*\nX000000000Y000000000D01*\nX000000000Y010000000D01*\n\
     G37*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  let segments = image.boundaries[0].segments();
  let arcs: Vec<_> = segments
    .iter()
    .filter_map(|segment| match segment {
      cam_geom::Segment::Arc(arc) => Some(*arc),
      _ => None,
    })
    .collect();
  assert_eq!(arcs.len(), 1, "one arc segment: {segments:?}");
  let arc = arcs[0];
  let three_quarters = 3.0 * std::f64::consts::FRAC_PI_2;
  assert!(
    (arc.sweep().abs() - three_quarters).abs() < 1.0e-6,
    "a 270 degree sweep, not the 90 degree shortcut: {:?}",
    arc.sweep()
  );
  // The contour is canonicalised to a counter-clockwise outer boundary, so the stored arc
  // runs the other way round: assert the curve, not the direction flag. A 90 degree
  // shortcut would keep the same endpoints and put the midpoint on the opposite side.
  let midpoint = arc.point_at_fraction(0.5);
  let diagonal = 10.0 / std::f64::consts::SQRT_2;
  assert!(
    (midpoint.x - diagonal).abs() < 1.0e-6 && (midpoint.y + diagonal).abs() < 1.0e-6,
    "the arc rounds the far side through (7.07, -7.07), not the near side: {midpoint:?}"
  );
}

#[test]
fn a_dark_c_flash_of_diameter_two_at_five_five_gives_bounds_one_millimetre_round_the_point() {
  // Command stream: [SelectAperture(10)=0, Flash=1]. Diameter 2 => radius 1, centred at (5,5).
  let gerber =
    parse("%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,2.0*%\nD10*\nX005000000Y005000000D03*\nM02*\n")
      .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    image.boundaries.len(),
    1,
    "one boundary: {:?}",
    image.boundaries
  );
  let boundary = &image.boundaries[0];
  assert!(
    boundary
      .segments()
      .iter()
      .all(|segment| matches!(segment, cam_geom::Segment::Arc(_))),
    "a circular aperture is a circle, not a polygon: {:?}",
    boundary.segments()
  );
  let bounds = boundary.bounds();
  assert!((bounds.min.x - 4.0).abs() < 1.0e-6, "min x {bounds:?}");
  assert!((bounds.min.y - 4.0).abs() < 1.0e-6, "min y {bounds:?}");
  assert!((bounds.max.x - 6.0).abs() < 1.0e-6, "max x {bounds:?}");
  assert!((bounds.max.y - 6.0).abs() < 1.0e-6, "max y {bounds:?}");
  let area: f64 = image
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum();
  assert!(
    (area - std::f64::consts::PI).abs() < 1.0e-9,
    "area is the exact circle area pi, got {area}"
  );
  assert!(
    image.contains(cam_geom::Point2::new(5.0, 5.0), TOLERANCE),
    "the flash point is material"
  );
  assert!(
    !image.contains(cam_geom::Point2::new(5.0, 6.5), TOLERANCE),
    "beyond the radius is not material"
  );
}

#[test]
fn a_dark_r_flash_of_four_by_two_at_five_five_is_centred_on_the_flash_point() {
  // A Gerber R flash is centred on the point: 4 wide by 2 high at (5,5) spans (3,4)-(7,6),
  // which cam_geom::primitive::rectangle would place corner-anchored unless translated.
  let gerber =
    parse("%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,4.0X2.0*%\nD10*\nX005000000Y005000000D03*\nM02*\n")
      .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    image.boundaries.len(),
    1,
    "one boundary: {:?}",
    image.boundaries
  );
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - 3.0).abs() < 1.0e-9, "min x {bounds:?}");
  assert!((bounds.min.y - 4.0).abs() < 1.0e-9, "min y {bounds:?}");
  assert!((bounds.max.x - 7.0).abs() < 1.0e-9, "max x {bounds:?}");
  assert!((bounds.max.y - 6.0).abs() < 1.0e-9, "max y {bounds:?}");
  let cx = (bounds.min.x + bounds.max.x) / 2.0;
  let cy = (bounds.min.y + bounds.max.y) / 2.0;
  assert!((cx - 5.0).abs() < 1.0e-9, "centred on x: {cx}");
  assert!((cy - 5.0).abs() < 1.0e-9, "centred on y: {cy}");
}

#[test]
fn a_clear_c_flash_cuts_a_hole_through_a_dark_r_region() {
  // Dark 10x10 region, then a clear circular flash of diameter 2 at its centre (5,5): polarity
  // applies to flashes the same way as to region blocks, so the circle is subtracted as a hole.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,2.0*%\nD10*\n\
     %LPD*%\nX000000000Y000000000D02*\nG36*\n\
     X010000000Y000000000D01*\nX010000000Y010000000D01*\n\
     X000000000Y010000000D01*\nX000000000Y000000000D01*\nG37*\n\
     %LPC*%\nX005000000Y005000000D03*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    image.boundaries.len(),
    2,
    "outer boundary plus inner hole: {:?}",
    image.boundaries
  );
  let outer = image
    .boundaries
    .iter()
    .find(|boundary| (boundary.bounds().max.x - 10.0).abs() < 1.0e-6)
    .expect("outer boundary present");
  let hole = image
    .boundaries
    .iter()
    .find(|boundary| (boundary.bounds().max.x - 6.0).abs() < 1.0e-6)
    .expect("inner hole boundary present");
  let hole_bounds = hole.bounds();
  assert!(
    (hole_bounds.min.x - 4.0).abs() < 1.0e-6,
    "hole min x {hole_bounds:?}"
  );
  assert!(
    (hole_bounds.min.y - 4.0).abs() < 1.0e-6,
    "hole min y {hole_bounds:?}"
  );
  assert!(
    !image.contains(cam_geom::Point2::new(5.0, 5.0), TOLERANCE),
    "the flashed centre is cleared"
  );
  assert!(
    image.contains(cam_geom::Point2::new(2.0, 5.0), TOLERANCE),
    "material remains around the hole"
  );
  assert!(
    !image.contains(cam_geom::Point2::new(12.0, 5.0), TOLERANCE),
    "outside the region is not material"
  );
  assert!(
    hole
      .segments()
      .iter()
      .all(|segment| matches!(segment, cam_geom::Segment::Arc(_))),
    "the cleared hole is a circle, not a polygon: {:?}",
    hole.segments()
  );
  // material area = outer minus hole
  let outer_area = outer.signed_area().abs();
  let hole_area = hole.signed_area().abs();
  assert!(
    ((outer_area - hole_area) - (100.0 - std::f64::consts::PI)).abs() < 1.0e-9,
    "remaining material is 100-pi, got {}",
    outer_area - hole_area
  );
  let _ = outer;
}

#[test]
fn an_obround_aperture_flash_wider_than_tall_is_a_horizontal_stadium() {
  // S2: O aperture 2.0 wide by 1.0 tall at the origin is a stadium: semicircular ends on the
  // short (vertical) axis and straight sides along the long axis, bounds (-1,-0.5)-(1,0.5).
  let gerber =
    parse("%FSLAX36Y36*%\n%MOMM*%\n%ADD10O,2.0X1.0*%\nD10*\nX000000000Y000000000D03*\nM02*\n")
      .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(image.boundaries.len(), 1, "one boundary");
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - -1.0).abs() < 1.0e-6, "min x {bounds:?}");
  assert!((bounds.min.y - -0.5).abs() < 1.0e-6, "min y {bounds:?}");
  assert!((bounds.max.x - 1.0).abs() < 1.0e-6, "max x {bounds:?}");
  assert!((bounds.max.y - 0.5).abs() < 1.0e-6, "max y {bounds:?}");
  let turned: f64 = caps(&image).iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    (turned - std::f64::consts::TAU).abs() < 1.0e-6,
    "the semicircular ends form one full turn, got {turned}"
  );
  assert!(
    image.contains(cam_geom::Point2::new(0.0, 0.0), TOLERANCE),
    "centre is material"
  );
  assert!(
    !image.contains(cam_geom::Point2::new(1.2, 0.0), TOLERANCE),
    "beyond the rounded end is not material"
  );
}

#[test]
fn an_obround_aperture_flash_taller_than_wide_is_a_vertical_stadium() {
  // O aperture 1.0 wide by 3.0 tall: semicircular ends on the horizontal axis.
  let gerber =
    parse("%FSLAX36Y36*%\n%MOMM*%\n%ADD10O,1.0X3.0*%\nD10*\nX000000000Y000000000D03*\nM02*\n")
      .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(image.boundaries.len(), 1, "one boundary");
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - -0.5).abs() < 1.0e-6, "min x {bounds:?}");
  assert!((bounds.min.y - -1.5).abs() < 1.0e-6, "min y {bounds:?}");
  assert!((bounds.max.x - 0.5).abs() < 1.0e-6, "max x {bounds:?}");
  assert!((bounds.max.y - 1.5).abs() < 1.0e-6, "max y {bounds:?}");
  let turned: f64 = caps(&image).iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    (turned - std::f64::consts::TAU).abs() < 1.0e-6,
    "the semicircular ends form one full turn, got {turned}"
  );
}

#[test]
fn an_obround_aperture_flash_with_equal_width_and_height_is_a_circle() {
  // Equal sizes degenerate to a circle of that diameter.
  let gerber =
    parse("%FSLAX36Y36*%\n%MOMM*%\n%ADD10O,2.0X2.0*%\nD10*\nX005000000Y005000000D03*\nM02*\n")
      .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - 4.0).abs() < 1.0e-6, "min x {bounds:?}");
  assert!((bounds.min.y - 4.0).abs() < 1.0e-6, "min y {bounds:?}");
  assert!((bounds.max.x - 6.0).abs() < 1.0e-6, "max x {bounds:?}");
  assert!((bounds.max.y - 6.0).abs() < 1.0e-6, "max y {bounds:?}");
  assert!(
    image.boundaries[0]
      .segments()
      .iter()
      .all(|segment| matches!(segment, cam_geom::Segment::Arc(_))),
    "equal sizes give a circle: {:?}",
    image.boundaries[0].segments()
  );
}

/// The endpoints of a drawn stroke's straight sides, in micrometres, sorted.
fn line_ends(image: &cam_geom::region::Region) -> Vec<(i64, i64)> {
  let mut ends: Vec<(i64, i64)> = image
    .boundaries
    .iter()
    .flat_map(|contour| contour.segments())
    .filter(|segment| matches!(segment, cam_geom::Segment::Line(_)))
    .flat_map(|segment| [segment.start_point(), segment.end_point()])
    .map(|point| {
      (
        (point.x * 1.0e6).round() as i64,
        (point.y * 1.0e6).round() as i64,
      )
    })
    .collect();
  ends.sort_unstable();
  ends
}

fn caps(image: &cam_geom::region::Region) -> Vec<cam_geom::Arc> {
  image
    .boundaries
    .iter()
    .flat_map(|contour| contour.segments())
    .filter_map(|segment| match segment {
      cam_geom::Segment::Arc(arc) => Some(arc),
      _ => None,
    })
    .collect()
}

#[test]
fn a_circular_draw_is_the_aperture_swept_along_the_segment() {
  // S6: a draw outside a region is the aperture dragged along the segment. Diameter 2 from
  // (0,0) to (10,0) gives a capsule: two straight sides at y = +-1 and two half-turn caps.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,2.0*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX010000000Y000000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(image.boundaries.len(), 1, "a capsule is one boundary");
  assert_eq!(
    line_ends(&image),
    vec![
      (0, -1_000_000),
      (0, 1_000_000),
      (10_000_000, -1_000_000),
      (10_000_000, 1_000_000),
    ],
    "the sides run the segment's length at the aperture's half width"
  );
  // The arrangement may split an arc where a seam lands on the body's edge, so count the turning
  // rather than the pieces: two round caps together are one full turn, at the aperture's radius.
  let caps = caps(&image);
  assert!(!caps.is_empty(), "a capsule has round ends");
  let turned: f64 = caps.iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    (turned - std::f64::consts::TAU).abs() < 1.0e-6,
    "two half-turn caps are one full turn, got {turned}"
  );
  for cap in &caps {
    assert!(
      (cap.radius() - 1.0).abs() < 1.0e-6,
      "cap radius {:?}",
      cap.radius()
    );
  }
}

#[test]
fn a_diagonal_draw_sweeps_the_same_capsule() {
  // The aperture's half width is offset along the segment's normal, so a stroke at 45 degrees
  // is not the axis-aligned capsule moved about: an implementation that only swept along x or y
  // would land on different corners.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,2.0*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX006000000Y008000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    line_ends(&image),
    vec![
      (-800_000, 600_000),
      (800_000, -600_000),
      (5_200_000, 8_600_000),
      (6_800_000, 7_400_000),
    ],
    "the normal of a (6,8) segment is (-0.8, 0.6), not an axis"
  );
  let turned: f64 = caps(&image).iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    (turned - std::f64::consts::TAU).abs() < 1.0e-6,
    "the caps stay round at any angle, got {turned}"
  );
}

#[test]
fn a_clear_draw_cuts_a_track_out_of_a_dark_region() {
  // The stroke goes through the polarity accumulator like everything else: clear subtracts.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,2.0*%\n%LPD*%\nD10*\n\
     X000000000Y000000000D02*\nG36*\n\
     X020000000Y000000000D01*\nX020000000Y020000000D01*\n\
     X000000000Y020000000D01*\nX000000000Y000000000D01*\n\
     G37*\n%LPC*%\n\
     X-005000000Y010000000D02*\nG01*\nX025000000Y010000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    image.boundaries.len(),
    2,
    "a clear track across the square leaves two pieces"
  );
}

/// How many distinct directions a shape's straight sides point in.
fn line_directions(image: &cam_geom::region::Region) -> usize {
  let mut directions: Vec<(i64, i64)> = image
    .boundaries
    .iter()
    .flat_map(|contour| contour.segments())
    .filter(|segment| matches!(segment, cam_geom::Segment::Line(_)))
    .map(|segment| (segment.start_point(), segment.end_point()))
    .filter_map(|(start, end)| {
      let (dx, dy) = (end.x - start.x, end.y - start.y);
      let length = (dx * dx + dy * dy).sqrt();
      if length <= 0.0 {
        return None;
      }
      let unit = (
        (dx / length * 1.0e6).round() as i64,
        (dy / length * 1.0e6).round() as i64,
      );
      // An edge and its reverse are one direction.
      Some(if unit < (0, 0) {
        (-unit.0, -unit.1)
      } else {
        unit
      })
    })
    .collect();
  directions.sort_unstable();
  directions.dedup();
  directions.len()
}

/// The box a shape's straight sides span, in micrometres.
fn line_bounds(image: &cam_geom::region::Region) -> (i64, i64, i64, i64) {
  let ends = line_ends(image);
  ends.iter().fold(
    (i64::MAX, i64::MAX, i64::MIN, i64::MIN),
    |(min_x, min_y, max_x, max_y), (x, y)| {
      (min_x.min(*x), min_y.min(*y), max_x.max(*x), max_y.max(*y))
    },
  )
}

#[test]
fn a_rectangular_draw_sweeps_the_aperture_into_a_rectangle() {
  // S6: 2 by 4 from (0,0) to (10,0) is the Minkowski sum of the aperture and the segment: the
  // aperture at each end plus the swept sides, which here is the 12 by 4 rectangle. No arcs.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,2.0X4.0*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX010000000Y000000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert!(
    caps(&image).is_empty(),
    "a rectangular sweep has straight sides only"
  );
  // The arrangement splits a side wherever a seam lands on it, so assert the shape, not the pieces.
  assert_eq!(
    line_bounds(&image),
    (-1_000_000, -2_000_000, 11_000_000, 2_000_000),
    "two wide plus ten long, four tall, centred on the segment"
  );
  assert_eq!(
    image.boundaries.len(),
    1,
    "one rectangle, however it is cut"
  );
}

#[test]
fn a_rectangular_draw_at_an_angle_is_a_hexagon_not_a_rotated_rectangle() {
  // The same aperture swept at an angle cannot be a rotated rectangle: the sum is a hexagon.
  // Asserting only the bounds would pass for a rotated rectangle too, so the corner count is
  // what tells them apart.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,2.0X2.0*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX006000000Y008000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert!(caps(&image).is_empty(), "no arcs: this is a polygon");
  assert_eq!(
    line_bounds(&image),
    (-1_000_000, -1_000_000, 7_000_000, 9_000_000)
  );
  // A rectangle has two side directions; a hexagon has three. Bounds alone would pass for a
  // rotated rectangle, so this is what tells them apart.
  let directions = line_directions(&image);
  assert!(
    directions >= 3,
    "a swept square is a hexagon, so its sides point three ways, got {directions}"
  );
}

#[test]
fn an_obround_aperture_draw_sweeps_the_stadium_along_the_segment() {
  // S2: a horizontal obround 4 wide by 2 tall swept along (0,0)-(6,0) is the same stadium as a
  // circular aperture of diameter 2 swept from (-1,0) to (7,0): the end discs of the obround
  // extend the reach by half the extra width on each side.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10O,4.0X2.0*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX006000000Y000000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(image.boundaries.len(), 1, "one boundary");
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - -2.0).abs() < 1.0e-6, "min x {bounds:?}");
  assert!((bounds.min.y - -1.0).abs() < 1.0e-6, "min y {bounds:?}");
  assert!((bounds.max.x - 8.0).abs() < 1.0e-6, "max x {bounds:?}");
  assert!((bounds.max.y - 1.0).abs() < 1.0e-6, "max y {bounds:?}");
  let turned: f64 = caps(&image).iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    (turned - std::f64::consts::TAU).abs() < 1.0e-6,
    "the swept stadium has round ends, total turn {turned}"
  );
  assert!(
    image.contains(cam_geom::Point2::new(-1.5, 0.0), TOLERANCE),
    "inside the left end is material"
  );
  assert!(
    !image.contains(cam_geom::Point2::new(-2.2, 0.0), TOLERANCE),
    "beyond the left end is not material"
  );
}

#[test]
fn an_obround_aperture_draw_taller_than_wide_sweeps_vertically_oriented_stadium() {
  // Vertical obround 2 wide by 4 tall swept along (0,0)-(6,0): bounds extend ±2 in y and ±1
  // beyond the segment ends in x (the semicircular ends of the obround, radius 1).
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10O,2.0X4.0*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX006000000Y000000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - -1.0).abs() < 1.0e-6, "min x {bounds:?}");
  assert!((bounds.min.y - -2.0).abs() < 1.0e-6, "min y {bounds:?}");
  assert!((bounds.max.x - 7.0).abs() < 1.0e-6, "max x {bounds:?}");
  assert!((bounds.max.y - 2.0).abs() < 1.0e-6, "max y {bounds:?}");
  let turned: f64 = caps(&image).iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    turned > 0.0,
    "the swept vertical obround has curved boundary parts, got {turned}"
  );
}

#[test]
fn an_obround_aperture_draw_with_equal_sizes_is_a_capsule() {
  // Equal width and height: the obround is a circle, so the stroke is the same capsule as C.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10O,2.0X2.0*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX010000000Y000000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    line_ends(&image),
    vec![
      (0, -1_000_000),
      (0, 1_000_000),
      (10_000_000, -1_000_000),
      (10_000_000, 1_000_000),
    ],
    "equal O is a circular capsule stroke"
  );
  let turned: f64 = caps(&image).iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    (turned - std::f64::consts::TAU).abs() < 1.0e-6,
    "round caps, got {turned}"
  );
}

#[test]
fn a_move_inside_a_region_starts_another_contour() {
  // S7: a D02 between G36 and G37 closes the contour drawn so far and starts another one of the
  // same region. Two separate squares are two boundaries, and both are dark.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\n%LPD*%\nD10*\nG36*\n\
     X000000000Y000000000D02*\n\
     X010000000Y000000000D01*\nX010000000Y010000000D01*\n\
     X000000000Y010000000D01*\nX000000000Y000000000D01*\n\
     X020000000Y000000000D02*\n\
     X030000000Y000000000D01*\nX030000000Y010000000D01*\n\
     X020000000Y010000000D01*\nX020000000Y000000000D01*\n\
     G37*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    image.boundaries.len(),
    2,
    "the move closed one square and opened the next"
  );
}

#[test]
fn a_contour_with_fewer_than_three_segments_takes_its_region_with_it() {
  // A move one segment into a contour cannot close a shape. E1.7: it is not approximated and not
  // handed to the kernel to fail in its own words — the region is skipped whole and reported, and
  // the rest of the layer stands.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\n%LPD*%\nD10*\nG36*\n\
     X000000000Y000000000D02*\nX010000000Y000000000D01*\n\
     X000000000Y010000000D02*\nG37*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let (image, skipped) = gerber
    .image_reporting(TOLERANCE)
    .expect("one unusable region does not refuse the file");
  assert!(
    image.boundaries.is_empty(),
    "the region contributes nothing: {:?}",
    image.boundaries
  );
  assert_eq!(skipped.len(), 1, "{skipped:?}");
  assert_eq!(skipped[0].construct, "a region");
  assert!(
    skipped[0].reason.contains("fewer than three"),
    "the skip says why: {}",
    skipped[0].reason
  );
}

#[test]
fn a_macro_parameter_expression_is_evaluated_with_the_apertures_modifiers() {
  // E3b: the dialect writes `$1+$1` for a width of twice the first modifier, and mixes x and X
  // with the usual arithmetic signs. Multiplication binds tighter than addition.
  assert_eq!(
    cam_gerber::evaluate_parameter("$1+$1", &[2.5]).expect("evaluates"),
    5.0
  );
  assert_eq!(
    cam_gerber::evaluate_parameter("$1x$2/2", &[3.0, 4.0]).expect("evaluates"),
    6.0
  );
  assert_eq!(
    cam_gerber::evaluate_parameter("-$1+1", &[0.25]).expect("evaluates"),
    0.75
  );
  assert_eq!(
    cam_gerber::evaluate_parameter("2X3-1", &[]).expect("evaluates"),
    5.0
  );
}

#[test]
fn a_parameter_the_aperture_does_not_supply_is_refused_by_name() {
  let error = cam_gerber::evaluate_parameter("$3+1", &[2.0, 4.0])
    .expect_err("the aperture supplies two modifiers");
  let text = format!("{error}");
  assert!(
    text.contains("$3") && text.contains('2'),
    "the refusal names the parameter and what was supplied: {text}"
  );
}

#[test]
fn a_parameter_expression_outside_the_grammar_is_refused() {
  // Parentheses are not part of what this reader evaluates, and guessing would silently change
  // the aperture's size, so the refusal names the character.
  let error = cam_gerber::evaluate_parameter("(1+2)", &[]).expect_err("parentheses are refused");
  let text = format!("{error}");
  assert!(
    text.contains('('),
    "the refusal names what it could not read: {text}"
  );

  let error =
    cam_gerber::evaluate_parameter("$1+", &[1.0]).expect_err("a trailing sign is refused");
  assert!(
    format!("{error}").contains("operator"),
    "the refusal says what is missing: {error}"
  );
}

fn macro_shape(source: &str, modifiers: &[f64]) -> cam_geom::region::Region {
  let file = parse(source).expect("fixture parses");
  let definition = file.macros.first().expect("one macro is defined");
  cam_gerber::macro_region(definition, modifiers, TOLERANCE, 0, &mut 0).expect("the macro builds")
}

#[test]
fn a_macro_primitive_one_is_a_circle() {
  // E3b/T9: `1,exposure,diameter,cx,cy` is a circle, and it stays arcs rather than a polygon.
  let region = macro_shape(
    "%FSLAX36Y36*%\n%MOMM*%\n%AMDisc*\n1,1,2.0,0,0*%\nM02*\n",
    &[],
  );
  assert_eq!(region.boundaries.len(), 1);
  let caps = caps(&region);
  assert!(!caps.is_empty(), "a circle is arcs");
  assert!(
    caps.iter().all(|cap| (cap.radius() - 1.0).abs() < 1.0e-6),
    "diameter 2 is radius 1"
  );
  let turned: f64 = caps.iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    (turned - std::f64::consts::TAU).abs() < 1.0e-6,
    "a full turn, got {turned}"
  );
}

#[test]
fn an_unexposed_macro_primitive_takes_material_away() {
  // The second primitive's exposure field is 0, which means clear: a hole in the disc.
  let region = macro_shape(
    "%FSLAX36Y36*%\n%MOMM*%\n%AMRing*\n1,1,10.0,0,0*\n1,0,4.0,0,0*%\nM02*\n",
    &[],
  );
  assert_eq!(
    region.boundaries.len(),
    2,
    "the outer disc plus the cleared hole"
  );
}

#[test]
fn a_macro_primitive_reads_the_apertures_modifiers() {
  // `$1` is the first modifier and `$1+$1` is twice it: a vector line of width 2 from (0,0) to
  // (4,0), which is the same capsule a circular draw makes.
  let region = macro_shape(
    "%FSLAX36Y36*%\n%MOMM*%\n%AMTrack*\n20,1,$1,0,0,$1+$1,0*%\nM02*\n",
    &[2.0],
  );
  // The body's straight sides span the segment at the half width; the round ends beyond x=0 and
  // x=4 are arcs, so they are pinned by the turn rather than by the line bounds.
  assert_eq!(
    line_bounds(&region),
    (0, -1_000_000, 4_000_000, 1_000_000),
    "width 2 swept from 0 to 4"
  );
  let turned: f64 = caps(&region).iter().map(|cap| cap.sweep().abs()).sum();
  assert!(
    (turned - std::f64::consts::TAU).abs() < 1.0e-6,
    "the ends are round: {turned}"
  );
}

#[test]
fn a_rotated_macro_primitive_is_turned_about_the_macro_origin() {
  // G-IMP-03 (task 141 T2, S6). A primitive's rotation is a turn about the macro origin, not a reason
  // to refuse: drawing it unrotated would put the pad in the wrong place, so the reader used to skip
  // the flash instead. A 4 × 2 rectangle centred at (2, 0) turned by 90° is centred at (0, 2) and
  // stands on its short side.
  let file = parse("%FSLAX36Y36*%\n%MOMM*%\n%AMTurned*\n21,1,4.0,2.0,2.0,0,90*%\nM02*\n")
    .expect("parses");
  let region = cam_gerber::macro_region(
    file.macros.first().expect("one macro"),
    &[],
    TOLERANCE,
    0,
    &mut 0,
  )
  .expect("a rotated primitive builds");
  let bounds = region
    .boundaries
    .iter()
    .fold(cam_geom::Bounds::empty(), |bounds, boundary| {
      bounds.union(boundary.bounds())
    });
  for (got, want, what) in [
    (bounds.min.x, -1.0, "min x"),
    (bounds.min.y, 0.0, "min y"),
    (bounds.max.x, 1.0, "max x"),
    (bounds.max.y, 4.0, "max y"),
  ] {
    assert!((got - want).abs() < 1.0e-9, "the turned {what} is {got}, not {want}");
  }
}

#[test]
fn a_rotated_circle_primitive_is_read_and_does_not_move() {
  // Primitive 1's rotation has no effect — the format says so, because a disc is the same disc
  // whichever way it is turned — so the macro reads instead of being refused, and the centre stays
  // where the primitive declares it. A circle centred at (2, 0) stays at (2, 0) under a 90° turn.
  let file = parse("%FSLAX36Y36*%\n%MOMM*%\n%AMDisc*\n1,1,2.0,2.0,0,90*%\nM02*\n").expect("parses");
  let region = cam_gerber::macro_region(
    file.macros.first().expect("one macro"),
    &[],
    TOLERANCE,
    0,
    &mut 0,
  )
  .expect("the circle reads");
  let caps = caps(&region);
  assert!(!caps.is_empty(), "a circle is arcs");
  assert!(
    caps
      .iter()
      .all(|cap| (cap.center().x - 2.0).abs() < 1.0e-9 && cap.center().y.abs() < 1.0e-9),
    "the disc stays where it was declared: {:?}",
    caps.iter().map(|cap| cap.center()).collect::<Vec<_>>()
  );
}

#[test]
fn a_rotated_outline_primitive_turns_every_vertex() {
  // Primitive 4 carries its rotation after the coordinate pairs, and a writer may repeat the first
  // pair at the end — KiCad does, in the corpus. A 180° turn maps the triangle (0,0), (2,0), (0,1) to
  // (0,0), (-2,0), (0,-1), so the box negates and the area does not move.
  let file = parse("%FSLAX36Y36*%\n%MOMM*%\n%AMFlip*\n4,1,3,0,0,2,0,0,1,0,0,180*%\nM02*\n")
    .expect("parses");
  let definition = file.macros.first().expect("one macro");
  let turned = cam_gerber::macro_region(definition, &[], TOLERANCE, 0, &mut 0)
    .expect("a rotated outline builds");
  let bounds = turned
    .boundaries
    .iter()
    .fold(cam_geom::Bounds::empty(), |bounds, boundary| {
      bounds.union(boundary.bounds())
    });
  for (got, want, what) in [
    (bounds.min.x, -2.0, "min x"),
    (bounds.min.y, -1.0, "min y"),
    (bounds.max.x, 0.0, "max x"),
    (bounds.max.y, 0.0, "max y"),
  ] {
    assert!((got - want).abs() < 1.0e-9, "the {what} is {got}, not {want}");
  }
  let area: f64 = turned
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .sum();
  assert!(
    (area - 1.0).abs() < 1.0e-9,
    "a turn keeps the triangle's 1 mm²: {area}"
  );
}

#[test]
fn the_corpus_rotated_macros_build_instead_of_being_skipped() {
  // G-IMP-03 (S6) names two boards. `kicad-4l-pours/top` flashes `FreePoly0` with a 180° rotation
  // (`%ADD12FreePoly0,180.000000*%`) and its macro is written across two physical lines: until this
  // change the wrapped statement was truncated and the rotation was refused, so the composition
  // reported the flash as `skipped` and the pad vanished while the file still imported.
  // `kicad-large-pours/bottom` flashes the same macro unturned (`%ADD39FreePoly0,0.000000*%`), so its
  // reader half was already complete; it stays here as the proof that reading the statements instead
  // of the lines did not change it.
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/corpus");
  let area = |region: &cam_geom::region::Region| -> f64 {
    region
      .boundaries
      .iter()
      .map(|boundary| boundary.signed_area().abs())
      .sum()
  };
  let bounds = |region: &cam_geom::region::Region| -> cam_geom::Bounds {
    region
      .boundaries
      .iter()
      .fold(cam_geom::Bounds::empty(), |bounds, boundary| {
        bounds.union(boundary.bounds())
      })
  };

  let (slug, file) = ("kicad-4l-pours", "top.gbr");
  let path = root.join(slug).join(file);
  let text = std::fs::read_to_string(&path)
    .unwrap_or_else(|error| panic!("{}: cannot read: {error}", path.display()));
  let gerber = parse(&text).unwrap_or_else(|error| panic!("{slug}/{file}: {error}"));
  // Both macros of this board are wrapped and turned: `%ADD12FreePoly0,180.000000*%` and
  // `%ADD13FreePoly1,180.000000*%`.
  for name in ["FreePoly0", "FreePoly1"] {
    let aperture = gerber
      .apertures
      .iter()
      .find(|aperture| aperture.template == name)
      .unwrap_or_else(|| panic!("{slug}/{file} flashes {name}"));
    assert_eq!(
      aperture.parameters,
      vec![180.0],
      "{slug}/{file}: {name} is flashed with a half turn"
    );
    let definition = gerber
      .macros
      .iter()
      .find(|definition| definition.name == name)
      .unwrap_or_else(|| panic!("{name} is defined"));
    assert_eq!(
      definition.primitives.len(),
      1,
      "{slug}/{file}: the wrapped {name} is one primitive, not a truncated one: {:?}",
      definition.primitives
    );
    assert_eq!(
      definition.primitives[0].parameters.len(),
      50,
      "{slug}/{file}: {name} declares 23 vertices, the repeated first pair, the rotation and the count"
    );
    let turned = cam_gerber::macro_region(definition, &aperture.parameters, TOLERANCE, 0, &mut 0)
      .unwrap_or_else(|error| panic!("{slug}/{file}: the rotated {name} does not build: {error}"));
    let plain = cam_gerber::macro_region(definition, &[0.0], TOLERANCE, 0, &mut 0)
      .expect("the same macro built unturned");
    assert_eq!(
      turned.boundaries.len(),
      1,
      "{slug}/{file}: {name} is one outline: {:?}",
      turned.boundaries
    );
    // A half turn about the origin negates the shape, so the turned box is the negated plain box and
    // the area is the same. That is what says the vertices moved and not just the boundary.
    for (got, want, what) in [
      (bounds(&turned).min.x, -bounds(&plain).max.x, "min x"),
      (bounds(&turned).min.y, -bounds(&plain).max.y, "min y"),
      (bounds(&turned).max.x, -bounds(&plain).min.x, "max x"),
      (bounds(&turned).max.y, -bounds(&plain).min.y, "max y"),
    ] {
      assert!(
        (got - want).abs() < 1.0e-9,
        "{slug}/{file}: the turned {what} of {name} is {got}, not {want}"
      );
    }
    assert!(
      (area(&turned) - area(&plain)).abs() < 1.0e-9 * area(&plain),
      "{slug}/{file}: a turn does not change {name}'s area"
    );
  }

  let (slug, file) = ("kicad-large-pours", "bottom.gbr");
  let path = root.join(slug).join(file);
  let text = std::fs::read_to_string(&path)
    .unwrap_or_else(|error| panic!("{}: cannot read: {error}", path.display()));
  let gerber = parse(&text).unwrap_or_else(|error| panic!("{slug}/{file}: {error}"));
  let aperture = gerber
    .apertures
    .iter()
    .find(|aperture| aperture.template == "FreePoly0")
    .unwrap_or_else(|| panic!("{slug}/{file} flashes FreePoly0"));
  assert_eq!(
    aperture.parameters,
    vec![0.0],
    "{slug}/{file}: this one does not turn the macro"
  );
  let definition = gerber
    .macros
    .iter()
    .find(|definition| definition.name == "FreePoly0")
    .expect("the macro is defined");
  let region = cam_gerber::macro_region(definition, &aperture.parameters, TOLERANCE, 0, &mut 0)
    .unwrap_or_else(|error| panic!("{slug}/{file}: the macro does not build: {error}"));
  assert_eq!(
    region.boundaries.len(),
    1,
    "{slug}/{file}: one outline: {:?}",
    region.boundaries
  );
  // The hexagon the file writes: (1, 0), (0.5, -0.75), (-0.5, -0.75), (-0.5, 0.75), (0.5, 0.75) and
  // the repeated first pair, which is 1.875 mm².
  assert!(
    (area(&region) - 1.875).abs() < 1.0e-9,
    "{slug}/{file}: the pad is 1.875 mm², got {}",
    area(&region)
  );
}

#[test]
fn a_macro_primitive_this_reader_does_not_build_is_refused_by_number() {
  // Primitive 5 is a regular polygon in Gerber. Refusing it by number beats drawing something else
  // and calling it a pad.
  let file = parse("%FSLAX36Y36*%\n%MOMM*%\n%AMGon*\n5,1,4,10.0,0,0*%\nM02*\n").expect("parses");
  let error = cam_gerber::macro_region(
    file.macros.first().expect("one macro"),
    &[],
    TOLERANCE,
    0,
    &mut 0,
  )
  .expect_err("primitive 5 is not built");
  let text = format!("{error}");
  assert!(
    text.contains("primitive 5"),
    "the refusal names the primitive: {text}"
  );
}

#[test]
fn a_flash_of_a_macro_aperture_is_placed_at_the_flash_point() {
  // E3b/T10: the macro's coordinates are relative to its own origin, so a flash has to move them.
  // The disc's arcs are centred on the flash point only if the translation happened.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%AMPad*\n1,1,2.0,0,0*%\n%ADD10Pad*%\nD10*\n\
     X005000000Y005000000D03*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  let caps = caps(&image);
  assert!(!caps.is_empty(), "the macro is a circle of arcs");
  assert!(
    caps
      .iter()
      .all(|cap| (cap.center().x - 5.0).abs() < 1.0e-6 && (cap.center().y - 5.0).abs() < 1.0e-6),
    "the pad sits where the flash put it: {:?}",
    caps.iter().map(|cap| cap.center()).collect::<Vec<_>>()
  );
  assert!(
    caps.iter().all(|cap| (cap.radius() - 1.0).abs() < 1.0e-6),
    "diameter 2 is radius 1"
  );
}

#[test]
fn a_macro_aperture_draw_with_curved_edges_is_skipped_naming_the_macro() {
  // A macro whose shape has arcs (a circle here) cannot be swept without flattening. E1.7: the
  // stroke is skipped and reported by the macro's name rather than approximated, and the file still
  // imports.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%AMPad*\n1,1,2.0,0,0*%\n%ADD10Pad*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX010000000Y000000000D01*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let (image, skipped) = gerber
    .image_reporting(TOLERANCE)
    .expect("one unsweepable stroke does not refuse the file");
  assert!(
    image.boundaries.is_empty(),
    "the stroke contributes nothing: {:?}",
    image.boundaries
  );
  assert_eq!(skipped.len(), 1, "{skipped:?}");
  assert_eq!(skipped[0].construct, "a draw with aperture 10");
  assert!(
    skipped[0].reason.contains("Pad") && skipped[0].reason.contains("curved"),
    "the skip names the macro and why it cannot be swept: {}",
    skipped[0].reason
  );
}

#[test]
fn a_macro_aperture_draw_with_linear_outline_is_swept_along_the_segment() {
  // S3/S4: a macro aperture whose shape is a polygon (all straight edges) can be swept. A 2x2
  // square macro drawn from (0,0) to (10,0) covers the same 12x2 area as a rectangular stroke.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%AMSquare*\n21,1,2.0,2.0,0,0,0*%\n%ADD10Square*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX010000000Y000000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(image.boundaries.len(), 1, "one swept boundary");
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - -1.0).abs() < 1.0e-6, "min x {bounds:?}");
  assert!((bounds.min.y - -1.0).abs() < 1.0e-6, "min y {bounds:?}");
  assert!((bounds.max.x - 11.0).abs() < 1.0e-6, "max x {bounds:?}");
  assert!((bounds.max.y - 1.0).abs() < 1.0e-6, "max y {bounds:?}");
  assert!(
    caps(&image).is_empty(),
    "a polygonal macro sweep has no arcs: {:?}",
    image.boundaries[0].segments()
  );
  assert!(
    image.contains(cam_geom::Point2::new(5.0, 0.0), TOLERANCE),
    "inside the swept area is material"
  );
  assert!(
    !image.contains(cam_geom::Point2::new(5.0, 1.5), TOLERANCE),
    "outside the swept area is not material"
  );
}

#[test]
fn a_macro_aperture_draw_with_polygon_outline_matches_corpus_shape() {
  // A primitive-4 polygon macro (like FreePoly1 in the corpus) is swept as its Minkowski sum with
  // the segment. A simple triangle swept along X produces the expected extent.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%AMTri*\n4,1,3,-1,-1,1,-1,0,1,0*%\n%ADD10Tri*%\nD10*\n\
     X000000000Y000000000D02*\nG01*\nX010000000Y000000000D01*\nM02*\n",
  )
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  let bounds = image.boundaries[0].bounds();
  assert!((bounds.min.x - -1.0).abs() < 1.0e-6, "min x {bounds:?}");
  assert!((bounds.min.y - -1.0).abs() < 1.0e-6, "min y {bounds:?}");
  assert!((bounds.max.x - 11.0).abs() < 1.0e-6, "max x {bounds:?}");
  assert!((bounds.max.y - 1.0).abs() < 1.0e-6, "max y {bounds:?}");
  assert!(
    image.contains(cam_geom::Point2::new(5.0, 0.0), TOLERANCE),
    "centre of sweep is material"
  );
  assert!(
    !image.contains(cam_geom::Point2::new(5.0, 1.2), TOLERANCE),
    "above the swept triangle is not material"
  );
}

#[test]
fn a_pour_layer_with_several_clears_measures_its_material_area() {
  // E1.5's criterion asks for area **and** polygon count in a layer with clears. The corpus carries
  // no such layer (0 of 54 artefacts), so the measurable artefact is this fixture: one dark pour,
  // two clear keepouts and one clear flash, with the expected numbers exact rather than sampled.
  let gerber = parse(include_str!(
    "../../../../fixtures/gerber/pour-with-clears.gbr"
  ))
  .expect("fixture parses");
  let image = gerber.image(TOLERANCE).expect("image builds");
  assert_eq!(
    image.boundaries.len(),
    4,
    "the pour plus three holes: {:?}",
    image.boundaries
  );
  // Material is the largest ring minus every other one: 200 - 60 - 4 - pi.
  let areas: Vec<f64> = image
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area().abs())
    .collect();
  let largest = areas.iter().cloned().fold(f64::MIN, f64::max);
  let total: f64 = areas.iter().sum();
  let material = 2.0 * largest - total;
  let expected = 136.0 - std::f64::consts::PI;
  assert!(
    (material - expected).abs() < 1.0e-6,
    "material area {material} != {expected}"
  );
  // The clear flash removed material: its centre is outside the image.
  assert!(
    !image.contains(cam_geom::Point2::new(2.0, 8.0), TOLERANCE),
    "the clear flash is a hole in the pour"
  );
}

// E1.7 (task 060, S7a): a construct whose own shape cannot be built is skipped and reported with
// where it was, and the rest of the layer still becomes geometry.

#[test]
fn a_region_with_an_arc_whose_centre_cannot_be_derived_is_skipped_whole_and_reported() {
  // The second region's arc has an offset of zero, so no centre and no radius can be derived. The
  // arc is one edge of that region's polygon, so the region goes in whole rather than closing the
  // gap: the first region is untouched, and the report says which command broke the second.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n%LPD*%\n\
     X000000000Y000000000D02*\nG36*\n\
     X010000000Y000000000D01*\nX010000000Y010000000D01*\n\
     X000000000Y010000000D01*\nX000000000Y000000000D01*\nG37*\n\
     X030000000Y000000000D02*\nG36*\nG03*\n\
     X040000000Y010000000I000000000J000000000D01*\n\
     G01*\nX040000000Y000000000D01*\nX030000000Y000000000D01*\nG37*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let arc_index = gerber
    .commands
    .iter()
    .position(|command| matches!(command, Command::Arc { .. }))
    .expect("the fixture has an arc");

  let (image, skipped) = gerber
    .image_reporting(TOLERANCE)
    .expect("the file is not refused: one broken region does not lose the layer");

  assert_eq!(
    image.boundaries.len(),
    1,
    "only the valid region is geometry: {:?}",
    image.boundaries
  );
  let bounds = image.boundaries[0].bounds();
  assert!(
    (bounds.max.x - 10.0).abs() < 1.0e-9 && (bounds.max.y - 10.0).abs() < 1.0e-9,
    "the surviving region is the 10x10 square: {bounds:?}"
  );

  assert_eq!(
    skipped.len(),
    1,
    "exactly one construct is skipped: {skipped:?}"
  );
  let skip = &skipped[0];
  assert_eq!(skip.construct, "a region", "{}", skip.construct);
  assert_eq!(
    skip.location,
    format!("command {arc_index}"),
    "{}",
    skip.location
  );
  assert!(
    skip.reason.contains("centre cannot be derived"),
    "the reason names what failed: {}",
    skip.reason
  );
}

#[test]
fn an_arc_stroke_outside_a_region_contributes_geometry_and_the_rest_of_the_layer_imports() {
  // An arc outside a region is a stroked arc: the round aperture dragged along it is material, the
  // same way a straight stroke is. The two flashes still land where the file says and nothing is
  // skipped, so nothing in this layer is left unmeasured.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
     X000000000Y000000000D03*\nX010000000Y000000000D02*\nG75*\nG03*\n\
     X000000000Y010000000I-010000000J000000000D01*\n\
     X030000000Y000000000D03*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");

  let (image, skipped) = gerber.image_reporting(TOLERANCE).expect("image builds");

  assert!(
    skipped.is_empty(),
    "the arc stroke builds, so nothing is skipped: {skipped:?}"
  );
  assert_eq!(
    image.boundaries.len(),
    3,
    "both flashes and the arc's stroke are geometry: {:?}",
    image.boundaries
  );
  assert!(
    image.contains(cam_geom::Point2::new(30.0, 0.0), TOLERANCE),
    "the flash after the arc is still placed where the file says"
  );
  assert!(
    image.contains(cam_geom::Point2::new(0.0, 0.0), TOLERANCE),
    "the flash before the arc is still placed where the file says"
  );
  assert!(
    image.contains(cam_geom::Point2::new(7.0, 7.0), TOLERANCE),
    "the quarter turn is material along its whole sweep"
  );
}

#[test]
fn the_arc_stroke_the_reader_builds_matches_the_analytic_tube() {
  // Only the arc: a quarter turn of radius 10 from (10, 0) to (0, 10) around the origin, dragged by
  // a 1mm aperture. The swept set is every point within 0.5mm of the arc, so its area is the quarter
  // annulus between radii 9.5 and 10.5 plus the two semicircular caps, which is
  // 0.5 * (10.5^2 - 9.5^2) * pi/2 + pi * 0.5^2. Its caps reach exactly 0.5mm past each end, so the
  // bounds are (-0.5, -0.5) to (10.5, 10.5).
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
     X010000000Y000000000D02*\nG75*\nG03*\n\
     X000000000Y010000000I-010000000J000000000D01*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let (image, skipped) = gerber.image_reporting(TOLERANCE).expect("image builds");

  assert!(skipped.is_empty(), "nothing is skipped: {skipped:?}");
  assert_eq!(
    image.boundaries.len(),
    1,
    "the stroke is the whole image: {:?}",
    image.boundaries
  );
  let boundary = &image.boundaries[0];
  let expected = std::f64::consts::FRAC_PI_2 / 2.0 * (10.5f64.powi(2) - 9.5f64.powi(2))
    + std::f64::consts::PI * 0.5f64.powi(2);
  let area = boundary.signed_area().abs();
  assert!(
    (area - expected).abs() < 1.0e-9,
    "area {area} is the exact tube {expected}, not a chord approximation"
  );
  let bounds = boundary.bounds();
  assert!(
    (bounds.min.x + 0.5).abs() < 1.0e-9
      && (bounds.min.y + 0.5).abs() < 1.0e-9
      && (bounds.max.x - 10.5).abs() < 1.0e-9
      && (bounds.max.y - 10.5).abs() < 1.0e-9,
    "the caps reach the aperture's radius past each end: {bounds:?}"
  );
}

#[test]
fn an_arc_stroke_with_a_non_round_aperture_is_skipped_by_name_and_the_rest_imports() {
  // The dialect only ever strokes an arc with a round aperture. A rectangle dragged along a curve is
  // a different shape, so it is refused by name rather than swept as something it is not; the flash
  // after it still lands.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,1.0X1.0*%\n%ADD11C,1.0*%\nD10*\n\
     X010000000Y000000000D02*\nG75*\nG03*\n\
     X000000000Y010000000I-010000000J000000000D01*\n\
     D11*\nX030000000Y000000000D03*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let arc_index = gerber
    .commands
    .iter()
    .position(|command| matches!(command, Command::Arc { .. }))
    .expect("the fixture has an arc");

  let (image, skipped) = gerber.image_reporting(TOLERANCE).expect("image builds");

  assert_eq!(
    image.boundaries.len(),
    1,
    "the refused arc contributes no geometry; only the flash does: {:?}",
    image.boundaries
  );
  assert!(
    image.contains(cam_geom::Point2::new(30.0, 0.0), TOLERANCE),
    "the flash after the arc is still placed where the file says"
  );
  assert_eq!(skipped.len(), 1, "one arc is skipped: {skipped:?}");
  assert_eq!(skipped[0].construct, "an arc");
  assert_eq!(skipped[0].location, format!("command {arc_index}"));
  assert!(
    skipped[0].reason.contains("template R"),
    "the reason names the aperture's template: {}",
    skipped[0].reason
  );
  assert!(
    skipped[0].reason.contains("round aperture"),
    "the reason says an arc stroke is only built for a round aperture: {}",
    skipped[0].reason
  );
}

#[test]
fn an_arc_stroke_wider_than_half_a_turn_is_skipped_with_arc_strokes_own_reason() {
  // A three-quarter turn: the offset boundaries would cross each other, so there is no exact form to
  // build and `arc_stroke` refuses it. The reader reports that refusal as it is, unwrapped, so an
  // operator reads the same words the builder says; the two flashes still land.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
     X000000000Y000000000D03*\nX000000000Y000000000D02*\nG75*\nG03*\n\
     X010000000Y010000000I010000000J000000000D01*\n\
     X030000000Y000000000D03*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let arc_index = gerber
    .commands
    .iter()
    .position(|command| matches!(command, Command::Arc { .. }))
    .expect("the fixture has an arc");

  let (image, skipped) = gerber.image_reporting(TOLERANCE).expect("image builds");

  assert_eq!(
    image.boundaries.len(),
    2,
    "the refused arc contributes no geometry; both flashes do: {:?}",
    image.boundaries
  );
  assert!(
    image.contains(cam_geom::Point2::new(30.0, 0.0), TOLERANCE),
    "the flash after the arc is still placed where the file says"
  );
  assert_eq!(skipped.len(), 1, "one arc is skipped: {skipped:?}");
  assert_eq!(skipped[0].construct, "an arc");
  assert_eq!(skipped[0].location, format!("command {arc_index}"));

  // The same arc, built the same way, says exactly what the reader reports.
  let arc = Arc::new(
    Point2::new(10.0, 0.0),
    10.0,
    std::f64::consts::PI,
    1.5 * std::f64::consts::PI,
  )
  .expect("a three-quarter turn of radius 10 is an arc");
  let own = cam_gerber::arc_stroke(arc, 1.0, arc_index).expect_err("the sweep is refused");
  let GerberError::Unsupported { what, .. } = own else {
    panic!("the refusal is unsupported, not invalid: {own}");
  };
  assert!(
    what.contains("wider than half a turn"),
    "the reason names the reason: {what}"
  );
  assert_eq!(
    skipped[0].reason, what,
    "the reader passes arc_stroke's own refusal through unwrapped"
  );
}

#[test]
fn a_flash_of_an_aperture_without_a_shape_is_skipped_and_reported() {
  // Template C with no diameter describes no shape. The flash cannot be built, so it is skipped and
  // named with the aperture code; the flash that follows still lands.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C*%\n%ADD11C,1.0*%\n\
     D10*\nX000000000Y000000000D03*\n\
     D11*\nX010000000Y000000000D03*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let (image, skipped) = gerber.image_reporting(TOLERANCE).expect("image builds");

  assert_eq!(
    image.boundaries.len(),
    1,
    "the valid flash is geometry: {:?}",
    image.boundaries
  );
  assert_eq!(skipped.len(), 1, "one flash is skipped: {skipped:?}");
  assert_eq!(skipped[0].construct, "a flash of aperture 10");
  assert!(
    skipped[0].reason.contains("without a diameter"),
    "the reason names what was missing: {}",
    skipped[0].reason
  );
}

#[test]
fn a_fully_valid_layer_reports_nothing_and_image_matches_the_reporting_pass() {
  // S7b: the happy case changes nothing. `image` is the pass every existing caller uses, so it must
  // return exactly the geometry of `image_reporting` for a file that skips nothing.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
     X000000000Y000000000D02*\nG36*\n\
     X010000000Y000000000D01*\nX010000000Y010000000D01*\n\
     X000000000Y010000000D01*\nX000000000Y000000000D01*\nG37*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let plain = gerber.image(TOLERANCE).expect("image builds");
  let (reported, skipped) = gerber.image_reporting(TOLERANCE).expect("image builds");

  assert!(
    skipped.is_empty(),
    "a valid layer skips nothing: {skipped:?}"
  );
  assert_eq!(
    plain.boundaries, reported.boundaries,
    "the reporting pass returns the same polygons"
  );
}

#[test]
fn a_zero_length_line_inside_an_already_broken_region_is_ignored() {
  // A contour with fewer than three segments cannot close, so the whole region is reported and
  // skipped. A zero-length line inside it adds no shape and takes none away: it must not turn that
  // one skip into a refusal of the entire file.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\n%LPD*%\nD10*\nG36*\n\
     X000000000Y000000000D02*\nX010000000Y000000000D01*\n\
     X010000000Y010000000D02*\nX010000000Y010000000D01*\nG37*\n\
     X040000000Y000000000D03*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let (image, skipped) = gerber
    .image_reporting(TOLERANCE)
    .expect("a degenerate segment inside a broken region does not refuse the file");

  assert_eq!(skipped.len(), 1, "only the region is skipped: {skipped:?}");
  assert_eq!(skipped[0].construct, "a region");
  assert!(
    skipped[0].reason.contains("fewer than three"),
    "the skip says why: {}",
    skipped[0].reason
  );
  assert_eq!(
    image.boundaries.len(),
    1,
    "the flash after the region still lands: {:?}",
    image.boundaries
  );
  assert!(
    image.contains(Point2::new(40.0, 0.0), TOLERANCE),
    "the flash is placed where the file says"
  );
}

#[test]
fn a_zero_length_line_in_a_healthy_region_is_still_refused() {
  // Preserved: a region that has not broken yet still refuses a degenerate segment, because a
  // contour that never closes is not silently repaired.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\n%LPD*%\nD10*\nG36*\n\
     X000000000Y000000000D02*\nX010000000Y000000000D01*\nX010000000Y000000000D01*\n\
     G37*\nM02*\n";
  let gerber = parse(file).expect("fixture parses");
  let error = gerber
    .image_reporting(TOLERANCE)
    .expect_err("a zero-length line in a region is refused");
  assert!(
    matches!(error, GerberError::Unsupported { .. }),
    "{error:?}"
  );
  assert!(
    error.to_string().contains("zero-length line in a region"),
    "{error}"
  );
}

#[test]
fn refuses_a_d03_flash_inside_a_region_with_no_aperture_selected() {
  // A flash is a stamp of the selected aperture wherever it appears, inside a G36/G37 region or
  // not: a region's own boundary is drawn without one, but a D03 names no shape at all without it.
  // Accepting the flash here would hand the caller a construct that cannot be built.
  let err = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\nG01*\nG36*\n\
     X000000000Y000000000D02*\nX010000000Y000000000D01*\n\
     X010000000Y010000000D01*\nX000000000Y010000000D01*\n\
     X000000000Y000000000D03*\nG37*\nM02*\n",
  )
  .expect_err("a flash with no aperture selected is refused");
  assert!(
    matches!(err, GerberError::NoApertureSelected { line: 10 }),
    "the refusal names the line of the flash: {err:?}"
  );
  assert!(err.to_string().contains("aperture"), "{err}");
}

#[test]
fn a_d03_flash_inside_a_region_with_a_selected_aperture_is_still_accepted() {
  // Preserved: the aperture requirement is the only thing added here. A flash inside a region while
  // an aperture is selected is kept as the flash it says it is.
  let gerber = parse(
    "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\n%LPD*%\nD10*\nG01*\nG36*\n\
     X000000000Y000000000D02*\nX010000000Y000000000D01*\n\
     X010000000Y010000000D01*\nX000000000Y010000000D01*\n\
     X000000000Y000000000D03*\nG37*\nM02*\n",
  )
  .expect("a selected aperture satisfies the flash");
  assert!(
    gerber
      .commands
      .iter()
      .any(|command| matches!(command, Command::Flash { .. })),
    "the flash is in the command stream: {:?}",
    gerber.commands
  );
}

#[test]
fn a_batched_dark_union_that_cannot_be_merged_is_divided_where_it_refuses() {
  // Three dark regions are batched: the first is flushed into the image by the clear polarity, and
  // the last two are unioned together and merged into it in one step. That batched union cannot be
  // merged here while the same two regions applied on their own can, and losing the file over the
  // faster path is not an answer. Task 122 S2 divides the pair where the refusal is instead of
  // abandoning the batch: the same material, the same image, no construct applied into a growing
  // image one at a time.
  let file = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\n%LPD*%\nG01*\n\
     G36*\nX000000000Y000000000D02*\nX010000000Y000000000D01*\n\
     X010000000Y010000000D01*\nX000000000Y010000000D01*\nX000000000Y000000000D01*\nG37*\n\
     %LPC*%\n\
     G36*\nX100000000Y100000000D02*\nX110000000Y100000000D01*\n\
     X110000000Y110000000D01*\nX100000000Y110000000D01*\nX100000000Y100000000D01*\nG37*\n\
     %LPD*%\n\
     G36*\nX000000001Y000000000D02*\nX010000000Y000000000D01*\n\
     X010000000Y010000000D01*\nX000000001Y010000000D01*\nX000000001Y000000000D01*\nG37*\n\
     G36*\nX005000000Y009999000D02*\nX006000000Y009999000D01*\n\
     X006000000Y010001000D01*\nX005000000Y010001000D01*\nX005000000Y009999000D01*\nG37*\n\
     M02*\n";
  let gerber = parse(file).expect("fixture parses");
  let image = gerber
    .image(TOLERANCE)
    .expect("the batch is divided at the refusal and its regions applied");

  assert!(
    image.contains(Point2::new(0.5, 0.5), TOLERANCE),
    "the first square is material: {:?}",
    image.boundaries
  );
  assert!(
    image.contains(Point2::new(5.5, 10.0005), TOLERANCE),
    "the last region's material above the square is there: {:?}",
    image.boundaries
  );
  assert!(
    !image.contains(Point2::new(105.0, 105.0), TOLERANCE),
    "the clear region is a hole, not material"
  );
  let area: f64 = image
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area())
    .sum::<f64>()
    .abs();
  assert!(
    (area - 100.001).abs() < 1.0e-3,
    "material area {area} is the square plus the strip above it"
  );
}

/// A dark square, 10 mm on a side, drawn as one region.
const SQUARE: &str = "G36*\nX000000000Y000000000D02*\nX010000000Y000000000D01*\n\
                      X010000000Y010000000D01*\nX000000000Y010000000D01*\n\
                      X000000000Y000000000D01*\nG37*\n";

/// The head of every fixture here: millimetres, one round aperture, dark polarity, linear.
const HEAD: &str = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100*%\n%LPD*%\nG01*\n";

#[test]
fn a_refusal_in_a_dark_batch_names_the_command_it_came_from() {
  // Two dark regions are batched, and the second one unites with the first into an arrangement the
  // walk cannot chain closed, so both the batched union and the one-at-a-time application refuse.
  // The refusal must name the construct that caused it, not `command 0`.
  //
  // This fixture was a 3 nm x 1 nm rectangle until task 120's last mechanism was fixed: a piece no
  // probe can be placed beside used to refuse the union, and it is a decision now, so the sliver
  // *composes* (see `a_dark_sliver_region_composes_into_the_edge_it_sits_on`, and the geometry is
  // unchanged from the old fixture). The subject of this test is unchanged and still matters — the
  // error has to name the command, which `4463324` added — so only the fixture moved.
  //
  // The fixture that replaced it is a **20 nm wide, 20 mm tall** spike standing on the square's top
  // edge, where the arrangement is one decision away from closing and gets it wrong. Measured, piece
  // by piece:
  //
  // * the 20 nm of the square's top edge that the spike stands on, and the spike's own bottom edge
  //   that lies on it, are both classified **Drop** — material of the square below, material of the
  //   spike above — which is right: an edge shared by two dark regions is not the union's boundary;
  // * the spike's two 20 mm sides are classified **Drop** too, and that is a limit of the probe:
  //   `PROBE_STEP` is relative to the *piece*, so the first try steps `2.0e4 * 1.0e-5` = **200 nm**
  //   out, ten times the spike's own width, and both probes land outside the spike. Every farther try
  //   lands farther outside, so the side reads "nothing on either side" and goes with it.
  //
  // What survives is the square's outline with a 20 nm gap in its top edge plus the spike's 20 nm
  // tip: 6 pieces, 8 vertices, and **four** ends of degree 1 — `(5,10)`, `(5.00002,10)` from the gap
  // and `(5,30)`, `(5.00002,30)` from the tip — which is what the walk refuses. Nothing in that is
  // task 120's mechanism, so this fixture is not a witness of it.
  //
  // It is a fixture and not a guarantee: if that probe step is ever measured against the feature
  // instead of the piece, this stops refusing and the fixture has to move again. What must not move
  // is the assertion below, which is about the *message*, and needs some construct that refuses.
  let file = format!(
    "{HEAD}{SQUARE}\
     G36*\nX005000000Y010000000D02*\nX005000020Y010000000D01*\n\
     X005000020Y030000000D01*\nX005000000Y030000000D01*\nX005000000Y010000000D01*\nG37*\n\
     M02*\n"
  );
  let gerber = parse(&file).expect("fixture parses");
  let last_region_end = gerber
    .commands
    .iter()
    .rposition(|command| matches!(command, Command::RegionEnd))
    .expect("the fixture has a region");

  let error = gerber
    .image(TOLERANCE)
    .expect_err("an arrangement that cannot close is refused");
  let message = error.to_string();
  assert!(
    message.contains("the arrangement revisits a piece")
      || message.contains("the arrangement does not close"),
    "the fixture refuses because the arrangement cannot close: {message}"
  );
  assert!(
    message.contains(&format!("command {last_region_end}")),
    "the refusal names the construct it came from ({last_region_end}): {message}"
  );
  assert!(
    !message.contains("command 0:"),
    "the refusal does not blame the first command: {message}"
  );
}

#[test]
fn an_arc_swept_by_a_circular_aperture_is_the_exact_tube_with_round_caps() {
  // A quarter turn of radius 10 dragged by a 1mm aperture. The swept set is every point within the
  // aperture's radius of the arc: the quarter annulus between radii 9.5 and 10.5 plus the two
  // semicircular caps, so its area is that annulus plus one full aperture disc.
  let arc = Arc::new(
    Point2::new(0.0, 0.0),
    10.0,
    0.0,
    std::f64::consts::FRAC_PI_2,
  )
  .expect("a quarter turn of radius 10 is an arc");
  let region = cam_gerber::arc_stroke(arc, 1.0, 0).expect("the swept arc builds");
  assert_eq!(
    region.boundaries.len(),
    1,
    "the stroke is one closed contour: {:?}",
    region.boundaries
  );
  let boundary = &region.boundaries[0];

  let quarter_annulus = std::f64::consts::FRAC_PI_2 / 2.0 * (10.5f64.powi(2) - 9.5f64.powi(2));
  let caps = std::f64::consts::PI * 0.5f64.powi(2);
  let expected = quarter_annulus + caps;
  let area = boundary.signed_area().abs();
  assert!(
    (area - expected).abs() < 1.0e-9,
    "area {area} is the exact tube {expected}, not a chord approximation"
  );

  let segments = boundary.segments();
  assert_eq!(segments.len(), 4, "four arcs close the tube: {segments:?}");
  let mut radii: Vec<f64> = segments
    .iter()
    .map(|segment| match segment {
      Segment::Arc(arc) => arc.radius(),
      Segment::Line(_) => panic!("a boundary segment is a curve, not a line: {segment:?}"),
    })
    .collect();
  radii.sort_by(|a, b| a.partial_cmp(b).expect("finite radii"));
  assert!(
    [0.5, 0.5, 9.5, 10.5]
      .iter()
      .zip(&radii)
      .all(|(want, got)| (want - got).abs() < 1.0e-9),
    "the boundary is the outer arc, the inner arc and the two round caps: {radii:?}"
  );

  // Each cap is a semicircle around the point the arc ends on, so the shape reaches exactly the
  // aperture's radius past both ends: below (10, 0) and to the left of (0, 10).
  let bounds = boundary.bounds();
  assert!(
    (bounds.min.x + 0.5).abs() < 1.0e-9
      && (bounds.min.y + 0.5).abs() < 1.0e-9
      && (bounds.max.x - 10.5).abs() < 1.0e-9
      && (bounds.max.y - 10.5).abs() < 1.0e-9,
    "the caps reach the aperture's radius past each end: {bounds:?}"
  );
  assert!(
    region.contains(Point2::new(10.0, -0.499), TOLERANCE),
    "material reaches the round cap below the arc's start: {:?}",
    region.boundaries
  );
  assert!(
    !region.contains(Point2::new(10.0, -0.51), TOLERANCE),
    "the cap is round, not square: nothing extends past the aperture's radius"
  );
}

#[test]
fn a_clockwise_arc_sweeps_the_same_tube_the_other_way_round() {
  let arc = Arc::new(
    Point2::new(0.0, 0.0),
    10.0,
    0.0,
    -std::f64::consts::FRAC_PI_2,
  )
  .expect("a clockwise quarter turn is an arc");
  let region = cam_gerber::arc_stroke(arc, 1.0, 0).expect("the swept arc builds");
  let boundary = &region.boundaries[0];

  let expected = std::f64::consts::FRAC_PI_2 / 2.0 * (10.5f64.powi(2) - 9.5f64.powi(2))
    + std::f64::consts::PI * 0.5f64.powi(2);
  let area = boundary.signed_area();
  assert!(
    area > 0.0 && (area - expected).abs() < 1.0e-9,
    "area {area} is the same tube {expected}, wound counter-clockwise"
  );

  let caps: Vec<Arc> = boundary
    .segments()
    .iter()
    .filter_map(|segment| segment.as_arc())
    .filter(|arc| (arc.radius() - 0.5).abs() < 1.0e-9)
    .collect();
  assert_eq!(caps.len(), 2, "two round caps: {caps:?}");
  assert!(
    caps
      .iter()
      .any(|cap| close_point(cap.center(), (10.0, 0.0)))
      && caps
        .iter()
        .any(|cap| close_point(cap.center(), (0.0, -10.0))),
    "the caps sit on the arc's own ends: {caps:?}"
  );
}

#[test]
fn an_arc_stroke_of_exactly_half_a_turn_builds() {
  // Half a turn is the widest sweep the corpus carries (substitute-altium silk-top), so it is the
  // supported set's boundary: it must build, not be refused.
  let arc = Arc::new(Point2::new(0.0, 0.0), 0.2, 0.0, std::f64::consts::PI)
    .expect("half a turn of radius 0.2 is an arc");
  let region =
    cam_gerber::arc_stroke(arc, 0.127, 0).expect("a half turn is within the supported set");
  let boundary = &region.boundaries[0];

  let expected = std::f64::consts::PI / 2.0 * (0.2635f64.powi(2) - 0.1365f64.powi(2))
    + std::f64::consts::PI * 0.0635f64.powi(2);
  let area = boundary.signed_area().abs();
  assert!(
    (area - expected).abs() < 1.0e-12,
    "area {area} is the exact half-turn tube {expected}"
  );
  assert_eq!(
    boundary.segments().len(),
    4,
    "the half turn still closes with four arcs: {:?}",
    boundary.segments()
  );
}

#[test]
fn an_arc_stroke_wider_than_half_a_turn_is_refused_by_name() {
  // Four radians is more than a half turn: the offset boundaries would cross each other, so there
  // is no four-arc form to build and the stroke is refused instead of approximated.
  let arc =
    Arc::new(Point2::new(0.0, 0.0), 10.0, 0.0, 4.0).expect("a sweep of four radians is an arc");
  let Err(error) = cam_gerber::arc_stroke(arc, 1.0, 12) else {
    panic!("a sweep wider than half a turn produced geometry");
  };
  let message = error.to_string();
  assert!(
    matches!(error, GerberError::Unsupported { .. }),
    "the stroke is unsupported, not invalid: {message}"
  );
  assert!(
    message.contains("wider than half a turn"),
    "the refusal names the reason: {message}"
  );
  assert!(
    message.contains("command 12"),
    "the refusal names the construct it came from: {message}"
  );
}

#[test]
fn an_arc_stroke_no_wider_than_the_aperture_is_refused_by_name() {
  // The arc's radius equals the aperture's: the inner boundary would collapse onto the centre and
  // the tube folds over itself, so the stroke is refused instead of approximated.
  let arc = Arc::new(Point2::new(0.0, 0.0), 0.5, 0.0, std::f64::consts::FRAC_PI_2)
    .expect("a quarter turn of radius 0.5 is an arc");
  let Err(error) = cam_gerber::arc_stroke(arc, 1.0, 3) else {
    panic!("an arc no wider than the aperture produced geometry");
  };
  let message = error.to_string();
  assert!(
    matches!(error, GerberError::Unsupported { .. }),
    "the stroke is unsupported, not invalid: {message}"
  );
  assert!(
    message.contains("not wider than the aperture"),
    "the refusal names the reason: {message}"
  );
  assert!(
    message.contains("command 3"),
    "the refusal names the construct it came from: {message}"
  );
}

#[test]
fn a_tiny_arc_stroke_is_still_built_from_arcs() {
  // Three micrometres of radius with a two micrometre aperture: three orders of magnitude below
  // the corpus's smallest arc, and still the same four exact arcs.
  let arc = Arc::new(
    Point2::new(0.0, 0.0),
    3.0e-3,
    0.0,
    std::f64::consts::FRAC_PI_2,
  )
  .expect("a tiny quarter turn is an arc");
  let region = cam_gerber::arc_stroke(arc, 2.0e-3, 0).expect("a tiny arc stroke still builds");
  let boundary = &region.boundaries[0];

  let expected = std::f64::consts::FRAC_PI_2 / 2.0 * (4.0e-3f64.powi(2) - 2.0e-3f64.powi(2))
    + std::f64::consts::PI * 1.0e-3f64.powi(2);
  let area = boundary.signed_area().abs();
  assert!(
    (area - expected).abs() < 1.0e-14,
    "area {area} is the exact tube {expected}"
  );
  let segments = boundary.segments();
  assert_eq!(
    segments.len(),
    4,
    "four arcs close the tiny tube: {segments:?}"
  );
  assert!(
    segments.iter().all(|segment| segment.as_arc().is_some()),
    "every boundary segment is an arc: {segments:?}"
  );
}

#[test]
fn a_dark_sliver_region_composes_into_the_edge_it_sits_on() {
  // The old fixture of the test above: a 3 nm x 1 nm dark rectangle sitting on the square's top edge
  // (its top edge *is* the square's top edge; its bottom edge is 1 nm below it). It used to be
  // refused as `the arrangement is finer than the tolerance can resolve`, and task 120's last
  // mechanism is why: every piece it contributes is a nanometre or less, no probe can be placed
  // beside one, and a missing answer was an error. It is a decision now, so this composes — and the
  // image has to be the square, because 3 nm of copper on a 10 mm edge is not copper.
  let file = format!(
    "{HEAD}{SQUARE}\
     G36*\nX005000000Y009999999D02*\nX005000003Y009999999D01*\n\
     X005000003Y010000000D01*\nX005000000Y010000000D01*\nX005000000Y009999999D01*\nG37*\n\
     M02*\n"
  );
  let gerber = parse(&file).expect("fixture parses");
  let image = gerber
    .image(TOLERANCE)
    .expect("a sliver region is a decision, not a refusal");
  assert_eq!(
    image.boundaries.len(),
    1,
    "the square and the sliver it carries are one boundary: {:?}",
    image.boundaries
  );

  // The area is the square's, to the last bit: the sliver's own 3e-6 mm^2 is five decades below the
  // comparison tolerance, and no material may be gained or lost by folding it.
  let area: f64 = image
    .boundaries
    .iter()
    .map(|boundary| boundary.signed_area())
    .sum::<f64>()
    .abs();
  assert_eq!(
    area, 100.0,
    "the image is the square's area exactly: {area}"
  );

  // Two vertices survive on the top edge that the square alone does not have, at the two points
  // where the sliver's 1 nm sides met it: `(5.000003,10)` and `(5,10)`. They are **collinear** with
  // the edge they sit on and enclose nothing, so they are not a defect and not a rounding: they are
  // the arrangement refusing to invent a boundary. The sliver's own edges were folded (1 nm is inside
  // the 2 nm welding distance) or dropped as interior, and folding identifies ends, so the edge is
  // recorded as meeting itself at those two points. Deleting them would be the reader smoothing away
  // a junction it was told about; keeping them costs two vertices and changes no area.
  let points: Vec<Point2> = image.boundaries[0]
    .vertices()
    .iter()
    .map(|vertex| vertex.point)
    .collect();
  assert_eq!(
    points.len(),
    6,
    "the square's four corners and the sliver's two junctions: {points:?}"
  );
  let on_the_top_edge: Vec<Point2> = points
    .iter()
    .copied()
    .filter(|point| {
      point.y == 10.0 && *point != Point2::new(0.0, 10.0) && *point != Point2::new(10.0, 10.0)
    })
    .collect();
  assert_eq!(
    on_the_top_edge,
    vec![Point2::new(5.000003, 10.0), Point2::new(5.0, 10.0)],
    "the two junctions are on the top edge, collinear with it: {points:?}"
  );
}
