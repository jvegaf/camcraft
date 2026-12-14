/**
 * Geometry core of the 2D board view (131 T3, S4 + S9 + S10).
 *
 * The payload is `board_geometry` (`cam-board-geometry@1`) verbatim: millimetres in document
 * coordinates, `points` flat (`x0,y0,x1,y1,…`), no transform. This module owns the arithmetic the
 * canvas only draws — the world↔screen transform (Y up), fit-to-bounds, zoom around a cursor, pan,
 * grid step selection — so it can be tested without a canvas. `BoardCanvas.svelte` draws exactly
 * what these functions return and computes no coordinate of its own.
 */

export type Bounds = {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
};

export type Contour = { id: string; points: number[]; closed: boolean };
export type Drill = { id: string; x: number; y: number; diameter: number };
export type Slot = {
  id: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  width: number;
};

export type BoardLayer = {
  id: string;
  name: string;
  role: string;
  side: string;
  visible: boolean;
  color: string;
  bounds: Bounds | null;
  contours: Contour[];
  drills: Drill[];
  slots: Slot[];
};

export type BoardGeometry = {
  schema: string;
  units: string;
  bounds: Bounds | null;
  layers: BoardLayer[];
};

/**
 * Screen placement of the world: `screenX = offsetX + worldX * scale`,
 * `screenY = offsetY - worldY * scale` (Y up, so larger world Y is a smaller screen Y).
 * `scale` is pixels per millimetre.
 */
export type ViewTransform = { scale: number; offsetX: number; offsetY: number };

export type ScreenPoint = { x: number; y: number };
export type WorldPoint = { x: number; y: number };

/** Scale limits, in pixels per millimetre. */
export const MIN_SCALE = 0.05;
export const MAX_SCALE = 500;

/** Minor grid lines are skipped when they would be closer than this many pixels. */
export const MIN_GRID_PX = 4;

/** Padding between the board and the viewport edge on fit, in CSS pixels. */
export const FIT_PADDING_PX = 24;

const MINOR_MM = 1;
const MAJOR_MM = 10;

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/**
 * Fit `bounds` into a `width`×`height` viewport with `padding` pixels of margin, centred.
 * A board with no extent on one axis still fits (that axis does not constrain the scale), and a
 * board collapsed to a point uses 1 px/mm rather than an infinite scale.
 */
export function fitToBounds(
  bounds: Bounds,
  width: number,
  height: number,
  padding = FIT_PADDING_PX
): ViewTransform {
  const usableWidth = Math.max(1, width - padding * 2);
  const usableHeight = Math.max(1, height - padding * 2);
  const boardWidth = bounds.maxX - bounds.minX;
  const boardHeight = bounds.maxY - bounds.minY;

  const candidates: number[] = [];
  if (boardWidth > 0) candidates.push(usableWidth / boardWidth);
  if (boardHeight > 0) candidates.push(usableHeight / boardHeight);
  const scale = clamp(
    candidates.length === 0 ? 1 : Math.min(...candidates),
    MIN_SCALE,
    MAX_SCALE
  );

  const centreX = (bounds.minX + bounds.maxX) / 2;
  const centreY = (bounds.minY + bounds.maxY) / 2;
  return {
    scale,
    offsetX: width / 2 - centreX * scale,
    offsetY: height / 2 + centreY * scale
  };
}

/** One press of a zoom command multiplies the scale by this factor (145 T1, S2). */
export const ZOOM_STEP = 1.5;

export function worldToScreen(
  view: ViewTransform,
  x: number,
  y: number
): ScreenPoint {
  return {
    x: view.offsetX + x * view.scale,
    y: view.offsetY - y * view.scale
  };
}

export function screenToWorld(
  view: ViewTransform,
  x: number,
  y: number
): WorldPoint {
  return {
    x: (x - view.offsetX) / view.scale,
    y: (view.offsetY - y) / view.scale
  };
}

/**
 * Scale by `factor` around a screen point, keeping the world point under that point fixed even when
 * the requested scale is clamped.
 */
export function zoomAt(
  view: ViewTransform,
  screenX: number,
  screenY: number,
  factor: number,
  minScale = MIN_SCALE,
  maxScale = MAX_SCALE
): ViewTransform {
  const anchor = screenToWorld(view, screenX, screenY);
  const scale = clamp(view.scale * factor, minScale, maxScale);
  return {
    scale,
    offsetX: screenX - anchor.x * scale,
    offsetY: screenY + anchor.y * scale
  };
}

/** Move the drawing by exactly a pixel delta. */
export function panBy(
  view: ViewTransform,
  dx: number,
  dy: number
): ViewTransform {
  return {
    scale: view.scale,
    offsetX: view.offsetX + dx,
    offsetY: view.offsetY + dy
  };
}

/**
 * Put a board point at the centre of a `width`×`height` viewport, keeping the scale untouched
 * (145 T1, S3: the zoom is intact, only the framing moves).
 */
export function centreOn(
  view: ViewTransform,
  xMm: number,
  yMm: number,
  width: number,
  height: number
): ViewTransform {
  return {
    scale: view.scale,
    offsetX: width / 2 - xMm * view.scale,
    offsetY: height / 2 + yMm * view.scale
  };
}

/** A board point an operator typed, in millimetres. */
export type JumpTarget = { x: number; y: number };

// One number as an operator types it: a sign, digits and an optional fraction or exponent. `Number`
// would also read `0x1f`, `Infinity` and an empty string, so the text is matched before converting.
const NUMBER = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/;

/**
 * Read the coordinate an operator typed at `Jump to location`: `(30, 40)`, `30,40` or `30 40`.
 *
 * Answers `null` for anything that is not exactly two numbers, so the command can refuse a
 * non-numeric value and leave the view where it was instead of centring on a made-up point.
 */
export function parseJumpTarget(text: string): JumpTarget | null {
  const surrounded = /^\(([^()]*)\)$/.exec(text.trim());
  const body = (surrounded ? surrounded[1] : text).trim();
  const parts = body.split(/\s*,\s*|\s+/);
  if (parts.length !== 2) return null;
  if (!parts.every(part => NUMBER.test(part))) return null;
  const [x, y] = parts.map(Number);
  // An exponent can overflow to `Infinity` even though the text matched: no coordinate is centred
  // on a value that has no position.
  if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
  return { x, y };
}

/**
 * Which grid lines to draw at this scale.
 *
 * The minor is 1 mm while it is at least `minPx` apart; the major is a decade above the minor, or —
 * when the minor is too dense to draw — the 10 mm major itself climbs the decade series until it
 * clears `minPx`. So no returned step is closer than `minPx` (the zoom-out limit would otherwise
 * paint a solid field), and the deeper zoom is the only win: the grid never disappears entirely.
 */
export function gridStep(
  scale: number,
  minorMm = MINOR_MM,
  majorMm = MAJOR_MM,
  minPx = MIN_GRID_PX
): { minor: number | null; major: number } {
  if (
    !Number.isFinite(scale) ||
    scale <= 0 ||
    !Number.isFinite(minorMm) ||
    minorMm <= 0 ||
    !Number.isFinite(majorMm) ||
    majorMm <= 0 ||
    !Number.isFinite(minPx) ||
    minPx <= 0
  ) {
    // A malformed scale has no spacing to draw: the caller keeps a positive default rather than a
    // step that could spin a `for` loop forever.
    return { minor: null, major: MAJOR_MM };
  }

  const minor = minorMm * scale >= minPx ? minorMm : null;
  let major = minor !== null ? minor * 10 : majorMm;
  while (major * scale < minPx) {
    major *= 10;
  }
  return { minor, major };
}

/** The millimetre readout for a screen point. */
export function millimetresAt(
  view: ViewTransform,
  screenX: number,
  screenY: number
): WorldPoint {
  return screenToWorld(view, screenX, screenY);
}

/** Whether a payload carries any primitive at all, i.e. whether there is anything to draw. */
export function hasGeometry(geometry: BoardGeometry | null): boolean {
  if (!geometry) return false;
  return geometry.layers.some(
    layer =>
      layer.contours.length > 0 ||
      layer.drills.length > 0 ||
      layer.slots.length > 0
  );
}

/** Same board extent, so a new payload of the same board does not move the view. */
export function sameBounds(a: Bounds | null, b: Bounds | null): boolean {
  if (a === null || b === null) return a === b;
  return (
    a.minX === b.minX &&
    a.minY === b.minY &&
    a.maxX === b.maxX &&
    a.maxY === b.maxY
  );
}

/**
 * The grab radius of a canvas click, in CSS pixels (145 T3, S8).
 *
 * A stroke has no width a pointer can land inside, so the canvas divides its own
 * pixels-per-millimetre scale into this to get the hit-test tolerance: a click a few pixels off a
 * primitive still selects the layer that drew it, at any zoom. The pure `pickLayerAt` default is
 * the millimetre radius used when no view scale is known (a test, or a caller without a view).
 */
export const PICK_TOLERANCE_PX = 6;

/** Millimetre hit radius `pickLayerAt` assumes when the caller passes none. */
const DEFAULT_PICK_TOLERANCE_MM = 0.5;

/** Distance between two board points, in millimetres (145 T3, S9). */
export function measureDistanceMm(
  ax: number,
  ay: number,
  bx: number,
  by: number
): number {
  return Math.hypot(bx - ax, by - ay);
}

/** Shortest distance from a point to a segment, in the unit the coordinates are in. */
function pointSegmentDistance(
  px: number,
  py: number,
  ax: number,
  ay: number,
  bx: number,
  by: number
): number {
  const dx = bx - ax;
  const dy = by - ay;
  const lengthSq = dx * dx + dy * dy;
  if (lengthSq === 0) return Math.hypot(px - ax, py - ay);
  const t = clamp(((px - ax) * dx + (py - ay) * dy) / lengthSq, 0, 1);
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy));
}

function contourHits(
  contour: Contour,
  x: number,
  y: number,
  tolerance: number
): boolean {
  const points = contour.points;
  if (points.length < 4) return false;
  for (let i = 0; i + 3 < points.length; i += 2) {
    if (
      pointSegmentDistance(
        x,
        y,
        points[i],
        points[i + 1],
        points[i + 2],
        points[i + 3]
      ) <= tolerance
    ) {
      return true;
    }
  }
  // A closed contour is drawn closed, so its implicit last-to-first segment hits like the rest.
  if (contour.closed) {
    const last = points.length - 2;
    if (
      pointSegmentDistance(
        x,
        y,
        points[last],
        points[last + 1],
        points[0],
        points[1]
      ) <= tolerance
    ) {
      return true;
    }
  }
  return false;
}

/** The layer and the entity one board entity is addressed by (145 T8, S20). */
export type EntitySelection = { layerId: string; entityId: string };

function entityHitAt(
  layer: BoardLayer,
  x: number,
  y: number,
  tolerance: number
): string | null {
  for (const contour of layer.contours) {
    if (contourHits(contour, x, y, tolerance)) return contour.id;
  }
  // A drill is its disc and a slot its thick body: both have an area to press, unlike a contour's
  // stroke. Degenerate primitives the renderer skips (a zero diameter, a zero width) hit nothing.
  for (const drill of layer.drills) {
    if (!(drill.diameter > 0)) continue;
    if (
      Math.hypot(x - drill.x, y - drill.y) <=
      drill.diameter / 2 + tolerance
    ) {
      return drill.id;
    }
  }
  for (const slot of layer.slots) {
    if (!(slot.width > 0)) continue;
    if (
      pointSegmentDistance(x, y, slot.x1, slot.y1, slot.x2, slot.y2) <=
      slot.width / 2 + tolerance
    ) {
      return slot.id;
    }
  }
  return null;
}

/**
 * Which visible layer, and which of its entities, owns the primitive the board point presses
 * (145 T8, S20).
 *
 * The hit rules are `pickLayerAt`'s: a contour is a stroke, not a filled region, a drill is its
 * disc, a slot its body; layers are walked in reverse payload order because the canvas draws them
 * in payload order, so the last match is the one on top; hidden layers own nothing; a negative or
 * non-finite tolerance picks nothing. The entity is the payload's own id, the same id the delete
 * command refuses and removes by. `pickLayerAt` reads its answer from this one hit test.
 */
export function pickEntityAt(
  geometry: BoardGeometry,
  xMm: number,
  yMm: number,
  toleranceMm: number = DEFAULT_PICK_TOLERANCE_MM
): EntitySelection | null {
  if (!Number.isFinite(toleranceMm) || toleranceMm < 0) return null;
  for (let i = geometry.layers.length - 1; i >= 0; i -= 1) {
    const layer = geometry.layers[i];
    if (!layer.visible) continue;
    const entityId = entityHitAt(layer, xMm, yMm, toleranceMm);
    if (entityId !== null) return { layerId: layer.id, entityId };
  }
  return null;
}

/**
 * Which visible layer owns the primitive the board point presses (145 T3, S8).
 *
 * A contour is a stroke, not a filled region: the hole inside an outline is empty space and answers
 * `null`, exactly the "hueco" the criterion tests. A drill is its disc and a slot its body. The
 * layers are walked in reverse payload order because the canvas draws them in payload order, so the
 * last match is the one on top; hidden layers own nothing. A negative or non-finite tolerance picks
 * nothing rather than everything.
 */
export function pickLayerAt(
  geometry: BoardGeometry,
  xMm: number,
  yMm: number,
  toleranceMm: number = DEFAULT_PICK_TOLERANCE_MM
): string | null {
  return pickEntityAt(geometry, xMm, yMm, toleranceMm)?.layerId ?? null;
}

/**
 * The entity selection the published payload still answers for (145 T8, S20).
 *
 * Layer ids are positional (`l1`, `l2`, …) and entity ids repeat across documents, so a selection
 * carried over a refetch would name an entity the document no longer has — exactly the one a delete
 * must never address. The payload is the definition of "the current document's entities", so the
 * answer is self-healing at every read: a selection whose entity, or whose layer, is gone is none.
 * No payload answers none too.
 */
export function pruneEntitySelection(
  geometry: BoardGeometry | null,
  selection: EntitySelection | null
): EntitySelection | null {
  if (!selection || !geometry) return null;
  const layer = geometry.layers.find(item => item.id === selection.layerId);
  if (!layer) return null;
  const present =
    layer.contours.some(entity => entity.id === selection.entityId) ||
    layer.drills.some(entity => entity.id === selection.entityId) ||
    layer.slots.some(entity => entity.id === selection.entityId);
  return present ? selection : null;
}

// --- 145 T6 (S16 + S17): grid settings, snapping, the workspace page and length formatting ------
//
// The stored display settings reach the arithmetic here so the canvas keeps drawing exactly what
// these functions return and computes no coordinate of its own.

/** Millimetres in one inch: the conversion behind the `in` display units (S17). */
export const MM_PER_INCH = 25.4;

/** The display units the length readouts can name; the board itself stays in millimetres. */
export type LengthUnits = 'mm' | 'in';

/** The precision range the readouts accept: `toFixed` beyond six decimals is not a readout. */
const MAX_LENGTH_DECIMALS = 6;

/**
 * Format a board length in the display units the settings name.
 *
 * Millimetres with two decimals is the built-in answer and is byte-identical with the `toFixed(2)`
 * readouts it replaces. Inches divide by `MM_PER_INCH` first. The precision is clamped into what
 * the readouts accept, so a stored value outside the range never throws mid-render.
 */
export function formatBoardLength(
  mm: number,
  units: LengthUnits,
  precision: number
): string {
  const digits = clamp(Math.trunc(precision), 0, MAX_LENGTH_DECIMALS);
  const value = units === 'in' ? mm / MM_PER_INCH : mm;
  return value.toFixed(digits);
}

/**
 * Snap a board point to the grid when it is close enough (S16).
 *
 * Each axis snaps independently to the nearest multiple of its own grid step when it is within
 * `snapMaxMm` of it, so a click near a grid line lands on the line even when the other axis is far
 * from one. A `snapMaxMm` of 0 — the built-in — never moves anything: only a point exactly on the
 * grid is within distance 0, and its snap is the identity. A malformed step or distance snaps
 * nothing rather than guessing.
 */
export function snapToGrid(
  x: number,
  y: number,
  stepX: number,
  stepY: number,
  snapMaxMm: number
): WorldPoint {
  const snap = (value: number, step: number): number => {
    if (
      !Number.isFinite(value) ||
      !Number.isFinite(step) ||
      step <= 0 ||
      !Number.isFinite(snapMaxMm) ||
      snapMaxMm < 0
    ) {
      return value;
    }
    const nearest = Math.round(value / step) * step;
    return Math.abs(value - nearest) <= snapMaxMm ? nearest : value;
  };
  return { x: snap(x, stepX), y: snap(y, stepY) };
}

/** The A4 sheet the workspace can lay, in millimetres: 210 × 297. */
const A4_SHEET_MM = { width: 210, height: 297 };

/**
 * The workspace page rectangle the canvas draws (S16), in board millimetres, centred on the board
 * origin. Only `A4` lays a sheet today; any other name — or no setting at all — is no page. The
 * orientation follows the board: a board wider than it is tall lies on a landscape sheet, so the
 * long 297 mm edge runs along X; a tall board, or no board to judge by, lies portrait.
 */
export function workspaceRectMm(
  workspace: string | null,
  bounds: Bounds | null
): Bounds | null {
  if (workspace !== 'A4') return null;
  const boardWidth = bounds ? bounds.maxX - bounds.minX : 0;
  const boardHeight = bounds ? bounds.maxY - bounds.minY : 0;
  const landscape = boardWidth > boardHeight;
  const pageWidth = landscape ? A4_SHEET_MM.height : A4_SHEET_MM.width;
  const pageHeight = landscape ? A4_SHEET_MM.width : A4_SHEET_MM.height;
  return {
    minX: -pageWidth / 2,
    minY: -pageHeight / 2,
    maxX: pageWidth / 2,
    maxY: pageHeight / 2
  };
}
