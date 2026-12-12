//! Assembling imported contours into a fresh document.
//!
//! Importing never mutates a document (D-M3-9): the caller gets a new one, or none at all.

use std::collections::HashSet;

use cam_geom::{transform, Bounds, Vec2};
use cam_model::{Board, Document, Entity, EntityKind, Layer, LayerRole, Provenance, Side};
use cam_units::Length;

use crate::naming;
use crate::{ImportError, Imported};

/// How far the imported geometry is placed from the job's bottom-left corner, in millimetres.
///
/// A cut path flush with the stock edge is a cut path that runs off the machine, so the import
/// leaves a margin and says where the geometry went.
pub const PLACEMENT_MARGIN: f64 = 10.0;

/// Build a document from an import.
///
/// The job is the imported bounding box plus [`PLACEMENT_MARGIN`] on each side, and the geometry is
/// translated so its bounds start at `(PLACEMENT_MARGIN, PLACEMENT_MARGIN)`. Layers become `L1..Ln`
/// and entities `E1..En` in the source order; when `single_layer` is given, every contour lands in
/// one layer with that name.
///
/// Role and side default to the legacy heuristic (first layer `Outline`, others `Keepout`, all
/// `Both`) unless assigned explicitly via [`into_document_with`].
pub fn into_document(
  imported: &Imported,
  single_layer: Option<&str>,
) -> Result<Document, ImportError> {
  into_document_with(imported, single_layer, None, None)
}

/// Build a document from an import, assigning an explicit layer role and/or side.
///
/// When `role` or `side` is provided, it applies to every imported layer/group; otherwise the
/// legacy heuristic is used (first layer `Outline`, others `Keepout`, all `Both`).
pub fn into_document_with(
  imported: &Imported,
  single_layer: Option<&str>,
  role: Option<LayerRole>,
  side: Option<Side>,
) -> Result<Document, ImportError> {
  let format = imported.format.name();
  let (bounds, offset) = placement(imported, format)?;

  let mut board = Board::default_board();
  board.width = Length::from_mm(bounds.width() + 2.0 * PLACEMENT_MARGIN);
  board.height = Length::from_mm(bounds.height() + 2.0 * PLACEMENT_MARGIN);

  let mut document = Document::new(board);
  append_imported_layers(&mut document, imported, single_layer, role, side, offset)?;
  Ok(document)
}

/// Import into an existing document, appending the imported layers and their entities.
///
/// The imported geometry is translated so its bounds start at
/// `(PLACEMENT_MARGIN, PLACEMENT_MARGIN)`, the same placement rule as [`into_document`]. The new
/// layers and entities are appended after the existing ones; nothing already in the document is
/// mutated, renamed or reordered. Layer ids and entity ids are unique across the whole resulting
/// document, and layer names are disambiguated against the names already in the document by
/// comparing each existing layer's effective name (the name validation enforces).
pub fn import_into_document(
  document: &mut Document,
  imported: &Imported,
  single_layer: Option<&str>,
) -> Result<(), ImportError> {
  import_into_document_with(document, imported, single_layer, None, None)
}

/// Import into an existing document, assigning an explicit layer role and/or side.
///
/// See [`import_into_document`] for the merge contract and [`into_document_with`] for the role/side
/// rules.
pub fn import_into_document_with(
  document: &mut Document,
  imported: &Imported,
  single_layer: Option<&str>,
  role: Option<LayerRole>,
  side: Option<Side>,
) -> Result<(), ImportError> {
  let format = imported.format.name();
  let (_bounds, offset) = placement(imported, format)?;
  append_imported_layers(document, imported, single_layer, role, side, offset)
}

/// Merge a parsed document into an existing one, appending its layers and their entities.
///
/// The counterpart of [`import_into_document`] for a document some other importer already
/// composed (for example [`crate::import_folder`]). The source layers and entities are appended
/// after the target's, in the source's order; nothing already in the target is mutated, renamed or
/// reordered, and the target's board is left alone — a merge grows a project, it does not move it.
///
/// Layer ids and entity ids are unique across the whole resulting document. Layer names are
/// disambiguated against the names already in the document by comparing each existing layer's
/// effective name (the name validation enforces), through the one naming rule in [`crate::naming`].
/// Provenance travels with each layer and entity unchanged.
///
/// A validation failure leaves the target exactly as it was: the appended layers are dropped again
/// before the error is returned.
pub fn merge_into_document(target: &mut Document, source: Document) -> Result<(), ImportError> {
  let mut used_ids: HashSet<String> = target.layers.iter().map(|l| l.id.clone()).collect();
  let mut used_names: HashSet<String> = target
    .layers
    .iter()
    .map(|l| l.effective_name().to_owned())
    .collect();
  let used_entity_ids: HashSet<String> = target.entities().map(|e| e.id.clone()).collect();
  let mut entity_number: usize = 1;

  let mut new_layers: Vec<Layer> = Vec::with_capacity(source.layers.len());
  for (index, mut layer) in source.layers.into_iter().enumerate() {
    layer.id = safe_unique_layer_id(&layer.id, index, &used_ids);
    used_ids.insert(layer.id.clone());
    let base_name = layer.effective_name().to_owned();
    let name = naming::unique_layer_name(&base_name, &used_names);
    used_names.insert(name.clone());
    layer.name = name;
    for entity in &mut layer.entities {
      entity.id = next_entity_id(&mut entity_number, &used_entity_ids);
    }
    new_layers.push(layer);
  }

  let start = target.layers.len();
  target.layers.extend(new_layers);
  if let Err(error) = target.validate() {
    target.layers.truncate(start);
    return Err(ImportError::parse_plain("document", error.to_string()));
  }
  Ok(())
}

fn placement(imported: &Imported, format: &'static str) -> Result<(Bounds, Vec2), ImportError> {
  let mut bounds = Bounds::empty();
  for layer in &imported.layers {
    for contour in &layer.contours {
      bounds = bounds.union(contour.bounds());
    }
  }
  if bounds.is_empty() {
    return Err(ImportError::NothingImported {
      format,
      reason: "no contour produced bounds".to_string(),
    });
  }

  let offset = Vec2::new(
    PLACEMENT_MARGIN - bounds.min.x,
    PLACEMENT_MARGIN - bounds.min.y,
  );
  Ok((bounds, offset))
}

fn append_imported_layers(
  document: &mut Document,
  imported: &Imported,
  single_layer: Option<&str>,
  role: Option<LayerRole>,
  side: Option<Side>,
  offset: Vec2,
) -> Result<(), ImportError> {
  let format = imported.format.name();

  let source_stem = imported
    .source_name
    .as_deref()
    .map(naming::file_stem_name)
    .filter(|name| !name.is_empty());

  let groups: Vec<(String, Vec<cam_geom::Contour>)> = match single_layer {
    Some(name) => vec![(
      name.to_string(),
      imported
        .layers
        .iter()
        .flat_map(|layer| layer.contours.clone())
        .collect(),
    )],
    None => imported
      .layers
      .iter()
      .map(|layer| (layer.name.clone(), layer.contours.clone()))
      .collect(),
  };

  if let Some(explicit_role) = role {
    if matches!(explicit_role, LayerRole::Drill) {
      return Err(ImportError::parse_plain(
        format,
        "cannot assign the drill role to imported DXF/SVG contour geometry; \
         drill layers hold only drill and slot entities",
      ));
    }
    if !matches!(explicit_role, LayerRole::Keepout) && groups.len() > 1 {
      return Err(ImportError::parse_plain(
        format,
        "cannot assign one non-keepout role to multiple imported layers; \
         use --layer to import a single layer or import layers separately",
      ));
    }
  }

  let mut used_ids: HashSet<String> = document.layers.iter().map(|l| l.id.clone()).collect();
  let mut used_names: HashSet<String> = document
    .layers
    .iter()
    .map(|l| l.effective_name().to_owned())
    .collect();
  let used_entity_ids: HashSet<String> = document.entities().map(|e| e.id.clone()).collect();
  let mut entity_number: usize = 1;

  let mut new_layers: Vec<Layer> = Vec::new();
  for (index, (name, contours)) in groups.into_iter().enumerate() {
    let assigned_role = role.unwrap_or(if index == 0 {
      LayerRole::Outline
    } else {
      LayerRole::Keepout
    });
    let assigned_side = side.unwrap_or(Side::Both);
    let layer_id = safe_unique_layer_id(&name, index, &used_ids);
    used_ids.insert(layer_id.clone());
    let base_name = if let Some(explicit) = single_layer {
      explicit.to_string()
    } else if let Some(stem) = &source_stem {
      stem.clone()
    } else {
      name.clone()
    };
    let layer_name = naming::unique_layer_name(&base_name, &used_names);
    used_names.insert(layer_name.clone());
    let mut layer = Layer {
      id: layer_id,
      name: layer_name,
      role: assigned_role,
      side: assigned_side,
      color: "#000000".to_owned(),
      visible: true,
      apertures: Vec::new(),
      entities: Vec::new(),
      source: Provenance {
        format: Some(imported.format.name().to_owned()),
        ..Provenance::default()
      },
    };
    for contour in contours {
      let contour = transform::translate(&contour, offset)
        .map_err(|error| ImportError::parse_plain(format, error.to_string()))?;
      layer.entities.push(Entity {
        id: next_entity_id(&mut entity_number, &used_entity_ids),
        kind: EntityKind::Contour { contour },
        source: Provenance {
          format: Some(imported.format.name().to_owned()),
          ..Provenance::default()
        },
      });
    }
    if !layer.entities.is_empty() {
      new_layers.push(layer);
    }
  }

  let start = document.layers.len();
  document.layers.extend(new_layers);
  if let Err(error) = document.validate() {
    document.layers.truncate(start);
    return Err(ImportError::parse_plain(format, error.to_string()));
  }
  Ok(())
}

fn next_entity_id(counter: &mut usize, used: &HashSet<String>) -> String {
  loop {
    let id = format!("E{counter}");
    *counter += 1;
    if !used.contains(&id) {
      return id;
    }
  }
}

/// Produce a layer id that is safe for terminal/stream output and unique in the document.
///
/// Imported group names are untrusted: control characters are stripped (terminal injection),
/// surrounding whitespace is trimmed (export/DXF readers reject it), and an empty or colliding
/// result falls back to a generated `L{n}`-style id so ids never repeat.
fn safe_unique_layer_id(name: &str, index: usize, used: &HashSet<String>) -> String {
  let sanitized: String = name.chars().filter(|ch| !ch.is_control()).collect();
  let trimmed = sanitized.trim();
  let base = if trimmed.is_empty() {
    format!("L{}", index + 1)
  } else {
    trimmed.to_string()
  };
  if !used.contains(&base) {
    return base;
  }
  let fallback = format!("L{}", index + 1);
  if !used.contains(&fallback) {
    return fallback;
  }
  let mut suffix = 2usize;
  loop {
    let candidate = format!("{fallback}_{suffix}");
    if !used.contains(&candidate) {
      return candidate;
    }
    suffix += 1;
  }
}
