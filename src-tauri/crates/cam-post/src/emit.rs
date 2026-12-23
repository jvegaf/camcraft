//! The data-driven G-code emitter.

use std::collections::BTreeMap;

use cam_move::{Move, MoveStream, Point3};
use cam_units::{Format, Length, MM_PER_INCH};

use crate::{BlockKind, DwellUnit, EmissionMode, PostProcessor, PostUnits, ToolchangeStyle, VarSpec};

/// Metadata the emitter reads alongside the program's motion.
///
/// The naming fields are what a post-processor may reference in its text variables; the setup
/// fields below them are what the emitter itself turns into program structure. Nothing here is
/// generated automatically: a timestamp in the output would break the guarantee that identical
/// input produces identical G-code (A9). Every setup field defaults to the value that keeps a
/// default program's bytes unchanged (O16, S1–S4).
#[derive(Clone, Debug, Default)]
pub struct ProgramMeta {
  /// Name of the document being emitted.
  pub file_name: String,
  /// Full path of the document, when the caller wants it in the output.
  pub file_path: String,
  /// Seconds to pause between the program's header and its first movement. `0.0` (the default)
  /// emits no pause, so a program without a declared dwell is byte-identical to before.
  pub dwell_s: f64,
  /// The program's end park, when the document declares one; `None` (the default) emits nothing.
  pub end: Option<EndPark>,
  /// Whether the spindle turns counter-clockwise. `false` (the default) keeps the post's `M3`.
  pub spindle_ccw: bool,
}

/// The program's end park (O16 S3, R1-002): where the final rapid before the footer goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EndPark {
  /// One rapid to this position: a declared `end_xy`, at its `end_z` or the clearance height.
  At(Point3),
  /// One rapid to this Z at the current XY: a declared `end_z` without an `end_xy`.
  ToZ(Length),
}

/// The end park a document's `end_xy`/`end_z` derive to: an XY parks at its Z or the clearance,
/// a Z alone keeps the tool's XY; every mapping caller shares this derivation (O16 S3, R1-002).
pub fn end_park(
  end_xy: Option<cam_geom::Point2>,
  end_z: Option<Length>,
  safe_z: Length,
) -> Option<EndPark> {
  match (end_xy, end_z) {
    (Some(xy), Some(z)) => Some(EndPark::At(Point3::new(xy.x, xy.y, z.mm()))),
    (Some(xy), None) => Some(EndPark::At(Point3::new(xy.x, xy.y, safe_z.mm()))),
    (None, Some(z)) => Some(EndPark::ToZ(z)),
    (None, None) => None,
  }
}

/// What emitting produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Emitted {
  /// The program text, line endings included.
  pub text: String,
  /// Number of output lines written.
  pub lines: usize,
  /// Number of blocks emitted.
  pub blocks: usize,
}

/// Why a program could not be emitted.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EmitError {
  /// A block references a variable this build does not know.
  #[error("block {block:?} references unknown variable [{name}]")]
  UnknownVariable {
    /// The block being emitted.
    block: BlockKind,
    /// The variable name.
    name: String,
  },
  /// The program has arcs but the post-processor cannot express them.
  #[error(
    "post-processor {post_name:?} defines no arc block, so it cannot express a circular move; \
     refusing to emit an approximation"
  )]
  ArcsUnsupported {
    /// The post-processor's display name.
    post_name: String,
  },
  /// The program has helical moves but the post-processor cannot express them.
  ///
  /// The arc precedent, applied to the move that descends (M6 A7, D-M6-8). An arc block's template is
  /// `[X][Y][I][J]` and carries no `[Z]`, so emitting a helix through one would cut a flat circle at
  /// whatever depth the last `Z` word left the tool at; the four helical kinds carry the Z, and a post
  /// without them refuses by name instead of approximating.
  #[error(
    "post-processor {post_name:?} defines no helical move block, so it cannot express a helical arc \
     (Move::Helix): a program that descends around a circle needs CW_HELIX_MOVE, CCW_HELIX_MOVE, \
     FIRST_CW_HELIX_MOVE or FIRST_CCW_HELIX_MOVE; refusing to emit an approximation"
  )]
  HelixUnsupported {
    /// The post-processor's display name.
    post_name: String,
  },
  /// A CCW spindle is declared and the post cannot emit M4: its header writes the spindle start
  /// literally, or it declares its own SPINDLE_ON variable that would shadow the built-in one.
  #[error(
    "post-processor {post_name:?} cannot emit a counter-clockwise spindle: its header must carry \
     the built-in [SPINDLE_ON] variable and declare no SPINDLE_ON of its own, or declare CW"
  )]
  SpindleDirectionUnsupported {
    /// The post-processor's display name.
    post_name: String,
  },
  /// The post declares a rapid plunge (`RAPID_PLUNGE_TO_STARTZ`) but the rapid block the descent
  /// would ride cannot express a Z, so emitting the plunge through it would drop the descent and
  /// the tool would never reach depth while the run reported success. Refused by name instead of
  /// approximating (the arc precedent).
  #[error(
    "post-processor {post_name:?} declares RAPID_PLUNGE_TO_STARTZ, but its {block:?} block carries \
     no [Z], so a plunge emitted as a rapid would lose the descent"
  )]
  RapidPlungeUnsupported {
    /// The post-processor's display name.
    post_name: String,
    /// The rapid block the plunge would have ridden.
    block: BlockKind,
  },
  /// The post's arc-linearization resolution is zero segments per circle.
  ///
  /// `PostProcessor.arc_linearization` is public, so a caller can set `Some(0)` without the
  /// parser's range check. Zero steps cannot describe a polyline; the emit refuses by name
  /// instead of silently writing one straight feed and reporting success.
  #[error(
    "post-processor {post_name:?} asks for ARC_LINEARIZATION = 0 segments per circle, which is \
     not a resolution; refusing to emit one straight feed in place of the arc"
  )]
  ArcLinearizationZero {
    /// The post-processor's display name.
    post_name: String,
  },
  /// A block line has an unterminated variable reference.
  #[error("block {block:?} has an unterminated variable reference in {line:?}")]
  UnterminatedReference {
    /// The block being emitted.
    block: BlockKind,
    /// The offending template line.
    line: String,
  },
}

/// Emit a program.
pub fn emit(
  post: &PostProcessor,
  stream: &MoveStream,
  meta: &ProgramMeta,
) -> Result<Emitted, EmitError> {
  // A declared CCW spindle can only emit M4 through the built-in [SPINDLE_ON] variable: a
  // literal-spindle header can only ever emit M3, and a post that declares its own SPINDLE_ON
  // variable shadows the built-in and would emit its own word (R4-003, R4-001). Either way the
  // emit refuses instead of silently running the spindle the wrong way.
  // `arc_linearization` is a public field, so direct construction can carry a resolution the
  // parser would have refused. Zero steps used to collapse an arc into one straight feed while
  // the emit reported success; refuse it up front so the invalid state is visible.
  if post.arc_linearization == Some(0) {
    return Err(EmitError::ArcLinearizationZero {
      post_name: post.post_name.clone(),
    });
  }
  if meta.spindle_ccw
    && (!post
      .block(BlockKind::Header)
      .iter()
      .any(|line| line.to_ascii_uppercase().contains("[SPINDLE_ON]"))
      || post
        .variables
        .keys()
        .any(|name| name.eq_ignore_ascii_case("SPINDLE_ON")))
  {
    return Err(EmitError::SpindleDirectionUnsupported {
      post_name: post.post_name.clone(),
    });
  }
  // Segments that share a tool are one tool block, whatever order the composer listed them in
  // (O18, S9): the emitter's only tool key is `tool_number`, so a stream listed T1, T2, T1 would
  // emit a second change back to T1 and split the T1 work across two blocks. The stream is
  // stably grouped by tool before emitting — same tool keeps its listing order — so the only
  // change between tools is emitted once, and a stream that is already grouped emits byte for
  // byte what it always did.
  let stream = stream.grouped_by_tool();
  let mut writer = Writer::new(post, &stream, meta);
  writer.run()?;
  Ok(writer.finish())
}

struct Writer<'a> {
  post: &'a PostProcessor,
  stream: &'a MoveStream,
  meta: &'a ProgramMeta,
  out: String,
  lines: usize,
  blocks: usize,
  line_number: i64,
  last_emitted: BTreeMap<String, String>,
  previous: Point3,
  /// Whether the line currently being expanded referenced the line-number field.
  line_number_referenced: bool,
  /// Formatting rules indexed by the field a block references.
  ///
  /// A block writes `[X]`, not `[X_POSITION]`: placeholders name the source field and the `VAR` name
  /// is the human label for that rule. Indexing by source is what makes a real post-processor work.
  by_source: BTreeMap<String, VarSpec>,
}

/// What the current block is being emitted for.
#[derive(Clone, Copy, Debug)]
struct Site {
  segment: Option<usize>,
  from: Point3,
  to: Point3,
  arc_center: Option<cam_geom::Point2>,
  arc_radius: Option<f64>,
}

impl<'a> Writer<'a> {
  fn new(post: &'a PostProcessor, stream: &'a MoveStream, meta: &'a ProgramMeta) -> Self {
    let home = Point3 {
      x: cam_units::Length::from_mm(stream.home.x),
      y: cam_units::Length::from_mm(stream.home.y),
      z: stream.safe_z,
    };
    Self {
      post,
      stream,
      meta,
      out: String::new(),
      lines: 0,
      blocks: 0,
      line_number: post.line_number_start.unwrap_or(0),
      last_emitted: BTreeMap::new(),
      previous: home,
      line_number_referenced: false,
      by_source: index_by_source(post),
    }
  }

  fn run(&mut self) -> Result<(), EmitError> {
    let home = self.previous;
    self.blocks += 1;
    self.emit_block(
      BlockKind::Header,
      &Site {
        segment: self.stream.segments.first().map(|_| 0),
        from: home,
        to: home,
        arc_center: None,
        arc_radius: None,
      },
    )?;

    // A declared dwell pauses once, between the program's start and its first movement (O16, S2).
    // The dialect has no DWELL block, so the line is generated rather than templated, the way the
    // style-specific tool changes are; `Header` is the block the pause belongs to, and it only
    // surfaces in an error message this literal line cannot produce.
    if self.meta.dwell_s > 0.0 {
      self.blocks += 1;
      // One second of waiting, in the post's own dwell unit (R3-002): a P read as milliseconds
      // would otherwise wait a thousandth of the requested time.
      let pause = match self.post.dwell_unit {
        DwellUnit::Seconds => self.meta.dwell_s,
        DwellUnit::Milliseconds => self.meta.dwell_s * 1000.0,
      };
      let site = Site {
        segment: self.stream.segments.first().map(|_| 0),
        from: self.previous,
        to: self.previous,
        arc_center: None,
        arc_radius: None,
      };
      self.emit_generated_lines(BlockKind::Header, vec![format!("G4 P{pause}")], &site)?;
    }

    let mut first_rapid_of_program = true;
    let mut previous_tool: Option<u32> = None;

    for (index, segment) in self.stream.segments.iter().enumerate() {
      if let Some(tool) = previous_tool {
        if tool != segment.tool_number {
          self.blocks += 1;
          let site = Site {
            segment: Some(index),
            from: self.previous,
            to: self.previous,
            arc_center: None,
            arc_radius: None,
          };
          self.emit_toolchange(&site, segment)?;
        }
      }
      if index > 0 {
        self.blocks += 1;
        let site = Site {
          segment: Some(index),
          from: self.previous,
          to: self.previous,
          arc_center: None,
          arc_radius: None,
        };
        self.emit_block(BlockKind::NewSegment, &site)?;
      }
      previous_tool = Some(segment.tool_number);

      let mut first_rapid_of_segment = true;
      let mut first_feed_of_segment = true;
      let mut first_cw_of_segment = true;
      let mut first_ccw_of_segment = true;
      let mut first_cw_helix_of_segment = true;
      let mut first_ccw_helix_of_segment = true;

      // A post that asks for arc linearization expands the segment's arcs into chords as the
      // dispatch reaches them, so the chords ride the ordinary feed blocks and every first-* flag
      // keeps its meaning. `None` iterates the moves themselves, byte for byte as before.
      let expanded =
        LinearizedMoves::new(&segment.moves, self.previous, self.post.arc_linearization);
      for movement in expanded {
        let from = self.previous;
        let to = movement.destination();
        let (center, radius) = match movement {
          Move::Arc { center, to, .. } | Move::Helix { center, to, .. } => {
            let radius = from.xy().distance_to(center);
            let _ = to;
            (Some(center), Some(radius))
          }
          _ => (None, None),
        };

        let kind = match movement {
          Move::Retract { .. } => BlockKind::RetractMove,
          Move::Rapid { .. } => {
            rapid_block_kind(&mut first_rapid_of_program, &mut first_rapid_of_segment)
          }
          Move::Feed { .. } => {
            if self.is_plunge(from, to) {
              if self.post.rapid_plunge_to_start_z {
                // The post declares the descent at rapid rate (O17, S5): the plunge rides the
                // rapid blocks — `G0`, no feed word — and nothing else in the program changes.
                // A rapid block without a `[Z]` would drop the descent from the program, so the
                // emit refuses rather than write one that looks like a run.
                let kind =
                  rapid_block_kind(&mut first_rapid_of_program, &mut first_rapid_of_segment);
                if !self.rapid_block_descends(kind) {
                  return Err(EmitError::RapidPlungeUnsupported {
                    post_name: self.post.post_name.clone(),
                    block: kind,
                  });
                }
                kind
              } else {
                BlockKind::PlungeMove
              }
            } else if first_feed_of_segment {
              first_feed_of_segment = false;
              BlockKind::FirstFeedMove
            } else {
              BlockKind::FeedMove
            }
          }
          Move::Arc { ccw, .. } => {
            if ccw {
              if first_ccw_of_segment {
                first_ccw_of_segment = false;
                BlockKind::FirstCcwArcMove
              } else {
                BlockKind::CcwArcMove
              }
            } else if first_cw_of_segment {
              first_cw_of_segment = false;
              BlockKind::FirstCwArcMove
            } else {
              BlockKind::CwArcMove
            }
          }
          // A helix has its own four kinds rather than reusing the arcs': its block carries the Z the
          // descent needs, and a post that defines the arcs alone cannot express one (D-M6-8).
          Move::Helix { ccw, .. } => {
            if ccw {
              if first_ccw_helix_of_segment {
                first_ccw_helix_of_segment = false;
                BlockKind::FirstCcwHelixMove
              } else {
                BlockKind::CcwHelixMove
              }
            } else if first_cw_helix_of_segment {
              first_cw_helix_of_segment = false;
              BlockKind::FirstCwHelixMove
            } else {
              BlockKind::CwHelixMove
            }
          }
        };

        let site = Site {
          segment: Some(index),
          from,
          to,
          arc_center: center,
          arc_radius: radius,
        };
        if matches!(movement, Move::Arc { .. }) && !self.supports_arcs() {
          return Err(EmitError::ArcsUnsupported {
            post_name: self.post.post_name.clone(),
          });
        }
        if matches!(movement, Move::Helix { .. }) && !self.supports_helixes() {
          return Err(EmitError::HelixUnsupported {
            post_name: self.post.post_name.clone(),
          });
        }
        self.blocks += 1;
        self.emit_block(kind, &site)?;
        self.previous = to;
      }
    }

    // A declared end park emits one final rapid before the footer (O16, S3): to a declared
    // position, or to a declared Z alone at the current XY (R1-002) — never silently dropped.
    let last_segment = self.stream.segments.last().map(|_| self.stream.segments.len() - 1);
    match self.meta.end {
      Some(EndPark::At(end)) => self.emit_end(last_segment, end, BlockKind::RapidMove)?,
      Some(EndPark::ToZ(z)) => {
        let to = Point3 { x: self.previous.x, y: self.previous.y, z };
        self.emit_end(last_segment, to, BlockKind::RetractMove)?
      }
      None => {}
    }

    self.blocks += 1;
    let site = Site {
      segment: last_segment,
      from: self.previous,
      to: self.previous,
      arc_center: None,
      arc_radius: None,
    };
    self.emit_block(BlockKind::Footer, &site)?;
    Ok(())
  }

  /// Emit one rapid block to `to` (an end park) and move the head there.
  fn emit_end(
    &mut self,
    segment: Option<usize>,
    to: Point3,
    kind: BlockKind,
  ) -> Result<(), EmitError> {
    self.blocks += 1;
    let site = Site {
      segment,
      from: self.previous,
      to,
      arc_center: None,
      arc_radius: None,
    };
    self.emit_block(kind, &site)?;
    self.previous = to;
    Ok(())
  }

  /// True when the post-processor can express a circular move at all.
  fn supports_arcs(&self) -> bool {
    [
      BlockKind::CwArcMove,
      BlockKind::CcwArcMove,
      BlockKind::FirstCwArcMove,
      BlockKind::FirstCcwArcMove,
    ]
    .iter()
    .any(|kind| !self.post.block(*kind).is_empty())
  }

  /// True when the post-processor can express a helical move at all.
  ///
  /// The arc vocabulary is not a substitute: an arc block has no `[Z]`, so a helix emitted through one
  /// would lose its descent (M6 A7).
  fn supports_helixes(&self) -> bool {
    [
      BlockKind::CwHelixMove,
      BlockKind::CcwHelixMove,
      BlockKind::FirstCwHelixMove,
      BlockKind::FirstCcwHelixMove,
    ]
    .iter()
    .any(|kind| !self.post.block(*kind).is_empty())
  }

  /// Whether a rapid block can express a descent: a plunge emitted as a rapid without a `[Z]`
  /// would lose the descent from the program, and the tool would never reach depth.
  fn rapid_block_descends(&self, kind: BlockKind) -> bool {
    self
      .post
      .block(kind)
      .iter()
      .any(|line| line.to_ascii_uppercase().contains("[Z]"))
  }

  fn emit_toolchange(&mut self, site: &Site, segment: &cam_move::Segment) -> Result<(), EmitError> {
    match self.post.toolchange_style {
      ToolchangeStyle::Standard => self.emit_block(BlockKind::Toolchange, site),
      ToolchangeStyle::MarlinM6 => {
        let z = self.format_z(self.stream.safe_z.mm());
        let tool = segment.tool_number;
        let lines = vec![
          "M5".to_string(),
          format!("G0 Z{z}"),
          format!("T{tool}"),
          "M6".to_string(),
          format!("(MSG, Change tool to T{tool})"),
          "M0".to_string(),
          format!("G0 Z{z}"),
        ];
        self.emit_generated_lines(BlockKind::Toolchange, lines, site)?;
        self.note_z_emitted(&z);
        Ok(())
      }
      ToolchangeStyle::RepetierPause => {
        let z = self.format_z(self.stream.safe_z.mm());
        let tool = segment.tool_number;
        let lines = vec![
          format!("G0 Z{z}"),
          "M84".to_string(),
          format!("@pause Change tool to T{tool}"),
          format!("G0 Z{z}"),
        ];
        self.emit_generated_lines(BlockKind::Toolchange, lines, site)?;
        self.note_z_emitted(&z);
        Ok(())
      }
    }
  }

  fn note_z_emitted(&mut self, z: &str) {
    // Keep OnChange state coherent after style-specific raw toolchange lines.
    let prefix = self
      .by_source
      .get("Z")
      .map(|v| v.prefix.clone())
      .unwrap_or_else(|| "Z".to_string());
    self
      .last_emitted
      .insert("Z".to_string(), format!("{prefix}{z}"));
  }

  fn format_z(&self, mm: f64) -> String {
    let value = match self.post.units {
      PostUnits::Millimetres => mm,
      PostUnits::Inches => mm / MM_PER_INCH,
    };
    let spec = self.by_source.get("Z");
    let scale = spec.map(|v| v.scale).unwrap_or(1.0);
    let decimals = spec.map(|v| v.decimals as usize).unwrap_or(3);
    let scaled = value * scale;
    format!("{scaled:.decimals$}")
  }

  /// Emit lines this build generates rather than reads from a block template.
  ///
  /// The style-specific tool changes are assembled here, but their lines are output lines like any
  /// other: each one goes through the same expansion and numbering path as a templated line, so a post
  /// that combines `TOOLCHANGE_STYLE` with `LINE_NUMBER_*` numbers its tool change too (R3-003).
  fn emit_generated_lines(
    &mut self,
    kind: BlockKind,
    lines: Vec<String>,
    site: &Site,
  ) -> Result<(), EmitError> {
    let numbered = self.numbers_lines();
    for line in lines {
      if line.trim().is_empty() {
        continue;
      }
      let template = if numbered { format!("[N]{line}") } else { line };
      self.emit_template_line(kind, &template, site)?;
    }
    Ok(())
  }

  /// True when the post-processor numbers the lines it writes.
  ///
  /// Requiring both the increment and an `N` rule keeps a generated line honest: without them `[N]`
  /// would resolve to nothing, or repeat a frozen start value, on every tool change.
  fn numbers_lines(&self) -> bool {
    self.post.line_number_increment.is_some() && self.by_source.contains_key("N")
  }

  fn emit_block(&mut self, kind: BlockKind, site: &Site) -> Result<(), EmitError> {
    let template: Vec<String> = self.post.block(kind).to_vec();
    for line in &template {
      self.emit_template_line(kind, line, site)?;
    }
    Ok(())
  }

  /// Expand one template line, then write it and consume a line number when it carries one.
  fn emit_template_line(
    &mut self,
    kind: BlockKind,
    template: &str,
    site: &Site,
  ) -> Result<(), EmitError> {
    self.line_number_referenced = false;
    let expanded = self.expand(template, kind, site)?;
    if expanded.trim().is_empty() {
      return Ok(());
    }
    // Only a line that actually carries the block number consumes one: a comment line without
    // `[N]` must not advance the sequence.
    if self.line_number_referenced && self.post.line_number_increment.is_some() {
      self.advance_line_number();
    }
    self.out.push_str(&expanded);
    self.out.push_str(&self.line_ending());
    self.lines += 1;
    Ok(())
  }

  fn advance_line_number(&mut self) {
    let increment = self.post.line_number_increment.unwrap_or(1);
    let maximum = self.post.line_number_maximum.unwrap_or(i64::MAX);
    if self.line_number > maximum - increment {
      self.line_number = self.post.line_number_start.unwrap_or(0);
    } else {
      self.line_number += increment;
    }
  }

  fn line_ending(&self) -> String {
    let mut result = String::new();
    let raw = self.post.line_ending.as_str();
    let bytes = raw.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
      if bytes[index] == b'[' {
        if let Some(close) = raw[index..].find(']') {
          let code = &raw[index + 1..index + close];
          if let Ok(value) = code.parse::<u8>() {
            result.push(value as char);
            index += close + 1;
            continue;
          }
        }
      }
      result.push(bytes[index] as char);
      index += 1;
    }
    if result.is_empty() {
      result.push('\n');
    }
    result
  }

  fn expand(&mut self, template: &str, kind: BlockKind, site: &Site) -> Result<String, EmitError> {
    let mut output = String::with_capacity(template.len() + 16);
    let mut rest = template;
    loop {
      let Some(open) = rest.find('[') else {
        output.push_str(rest);
        break;
      };
      output.push_str(&rest[..open]);
      let tail = &rest[open..];
      let Some(close) = tail.find(']') else {
        return Err(EmitError::UnterminatedReference {
          block: kind,
          line: template.to_owned(),
        });
      };
      let name = &tail[1..close];
      output.push_str(&self.resolve(name, kind, site)?);
      rest = &tail[close + 1..];
    }
    Ok(output)
  }

  /// Resolve one variable reference for one block.
  fn resolve(&mut self, name: &str, kind: BlockKind, site: &Site) -> Result<String, EmitError> {
    let key = name.trim().to_ascii_uppercase();
    if let Some(spec) = self.by_source.get(&key).cloned() {
      let value = self
        .numeric_source(&key, kind, site)
        .ok_or_else(|| EmitError::UnknownVariable {
          block: kind,
          name: key.clone(),
        })?;
      if key == "N" {
        self.line_number_referenced = true;
      }
      let scaled = value * spec.scale;
      let text = format!(
        "{}{}",
        spec.prefix,
        Format::fixed(spec.decimals).apply(scaled)
      );
      return Ok(match spec.mode {
        EmissionMode::Always => text,
        EmissionMode::OnChange => {
          let previous = self.last_emitted.get(&key).cloned();
          if previous.as_deref() == Some(text.as_str()) {
            String::new()
          } else {
            self.last_emitted.insert(key, text.clone());
            text
          }
        }
      });
    }

    // Text variables are built in rather than declared, exactly as the dialect's own Lua host
    // exposes them (TOOLPATH_NAME, FILE_NAME, POST_NAME, UNITS, ...).
    if let Some(text) = self.text_source(name, site) {
      return Ok(text);
    }

    Err(EmitError::UnknownVariable {
      block: kind,
      name: name.to_owned(),
    })
  }

  /// Numeric value of a source field, already converted to the post-processor's units.
  fn numeric_source(&self, source: &str, kind: BlockKind, site: &Site) -> Option<f64> {
    let upper = source.trim().to_ascii_uppercase();
    let to_output = |value: f64| -> f64 {
      match self.post.units {
        PostUnits::Millimetres => value,
        PostUnits::Inches => value / MM_PER_INCH,
      }
    };
    let segment = site
      .segment
      .and_then(|index| self.stream.segments.get(index));
    match upper.as_str() {
      "X" => Some(to_output(site.to.x.mm())),
      "Y" => Some(to_output(site.to.y.mm())),
      "Z" => Some(to_output(site.to.z.mm())),
      "XH" => Some(to_output(self.stream.home.x)),
      "YH" => Some(to_output(self.stream.home.y)),
      "ZH" => Some(to_output(self.stream.safe_z.mm())),
      "SAFEZ" => Some(to_output(self.stream.safe_z.mm())),
      "I" => site
        .arc_center
        .map(|center| to_output(center.x - site.from.x.mm())),
      "J" => site
        .arc_center
        .map(|center| to_output(center.y - site.from.y.mm())),
      "RADIUS" | "R" => site.arc_radius.map(to_output),
      // `[F]` is the rate that drives the move, and a plunge block descends through the material at
      // the plunge rate, not the XY feed: a post that writes its plunge as `G01[Z][F]` must still
      // tell the machine how fast to push the tool down. `[FP]` names the plunge rate directly.
      "F" => segment.map(|segment| {
        if kind == BlockKind::PlungeMove {
          segment.plunge_rate
        } else {
          segment.feed_rate
        }
      }),
      "FC" => segment.map(|segment| segment.feed_rate),
      "FP" => segment.map(|segment| segment.plunge_rate),
      "S" => segment.map(|segment| f64::from(segment.spindle_speed)),
      "T" => segment.map(|segment| f64::from(segment.tool_number)),
      "N" => Some(self.line_number as f64),
      "WRAP_DIA" | "WRAPDIAMETER" => Some(0.0),
      _ => None,
    }
  }

  /// Text value of a built-in variable.
  fn text_source(&self, name: &str, site: &Site) -> Option<String> {
    let segment = site
      .segment
      .and_then(|index| self.stream.segments.get(index));
    match name.trim().to_ascii_uppercase().as_str() {
      "POST_NAME" => Some(self.post.post_name.clone()),
      "UNITS" => Some(match self.post.units {
        PostUnits::Millimetres => "MM".to_owned(),
        PostUnits::Inches => "INCHES".to_owned(),
      }),
      "TOOLPATH_NAME" | "PATHNAME" => segment.map(|segment| segment.name.clone()),
      "FILE_NAME" | "TP_FILENAME" => Some(self.meta.file_name.clone()),
      "FILE_PATHNAME" => Some(self.meta.file_path.clone()),
      "TOOLNAME" => segment.map(|segment| format!("T{}", segment.tool_number)),
      // The M-word that starts the spindle in the direction the program declares (O16, S4): the
      // post writes it where its header used to spell `M3` literally, so a CCW spindle emits `M4`
      // there and nothing else in the program changes.
      "SPINDLE_ON" => Some(
        if self.meta.spindle_ccw {
          "M4"
        } else {
          "M3"
        }
        .to_owned(),
      ),
      "DATE" | "TIME" => Some(String::new()),
      _ => None,
    }
  }

  /// True when the move descends without changing the XY **the file writes**, which the dialect calls
  /// a plunge.
  ///
  /// The question this answers is not a geometric one, so its band is not the kernel's floor: it is
  /// what the post is able to write. `VAR X_POSITION = [X|C|X|1.4]` writes four decimals, so an XY
  /// delta smaller than half of `1e-4` mm produces the same X and Y words as the position the tool
  /// is already at — the file shows a pure Z descent, and a pure Z descent is what the plunge block
  /// is for. A delta the file *can* show leaves the move an XY move and keeps the feed block, which
  /// is what a coarser band would break: at the one-hundredth-millimetre floor every sub-10 µm delta
  /// would become a plunge, the plunge block carries no `[X][Y]`, and that motion would leave the
  /// program (task 121 S4, row D4).
  fn is_plunge(&self, from: Point3, to: Point3) -> bool {
    to.z.mm() < from.z.mm() && self.writes_same_xy(from.xy(), to.xy())
  }

  /// Whether two X/Y positions produce the same written words under this post's own precision.
  fn writes_same_xy(&self, from: cam_geom::Point2, to: cam_geom::Point2) -> bool {
    self.writes_same("X", from.x, to.x) && self.writes_same("Y", from.y, to.y)
  }

  /// Whether two millimetre values format to the same text in `field`'s declaration.
  ///
  /// Decimal count and scale are the declaration's, exactly as [`Self::resolve`] applies them, and the
  /// output-unit conversion is [`Self::numeric_source`]'s. A post that declares no `X` or `Y` at all
  /// cannot emit one, so the fallback matches [`Self::format_z`]'s.
  fn writes_same(&self, field: &str, a: f64, b: f64) -> bool {
    let (decimals, scale) = self
      .by_source
      .get(field)
      .map_or((3, 1.0), |spec| (spec.decimals, spec.scale));
    let format = Format::fixed(decimals);
    let written = |mm: f64| {
      let output = match self.post.units {
        PostUnits::Millimetres => mm,
        PostUnits::Inches => mm / MM_PER_INCH,
      };
      format.round(output * scale)
    };
    written(a) == written(b)
  }

  fn finish(self) -> Emitted {
    Emitted {
      text: self.out,
      lines: self.lines,
      blocks: self.blocks,
    }
  }
}

/// The rapid block a rapid move gets, consuming the program's and the segment's first rapid.
fn rapid_block_kind(first_of_program: &mut bool, first_of_segment: &mut bool) -> BlockKind {
  if *first_of_program {
    *first_of_program = false;
    *first_of_segment = false;
    BlockKind::InitialRapidMove
  } else if *first_of_segment {
    *first_of_segment = false;
    BlockKind::FirstRapidMove
  } else {
    BlockKind::RapidMove
  }
}

/// A segment's moves, with each arc replaced by chords only when the dispatch reaches it.
///
/// `ARC_LINEARIZATION` caps one arc's resolution, not the segment's: expanding the whole segment
/// before dispatch holds arcs times steps moves at once, so a segment of many arcs at the maximum
/// costs memory no single arc accounts for (task 151, S2). One arc's chords are alive at a time, in
/// a buffer reused across arcs, and each chord is dispatched as it is produced.
struct LinearizedMoves<'a> {
  moves: &'a [Move],
  /// The next move to read.
  next: usize,
  /// Where the next move starts, so a chord's endpoints stay on its own arc.
  from: Point3,
  /// Segments per circle, or `None` to iterate the moves unchanged.
  steps: Option<u32>,
  /// The current arc's chords, and how many have been dispatched.
  chords: Vec<Move>,
  chord: usize,
}

impl<'a> LinearizedMoves<'a> {
  fn new(moves: &'a [Move], from: Point3, steps: Option<u32>) -> Self {
    Self {
      moves,
      next: 0,
      from,
      steps,
      chords: Vec::new(),
      chord: 0,
    }
  }
}

impl Iterator for LinearizedMoves<'_> {
  type Item = Move;

  fn next(&mut self) -> Option<Move> {
    loop {
      if let Some(chord) = self.chords.get(self.chord) {
        self.chord += 1;
        return Some(*chord);
      }
      let movement = *self.moves.get(self.next)?;
      self.next += 1;
      match (movement, self.steps) {
        (Move::Arc { to, center, ccw }, Some(steps)) => {
          self.chords.clear();
          self.chord = 0;
          linearize_arc(self.from, to, center, ccw, steps, &mut self.chords);
          self.from = to;
        }
        (other, _) => {
          self.from = other.destination();
          return Some(other);
        }
      }
    }
  }
}

/// Replace one arc by chords at `steps_per_circle` segments per full circle.
///
/// Every interior point is computed on the arc's own circle, so one chord subtends at most
/// `2*pi / steps` and its greatest deviation from the arc is the sagitta
/// `r (1 - cos(pi / steps))`. The first chord starts where the tool already is and the last one ends
/// exactly at the arc's destination, which keeps both endpoints of the original move. An arc that
/// also descends interpolates Z by the same fraction, so a helix keeps its slope instead of
/// jumping to its final depth on the first chord.
fn linearize_arc(
  from: Point3,
  to: Point3,
  center: cam_geom::Point2,
  ccw: bool,
  steps_per_circle: u32,
  out: &mut Vec<Move>,
) {
  let radius = from.xy().distance_to(center);
  if radius == 0.0 {
    out.push(Move::Feed { to });
    return;
  }
  let start = (from.y.mm() - center.y).atan2(from.x.mm() - center.x);
  let end = (to.y.mm() - center.y).atan2(to.x.mm() - center.x);
  let full = 2.0 * std::f64::consts::PI;
  let mut sweep = end - start;
  if ccw {
    while sweep <= 0.0 {
      sweep += full;
    }
  } else {
    while sweep >= 0.0 {
      sweep -= full;
    }
  }
  let step = full / f64::from(steps_per_circle);
  let count = ((sweep.abs() / step).ceil() as usize).max(1);
  out.reserve(count);
  for index in 1..=count {
    if index == count {
      out.push(Move::Feed { to });
    } else {
      let fraction = index as f64 / count as f64;
      let angle = start + sweep * fraction;
      out.push(Move::Feed {
        to: Point3::new(
          center.x + radius * angle.cos(),
          center.y + radius * angle.sin(),
          from.z.mm() + (to.z.mm() - from.z.mm()) * fraction,
        ),
      });
    }
  }
}

/// Index the post-processor's `VAR` declarations by the field their blocks reference.
///
/// If a post declares the same source twice, the first declaration in name order wins: deterministic,
/// and equivalent for every post-processor that declares one rule per field.
fn index_by_source(post: &PostProcessor) -> BTreeMap<String, VarSpec> {
  let mut index: BTreeMap<String, VarSpec> = BTreeMap::new();
  for spec in post.variables.values() {
    index
      .entry(spec.source.trim().to_ascii_uppercase())
      .or_insert_with(|| spec.clone());
  }
  index
}

/// A `VarSpec`'s effective decimal count, exposed for documentation and tests.
impl VarSpec {
  /// Decimals actually applied, after the dialect's `1.N` spelling is decoded.
  pub fn effective_decimals(&self) -> u8 {
    self.decimals
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::parse_post;
  use cam_move::{Move, MoveStream, Segment, ToolShape};
  use cam_units::Length;

  /// A post that writes four decimals of X and Y, like the shipped millimetre post, and that has
  /// distinct plunge and feed blocks: the plunge block carries no `[X][Y]`, which is what makes the
  /// decision visible in the bytes.
  const POST: &str = "\
VAR X_POSITION = [X|C|X|1.4]
VAR Y_POSITION = [Y|C|Y|1.4]
VAR Z_POSITION = [Z|C|Z|1.4]
VAR FEED_RATE = [F|C|F|1.1]
VAR PLUNGE_RATE = [FP|C|F|1.1]
begin HEADER
\"( test )\"
begin INITIAL_RAPID_MOVE
\"G00[X][Y]\"
begin RAPID_MOVE
\"G00[X][Y]\"
begin PLUNGE_MOVE
\"G01[Z][FP]\"
begin FIRST_FEED_MOVE
\"G01[X][Y][Z][F]\"
begin FEED_MOVE
\"G01[X][Y][Z]\"
begin RETRACT_MOVE
\"G00[Z]\"
begin FOOTER
\"M30\"
";

  fn program(moves: Vec<Move>) -> String {
    program_with(POST, moves)
  }

  fn program_with(post_text: &str, moves: Vec<Move>) -> String {
    let post = parse_post(post_text).expect("the test post parses");
    let mut stream = MoveStream::new(Length::from_mm(5.0), cam_geom::Point2::new(0.0, 0.0));
    stream.segments.push(Segment {
      name: "part".to_owned(),
      tool_number: 1,
      tool: ToolShape::cylinder(Length::from_mm(3.0)),
      feed_rate: 100.0,
      plunge_rate: 30.0,
      spindle_speed: 12_000,
      moves,
    });
    emit(&post, &stream, &ProgramMeta::default())
      .expect("the program emits")
      .text
  }

  fn descending(dx: f64) -> String {
    program(vec![
      Move::Rapid {
        to: Point3::new(10.0, 10.0, 5.0),
      },
      Move::Feed {
        to: Point3::new(10.0 + dx, 10.0, -1.0),
      },
    ])
  }

  /// The line that carries the descent, whichever block produced it.
  fn descent_line(text: &str) -> String {
    text
      .lines()
      .find(|line| line.contains("Z-1.0000"))
      .expect("a descent line")
      .to_owned()
  }

  #[test]
  fn the_shipped_grbl_post_writes_a_floating_descent_at_the_plunge_rate() {
    // What this row is worth in the product. GRBL writes three decimals of X and Y, so a descent
    // whose XY delta is below `5e-4` mm produces the same X and Y words the tool is already at. With
    // the old `1e-9` band that move went through the feed block and the file read
    // `G1Z-1.000F100.0` — the *cutting* rate; the plunge block, which is what a pure Z descent is,
    // writes `G1Z-1.000F30.0`. One number in the file, and the machine is told how fast to drive the
    // tool into the material (task 121 S4, row D4).
    let text = program_with(
      crate::GRBL_POST,
      vec![
        Move::Rapid {
          to: Point3::new(10.0, 10.0, 5.0),
        },
        Move::Feed {
          to: Point3::new(10.000_000_1, 10.0, -1.0),
        },
      ],
    );
    let line = text
      .lines()
      .find(|line| line.contains("Z-1.000"))
      .expect("a descent line");
    assert_eq!(
      line, "G1Z-1.000F30.0",
      "the descent is a plunge, at the plunge rate"
    );
  }

  #[test]
  fn a_descent_whose_xy_delta_the_file_cannot_show_is_a_plunge() {
    // Four decimals cannot show 0.0000001 mm, so the file's own X and Y words are unchanged and the
    // move it describes is a pure Z descent: the plunge block, with the plunge feed rate and no XY
    // words that would repeat the position (task 121 S4, row D4).
    let line = descent_line(&descending(1.0e-7));
    assert_eq!(
      line, "G01Z-1.0000F30.0",
      "the descent is a plunge, at the plunge rate"
    );
  }

  #[test]
  fn a_descent_the_file_can_show_stays_a_feed_move() {
    // 0.001 mm is ten times what four decimals can write, so `X` changes and the move is an XY move:
    // emitting it through the plunge block would drop that motion from the program. This is what a
    // floor-wide (0.01 mm) band would have broken.
    let line = descent_line(&descending(0.001));
    assert_eq!(line, "G01X10.0010Z-1.0000F100.0", "the descent keeps X");
  }

  #[test]
  fn a_descent_with_no_xy_change_is_still_a_plunge() {
    let line = descent_line(&descending(0.0));
    assert_eq!(line, "G01Z-1.0000F30.0");
  }

  #[test]
  fn a_lateral_move_at_the_same_depth_is_not_a_plunge() {
    let text = program(vec![
      Move::Rapid {
        to: Point3::new(10.0, 10.0, -1.0),
      },
      Move::Feed {
        to: Point3::new(20.0, 10.0, -1.0),
      },
    ]);
    let line = text
      .lines()
      .find(|line| line.contains("X20.0000"))
      .expect("the lateral move line");
    assert!(
      line.contains("Z-1.0000"),
      "a move that does not descend keeps its own block, got {line}"
    );
  }

  /// The test post with `RAPID_PLUNGE_TO_STARTZ` declared, and rapid blocks that can descend
  /// unless `descending_rapids` is false: the flag routes the plunge through the rapid blocks, so
  /// the happy path needs a `[Z]` there.
  fn rapid_plunge_post(flag: &str, descending_rapids: bool) -> String {
    let rapid_word = if descending_rapids {
      "G00[X][Y][Z]"
    } else {
      "G00[X][Y]"
    };
    format!(
      "\
VAR X_POSITION = [X|C|X|1.4]
VAR Y_POSITION = [Y|C|Y|1.4]
VAR Z_POSITION = [Z|C|Z|1.4]
VAR FEED_RATE = [F|C|F|1.1]
VAR PLUNGE_RATE = [FP|C|F|1.1]
RAPID_PLUNGE_TO_STARTZ = {flag}
begin HEADER
\"( test )\"
begin INITIAL_RAPID_MOVE
\"{rapid_word}\"
begin FIRST_RAPID_MOVE
\"{rapid_word}\"
begin RAPID_MOVE
\"{rapid_word}\"
begin PLUNGE_MOVE
\"G01[Z][FP]\"
begin FIRST_FEED_MOVE
\"G01[X][Y][Z][F]\"
begin FEED_MOVE
\"G01[X][Y][Z]\"
begin RETRACT_MOVE
\"G00[Z]\"
begin FOOTER
\"M30\"
"
    )
  }

  #[test]
  fn a_post_declaring_rapid_plunging_emits_the_descent_at_g0_and_nothing_else_changes() {
    // A post whose `RAPID_PLUNGE_TO_STARTZ` is YES gets the descent through its rapid blocks:
    // `G0`, no feed word — the machine's own rapid rate drives the tool down (O17, S5). The same
    // post with NO keeps the plunge block, and every other line of the program is byte for byte
    // the same. Every shipped post declares NO and keeps today's bytes.
    let moves = vec![
      Move::Rapid {
        to: Point3::new(10.0, 10.0, 5.0),
      },
      Move::Feed {
        to: Point3::new(10.0, 10.0, -1.0),
      },
    ];
    let rapid = program_with(&rapid_plunge_post("YES", true), moves.clone());
    let feed = program_with(&rapid_plunge_post("NO", true), moves);
    let descent = |text: &str| {
      text
        .lines()
        .find(|line| line.contains("Z-1.0000"))
        .expect("a descent line")
        .to_owned()
    };
    assert_eq!(
      descent(&rapid),
      "G00Z-1.0000",
      "the plunge rides the rapid blocks: G0, no feed word"
    );
    assert_eq!(
      descent(&feed),
      "G01Z-1.0000F30.0",
      "without the flag the plunge block keeps its feed descent"
    );
    let without_descent = |text: &str| {
      text
        .lines()
        .filter(|line| !line.contains("Z-1.0000"))
        .collect::<Vec<&str>>()
        .join("\n")
    };
    assert_eq!(
      without_descent(&rapid),
      without_descent(&feed),
      "the rest of the program is identical"
    );
  }

  #[test]
  fn a_rapid_plunge_post_whose_rapid_block_cannot_descend_is_refused() {
    // The plunge rides the rapid blocks, and a rapid block without `[Z]` would drop the descent
    // from the program: the tool would never reach depth while the run reported success. The emit
    // refuses by name instead of writing a program that looks like a run (the arc precedent).
    let post = parse_post(&rapid_plunge_post("YES", false)).expect("the test post parses");
    let mut stream = MoveStream::new(Length::from_mm(5.0), cam_geom::Point2::new(0.0, 0.0));
    stream.segments.push(Segment {
      name: "part".to_owned(),
      tool_number: 1,
      tool: ToolShape::cylinder(Length::from_mm(3.0)),
      feed_rate: 100.0,
      plunge_rate: 30.0,
      spindle_speed: 12_000,
      moves: vec![
        Move::Rapid {
          to: Point3::new(10.0, 10.0, 5.0),
        },
        Move::Feed {
          to: Point3::new(10.0, 10.0, -1.0),
        },
      ],
    });
    let error = emit(&post, &stream, &ProgramMeta::default())
      .expect_err("the descent cannot be emitted");
    assert!(
      matches!(error, EmitError::RapidPlungeUnsupported { .. }),
      "{error:?}"
    );
    assert!(
      error.to_string().contains("RAPID_PLUNGE_TO_STARTZ"),
      "the refusal names the directive: {error}"
    );
  }
}
