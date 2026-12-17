//! The post-processor catalog and the choice that makes one current (148 T2, S4 · G-EXP-05).
//!
//! # The catalog is the crate's dialects plus the data dir's files
//!
//! A `.pp` copied into the app's data directory appears in the window's selector without its path
//! being typed anywhere: the `list_posts` command walks the one directory the app already keeps
//! `settings.json`, `recents.json` and `tools.sqlite` in and lists every `.pp` it finds, by file
//! name, beside the dialects [`cam_post`] embeds. The embedded ones come first — they are the
//! out-of-the-box choice — and the files follow in file-name order, so the list never depends on
//! directory-read order.
//!
//! An invalid `.pp` is **listed too**, named by its file: the criterion's refusal happens when the
//! file is chosen, not when it is listed, and a selector that hid broken files would leave the
//! operator wondering where their post went.
//!
//! # The choice is validated before it is made current
//!
//! `select_post` reads the chosen entry and hands it to `parse_post` **before** anything is
//! stored. A dialect that cannot parse is refused with the code and message form the program
//! commands use — `post_invalid`, `<path>: <reason>` — and the current post, in the runtime and in
//! the one settings file every preference already uses, stays exactly as it was. A valid choice is
//! stored through that same file write, so the next window opens on it.
//!
//! The embedded dialects are addressed by their `builtin:` id (`cam_post::BUILTIN_PATH_PREFIX`),
//! and the program commands resolve that address back to the embedded text (`program.rs`), so
//! choosing a built-in post needs no file on disk. A `builtin:` id that names nothing is refused
//! like any other unusable choice, naming the id.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use cam_post::parse_post;

use crate::{write_settings, AppRuntime, CommandErrorDto, SettingsDto};

/// What the post-choice command needs: the catalog entry the selector chose, verbatim.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PostSelectRequest {
  /// The chosen entry's `path`: a `.pp` file path, or a `builtin:` id.
  pub path: String,
}

/// One post the selector lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostCatalogEntryDto {
  /// The name the selector shows: the dialect's own `POST_NAME` when the file parses, the file
  /// name when it does not, so a broken file is still offered and still nameable.
  pub name: String,
  /// How the selector addresses the post: a `.pp` file path, or a `builtin:` id.
  pub path: String,
  /// True for the posts the crate embeds, false for the data dir's files.
  pub builtin: bool,
}

/// The catalog the selector lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PostCatalogDto {
  /// Payload schema tag.
  pub schema: String,
  /// The posts: the embedded ones first, then the data dir's files by name.
  pub posts: Vec<PostCatalogEntryDto>,
}

/// The payload schema tag of every catalog answer.
const CATALOG_SCHEMA: &str = "cam-post-catalog@1";

/// List the posts the selector offers: the crate's embedded dialects, then every `.pp` in the
/// app's data directory, by file name.
///
/// Listing reads nothing but names and dialect headers, and never creates the directory it reads:
/// a read command that made the data dir exist would be a write in disguise.
pub fn list_posts_impl(runtime: &AppRuntime) -> Result<PostCatalogDto, CommandErrorDto> {
  let mut posts = builtin_entries();
  let data_dir = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?
    .data_dir
    .clone();
  if let Some(dir) = data_dir {
    posts.extend(data_dir_posts(&dir)?);
  }
  Ok(PostCatalogDto {
    schema: CATALOG_SCHEMA.to_owned(),
    posts,
  })
}

/// The embedded dialects, in the crate's own order, named as each dialect names itself.
fn builtin_entries() -> Vec<PostCatalogEntryDto> {
  cam_post::BUILTIN_POSTS
    .iter()
    .map(|(id, text)| PostCatalogEntryDto {
      name: parse_post(text)
        .map(|post| post.post_name)
        .unwrap_or_else(|_| (*id).to_owned()),
      path: format!("{}{id}", cam_post::BUILTIN_PATH_PREFIX),
      builtin: true,
    })
    .collect()
}

/// Every `.pp` in `dir`, sorted by file name.
///
/// An absent directory lists nothing — a first run has no data dir yet and that is not an error.
/// Another failure to read the directory is a refusal, not silence: a selector that quietly
/// showed fewer posts than the operator copied would be lying about what is on disk. A file that
/// cannot be read, or that does not parse, is still listed, named by its file.
fn data_dir_posts(dir: &Path) -> Result<Vec<PostCatalogEntryDto>, CommandErrorDto> {
  let read = fs::read_dir(dir);
  if let Err(error) = &read {
    if error.kind() == std::io::ErrorKind::NotFound {
      return Ok(Vec::new());
    }
    return Err(CommandErrorDto::new(
      "posts_dir_unreadable",
      format!("{}: {error}", dir.display()),
    ));
  }
  let mut paths: Vec<PathBuf> = read
    .expect("the read succeeded or was refused")
    .filter_map(|entry| entry.ok())
    .map(|entry| entry.path())
    .filter(|path| {
      path.is_file()
        && path
          .extension()
          .map(|extension| extension.eq_ignore_ascii_case("pp"))
          .unwrap_or(false)
    })
    .collect();
  paths.sort();
  Ok(paths
    .iter()
    .map(|path| file_entry(path))
    .collect())
}

/// The catalog entry of one `.pp` file: its dialect's name when the file parses, its file name
/// when it does not.
fn file_entry(path: &Path) -> PostCatalogEntryDto {
  let file_name = path
    .file_name()
    .map(|name| name.to_string_lossy().into_owned())
    .unwrap_or_default();
  let name = fs::read_to_string(path)
    .ok()
    .and_then(|text| parse_post(&text).ok())
    .map(|post| post.post_name)
    .unwrap_or_else(|| file_name.clone());
  PostCatalogEntryDto {
    name,
    path: path.to_string_lossy().into_owned(),
    builtin: false,
  }
}

/// Validate the chosen post with `parse_post` and, only when it parses, make it the current one.
///
/// The refusal codes are the program commands' own — `post_unreadable` and `post_invalid`, each
/// naming the file — so the selector's refusal reads exactly like the one an export of the same
/// broken file would answer with. Nothing is stored before the parse succeeds: the runtime's
/// settings and the settings file on disk keep the previous post untouched.
pub fn select_post_impl(
  runtime: &AppRuntime,
  request: PostSelectRequest,
) -> Result<SettingsDto, CommandErrorDto> {
  let path = request.path;
  let text = match cam_post::builtin_post(&path) {
    Some(text) => text.to_owned(),
    None if path.starts_with(cam_post::BUILTIN_PATH_PREFIX) => {
      return Err(CommandErrorDto::new(
        "post_invalid",
        format!("{path} is not one of the built-in posts"),
      ));
    }
    None => {
      fs::read_to_string(&path).map_err(|error| {
        CommandErrorDto::new("post_unreadable", format!("{path}: {error}"))
      })?
    }
  };
  parse_post(&text).map_err(|error| {
    CommandErrorDto::new("post_invalid", format!("{path}: {error}"))
  })?;

  let mut state = runtime
    .0
    .lock()
    .map_err(|_| CommandErrorDto::state_poisoned())?;
  state.settings.post_processor_path = Some(path);
  // The same write every other preference goes through, so the choice is on disk the way the
  // theme is: whole, atomically, or not at all. A host with no data dir keeps the choice in the
  // runtime alone, exactly as the other settings writes do.
  if let Some(dir) = state.data_dir.clone() {
    write_settings(&dir, &state.settings)?;
  }
  Ok(state.settings.clone())
}
