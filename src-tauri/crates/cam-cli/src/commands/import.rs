use std::path::PathBuf;

use cam_model::{LayerRole, Side};

use crate::{number, option_value, Failure};

/// Everything `cam-cli import`'s command line holds, parsed and nothing more.
///
/// The scripted `import` command hands its tokens to this same parser (M10 invariant 1), so a flag
/// means one thing in both places.
#[derive(Default)]
pub(crate) struct ImportArgs {
  pub(crate) input: Option<PathBuf>,
  pub(crate) out: Option<PathBuf>,
  pub(crate) layer: Option<String>,
  pub(crate) role: Option<LayerRole>,
  pub(crate) side: Option<Side>,
  pub(crate) options: cam_import::ImportOptions,
}

/// `cam-cli import <input>`: import DXF or SVG into a new document.
pub fn run(rest: &[String]) -> Result<(), Failure> {
  let args = import_args(rest)?;
  let imported = read_import(&args)?;
  let input = args
    .input
    .as_ref()
    .expect("read_import required the input path");
  let document =
    cam_import::into_document_with(&imported, args.layer.as_deref(), args.role, args.side)
      .map_err(|error| Failure::input(format!("{}: {error}", input.display())))?;

  if let Some(path) = &args.out {
    cam_store::document::save_document(path, &document)
      .map_err(|error| Failure::input(format!("{}: {error}", path.display())))?;
    eprintln!(
      "wrote {} layer(s), {} entity(ies) to {}",
      document.layers.len(),
      document.entities().count(),
      path.display()
    );
  }

  print!("{}", imported.report.render());
  Ok(())
}

/// Parse `import <input> [--out --layer --role --side --tolerance]`.
pub(crate) fn import_args(rest: &[String]) -> Result<ImportArgs, Failure> {
  let mut args = ImportArgs::default();

  let mut index = 0;
  while index < rest.len() {
    match rest[index].as_str() {
      "--out" => {
        args.out = Some(PathBuf::from(option_value(rest, index, "--out")?));
        index += 2;
      }
      "--layer" => {
        args.layer = Some(option_value(rest, index, "--layer")?.to_string());
        index += 2;
      }
      "--role" => {
        let value = option_value(rest, index, "--role")?;
        args.role = Some(parse_role(value)?);
        index += 2;
      }
      "--side" => {
        let value = option_value(rest, index, "--side")?;
        args.side = Some(parse_side(value)?);
        index += 2;
      }
      "--tolerance" => {
        args.options.tolerance = number(rest, index, "--tolerance")?;
        index += 2;
      }
      other if other.starts_with('-') => {
        return Err(Failure::input(format!("unknown import option {other:?}")));
      }
      other => {
        if args.input.is_some() {
          return Err(Failure::input("import takes exactly one input file"));
        }
        args.input = Some(PathBuf::from(other));
        index += 1;
      }
    }
  }

  Ok(args)
}

/// Read and parse the input file `args` names, or refuse naming what is missing or bad.
///
/// Shared by the subcommand and the script so both read one file one way (M10 invariant 1).
pub(crate) fn read_import(args: &ImportArgs) -> Result<cam_import::Imported, Failure> {
  let input = args
    .input
    .as_ref()
    .ok_or_else(|| Failure::input("import requires an input file"))?;
  if args.options.tolerance <= 0.0 {
    return Err(Failure::input(
      "--tolerance must be a positive length in mm",
    ));
  }
  cam_import::import_path(input, &args.options)
    .map_err(|error| Failure::input(format!("{}: {error}", input.display())))
}

fn parse_role(value: &str) -> Result<LayerRole, Failure> {
  let role = match value {
    "copper_top" | "copper-top" => LayerRole::CopperTop,
    "copper_bottom" | "copper-bottom" => LayerRole::CopperBottom,
    "mask" => LayerRole::Mask,
    "silk" => LayerRole::Silk,
    "outline" => LayerRole::Outline,
    "drill" => LayerRole::Drill,
    "keepout" => LayerRole::Keepout,
    _ => {
      return Err(Failure::input(format!(
        "unknown --role {value:?}; expected copper_top, copper_bottom, mask, silk, outline, drill, or keepout"
      )))
    }
  };
  Ok(role)
}

fn parse_side(value: &str) -> Result<Side, Failure> {
  let side = match value {
    "top" => Side::Top,
    "bottom" => Side::Bottom,
    "both" => Side::Both,
    _ => {
      return Err(Failure::input(format!(
        "unknown --side {value:?}; expected top, bottom, or both"
      )))
    }
  };
  Ok(side)
}
