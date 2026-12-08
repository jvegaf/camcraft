use std::collections::HashSet;
use std::path::Path;

/// The single place that decides an imported layer's name from a source file name: the file stem,
/// or the whole name when there is no stem. A missing name falls back to `"layer"` so a layer
/// always has a name. A single-file import and a folder import must not disagree, and both must
/// agree with `Layer::effective_name()`.
pub(crate) fn file_stem_name(file_name: &str) -> String {
  let stem = Path::new(file_name)
    .file_stem()
    .and_then(|s| s.to_str())
    .unwrap_or(file_name)
    .trim();
  if stem.is_empty() {
    "layer".to_string()
  } else {
    stem.to_string()
  }
}

/// The single place that decides a deterministic unique layer name: `base`, or `base (2)`,
/// `base (3)`, ... when `base` is taken. A single-file import and a folder import must not
/// disagree, and both must agree with `Layer::effective_name()`.
pub(crate) fn unique_layer_name(base: &str, used: &HashSet<String>) -> String {
  if !used.contains(base) {
    return base.to_string();
  }
  let mut suffix = 2usize;
  loop {
    let candidate = format!("{base} ({suffix})");
    if !used.contains(&candidate) {
      return candidate;
    }
    suffix += 1;
  }
}
