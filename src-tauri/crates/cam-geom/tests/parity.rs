//! The corpus is what the parity harness measures, so it has to be the corpus it says it is.
//!
//! `scripts/parity/run.sh` answers "does the tree still measure what the goldens pinned?". This test
//! answers the question underneath it: "is the pinned thing still a whole board?" — every board present
//! with the six roles a fabrication set has (top, bottom, mask, silk, outline, drill), with its
//! provenance, and with a golden that pins exactly the artefacts the board actually carries. A golden
//! that pins a file nobody has, or carries a number for a refusal, is a fixture that would let a real
//! regression through while looking green.
//!
//! It lives here because the corpus is judged against the kernel's own conventions (a refused layer
//! has no polygons and no area), and it needs no parser to run: that is what makes it the part of the
//! harness `cargo test --workspace` can execute on its own.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The boards the corpus is fixed at. E0.5 names six, so a corpus that shrank to five is not a smaller
/// corpus: it is one board's coverage missing while the suite stays green. Adding or removing a board is
/// a deliberate edit to this list, to `scripts/parity/compare.py`'s list, and to the corpus itself.
const EXPECTED_BOARDS: [&str; 6] = [
  "kicad-2l-simple",
  "kicad-4l-pours",
  "kicad-large-pours",
  "substitute-altium",
  "substitute-eagle",
  "substitute-easyeda",
];

/// The roles every board in the corpus promises. Inner copper is extra, and a board that has it must
/// pin it too: dropping inner copper would let a 4-layer board pass parity on half its layers.
const REQUIRED_ROLES: [&str; 8] = [
  "top",
  "bottom",
  "mask-top",
  "mask-bottom",
  "silk-top",
  "silk-bottom",
  "outline",
  "drill",
];

fn corpus_root() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../fixtures/corpus")
    .canonicalize()
    .expect("fixtures/corpus is part of the repository")
}

fn boards() -> Vec<PathBuf> {
  let root = corpus_root();
  let mut found: Vec<PathBuf> = std::fs::read_dir(&root)
    .unwrap_or_else(|error| panic!("cannot read {}: {error}", root.display()))
    .map(|entry| entry.expect("a readable corpus entry").path())
    .filter(|path| path.is_dir())
    .collect();
  found.sort();
  assert!(
    !found.is_empty(),
    "the corpus under {} is empty",
    root.display()
  );
  found
}

/// The artefacts a board directory carries, keyed by role: `top.gbr` is `top`, `drill.drl` is
/// `drill`, and an inner copper layer is its own stem (`inner1`).
fn artefacts(board: &Path) -> BTreeSet<String> {
  let mut roles = BTreeSet::new();
  for entry in std::fs::read_dir(board)
    .unwrap_or_else(|error| panic!("cannot read {}: {error}", board.display()))
  {
    let path = entry.expect("a readable board entry").path();
    if !path.is_file() {
      continue;
    }
    if let Some("gbr" | "drl") = path.extension().and_then(|extension| extension.to_str()) {
      let role = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a Unicode artefact name")
        .to_owned();
      roles.insert(role);
    }
  }
  roles
}

fn read_json(path: &Path) -> serde_json::Value {
  let text = std::fs::read_to_string(path)
    .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
  serde_json::from_str(&text)
    .unwrap_or_else(|error| panic!("{} is not JSON: {error}", path.display()))
}

#[test]
fn every_board_carries_its_six_roles_and_its_provenance() {
  let slugs: Vec<String> = boards()
    .iter()
    .map(|board| {
      board
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a Unicode board name")
        .to_owned()
    })
    .collect();
  assert_eq!(
    slugs,
    EXPECTED_BOARDS,
    "the corpus is fixed at {} boards; the tree has {slugs:?}",
    EXPECTED_BOARDS.len()
  );

  for board in boards() {
    let slug = board
      .file_name()
      .and_then(|name| name.to_str())
      .expect("a Unicode board name")
      .to_owned();
    let present = artefacts(&board);

    for role in REQUIRED_ROLES {
      assert!(
        present.contains(role),
        "{slug}: the corpus promises {role} and {}/. has no {role}.gbr or {role}.drl",
        board.display()
      );
    }

    let provenance_path = board.join("provenance.json");
    let provenance = read_json(&provenance_path);
    for field in [
      "slug",
      "source",
      "source_sha256",
      "exported_with",
      "fills",
      "artefacts",
    ] {
      assert!(
        provenance.get(field).is_some(),
        "{}: provenance does not record {field}",
        provenance_path.display()
      );
    }
    assert_eq!(
      provenance["slug"].as_str(),
      Some(slug.as_str()),
      "{}: provenance names a different board than its directory",
      provenance_path.display()
    );
    let recorded = provenance["source_sha256"]
      .as_str()
      .expect("a recorded source hash");
    assert_eq!(
      recorded.len(),
      64,
      "{}: source_sha256 is not a SHA-256 digest",
      provenance_path.display()
    );
    assert!(
      provenance["exported_with"]
        .as_str()
        .is_some_and(|version| version.starts_with("kicad-cli ")),
      "{}: provenance does not say which plotter wrote the files",
      provenance_path.display()
    );
  }
}

#[test]
fn every_golden_pins_exactly_the_artefacts_the_board_has() {
  for board in boards() {
    let slug = board
      .file_name()
      .and_then(|name| name.to_str())
      .expect("a Unicode board name")
      .to_owned();
    let golden_path = board.join("parity.json");
    assert!(
      golden_path.is_file(),
      "{slug}: no parity.json; run scripts/parity/run.sh --update and commit it"
    );
    let golden = read_json(&golden_path);

    for field in ["flatten_tolerance_mm", "timeout_seconds"] {
      assert!(
        golden[field].as_f64().is_some_and(|value| value > 0.0),
        "{}: {field} is missing or not a positive number",
        golden_path.display()
      );
    }

    let pinned: BTreeSet<String> = golden["artefacts"]
      .as_object()
      .unwrap_or_else(|| panic!("{}: no artefacts object", golden_path.display()))
      .keys()
      .cloned()
      .collect();
    let present = artefacts(&board);
    assert_eq!(
      pinned, present,
      "{slug}: the golden and the board disagree about which artefacts exist"
    );
  }
}

#[test]
fn a_refused_artefact_is_pinned_without_geometry() {
  for board in boards() {
    let slug = board
      .file_name()
      .and_then(|name| name.to_str())
      .expect("a Unicode board name")
      .to_owned();
    let golden_path = board.join("parity.json");
    let golden = read_json(&golden_path);
    let artefacts = golden["artefacts"]
      .as_object()
      .unwrap_or_else(|| panic!("{}: no artefacts object", golden_path.display()));

    for (role, measured) in artefacts {
      let where_ = format!("{slug}/{role}");
      let status = measured["status"]
        .as_str()
        .unwrap_or_else(|| panic!("{where_}: no status"));
      // `error` is a *measurement* failure - a crash, an allocation failure - and a golden that recorded
      // one has pinned the crash instead of the corpus. It is refused here on purpose: the statuses a
      // golden may hold answer "what did the reader make of this file?" (`parsed`, `refused`,
      // `timeout`) or, deliberately, "this artefact is not checked now" (`skipped`, a budget-closure
      // record carried through without measuring).
      assert!(
        matches!(status, "parsed" | "refused" | "timeout" | "skipped"),
        "{where_}: status {status:?} is not one of parsed, refused, timeout or skipped; a golden never pins a measurer failure"
      );

      for field in ["polygons", "points", "tools", "features"] {
        if let Some(value) = measured.get(field) {
          let number = value
            .as_u64()
            .unwrap_or_else(|| panic!("{where_}: {field} is not a count"));
          assert!(
            number <= u32::MAX as u64,
            "{where_}: {field} is not a plausible count"
          );
          if status != "parsed" {
            assert_eq!(
              number, 0,
              "{where_}: status is {status} but {field} reports geometry"
            );
          }
        }
      }

      if let Some(value) = measured.get("contour_area_mm2") {
        let area = value
          .as_f64()
          .unwrap_or_else(|| panic!("{where_}: contour_area_mm2 is not a number"));
        assert!(area.is_finite(), "{where_}: contour_area_mm2 is not finite");
        assert!(area >= 0.0, "{where_}: contour_area_mm2 is negative");
        if status != "parsed" {
          assert_eq!(
            area, 0.0,
            "{where_}: status is {status} but contour_area_mm2 is not zero"
          );
        }
      }
    }
  }
}

/// The comparison tolerance a layer's image is evaluated at, matching
/// `scripts/parity/measure/src/main.rs`: the corpus was measured at `1e-6` and this stays at `1e-6`, so
/// the image half of the pin keeps comparing against the measurement it was recorded against even
/// though the shipped default ([`cam_geom::DEFAULT_EPSILON`]) is now the owner's floor.
///
/// **The declared exception (task 121 S5), and the same one the measurer writes down:** `1e-6` sits
/// below the floor of `0.01` mm on purpose, not because the sweep that raised every other geometric
/// tolerance missed this file. It is tied to the committed goldens — measured here, with this value,
/// before task 118 — and to the identical literal in `measure/src/main.rs`; the two move together, and
/// only as part of a re-pin of the whole corpus with every moved number classified, because **no golden
/// records this tolerance** and a change to it is therefore invisible in the fixture.
///
/// `points`, though, is not only a function of the flatten tolerance the golden records: the flatten
/// policy carries the comparison tolerance too, and `Contour::tessellate` drops a sample within it of
/// the sample before (`contour.rs`'s `dedup_near`). Task 118 T3 moved the shipped defaults to the floor
/// and re-pinned the four artefacts that band had bought, `points` only — `polygons`, `contour_area_mm2`,
/// `tools`, `features` and every `status` are untouched across all 24 pinned-`parsed` artefacts, and
/// every dropped sample lies within `0.01` mm of the one kept before it:
///
/// | artefact | points | samples dropped | gaps |
/// | --- | --- | --- | --- |
/// | `kicad-large-pours/silk-top` | 13649 → 13639 | 10 on 7 boundaries | 4.6e-5 … 7.47e-3 mm |
/// | `substitute-easyeda/silk-top` | 22603 → 22601 | 2 on 2 boundaries | 7.47e-3 mm |
/// | `substitute-eagle/mask-top` | 2094 → 2092 | 2 on 1 boundary | 5.0e-3, 1.0e-2 mm |
/// | `substitute-eagle/outline` | 472 → 468 | 4 on 2 boundaries | 1.27e-5 mm |
///
/// The seven boundaries of the two `silk-top` layers are the same `0.7112` mm circle flash, each losing
/// the short final step of its arc; `eagle/mask-top` loses two samples of a `10` µm edge detail, one of
/// them exactly on the band; `eagle/outline` loses a duplicated vertex pair and a closing point per
/// polygon. The layer's material did not move: only its sampled representation did. The kernel's
/// computational resolution is not set here — it is the kernel's own number, not a knob of the
/// measurement.
const IMAGE_TOLERANCE_MM: f64 = 1e-6;

/// The relative epsilon E0.4 asks for, matching `scripts/parity/compare.py`.
const RELATIVE_EPSILON: f64 = 1e-9;

fn artefact_path(board: &Path, role: &str) -> PathBuf {
  let gerber = board.join(format!("{role}.gbr"));
  if gerber.is_file() {
    return gerber;
  }
  let drill = board.join(format!("{role}.drl"));
  assert!(
    drill.is_file(),
    "{role} is pinned for {} but neither {role}.gbr nor {role}.drl exists",
    board.display()
  );
  drill
}

fn close(left: f64, right: f64) -> bool {
  if left == right {
    return true;
  }
  let scale = left.abs().max(right.abs());
  (left - right).abs() <= RELATIVE_EPSILON * scale
}

/// Measure one artefact exactly as the harness does, and return its JSON object.
fn measure_artefact(artefact: &Path, flatten_tolerance_mm: f64) -> serde_json::Value {
  let text = std::fs::read_to_string(artefact)
    .unwrap_or_else(|error| panic!("cannot read {}: {error}", artefact.display()));
  let where_ = artefact.display();

  if artefact.extension().and_then(|ext| ext.to_str()) == Some("drl") {
    let drill = cam_excellon::parse(&text)
      .unwrap_or_else(|error| panic!("{where_} is pinned as parsed and is refused now: {error}"));
    return serde_json::json!({
      "status": "parsed",
      "tools": drill.tools.len(),
      "features": drill.features.len(),
    });
  }

  let gerber = cam_gerber::parse(&text)
    .unwrap_or_else(|error| panic!("{where_} is pinned as parsed and is refused now: {error}"));
  let image = gerber
    .image(cam_geom::TolerancePolicy::uniform(IMAGE_TOLERANCE_MM))
    .unwrap_or_else(|error| {
      panic!("{where_} is pinned as parsed and no longer evaluates: {error}")
    });
  let mut area = 0.0;
  let mut points = 0;
  for boundary in &image.boundaries {
    area += boundary.signed_area().abs();
    // The halves of the harness compare apples to apples only while both build this policy:
    // `standard()` supplies `epsilon = DEFAULT_EPSILON` and `.with_chord(..)` replaces only the chord,
    // which is exactly what `measure/src/main.rs` gets from
    // `TolerancePolicy::with_default_epsilon(FLATTEN_TOLERANCE_MM)`. The goldens compared here were
    // written by that half, so a drift between the two constructions surfaces as a `points` mismatch
    // here instead of as a silent pass.
    points += boundary
      .tessellate(cam_geom::TolerancePolicy::standard().with_chord(flatten_tolerance_mm))
      .len();
  }
  serde_json::json!({
    "status": "parsed",
    "polygons": image.boundaries.len(),
    "contour_area_mm2": area,
    "points": points,
  })
}

/// The half of the harness `cargo test` can run: every artefact the goldens pin as *parsed* is measured
/// here again, and compared with the same rules the script uses. A layer pinned as refused or timed out
/// is deliberately skipped — a test cannot bound a process, so those are `scripts/parity/run.sh`'s job,
/// where `timeout(1)` can stop one. Together the two cover the whole corpus; neither covers it alone.
#[test]
fn every_artefact_pinned_as_parsed_measures_the_same_in_the_workspace_suite() {
  for board in boards() {
    let slug = board
      .file_name()
      .and_then(|name| name.to_str())
      .expect("a Unicode board name")
      .to_owned();
    let golden = read_json(&board.join("parity.json"));
    let flatten = golden["flatten_tolerance_mm"]
      .as_f64()
      .expect("a recorded flatten tolerance");
    let artefacts = golden["artefacts"]
      .as_object()
      .unwrap_or_else(|| panic!("{slug}: no artefacts object"));

    for (role, pinned) in artefacts {
      if pinned["status"].as_str() != Some("parsed") {
        continue;
      }
      let measured = measure_artefact(&artefact_path(&board, role), flatten);
      let where_ = format!("{slug}/{role}");

      for field in ["polygons", "points", "tools", "features"] {
        if let Some(expected) = pinned.get(field) {
          assert_eq!(
            measured.get(field).and_then(|value| value.as_u64()),
            expected.as_u64(),
            "{where_}: {field} no longer matches the golden"
          );
        }
      }
      if let Some(expected) = pinned
        .get("contour_area_mm2")
        .and_then(|value| value.as_f64())
      {
        let actual = measured["contour_area_mm2"]
          .as_f64()
          .expect("a measured area");
        assert!(
          close(actual, expected),
          "{where_}: contour_area_mm2 is {actual} and the golden pins {expected}, past a relative {}",
          RELATIVE_EPSILON
        );
      }
    }
  }
}
