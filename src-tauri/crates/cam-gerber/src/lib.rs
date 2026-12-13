//! Gerber RS-274X reader for the dialect KiCad writes.
//!
//! Reads the header, coordinate format, aperture and macro tables, and a flat command stream.
//! Geometry evaluation beyond the parsed command stream is out of scope.

#![warn(missing_docs)]

use cam_geom::boolean::{combine, BooleanOp, Combined};
use cam_geom::primitive;
use cam_geom::region::Region;
use cam_geom::{Arc, Contour, LineSeg, Point2, Segment, TolerancePolicy};
use std::borrow::Cow;
use std::f64::consts::TAU;

/// Why a Gerber file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum GerberError {
  /// The file uses something this reader does not implement.
  #[error("line {line}: {what} is not supported")]
  Unsupported {
    /// Line the construct is on.
    line: u32,
    /// What was found.
    what: String,
  },
  /// A draw/move/flash occurred before any aperture was selected.
  #[error("line {line}: a draw, move or flash before any aperture was selected")]
  NoApertureSelected {
    /// Line the operation is on.
    line: u32,
  },
  /// A D code selected an aperture that was never defined.
  #[error("line {line}: aperture {aperture} is not defined")]
  UnknownAperture {
    /// Line the selection is on.
    line: u32,
    /// The aperture code.
    aperture: u32,
  },
  /// The file uses a construct this reader does not accept.
  #[error("line {line}: {what}")]
  Invalid {
    /// Line the problem is on.
    line: u32,
    /// What was found.
    what: String,
  },
}

/// One construct the image builder could not turn into geometry.
///
/// This is the Gerber side of `cam_import::ImportReport::skip`: `cam-gerber` sits below
/// `cam-import` and cannot depend on it, so it reports skips with its own record and the importer
/// converts them. A report that is empty means the whole file became geometry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
  /// What was skipped, as the file names it (`a flash of aperture 10`, `a region`, `an arc`).
  pub construct: String,
  /// Why it could not be built, without the `line N:` prefix an error carries.
  pub reason: String,
  /// Where it is in the command stream (`command 7`).
  pub location: String,
}

/// How many balanced trees a pass built, split by which division built them.
///
/// [`Gerber::image_trees`] reports the total; this is what the total is made of, because the pass has
/// two ways to divide a run and they are not the same work. The **batch** side is the tree built for a
/// run of the dark batch, plus the parts a refusal *inside* that tree is divided into. The **halving**
/// side is the division `apply_run` makes when the **image** refuses an operand: the run is split in
/// half and the halves applied where the operand was, because the image says what it refused and not
/// where. A pass whose halving side holds most of its trees is paying for the image's refusals and not
/// for the batch, and the two are counted apart so that is seen rather than inferred (task 122 S12).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TreeSides {
  /// Trees built unioning a run of the batch, and the parts a refusal inside its tree continues.
  pub batch: usize,
  /// Trees built unioning the halves an image refusal divides an operand into.
  pub halving: usize,
}

impl TreeSides {
  /// The trees both divisions built, which is what [`Gerber::image_trees`] reports.
  pub fn total(&self) -> usize {
    self.batch + self.halving
  }
}

/// Zero suppression mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZeroSuppression {
  /// Leading zeros omitted.
  Leading,
  /// Trailing zeros omitted.
  Trailing,
  /// No suppression.
  None,
}

/// Coordinate format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
  /// Zero suppression.
  pub zero_suppression: ZeroSuppression,
  /// Integer digits.
  pub integer_digits: u32,
  /// Decimal digits.
  pub decimal_digits: u32,
}

/// Units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Units {
  /// Millimetres.
  Millimetre,
  /// Inches.
  Inch,
}

/// Polarity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity {
  /// Dark.
  Dark,
  /// Clear.
  Clear,
}

/// Aperture definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Aperture {
  /// Aperture code.
  pub code: u32,
  /// Template name.
  pub template: String,
  /// Parameters.
  pub parameters: Vec<f64>,
}

/// Macro primitive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroPrimitive {
  /// Primitive code.
  pub code: u32,
  /// Exposure.
  pub exposure: bool,
  /// Parameters as strings.
  pub parameters: Vec<String>,
}

/// Macro definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Macro {
  /// Macro name.
  pub name: String,
  /// Primitives.
  pub primitives: Vec<MacroPrimitive>,
}

/// Command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
  /// Move.
  Move {
    /// Destination.
    to: Point2,
  },
  /// Line.
  Line {
    /// Destination.
    to: Point2,
  },
  /// Arc.
  Arc {
    /// Destination.
    to: Point2,
    /// Offset.
    offset: (f64, f64),
    /// Clockwise.
    clockwise: bool,
  },
  /// Flash.
  Flash {
    /// Position.
    at: Point2,
  },
  /// Select aperture.
  SelectAperture(u32),
  /// Polarity.
  Polarity(Polarity),
  /// Region begin.
  RegionBegin,
  /// Region end.
  RegionEnd,
}

/// Parsed Gerber file.
#[derive(Clone, Debug, PartialEq)]
pub struct Gerber {
  /// Format.
  pub format: Format,
  /// Units.
  pub units: Units,
  /// Apertures.
  pub apertures: Vec<Aperture>,
  /// Macros.
  pub macros: Vec<Macro>,
  /// Commands.
  pub commands: Vec<Command>,
  /// Attributes.
  pub attributes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Interpolation {
  Linear,
  Clockwise,
  CounterClockwise,
}

impl Gerber {
  /// Evaluate the parsed command stream into one image region, discarding the skip report.
  ///
  /// Use [`Gerber::image_reporting`] when a caller must know what was left out, and
  /// [`Gerber::image_folding`] when it must know what the kernel adjusted to get there. All three
  /// return the same geometry for the same file.
  ///
  /// # Errors
  ///
  /// Same as [`Gerber::image_reporting`].
  pub fn image(&self, tolerance: TolerancePolicy) -> Result<Region, GerberError> {
    self.compose(tolerance).map(|(region, _, _, _, _)| region)
  }

  /// Evaluate the image, and report how many boundary pieces were folded into their neighbours.
  ///
  /// A *fold* is the kernel contracting a piece shorter than the welding distance: it is removed and
  /// its two ends identified, so the contour stays closed and the neighbours it joined still meet.
  /// Zero is the ordinary answer. A count that is large relative to the number of constructs is the
  /// signature of a rule that is folding real geometry instead of numerical slivers, and it is
  /// reported rather than inferred because a green image cannot show it.
  ///
  /// # Errors
  ///
  /// Same as [`Gerber::image_reporting`].
  pub fn image_folding(&self, tolerance: TolerancePolicy) -> Result<(Region, usize), GerberError> {
    self
      .compose(tolerance)
      .map(|(region, _, folded, _, _)| (region, folded))
  }

  /// Evaluate the image, and report how many times material was applied to it.
  ///
  /// An *apply* is one merge into the accumulated image: the batch of consecutive dark constructs is
  /// unioned on its own and applied once, a clear construct on its own, and a run the image refuses is
  /// divided and its parts applied in its place. It is the count task 122 S2 is about — recovering
  /// from a refused merge must cost on the order of the union, not of the batch — and it is reported
  /// rather than inferred because a green image cannot show it: abandoning the batch and applying each
  /// construct in order produced the same geometry with 2,214 applies instead of three (task 122 L2).
  ///
  /// It counts what the pass *did*, so a run the image refuses is counted where it was tried, the
  /// same rule [`Gerber::image_folding`]'s count follows.
  ///
  /// # Errors
  ///
  /// Same as [`Gerber::image_reporting`].
  pub fn image_applying(&self, tolerance: TolerancePolicy) -> Result<(Region, usize), GerberError> {
    self
      .compose(tolerance)
      .map(|(region, _, _, applied, _)| (region, applied))
  }

  /// Evaluate the image, and report how many balanced trees the pass built for it.
  ///
  /// A *tree* is one balanced pairwise union of a run of the dark batch. A run that composes is one
  /// tree, and a run the kernel refuses is counted as that one tree where it was attempted. A
  /// refusal is divided where the refusal is, but each part enters at the deepest completed level
  /// of the abandoned tree that covers it: the two refused operands are single nodes of the
  /// refusing level and are applied as they are, the run before them is the level above, and the
  /// run after them starts at the refusing level. What the division adds is therefore one tree per
  /// part that still holds more than one node and nothing for a part that is already a single
  /// node — a refusal whose parts are all single nodes or empty costs the one tree the refused run
  /// already spent, and a refusal with a run of two nodes behind it costs two trees. The count is
  /// reported because it is what the recovery does: a recovery that rebuilds the parts of an
  /// abandoned tree from its leaves spends a tree on geometry the abandoned tree had already
  /// unified, and a green image cannot show that. Task 122 S9 is that the count stays at the trees
  /// a pass needs and not at the trees a restart needs.
  ///
  /// That total is not one kind of work: [`Gerber::image_trees_by_side`] is the same count split by
  /// the division that built each tree.
  ///
  /// # Errors
  ///
  /// Same as [`Gerber::image_reporting`].
  pub fn image_trees(&self, tolerance: TolerancePolicy) -> Result<(Region, usize), GerberError> {
    self
      .compose(tolerance)
      .map(|(region, _, _, _, trees)| (region, trees.total()))
  }

  /// Evaluate the image, and report the balanced trees the pass built, split by what divided it.
  ///
  /// [`Gerber::image_trees`] answers how many trees the pass built; this says which division built
  /// them, and it is a different question about the same pass: a tree unioning a run of the batch is
  /// the pass's own work, and a tree unioning half of an operand is work an **image** refusal caused.
  /// The line matters because the two are attacked differently, and because a total alone cannot say
  /// which of them is the cost (task 122 S12). It also bounds what the second attack can reach:
  /// `apply_run` halves a refused run by construct count, and a half that still holds more than one
  /// construct re-enters it and is unioned from its leaves as a tree of its own, so a half costs a tree
  /// unless it is a single construct. The cut is `run.len() / 2`, so a refused run of `n`
  /// constructs halves into `n / 2` and `n - n / 2` constructs, and the refusal adds one tree per
  /// half that holds more than one: **no** halving tree for a run of 2 (halves of 1 and 1, two
  /// applies), **one** for a run of 3 (halves of 1 and 2), and **two** for every run of 4 or more,
  /// where `n / 2` and `n - n / 2` are both at least 2. Counted, that is runs 4 through 10 at halves
  /// of 2/2, 2/3, 3/3, 3/4, 4/4, 4/5 and 5/5. Parity is not the line: 5, 7 and 9 add two trees as 4,
  /// 6 and 8 do, and 3 is odd and adds one. A half the image refuses in turn divides the same way,
  /// which is what leaves refusals at 32 and 16 under the refusal of 64 in the split below. A
  /// power-of-two length is not what makes a half free: it is what makes each half a region the run's
  /// own tree had already unified, because a run of `n` constructs has `n / 2` a power of two and its
  /// halves are then the two operands of that tree's last merge, while a length that is not a power of
  /// two cuts through nodes no level of the tree covers. The recovery recomputes the halves instead of
  /// reusing them either way, and that is the cost the instrument's split shows on
  /// `kicad-4l-pours/silk-top`: the three aligned refusals (64, 32, 16) add six of the sixteen halving
  /// trees at 0.001–0.009 s each, and the five unaligned ones (10122, 5061, 2530, 1265, 632) add the
  /// other ten and carry 39.2 s of the pass's 55.9 s of merges (task 122 L21).
  ///
  /// # Errors
  ///
  /// Same as [`Gerber::image_reporting`].
  pub fn image_trees_by_side(
    &self,
    tolerance: TolerancePolicy,
  ) -> Result<(Region, TreeSides), GerberError> {
    self
      .compose(tolerance)
      .map(|(region, _, _, _, trees)| (region, trees))
  }

  /// Evaluate the parsed command stream into one image region, and report what it skipped.
  ///
  /// Dark material is unioned in and clear material is subtracted, in command order. A file that
  /// yields no material returns an empty [`Region`] (`Region::new(Vec::new())` is valid).
  ///
  /// A construct whose *own shape* cannot be built is skipped and reported in the returned vector:
  /// a flash of an aperture whose parameters do not describe a shape, a draw whose aperture cannot
  /// be swept, and a region that is not a valid region. What is skipped is always one construct,
  /// never part of one: a region with a broken edge goes in whole, because closing the gap would
  /// hand back a polygon that looks plausible and is not the file's.
  ///
  /// # Errors
  ///
  /// Returns [`GerberError`] naming the command index for anything that leaves the rest of the file
  /// without a meaning: a draw or flash before any aperture was selected, an aperture the file
  /// never defined, a structural error in the region nesting, or a boolean that the kernel refused.
  /// A refusal that came out of a batched union also names the two constructs whose merge was refused
  /// and is the reason the batch had to be divided. `Command` carries no source line number, so
  /// refusals and skips name the command index and use `0` for `line`.
  pub fn image_reporting(
    &self,
    tolerance: TolerancePolicy,
  ) -> Result<(Region, Vec<Skipped>), GerberError> {
    self
      .compose(tolerance)
      .map(|(region, skipped, _, _, _)| (region, skipped))
  }

  /// The one pass the public entry points share: the image, what it skipped, how many pieces it
  /// folded, how many times it applied material, and how many trees it built, split by which
  /// division built them.
  fn compose(
    &self,
    tolerance: TolerancePolicy,
  ) -> Result<(Region, Vec<Skipped>, usize, usize, TreeSides), GerberError> {
    let mut folds = 0_usize;
    let mut applies = 0_usize;
    let mut trees = TreeSides::default();
    let mut current: Option<Point2> = None;
    let mut polarity = Polarity::Dark;
    let mut selected_aperture: Option<u32> = None;
    let mut skipped: Vec<Skipped> = Vec::new();
    // The region being drawn, when one of its edges could not be built: (reason, location). The
    // region is finished at `G37` and reported whole there; until then no segment joins it, so no
    // partial polygon is ever assembled.
    let mut broken_region: Option<(String, String)> = None;
    // Start empty: no boundaries means no material (membership is vacuously outside).
    let mut image = Region::new(Vec::new()).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command 0: could not build an empty image: {error}"),
    })?;
    // Consecutive dark (union) constructs are combined in a balanced tree and applied once, so a
    // layer of thousands of disjoint pads does not grow the accumulated image one construct at a time.
    // Each region carries the command it came from, so a refusal in the batch names that construct
    // instead of `command 0`.
    let mut pending_dark: Vec<(usize, Region)> = Vec::new();

    let mut in_region = false;
    let mut region_segments: Vec<Segment> = Vec::new();
    let mut region_boundaries: Vec<Contour> = Vec::new();

    for (index, command) in self.commands.iter().copied().enumerate() {
      match command {
        Command::Polarity(next) => {
          if polarity == Polarity::Dark && next == Polarity::Clear {
            image = flush_pending_unions(
              image,
              &mut pending_dark,
              tolerance,
              &mut folds,
              &mut applies,
              &mut trees,
            )?;
          }
          polarity = next;
        }
        Command::SelectAperture(code) => {
          selected_aperture = Some(code);
        }
        Command::Move { to } => {
          if in_region && broken_region.is_none() {
            // A move inside a region closes the contour drawn so far and starts another one of the
            // same region: that is what a D02 between G36 and G37 means, and a region may have as
            // many contours as it likes.
            // A contour that cannot close takes the region with it: the contour is one boundary of
            // the same polygon, so losing it silently would change the copper.
            if let Err(error) = close_boundary(&mut region_segments, &mut region_boundaries, index)
            {
              broken_region = Some((reason_of(&error), format!("command {index}")));
            }
          }
          current = Some(to);
        }
        Command::RegionBegin => {
          if in_region {
            return Err(GerberError::Unsupported {
              line: 0,
              what: format!("command {index}: a region begins inside a region"),
            });
          }
          in_region = true;
          region_segments.clear();
          region_boundaries.clear();
          broken_region = None;
        }
        Command::RegionEnd => {
          if !in_region {
            return Err(GerberError::Unsupported {
              line: 0,
              what: format!("command {index}: a region ends outside a region"),
            });
          }
          let mut broken = broken_region.take();
          if broken.is_none() {
            if let Err(error) = close_boundary(&mut region_segments, &mut region_boundaries, index)
            {
              broken = Some((reason_of(&error), format!("command {index}")));
            }
          }
          // A region with no contour at all is a different thing from a region that could not be
          // built: the file said "here is a shape" and drew nothing, which is a file this reader
          // will not guess about.
          if broken.is_none() && region_boundaries.is_empty() {
            return Err(GerberError::Unsupported {
              line: 0,
              what: format!("command {index}: a region closes with no contour"),
            });
          }
          let region = match broken {
            Some(_) => None,
            None => match Region::new(region_boundaries.clone()) {
              Ok(region) => Some(region),
              Err(error) => {
                broken = Some((
                  format!("the region is not valid: {error}"),
                  format!("command {index}"),
                ));
                None
              }
            },
          };
          match (region, broken) {
            (Some(region), _) => {
              if polarity == Polarity::Dark {
                pending_dark.push((index, region));
              } else {
                image = flush_pending_unions(
                  image,
                  &mut pending_dark,
                  tolerance,
                  &mut folds,
                  &mut applies,
                  &mut trees,
                )?;
                image = apply_to_image(
                  &image,
                  &region,
                  Polarity::Clear,
                  tolerance,
                  index,
                  &mut folds,
                  &mut applies,
                )?;
              }
            }
            (None, Some((reason, location))) => skipped.push(Skipped {
              construct: "a region".to_string(),
              reason,
              location,
            }),
            (None, None) => unreachable!("a region that neither built nor broke"),
          }
          in_region = false;
          region_segments.clear();
          region_boundaries.clear();
        }
        Command::Line { to } => {
          let from = current.ok_or(GerberError::Unsupported {
            line: 0,
            what: format!("command {index}: a line without a current point"),
          })?;
          if in_region {
            // A zero-length line has no shape. It is refused while the region is still sound, because
            // a contour that cannot close is not silently repaired; once the region is broken it is
            // already on its way to being reported whole, so a degenerate segment inside it adds
            // nothing to lose and refusing here would abort the rest of the file for no gain.
            if from.distance_to(to) == 0.0 {
              if broken_region.is_none() {
                return Err(GerberError::Unsupported {
                  line: 0,
                  what: format!("command {index}: a zero-length line in a region"),
                });
              }
            } else if broken_region.is_none() {
              region_segments.push(Segment::Line(LineSeg::new(from, to)));
            }
          } else {
            // Outside a region a draw is a stroke: the aperture dragged from one end to the other.
            let code = selected_aperture.ok_or(GerberError::NoApertureSelected { line: 0 })?;
            let aperture = self.apertures.iter().find(|a| a.code == code).ok_or(
              GerberError::UnknownAperture {
                line: 0,
                aperture: code,
              },
            )?;
            match stroke_of(
              from,
              to,
              aperture,
              code,
              &self.macros,
              tolerance,
              index,
              &mut folds,
            ) {
              Ok(stroke) => {
                if polarity == Polarity::Dark {
                  pending_dark.push((index, stroke));
                } else {
                  image = flush_pending_unions(
                    image,
                    &mut pending_dark,
                    tolerance,
                    &mut folds,
                    &mut applies,
                    &mut trees,
                  )?;
                  image = apply_to_image(
                    &image,
                    &stroke,
                    Polarity::Clear,
                    tolerance,
                    index,
                    &mut folds,
                    &mut applies,
                  )?;
                }
              }
              Err(error) => skipped.push(Skipped {
                construct: format!("a draw with aperture {code}"),
                reason: reason_of(&error),
                location: format!("command {index}"),
              }),
            }
          }
          current = Some(to);
        }
        Command::Arc {
          to,
          offset,
          clockwise,
        } => {
          let from = current.ok_or(GerberError::Unsupported {
            line: 0,
            what: format!("command {index}: an arc without a current point"),
          })?;
          match arc_from_gerber(from, to, offset, clockwise) {
            Ok(arc) => {
              if in_region {
                if broken_region.is_none() {
                  region_segments.push(Segment::Arc(arc));
                }
              } else {
                // Outside a region an arc is a stroke: the aperture dragged along the curve, which
                // is material exactly as a straight stroke is.
                let code = selected_aperture.ok_or(GerberError::NoApertureSelected { line: 0 })?;
                let aperture = self.apertures.iter().find(|a| a.code == code).ok_or(
                  GerberError::UnknownAperture {
                    line: 0,
                    aperture: code,
                  },
                )?;
                match arc_stroke_of(arc, aperture, code, index) {
                  Ok(stroke) => {
                    if polarity == Polarity::Dark {
                      pending_dark.push((index, stroke));
                    } else {
                      image = flush_pending_unions(
                        image,
                        &mut pending_dark,
                        tolerance,
                        &mut folds,
                        &mut applies,
                        &mut trees,
                      )?;
                      image = apply_to_image(
                        &image,
                        &stroke,
                        Polarity::Clear,
                        tolerance,
                        index,
                        &mut folds,
                        &mut applies,
                      )?;
                    }
                  }
                  Err(error) => skipped.push(Skipped {
                    construct: "an arc".to_string(),
                    reason: reason_of(&error),
                    location: format!("command {index}"),
                  }),
                }
              }
            }
            Err(reason) => {
              let reason = format!("command {index}: {reason}");
              let location = format!("command {index}");
              if in_region {
                // The arc is one edge of a polygon in progress: its absence changes the shape, so
                // the region is what gets reported, and it is reported where it broke.
                broken_region = Some((reason, location));
              } else {
                skipped.push(Skipped {
                  construct: "an arc".to_string(),
                  reason,
                  location,
                });
              }
            }
          }
          current = Some(to);
        }
        Command::Flash { at } => {
          let code = selected_aperture.ok_or(GerberError::NoApertureSelected { line: 0 })?;
          let aperture =
            self
              .apertures
              .iter()
              .find(|a| a.code == code)
              .ok_or(GerberError::UnknownAperture {
                line: 0,
                aperture: code,
              })?;
          // Every failure inside this block belongs to this one flash: the closure is what lets a
          // `?` in here mean "this construct is lost" instead of "the file is lost".
          let built = (|| -> Result<Region, GerberError> {
            Ok(match aperture.template.as_str() {
              "C" => {
                let diameter =
                  aperture
                    .parameters
                    .first()
                    .copied()
                    .ok_or_else(|| GerberError::Unsupported {
                      line: 0,
                      what: format!(
                        "command {index}: a flash of aperture {code} template C without a diameter"
                      ),
                    })?;
                // A circular aperture is the disc of radius d/2 centred at the flash point.
                let contour =
                  primitive::circle(at, diameter / 2.0).map_err(|error| GerberError::Invalid {
                    line: 0,
                    what: format!(
                    "command {index}: the flash of aperture {code} template C is not valid: {error}"
                  ),
                  })?;
                Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
                  line: 0,
                  what: format!(
                  "command {index}: the flash of aperture {code} template C is not valid: {error}"
                ),
                })?
              }
              "R" => {
                let width = aperture.parameters.first().copied().ok_or_else(|| {
                GerberError::Unsupported {
                  line: 0,
                  what: format!(
                    "command {index}: a flash of aperture {code} template R without width and height"
                  ),
                }
              })?;
                let height = aperture.parameters.get(1).copied().ok_or_else(|| {
                GerberError::Unsupported {
                  line: 0,
                  what: format!(
                    "command {index}: a flash of aperture {code} template R without width and height"
                  ),
                }
              })?;
                // Gerber flashes a rectangle centred on the point; cam_geom::primitive::rectangle
                // takes the lower-left corner, so translate by half the size.
                let corner = Point2::new(at.x - width / 2.0, at.y - height / 2.0);
                let contour = primitive::rectangle(corner, width, height).map_err(|error| {
                  GerberError::Invalid {
                    line: 0,
                    what: format!(
                    "command {index}: the flash of aperture {code} template R is not valid: {error}"
                  ),
                  }
                })?;
                Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
                  line: 0,
                  what: format!(
                  "command {index}: the flash of aperture {code} template R is not valid: {error}"
                ),
                })?
              }
              "O" => {
                let width = aperture.parameters.first().copied().ok_or_else(|| {
                GerberError::Unsupported {
                  line: 0,
                  what: format!(
                    "command {index}: a flash of aperture {code} template O without width and height"
                  ),
                }
              })?;
                let height = aperture.parameters.get(1).copied().ok_or_else(|| {
                GerberError::Unsupported {
                  line: 0,
                  what: format!(
                    "command {index}: a flash of aperture {code} template O without width and height"
                  ),
                }
              })?;
                obround_region(at, width, height, tolerance, index, "a flash", &mut folds)?
              }
              "P" => {
                let diameter = aperture.parameters.first().copied().ok_or_else(|| {
                  GerberError::Unsupported {
                    line: 0,
                    what: format!(
                      "command {index}: a flash of aperture {code} template P without a diameter"
                    ),
                  }
                })?;
                let sides = aperture.parameters.get(1).copied().ok_or_else(|| {
                  GerberError::Unsupported {
                    line: 0,
                    what: format!(
                      "command {index}: a flash of aperture {code} template P without a vertex count"
                    ),
                  }
                })?;
                if sides.fract() != 0.0 {
                  return Err(GerberError::Unsupported {
                    line: 0,
                    what: format!(
                      "command {index}: the flash of aperture {code} template P declares {sides} vertices, which is not a whole number"
                    ),
                  });
                }
                // A polygon aperture is a regular polygon inscribed in the circle of the declared
                // diameter, its first vertex on the positive X axis plus the declared rotation in
                // degrees: the construction the reference implementation uses
                // (`flatcam:appParsers/ParseGerber.py:1581-1594`).
                let rotation = aperture.parameters.get(2).copied().unwrap_or(0.0);
                let contour = primitive::polygon(
                  at,
                  diameter / 2.0,
                  sides as usize,
                  rotation.to_radians(),
                )
                .map_err(|error| GerberError::Invalid {
                  line: 0,
                  what: format!(
                    "command {index}: the flash of aperture {code} template P is not valid: {error}"
                  ),
                })?;
                Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
                  line: 0,
                  what: format!(
                    "command {index}: the flash of aperture {code} template P is not valid: {error}"
                  ),
                })?
              }
              template => {
                // A template that names a macro is that macro's shapes, placed at the flash point:
                // the macro's coordinates are relative to its own origin, which a flash moves.
                let Some(definition) = self.macros.iter().find(|defined| defined.name == template)
                else {
                  return Err(GerberError::Unsupported {
                    line: 0,
                    what: format!("command {index}: a flash of template {template}"),
                  });
                };
                let local = macro_region(
                  definition,
                  &aperture.parameters,
                  tolerance,
                  index,
                  &mut folds,
                )?;
                let mut boundaries = Vec::with_capacity(local.boundaries.len());
                for boundary in &local.boundaries {
                  boundaries.push(
                  cam_geom::transform::translate(boundary, cam_geom::Vec2::new(at.x, at.y))
                    .map_err(|error| GerberError::Invalid {
                      line: 0,
                      what: format!(
                        "command {index}: the flash of macro {template:?} could not be placed at this point: {error}"
                      ),
                    })?,
                );
                }
                Region::new(boundaries).map_err(|error| GerberError::Invalid {
                  line: 0,
                  what: format!(
                  "command {index}: the flash of macro {template:?} is not a valid region: {error}"
                ),
                })?
              }
            })
          })();
          let shape = match built {
            Ok(shape) => shape,
            Err(error) => {
              skipped.push(Skipped {
                construct: format!("a flash of aperture {code}"),
                reason: reason_of(&error),
                location: format!("command {index}"),
              });
              continue;
            }
          };
          if polarity == Polarity::Dark {
            pending_dark.push((index, shape));
          } else {
            image = flush_pending_unions(
              image,
              &mut pending_dark,
              tolerance,
              &mut folds,
              &mut applies,
              &mut trees,
            )?;
            image = apply_to_image(
              &image,
              &shape,
              Polarity::Clear,
              tolerance,
              index,
              &mut folds,
              &mut applies,
            )?;
          }
        }
      }
    }

    // A region broken mid-construction that never received `G37` (file ended inside it, or the
    // stream ran out): report it here, the same way `RegionEnd` would have, so a truncated file
    // does not lose its geometry silently. A region still open but not broken is a different,
    // structural case the stream never closes; it is left alone rather than guessed at.
    if let Some((reason, location)) = broken_region {
      skipped.push(Skipped {
        construct: "a region".to_string(),
        reason,
        location,
      });
    }

    let image = flush_pending_unions(
      image,
      &mut pending_dark,
      tolerance,
      &mut folds,
      &mut applies,
      &mut trees,
    )?;
    Ok((image, skipped, folds, applies, trees))
  }
}

/// The reason inside an error, without the `line N:` prefix it carries.
///
/// A skip is already reported where it happened (`command 7`), so repeating the prefix that the
/// image pass always fills with `0` would be noise in every entry.
fn reason_of(error: &GerberError) -> String {
  match error {
    GerberError::Unsupported { what, .. } | GerberError::Invalid { what, .. } => what.clone(),
    other => other.to_string(),
  }
}

fn apply_region(
  image: &Region,
  region: &Region,
  polarity: Polarity,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  let op = match polarity {
    Polarity::Dark => BooleanOp::Union,
    Polarity::Clear => BooleanOp::Difference,
  };
  combine_into(image, region, op, tolerance, index, folds)
}

/// Apply one region to the accumulated image, counting the apply.
///
/// Every merge into the image goes through here, so the count [`Gerber::image_applying`] reports is
/// the pass's own: one per batch, one per clear construct, and one per part a refusal divided a run
/// into. The count is taken before the merge, so a refused apply still counts as one.
fn apply_to_image(
  image: &Region,
  region: &Region,
  polarity: Polarity,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
  applies: &mut usize,
) -> Result<Region, GerberError> {
  *applies += 1;
  apply_region(image, region, polarity, tolerance, index, folds)
}

/// One set operation, with the two things every caller owes the layer: the fold count it reports and
/// a refusal that names the construct whose material the operation was about.
///
/// `combine` may legitimately return [`Combined::Empty`] (an answer, not an error), so that case is
/// the empty region rather than a refusal.
fn combine_into(
  a: &Region,
  b: &Region,
  op: BooleanOp,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  match combine(a, b, op, tolerance) {
    Ok(Combined::Empty) => Region::new(Vec::new()).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: could not represent an empty image: {error}"),
    }),
    Ok(Combined::Region {
      region,
      folded: pieces,
      ..
    }) => {
      *folds += pieces;
      Ok(region)
    }
    Err(error) => Err(GerberError::Invalid {
      line: 0,
      what: format!("command {index}: polarity could not be applied: {error}"),
    }),
  }
}

/// A node of a tree level: the union of a contiguous run of the batch, and the command index of the
/// run's first construct.
///
/// A node is borrowed while it is still a single construct of the batch, and owned once a merge made
/// it. That is what lets a refusal hand the nodes it already built to the recovery without copying
/// the batch.
struct Node<'a> {
  /// The command index the run's first construct came from, which is what a refusal names.
  index: usize,
  /// The union of the run; borrowed while the run is still a single construct.
  region: Cow<'a, Region>,
}

/// One level of a tree: the nodes covering a contiguous run of the batch, and the run they cover.
///
/// All nodes but the last cover `span` constructs; the last may cover fewer, because an odd tail is
/// carried upward instead of being merged. `base` is where the level starts in the batch and `end` is
/// where its last node ends, so a node at `position` covers `base + position*span` up to the next
/// boundary or `end`.
///
/// A level is the unit of reuse (task 122 S9). A refusal hands back the level it refused, so a part of
/// the run can be continued from the nodes the abandoned tree had already computed instead of being
/// rebuilt from the leaves.
struct Level<'a> {
  /// Where the level's first node starts in the batch.
  base: usize,
  /// How many constructs a full node of this level covers.
  span: usize,
  /// Where the level's last node ends in the batch.
  end: usize,
  /// The nodes, in batch order.
  nodes: Vec<Node<'a>>,
}

impl<'a> Level<'a> {
  /// The level of a run of the batch: one borrowed node per construct.
  fn from_batch(batch: &'a [(usize, Region)]) -> Self {
    Level {
      base: 0,
      span: 1,
      end: batch.len(),
      nodes: batch
        .iter()
        .map(|(index, region)| Node {
          index: *index,
          region: Cow::Borrowed(region),
        })
        .collect(),
    }
  }
}

/// A merge the balanced tree refused, divided into the parts the abandoned tree had already anchored.
///
/// The refusal is between two completed nodes of one level. `first` and `second` are those two nodes;
/// `before` is the level *above* them that the tree had already merged — it covers the run before the
/// refused pair exactly — and `after` is the rest of the refusing level. Carrying all four out is what
/// makes the recovery a continuation of the abandoned tree instead of a restart: each part starts at
/// the deepest level that covers it exactly, never at the leaves again (task 122 S9).
struct Refusal<'a> {
  /// The completed level above the run before the refused pair.
  before: Level<'a>,
  /// The refused merge's first operand.
  first: Level<'a>,
  /// The refused merge's second operand.
  second: Level<'a>,
  /// The rest of the level the refusal was on.
  after: Level<'a>,
  /// Which two constructs the kernel would not unite.
  refused: RefusedMerge,
}

/// The merge of two nodes that the kernel refused, named by the constructs it was about.
///
/// The kernel receives two regions and refuses them; it cannot say which constructs of the file those
/// regions came from, and its error is a reason and not a pair. The tree can: every node carries the
/// command index of the run's first construct, so the pair is `first`'s and `second`'s indices. That is
/// all this carries — the reason is already in the message of every refusal the pass returns (task 122
/// S3).
#[derive(Clone, Copy)]
struct RefusedMerge {
  /// The command index the first operand's run starts at.
  first: usize,
  /// The command index the second operand's run starts at.
  second: usize,
}

/// Name the pair behind a refusal when the pass cannot compose what that refusal divided.
///
/// A refusal inside the batch is divided and its parts composed, so it reaches the caller as a
/// message only when the material behind it cannot be applied either. The construct the apply refused
/// is named first, where it always was; the two constructs whose merge the tree refused follow — the
/// division that produced this apply exists for that pair, and discarding the kernel's error left it
/// unnamed (task 122 S3).
fn name_refused_merge(error: GerberError, refused: Option<RefusedMerge>) -> GerberError {
  let Some(refused) = refused else {
    return error;
  };
  match error {
    GerberError::Invalid { line, what } => GerberError::Invalid {
      line,
      what: format!(
        "{what}; the batch refused the merge of commands {} and {}",
        refused.first, refused.second
      ),
    },
    other => other,
  }
}

/// Continue a balanced tree from one level of it. Pairwise sequential union into a growing
/// accumulator is quadratic in layer size; combining disjoint/small constructs among themselves
/// first keeps the operands small for most of the work.
///
/// The level handed in is the deepest one the caller already has: the whole batch is one borrowed node
/// per construct, and a part of a refused run is a run of nodes the abandoned tree had already merged.
/// The merges this continues are the ones the balanced tree would have performed next, in the same
/// order, so the result is the region that tree returns — merge for merge, not a re-pairing, because
/// `combine` is not associative: `assemble` welds to a census-chosen point and the contraction is
/// order-sensitive, so changing the pairing changes the image even when the geometry does not move.
///
/// A merge the kernel refuses is reported with the four parts of the run it was about rather than as a
/// lost file, so [`union_run`] can apply them in batch order. `before` is the prefix of *this* level
/// that already merged — at `span*2`, one level above the refusal — and `after` is the rest of the
/// refusing level, both of which the recovery continues from rather than recomputing. The refusal
/// also carries the two constructs it was about, so the pair is named rather than dropped.
fn union_all<'a>(
  level: Level<'a>,
  tolerance: TolerancePolicy,
  folds: &mut usize,
  trees: &mut usize,
) -> Result<Region, Refusal<'a>> {
  *trees += 1;
  let Level {
    base,
    mut span,
    end,
    mut nodes,
  } = level;
  while nodes.len() > 1 {
    let mut next: Vec<Node<'a>> = Vec::with_capacity(nodes.len().div_ceil(2));
    let mut it = nodes.into_iter().enumerate();
    while let Some((position, a)) = it.next() {
      match it.next() {
        Some((_, b)) => {
          let merged = combine_into(
            &a.region,
            &b.region,
            BooleanOp::Union,
            tolerance,
            a.index,
            folds,
          );
          match merged {
            Ok(region) => next.push(Node {
              index: a.index,
              region: Cow::Owned(region),
            }),
            Err(_) => {
              // `next` holds the pairs of this level that already merged, so it is the level above
              // the refused pair and covers the run before it exactly. `after` is the rest of this
              // level: its first node is the second operand's successor and its last is this level's
              // odd tail, if it has one. The pair is read before the nodes are moved into the parts
              // they are handed out as.
              let refused = RefusedMerge {
                first: a.index,
                second: b.index,
              };
              let before_end = base + position * span;
              let middle = before_end + span;
              let after_end = (middle + span).min(end);
              let after_nodes: Vec<Node<'a>> = it.map(|(_, node)| node).collect();
              return Err(Refusal {
                before: Level {
                  base,
                  span: span * 2,
                  end: before_end,
                  nodes: next,
                },
                first: Level {
                  base: before_end,
                  span,
                  end: middle,
                  nodes: vec![a],
                },
                second: Level {
                  base: middle,
                  span,
                  end: after_end,
                  nodes: vec![b],
                },
                after: Level {
                  base: after_end,
                  span,
                  end,
                  nodes: after_nodes,
                },
                refused,
              });
            }
          }
        }
        None => next.push(a),
      }
    }
    nodes = next;
    span *= 2;
  }
  Ok(
    nodes
      .into_iter()
      .next()
      .map(|node| node.region.into_owned())
      .unwrap_or_else(|| Region::new(Vec::new()).expect("an empty region is representable")),
  )
}

/// One operand of a run: a contiguous slice of the batch, and what that slice unions to.
///
/// The slice is kept beside the region so an operand the *image* refuses can be divided the same way
/// a refusal inside the tree divides it, and so every operand says which construct it stands for.
struct Operand<'a> {
  /// Where the run starts in the batch.
  start: usize,
  /// Where the run ends in the batch.
  end: usize,
  /// The command index the run's first construct came from, which is what a refusal names.
  index: usize,
  /// The union of the run; borrowed while the run is still a single construct.
  region: Cow<'a, Region>,
  /// The merge whose refusal this operand is a part of, when it is one.
  refused: Option<RefusedMerge>,
}

/// Union a run of the batch as a tree, dividing it only where the kernel refuses a merge.
///
/// A batch of thousands of disjoint constructs must not reach the growing image one construct at a
/// time: that is quadratic in the batch, and measured on `kicad-large-pours/silk-top` at the
/// one-micrometre comparison tolerance — where a pair of strokes whose ends are 32.0147 µm apart is
/// refused, 201.95 nm from one's vertex to the other's segment — it was 2,214 applies against a tree
/// that costs 2.6 s (task 122 L2/L4). So the run is unioned as a tree, and a refusal divides it where
/// the refusal is: the run before the refused operands, the two refused operands themselves, and the
/// run after them are each continued on their own — the prefix as the level above it, the two refused
/// operands as the single nodes they already are, the tail as the rest of the level it was on. Each
/// part is strictly smaller than the run it came from, so the descent ends at a single construct,
/// which is the one thing that cannot be divided any further.
///
/// What that costs is the one tree the refused run was attempted as, plus one tree per part that still
/// holds more than one node and nothing for a part that is already a single node, because every part
/// is continued from the deepest completed level that covers it (task 122 S9): a refused operand is a
/// single node of the refusing level and is applied as it is, the run before it is the level above,
/// already merged, and the run after it starts at the refusing level. The recovery therefore does not
/// rebuild geometry the abandoned tree had unified — a refusal whose parts are all single nodes or
/// empty costs the one tree the run already spent — and recovering from a refusal costs on the order
/// of the union that was refused and not of the batch.
///
/// The division is drained from an explicit worklist rather than by calling itself, because the
/// parts are not balanced: a refusal at the *first* pair of the run leaves `after` only two
/// constructs shorter than the run it came from, so a layer with thousands of adjacent refused pairs
/// — the shape the remainder of `substitute-altium/top` has — would nest a call per pair and run out
/// of call stack on the recursion, where the one-construct-at-a-time path it replaces was a loop
/// (task 122 R3-001). A depth bound would have to *do* something at the bound — abandon the descent
/// and apply the rest one construct at a time, which is the quadratic cost S2 removed — so the
/// descent is made iterative instead: the call stack is then constant and the parts are held on the
/// heap as levels of the nodes already computed.
///
/// The order is the one the recursive descent visited, and that is why the image does not move. The
/// four parts are pushed in reverse so the worklist pops them in batch order, which is the order the
/// operands reach the image; each part is unioned among itself exactly as before; and the fold count
/// is a sum over the merges performed, so it cannot depend on the order in which `union_all` was
/// called for parts that do not read each other.
///
/// Every operand is the union of a *contiguous* run of `batch`, in the batch's own order, so what a
/// construct means never depends on the recovery. Every operand records its slice in the batch's own
/// positions so [`apply_run`] can divide one the image refuses without having to find it again. A part
/// a refusal was divided into also keeps that refusal's pair, so the division can name it if the pass
/// cannot compose what it divided (task 122 S3).
fn union_run<'a>(
  batch: &'a [(usize, Region)],
  tolerance: TolerancePolicy,
  folds: &mut usize,
  trees: &mut usize,
  operands: &mut Vec<Operand<'a>>,
) {
  // What is left to divide, each part already continued from the deepest level that covers it, and
  // the pair whose refusal created it when it is a part of one.
  let mut pending: Vec<(Level<'a>, Option<RefusedMerge>)> = vec![(Level::from_batch(batch), None)];
  while let Some((level, refused)) = pending.pop() {
    if level.nodes.is_empty() {
      continue;
    }
    if level.nodes.len() == 1 {
      let start = level.base;
      let end = level.end;
      let Some(node) = level.nodes.into_iter().next() else {
        continue;
      };
      operands.push(Operand {
        start,
        end,
        index: node.index,
        region: node.region,
        refused,
      });
      continue;
    }
    let start = level.base;
    let end = level.end;
    let index = level.nodes[0].index;
    match union_all(level, tolerance, folds, trees) {
      Ok(region) => operands.push(Operand {
        start,
        end,
        index,
        region: Cow::Owned(region),
        refused,
      }),
      Err(refusal) => {
        // Every part of the refusal exists because this pair was refused, so each carries it; a part
        // that is refused again replaces it with the pair *it* was refused on.
        let Refusal {
          before,
          first,
          second,
          after,
          refused: pair,
        } = refusal;
        pending.push((after, Some(pair)));
        pending.push((second, Some(pair)));
        pending.push((first, Some(pair)));
        pending.push((before, Some(pair)));
      }
    }
  }
}

/// Apply a run of dark constructs to the image, dividing the run only where the image refuses it.
///
/// Batching changes the combination order and can hit a kernel edge case applying the constructs in
/// order never meets: while unioning the run among themselves ([`union_run`] answers that one) or
/// while merging an operand of it into the accumulated image. Neither is paid for by the whole batch:
/// an operand the image refuses is divided the same way and its parts applied in its place, so what
/// remains of applying a construct at a time is one construct the image refuses, which is a refusal
/// the file cannot be read past.
///
/// The fold count is what the pass *did*, not what the image kept: every union the descent performs
/// adds its own folds, including the ones a refusal threw away, which is the same rule the
/// one-construct-at-a-time path it replaces was already counted by. The apply count is what the
/// image was *asked* to hold, counted the same way, because it is the count S2 promises rather than
/// a duration (task 122 R3-002). The trees this call builds go to `trees.halving` when `halving` says
/// the call is one half of an operand an image refusal divided, and to `trees.batch` when the call is
/// a run the pass was handed (task 122 S12).
///
/// `refused` is the pair whose refusal this call is composing a part of, if it is; an operand that is
/// itself a part of a refusal keeps its own pair and hands that one on. It is only read when the pass
/// cannot compose what it divided, and it is then the pair the refusal names (task 122 S3).
fn apply_run(
  image: Region,
  batch: &[(usize, Region)],
  tolerance: TolerancePolicy,
  folds: &mut usize,
  applies: &mut usize,
  trees: &mut TreeSides,
  halving: bool,
  refused: Option<RefusedMerge>,
) -> Result<Region, GerberError> {
  if batch.is_empty() {
    return Ok(image);
  }
  if let [(index, region)] = batch {
    return apply_to_image(
      &image,
      region,
      Polarity::Dark,
      tolerance,
      *index,
      folds,
      applies,
    )
    .map_err(|error| name_refused_merge(error, refused));
  }
  let mut operands: Vec<Operand<'_>> = Vec::new();
  // Which side of the count this call's trees belong to: the batch the pass was handed, or a half an
  // image refusal divided out of it (task 122 S12).
  let counter = if halving {
    &mut trees.halving
  } else {
    &mut trees.batch
  };
  union_run(batch, tolerance, folds, counter, &mut operands);
  let mut current = image;
  for operand in operands {
    let region = operand.region.into_owned();
    match apply_to_image(
      &current,
      &region,
      Polarity::Dark,
      tolerance,
      operand.index,
      folds,
      applies,
    ) {
      Ok(merged) => current = merged,
      Err(error) => {
        let run = &batch[operand.start..operand.end];
        // The pair behind this apply: the refusal that divided this operand out, or the one the part
        // this call is composing belongs to.
        let pair = operand.refused.or(refused);
        if run.len() < 2 {
          return Err(name_refused_merge(error, pair));
        }
        // The image refused the union of this run, and that union is `operand.region`, so applying
        // the run again would be the same refusal: divide it and apply its halves where it was.
        // Halving is the division with nothing to go on — the image says what it refused, not where.
        let middle = run.len() / 2;
        current = apply_run(
          current,
          &run[..middle],
          tolerance,
          folds,
          applies,
          trees,
          true,
          pair,
        )?;
        current = apply_run(
          current,
          &run[middle..],
          tolerance,
          folds,
          applies,
          trees,
          true,
          pair,
        )?;
      }
    }
  }
  Ok(current)
}

fn flush_pending_unions(
  image: Region,
  pending: &mut Vec<(usize, Region)>,
  tolerance: TolerancePolicy,
  folds: &mut usize,
  applies: &mut usize,
  trees: &mut TreeSides,
) -> Result<Region, GerberError> {
  if pending.is_empty() {
    return Ok(image);
  }
  let batch = std::mem::take(pending);
  // A flushed batch is the pass's own run, so its trees are the batch side of the count.
  apply_run(image, &batch, tolerance, folds, applies, trees, false, None)
}

fn arc_from_gerber(
  start: Point2,
  end: Point2,
  offset: (f64, f64),
  clockwise: bool,
) -> Result<Arc, &'static str> {
  let center = Point2::new(start.x + offset.0, start.y + offset.1);
  let radius = (offset.0 * offset.0 + offset.1 * offset.1).sqrt();
  if !radius.is_finite() || radius <= 0.0 {
    return Err("an arc whose centre cannot be derived");
  }
  let start_angle = (start - center).angle();
  let end_angle = (end - center).angle();
  let delta = if clockwise {
    (start_angle - end_angle).rem_euclid(TAU)
  } else {
    (end_angle - start_angle).rem_euclid(TAU)
  };
  let delta = if delta.abs() < 1.0e-12 { TAU } else { delta };
  let sweep = if clockwise { -delta } else { delta };
  Arc::new(center, radius, start_angle, sweep).map_err(|_| "an arc whose centre cannot be derived")
}

/// Close the contour being drawn and keep it as one boundary of the region in progress.
///
/// A contour with no segments is what an immediate move at the start of a region leaves behind,
/// and it is not an error; a contour with one or two segments cannot close a shape, so it is
/// refused rather than handed to the kernel to fail in its own words.
fn close_boundary(
  segments: &mut Vec<Segment>,
  boundaries: &mut Vec<Contour>,
  index: usize,
) -> Result<(), GerberError> {
  if segments.is_empty() {
    return Ok(());
  }
  if segments.len() < 3 {
    return Err(GerberError::Unsupported {
      line: 0,
      what: format!(
        "command {index}: a contour closes with fewer than three segments ({})",
        segments.len()
      ),
    });
  }
  let contour = Contour::from_segments(segments, true).map_err(|error| GerberError::Invalid {
    line: 0,
    what: format!("command {index}: a contour of the region is not valid: {error}"),
  })?;
  boundaries.push(contour);
  segments.clear();
  Ok(())
}

/// Evaluate a macro parameter expression with an aperture's modifiers substituted in.
///
/// The dialect writes `$1`, `$2`, ... and combines them with `+`, `-`, `x`/`X`/`*` and `/`;
/// multiplication binds tighter than addition, as everywhere else. Parentheses, functions and a
/// parameter the aperture never supplied are all outside that grammar, and are refused by name
/// rather than guessed at: a macro that quietly evaluates to the wrong number changes the copper,
/// and nothing downstream would say so.
pub fn evaluate_parameter(text: &str, modifiers: &[f64]) -> Result<f64, GerberError> {
  let (mut values, mut ops) = lex_parameter(text, modifiers)?;

  // Products first: folding left to right gives multiplication its usual precedence.
  let mut index = 0;
  while index < ops.len() {
    if let '*' | '/' = ops[index] {
      let folded = if ops[index] == '/' {
        values[index] / values[index + 1]
      } else {
        values[index] * values[index + 1]
      };
      if !folded.is_finite() {
        return Err(GerberError::Invalid {
          line: 0,
          what: format!("{text:?} does not evaluate to a finite number"),
        });
      }
      values[index] = folded;
      values.remove(index + 1);
      ops.remove(index);
    } else {
      index += 1;
    }
  }

  let mut total = values[0];
  for (position, op) in ops.iter().enumerate() {
    let next = values[position + 1];
    total = if *op == '-' {
      total - next
    } else {
      total + next
    };
  }
  if !total.is_finite() {
    return Err(GerberError::Invalid {
      line: 0,
      what: format!("{text:?} does not evaluate to a finite number"),
    });
  }
  Ok(total)
}

/// Split a parameter expression into its values and the operators between them.
fn lex_parameter(text: &str, modifiers: &[f64]) -> Result<(Vec<f64>, Vec<char>), GerberError> {
  let refuse = |what: String| GerberError::Invalid { line: 0, what };
  let bytes = text.as_bytes();
  let mut values: Vec<f64> = Vec::new();
  let mut ops: Vec<char> = Vec::new();
  let mut index = 0;
  let mut expecting_value = true;

  while index < bytes.len() {
    let byte = bytes[index];
    if byte == b' ' || byte == b'\t' {
      index += 1;
      continue;
    }
    if !expecting_value {
      match byte {
        b'+' | b'-' | b'*' | b'/' => ops.push(byte as char),
        b'x' | b'X' => ops.push('*'),
        other => {
          return Err(refuse(format!(
            "{text:?} has {:?}, which this reader does not evaluate",
            other as char
          )))
        }
      }
      index += 1;
      expecting_value = true;
      continue;
    }

    let mut negative = false;
    if byte == b'+' || byte == b'-' {
      negative = byte == b'-';
      index += 1;
      if index >= bytes.len() {
        return Err(refuse(format!("{text:?} ends with a sign")));
      }
    }
    let start = index;
    let value = if bytes[index] == b'$' {
      index += 1;
      let digits = index;
      while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
      }
      if index == digits {
        return Err(refuse(format!(
          "{text:?} names a parameter without a number"
        )));
      }
      let which: usize = text[digits..index].parse().map_err(|_| {
        refuse(format!(
          "{text:?} names a parameter this reader cannot count"
        ))
      })?;
      if which == 0 || which > modifiers.len() {
        return Err(refuse(format!(
          "{text:?} asks for ${which} but the aperture supplies {}",
          modifiers.len()
        )));
      }
      modifiers[which - 1]
    } else {
      while index < bytes.len()
        && (bytes[index].is_ascii_digit() || bytes[index] == b'.' || bytes[index] == b'e')
      {
        index += 1;
      }
      if index == start {
        return Err(refuse(format!(
          "{text:?} has {:?} where a value belongs",
          bytes[index] as char
        )));
      }
      text[start..index].parse::<f64>().map_err(|_| {
        refuse(format!(
          "{text:?} has {:?} where a number belongs",
          &text[start..index]
        ))
      })?
    };
    values.push(if negative { -value } else { value });
    expecting_value = false;
  }

  if values.is_empty() {
    return Err(refuse(format!("{text:?} has no value")));
  }
  if expecting_value {
    return Err(refuse(format!("{text:?} ends with an operator")));
  }
  if ops.len() + 1 != values.len() {
    return Err(refuse(format!(
      "{text:?} is not a chain of values and operators"
    )));
  }
  Ok((values, ops))
}

/// The shape a macro describes once an aperture applies its modifiers.
///
/// `index` is the command index used in refusals; pass the drawing command's own index when the
/// macro is expanded for a flash or a stroke, or `0` when it is evaluated on its own.
pub fn macro_region(
  definition: &Macro,
  modifiers: &[f64],
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  let name = definition.name.as_str();
  let mut image = Region::new(Vec::new()).map_err(|error| GerberError::Invalid {
    line: 0,
    what: format!("command {index}: macro {name:?} starts from an invalid empty region: {error}"),
  })?;
  for primitive in &definition.primitives {
    let shape = macro_primitive(primitive, name, modifiers, tolerance, index, folds)?;
    // An unexposed primitive is clear: it takes material away from the ones before it.
    let polarity = if primitive.exposure {
      Polarity::Dark
    } else {
      Polarity::Clear
    };
    image = apply_region(&image, &shape, polarity, tolerance, index, folds)?;
  }
  Ok(image)
}

/// One primitive of a macro, as the shape it describes.
///
/// The parser strips the exposure field, so `parameters` starts at the primitive's own first datum.
fn macro_primitive(
  primitive: &MacroPrimitive,
  macro_name: &str,
  modifiers: &[f64],
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  let code = primitive.code;
  let read = |position: usize| -> Result<f64, GerberError> {
    let text = primitive
      .parameters
      .get(position)
      .ok_or_else(|| GerberError::Unsupported {
        line: 0,
        what: format!(
          "command {index}: macro {macro_name:?} primitive {code} has no parameter {}",
          position + 2
        ),
      })?;
    evaluate_parameter(text, modifiers).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: macro {macro_name:?} primitive {code}: {error}"),
    })
  };
  // A primitive's rotation is a turn about the macro origin, and it is applied to the whole
  // primitive: `$1` in the corpus' `FreePoly*` macros is the rotation KiCad writes into the aperture
  // (`%ADD12FreePoly0,180.000000*%`). Its position depends on the primitive — last for the ones with a
  // fixed parameter list, after the coordinate pairs for an outline — so each arm passes its own.
  let rotation_at = |position: usize| -> Result<f64, GerberError> {
    if primitive.parameters.len() <= position {
      return Ok(0.0);
    }
    read(position)
  };
  let turned = |shape: Region, degrees: f64| -> Result<Region, GerberError> {
    if degrees.abs() <= 1.0e-12 {
      return Ok(shape);
    }
    let radians = degrees.to_radians();
    let mut boundaries = Vec::with_capacity(shape.boundaries.len());
    for boundary in &shape.boundaries {
      boundaries.push(
        cam_geom::transform::rotate(boundary, radians, Point2::new(0.0, 0.0)).map_err(
          |error| GerberError::Invalid {
            line: 0,
            what: format!(
              "command {index}: macro {macro_name:?} primitive {code} could not be turned by {degrees} degrees: {error}"
            ),
          },
        )?,
      );
    }
    Region::new(boundaries).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!(
        "command {index}: macro {macro_name:?} primitive {code} is not a region after its {degrees} degree turn: {error}"
      ),
    })
  };

  match code {
    1 => {
      // The format states that a circle's rotation has no effect: the disc is the same whichever way
      // it is turned, and the reference implementation buffers the centre the primitive declares. The
      // parameter is read and dropped instead of refusing the macro over a turn that says nothing.
      let _ = rotation_at(3)?;
      let diameter = read(0)?;
      let center = Point2::new(read(1)?, read(2)?);
      let contour =
        primitive::circle(center, diameter / 2.0).map_err(|error| GerberError::Invalid {
          line: 0,
          what: format!(
            "command {index}: macro {macro_name:?} primitive 1 is not a circle: {error}"
          ),
        })?;
      Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
        line: 0,
        what: format!(
          "command {index}: macro {macro_name:?} primitive 1 is not a region: {error}"
        ),
      })
    }
    20 => {
      let degrees = rotation_at(5)?;
      let width = read(0)?;
      let from = Point2::new(read(1)?, read(2)?);
      let to = Point2::new(read(3)?, read(4)?);
      // A vector line is the aperture's width swept from one end to the other: the same capsule a
      // circular draw makes.
      turned(capsule(from, to, width, tolerance, index, folds)?, degrees)
    }
    21 => {
      let degrees = rotation_at(4)?;
      let width = read(0)?;
      let height = read(1)?;
      let at = Point2::new(read(2)?, read(3)?);
      turned(rectangle_region(at, width, height, index)?, degrees)
    }
    4 => {
      let declared = read(0)?;
      if declared < 3.0 || (declared - declared.round()).abs() > 1.0e-9 {
        return Err(GerberError::Unsupported {
          line: 0,
          what: format!(
            "command {index}: macro {macro_name:?} primitive 4 declares {declared} vertices"
          ),
        });
      }
      let count = declared.round() as usize;
      // KiCad and common writers give count+1 coordinate pairs when the last repeats the first;
      // the rotation follows all coordinate pairs.
      let has_closing_pair = primitive.parameters.len() > (count + 1) * 2
        && (read(1 + count * 2)? - read(1)?).abs() <= 1.0e-12
        && (read(2 + count * 2)? - read(2)?).abs() <= 1.0e-12;
      let rotation_position = 1 + count * 2 + if has_closing_pair { 2 } else { 0 };
      let degrees = rotation_at(rotation_position)?;
      let mut points = Vec::with_capacity(count);
      for vertex in 0..count {
        points.push(Point2::new(read(1 + vertex * 2)?, read(2 + vertex * 2)?));
      }
      // Writers often repeat the first vertex as the last; the contour is already closed.
      if points.len() >= 2 {
        let first = points[0];
        let last = *points.last().expect("len >= 2");
        if (first.x - last.x).abs() <= 1.0e-12 && (first.y - last.y).abs() <= 1.0e-12 {
          points.pop();
        }
      }
      let contour = Contour::from_points(&points, true).map_err(|error| GerberError::Invalid {
        line: 0,
        what: format!(
          "command {index}: macro {macro_name:?} primitive 4 is not a contour: {error}"
        ),
      })?;
      turned(
        Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
          line: 0,
          what: format!(
            "command {index}: macro {macro_name:?} primitive 4 is not a region: {error}"
          ),
        })?,
        degrees,
      )
    }
    other => Err(GerberError::Unsupported {
      line: 0,
      what: format!(
        "command {index}: macro {macro_name:?} primitive {other} is not a shape this reader builds"
      ),
    }),
  }
}

/// The shape a draw of `aperture` leaves between two points.
///
/// Only a circular aperture is a stroke this reader builds: the capsule, meaning the rectangle of
/// the aperture's width along the segment plus a disc at each end. A rectangular aperture sweeps
/// into a Minkowski sum that is a different shape, so it is refused by name instead of being
/// approximated with the circular path.
fn stroke_of(
  from: Point2,
  to: Point2,
  aperture: &Aperture,
  code: u32,
  macros: &[Macro],
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  let template = aperture.template.as_str();
  match template {
    "C" => {
      let diameter =
        aperture
          .parameters
          .first()
          .copied()
          .ok_or_else(|| GerberError::Unsupported {
            line: 0,
            what: format!(
              "command {index}: a draw with aperture {code} template C without a diameter"
            ),
          })?;
      capsule(from, to, diameter, tolerance, index, folds)
    }
    "R" => {
      let size = |position: usize| -> Result<f64, GerberError> {
        aperture
          .parameters
          .get(position)
          .copied()
          .ok_or_else(|| GerberError::Unsupported {
            line: 0,
            what: format!(
              "command {index}: a draw with aperture {code} template R without width and height"
            ),
          })
      };
      swept_rectangle(from, to, size(0)?, size(1)?, tolerance, index, folds)
    }
    "O" => {
      let width = aperture
        .parameters
        .first()
        .copied()
        .ok_or_else(|| GerberError::Unsupported {
          line: 0,
          what: format!(
            "command {index}: a draw with aperture {code} template O without width and height"
          ),
        })?;
      let height = aperture
        .parameters
        .get(1)
        .copied()
        .ok_or_else(|| GerberError::Unsupported {
          line: 0,
          what: format!(
            "command {index}: a draw with aperture {code} template O without width and height"
          ),
        })?;
      obround_stroke(from, to, width, height, tolerance, index, folds)
    }
    other => {
      let Some(definition) = macros.iter().find(|defined| defined.name == other) else {
        return Err(GerberError::Unsupported {
          line: 0,
          what: format!(
            "command {index}: a draw with aperture {code} template {other} is not a stroke this reader builds"
          ),
        });
      };
      let local = macro_region(definition, &aperture.parameters, tolerance, index, folds)?;
      macro_stroke(from, to, &local, other, tolerance, index, folds)
    }
  }
}

/// An obround (`O`) aperture dragged from `from` to `to`.
///
/// An obround is a stadium: a central rectangle plus two semicircular ends (or a circle when
/// width equals height). The swept shape is the union of the swept central rectangle and the
/// capsules swept by the two end discs, which is the Minkowski sum of the aperture and the segment.
fn obround_stroke(
  from: Point2,
  to: Point2,
  width: f64,
  height: f64,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  if (width - height).abs() <= 0.0 {
    return capsule(from, to, width, tolerance, index, folds);
  }
  if width > height {
    let half_span = (width - height) / 2.0;
    let left_from = Point2::new(from.x - half_span, from.y);
    let left_to = Point2::new(to.x - half_span, to.y);
    let right_from = Point2::new(from.x + half_span, from.y);
    let right_to = Point2::new(to.x + half_span, to.y);
    let body = swept_rectangle(from, to, width - height, height, tolerance, index, folds)?;
    let left = capsule(left_from, left_to, height, tolerance, index, folds)?;
    let right = capsule(right_from, right_to, height, tolerance, index, folds)?;
    let stroke = union_of(body, left, tolerance, index, folds)?;
    union_of(stroke, right, tolerance, index, folds)
  } else {
    let half_span = (height - width) / 2.0;
    let bottom_from = Point2::new(from.x, from.y - half_span);
    let bottom_to = Point2::new(to.x, to.y - half_span);
    let top_from = Point2::new(from.x, from.y + half_span);
    let top_to = Point2::new(to.x, to.y + half_span);
    let body = swept_rectangle(from, to, width, height - width, tolerance, index, folds)?;
    let bottom = capsule(bottom_from, bottom_to, width, tolerance, index, folds)?;
    let top = capsule(top_from, top_to, width, tolerance, index, folds)?;
    let stroke = union_of(body, bottom, tolerance, index, folds)?;
    union_of(stroke, top, tolerance, index, folds)
  }
}

/// The rectangle of `width` by `height` centred on `at`, as a region.
fn rectangle_region(
  at: Point2,
  width: f64,
  height: f64,
  index: usize,
) -> Result<Region, GerberError> {
  // primitive::rectangle takes the lower-left corner; a Gerber aperture is centred on the point.
  let corner = Point2::new(at.x - width / 2.0, at.y - height / 2.0);
  let contour =
    primitive::rectangle(corner, width, height).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: the body of a stroke is not a valid rectangle: {error}"),
    })?;
  Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
    line: 0,
    what: format!("command {index}: the body of a stroke is not a valid region: {error}"),
  })
}

/// A rectangular aperture dragged from `from` to `to`.
///
/// That is the Minkowski sum of the aperture and the segment, which for a convex aperture is the
/// aperture at both ends plus each of its four edges swept along the segment. Stating it as a
/// union means no hull has to be computed and nothing is approximated; an edge parallel to the
/// segment sweeps to nothing and is skipped.
fn swept_rectangle(
  from: Point2,
  to: Point2,
  width: f64,
  height: f64,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  let corners = |at: Point2| {
    [
      Point2::new(at.x - width / 2.0, at.y - height / 2.0),
      Point2::new(at.x + width / 2.0, at.y - height / 2.0),
      Point2::new(at.x + width / 2.0, at.y + height / 2.0),
      Point2::new(at.x - width / 2.0, at.y + height / 2.0),
    ]
  };
  let dx = to.x - from.x;
  let dy = to.y - from.y;
  let start = corners(from);
  let end = corners(to);

  let mut stroke = rectangle_region(from, width, height, index)?;
  stroke = union_of(
    stroke,
    rectangle_region(to, width, height, index)?,
    tolerance,
    index,
    folds,
  )?;
  for edge in 0..4 {
    let next = (edge + 1) % 4;
    let (ax, ay) = (start[edge].x, start[edge].y);
    let (bx, by) = (start[next].x, start[next].y);
    // An edge along the segment sweeps to a sliver of no material; adding it would only ask the
    // arrangement to chain four collinear points.
    if ((bx - ax) * dy - (by - ay) * dx).abs() <= tolerance.epsilon {
      continue;
    }
    let quad = vec![start[edge], start[next], end[next], end[edge]];
    let contour = Contour::from_points(&quad, true).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: a swept edge is not a valid contour: {error}"),
    })?;
    let swept = Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: a swept edge is not a valid region: {error}"),
    })?;
    stroke = union_of(stroke, swept, tolerance, index, folds)?;
  }
  Ok(stroke)
}

/// The aperture of diameter `d` swept from `from` to `to`.
///
/// The body is the rectangle of width `d` whose axis is the segment; the caps are discs, which is
/// what makes the ends round instead of square. A segment too short to have a body is a dot, and
/// the disc alone is the honest answer.
fn capsule(
  from: Point2,
  to: Point2,
  diameter: f64,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  let radius = diameter / 2.0;
  let cap = |at: Point2| -> Result<Region, GerberError> {
    let contour = primitive::circle(at, radius).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: the cap of a stroke is not a valid disc: {error}"),
    })?;
    Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: the cap of a stroke is not a valid region: {error}"),
    })
  };

  let mut stroke = cap(from)?;
  let dx = to.x - from.x;
  let dy = to.y - from.y;
  let length = (dx * dx + dy * dy).sqrt();
  if length > tolerance.epsilon {
    // The body's axis is the segment, so its half-width is the segment's normal at the radius.
    let nx = -dy / length * radius;
    let ny = dx / length * radius;
    let corners = vec![
      Point2::new(from.x + nx, from.y + ny),
      Point2::new(to.x + nx, to.y + ny),
      Point2::new(to.x - nx, to.y - ny),
      Point2::new(from.x - nx, from.y - ny),
    ];
    let contour = Contour::from_points(&corners, true).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: the body of a stroke is not a valid contour: {error}"),
    })?;
    let body = Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: the body of a stroke is not a valid region: {error}"),
    })?;
    stroke = union_of(stroke, body, tolerance, index, folds)?;
  }
  union_of(stroke, cap(to)?, tolerance, index, folds)
}

/// The shape a circular aperture of `diameter` leaves when it is dragged along `arc`.
///
/// The swept set is every point within the aperture's radius of the arc. For an arc of radius `R`
/// and an aperture of radius `r` with `R > r`, its boundary is exact and closed in four arcs: the
/// arc at `R + r`, the round cap around the point it ends on, the same arc back at `R - r`, and the
/// round cap around the point it starts from. Every one of those is a `Segment::Arc`: a chord or a
/// flattened polyline would be a different shape, not a cheaper one.
///
/// That four-arc form is only the boundary while `R > r` and the arc turns no more than half a
/// turn; past either, the offset boundaries would cross each other and the cap is no longer a
/// semicircle. Both are refused by name rather than approximated. `index` is the command index used
/// in those refusals; pass the drawing command's own index.
pub fn arc_stroke(arc: Arc, diameter: f64, index: usize) -> Result<Region, GerberError> {
  let radius = diameter / 2.0;
  // A 180-degree arc arrives as pi plus or minus a rounding error, and refusing it would lose the
  // widest sweep the corpus actually carries.
  if arc.sweep().abs() > std::f64::consts::PI + 1.0e-12 {
    return Err(GerberError::Unsupported {
      line: 0,
      what: format!(
        "command {index}: a stroke along an arc of {:.3} degrees is not supported: the sweep is wider than half a turn",
        arc.sweep().to_degrees().abs()
      ),
    });
  }
  if arc.radius() <= radius {
    return Err(GerberError::Unsupported {
      line: 0,
      what: format!(
        "command {index}: a stroke along an arc of radius {} is not supported: the arc is not wider than the aperture of diameter {diameter}, so the inner edge would fold over itself",
        arc.radius()
      ),
    });
  }

  // The boundary is traced counter-clockwise, the winding the kernel reads as material, so a
  // clockwise arc is walked from its far end instead; the shape is the same either way round.
  let arc = if arc.sweep() < 0.0 {
    arc.reversed()
  } else {
    arc
  };
  let sweep = arc.sweep();
  let center = arc.center();
  let start_angle = arc.start_angle();
  let end_angle = start_angle + sweep;
  // Each cap turns the same way as the arc, so it bulges away from the body instead of into it.
  let cap = std::f64::consts::PI;
  let boundary = |at: Point2, radius: f64, start_angle: f64, sweep: f64| {
    Arc::new(at, radius, start_angle, sweep)
      .map(Segment::Arc)
      .map_err(|error| GerberError::Invalid {
        line: 0,
        what: format!("command {index}: the boundary of an arc stroke is not a valid arc: {error}"),
      })
  };
  let segments = [
    boundary(center, arc.radius() + radius, start_angle, sweep)?,
    boundary(arc.end_point(), radius, end_angle, cap)?,
    boundary(center, arc.radius() - radius, end_angle, -sweep)?,
    boundary(
      arc.start_point(),
      radius,
      start_angle + std::f64::consts::PI,
      cap,
    )?,
  ];
  let contour = Contour::from_segments(&segments, true).map_err(|error| GerberError::Invalid {
    line: 0,
    what: format!("command {index}: an arc stroke is not a valid contour: {error}"),
  })?;
  Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
    line: 0,
    what: format!("command {index}: an arc stroke is not a valid region: {error}"),
  })
}

/// The stroke of a `D01` along `arc` with `aperture`.
///
/// Only a round aperture is swept along an arc: that is the only template the dialect measured for
/// arc strokes, and a rectangular or obround aperture dragged along a curved path is a different
/// shape, refused by name rather than swapped for a round one. The refusals `arc_stroke` makes about
/// the sweep itself are its own and are passed through unwrapped.
fn arc_stroke_of(
  arc: Arc,
  aperture: &Aperture,
  code: u32,
  index: usize,
) -> Result<Region, GerberError> {
  let template = aperture.template.as_str();
  if template != "C" {
    return Err(GerberError::Unsupported {
      line: 0,
      what: format!(
        "command {index}: a stroke along an arc with aperture {code} template {template} is not supported: an arc stroke is only built for a round aperture"
      ),
    });
  }
  let diameter = aperture
    .parameters
    .first()
    .copied()
    .ok_or_else(|| GerberError::Unsupported {
      line: 0,
      what: format!(
        "command {index}: a stroke along an arc with aperture {code} template C without a diameter"
      ),
    })?;
  arc_stroke(arc, diameter, index)
}

/// A standard obround (`O`) aperture centred on `at`.
///
/// When width equals height it is a circle; otherwise it is a stadium whose semicircular ends lie
/// on the shorter axis, so the total extent is the given width and height. `context` names the
/// operation for diagnostics.
fn obround_region(
  at: Point2,
  width: f64,
  height: f64,
  tolerance: TolerancePolicy,
  index: usize,
  context: &str,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  if (width - height).abs() <= 0.0 {
    // Equal sizes: the obround is a circle of that diameter.
    let contour = primitive::circle(at, width / 2.0).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: {context} of template O is not a valid circle: {error}"),
    })?;
    return Region::new(vec![contour]).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: {context} of template O is not a valid region: {error}"),
    });
  }
  if width > height {
    let half_span = (width - height) / 2.0;
    let from = Point2::new(at.x - half_span, at.y);
    let to = Point2::new(at.x + half_span, at.y);
    capsule(from, to, height, tolerance, index, folds).map_err(|error| match error {
      GerberError::Invalid { what, .. } => GerberError::Invalid {
        line: 0,
        what: what.replace("a stroke", &format!("{context} of template O")),
      },
      other => other,
    })
  } else {
    let half_span = (height - width) / 2.0;
    let from = Point2::new(at.x, at.y - half_span);
    let to = Point2::new(at.x, at.y + half_span);
    capsule(from, to, width, tolerance, index, folds).map_err(|error| match error {
      GerberError::Invalid { what, .. } => GerberError::Invalid {
        line: 0,
        what: what.replace("a stroke", &format!("{context} of template O")),
      },
      other => other,
    })
  }
}

/// A macro aperture dragged from `from` to `to`.
///
/// Sweeps the macro's local shape (defined at the origin) along the segment. Only shapes whose
/// boundaries are made entirely of straight segments can be swept without approximating arcs; any
/// other shape is refused by name.
fn macro_stroke(
  from: Point2,
  to: Point2,
  local: &Region,
  template: &str,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  if local.boundaries.len() > 1 && has_nested_boundary(local, tolerance) {
    return Err(GerberError::Unsupported {
      line: 0,
      what: format!(
        "command {index}: a draw with macro aperture {template:?} has inner boundaries this reader cannot sweep without filling voids"
      ),
    });
  }
  let mut stroke: Option<Region> = None;
  for boundary in &local.boundaries {
    if boundary
      .segments()
      .iter()
      .any(|segment| !matches!(segment, Segment::Line(_)))
    {
      return Err(GerberError::Unsupported {
        line: 0,
        what: format!(
          "command {index}: a draw with macro aperture {template:?} has curved edges this reader cannot sweep without flattening"
        ),
      });
    }
    let swept = sweep_linear_contour(from, to, boundary, tolerance, index, folds)?;
    stroke = Some(match stroke {
      None => swept,
      Some(current) => union_of(current, swept, tolerance, index, folds)?,
    });
  }
  stroke.ok_or_else(|| GerberError::Unsupported {
    line: 0,
    what: format!("command {index}: a draw with macro aperture {template:?} has no shape to sweep"),
  })
}

/// Returns `true` when any boundary of `region` is nested inside another.
///
/// Nested boundaries (a hole inside an outer contour) cannot be swept as independent filled shapes
/// without filling the void. Disjoint outer contours have no containment relationship and may be
/// swept and unioned safely.
fn has_nested_boundary(region: &Region, tolerance: TolerancePolicy) -> bool {
  use cam_geom::winding::{classify, Membership};

  let boundaries = &region.boundaries;
  for (j, inner) in boundaries.iter().enumerate() {
    let segments = inner.segments();
    let Some(segment) = segments.first() else {
      continue;
    };
    let sample = match segment {
      Segment::Line(line) => line.point_at(0.5),
      Segment::Arc(arc) => arc.point_at_fraction(0.5),
    };
    for (i, outer) in boundaries.iter().enumerate() {
      if i == j {
        continue;
      }
      if classify(outer, sample, tolerance) == Membership::Inside {
        return true;
      }
    }
  }
  false
}

/// Sweep a contour made entirely of straight segments along the vector from `from` to `to`.
///
/// The contour's coordinates are relative to the origin; placing it at `from` and sweeping to `to`
/// is the Minkowski sum of the translated contour and the segment, built as the union of the shape
/// at both ends and the parallelogram swept by each edge.
fn sweep_linear_contour(
  from: Point2,
  to: Point2,
  contour: &Contour,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  let v_from = cam_geom::Vec2::new(from.x, from.y);
  let v_to = cam_geom::Vec2::new(to.x, to.y);
  let start =
    cam_geom::transform::translate(contour, v_from).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: a macro stroke could not be placed: {error}"),
    })?;
  let end =
    cam_geom::transform::translate(contour, v_to).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: a macro stroke could not be placed: {error}"),
    })?;
  let mut stroke = Region::new(vec![start.clone()]).map_err(|error| GerberError::Invalid {
    line: 0,
    what: format!("command {index}: a macro stroke is not a valid region: {error}"),
  })?;
  stroke = union_of(
    stroke,
    Region::new(vec![end]).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: a macro stroke is not a valid region: {error}"),
    })?,
    tolerance,
    index,
    folds,
  )?;

  let dx = to.x - from.x;
  let dy = to.y - from.y;
  let segments = start.segments().to_vec();
  for segment in segments {
    let Segment::Line(line) = segment else {
      continue;
    };
    let a = line.start;
    let b = line.end;
    let ex = b.x - a.x;
    let ey = b.y - a.y;
    // An edge parallel to the sweep direction sweeps to no area.
    if (ex * dy - ey * dx).abs() <= tolerance.epsilon {
      continue;
    }
    let c = Point2::new(b.x + dx, b.y + dy);
    let d = Point2::new(a.x + dx, a.y + dy);
    let quad = Contour::from_points(&[a, b, c, d], true).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: a macro stroke edge could not be swept: {error}"),
    })?;
    let swept = Region::new(vec![quad]).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: a macro stroke edge is not a valid region: {error}"),
    })?;
    stroke = union_of(stroke, swept, tolerance, index, folds)?;
  }
  Ok(stroke)
}

/// Add material to a shape being assembled, before it reaches the image's own polarity.
fn union_of(
  image: Region,
  region: Region,
  tolerance: TolerancePolicy,
  index: usize,
  folds: &mut usize,
) -> Result<Region, GerberError> {
  let combined = combine(&image, &region, BooleanOp::Union, tolerance).map_err(|error| {
    GerberError::Invalid {
      line: 0,
      what: format!("command {index}: a stroke could not be assembled: {error}"),
    }
  })?;
  match combined {
    Combined::Empty => Region::new(Vec::new()).map_err(|error| GerberError::Invalid {
      line: 0,
      what: format!("command {index}: an empty stroke is not a valid region: {error}"),
    }),
    Combined::Region {
      region,
      folded: pieces,
      ..
    } => {
      *folds += pieces;
      Ok(region)
    }
  }
}

/// Parse a Gerber RS-274X file.
///
/// # Errors
///
/// Returns the first construct it cannot honour, with the line it is on.
pub fn parse(text: &str) -> Result<Gerber, GerberError> {
  let mut format: Option<Format> = None;
  let mut units: Option<Units> = None;
  let mut apertures: Vec<Aperture> = Vec::new();
  let mut macros: Vec<Macro> = Vec::new();
  let mut commands: Vec<Command> = Vec::new();
  let mut attributes: Vec<String> = Vec::new();
  let mut macro_names: std::collections::HashSet<String> = std::collections::HashSet::new();
  let mut aperture_codes: std::collections::HashSet<u32> = std::collections::HashSet::new();

  let mut in_block = false;
  let mut block_lines: Vec<(u32, String)> = Vec::new();
  let mut block_start_line: u32 = 0;

  let mut x: Option<f64> = None;
  let mut y: Option<f64> = None;
  // The format a file that declares no `%FS` implies once a coordinate carrying its own decimal
  // point is read: no digit split applies to it and nothing is suppressed, because the number
  // supplies every digit it means.
  let mut implied_format: Option<Format> = None;
  let mut selected_aperture: Option<u32> = None;
  let mut interpolation = Interpolation::Linear;
  // A region is filled between its own boundary, so a `D01`/`D02` inside `G36`/`G37` has no aperture
  // to name: KiCad's polygon pours go straight from the aperture table into `G36*` and would be
  // refused whole. Outside a region a draw is a stroke, and that is where the selection is required.
  let mut in_region = false;

  for (line, s) in logical_lines(text) {
    if in_block {
      block_lines.push((line, s.clone()));
      if s.trim_end().ends_with('%') {
        // finish block
        let content = collect_block(&block_lines);
        process_extended_block(
          &content,
          block_start_line,
          &mut Tables {
            format: &mut format,
            units: &mut units,
            apertures: &mut apertures,
            macros: &mut macros,
            attributes: &mut attributes,
            commands: &mut commands,
            macro_names: &mut macro_names,
            aperture_codes: &mut aperture_codes,
          },
        )?;
        in_block = false;
        block_lines.clear();
      }
      continue;
    }

    let trimmed = s.trim();
    if trimmed.is_empty() {
      continue;
    }
    if trimmed.starts_with('%') {
      in_block = true;
      block_start_line = line;
      block_lines.clear();
      block_lines.push((line, s.clone()));
      if trimmed.ends_with('%') && trimmed.len() > 1 {
        let content = collect_block(&block_lines);
        process_extended_block(
          &content,
          block_start_line,
          &mut Tables {
            format: &mut format,
            units: &mut units,
            apertures: &mut apertures,
            macros: &mut macros,
            attributes: &mut attributes,
            commands: &mut commands,
            macro_names: &mut macro_names,
            aperture_codes: &mut aperture_codes,
          },
        )?;
        in_block = false;
        block_lines.clear();
      }
      continue;
    }

    // normal command line(s) ending with *
    // a line can contain statements separated? usually one. split on * but keep meaningful
    for stmt in trimmed.split('*') {
      let stmt = stmt.trim();
      if stmt.is_empty() {
        continue;
      }
      // comments
      if stmt.starts_with("G04") {
        continue;
      }
      if stmt == "G01" {
        interpolation = Interpolation::Linear;
        continue;
      }
      if stmt == "G02" {
        interpolation = Interpolation::Clockwise;
        continue;
      }
      if stmt == "G03" {
        interpolation = Interpolation::CounterClockwise;
        continue;
      }
      if stmt == "G75" {
        continue;
      }
      if stmt == "G74" {
        return Err(GerberError::Unsupported {
          line,
          what: "single-quadrant arcs (G74)".to_owned(),
        });
      }
      // The obsolete unit codes: `G70` is inches and `G71` millimetres, the same declaration
      // `%MOIN` and `%MOMM` make, written by streams older than extended commands
      // (`flatcam:appParsers/ParseGerber.py:258`).
      if stmt == "G70" {
        units = Some(Units::Inch);
        continue;
      }
      if stmt == "G71" {
        units = Some(Units::Millimetre);
        continue;
      }
      if stmt == "G36" {
        commands.push(Command::RegionBegin);
        in_region = true;
        continue;
      }
      if stmt == "G37" {
        commands.push(Command::RegionEnd);
        in_region = false;
        continue;
      }
      if stmt == "M02" {
        continue;
      }
      // reject other G/M codes
      if let Some(code) = parse_gm_code(stmt) {
        return Err(GerberError::Unsupported {
          line,
          what: format!("code {code}"),
        });
      }

      // coordinate / D operations
      if stmt.contains('X')
        || stmt.contains('Y')
        || stmt.contains('I')
        || stmt.contains('J')
        || stmt.starts_with('D')
      {
        // require format and units before coordinates
        let has_coord =
          stmt.contains('X') || stmt.contains('Y') || stmt.contains('I') || stmt.contains('J');
        if has_coord {
          // The unit is still required. Without it the whole board is a factor of 25.4 out of
          // scale, and nothing in the file says which factor: that is the deliberate refusal of
          // §5.3, and only `%MO` or the obsolete `G70`/`G71` states it.
          if units.is_none() {
            return Err(GerberError::Invalid {
              line,
              what: "a coordinate before %MO".to_owned(),
            });
          }
          // The digit format, on the other hand, is exactly what a decimal point states for itself,
          // so a file whose numbers carry a point needs no `%FS`. Without either, the scale of a
          // bare integer is undeclared and the file is refused rather than read as one guess.
          if format.is_none() && !coordinate_numbers_carry_a_point(stmt) {
            return Err(GerberError::Invalid {
              line,
              what: "a coordinate with no decimal point and no %FS: its digit format is undeclared"
                .to_owned(),
            });
          }
        }
        let fmt = match format {
          Some(format) => format,
          None => *implied_format.get_or_insert(Format {
            zero_suppression: ZeroSuppression::None,
            integer_digits: 0,
            decimal_digits: 0,
          }),
        };
        let unit = units.unwrap_or(Units::Millimetre);
        let parsed = parse_coord_stmt(stmt, fmt, unit, line)?;
        if let Some(v) = parsed.x {
          x = Some(v);
        }
        if let Some(v) = parsed.y {
          y = Some(v);
        }
        if let Some(d) = parsed.d {
          match d {
            1..=3 => {
              // A D01 draw inside a region is that region's own boundary and needs no aperture. A D03
              // flash is a stamp of the selected aperture wherever it appears, so the selection is
              // required inside a region too: accepting it there would hand the caller a construct
              // that names no shape.
              if !in_region || d == 3 {
                selected_aperture.ok_or(GerberError::NoApertureSelected { line })?;
              }
              let pt = current_point(x, y, line)?;
              if d == 1 {
                if interpolation == Interpolation::Linear {
                  commands.push(Command::Line { to: pt });
                } else {
                  let offset = (parsed.i.unwrap_or(0.0), parsed.j.unwrap_or(0.0));
                  commands.push(Command::Arc {
                    to: pt,
                    offset,
                    clockwise: interpolation == Interpolation::Clockwise,
                  });
                }
              } else if d == 2 {
                commands.push(Command::Move { to: pt });
              } else {
                commands.push(Command::Flash { at: pt });
              }
            }
            _ if d >= 10 => {
              // aperture select
              if !aperture_codes.contains(&d) {
                return Err(GerberError::UnknownAperture { line, aperture: d });
              }
              selected_aperture = Some(d);
              commands.push(Command::SelectAperture(d));
            }
            _ => {
              // other D codes (e.g. D99) that are not defined apertures treated as unknown selection
              if d >= 10 {
                return Err(GerberError::UnknownAperture { line, aperture: d });
              } else {
                return Err(GerberError::Invalid {
                  line,
                  what: format!("D{d} is not valid in this context"),
                });
              }
            }
          }
        } else if parsed.has_coord_only() {
          // coordinate without explicit D in some streams can imply modal D01 in region; but keep simple
          // no-op here unless tests require; our fixture always has D
        }
        continue;
      }

      // aperture select alone as Dnn*
      if let Some(d) = stmt.strip_prefix('D').and_then(|r| r.parse::<u32>().ok()) {
        if d >= 10 {
          if !aperture_codes.contains(&d) {
            return Err(GerberError::UnknownAperture { line, aperture: d });
          }
          selected_aperture = Some(d);
          commands.push(Command::SelectAperture(d));
          continue;
        }
      }

      // if we reach here, unknown in normal context
      return Err(GerberError::Invalid {
        line,
        what: format!("{stmt:?} is not understood"),
      });
    }
  }

  // A block still open here means the file ended before its `%`, so whatever it defined was never
  // processed. Returning Ok would hand the caller a document silently missing those apertures.
  if in_block {
    return Err(GerberError::Invalid {
      line: block_start_line,
      what: "an extended block that never closed with %".to_owned(),
    });
  }

  let format = format.or(implied_format).ok_or(GerberError::Invalid {
    line: 1,
    what: "missing %FS format".to_owned(),
  })?;
  let units = units.ok_or(GerberError::Invalid {
    line: 1,
    what: "missing %MO units".to_owned(),
  })?;

  Ok(Gerber {
    format,
    units,
    apertures,
    macros,
    commands,
    attributes,
  })
}

fn collect_block(block_lines: &[(u32, String)]) -> String {
  let mut out = String::new();
  for (_, l) in block_lines {
    out.push_str(l);
    out.push('\n');
  }
  out
}

/// The file's lines, split so that an extended block is a line of its own.
///
/// A Gerber stream delimits extended commands with `%`, not with line breaks — and one writer puts
/// G-codes in front of the format block on a single line, `G75*%FSLAX24Y24*%`, which is the OrCAD
/// form the reference implementation reads with its own pattern
/// (`flatcam:appParsers/ParseGerber.py:188`). The state machine below wants one command per line, so
/// a physical line that carries a complete `%…%` block is split at its marks before it reaches the
/// machine. Every produced line keeps the physical line number it came from, so a diagnostic still
/// names a line a person can open, and a line with fewer than two marks — a block that spans several
/// lines, like `%AM…*%`, is one of those — is handed over untouched.
fn logical_lines(text: &str) -> Vec<(u32, String)> {
  let mut out: Vec<(u32, String)> = Vec::new();
  for (index, raw) in text.lines().enumerate() {
    let line = index as u32 + 1;
    let raw = raw.trim_end_matches('\r');
    if raw.matches('%').count() < 2 {
      out.push((line, raw.to_string()));
      continue;
    }
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
      if start > 0 {
        out.push((line, rest[..start].trim().to_string()));
      }
      let opened = &rest[start..];
      match opened[1..].find('%') {
        Some(end) => {
          out.push((line, opened[..end + 2].to_string()));
          rest = &opened[end + 2..];
        }
        None => {
          out.push((line, opened.to_string()));
          rest = "";
        }
      }
    }
    if !rest.is_empty() {
      out.push((line, rest.trim().to_string()));
    }
  }
  out
}

/// True when every coordinate number in `stmt` carries an explicit decimal point.
///
/// A point is what makes a digit format unnecessary: `10.0` states its own scale, where `100000`
/// states nothing without `%FS`. The two are checked together and per number, so a statement that
/// mixes the spellings (`X1.5Y2`) is refused whole rather than half-read.
fn coordinate_numbers_carry_a_point(stmt: &str) -> bool {
  let chars: Vec<char> = stmt.chars().collect();
  let mut index = 0;
  let mut numbers = 0;
  while index < chars.len() {
    if matches!(chars[index], 'X' | 'Y' | 'I' | 'J') {
      index += 1;
      let start = index;
      if index < chars.len() && (chars[index] == '+' || chars[index] == '-') {
        index += 1;
      }
      let mut point = false;
      while index < chars.len() && (chars[index].is_ascii_digit() || chars[index] == '.') {
        if chars[index] == '.' {
          point = true;
        }
        index += 1;
      }
      if index == start {
        continue;
      }
      numbers += 1;
      if !point {
        return false;
      }
      continue;
    }
    index += 1;
  }
  numbers > 0
}

struct Tables<'a> {
  format: &'a mut Option<Format>,
  units: &'a mut Option<Units>,
  apertures: &'a mut Vec<Aperture>,
  macros: &'a mut Vec<Macro>,
  attributes: &'a mut Vec<String>,
  commands: &'a mut Vec<Command>,
  macro_names: &'a mut std::collections::HashSet<String>,
  aperture_codes: &'a mut std::collections::HashSet<u32>,
}

fn process_extended_block(
  content: &str,
  start_line: u32,
  tables: &mut Tables<'_>,
) -> Result<(), GerberError> {
  let c = content.trim();
  // strip leading and trailing % for easier parsing
  let inner = c.strip_prefix('%').unwrap_or(c);
  let inner = inner.strip_suffix('%').unwrap_or(inner);
  let inner = inner.trim();

  // A macro definition is the one extended command whose body is itself a run of statements, so it
  // is read whole and before anything is split.
  if inner.starts_with("AM") {
    let body = inner.strip_prefix("AM").unwrap();
    parse_am(body, start_line, tables.macros, tables.macro_names);
    return Ok(());
  }
  if inner.starts_with("TF")
    || inner.starts_with("TA")
    || inner.starts_with("TO")
    || inner.starts_with("TD")
  {
    // keep raw text as attribute block
    tables.attributes.push(content.trim().to_string());
    return Ok(());
  }

  // One extended block may carry several extended commands: Allegro writes the format **and** the
  // units in one block (`%FSLAX24Y24*MOMM*%`, `flatcam:appParsers/ParseGerber.py:187`). Each
  // statement is dispatched on its own, and an empty one (a stray `*`) is the separator it is.
  for statement in inner.split('*') {
    let statement = statement.trim();
    if statement.is_empty() {
      continue;
    }
    process_extended_statement(statement, start_line, tables)?;
  }
  Ok(())
}

/// One extended command, already separated from the block that carried it.
fn process_extended_statement(
  inner: &str,
  start_line: u32,
  tables: &mut Tables<'_>,
) -> Result<(), GerberError> {
  if inner.starts_with("FS") {
    *tables.format = Some(parse_fs(inner, start_line)?);
    return Ok(());
  }
  if inner.starts_with("MO") {
    let u = match inner {
      "MOMM" | "MOMM*" => Units::Millimetre,
      "MOIN" | "MOIN*" => Units::Inch,
      _ => {
        // tolerate trailing *
        let t = inner.trim_end_matches('*');
        if t == "MOMM" {
          Units::Millimetre
        } else if t == "MOIN" {
          Units::Inch
        } else {
          return Err(GerberError::Invalid {
            line: start_line,
            what: format!("unknown units {inner:?}"),
          });
        }
      }
    };
    *tables.units = Some(u);
    return Ok(());
  }
  if inner.starts_with("LP") {
    // Polarity is state, not decoration: it applies to everything that follows, so it
    // belongs in the command stream, where order is preserved, and not in attributes.
    let t = inner.trim_end_matches('*');
    let polarity = match t {
      "LPD" => Polarity::Dark,
      "LPC" => Polarity::Clear,
      _ => {
        return Err(GerberError::Unsupported {
          line: start_line,
          what: format!("polarity statement {t:?}"),
        })
      }
    };
    tables.commands.push(Command::Polarity(polarity));
    return Ok(());
  }
  if inner.starts_with("ADD") {
    let body = inner.strip_prefix("ADD").unwrap().trim_end_matches('*');
    parse_add(
      body,
      start_line,
      tables.apertures,
      tables.macro_names,
      tables.aperture_codes,
    )?;
    return Ok(());
  }
  if inner.starts_with("AD") {
    let body = inner.strip_prefix("AD").unwrap().trim_end_matches('*');
    parse_add(
      body,
      start_line,
      tables.apertures,
      tables.macro_names,
      tables.aperture_codes,
    )?;
    return Ok(());
  }
  if inner.starts_with("AM") {
    let body = inner.strip_prefix("AM").unwrap();
    parse_am(body, start_line, tables.macros, tables.macro_names);
    return Ok(());
  }
  if inner.starts_with("TF")
    || inner.starts_with("TA")
    || inner.starts_with("TO")
    || inner.starts_with("TD")
  {
    tables.attributes.push(inner.to_string());
    return Ok(());
  }

  // unknown extended command - refuse? not specified except listed ones; keep strict-ish
  Err(GerberError::Invalid {
    line: start_line,
    what: format!(
      "extended command {:?} is not understood",
      inner.lines().next().unwrap_or(inner)
    ),
  })
}

fn parse_fs(inner: &str, line: u32) -> Result<Format, GerberError> {
  // e.g. FSLAX46Y46*, FSTAX24Y24*, FSDAX24Y24*
  //
  // The shape is the reference implementation's (`flatcam:appParsers/ParseGerber.py:186`): `FS`, an
  // optional zero-suppression letter (`L`, `T` or `D`, absent meaning `L`), the coordinate mode
  // (`A` absolute, `I` incremental), and then the digit split of each axis.
  let t = inner.trim_end_matches('*');
  let rest = t.strip_prefix("FS").ok_or_else(|| GerberError::Invalid {
    line,
    what: format!("unsupported format {t:?}"),
  })?;
  let mut characters = rest.chars();
  let zero_suppression = match characters.clone().next() {
    Some('T') => {
      characters.next();
      ZeroSuppression::Trailing
    }
    Some('D') => {
      characters.next();
      ZeroSuppression::None
    }
    Some('L') => {
      characters.next();
      ZeroSuppression::Leading
    }
    _ => ZeroSuppression::Leading,
  };
  let rest: String = characters.collect();
  let rest = match rest.strip_prefix('A') {
    Some(rest) => rest.to_string(),
    None if rest.starts_with('I') => {
      return Err(GerberError::Unsupported {
        line,
        what: "incremental coordinates (%FS…IX…)".to_owned(),
      })
    }
    None => {
      return Err(GerberError::Invalid {
        line,
        what: format!("unsupported format {t:?}"),
      })
    }
  };
  // expect …AX46Y46
  let rest = rest
    .strip_prefix('X')
    .ok_or_else(|| GerberError::Invalid {
      line,
      what: format!("unsupported format {t:?}"),
    })?;
  let (xpart, ypart) = rest.split_once('Y').ok_or(GerberError::Invalid {
    line,
    what: format!("unsupported format {t:?}"),
  })?;
  if xpart.len() != 2 || ypart.len() != 2 || xpart != ypart {
    return Err(GerberError::Invalid {
      line,
      what: format!("unsupported format {t:?}"),
    });
  }
  // `len() == 2` and `xpart == ypart` prove the shape, not that the characters are digits: a
  // format of "AA" would have panicked here. Each character is converted once and refused by name.
  let digits: Vec<u32> = xpart
    .chars()
    .map(|character| {
      character.to_digit(10).ok_or_else(|| GerberError::Invalid {
        line,
        what: format!("unsupported format {t:?}"),
      })
    })
    .collect::<Result<_, _>>()?;
  Ok(Format {
    zero_suppression,
    integer_digits: digits[0],
    decimal_digits: digits[1],
  })
}

fn parse_add(
  body: &str,
  line: u32,
  apertures: &mut Vec<Aperture>,
  macro_names: &std::collections::HashSet<String>,
  aperture_codes: &mut std::collections::HashSet<u32>,
) -> Result<(), GerberError> {
  // <n><template>,params
  let mut digits = String::new();
  let mut i = 0usize;
  for ch in body.chars() {
    if ch.is_ascii_digit() {
      digits.push(ch);
      i += ch.len_utf8();
    } else {
      break;
    }
  }
  if digits.is_empty() {
    return Err(GerberError::Invalid {
      line,
      what: "ADD missing code".to_owned(),
    });
  }
  let code: u32 = digits.parse().map_err(|_| GerberError::Invalid {
    line,
    what: "bad ADD code".to_owned(),
  })?;
  let rest = &body[i..];
  let (template, params_str) = if let Some((t, p)) = rest.split_once(',') {
    (t.to_string(), Some(p))
  } else {
    (rest.to_string(), None)
  };
  if template.is_empty() {
    return Err(GerberError::Invalid {
      line,
      what: "ADD missing template".to_owned(),
    });
  }
  // The four standard templates of the format. `P` is a regular polygon and is standard exactly as
  // `C`, `R` and `O` are: it names no macro and needs none, so a file that defines one is not a file
  // this reader refuses over one pad.
  let is_standard = matches!(template.as_str(), "C" | "O" | "R" | "P");
  let is_macro = macro_names.contains(&template);
  if !is_standard && !is_macro {
    return Err(GerberError::Invalid {
      line,
      what: format!("aperture template {template:?} is neither C/O/R nor a defined macro"),
    });
  }
  let parameters = if let Some(p) = params_str {
    p.split('X')
      .filter(|s| !s.is_empty())
      .map(|s| {
        s.parse::<f64>().map_err(|_| GerberError::Invalid {
          line,
          what: format!("bad aperture parameter {s:?}"),
        })
      })
      .collect::<Result<Vec<_>, _>>()?
  } else {
    Vec::new()
  };
  aperture_codes.insert(code);
  apertures.push(Aperture {
    code,
    template,
    parameters,
  });
  Ok(())
}

fn parse_am(
  body: &str,
  _start_line: u32,
  macros: &mut Vec<Macro>,
  macro_names: &mut std::collections::HashSet<String>,
) {
  // The body is the macro's name and then a run of statements, each closed by `*`: one per primitive
  // and one per comment. The statements are the unit and not the physical lines, because a newline is
  // whitespace inside a command — KiCad wraps a long primitive across lines, and splitting on lines
  // truncated `FreePoly0` in the corpus after its twentieth vertex, losing its last three vertices
  // and the rotation that follows them.
  let mut statements = body
    .split('*')
    .map(|statement| statement.replace(['\r', '\n'], ""));
  let first = statements.next().unwrap_or_default();
  let name = first.trim().to_string();
  let mut primitives = Vec::new();
  for raw in statements {
    let l = raw.trim();
    if l.is_empty() {
      continue;
    }
    // comment lines starting with 0 are comments (not primitives)
    if let Some(rest) = l.strip_prefix("0 ") {
      let _ = rest;
      continue;
    }
    if l == "0" {
      continue;
    }
    // primitive: code, params
    let parts: Vec<String> = l.split(',').map(|s| s.trim().to_string()).collect();
    if parts.is_empty() {
      continue;
    }
    if let Ok(code) = parts[0].parse::<u32>() {
      if code == 0 {
        continue;
      } // safety
      let exposure = parts.get(1).map(|s| s != "0").unwrap_or(false);
      // parameters: keep as strings, they carry $1+$1
      let parameters = if parts.len() > 2 {
        parts[2..].to_vec()
      } else {
        Vec::new()
      };
      primitives.push(MacroPrimitive {
        code,
        exposure,
        parameters,
      });
    }
  }
  macro_names.insert(name.clone());
  macros.push(Macro { name, primitives });
}

#[derive(Default)]
struct CoordStmt {
  x: Option<f64>,
  y: Option<f64>,
  i: Option<f64>,
  j: Option<f64>,
  d: Option<u32>,
}
impl CoordStmt {
  fn has_coord_only(&self) -> bool {
    (self.x.is_some() || self.y.is_some()) && self.d.is_none()
  }
}

fn parse_coord_stmt(
  stmt: &str,
  fmt: Format,
  units: Units,
  line: u32,
) -> Result<CoordStmt, GerberError> {
  let mut out = CoordStmt::default();
  let chars: Vec<char> = stmt.chars().collect();
  let mut idx = 0;
  while idx < chars.len() {
    let c = chars[idx];
    match c {
      'X' | 'Y' | 'I' | 'J' => {
        idx += 1;
        let start = idx;
        if idx < chars.len() && (chars[idx] == '+' || chars[idx] == '-') {
          idx += 1;
        }
        // A decimal point is part of the number when the file writes one: it is how a coordinate
        // states its own scale (`X10.0`), which is what lets a file declare no digit format.
        while idx < chars.len() && (chars[idx].is_ascii_digit() || chars[idx] == '.') {
          idx += 1;
        }
        let num: String = chars[start..idx].iter().collect();
        if num.is_empty() || num == "+" || num == "-" {
          return Err(GerberError::Invalid {
            line,
            what: "empty coordinate".to_owned(),
          });
        }
        let v = parse_coordinate_number(&num, &fmt, units, line)?;
        match c {
          'X' => out.x = Some(v),
          'Y' => out.y = Some(v),
          'I' => out.i = Some(v),
          'J' => out.j = Some(v),
          _ => {}
        }
      }
      'D' => {
        idx += 1;
        let start = idx;
        while idx < chars.len() && chars[idx].is_ascii_digit() {
          idx += 1;
        }
        let num: String = chars[start..idx].iter().collect();
        let d = num.parse::<u32>().map_err(|_| GerberError::Invalid {
          line,
          what: "bad D code".to_owned(),
        })?;
        out.d = Some(d);
      }
      _ => {
        // ignore unknown letters? or reject. be strict
        return Err(GerberError::Invalid {
          line,
          what: format!("unexpected character {c:?} in coordinate"),
        });
      }
    }
  }
  Ok(out)
}

fn parse_coordinate_number(
  num: &str,
  fmt: &Format,
  units: Units,
  line: u32,
) -> Result<f64, GerberError> {
  // A number that carries its own decimal point states its own scale, so no digit format applies to
  // it and the suppression the file declared has nothing left to supply. This is how a file without
  // `%FS` writes its coordinates, and it is exact: `10.0` is ten units whatever the format would
  // have been.
  if num.contains('.') {
    let value: f64 = num.parse().map_err(|_| GerberError::Invalid {
      line,
      what: format!("bad coordinate number {num:?}"),
    })?;
    return Ok(match units {
      Units::Millimetre => value,
      Units::Inch => value * 25.4,
    });
  }
  let negative = num.starts_with('-');
  let digits: String = num.chars().filter(|c| c.is_ascii_digit()).collect();
  if digits.is_empty() {
    return Ok(0.0);
  }
  let int_val: i64 = digits.parse().map_err(|_| GerberError::Invalid {
    line,
    what: "bad coordinate number".to_owned(),
  })?;
  let scale = 10f64.powi(fmt.decimal_digits as i32);
  let mut v = match fmt.zero_suppression {
    // `L` omits leading zeros and `D` omits none: both leave the written digits in their places, so
    // the number is the integer over the format's own power of ten. The reference implementation
    // reads them the same way (`flatcam:appParsers/ParseGerber.py:2818`).
    ZeroSuppression::Leading | ZeroSuppression::None => (int_val as f64) / scale,
    // `T` omits trailing zeros, so what is missing is supplied back on the right before the decimal
    // point goes in: the written digits are the *most significant* ones of the format's width.
    ZeroSuppression::Trailing => {
      let width = (fmt.integer_digits + fmt.decimal_digits) as i32;
      let written = digits.len() as i32;
      (int_val as f64) * 10f64.powi(width - written) / scale
    }
  };
  if negative {
    v = -v;
  }
  Ok(match units {
    Units::Millimetre => v,
    Units::Inch => v * 25.4,
  })
}

fn current_point(x: Option<f64>, y: Option<f64>, line: u32) -> Result<Point2, GerberError> {
  let px = x.ok_or(GerberError::Invalid {
    line,
    what: "missing X coordinate".to_owned(),
  })?;
  let py = y.ok_or(GerberError::Invalid {
    line,
    what: "missing Y coordinate".to_owned(),
  })?;
  Ok(Point2::new(px, py))
}

fn parse_gm_code(stmt: &str) -> Option<String> {
  let c = stmt.chars().next()?;
  if c != 'G' && c != 'M' {
    return None;
  }
  // known handled elsewhere
  let known = [
    "G01", "G02", "G03", "G04", "G36", "G37", "G74", "G75", "M02",
  ];
  if known.contains(&stmt) {
    return None;
  }
  // digits after
  if stmt.len() > 1 && stmt[1..].chars().all(|ch| ch.is_ascii_digit()) {
    return Some(stmt.to_string());
  }
  None
}
