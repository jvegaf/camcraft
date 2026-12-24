<script module lang="ts">
import type {
  PlanMove,
  PlanOverlay
} from '$lib/components/workbench/workbench.svelte';

// 154 T4 (S2, gap B1): the plan overlay colours are distinct from the grid, the workspace sheet,
// the measure trace, the selection highlight and the layer colours, so tool motion never reads as
// board geometry or as viewport chrome.
export const PLAN_CUT_COLOUR = '#5ce1b8';
export const PLAN_TRAVEL_COLOUR = 'rgba(92,225,184,0.35)';

export type PlanPaths = { cut: Path2D; travel: Path2D };

function appendPlanMove(path: Path2D, move: PlanMove): void {
  path.moveTo(move.from[0], move.from[1]);
  const [tx, ty] = move.to;
  const arc = move.arc;
  if (!arc) {
    path.lineTo(tx, ty);
    return;
  }
  const [cx, cy] = arc.center;
  const rStart = Math.hypot(move.from[0] - cx, move.from[1] - cy);
  const rEnd = Math.hypot(tx - cx, ty - cy);
  // The DTO's `arc` names a centre and an orientation but no radius or helix interpolation. When
  // start and end share a radius around that centre we sample the circular arc in the board plane
  // (one straight chord would hide the curve); otherwise we approximate with the straight chord.
  if (!(rStart > 0) || Math.abs(rStart - rEnd) > 1e-6) {
    path.lineTo(tx, ty);
    return;
  }
  const startAngle = Math.atan2(move.from[1] - cy, move.from[0] - cx);
  const endAngle = Math.atan2(ty - cy, tx - cx);
  const fullTurn = Math.PI * 2;
  const sweep = arc.ccw
    ? (endAngle - startAngle + fullTurn) % fullTurn
    : (startAngle - endAngle + fullTurn) % fullTurn;
  // A zero sweep means start and end are the same point: drawing a full circle here would invent
  // motion the plan never published.
  if (sweep < 1e-9) {
    path.lineTo(tx, ty);
    return;
  }
  const steps = Math.max(2, Math.ceil((sweep / Math.PI) * 12));
  for (let i = 1; i <= steps; i++) {
    if (i === steps) {
      path.lineTo(tx, ty);
    } else {
      const angle = arc.ccw
        ? startAngle + (sweep * i) / steps
        : startAngle - (sweep * i) / steps;
      path.lineTo(cx + rStart * Math.cos(angle), cy + rStart * Math.sin(angle));
    }
  }
}

/** One solid path for cut motion and one dashed path for rapid/retract travel, in board mm. */
export function buildPlanPaths(plan: PlanOverlay): PlanPaths {
  const cut = new Path2D();
  const travel = new Path2D();
  for (const segment of plan.segments) {
    for (const move of segment.moves) {
      appendPlanMove(move.kind === 'cut' ? cut : travel, move);
    }
  }
  return { cut, travel };
}
</script>

<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { css } from 'styled-system/css';
import { onMount } from 'svelte';
import {
  refreshDisplaySettings,
  setPointerPosition,
  setViewportZoom,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';
import {
  cancelMeasure,
  clearBrowserSelection,
  deleteSelectedEntity,
  pruneEntitySelectionInView,
  recordMeasurePoint,
  selectAllVisibleLayers,
  selectEntityAt,
  workbenchView
} from '$lib/components/workbench/workbenchView.svelte';
import {
  type BoardGeometry,
  type BoardLayer,
  type Bounds,
  centreOn,
  fitToBounds,
  gridStep,
  hasGeometry,
  millimetresAt,
  PICK_TOLERANCE_PX,
  panBy,
  pickEntityAt,
  type ScreenPoint,
  sameBounds,
  screenToWorld,
  snapToGrid,
  type ViewTransform,
  workspaceRectMm,
  worldToScreen,
  ZOOM_STEP,
  zoomAt
} from './boardView';
import {
  type BoardViewSurface,
  registerBoardViewSurface,
  setBoardViewFrame
} from './boardViewCommands';

// Organism (131 T3, S3 + S4 + S8 + S9 + S10). The viewport is a top-down 2D board view in
// millimetres with Y up, drawn on a plain `Canvas2D` from the `board_geometry` payload of the open
// document. Every coordinate it draws comes from `boardView.ts`; this file only rasterises.
//
// Three facts shape the renderer:
// - A real board carries tens of thousands of points, so the paths are built once per payload (one
//   `Path2D` per layer, per primitive kind) and panning/zooming only re-strokes them (S10).
// - The view belongs to one board: a payload with a different extent than the previous one fits the
//   board again, while re-rendering with the same extent keeps the operator's pan and zoom.
// - Nothing is invented. A rejected command says so, and a payload without primitives says there is
//   no geometry instead of leaving an empty rectangle.

let canvas = $state<HTMLCanvasElement>();

let geometry = $state<BoardGeometry | null>(null);
let errorText = $state('');

// 145 T3 (S8 + S9): the click is a pointer that comes back near where it went down. `downPoint`
// holds that start so a pan ending far away never runs the hit test or the measurement.
const CLICK_SLOP_PX = 3;
let downPoint: ScreenPoint | null = null;

// The measurement trace colour: drawn over the layers, dashed, in the same warm tone the origin
// axes use, so a measure line never reads as board geometry.
const MEASURE_COLOUR = '#ffd166';

// 145 T8 (S20): the selected entity's highlight — a cool tone neither the grid, the measure trace
// nor the workspace sheet use, so the one entity the operator picked never reads as other geometry.
const SELECTION_COLOUR = 'rgba(124,199,255,0.95)';

type SlotPath = { width: number; path: Path2D };
type LayerPaths = {
  layer: BoardLayer;
  contours: Path2D | null;
  drills: Path2D | null;
  slots: SlotPath[];
};

// Imperative render state, never reactive: a pan or zoom must not rebuild the paths.
let layerPaths: LayerPaths[] = [];
// The plan paths are cached by plan identity and revision for the same reason.
let cachedPlan: PlanOverlay | null = null;
let cachedPlanRevision = -1;
let planPaths: PlanPaths | null = null;
let view: ViewTransform | null = null;
let fittedBounds: Bounds | null = null;
let viewportWidth = 0;
let viewportHeight = 0;
let pixelRatio = 1;
let dragging = false;
let lastPointer = { x: 0, y: 0 };
let lastDocumentKey: string | null = null;
// Only the newest in-flight `board_geometry` request may land: document changes can overlap.
let loadRequest = 0;

const wrap = css({
  position: 'absolute',
  inset: '0',
  bg: 'canvas',
  overflow: 'hidden'
});
const surface = css({
  display: 'block',
  width: '100%',
  height: '100%',
  cursor: 'grab',
  touchAction: 'none'
});
const message = css({
  position: 'absolute',
  inset: '0',
  display: 'grid',
  placeItems: 'center',
  px: '16px',
  color: '#d7dde6',
  fontSize: '12px',
  fontFamily: 'mono',
  textAlign: 'center',
  pointerEvents: 'none'
});

function buildLayerPaths(layer: BoardLayer): LayerPaths {
  let contours: Path2D | null = null;
  for (const contour of layer.contours) {
    const points = contour.points;
    if (points.length < 4) continue;
    if (!contours) contours = new Path2D();
    contours.moveTo(points[0], points[1]);
    for (let i = 2; i + 1 < points.length; i += 2) {
      contours.lineTo(points[i], points[i + 1]);
    }
    if (contour.closed) contours.closePath();
  }

  let drills: Path2D | null = null;
  for (const drill of layer.drills) {
    if (!(drill.diameter > 0)) continue;
    if (!drills) drills = new Path2D();
    drills.moveTo(drill.x + drill.diameter / 2, drill.y);
    drills.arc(drill.x, drill.y, drill.diameter / 2, 0, Math.PI * 2);
  }

  // Slots of one layer may have different widths, and a stroke has one width: one path per width.
  const slots = new Map<number, Path2D>();
  for (const slot of layer.slots) {
    if (!(slot.width > 0)) continue;
    let path = slots.get(slot.width);
    if (!path) {
      path = new Path2D();
      slots.set(slot.width, path);
    }
    path.moveTo(slot.x1, slot.y1);
    path.lineTo(slot.x2, slot.y2);
  }

  return {
    layer,
    contours,
    drills,
    slots: [...slots].map(([width, path]) => ({ width, path }))
  };
}

function currentPlanPaths(): PlanPaths | null {
  const plan = workbenchState.plan;
  if (!plan) {
    cachedPlan = null;
    cachedPlanRevision = -1;
    planPaths = null;
    return null;
  }
  if (
    planPaths &&
    cachedPlan === plan &&
    cachedPlanRevision === workbenchState.planRevision
  ) {
    return planPaths;
  }
  cachedPlan = plan;
  cachedPlanRevision = workbenchState.planRevision;
  planPaths = buildPlanPaths(plan);
  return planPaths;
}

function clampTo(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function drawGrid(
  ctx: CanvasRenderingContext2D,
  transform: ViewTransform,
  width: number,
  height: number
) {
  // 145 T6 (S16): the grid is the stored one. `gridStep` is called once per axis with that axis's
  // own step and its decade, so a 0.5 mm `gridX` under a 1 mm `gridY` draws both correctly. The
  // built-ins (1 and 10) are the same call the old fixed grid made.
  const display = workbenchState.displaySettings;
  const xStep = gridStep(transform.scale, display.gridX, display.gridX * 10);
  const yStep = gridStep(transform.scale, display.gridY, display.gridY * 10);
  const topLeft = screenToWorld(transform, 0, 0);
  const bottomRight = screenToWorld(transform, width, height);
  const minX = Math.min(topLeft.x, bottomRight.x);
  const maxX = Math.max(topLeft.x, bottomRight.x);
  const minY = Math.min(topLeft.y, bottomRight.y);
  const maxY = Math.max(topLeft.y, bottomRight.y);

  const sweep = (stepMm: number, axis: 'x' | 'y', color: string) => {
    // A `for` loop that advances by zero or NaN spins forever: a malformed step never draws.
    if (!Number.isFinite(stepMm) || stepMm <= 0) return;
    ctx.strokeStyle = color;
    ctx.lineWidth = 1;
    ctx.beginPath();
    if (axis === 'x') {
      for (let x = Math.ceil(minX / stepMm) * stepMm; x <= maxX; x += stepMm) {
        const sx = worldToScreen(transform, x, 0).x;
        ctx.moveTo(sx, 0);
        ctx.lineTo(sx, height);
      }
    } else {
      for (let y = Math.ceil(minY / stepMm) * stepMm; y <= maxY; y += stepMm) {
        const sy = worldToScreen(transform, 0, y).y;
        ctx.moveTo(0, sy);
        ctx.lineTo(width, sy);
      }
    }
    ctx.stroke();
  };

  if (xStep.minor !== null) sweep(xStep.minor, 'x', 'rgba(120,140,170,0.14)');
  sweep(xStep.major, 'x', 'rgba(120,140,170,0.3)');
  if (yStep.minor !== null) sweep(yStep.minor, 'y', 'rgba(120,140,170,0.14)');
  sweep(yStep.major, 'y', 'rgba(120,140,170,0.3)');

  // Origin axes drawn distinctly from the grid, so the board origin is findable at any zoom.
  const origin = worldToScreen(transform, 0, 0);
  ctx.strokeStyle = 'rgba(214,160,80,0.8)';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(origin.x, 0);
  ctx.lineTo(origin.x, height);
  ctx.moveTo(0, origin.y);
  ctx.lineTo(width, origin.y);
  ctx.stroke();

  ctx.fillStyle = 'rgba(214,160,80,0.95)';
  ctx.font = '11px monospace';
  ctx.fillText(
    'X',
    clampTo(origin.x + 6, 8, width - 16),
    clampTo(origin.y - 6, 14, height - 8)
  );
  ctx.fillText(
    'Y',
    clampTo(origin.x + 6, 8, width - 16),
    clampTo(origin.y - 20, 14, height - 8)
  );
}

function draw() {
  const element = canvas;
  if (!element) return;
  const ctx = element.getContext('2d');
  if (!ctx || viewportWidth <= 0 || viewportHeight <= 0) return;

  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  ctx.clearRect(0, 0, viewportWidth, viewportHeight);
  ctx.fillStyle = '#121821';
  ctx.fillRect(0, 0, viewportWidth, viewportHeight);

  const transform = view;
  if (!transform) return;
  drawGrid(ctx, transform, viewportWidth, viewportHeight);
  drawWorkspace(ctx, transform);

  for (const paths of layerPaths) {
    if (!paths.layer.visible) continue;
    // One transform per layer, from millimetres to screen pixels: `screenY` is negated because the
    // board's Y grows upwards and the canvas Y grows downwards.
    ctx.save();
    ctx.transform(
      transform.scale,
      0,
      0,
      -transform.scale,
      transform.offsetX,
      transform.offsetY
    );
    if (paths.contours) {
      ctx.strokeStyle = paths.layer.color;
      ctx.lineWidth = 1 / transform.scale;
      ctx.stroke(paths.contours);
    }
    if (paths.drills) {
      // v1 draws outlines (S10): a drill is the circle of its diameter, a slot its round-capped line.
      ctx.strokeStyle = paths.layer.color;
      ctx.lineWidth = 1 / transform.scale;
      ctx.stroke(paths.drills);
    }
    ctx.lineCap = 'round';
    for (const slot of paths.slots) {
      ctx.strokeStyle = paths.layer.color;
      ctx.lineWidth = slot.width;
      ctx.stroke(slot.path);
    }
    ctx.restore();
  }

  const overlay = currentPlanPaths();
  if (overlay) {
    ctx.save();
    ctx.transform(
      transform.scale,
      0,
      0,
      -transform.scale,
      transform.offsetX,
      transform.offsetY
    );
    // Rapid and retract travel is a fainter dashed trace; cut motion is a solid, bolder stroke,
    // both in the same mm→screen transform as the layers so pan and zoom keep them registered.
    ctx.strokeStyle = PLAN_TRAVEL_COLOUR;
    ctx.lineWidth = 1 / transform.scale;
    ctx.setLineDash([4 / transform.scale, 3 / transform.scale]);
    ctx.stroke(overlay.travel);
    ctx.setLineDash([]);
    ctx.strokeStyle = PLAN_CUT_COLOUR;
    ctx.lineWidth = 2 / transform.scale;
    ctx.stroke(overlay.cut);
    ctx.restore();
  }

  drawEntityHighlight(ctx, transform);
  drawMeasureTrace(ctx, transform);
}

// 145 T8 (S20): the one entity the selection names, drawn over the layers in the selection tone.
// The path is the entity's own primitive — a contour's polyline, a drill's circle, a slot's body —
// so the highlight shows exactly what the delete key would remove, and a hidden or vanished
// selection draws nothing.
function buildEntityHighlight(
  layer: BoardLayer,
  entityId: string
): { path: Path2D; slotWidth: number | null } | null {
  for (const contour of layer.contours) {
    if (contour.id !== entityId) continue;
    const points = contour.points;
    if (points.length < 4) return null;
    const path = new Path2D();
    path.moveTo(points[0], points[1]);
    for (let i = 2; i + 1 < points.length; i += 2) {
      path.lineTo(points[i], points[i + 1]);
    }
    if (contour.closed) path.closePath();
    return { path, slotWidth: null };
  }
  for (const drill of layer.drills) {
    if (drill.id !== entityId) continue;
    if (!(drill.diameter > 0)) return null;
    const path = new Path2D();
    path.moveTo(drill.x + drill.diameter / 2, drill.y);
    path.arc(drill.x, drill.y, drill.diameter / 2, 0, Math.PI * 2);
    return { path, slotWidth: null };
  }
  for (const slot of layer.slots) {
    if (slot.id !== entityId) continue;
    if (!(slot.width > 0)) return null;
    const path = new Path2D();
    path.moveTo(slot.x1, slot.y1);
    path.lineTo(slot.x2, slot.y2);
    return { path, slotWidth: slot.width };
  }
  return null;
}

function drawEntityHighlight(
  ctx: CanvasRenderingContext2D,
  transform: ViewTransform
) {
  const selection = workbenchView.entitySelection;
  if (!selection || !geometry) return;
  const layer = geometry.layers.find(
    candidate => candidate.id === selection.layerId
  );
  if (!layer?.visible) return;
  const highlight = buildEntityHighlight(layer, selection.entityId);
  if (!highlight) return;
  ctx.save();
  ctx.transform(
    transform.scale,
    0,
    0,
    -transform.scale,
    transform.offsetX,
    transform.offsetY
  );
  ctx.strokeStyle = SELECTION_COLOUR;
  ctx.lineCap = 'round';
  // A contour or a drill is stroked 3 screen pixels wide whatever the zoom; a slot already has a
  // body width to recolour, and the round caps follow it.
  ctx.lineWidth = highlight.slotWidth ?? 3 / transform.scale;
  ctx.stroke(highlight.path);
  ctx.restore();
}

// 145 T3 (S9): the measurement trace — a dashed segment from the first click to the second, plus a
// mark at the point waiting for its partner. It is drawn from the measure chrome state, so `Esc`
// and the `Measure` command erase it by clearing that state, never by a second erasing path here.
function drawMeasureTrace(
  ctx: CanvasRenderingContext2D,
  transform: ViewTransform
) {
  const segment = workbenchView.measureSegment;
  const tip = segment
    ? { x: segment.bx, y: segment.by }
    : workbenchView.measureAnchor;
  if (!segment && !tip) return;
  ctx.save();
  ctx.strokeStyle = MEASURE_COLOUR;
  ctx.lineWidth = 1;
  ctx.setLineDash([6, 4]);
  ctx.beginPath();
  if (segment) {
    const a = worldToScreen(transform, segment.ax, segment.ay);
    const b = worldToScreen(transform, segment.bx, segment.by);
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
  }
  if (tip) {
    const mark = worldToScreen(transform, tip.x, tip.y);
    ctx.moveTo(mark.x + 4, mark.y);
    ctx.arc(mark.x, mark.y, 4, 0, Math.PI * 2);
  }
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.restore();
}

// 145 T6 (S16): the workspace sheet the operator asked the view to lay under the board. The tone
// is one neither the grid nor the origin axes use, so the page never reads as board geometry, and
// the rectangle is the one `workspaceRectMm` computed — centred on the origin, oriented after the
// board, labelled so the sheet is findable at any zoom.
const WORKSPACE_COLOUR = 'rgba(150,190,160,0.6)';

function drawWorkspace(
  ctx: CanvasRenderingContext2D,
  transform: ViewTransform
) {
  const rect = workspaceRectMm(
    workbenchState.displaySettings.workspace,
    geometry?.bounds ?? null
  );
  if (!rect) return;
  const topLeft = worldToScreen(transform, rect.minX, rect.maxY);
  const bottomRight = worldToScreen(transform, rect.maxX, rect.minY);
  ctx.strokeStyle = WORKSPACE_COLOUR;
  ctx.lineWidth = 1;
  ctx.strokeRect(
    topLeft.x,
    topLeft.y,
    bottomRight.x - topLeft.x,
    bottomRight.y - topLeft.y
  );
  ctx.fillStyle = WORKSPACE_COLOUR;
  ctx.font = '11px monospace';
  ctx.fillText(
    'A4',
    clampTo(topLeft.x + 6, 8, viewportWidth - 16),
    clampTo(topLeft.y + 14, 14, viewportHeight - 8)
  );
}

function fitToViewport(bounds: Bounds) {
  if (viewportWidth <= 0 || viewportHeight <= 0) return;
  view = fitToBounds(bounds, viewportWidth, viewportHeight);
  fittedBounds = bounds;
  publishView();
}

// 145 T1: the view the ribbon commands act on. The scale and the published frame travel together
// so the HUD and the commands never disagree about what the canvas is showing.
function publishView() {
  setViewportZoom(view ? view.scale : null);
  setBoardViewFrame(
    view
      ? {
          scale: view.scale,
          offsetX: view.offsetX,
          offsetY: view.offsetY,
          width: viewportWidth,
          height: viewportHeight
        }
      : null
  );
}

// The operations the view commands call (145 T1, S1 + S2 + S3). Each one answers `false` without
// touching the view when there is nothing to act on, so a command can report a refusal instead of
// moving a view that does not exist.
const viewSurface: BoardViewSurface = {
  fitToBoard() {
    const bounds = geometry?.bounds ?? null;
    if (!bounds) return false;
    fitToViewport(bounds);
    return view !== null;
  },
  zoomByStep(direction) {
    if (!view) return false;
    const factor = direction === 'in' ? ZOOM_STEP : 1 / ZOOM_STEP;
    view = zoomAt(view, viewportWidth / 2, viewportHeight / 2, factor);
    publishView();
    draw();
    return true;
  },
  centreOnPoint(xMm, yMm) {
    if (!view) return false;
    view = centreOn(view, xMm, yMm, viewportWidth, viewportHeight);
    publishView();
    draw();
    return true;
  },
  // 148 T1 (S2 · G-EXP-03): the view capture is the canvas's own pixels — the element's own
  // `toDataURL` payload, nothing re-rendered — so the framing inside the file is the framing on
  // screen at the moment of the call. Without a view there is nothing to save.
  capturePng() {
    const element = canvas;
    if (!element || !view) return null;
    return element.toDataURL('image/png');
  }
};

function resizeToViewport() {
  const element = canvas;
  if (!element) return;
  const width = element.clientWidth;
  const height = element.clientHeight;
  if (width <= 0 || height <= 0) return;
  viewportWidth = width;
  viewportHeight = height;
  pixelRatio = Math.min(window.devicePixelRatio || 1, 2);
  const pixelWidth = Math.round(width * pixelRatio);
  const pixelHeight = Math.round(height * pixelRatio);
  if (element.width !== pixelWidth) element.width = pixelWidth;
  if (element.height !== pixelHeight) element.height = pixelHeight;
  if (!view && geometry?.bounds) fitToViewport(geometry.bounds);
  publishView();
  draw();
}

async function loadGeometry() {
  const request = ++loadRequest;
  try {
    const payload = await invoke<BoardGeometry>('board_geometry');
    if (request !== loadRequest) return;
    geometry = payload;
    errorText = '';
    layerPaths = payload.layers.map(buildLayerPaths);
    // Fit a new board; keep the operator's pan and zoom when the same board arrives again.
    if (payload.bounds && !sameBounds(payload.bounds, fittedBounds)) {
      fitToViewport(payload.bounds);
    }
    draw();
  } catch (e) {
    if (request !== loadRequest) return;
    geometry = null;
    layerPaths = [];
    view = null;
    fittedBounds = null;
    publishView();
    errorText = `Board geometry error: ${String(e)}`;
    draw();
  }
}

// Refetch whenever the open document changes (identity or layer count) or the page signals a fresh
// import. The store is the only trigger: no polling, no timer.
$effect(() => {
  const document = workbenchState.document;
  const revision = workbenchState.boardRevision;
  if (!document) {
    lastDocumentKey = null;
    return;
  }
  const key = `${document.path ?? ''}\u0000${document.layerCount}\u0000${revision}`;
  if (key === lastDocumentKey) return;
  lastDocumentKey = key;
  void loadGeometry();
});

// 154 T4 (S2, gap B1): `refreshPlan` publishes a new plan (or a refusal) and bumps the revision,
// so the canvas rebuilds its cached Path2D and redraws the overlay over the layers.
$effect(() => {
  void workbenchState.planRevision;
  void workbenchState.plan;
  draw();
});

// 145 T3 (S9): the measure trace is canvas chrome driven by the shared measure state, so a change
// from anywhere — the ribbon's `Measure` command, an `Esc` that never touched the canvas — reaches
// the renderer without a pointer event, and leaving the mode erases the trace it drew.
$effect(() => {
  void workbenchView.measuring;
  void workbenchView.measureAnchor;
  void workbenchView.measureSegment;
  draw();
});

// 145 T6 (S16 + S17): the grid, the snap distance and the workspace page are stored settings; a
// change from anywhere (the load at mount, the settings dialog's save) redraws with them.
$effect(() => {
  void workbenchState.displaySettings;
  draw();
});

// 145 T8 (S20): the entity selection is canvas chrome. The redraw draws the highlight over the
// layers, and the payload defines which entities still exist, so a selection whose entity is gone
// — deleted, or left behind by a document change — prunes to none at the read, the same
// self-healing rule the browser rows follow.
$effect(() => {
  const pruned = pruneEntitySelectionInView(geometry);
  if (pruned !== workbenchView.entitySelection) {
    workbenchView.entitySelection = pruned;
  }
  draw();
});

onMount(() => {
  resizeToViewport();
  registerBoardViewSurface(viewSurface);
  // 145 T6 (S16 + S17): the stored grid, snap, workspace and units are read once at mount, so the
  // view draws with them without the dialog being opened first. A failed read keeps the defaults.
  void refreshDisplaySettings();
  const element = canvas;
  // jsdom has no `ResizeObserver`; a browser always does. The canvas is sized just above, so only
  // live resizes are lost when the observer is unavailable, never the first fit.
  const observer =
    element && typeof ResizeObserver !== 'undefined'
      ? new ResizeObserver(() => resizeToViewport())
      : null;
  if (element && observer) observer.observe(element);
  return () => {
    observer?.disconnect();
    registerBoardViewSurface(null);
    setPointerPosition(null);
    setViewportZoom(null);
    setBoardViewFrame(null);
    // A measurement belongs to the canvas that drew it: closed with it, so no next board mounts
    // with another document's trace still published.
    cancelMeasure();
  };
});

function localPoint(event: PointerEvent | WheelEvent) {
  const rect = canvas?.getBoundingClientRect();
  return {
    x: event.clientX - (rect?.left ?? 0),
    y: event.clientY - (rect?.top ?? 0)
  };
}

function publishPointer(event: PointerEvent | WheelEvent) {
  if (!view) {
    setPointerPosition(null);
    return;
  }
  const point = localPoint(event);
  setPointerPosition(millimetresAt(view, point.x, point.y));
}

function handlePointerDown(event: PointerEvent) {
  if (!canvas || !view || event.button !== 0) return;
  dragging = true;
  downPoint = localPoint(event);
  lastPointer = { ...downPoint };
  canvas.setPointerCapture?.(event.pointerId);
}

function handlePointerMove(event: PointerEvent) {
  if (!dragging || !view) {
    publishPointer(event);
    return;
  }
  // 131 S9: pan first, then publish. The HUD must report the board point under the cursor as the
  // view is after this move, not the pre-pan coordinate that would linger until the next event.
  const point = localPoint(event);
  view = panBy(view, point.x - lastPointer.x, point.y - lastPointer.y);
  lastPointer = point;
  draw();
  publishPointer(event);
}

function handlePointerUp(event: PointerEvent) {
  if (!dragging) return;
  dragging = false;
  canvas?.releasePointerCapture?.(event.pointerId);
  // A click is a release that lands within the grab slop of its press: everything else was a pan,
  // and a pan never re-runs the hit test or records a measurement point.
  const point = localPoint(event);
  if (
    downPoint &&
    Math.hypot(point.x - downPoint.x, point.y - downPoint.y) <= CLICK_SLOP_PX
  ) {
    handleCanvasClick(point);
  }
  downPoint = null;
}

// 145 T3 (S8 + S9): what one click means. While the measure mode is on, the click is a measurement
// point in board millimetres; otherwise the click runs the hit test and names the browser's
// selection — or clears it, because the hole between contours is empty space.
function handleCanvasClick(point: ScreenPoint) {
  if (!view) return;
  const world = millimetresAt(view, point.x, point.y);
  if (workbenchView.measuring) {
    // 145 T6 (S16): the measurement point snaps to the grid when the stored snap distance says so
    // (0 by default: never). The pick below keeps the raw point — the cursor hit what it hit.
    const snapped = snapToGrid(
      world.x,
      world.y,
      workbenchState.displaySettings.gridX,
      workbenchState.displaySettings.gridY,
      workbenchState.displaySettings.snapMax
    );
    recordMeasurePoint(snapped.x, snapped.y);
    return;
  }
  const picked = geometry
    ? pickEntityAt(geometry, world.x, world.y, PICK_TOLERANCE_PX / view.scale)
    : null;
  selectEntityAt(picked);
}

// 145 T3 (S9 + S10): the canvas keyboard. Text fields keep their own keys: a guard skips the key
// when it would land in an input, a textarea or a content-editable element.
function isTextEntryTarget(event: KeyboardEvent): boolean {
  const target = event.target;
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.tagName === 'INPUT' ||
    target.tagName === 'TEXTAREA' ||
    target.tagName === 'SELECT' ||
    target.isContentEditable
  );
}

function handleKeydown(event: KeyboardEvent) {
  if (isTextEntryTarget(event)) return;
  if (event.key === 'Escape') {
    // 145 S9 first: a running measurement is cancelled and leaves no trace. Otherwise 145 S10: the
    // panel's selection — single and multi — is emptied.
    if (
      workbenchView.measuring ||
      workbenchView.measureAnchor ||
      workbenchView.measureSegment
    ) {
      cancelMeasure();
    } else {
      clearBrowserSelection();
    }
    return;
  }
  if (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    (event.key === 'a' || event.key === 'A')
  ) {
    // 145 S10: every visible layer into the browser's selection. The browser's own select-all text
    // is not what the operator asked for here.
    event.preventDefault();
    selectAllVisibleLayers();
    return;
  }
  // 145 S20: `Delete`/`Backspace` removes the one selected entity through the registered command.
  // With nothing selected — or no document at all — the key does nothing without error, and a text
  // field never reaches this branch (the guard above returned).
  if (
    (event.key === 'Delete' || event.key === 'Backspace') &&
    workbenchView.entitySelection
  ) {
    event.preventDefault();
    void deleteSelectedEntity();
  }
}

function handlePointerCancel(event: PointerEvent) {
  // A cancelled pointer is not a click: it ended the drag and nothing else.
  if (!dragging) return;
  dragging = false;
  downPoint = null;
  canvas?.releasePointerCapture?.(event.pointerId);
}

function handlePointerLeave() {
  if (dragging) return;
  setPointerPosition(null);
}

function handleWheel(event: WheelEvent) {
  if (!view) return;
  event.preventDefault();
  const point = localPoint(event);
  view = zoomAt(view, point.x, point.y, Math.exp(-event.deltaY * 0.0015));
  publishView();
  draw();
  publishPointer(event);
}
</script>

<svelte:window onkeydown={handleKeydown}></svelte:window>

<div class={wrap}>
  <canvas
    bind:this={canvas}
    class={surface}
    style:cursor={workbenchView.measuring ? 'crosshair' : undefined}
    onpointerdown={handlePointerDown}
    onpointermove={handlePointerMove}
    onpointerup={handlePointerUp}
    onpointercancel={handlePointerCancel}
    onpointerleave={handlePointerLeave}
    onwheel={handleWheel}
  ></canvas>
  {#if errorText}
    <div class={message}>{errorText}</div>
  {:else if geometry && !hasGeometry(geometry)}
    <div class={message}>No geometry in this document.</div>
  {/if}
</div>
