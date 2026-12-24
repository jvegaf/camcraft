//! Behaviour tests for the SQLite tool library (A4).

use cam_store::tools::{
  head_version, render_name, CuttingData, Machine, Material, StoredTool, ToolGeometry, ToolLibrary,
  MIGRATIONS,
};
use cam_units::{Angle, Length, UnitSystem};

fn end_mill() -> ToolGeometry {
  ToolGeometry {
    id: "G1".to_owned(),
    name_format: "{Tool Type} ({Diameter|F}{Units Short})".to_owned(),
    tool_type: 0,
    units: UnitSystem::Mm,
    diameter: Some(Length::from_mm(6.35)),
    included_angle: None,
    flat_diameter: None,
    num_flutes: Some(2),
    flute_length: Some(Length::from_mm(20.0)),
    tip_radius: None,
    shank_diameter: None,
    overall_length: None,
    custom_attributes: None,
    tol_min: None,
    tol_max: None,
    destination: None,
  }
}

fn cutting(id: &str, feed: f64, stepdown: f64) -> CuttingData {
  CuttingData {
    id: id.to_owned(),
    rate_units: UnitSystem::Mm,
    feed_rate: Some(feed),
    plunge_rate: Some(feed / 3.0),
    spindle_speed: Some(18_000),
    stepdown: Some(Length::from_mm(stepdown)),
    stepover: Some(Length::from_mm(3.0)),
    clear_stepover: Some(Length::from_mm(4.5)),
    tool_number: Some(1),
    notes: None,
  }
}

/// A scratch directory under the system temp directory, named so two tests cannot collide.
fn scratch(name: &str) -> std::path::PathBuf {
  let directory =
    std::env::temp_dir().join(format!("campilot-tools-{name}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("scratch directory");
  directory
}

#[test]
fn a_fresh_library_is_at_the_head_version() {
  let library = ToolLibrary::open_in_memory().expect("opens");
  assert_eq!(library.schema_version().expect("version"), head_version());
  assert!(head_version() >= 2, "the ladder must actually have rungs");
}

#[test]
fn the_same_tool_carries_different_cutting_data_per_material() {
  let library = ToolLibrary::open_in_memory().expect("opens");
  library.put_geometry(&end_mill()).expect("geometry");
  library
    .put_material(&Material {
      id: "M1".to_owned(),
      name: "MDF".to_owned(),
    })
    .expect("material");
  library
    .put_material(&Material {
      id: "M2".to_owned(),
      name: "Hardwood".to_owned(),
    })
    .expect("material");
  library
    .put_cutting_data(&cutting("C1", 120.0, 6.0))
    .expect("mdf data");
  library
    .put_cutting_data(&cutting("C2", 60.0, 3.0))
    .expect("wood data");
  library
    .link("E1", "G1", "C1", Some("M1"), None)
    .expect("link mdf");
  library
    .link("E2", "G1", "C2", Some("M2"), None)
    .expect("link wood");

  let mdf = library
    .cutting_data_for("G1", Some("M1"), None)
    .expect("query")
    .expect("mdf cutting data");
  let hardwood = library
    .cutting_data_for("G1", Some("M2"), None)
    .expect("query")
    .expect("hardwood cutting data");
  assert_eq!(mdf.feed_rate, Some(120.0));
  assert_eq!(hardwood.feed_rate, Some(60.0));
  assert_eq!(hardwood.stepdown, Some(Length::from_mm(3.0)));
  assert!(library
    .cutting_data_for("G1", Some("M-unknown"), None)
    .expect("query")
    .is_none());
}

#[test]
fn geometry_round_trips_through_a_reopened_file() {
  let directory = std::env::temp_dir().join(format!("campilot-tools-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("dir");
  let path = directory.join("tools.sqlite");

  {
    let library = ToolLibrary::open(&path).expect("opens");
    library.put_geometry(&end_mill()).expect("geometry");
  }
  {
    let library = ToolLibrary::open(&path).expect("reopens");
    let geometry = library.geometry("G1").expect("query").expect("present");
    assert_eq!(geometry, end_mill());
    assert_eq!(library.schema_version().expect("version"), head_version());
  }
  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn an_older_library_is_migrated_forward_without_losing_rows() {
  let directory = std::env::temp_dir().join(format!("campilot-migrate-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&directory);
  std::fs::create_dir_all(&directory).expect("dir");
  let path = directory.join("legacy.sqlite");

  // Build a version-1 library by hand, exactly as an older build would have left it.
  {
    let connection = rusqlite::Connection::open(&path).expect("open legacy");
    connection
      .execute_batch(
        "CREATE TABLE migration (version INTEGER NOT NULL, subversion INTEGER NOT NULL,
                                 name TEXT NOT NULL, checksum TEXT NOT NULL,
                                 PRIMARY KEY (version, subversion));",
      )
      .expect("migration table");
    connection
      .execute_batch(MIGRATIONS[0].sql)
      .expect("v1 schema");
    connection
      .execute(
        "INSERT INTO migration (version, subversion, name, checksum) VALUES (1, 0, 'initial', 'x')",
        [],
      )
      .expect("record v1");
    connection
      .execute(
        "INSERT INTO tool_geometry (id, name_format, tool_type, units, diameter)
         VALUES ('LEGACY', '{Tool Type}', 0, 0, 3.0)",
        [],
      )
      .expect("legacy row");
  }

  {
    let library = ToolLibrary::open(&path).expect("migrates");
    assert_eq!(library.schema_version().expect("version"), head_version());
    let geometry = library
      .geometry("LEGACY")
      .expect("query")
      .expect("legacy row survived");
    assert_eq!(geometry.diameter, Some(Length::from_mm(3.0)));
    // The v2 column exists and is readable.
    assert_eq!(geometry.custom_attributes, None);
    library
      .put_material(&Material {
        id: "M1".to_owned(),
        name: "MDF".to_owned(),
      })
      .expect("v2 tables are usable");
  }
  std::fs::remove_dir_all(&directory).ok();
}

/// Build a library left at `version` by applying the migration ladder up to that rung only, then
/// put one tool into it using only the columns that rung had.
fn legacy_library(path: &std::path::Path, version: usize) {
  let connection = rusqlite::Connection::open(path).expect("open legacy");
  connection
    .execute_batch(
      "CREATE TABLE migration (version INTEGER NOT NULL, subversion INTEGER NOT NULL,
                               name TEXT NOT NULL, checksum TEXT NOT NULL,
                               PRIMARY KEY (version, subversion));",
    )
    .expect("migration table");
  for (index, migration) in MIGRATIONS.iter().take(version).enumerate() {
    assert_eq!(index + 1, migration.version as usize);
    connection
      .execute_batch(migration.sql)
      .unwrap_or_else(|err| panic!("migration {}: {err}", migration.version));
    connection
      .execute(
        "INSERT INTO migration (version, subversion, name, checksum) VALUES (?1, 0, ?2, 'x')",
        rusqlite::params![migration.version as i64, migration.name],
      )
      .expect("record migration");
  }
}

#[test]
fn a_v3_library_is_read_tolerantly_and_nothing_is_written() {
  let directory = scratch("read-only-v3");
  let path = directory.join("v3.sqlite");
  legacy_library(&path, 3);
  {
    let connection = rusqlite::Connection::open(&path).expect("open v3");
    connection
      .execute(
        "INSERT INTO tool_geometry
           (id, name_format, notes, tool_type, units, diameter, shank_diameter, overall_length,
            custom_attributes)
         VALUES ('G1', '{Tool Type} ({Diameter|F}{Units Short})', NULL, 1, 0, 1.0, 3.175, 38.0, 'v3')",
        [],
      )
      .expect("v3 geometry row");
    connection
      .execute(
        "INSERT INTO tool_cutting_data (id, rate_units, feed_rate, tool_number)
         VALUES ('C1', 0, 100.0, 1)",
        [],
      )
      .expect("cutting data row");
    connection
      .execute(
        "INSERT INTO tool_entity (id, tool_geometry_id, tool_cutting_data_id)
         VALUES ('E1', 'G1', 'C1')",
        [],
      )
      .expect("entity row");
  }
  let before = listing(&directory);
  let bytes = std::fs::read(&path).expect("v3 bytes");

  let library = ToolLibrary::open_read_only(&path).expect("a v3 library opens read-only");
  assert_eq!(library.schema_version().expect("version"), 3);
  let tools = library.tools().expect("the v3 tools read");
  assert_eq!(
    tools.len(),
    1,
    "the tool the v3 file holds is read: {tools:?}"
  );
  let geometry = &tools[0].geometry;
  assert_eq!(geometry.id, "G1");
  assert_eq!(geometry.diameter, Some(Length::from_mm(1.0)));
  assert_eq!(
    geometry.shank_diameter,
    Some(Length::from_mm(3.175)),
    "v3 columns still have their values"
  );
  assert_eq!(geometry.overall_length, Some(Length::from_mm(38.0)));
  assert_eq!(geometry.custom_attributes.as_deref(), Some("v3"));
  assert_eq!(
    (geometry.tol_min, geometry.tol_max, geometry.destination),
    (None, None, None),
    "v4-only columns decode as None"
  );
  assert_eq!(tools[0].cutting.feed_rate, Some(100.0));
  assert_eq!(
    library
      .geometry("G1")
      .expect("single geometry reads")
      .expect("present"),
    *geometry
  );
  assert_eq!(
    library
      .tool_for_number(1)
      .expect("number reads")
      .expect("T1 resolves")
      .0,
    *geometry
  );

  assert_eq!(std::fs::read(&path).expect("v3 bytes after"), bytes);
  assert_eq!(listing(&directory), before, "reading creates no companion");
  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_v1_library_reads_tolerantly_and_a_missing_v1_column_is_refused() {
  let directory = scratch("read-only-v1");
  let path = directory.join("v1.sqlite");
  legacy_library(&path, 1);
  {
    let connection = rusqlite::Connection::open(&path).expect("open v1");
    connection
      .execute(
        "INSERT INTO tool_geometry (id, name_format, tool_type, units, diameter)
         VALUES ('G1', '{Tool Type}', 0, 0, 3.0)",
        [],
      )
      .expect("v1 geometry row");
  }
  let before = listing(&directory);
  let bytes = std::fs::read(&path).expect("v1 bytes");

  let library = ToolLibrary::open_read_only(&path).expect("a v1 library opens read-only");
  assert_eq!(library.schema_version().expect("version"), 1);
  let geometry = library.geometry("G1").expect("query").expect("v1 row");
  assert_eq!(geometry.diameter, Some(Length::from_mm(3.0)));
  assert_eq!(geometry.shank_diameter, None);
  assert_eq!(std::fs::read(&path).expect("v1 bytes after"), bytes);
  assert_eq!(listing(&directory), before);

  {
    let connection = rusqlite::Connection::open(&path).expect("open v1 to drop a column");
    connection
      .execute_batch("ALTER TABLE tool_geometry DROP COLUMN tip_radius;")
      .expect("drop a v1 column");
  }
  let bytes_after_drop = std::fs::read(&path).expect("v1 bytes after dropping a column");
  let error = match ToolLibrary::open_read_only(&path) {
    Ok(_) => panic!("a library missing a v1 column cannot be decoded"),
    Err(error) => error.to_string(),
  };
  assert!(
    error.contains("missing the required column tip_radius"),
    "the refusal names the missing v1 column: {error}"
  );
  assert_eq!(
    std::fs::read(&path).expect("v1 bytes after refusal"),
    bytes_after_drop,
    "refusing the malformed library writes nothing"
  );
  assert_eq!(listing(&directory), before);
  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_version_5_library_is_still_refused_and_writes_nothing() {
  let directory = scratch("read-only-v5");
  let path = directory.join("v5.sqlite");
  {
    let library = ToolLibrary::open(&path).expect("head library");
    library.put_geometry(&end_mill()).expect("geometry");
    let connection = rusqlite::Connection::open(&path).expect("open to stamp v5");
    connection
      .execute(
        "INSERT INTO migration (version, subversion, name, checksum) VALUES (5, 0, 'future', 'x')",
        [],
      )
      .expect("record v5");
  }
  let before = listing(&directory);
  let bytes = std::fs::read(&path).expect("v5 bytes");

  let error = match ToolLibrary::open_read_only(&path) {
    Ok(_) => panic!("a newer schema cannot be read by this build"),
    Err(error) => error.to_string(),
  };
  assert!(
    error.contains("cannot be used") && error.contains("schema version 5"),
    "the refusal names the file and the unknown version: {error}"
  );
  assert_eq!(std::fs::read(&path).expect("v5 bytes after"), bytes);
  assert_eq!(listing(&directory), before);
  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_read_only_open_reads_a_library_and_writes_nothing() {
  let directory = scratch("read-only");
  let path = directory.join("tools.sqlite");
  {
    let library = ToolLibrary::open(&path).expect("the owner writes the library");
    let tool = StoredTool {
      geometry: end_mill(),
      cutting: cutting("C1", 100.0, 4.0),
    };
    library.put_geometry(&tool.geometry).expect("geometry");
    library.put_cutting_data(&tool.cutting).expect("cutting");
    library
      .link("E1", &tool.geometry.id, &tool.cutting.id, None, None)
      .expect("link");
  }
  let bytes = std::fs::read(&path).expect("the library is there");

  {
    let library = ToolLibrary::open_read_only(&path).expect("an existing library opens");
    assert_eq!(
      library.schema_version().expect("version"),
      head_version(),
      "a read-only open reads the version the file records"
    );
    let tools = library.tools().expect("the tools read");
    assert_eq!(tools.len(), 1, "the tool the file holds is read: {tools:?}");
    assert_eq!(tools[0].geometry, end_mill());
    assert_eq!(tools[0].cutting.feed_rate, Some(100.0));
    let resolved = library
      .tool_for_number(1)
      .expect("the query runs")
      .expect("T1 is in the library");
    assert_eq!(resolved.0.id, "G1");
    assert_eq!(resolved.1.id, "C1");
  }

  assert_eq!(
    std::fs::read(&path).expect("the library is still there"),
    bytes,
    "reading a library through the read-only constructor leaves every byte of it alone"
  );
  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_read_only_open_of_an_empty_file_fails_and_leaves_it_zero_bytes() {
  let directory = scratch("read-only-empty");
  let path = directory.join("empty.sqlite");
  std::fs::write(&path, b"").expect("an empty file");

  let error = match ToolLibrary::open_read_only(&path) {
    Ok(_) => panic!("an empty file holds no library, so the open must fail"),
    Err(error) => error,
  };
  let message = error.to_string();
  assert!(
    message.contains("empty.sqlite") && message.contains("cannot be used"),
    "the error must name the file and say it cannot be used, got {message:?}"
  );
  assert!(
    message.contains("never been initialised"),
    "the error must say the file was never initialised, got {message:?}"
  );
  assert_eq!(
    std::fs::metadata(&path)
      .expect("the file is still there")
      .len(),
    0,
    "a read-only open must not write a schema into the file it was pointed at"
  );
  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_read_only_open_of_a_missing_path_fails_and_creates_nothing() {
  let directory = scratch("read-only-missing");
  let parent = directory.join("nested");
  let path = parent.join("tools.sqlite");

  let error = match ToolLibrary::open_read_only(&path) {
    Ok(_) => panic!("there is no library to read, so the open must fail"),
    Err(error) => error,
  };
  assert!(
    error.to_string().contains("cannot be used"),
    "the error must say the library cannot be used, got {error}"
  );
  assert!(
    !path.exists(),
    "a read-only open must not create the library it was pointed at"
  );
  assert!(
    !parent.exists(),
    "a read-only open must not create the directory the library would live in"
  );
  std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_tool_name_renders_from_its_template() {
  let tool = end_mill();
  let name = render_name(&tool.name_format, "End Mill", &tool).expect("renders");
  assert_eq!(name, "End Mill (6.35mm)");

  let mut v_bit = tool.clone();
  v_bit.diameter = Some(Length::from_mm(12.0));
  v_bit.included_angle = Some(Angle::from_degrees(118.0));
  v_bit.name_format = "{Tool Type} ({Included Angle|.0}deg - {Diameter|F}{Units Short})".to_owned();
  assert_eq!(
    render_name(&v_bit.name_format, "V-Bit", &v_bit).expect("renders"),
    "V-Bit (118deg - 12mm)"
  );

  let mut inches = tool.clone();
  inches.units = UnitSystem::Inch;
  inches.diameter = Some(Length::from_mm(6.35));
  assert_eq!(
    render_name(&inches.name_format, "End Mill", &inches).expect("renders"),
    "End Mill (0.25in)"
  );
}

#[test]
fn a_bad_template_names_the_offending_field() {
  let tool = end_mill();
  let error = render_name("{Nonsense}", "End Mill", &tool).expect_err("must reject");
  assert!(error.contains("Nonsense"), "{error}");

  let error = render_name("{Diameter", "End Mill", &tool).expect_err("must reject");
  assert!(error.contains("unclosed"), "{error}");

  let mut v_bit = tool.clone();
  v_bit.name_format = "{Included Angle}".to_owned();
  let error = render_name(&v_bit.name_format, "End Mill", &v_bit).expect_err("must reject");
  assert!(error.contains("Included Angle"), "{error}");
}

#[test]
fn machines_keep_their_travel_limits() {
  let library = ToolLibrary::open_in_memory().expect("opens");
  library
    .put_machine(&Machine {
      id: "MC1".to_owned(),
      name: "Shop router".to_owned(),
      make: Some("Generic".to_owned()),
      model: Some("3040".to_owned()),
      controller_type: Some("GRBL".to_owned()),
      max_width: Some(Length::from_mm(400.0)),
      max_height: Some(Length::from_mm(300.0)),
    })
    .expect("machine");
  library.put_geometry(&end_mill()).expect("geometry");
  library
    .put_cutting_data(&cutting("C1", 100.0, 5.0))
    .expect("data");
  library
    .link("E1", "G1", "C1", None, Some("MC1"))
    .expect("link");
  let data = library
    .cutting_data_for("G1", None, Some("MC1"))
    .expect("query")
    .expect("present");
  assert_eq!(data.feed_rate, Some(100.0));
}

/// The names in a directory, sorted, so a test can prove that reading created nothing.
fn listing(directory: &std::path::Path) -> Vec<String> {
  let mut names: Vec<String> = std::fs::read_dir(directory)
    .expect("the directory lists")
    .filter_map(|entry| entry.ok())
    .map(|entry| entry.file_name().to_string_lossy().into_owned())
    .collect();
  names.sort();
  names
}

// Covers shell-tools-ref S8: a read-only open refuses a library in WAL mode, because SQLite would
// create its -shm and -wal companions beside it and this constructor never writes anything.
#[test]
fn a_read_only_open_refuses_a_wal_library_and_creates_no_sidecar_files() {
  let directory = scratch("read-only-wal");
  let path = directory.join("waltools.sqlite");
  drop(ToolLibrary::open(&path).expect("head library"));
  {
    let connection = rusqlite::Connection::open(&path).expect("open the library directly");
    let mode: String = connection
      .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
      .expect("switched to WAL");
    assert_eq!(
      mode.to_lowercase(),
      "wal",
      "the fixture must really be in WAL mode"
    );
  }
  let before = listing(&directory);

  let error = match ToolLibrary::open_read_only(&path) {
    Ok(_) => panic!("a WAL library cannot be read without creating its companions"),
    Err(error) => error.to_string(),
  };
  assert!(
    error.contains("WAL"),
    "the refusal must name the journal mode: {error}"
  );
  assert_eq!(
    listing(&directory),
    before,
    "a read-only open creates nothing beside the library"
  );
  std::fs::remove_dir_all(&directory).ok();
}

// Covers shell-tools-ref S3/S8: reading a library creates nothing anywhere, whatever its header
// declares. A non-empty -wal beside a header that says rollback journal mode (1/1 — a crash between
// the header rewrite and the log's deletion, or a hand-crafted file) still makes SQLite build its
// shared-memory index.
#[test]
fn a_read_only_open_creates_no_companion_for_a_wal_file_beside_a_non_wal_header() {
  let directory = scratch("read-only-wal-sidecar");
  let path = directory.join("sidecar.sqlite");
  drop(ToolLibrary::open(&path).expect("head library"));
  {
    let mut bytes = std::fs::read(&path).expect("read");
    bytes[18] = 1;
    bytes[19] = 1;
    std::fs::write(&path, &bytes).expect("header rewritten");
  }
  std::fs::write(directory.join("sidecar.sqlite-wal"), [0xABu8; 4096]).expect("log");
  let before = listing(&directory);

  let _ = ToolLibrary::open_read_only(&path); // accepted or refused: either way it must not create

  assert_eq!(
    listing(&directory),
    before,
    "a read-only open creates nothing beside the library, whatever its header declares"
  );
  std::fs::remove_dir_all(&directory).ok();
}

// Covers shell-tools-ref S3/S8 through L7's untested gap: an *empty* -wal beside a non-WAL header is
// a post-crash leftover that creates no companion, so a read-only open accepts it and writes nothing.
#[test]
fn a_read_only_open_accepts_an_empty_wal_beside_a_non_wal_header_and_creates_nothing() {
  let directory = scratch("read-only-empty-wal");
  let path = directory.join("empty.sqlite");
  drop(ToolLibrary::open(&path).expect("head library"));
  {
    let mut bytes = std::fs::read(&path).expect("read");
    bytes[18] = 1;
    bytes[19] = 1;
    std::fs::write(&path, &bytes).expect("header rewritten");
  }
  std::fs::write(directory.join("empty.sqlite-wal"), []).expect("empty log");
  let before = listing(&directory);

  let library = ToolLibrary::open_read_only(&path).expect("an empty log creates no companion");

  assert_eq!(library.tools().expect("tools").len(), 0);
  assert_eq!(listing(&directory), before);
  std::fs::remove_dir_all(&directory).ok();
}

// --- G-GEO-09: the destination ---

fn stored_tool(id: &str, destination: Option<cam_store::tools::ToolDestination>) -> StoredTool {
  StoredTool {
    geometry: ToolGeometry {
      id: id.to_owned(),
      name_format: "{Tool Type} ({Diameter|F}{Units Short})".to_owned(),
      tool_type: 0,
      units: UnitSystem::Mm,
      diameter: Some(Length::from_mm(6.35)),
      included_angle: None,
      flat_diameter: None,
      num_flutes: Some(2),
      flute_length: Some(Length::from_mm(20.0)),
      tip_radius: None,
      shank_diameter: None,
      overall_length: None,
      custom_attributes: None,
      tol_min: None,
      tol_max: None,
      destination,
    },
    cutting: cutting(&format!("{id}-cut"), 100.0, 1.5),
  }
}

#[test]
fn a_destination_is_stored_read_back_and_its_absence_reads_as_none() {
  let library = ToolLibrary::open_in_memory().expect("opens");
  let tool = stored_tool("G1", Some(cam_store::tools::ToolDestination::Paint));
  library.save_tool(&tool).expect("saves");
  let read = library.geometry("G1").expect("reads").expect("present");
  assert_eq!(read.destination, Some(cam_store::tools::ToolDestination::Paint));

  let plain = stored_tool("G2", None);
  library.save_tool(&plain).expect("saves");
  let read = library.geometry("G2").expect("reads").expect("present");
  assert_eq!(
    read.destination, None,
    "a tool without a destination reads as none, never a silent default"
  );
}

#[test]
fn changing_a_destination_touches_neither_geometry_nor_feeds() {
  let library = ToolLibrary::open_in_memory().expect("opens");
  let mut tool = stored_tool("G1", Some(cam_store::tools::ToolDestination::Isolation));
  library.save_tool(&tool).expect("saves");
  let before = library.geometry("G1").expect("reads").expect("present");

  tool.geometry.destination = Some(cam_store::tools::ToolDestination::Cutout);
  library.save_tool(&tool).expect("saves");
  let after = library.geometry("G1").expect("reads").expect("present");

  assert_eq!(after.destination, Some(cam_store::tools::ToolDestination::Cutout));
  assert_eq!(after.diameter, before.diameter);
  assert_eq!(after.num_flutes, before.num_flutes);
  assert_eq!(after.tip_radius, before.tip_radius);
  assert_eq!(after.included_angle, before.included_angle);
  let feeds_before = library.cutting_data(&format!("G1-cut")).expect("reads").expect("present");
  let feeds_after = library.cutting_data("G1-cut").expect("reads").expect("present");
  assert_eq!(feeds_after, feeds_before, "the feeds are untouched");
}

#[test]
fn the_library_orders_by_destination_with_the_destinationless_last() {
  let library = ToolLibrary::open_in_memory().expect("opens");
  // The ids deliberately disagree with the destination order, so id order cannot pass by accident.
  for (id, destination) in [
    ("A", None),
    ("B", Some(cam_store::tools::ToolDestination::Paint)),
    ("C", Some(cam_store::tools::ToolDestination::Isolation)),
    ("D", Some(cam_store::tools::ToolDestination::Paint)),
  ] {
    library.save_tool(&stored_tool(id, destination)).expect("saves");
  }
  let tools = library.tools().expect("reads");
  let order: Vec<(String, Option<cam_store::tools::ToolDestination>)> = tools
    .iter()
    .map(|tool| (tool.geometry.id.clone(), tool.geometry.destination))
    .collect();
  assert_eq!(
    order,
    vec![
      ("C".to_owned(), Some(cam_store::tools::ToolDestination::Isolation)),
      ("B".to_owned(), Some(cam_store::tools::ToolDestination::Paint)),
      ("D".to_owned(), Some(cam_store::tools::ToolDestination::Paint)),
      ("A".to_owned(), None),
    ],
    "the library groups by destination, and a tool without one is reported last as such"
  );
}
