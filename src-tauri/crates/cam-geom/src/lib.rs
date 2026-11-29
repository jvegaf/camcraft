//! 2D geometry kernel: points, segments, arcs, bulged contours, chaining, tessellation and
//! contour offsetting.
//!
//! # Invariants
//!
//! * All coordinates are **millimetres** (`f64`), the invariant the `cam-units` crate establishes for
//!   the whole pipeline.
//! * Arcs are **first-class**. Nothing in this crate pre-tessellates a contour: tessellation is an
//!   explicit, tolerance-driven operation that only the renderer and the simulator ask for. This is
//!   what lets an arc authored in a document reach the post-processor as a `G2`/`G3` move.
//! * Every operation that compares positions takes an explicit `tolerance`, because chaining and
//!   joining decisions are tolerance problems, not exact-arithmetic problems.
//!
//! Must not depend on `cam-store`, `cam-model`, `cam-post` or any UI crate.

#![warn(missing_docs)]

mod arc;
pub mod boolean;
mod chain;
mod contour;
pub mod distance;
pub mod edit;
pub mod intersect;
pub mod join;
pub mod offset;
mod point;
pub mod primitive;
pub mod region;
pub mod region_offset;
mod segment;
pub mod tolerance;
pub mod transform;
pub mod trim;
pub mod validate;
pub mod winding;

pub use arc::Arc;
pub use chain::{chain, Chained};
pub use contour::{Contour, Vertex};
pub use distance::segment_to_segment;
pub use point::{Bounds, Point2, Vec2};
pub use segment::{LineSeg, NearestPoint, Segment};
pub use tolerance::{
  ArcPolicy, Simplify, TolerancePolicy, DEFAULT_CHORD, DEFAULT_EPSILON, DEFAULT_RESOLUTION,
};

/// Default comparison tolerance for chaining and joining, in millimetres.
///
/// The kernel's comparison floor, [`DEFAULT_EPSILON`], rather than a literal that happens to match it:
/// chaining and joining answer the same question comparison does — are these two descriptions of the
/// same boundary close enough to be one edge — so they carry the same number and the same argument.
/// One hundredth of a millimetre, 5–20× finer than the `0.05`–`0.2` mm repeatability of the desktop
/// routers these toolpaths are for. It is not a precision target: the granularity that must stay
/// finer is [`DEFAULT_RESOLUTION`], and the two are deliberately separate.
pub const DEFAULT_TOLERANCE: f64 = DEFAULT_EPSILON;

/// Upper bound on tessellation segments for a single arc or curve.
///
/// A tolerance far below the arc radius must not be able to allocate without limit.
pub const MAX_TESSELLATION_STEPS: usize = 4096;

/// Errors produced by the geometry kernel.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GeomError {
  /// A contour needs at least two vertices.
  #[error("a contour needs at least two vertices, got {vertices}")]
  ContourTooShort {
    /// Number of vertices supplied.
    vertices: usize,
  },
  /// An arc could not be built from the supplied definition.
  #[error("degenerate arc: {reason}")]
  DegenerateArc {
    /// What made the definition degenerate.
    reason: &'static str,
  },
  /// An offset collapsed a contour, usually because the distance exceeds the feature size.
  #[error("offset collapsed the contour: {reason}")]
  OffsetCollapsed {
    /// What collapsed.
    reason: &'static str,
  },
  /// A builder was asked for a shape that cannot exist.
  #[error("invalid primitive: {reason}")]
  InvalidPrimitive {
    /// What made the request impossible.
    reason: &'static str,
  },
  /// An edit was refused because it would break the contour.
  #[error("edit refused: {reason}")]
  EditRefused {
    /// Why the edit could not be applied.
    reason: &'static str,
  },
}
