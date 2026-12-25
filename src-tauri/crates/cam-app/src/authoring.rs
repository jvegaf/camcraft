//! Authoring a toolpath: the guard on a selection, and the `cam_app` command each step applies.
//!
//! The shell's toolpath form and its inspector are the callers. Neither of them may write a
//! [`cam_model::Toolpath`] itself, and neither may go around the undo history, so every step here
//! ends in the command that owns that mutation ([`Command::AddToolpath`],
//! [`Command::SetToolpathOperation`], [`Command::SetToolpathName`],
//! [`Command::SetToolpathToolNumber`], [`Command::DeleteToolpath`]). The document keeps one source of
//! truth and one undo stack; this module adds the refusal the commands cannot make.
//!
//! # Refusing before the document does
//!
//! [`Document::validate`] refuses a toolpath whose entities cannot carry its operation, but it says
//! so late and generically (`OpenContourNotCuttable`), and it cannot say which kind the operation
//! needed — a {contour} is not a hole only because the entity is not closed. Authoring refuses
//! first, naming the entity and both kinds in the voice [`crate::generate`] uses, so the caller
//! learns what to select instead of what was wrong with the result.
//!
//! The kind each operation consumes is the one table [`OPERATION_REQUIREMENTS`] holds, so the guard
//! and the list `cam_context` publishes read the same pairing: `Isolation`, `NonCopperClear`,
//! `Cutout` and `Panelize` cut contours, `Drilling` drills holes. The one operation with no strategy
//! at all — `Paint` — is refused here rather than published as a toolpath generation could only fail
//! on later.
//!
//! Drilling accepts a drill hole only, while the model still *loads* a legacy hole stored as a
//! closed contour (`check_drill_geometry`): lenient loading, strict authoring and strict generation
//! is deliberate, so the two layers disagree on purpose and neither is a bug in the other.
//!
//! # What a cutting operation needs
//!
//! Cutting needs a *closed* contour, not merely a contour: an open vector has no interior to offset
//! and the model refuses it as `OpenContourNotCuttable`, so the guard refuses it first and says why.
//!
//! # A layer the tool may not enter
//!
//! The owning layer's role decides whether the geometry is a machining source at all, and the model
//! owns that answer: [`cam_model::LayerRole::is_machinable`] refuses `Keepout` — "areas the tool must
//! not enter" — and the printed roles `Silk` and `Mask`, and accepts the rest, `Outline` included
//! because `cutout` follows the board edge to cut the board out.
//! This module asks the model's method instead of deciding for itself which roles a toolpath may
//! consume.
//!
//! # One rule, published
//!
//! The pairing of an operation with the kind of entity it consumes is one table,
//! [`OPERATION_REQUIREMENTS`], and it lives here because the guard is what enforces it. Two
//! consumers read that table: `check_selection` refuses a selection the operation cannot be
//! computed from, and [`authorable_operations_for_layer`] answers what a layer can carry, which
//! `cam_context` publishes per layer so the panel offers only the operations the object provides.
//! The panel keeps no copy of the rule; an agreement test drives every row of the table against the
//! guard in both directions, so the two cannot drift apart without a test failing.
//!
//! # Nothing is defaulted
//!
//! The id, the name, the tool number and the operation all come from the caller. There is no
//! fallback name, no first-tool default and no operation chosen on the caller's behalf, for the
//! reason [`Command::AddToolpath`] gives: a value the app invented is a value nobody chose.

use cam_model::{Document, EntityKind, Layer, LayerRole, Operation, Toolpath};

use crate::{AppState, Command, CommandError};

/// One request to author a toolpath from a selection.
#[derive(Clone, Debug, PartialEq)]
pub struct AddToolpathRequest {
  /// Identifier for the new toolpath; it must be free.
  pub toolpath_id: String,
  /// Display name, as the toolpath list shows it. Must not be blank.
  pub name: String,
  /// Entities the toolpath is computed from; at least one, and each must carry the operation.
  ///
  /// Exactly one of `entity_ids` and `layer_id` addresses the selection: this one names entities
  /// (the CLI and its tests use it), the other names a layer whose entities are resolved here.
  pub entity_ids: Option<Vec<String>>,
  /// Layer whose whole geometry the toolpath is computed from, as an alternative to naming
  /// entities.
  ///
  /// A PCB toolpath addresses a layer, not individual traces: isolating top copper isolates the
  /// layer. The layer resolves to all of its entities and the same guard checks each of them.
  pub layer_id: Option<String>,
  /// Stable tool library identity (geometry id), when bound.
  pub tool_id: Option<String>,
  /// Tool number, matched against the tool library at generation time.
  pub tool_number: u32,
  /// The operation and its parameters.
  pub operation: Operation,
}

/// Why a toolpath could not be authored.
///
/// The geometry refusals carry the same words and the same structure as
/// [`crate::GenerateError`]'s, so a refusal at authoring time and a refusal at generation time read
/// as one voice: which toolpath, which entity, what was found and what was needed.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum AuthoringError {
  /// The document holds no toolpath with that identifier.
  #[error("toolpath {toolpath_id:?} is not in the document")]
  UnknownToolpath {
    /// The identifier that was asked for.
    toolpath_id: String,
  },
  /// The request names no entity, so there is nothing to compute the toolpath from.
  #[error("toolpath {toolpath_id:?} was given nothing to cut: the selection is empty")]
  EmptySelection {
    /// The toolpath being authored.
    toolpath_id: String,
  },
  /// An id in the selection is not in the document.
  #[error("toolpath {toolpath_id:?} cites entity {entity_id:?}, which is not in the document")]
  UnknownEntity {
    /// The toolpath being authored.
    toolpath_id: String,
    /// The identifier that did not resolve.
    entity_id: String,
  },
  /// An entity in the selection is not the kind the operation consumes.
  #[error("toolpath {toolpath_id:?} cites entity {entity_id:?}, which is a {found}, not a {expected}")]
  WrongEntityKind {
    /// The toolpath being authored.
    toolpath_id: String,
    /// The identifier that resolved to the wrong kind.
    entity_id: String,
    /// What the operation needed: `contour` or `drill hole`.
    expected: &'static str,
    /// What the entity actually is, as the message names it.
    found: &'static str,
  },
  /// A cutting operation was given a contour that is not closed.
  #[error(
    "toolpath {toolpath_id:?} cannot cut entity {entity_id:?}: it is an open contour, and cutting \
     needs a closed contour"
  )]
  OpenContourNotCuttable {
    /// The toolpath being authored.
    toolpath_id: String,
    /// The identifier that resolved to the open contour.
    entity_id: String,
  },
  /// The entity sits on a layer whose role the model says the tool must not enter.
  #[error(
    "toolpath {toolpath_id:?} cannot machine entity {entity_id:?}: it is on layer {layer_id:?}, \
     whose role {role} the tool must not enter"
  )]
  UnmachinableLayer {
    /// The toolpath being authored.
    toolpath_id: String,
    /// The identifier that resolved to geometry on that layer.
    entity_id: String,
    /// The layer holding the entity.
    layer_id: String,
    /// The role, in the model's own word for it.
    role: &'static str,
  },
  /// The request named both a layer and explicit entities, so the selection is ambiguous.
  #[error(
    "toolpath {toolpath_id:?} was given both a layer and explicit entities: name one, not both"
  )]
  AmbiguousSelection {
    /// The toolpath being authored.
    toolpath_id: String,
  },
  /// The request named neither a layer nor explicit entities, so there is nothing to select.
  #[error("toolpath {toolpath_id:?} was given no selection: name a layer or explicit entities")]
  MissingSelection {
    /// The toolpath being authored.
    toolpath_id: String,
  },
  /// The layer id in the request is not in the document.
  #[error("toolpath {toolpath_id:?} cites layer {layer_id:?}, which is not in the document")]
  UnknownLayer {
    /// The toolpath being authored.
    toolpath_id: String,
    /// The layer identifier that did not resolve.
    layer_id: String,
  },
  /// The operation has no strategy to author a toolpath for.
  #[error(
    "toolpath {toolpath_id:?} uses {operation}, which cannot be authored here: {reason}"
  )]
  UnsupportedOperation {
    /// The toolpath being authored.
    toolpath_id: String,
    /// The operation variant, as the message names it.
    operation: &'static str,
    /// Why it cannot be authored here.
    reason: &'static str,
  },
  /// The command that applies the mutation refused it; nothing was written.
  #[error(transparent)]
  Command(#[from] CommandError),
}

/// Add a toolpath over `entity_ids`, refusing a selection the operation cannot be computed from.
///
/// The guard runs before the command, so a wrong selection is refused with the entity and its kind
/// instead of a model complaint about the resulting document. The command itself still owns the
/// mutation: the id must be free, the document must validate, and the add is one undo step.
pub fn add_toolpath(app: &mut AppState, request: AddToolpathRequest) -> Result<(), AuthoringError> {
  let entity_ids = resolve_selection(
    app.document(),
    &request.toolpath_id,
    request.entity_ids.as_deref(),
    request.layer_id.as_deref(),
    &request.operation,
  )?;
  check_selection(
    app.document(),
    &request.toolpath_id,
    &entity_ids,
    &request.operation,
  )?;
  // A blank row is a toolpath nobody can pick out, and the rename command already refuses to
  // create one; the add must not create it either.
  if request.name.trim().is_empty() {
    return Err(CommandError::EmptyToolpathName.into());
  }
  app.execute(Command::AddToolpath {
    toolpath_id: request.toolpath_id,
    name: request.name,
    entity_ids,
    tool_id: request.tool_id,
    tool_number: request.tool_number,
    operation: request.operation,
  })?;
  Ok(())
}

/// Resolve the request's one addressing mode to the entities the toolpath is computed from.
///
/// Exactly one mode is legal: both is ambiguous, neither selects nothing. A layer resolves to all of
/// its entities, in the layer's order; the guard then checks each of them exactly as it checks
/// entities the caller named. An empty layer resolves to an empty selection, which the guard
/// already refuses in its own words.
///
/// A layer-addressed non-copper clearing whose layer contributed entities also cites the
/// document's [`LayerRole::Outline`] contours alongside that layer, in document order and
/// deduplicated by id, via [`append_outline_for_clearing`]. An empty layer stays an empty selection
/// without the outline, so the guard's empty-selection refusal fires rather than turning a cleared
/// layer into an outline-only clearing. An explicit `entity_ids` selection stays exactly what the
/// caller named.
fn resolve_selection(
  document: &Document,
  toolpath_id: &str,
  entity_ids: Option<&[String]>,
  layer_id: Option<&str>,
  operation: &Operation,
) -> Result<Vec<String>, AuthoringError> {
  match (entity_ids, layer_id) {
    (Some(_), Some(_)) => Err(AuthoringError::AmbiguousSelection {
      toolpath_id: toolpath_id.to_owned(),
    }),
    (None, None) => Err(AuthoringError::MissingSelection {
      toolpath_id: toolpath_id.to_owned(),
    }),
    (Some(entity_ids), None) => Ok(entity_ids.to_vec()),
    (None, Some(layer_id)) => {
      let layer = document
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .ok_or_else(|| AuthoringError::UnknownLayer {
          toolpath_id: toolpath_id.to_owned(),
          layer_id: layer_id.to_owned(),
        })?;
      let mut selection: Vec<String> =
        layer.entities.iter().map(|entity| entity.id.clone()).collect();
      if !selection.is_empty() && matches!(operation, Operation::NonCopperClear(_)) {
        append_outline_for_clearing(document, &mut selection);
      }
      Ok(selection)
    }
  }
}

/// Cite the document's [`LayerRole::Outline`] contours alongside a layer-addressed non-copper clear.
///
/// [`crate::ncc`] separates cited contours by layer role to derive the board interior from the
/// outline; without one it falls back to the plain board rectangle, which cannot be chained closed
/// on stroke-derived boards. This is the same selection `cam-cli ncc` cites (`copper_top` +
/// `outline`). Deduplicating by id keeps the outline itself a legal layer selection.
fn append_outline_for_clearing(document: &Document, selection: &mut Vec<String>) {
  for layer in document
    .layers
    .iter()
    .filter(|layer| layer.role == LayerRole::Outline)
  {
    for entity in &layer.entities {
      if !selection.contains(&entity.id) {
        selection.push(entity.id.clone());
      }
    }
  }
}

/// Re-point an existing toolpath at a different selection, keeping everything else it carries.
///
/// The two addressing modes are the ones [`add_toolpath`] accepts — explicit entities or a layer
/// whose entities are resolved here — so a re-point is addressed exactly the way the toolpath was
/// authored in the first place. Only `entity_ids` changes: the id, the name, the tool and the
/// operation are the toolpath's own and a geometry edit cannot rename the object or renumber its tool.
///
/// The new selection runs the same [`check_selection`] authoring runs, against the operation the
/// toolpath already carries, so a re-point the guard refuses leaves the toolpath exactly as it was —
/// the command never runs and no undo step is recorded.
pub fn set_toolpath_selection(
  app: &mut AppState,
  toolpath_id: &str,
  entity_ids: Option<&[String]>,
  layer_id: Option<&str>,
) -> Result<(), AuthoringError> {
  // The toolpath is resolved first, the way every other toolpath step resolves its target, so an id
  // the document does not hold is refused by name rather than by a complaint about the selection.
  let operation = find_toolpath(app.document(), toolpath_id)?.operation.clone();
  let selection = resolve_selection(app.document(), toolpath_id, entity_ids, layer_id, &operation)?;
  check_selection(app.document(), toolpath_id, &selection, &operation)?;
  app.execute(Command::SetToolpathSelection {
    toolpath_id: toolpath_id.to_owned(),
    entity_ids: selection,
  })?;
  Ok(())
}

/// Replace one toolpath's operation, refusing one its own selection cannot carry.
///
/// The selection is the one already stored on the toolpath: the caller renames the operation, never
/// the geometry, so the guard checks the geometry the document already holds.
pub fn set_toolpath_operation(
  app: &mut AppState,
  toolpath_id: &str,
  operation: Operation,
) -> Result<(), AuthoringError> {
  let entity_ids = find_toolpath(app.document(), toolpath_id)?.entity_ids.clone();
  check_selection(app.document(), toolpath_id, &entity_ids, &operation)?;
  app.execute(Command::SetToolpathOperation {
    toolpath_id: toolpath_id.to_owned(),
    operation,
  })?;
  Ok(())
}

/// Rename one toolpath. An absent id or a blank name is refused; neither writes anything.
pub fn set_toolpath_name(
  app: &mut AppState,
  toolpath_id: &str,
  name: &str,
) -> Result<(), AuthoringError> {
  find_toolpath(app.document(), toolpath_id)?;
  app.execute(Command::SetToolpathName {
    toolpath_id: toolpath_id.to_owned(),
    name: name.to_owned(),
  })?;
  Ok(())
}

/// Rebind one toolpath to another tool number (and library identity, when the caller has one).
///
/// The number is not checked against the tool library here, for the reason
/// [`Command::SetToolpathToolNumber`] gives: the library is read at generation time, where a number
/// nothing carries is refused by name.
pub fn set_toolpath_tool(
  app: &mut AppState,
  toolpath_id: &str,
  tool_id: Option<String>,
  tool_number: u32,
) -> Result<(), AuthoringError> {
  find_toolpath(app.document(), toolpath_id)?;
  app.execute(Command::SetToolpathToolNumber {
    toolpath_id: toolpath_id.to_owned(),
    tool_id,
    tool_number,
  })?;
  Ok(())
}

/// Remove one toolpath from the document, leaving its geometry alone.
pub fn delete_toolpath(app: &mut AppState, toolpath_id: &str) -> Result<(), AuthoringError> {
  find_toolpath(app.document(), toolpath_id)?;
  app.execute(Command::DeleteToolpath {
    toolpath_id: toolpath_id.to_owned(),
  })?;
  Ok(())
}

/// The toolpath an authoring step targets, refused by name when the document does not hold it.
fn find_toolpath<'a>(
  document: &'a Document,
  toolpath_id: &str,
) -> Result<&'a Toolpath, AuthoringError> {
  document
    .toolpaths
    .iter()
    .find(|toolpath| toolpath.id == toolpath_id)
    .ok_or_else(|| AuthoringError::UnknownToolpath {
      toolpath_id: toolpath_id.to_owned(),
    })
}

/// The entity kind an operation consumes.
#[derive(Clone, Copy)]
enum Consumes {
  Contour,
  DrillHole,
}

impl Consumes {
  /// How the message names what the operation needed.
  fn expected(&self) -> &'static str {
    match self {
      Self::Contour => "contour",
      Self::DrillHole => "drill hole",
    }
  }

  /// Whether an entity kind carries it.
  ///
  /// Cutting needs a closed contour: an open vector has no interior to offset, which is the rule
  /// the model states in `OpenContourNotCuttable` and `generate` resolves through.
  ///
  /// Drilling takes a drill hole and nothing else, and the closed contour the model still *loads* as
  /// a legacy hole (`check_drill_geometry`) is deliberately not authorable here: loading old data
  /// stays lenient while authoring new data stays strict, so this asymmetry is not to be "fixed".
  fn matches(&self, kind: &EntityKind) -> bool {
    match self {
      Self::Contour => kind
        .as_contour()
        .is_some_and(cam_geom::Contour::is_closed),
      Self::DrillHole => kind.as_drill().is_some(),
    }
  }
}

/// Refuse a selection this operation cannot be computed from.
///
/// The order is fixed so the message is too: something to cut, then the first id the document does
/// not hold, then the first entity of the wrong kind, then the first entity on a layer the model
/// says the tool must not enter. Every refusal names the toolpath and the entity it is about.
fn check_selection(
  document: &Document,
  toolpath_id: &str,
  entity_ids: &[String],
  operation: &Operation,
) -> Result<(), AuthoringError> {
  let consumes = consumes(operation).map_err(|(operation, reason)| {
    AuthoringError::UnsupportedOperation {
      toolpath_id: toolpath_id.to_owned(),
      operation,
      reason,
    }
  })?;
  if entity_ids.is_empty() {
    return Err(AuthoringError::EmptySelection {
      toolpath_id: toolpath_id.to_owned(),
    });
  }
  for entity_id in entity_ids {
    let entity =
      document
        .entity(entity_id)
        .ok_or_else(|| AuthoringError::UnknownEntity {
          toolpath_id: toolpath_id.to_owned(),
          entity_id: entity_id.clone(),
        })?;
    if !consumes.matches(&entity.kind) {
      // An open contour is a contour, so the kind refusal alone would read "a contour, not a
      // contour"; the operation's need is that it be closed, so the refusal says that.
      let open_contour = matches!(consumes, Consumes::Contour)
        && matches!(&entity.kind, EntityKind::Contour { .. });
      if open_contour {
        return Err(AuthoringError::OpenContourNotCuttable {
          toolpath_id: toolpath_id.to_owned(),
          entity_id: entity_id.clone(),
        });
      }
      return Err(AuthoringError::WrongEntityKind {
        toolpath_id: toolpath_id.to_owned(),
        entity_id: entity_id.clone(),
        expected: consumes.expected(),
        found: kind_name(&entity.kind),
      });
    }
    // A layer owns every entity the document holds, so a missing layer is the same refusal as a
    // missing entity rather than a selection the guard would otherwise pass unchecked.
    let Some(layer) = owning_layer(document, entity_id) else {
      return Err(AuthoringError::UnknownEntity {
        toolpath_id: toolpath_id.to_owned(),
        entity_id: entity_id.clone(),
      });
    };
    if !layer.role.is_machinable() {
      return Err(AuthoringError::UnmachinableLayer {
        toolpath_id: toolpath_id.to_owned(),
        entity_id: entity_id.clone(),
        layer_id: layer.id.clone(),
        role: layer.role.label(),
      });
    }
  }
  Ok(())
}

/// The layer holding `entity_id`.
fn owning_layer<'a>(document: &'a Document, entity_id: &str) -> Option<&'a Layer> {
  document
    .layers
    .iter()
    .find(|layer| layer.entities.iter().any(|entity| entity.id == entity_id))
}

/// The row each operation occupies, written once.
///
/// `consumes` and `operation_row` are generated from this list. Four rows consume the same
/// entity kind (isolation, non-copper clearing, cutout and panelize all cut contours), so an arm
/// wired to a sibling row still compiles and still agrees with the guard: what catches that is the
/// test in `tests/toolpath_authoring.rs` that holds each resolved row against the variant's own
/// serde tag, never a word written beside the row.
///
/// The list is exhaustive over [`Operation`] apart from the one operation with no strategy at all
/// ([`Operation::Paint`], refused below): a variant the list does not name leaves the match
/// non-exhaustive, and an entry the model does not have is a compile error too. The table stays the
/// one published source: [`authorable_operations_for_layer`] projects it for `cam_context`, so the
/// guard and the published matrix cannot disagree about what an operation needs.
macro_rules! operation_rows {
  ($($variant:ident => $row:ident),* $(,)?) => {
    /// The matrix row `operation` occupies, or `None` for an operation with no strategy at all.
    ///
    /// The pairing is public so a test can hold it against the variant's own serde tag: four rows
    /// consume the same entity kind, so a variant wired to a sibling row would otherwise compile
    /// and agree with the guard.
    pub fn operation_row(operation: &Operation) -> Option<&'static OperationRequirement> {
      match operation {
        $(Operation::$variant(_) => Some(&$row),)*
        Operation::Paint(_) => None,
      }
    }

    fn consumes(operation: &Operation) -> Result<Consumes, (&'static str, &'static str)> {
      operation_row(operation).map(|row| row.consumes).ok_or((
        // The reason is [`crate::generate`]'s own, so the two refusals agree.
        "Paint",
        "cam-ops has no solder-mask paint strategy to call",
      ))
    }
  };
}

/// What one authorable operation needs from the object it consumes.
///
/// This is a row of the published matrix: `check_selection` reads it, `cam_context` publishes the
/// rows a layer satisfies, and neither decides the pairing on its own.
#[derive(Clone, Copy)]
pub struct OperationRequirement {
  /// The operation's serde tag — the word the model writes as `kind` and the word the panel keys its
  /// form on: `isolation`, `non_copper_clear`, `cutout`, `drilling`.
  pub operation: &'static str,
  /// The kind each entity the operation is computed from must carry.
  consumes: Consumes,
}

impl OperationRequirement {
  /// Whether one entity carries what the operation consumes.
  ///
  /// Cutting needs a closed contour, because an open vector has no interior to offset; drilling takes
  /// a drill hole and nothing else. Both are the rules `check_selection` applies (the private
  /// `Consumes` test), not a second reading of them.
  pub fn accepts(&self, kind: &EntityKind) -> bool {
    self.consumes.matches(kind)
  }

  /// Whether `layer`, taken whole as the selection, can carry this operation.
  ///
  /// The three conditions are the guard's own: the role is one the model lets a tool into
  /// ([`cam_model::LayerRole::is_machinable`]), the layer holds geometry, and every entity in it
  /// carries what the operation consumes. "Carries" is `Consumes::matches`, not a bare kind
  /// comparison: a contour carries cutting only when it is **closed**, so an open contour keeps
  /// `isolation` and `cutout` away from its layer. A layer-addressed toolpath resolves to all of the
  /// layer's entities, so one entity of another kind makes the guard refuse the whole selection and
  /// this answer stays false.
  pub fn can_carry(&self, layer: &Layer) -> bool {
    layer.role.is_machinable()
      && !layer.entities.is_empty()
      && layer.entities.iter().all(|entity| self.accepts(&entity.kind))
  }
}

/// The `isolation` row of [`OPERATION_REQUIREMENTS`].
///
/// The rows are named so `consumes` can answer with the row itself: an operation that a future
/// author adds to the table is referenced by its own row, never looked up again by tag.
const ISOLATION: OperationRequirement = OperationRequirement {
  operation: "isolation",
  consumes: Consumes::Contour,
};

/// The `non_copper_clear` row of [`OPERATION_REQUIREMENTS`].
const NON_COPPER_CLEAR: OperationRequirement = OperationRequirement {
  operation: "non_copper_clear",
  consumes: Consumes::Contour,
};

/// The `cutout` row of [`OPERATION_REQUIREMENTS`].
const CUTOUT: OperationRequirement = OperationRequirement {
  operation: "cutout",
  consumes: Consumes::Contour,
};

/// The `drilling` row of [`OPERATION_REQUIREMENTS`].
const DRILLING: OperationRequirement = OperationRequirement {
  operation: "drilling",
  consumes: Consumes::DrillHole,
};

/// The `panelize` row of [`OPERATION_REQUIREMENTS`] (O21, S18).
///
/// A panel copies contours: the cited contours are what the grid replicates, so it consumes what the
/// cutting operations consume, and [`crate::generate`] routes a copy per grid cell.
const PANELIZE: OperationRequirement = OperationRequirement {
  operation: "panelize",
  consumes: Consumes::Contour,
};

operation_rows![
  Isolation => ISOLATION,
  NonCopperClear => NON_COPPER_CLEAR,
  Cutout => CUTOUT,
  Drilling => DRILLING,
  Panelize => PANELIZE,
];

/// Every operation authoring can compute, and the entity kind each one consumes.
///
/// This is the one table: `consumes` answers the guard with its rows, and
/// [`authorable_operations_for_layer`] projects it onto a layer for `cam_context` to publish. A row
/// is a claim the guard already enforces — no operation appears here that `check_selection` would
/// refuse, and the agreement test in `tests/toolpath_authoring.rs` proves that over every role, every
/// entity kind and every row.
///
/// The operations the table does not name have no strategy at all ([`Operation::Paint`]), so they
/// are refused rather than published as enableable.
///
/// Clearing consumes contours like isolation does: a clearing toolpath cites the copper contours it
/// protects and the outline that bounds the board, and [`crate::ncc`] separates them by layer role.
pub const OPERATION_REQUIREMENTS: &[OperationRequirement] =
  &[ISOLATION, NON_COPPER_CLEAR, CUTOUT, DRILLING, PANELIZE];

/// The operations `layer` can carry, in the matrix's order, named by their serde tags.
///
/// `cam_context` publishes this per layer and the panel's creation selector offers exactly it, so an
/// operation the layer's role or entity kinds cannot serve is not offered at all. The guard stays the
/// backstop: a request that reaches a command anyway is refused in the same words as before.
pub fn authorable_operations_for_layer(layer: &Layer) -> Vec<&'static str> {
  OPERATION_REQUIREMENTS
    .iter()
    .filter(|requirement| requirement.can_carry(layer))
    .map(|requirement| requirement.operation)
    .collect()
}

/// How the message names an entity kind the operation could not use.
fn kind_name(kind: &EntityKind) -> &'static str {
  match kind {
    EntityKind::Contour { .. } => "contour",
    EntityKind::Drill { .. } => "drill hole",
    EntityKind::Slot { .. } => "slot",
  }
}
