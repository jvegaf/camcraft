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
//! has no polygons and no area), and it needs no parser to run. Until task 126 that also made it the
//! part of the harness `cargo test --workspace` could execute on its own. It no longer runs on every
//! push: these four tests measure **696 s of the 945 s** the `rust-a` shard spends executing tests, so
//! they are `#[ignore]`d and only the dispatch-only `parity` job in `.github/workflows/ci.yml` runs
//! them with `--ignored`. The cost is explicit and not disguised: **a broken corpus is no longer
//! detected on every PR, only when a human dispatches `parity`.**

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
#[ignore = "structural corpus check, 696 s of the rust-a shard; run by the dispatch-only parity job"]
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
#[ignore = "structural corpus check, 696 s of the rust-a shard; run by the dispatch-only parity job"]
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

    let artefact_entries = golden["artefacts"]
      .as_object()
      .unwrap_or_else(|| panic!("{}: no artefacts object", golden_path.display()));
    let pinned: BTreeSet<String> = artefact_entries.keys().cloned().collect();
    let present = artefacts(&board);
    assert_eq!(
      pinned, present,
      "{slug}: the golden and the board disagree about which artefacts exist"
    );

    // The bound belongs to the artefact, not to the board (task 122 S17): a layer that measures 74 s
    // and one that measures 3 s used to share the header's budget, and once one of them grew the
    // other's measurement became a bound. `collect.py` derives this field from the artefact's own
    // measurement when it writes the golden, so an entry that lacks it is a golden from before that
    // change - a layer sharing a budget nobody measured it under - and the header's field above stays
    // as the default only for artifacts that have no entry of their own yet.
    for (role, entry) in artefact_entries {
      assert!(
        entry
          .get("timeout_seconds")
          .and_then(|value| value.as_u64())
          .is_some_and(|value| value > 0),
        "{slug}/{role}: timeout_seconds is missing or not a positive integer"
      );
    }
  }
}

#[test]
#[ignore = "structural corpus check, 696 s of the rust-a shard; run by the dispatch-only parity job"]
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

/// The policy a layer's image is evaluated at and its contours are flattened at, on both halves of the
/// harness: `cam_geom::TolerancePolicy::standard()`, the kernel's floor, with no tolerance of this
/// file's own.
///
/// **The declared exception this replaces is retired** (task 121 S5, retired by task 114's owner
/// decision, L-decisión). This file and `scripts/parity/measure/src/main.rs` used to carry `1e-6` for
/// the image and `1e-3` for the chord as a deliberate exception *below* the floor, because every golden
/// in `fixtures/corpus/` had been measured there and comparing at the floor would have compared this
/// tree against a different history. The owner decided the corpus is measured at the tolerance the app
/// ships, and re-pinned once to what that measures. Both halves now build `standard()` itself rather
/// than a literal each, so the invariant the README states is enforced and not merely derived: chord
/// `cam_geom::DEFAULT_CHORD` (`0.01` mm), comparison tolerance `DEFAULT_EPSILON` (`0.01` mm), resolution
/// `DEFAULT_RESOLUTION`, arcs preserved, no simplification.
///
/// Until the goldens are re-pinned, this test disagrees with them on every layer it measures — `points`
/// on all of them, and `polygons`/`contour_area_mm2` wherever the arc stroke of task 114 came back. That
/// diff is the re-pin's scope and not a regression; `scripts/parity/run.sh` lists it artefact by
/// artefact. The re-pin happened (`bc704bc` for the layers that were measured, and the un-skip of the
/// ones pinned `skipped` since), so this half now measures **36** artefacts: the 24 the corpus always
/// measured, plus the 12 the re-pin of 2026-12-01 brought back from `skipped` once `run.sh --update`
/// could measure them at all. The 11 that the reader refuses and the 7 that never terminate stay out —
/// a test cannot bound a process, which is what `scripts/parity/run.sh` is for.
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
fn measure_artefact(artefact: &Path) -> serde_json::Value {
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
    .image(cam_geom::TolerancePolicy::standard())
    .unwrap_or_else(|error| {
      panic!("{where_} is pinned as parsed and no longer evaluates: {error}")
    });
  let mut area = 0.0;
  let mut points = 0;
  for boundary in &image.boundaries {
    area += boundary.signed_area().abs();
    // The halves of the harness compare apples to apples because both build this policy: the measurer
    // evaluates the image and flattens the contours with `standard()` too. The chord this flattens at
    // is therefore `DEFAULT_CHORD` and no longer the golden's `flatten_tolerance_mm`, which the golden
    // keeps recording for the re-pin to set.
    points += boundary
      .tessellate(cam_geom::TolerancePolicy::standard())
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
#[ignore = "structural corpus check, 696 s of the rust-a shard; run by the dispatch-only parity job"]
fn every_artefact_pinned_as_parsed_measures_the_same_in_the_workspace_suite() {
  for board in boards() {
    let slug = board
      .file_name()
      .and_then(|name| name.to_str())
      .expect("a Unicode board name")
      .to_owned();
    let golden = read_json(&board.join("parity.json"));
    let artefacts = golden["artefacts"]
      .as_object()
      .unwrap_or_else(|| panic!("{slug}: no artefacts object"));

    for (role, pinned) in artefacts {
      if pinned["status"].as_str() != Some("parsed") {
        continue;
      }
      let measured = measure_artefact(&artefact_path(&board, role));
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
