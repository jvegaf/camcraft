//! Task 115 T4 wanted a guard on the arc stroke — `R · sin(|sweep|/2) ≥ r` in addition to `R > r` —
//! and the measurement that refuted it (its L10) is a count of real corpus arcs that the guard would
//! have deleted: strokes whose path radius `R` exceeds the aperture radius `r` and whose chord is
//! still shorter than the aperture diameter.
//!
//! The guard is not a geometric criterion. Each cap semicircle of the stroked tube is externally
//! tangent to the offset's inner circle (`R = (R − r) + r`) and internally tangent to the outer one
//! (`R = (R + r) − r`) for every sweep, so the caps never cross an arc segment; the two caps cross
//! **if and only if `R ≤ r`**, which `arc_stroke` already refuses by name. A chord guard therefore
//! rejects legitimate tube geometry, and the layers it would damage are the ones this test counts.
//!
//! The corpus pins the rest of that refutation on its own: the arcs counted here compose into the
//! goldens, so `scripts/parity/run.sh` fails if they stop composing. What the corpus does not pin as a
//! named fact is the number, and a reader of T4's refutation should be able to see it fail rather than
//! read it.

use std::path::{Path, PathBuf};

use cam_gerber::Command;
use cam_geom::Point2;

/// A corpus layer, as the text the parser is handed.
fn corpus(name: &str) -> String {
  let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .join(name);
  std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The arc strokes of one layer whose chord is shorter than their aperture's diameter, as
/// `(command, R, r, chord)`.
fn short_chord_arcs(layer: &str) -> Vec<(usize, f64, f64, f64)> {
  let gerber = cam_gerber::parse(&corpus(layer)).unwrap_or_else(|error| {
    panic!("{layer} is part of the corpus and must parse: {error}");
  });
  let mut current: Option<Point2> = None;
  let mut aperture: Option<u32> = None;
  let mut in_region = false;
  let mut found = Vec::new();
  for (index, command) in gerber.commands.iter().enumerate() {
    match command {
      Command::Move { to } | Command::Line { to } => current = Some(*to),
      Command::Flash { at } => current = Some(*at),
      Command::SelectAperture(code) => aperture = Some(*code),
      Command::RegionBegin => in_region = true,
      Command::RegionEnd => in_region = false,
      Command::Arc { to, offset, .. } => {
        // An arc leaves the pen at its end point whether or not it is inside a region, so the next
        // command is measured from that point and not from a stale one (R3-001).
        let start = current.replace(*to);
        if in_region {
          continue;
        }
        let start = start.unwrap_or_else(|| panic!("{layer}: command {index} arcs from nowhere"));
        let code = aperture.unwrap_or_else(|| panic!("{layer}: command {index} arcs with no aperture"));
        let selected = gerber
          .apertures
          .iter()
          .find(|candidate| candidate.code == code)
          .unwrap_or_else(|| panic!("{layer}: command {index} draws aperture {code}, which is undefined"));
        assert_eq!(
          selected.template, "C",
          "{layer}: command {index} strokes an arc with aperture {code} template {}, and only a round \
           aperture has an `r` to compare a chord against",
          selected.template
        );
        let diameter = selected.parameters.first().copied().unwrap_or_else(|| {
          panic!("{layer}: command {index} draws aperture {code} template C without a diameter")
        });
        let path_radius = offset.0.hypot(offset.1);
        let stroke_radius = diameter / 2.0;
        let chord = start.distance_to(*to);
        if path_radius > stroke_radius && chord < diameter {
          found.push((index, path_radius, stroke_radius, chord));
        }
      }
      _ => {}
    }
    if let Command::Arc { to, .. } = command {
      assert_eq!(
        current,
        Some(*to),
        "{layer}: command {index} leaves the tracked point at the previous command's end, so the \
         next arc would be measured from a stale start point"
      );
    }
  }
  found
}

#[test]
fn nineteen_corpus_arc_strokes_have_a_chord_shorter_than_their_aperture_diameter() {
  // Task 115 L10 measured this number against the two layers it named. The guard T4 asked for would
  // delete every one of them, which is why T4 closed refuted instead of delivered.
  let mut all = Vec::new();
  for layer in ["kicad-2l-simple/top.gbr", "kicad-2l-simple/bottom.gbr"] {
    for arc in short_chord_arcs(layer) {
      all.push((layer, arc));
    }
  }
  assert_eq!(
    all.len(),
    19,
    "the arcs T4's chord guard would delete, measured from the corpus: {all:?}"
  );
  assert!(
    all.iter().all(|(_, (_, path, stroke, chord))| path > stroke && *chord < 2.0 * stroke),
    "every counted arc has `R > r` and a chord shorter than the diameter: {all:?}"
  );
}
