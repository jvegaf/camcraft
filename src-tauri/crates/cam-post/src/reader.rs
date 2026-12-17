//! The G-code reader: the inverse of the emitter.
//!
//! It reads the dialect this crate's posts write back into a [`MoveStream`]: the motion words
//! (`G0`/`G1`/`G2`/`G3` with `X`/`Y`/`Z`/`I`/`J`/`F`), the modal state they rely on (absolute
//! millimetre positions, the last feed and plunge rates, the spindle and the tool), the tool
//! changes and the segment marker. Everything else the emitter writes carries no motion and is
//! skipped: comments, the header's mode words, spindle words, dwells and the program end.
//!
//! # What the text can and cannot say
//!
//! A G-code program is a lossy rendering of a stream, and the reader only reconstructs what the
//! text carries:
//!
//! * **Positions are decimal.** A coordinate is written with the post's decimal count, so a value
//!   that the post cannot write exactly comes back rounded. A stream whose values the post writes
//!   exactly (3 decimals with the shipped posts) round-trips to the same `f64`s and therefore to
//!   the same `seconds_for`; a stream it rounds keeps its move count and is timed to within what
//!   the rounding of its coordinates can move.
//! * **The entry point is not in the program.** The machine stands somewhere before its first move
//!   and no word says where, so the stream the reader answers starts at the origin: home `(0, 0)`
//!   at `Z0`. A source stream issued from another point differs by that one unrecorded entry leg.
//! * **Rates are modal.** The first `F` on a plunge line is the plunge rate and every other `F` is
//!   the feed rate; a rate the program never writes is taken from the last one it did, and a
//!   segment with no plunge line has no plunge rate to recover (its descent-free moves never ask
//!   for one).
//! * **The tool is what the program writes.** A `T` word names it; a program that changes tools
//!   through a block with no `T` (the shipped GRBL post) keeps the number it had, and a program
//!   that never names one reads as `T1`. The tool's *shape* is not in a G-code program at all, so
//!   the segment carries a zero-diameter cylinder instead of a guessed geometry. A tool-change
//!   style that parks the tool (Marlin's `M6` sequence, Repetier's pause) writes real moves, and
//!   they are read as moves: the file has them, even though the stream they were emitted from did
//!   not.
//! * **A move's kind is inferred from its words.** A `G0` that writes an `X` or a `Y` is a rapid and
//!   a `G0` that writes only a `Z` is a retract, which is how the emitter writes them; the two are
//!   timed alike, so the inference never changes the stream's time.

use cam_geom::Point2;
use cam_move::{Move, MoveStream, Point3, Segment, ToolShape};
use cam_units::Length;

/// Why a program could not be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {message}: {text}")]
pub struct ReadError {
  /// 1-based line number of the offending line.
  pub line: usize,
  /// The offending line, verbatim.
  pub text: String,
  /// What is wrong with it.
  pub message: String,
}

impl ReadError {
  /// Build a diagnostic.
  pub fn new(line: usize, text: impl Into<String>, message: impl Into<String>) -> Self {
    Self {
      line,
      text: text.into(),
      message: message.into(),
    }
  }
}

/// Read a G-code program back into the move stream it describes.
///
/// The whole program is read or nothing is: an error returns no partial stream, and it names the
/// line it stopped at by number and verbatim text.
pub fn read_gcode(text: &str) -> Result<MoveStream, ReadError> {
  Reader::new().run(text)
}

/// One G-code word: a letter and its number (`G1`, `X-2.5`, `F100`).
#[derive(Clone, Copy, Debug)]
struct Word {
  letter: char,
  value: f64,
}

/// The moves of the segment being read, and the rates it has shown.
#[derive(Debug)]
struct Pending {
  /// The modal feed rate when the segment started: the rate a segment that writes no `F` inherits.
  feed_at_start: Option<f64>,
  /// The modal plunge rate when the segment started.
  plunge_at_start: Option<f64>,
  /// The feed rate this segment has written, if any.
  feed: Option<f64>,
  /// The plunge rate this segment has written, if any.
  plunge: Option<f64>,
  tool: u32,
  spindle: u32,
  moves: Vec<Move>,
}

/// The words one motion line carries, each absent when the line does not write it.
#[derive(Clone, Copy, Debug, Default)]
struct Motion {
  x: Option<f64>,
  y: Option<f64>,
  z: Option<f64>,
  i: Option<f64>,
  j: Option<f64>,
  /// An `R` arc: a radius instead of a centre, which this reader does not follow.
  radius: bool,
  f: Option<f64>,
}

struct Reader {
  /// The position the program has reached, in millimetres.
  x: f64,
  y: f64,
  z: f64,
  /// Modal rates: the last `F` seen on a feed line and on a plunge line.
  feed: Option<f64>,
  plunge: Option<f64>,
  spindle: u32,
  tool: u32,
  segment: Option<Pending>,
  segments: Vec<Segment>,
  /// A segment boundary was seen: the next move starts a new segment.
  split: bool,
}

impl Reader {
  fn new() -> Self {
    Self {
      x: 0.0,
      y: 0.0,
      z: 0.0,
      feed: None,
      plunge: None,
      spindle: 0,
      tool: 1,
      segment: None,
      segments: Vec::new(),
      split: false,
    }
  }

  fn run(mut self, text: &str) -> Result<MoveStream, ReadError> {
    for (index, raw) in text.lines().enumerate() {
      let number = index + 1;
      let (code, comments) = split_comments(raw).map_err(|message| ReadError::new(number, raw, message))?;
      // The emitter's segment marker: the comment its NEW_SEGMENT block writes.
      if comments
        .iter()
        .any(|comment| comment.trim().eq_ignore_ascii_case("new segment"))
      {
        self.split = true;
      }
      let code = code.trim();
      // Repetier's pause lines and the program's `%` delimiters: no motion, and their text can
      // hold a `T` or a `G` that is not a word.
      if code.is_empty() || code.starts_with('@') || code.starts_with('%') {
        continue;
      }
      let words = parse_words(code).map_err(|message| ReadError::new(number, raw, message))?;
      self.line(number, raw, &words)?;
    }
    self.flush();
    Ok(MoveStream {
      segments: self.segments,
      safe_z: Length::ZERO,
      home: Point2::new(0.0, 0.0),
    })
  }

  /// Read one line's words: modes first, then the motion they modify.
  fn line(&mut self, number: usize, text: &str, words: &[Word]) -> Result<(), ReadError> {
    let mut motion: Option<u32> = None;
    let mut words_of_motion = Motion::default();
    for word in words {
      match word.letter {
        'G' => {
          let code = whole(word.value)
            .ok_or_else(|| ReadError::new(number, text, format!("G{} is not a whole code", word.value)))?;
          match code {
            0..=3 => {
              if motion.replace(code).is_some() {
                return Err(ReadError::new(
                  number,
                  text,
                  "two motion codes on one line",
                ));
              }
            }
            // Modes this dialect writes that do not change the moves it describes.
            4 | 17 | 21 | 40 | 49 | 80 | 90 | 94 => {}
            18 | 19 => {
              return Err(ReadError::new(
                number,
                text,
                format!("G{code} selects a plane other than XY, which this reader does not read"),
              ));
            }
            20 => {
              return Err(ReadError::new(
                number,
                text,
                "G20 selects inches, which this reader does not convert",
              ));
            }
            91 => {
              return Err(ReadError::new(
                number,
                text,
                "G91 selects incremental coordinates, which this reader does not track",
              ));
            }
            other => {
              return Err(ReadError::new(
                number,
                text,
                format!("unknown G-code G{other}"),
              ));
            }
          }
        }
        // A tool change is a segment boundary. `M6` may carry no `T` (the shipped Marlin style
        // writes `Tn` first), so both are watched.
        'M' => {
          if word.value == 6.0 {
            self.split = true;
          }
        }
        'T' => {
          self.tool = whole(word.value)
            .filter(|tool| *tool > 0)
            .ok_or_else(|| ReadError::new(number, text, format!("T{} is not a tool number", word.value)))?;
          self.split = true;
        }
        'S' => {
          self.spindle = whole(word.value).unwrap_or(0);
        }
        'X' => words_of_motion.x = Some(word.value),
        'Y' => words_of_motion.y = Some(word.value),
        'Z' => words_of_motion.z = Some(word.value),
        'I' => words_of_motion.i = Some(word.value),
        'J' => words_of_motion.j = Some(word.value),
        'F' => words_of_motion.f = Some(word.value),
        'R' => words_of_motion.radius = true,
        // Line and program numbers and the parameters of blocks that carry no motion here.
        'N' | 'O' | 'P' | 'Q' | 'L' => {}
        other => {
          return Err(ReadError::new(
            number,
            text,
            format!("unknown word {other}"),
          ));
        }
      }
    }
    if let Some(code) = motion {
      self.motion(number, text, code, &words_of_motion)?;
    }
    Ok(())
  }

  /// Apply one motion, recording it in the current segment.
  fn motion(
    &mut self,
    number: usize,
    text: &str,
    code: u32,
    words: &Motion,
  ) -> Result<(), ReadError> {
    let Motion { x, y, z, i, j, radius, f } = *words;
    let to = Point3::new(x.unwrap_or(self.x), y.unwrap_or(self.y), z.unwrap_or(self.z));
    let movement = match code {
      0 => {
        // The emitter writes a rapid with X/Y words and a retract with only Z; the two are timed
        // alike, so the inference is about the kind, never the duration.
        if x.is_none() && y.is_none() {
          Move::Retract { to }
        } else {
          Move::Rapid { to }
        }
      }
      1 => Move::Feed { to },
      2 | 3 => {
        if radius && i.is_none() && j.is_none() {
          return Err(ReadError::new(
            number,
            text,
            "an arc written with R instead of I/J is not read",
          ));
        }
        if i.is_none() && j.is_none() {
          return Err(ReadError::new(
            number,
            text,
            "an arc without I or J has no centre",
          ));
        }
        let center = Point2::new(self.x + i.unwrap_or(0.0), self.y + j.unwrap_or(0.0));
        let ccw = code == 3;
        // A `Z` word on an arc is a descent around the circle: the emitter writes it only through
        // the helical blocks, whose template carries `[Z]` where an arc's cannot.
        if to.z.mm() != self.z {
          Move::Helix { to, center, ccw }
        } else {
          Move::Arc { to, center, ccw }
        }
      }
      _ => unreachable!("only G0-G3 reach a motion"),
    };

    // A descent with no XY word is the plunge block, so its `F` is the plunge rate; every other
    // `F` is the feed rate.
    let plunge_line = code == 1 && x.is_none() && y.is_none() && to.z.mm() < self.z;
    if let Some(rate) = f {
      // A rate change with moves already in the segment means the program crossed a segment
      // boundary the text did not mark: start a new segment so each move keeps its own rate.
      if !plunge_line {
        // Only a segment that already wrote its own feed rate can be contradicted: before
        // that, a rate is the segment's first word and belongs to all of its moves, the entry
        // rapid included.
        let written = self.segment.as_ref().and_then(|segment| segment.feed);
        if written.is_some_and(|written| written != rate) {
          self.flush();
        }
      }
      if plunge_line {
        self.plunge = Some(rate);
      } else {
        self.feed = Some(rate);
      }
    }

    let segment = self.begin();
    segment.moves.push(movement);
    if let Some(rate) = f {
      if plunge_line {
        segment.plunge = Some(rate);
      } else {
        segment.feed = Some(rate);
      }
    }
    self.x = to.x.mm();
    self.y = to.y.mm();
    self.z = to.z.mm();
    Ok(())
  }

  /// The segment the next move belongs to, starting one at a boundary.
  fn begin(&mut self) -> &mut Pending {
    if self.split || self.segment.is_none() {
      self.flush();
      self.segment = Some(Pending {
        feed_at_start: self.feed,
        plunge_at_start: self.plunge,
        feed: None,
        plunge: None,
        tool: self.tool,
        spindle: self.spindle,
        moves: Vec::new(),
      });
      self.split = false;
    }
    self.segment.as_mut().expect("just started")
  }

  /// Close the segment being read, if it holds any move.
  fn flush(&mut self) {
    let Some(pending) = self.segment.take() else {
      return;
    };
    if pending.moves.is_empty() {
      return;
    }
    let feed_rate = pending.feed.or(pending.feed_at_start).unwrap_or(0.0);
    // A segment that wrote no plunge rate keeps the last one the program wrote; a program that
    // never wrote one has nothing to recover, and the feed rate is the only rate it declared.
    let plunge_rate = pending.plunge.or(pending.plunge_at_start).unwrap_or(feed_rate);
    self.segments.push(Segment {
      name: format!("segment {}", self.segments.len() + 1),
      tool_number: pending.tool,
      // A G-code program names a tool but never its shape: no diameter is invented here.
      tool: ToolShape::cylinder(Length::ZERO),
      feed_rate,
      plunge_rate,
      spindle_speed: pending.spindle,
      moves: pending.moves,
    });
  }
}

/// Split a line into its code and the comments it carries (`(…)` and `;…`).
fn split_comments(line: &str) -> Result<(String, Vec<String>), String> {
  let mut code = String::new();
  let mut comments = Vec::new();
  let mut rest = line;
  loop {
    let Some(open) = rest.find(['(', ';']) else {
      code.push_str(rest);
      break;
    };
    code.push_str(&rest[..open]);
    if rest.as_bytes()[open] == b';' {
      comments.push(rest[open + 1..].to_owned());
      break;
    }
    let tail = &rest[open + 1..];
    let Some(close) = tail.find(')') else {
      return Err("unterminated comment".to_owned());
    };
    comments.push(tail[..close].to_owned());
    rest = &tail[close + 1..];
  }
  Ok((code, comments))
}

/// One line's words, in order.
fn parse_words(line: &str) -> Result<Vec<Word>, String> {
  let chars: Vec<char> = line.chars().collect();
  let mut words = Vec::new();
  let mut index = 0;
  while index < chars.len() {
    let letter = chars[index];
    if letter.is_whitespace() {
      index += 1;
      continue;
    }
    if !letter.is_ascii_alphabetic() {
      return Err(format!("unexpected character {letter:?}"));
    }
    let letter = letter.to_ascii_uppercase();
    let mut end = index + 1;
    while end < chars.len() && matches!(chars[end], '0'..='9' | '.' | '+' | '-') {
      end += 1;
    }
    let raw: String = chars[index + 1..end].iter().collect();
    if raw.is_empty() {
      return Err(format!("word {letter} carries no number"));
    }
    let value: f64 = raw
      .parse()
      .map_err(|_| format!("word {letter} carries an invalid number {raw:?}"))?;
    if !value.is_finite() {
      return Err(format!("word {letter} carries a non-finite number {raw:?}"));
    }
    words.push(Word { letter, value });
    index = end;
  }
  Ok(words)
}

/// A word's value as a whole, non-negative number, for codes and indices.
fn whole(value: f64) -> Option<u32> {
  if value >= 0.0 && value.fract() == 0.0 && value <= f64::from(u32::MAX) {
    Some(value as u32)
  } else {
    None
  }
}
