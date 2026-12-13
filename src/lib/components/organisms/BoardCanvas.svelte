<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { css } from 'styled-system/css';
import { onMount } from 'svelte';
import {
  setPointerPosition,
  setViewportZoom,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';
import {
  type BoardGeometry,
  type BoardLayer,
  type Bounds,
  centreOn,
  fitToBounds,
  gridStep,
  hasGeometry,
  millimetresAt,
  panBy,
  sameBounds,
  screenToWorld,
  type ViewTransform,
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

type SlotPath = { width: number; path: Path2D };
type LayerPaths = {
  layer: BoardLayer;
  contours: Path2D | null;
  drills: Path2D | null;
  slots: SlotPath[];
};

// Imperative render state, never reactive: a pan or zoom must not rebuild the paths.
let layerPaths: LayerPaths[] = [];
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

function clampTo(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function drawGrid(
  ctx: CanvasRenderingContext2D,
  transform: ViewTransform,
  width: number,
  height: number
) {
  const step = gridStep(transform.scale);
  const topLeft = screenToWorld(transform, 0, 0);
  const bottomRight = screenToWorld(transform, width, height);
  const minX = Math.min(topLeft.x, bottomRight.x);
  const maxX = Math.max(topLeft.x, bottomRight.x);
  const minY = Math.min(topLeft.y, bottomRight.y);
  const maxY = Math.max(topLeft.y, bottomRight.y);

  const lines = (stepMm: number, color: string) => {
    // A `for` loop that advances by zero or NaN spins forever: a malformed step never draws.
    if (!Number.isFinite(stepMm) || stepMm <= 0) return;
    ctx.strokeStyle = color;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let x = Math.ceil(minX / stepMm) * stepMm; x <= maxX; x += stepMm) {
      const sx = worldToScreen(transform, x, 0).x;
      ctx.moveTo(sx, 0);
      ctx.lineTo(sx, height);
    }
    for (let y = Math.ceil(minY / stepMm) * stepMm; y <= maxY; y += stepMm) {
      const sy = worldToScreen(transform, 0, y).y;
      ctx.moveTo(0, sy);
      ctx.lineTo(width, sy);
    }
    ctx.stroke();
  };

  if (step.minor !== null) lines(step.minor, 'rgba(120,140,170,0.14)');
  lines(step.major, 'rgba(120,140,170,0.3)');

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

onMount(() => {
  resizeToViewport();
  registerBoardViewSurface(viewSurface);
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
  lastPointer = localPoint(event);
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

<div class={wrap}>
  <canvas
    bind:this={canvas}
    class={surface}
    onpointerdown={handlePointerDown}
    onpointermove={handlePointerMove}
    onpointerup={handlePointerUp}
    onpointercancel={handlePointerUp}
    onpointerleave={handlePointerLeave}
    onwheel={handleWheel}
  ></canvas>
  {#if errorText}
    <div class={message}>{errorText}</div>
  {:else if geometry && !hasGeometry(geometry)}
    <div class={message}>No geometry in this document.</div>
  {/if}
</div>
