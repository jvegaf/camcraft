//! Explicit tolerance policy for the geometry kernel.
//!
//! A single object carries every tolerance an operation may need, so no public operation invents its
//! own literal and no tolerance is read from ambient state. This is the kernel's answer to E0.3 and
//! to §5.2 of `docs/SYSTEM_DESIGN_CAMCRAFT.md`: tolerance is a parameter, never a literal and never
//! an environment.

/// How arcs are handled when an operation must choose between keeping them exact and flattening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArcPolicy {
  /// Keep arcs as arcs wherever the operation can.
  Preserve,
  /// Flatten arcs to chords, staying within the given chord error in millimetres.
  Flatten {
    /// Maximum chord error, in millimetres.
    chord: f64,
  },
}

/// How (and whether) contours are simplified.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Simplify {
  /// No simplification.
  Off,
  /// Drop points that stay collinear within `epsilon`, in millimetres.
  Collinear {
    /// Collinearity tolerance, in millimetres.
    epsilon: f64,
  },
  /// Douglas–Peucker simplification within `epsilon`, in millimetres.
  DouglasPeucker {
    /// Maximum deviation, in millimetres.
    epsilon: f64,
  },
}

/// The tolerance policy a geometric operation runs under.
///
/// `chord` bounds the error of a chord against the true curve when tessellating; `epsilon` bounds
/// point and area comparisons; `resolution` is the kernel's own computational granularity. `arc` and
/// `simplify` describe how arcs and simplification are treated when an operation has that choice to
/// make. Nothing in the kernel constructs a policy on its own: callers pass one in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TolerancePolicy {
  /// Maximum chord error when tessellating, in millimetres.
  pub chord: f64,
  /// Comparison tolerance for points and areas, in millimetres.
  pub epsilon: f64,
  /// The kernel's computational resolution, in millimetres.
  ///
  /// This is **not** a precision target and it never reaches the part: it is how finely the
  /// arrangement has to *distinguish* geometry so it does not fuse two pieces that are genuinely
  /// different. It says nothing about what the output may be wrong by, and it is not derived from the
  /// repeatability of any machine — the number that is derived from the machine is [`Self::epsilon`].
  ///
  /// The two exist separately because they answer different questions. `epsilon` asks "are these two
  /// descriptions of one boundary the same edge?" and may be as coarse as the machine's ability to
  /// hold a feature; `resolution` asks "are these two pieces different features at all?" and must
  /// stay finer than the finest geometry the kernel is asked to keep apart. Folding the second into
  /// the first is what turns a coarse comparison tolerance into a resolution limit: pieces shorter
  /// than the band become unclassifiable and the whole layer refuses.
  pub resolution: f64,
  /// Arc handling policy.
  pub arc: ArcPolicy,
  /// Simplification policy.
  pub simplify: Simplify,
}

/// Canonical comparison tolerance, in millimetres (one hundredth of a millimetre).
///
/// This is the floor: the strictest geometric tolerance the kernel may use, and nothing in it may be
/// finer (task 117 S11). It is **not** a precision target. It is how far two descriptions of one
/// boundary may differ before the kernel calls them the same edge — so the value is derived from the
/// machine and not from arithmetic: the desktop routers these toolpaths are for repeat to `0.05`–`0.2`
/// mm, and `0.01` mm is 5–20× finer than the best of them. Finer would compare accuracy the machine
/// cannot repeat; coarser would let a real feature of the part become a rounding decision.
///
/// It is also not [`DEFAULT_RESOLUTION`]. The comparison tolerance says when two boundaries are one
/// edge and may be as coarse as the machine; the resolution says when two pieces are the same piece and
/// must stay finer than the finest geometry the kernel is asked to keep apart. Folding the second into
/// the first is what once turned this number into a minimum feature size (task 117 L17, task 118).
///
/// It shipped at `1.0e-6` mm until task 118 T2 made the arrangement hold this floor, and for a while it
/// was documented as "one micrometre", which is `1.0e-3` mm — three orders of magnitude wrong.
pub const DEFAULT_EPSILON: f64 = 0.01;

/// Canonical chord/tessellation tolerance, in millimetres (one hundredth of a millimetre).
///
/// A chord error: how far a tessellated segment may lie from the true curve it stands in for. That is a
/// representation error and not a machine accuracy, but it is bounded by the same machine argument as
/// [`DEFAULT_EPSILON`] — a `0.01` mm arrow height is 5–20× below the `0.05`–`0.2` mm repeatability of a
/// desktop router, so flattening never throws away accuracy the machine could have held, and it stays
/// coarse enough that a page of text outlines does not explode into millions of segments.
///
/// It equals [`DEFAULT_EPSILON`] because both bound the same thing from the same argument — how far a
/// recorded representation may be from the true boundary — but they answer different questions and
/// neither follows the other: comparison decides identity between two descriptions of a boundary, chord
/// decides how roughly one curve may be replaced by segments. It shipped at `1.0e-3` mm, a 1 µm arrow
/// height, until task 118 T2.
pub const DEFAULT_CHORD: f64 = 0.01;

/// The kernel's canonical computational resolution, in millimetres (one micrometre).
///
/// Not a precision target: it is the granularity at which the arrangement tells pieces apart, and it
/// exists so that a coarse [`DEFAULT_EPSILON`] cannot double as a minimum feature size. It is
/// justified numerically, twice over:
///
/// - `f64` noise at job scale is about `1.0e-9` mm (a 300 mm coordinate has an ULP near `6.0e-14` mm;
///   a chain of a few hundred operations stays three to four decades above that), so `1.0e-6` mm is
///   three decades clear of arithmetic noise.
/// - The finest *real* feature this kernel has had to keep apart is the `4.7e-5` mm (47 nm) centre
///   offset between two caps of `substitute-eagle/outline.gbr` (task 115). At `1.0e-6` mm the kernel
///   resolves that 47× finer than the feature, so two pieces 5e-5 mm apart are two pieces and not one.
///
/// This is the value the old `DEFAULT_EPSILON` carried while it was doing both jobs; keeping it under
/// its own name is the whole point of the split. With [`DEFAULT_EPSILON`] at the floor the two differ
/// by four decades instead of being one number under two names.
pub const DEFAULT_RESOLUTION: f64 = 1.0e-6;

impl TolerancePolicy {
  /// The canonical policy: the kernel's floor for comparison and chord error, the kernel's
  /// computational resolution, arcs preserved, no simplification. The two tolerances are one hundredth
  /// of a millimetre — 5–20× finer than the `0.05`–`0.2` mm repeatability of the desktop routers these
  /// toolpaths are for, justified in [`DEFAULT_EPSILON`] and [`DEFAULT_CHORD`] — and they are the
  /// strictest geometric tolerances the kernel may use. [`DEFAULT_RESOLUTION`] is not a geometric
  /// tolerance and not the floor: it is the separate, finer granularity at which the arrangement tells
  /// two pieces apart (task 117 S13), and it never reaches the part.
  pub const fn standard() -> Self {
    Self {
      chord: DEFAULT_CHORD,
      epsilon: DEFAULT_EPSILON,
      resolution: DEFAULT_RESOLUTION,
      arc: ArcPolicy::Preserve,
      simplify: Simplify::Off,
    }
  }

  /// A policy that uses the same value for comparison and for chord error.
  ///
  /// `resolution` is deliberately **not** set from `tolerance`: the caller is choosing how far two
  /// descriptions of one boundary may differ, which is a product decision, while the granularity the
  /// arrangement needs to tell apart pieces it is asked to keep distinct is the kernel's own. Setting
  /// it here would recreate the defect the split exists to remove.
  pub const fn uniform(tolerance: f64) -> Self {
    Self {
      chord: tolerance,
      epsilon: tolerance,
      resolution: DEFAULT_RESOLUTION,
      arc: ArcPolicy::Preserve,
      simplify: Simplify::Off,
    }
  }

  /// Return a copy with a different epsilon (comparison) tolerance.
  pub const fn with_epsilon(self, epsilon: f64) -> Self {
    Self { epsilon, ..self }
  }

  /// Return a copy with a different chord (tessellation) tolerance.
  pub const fn with_chord(self, chord: f64) -> Self {
    Self { chord, ..self }
  }

  /// Return a copy with a different arc policy.
  pub const fn with_arc(self, arc: ArcPolicy) -> Self {
    Self { arc, ..self }
  }

  /// Return a copy with a different simplification policy.
  pub const fn with_simplify(self, simplify: Simplify) -> Self {
    Self { simplify, ..self }
  }

  /// Return a copy with a different computational resolution.
  pub const fn with_resolution(self, resolution: f64) -> Self {
    Self {
      resolution,
      ..self
    }
  }

  /// The band the kernel answers its *numerical* questions under, in millimetres.
  ///
  /// The kernel asks two different questions and keeps two different numbers for them. "Are these two
  /// descriptions of one boundary the same **edge**?" is the caller's, and [`Self::epsilon`] answers it:
  /// it may be as coarse as the machine can hold a feature. "Is this crossing the **same crossing**, is
  /// this piece end the **same junction**, do these two curves meet at all?" are questions about the
  /// arithmetic the kernel just performed, and they are answered by [`Self::resolution`] — the
  /// granularity at which the arrangement welds two piece ends into one vertex — because a numerical
  /// answer coarser than that welding leaves pieces the walk cannot pair.
  ///
  /// It is [`Self::resolution`], never above [`Self::epsilon`]: the ordering between the two only holds
  /// one way (a resolution coarser than the comparison tolerance would fuse what the caller calls one
  /// edge), so a caller who compares at one nanometre gets a band no coarser than one nanometre while a
  /// caller at the hundredth-of-a-millimetre floor gets the kernel's own micrometre. For a policy whose
  /// comparison tolerance is at or below the kernel's resolution it is therefore exactly `epsilon`; for
  /// the floor this crate ships, which compares four decades coarser than the resolution, it is the
  /// resolution — so a coarse comparison tolerance cannot double as a minimum feature size (task 118).
  pub fn numerical(self) -> f64 {
    self.resolution.min(self.epsilon)
  }

  /// A policy whose epsilon and chord are both `tolerance` millimetres.
  pub const fn of(tolerance: f64) -> Self {
    Self::uniform(tolerance)
  }

  /// A policy using `epsilon` for comparisons and the canonical chord tolerance for tessellation.
  pub const fn with_default_chord(epsilon: f64) -> Self {
    Self {
      chord: DEFAULT_CHORD,
      epsilon,
      resolution: DEFAULT_RESOLUTION,
      arc: ArcPolicy::Preserve,
      simplify: Simplify::Off,
    }
  }

  /// A policy using the canonical epsilon and `chord` for tessellation.
  pub const fn with_default_epsilon(chord: f64) -> Self {
    Self {
      chord,
      epsilon: DEFAULT_EPSILON,
      resolution: DEFAULT_RESOLUTION,
      arc: ArcPolicy::Preserve,
      simplify: Simplify::Off,
    }
  }
}

impl Default for TolerancePolicy {
  fn default() -> Self {
    Self::standard()
  }
}
