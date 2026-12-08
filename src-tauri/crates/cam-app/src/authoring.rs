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
//! The kind each operation consumes is the same pairing `generate` resolves geometry through, not a
//! second list: `Isolation` and `Cutout` cut contours, `Drilling` drills holes. An operation with no
//! strategy — clearing, paint, panelize — is refused here rather than published as a toolpath
//! generation could only fail on later.
//!
//! # Nothing is defaulted
//!
//! The id, the name, the tool number and the operation all come from the caller. There is no
//! fallback name, no first-tool default and no operation chosen on the caller's behalf, for the
//! reason [`Command::AddToolpath`] gives: a value the app invented is a value nobody chose.

use cam_model::{Document, EntityKind, Operation, Toolpath};

use crate::{AppState, Command, CommandError};

/// One request to author a toolpath from a selection.
#[derive(Clone, Debug, PartialEq)]
pub struct AddToolpathRequest {
  /// Identifier for the new toolpath; it must be free.
  pub toolpath_id: String,
  /// Display name, as the toolpath list shows it. Must not be blank.
  pub name: String,
  /// Entities the toolpath is computed from; at least one, and each must carry the operation.
  pub entity_ids: Vec<String>,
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
  check_selection(
    app.document(),
    &request.toolpath_id,
    &request.entity_ids,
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
    entity_ids: request.entity_ids,
    tool_id: request.tool_id,
    tool_number: request.tool_number,
    operation: request.operation,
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
  fn matches(&self, kind: &EntityKind) -> bool {
    match self {
      Self::Contour => kind.as_contour().is_some(),
      Self::DrillHole => kind.as_drill().is_some(),
    }
  }
}

/// Refuse a selection this operation cannot be computed from.
///
/// The order is fixed so the message is too: something to cut, then the first id the document does
/// not hold, then the first entity of the wrong kind. Every refusal names the toolpath and the
/// entity it is about.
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
      return Err(AuthoringError::WrongEntityKind {
        toolpath_id: toolpath_id.to_owned(),
        entity_id: entity_id.clone(),
        expected: consumes.expected(),
        found: kind_name(&entity.kind),
      });
    }
  }
  Ok(())
}

/// The entity kind an operation consumes, or the operation's name and the reason nothing authors it.
///
/// The pairing is the one [`crate::generate`] resolves geometry through; the reasons for the three it
/// has no strategy for are that module's own, so the two refusals agree.
fn consumes(operation: &Operation) -> Result<Consumes, (&'static str, &'static str)> {
  match operation {
    Operation::Isolation(_) | Operation::Cutout(_) => Ok(Consumes::Contour),
    Operation::Drilling(_) => Ok(Consumes::DrillHole),
    Operation::NonCopperClear(_) => Err((
      "NonCopperClear",
      "cam-ops exposes clearing as a fill pipeline, and the document records the copper to \
       protect, not the region to clear",
    )),
    Operation::Paint(_) => Err(("Paint", "cam-ops has no solder-mask paint strategy to call")),
    Operation::Panelize(_) => Err((
      "Panelize",
      "panelizing is outside the workflow this app serves",
    )),
  }
}

/// How the message names an entity kind the operation could not use.
fn kind_name(kind: &EntityKind) -> &'static str {
  match kind {
    EntityKind::Contour { .. } => "contour",
    EntityKind::Drill { .. } => "drill hole",
    EntityKind::Slot { .. } => "slot",
  }
}
