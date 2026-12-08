import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  bumpBoardRevision,
  type DocumentStatus,
  setDocument,
  workbenchState
} from '../workbench/workbench.svelte';
import BoardCanvas from './BoardCanvas.svelte';
import { fitToBounds } from './boardView';

// Organism contract (131 T3, S3 + S8 + S9 + S10). The canvas draws `board_geometry`, the open
// document's layers and primitives: the view belongs to the document the operator opened. jsdom
// has no 2D context and no `Path2D`, so both are stubbed minimally here and the assertions are
// about what the renderer asked the context to do — the geometry module (`boardView.test.ts`) owns
// the numbers.
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));

type DrawnOp = { type: 'moveTo' | 'lineTo'; x: number; y: number };

class FakePath2D {
  ops: (DrawnOp | { type: 'closePath' })[] = [];
  arcs: Arc[] = [];
  // Canvas2D joins the arc's start point to the current point with a straight line when a subpath
  // is already open at a different point. Track that state so a drill arc without its own subpath
  // shows the join, while a `moveTo` to the arc start does not.
  private current: { x: number; y: number } | null = null;
  arc(x: number, y: number, radius: number) {
    const startX = x + radius;
    if (this.current && (this.current.x !== startX || this.current.y !== y)) {
      this.ops.push({ type: 'lineTo', x: startX, y });
    }
    this.arcs.push({ x, y, r: radius });
    this.current = { x: startX, y };
  }
  moveTo(x: number, y: number) {
    this.ops.push({ type: 'moveTo', x, y });
    this.current = { x, y };
  }
  lineTo(x: number, y: number) {
    this.ops.push({ type: 'lineTo', x, y });
    this.current = { x, y };
  }
  closePath() {
    this.ops.push({ type: 'closePath' });
  }
  get closed() {
    return this.ops.some(op => op.type === 'closePath');
  }
}

type Arc = { x: number; y: number; r: number };

class FakeContext {
  styles: string[] = [];
  strokes: unknown[] = [];
  fills: unknown[] = [];
  arcs: Arc[] = [];
  lines: DrawnOp[] = [];
  lineWidths: number[] = [];
  fillTexts: string[] = [];
  lineCap = 'butt';
  font = '';
  textAlign = '';
  textBaseline = '';
  private _strokeStyle = '';
  private _fillStyle = '';
  private _lineWidth = 1;

  get strokeStyle() {
    return this._strokeStyle;
  }
  set strokeStyle(value: string) {
    this._strokeStyle = value;
    this.styles.push(value);
  }
  get fillStyle() {
    return this._fillStyle;
  }
  set fillStyle(value: string) {
    this._fillStyle = value;
    this.styles.push(value);
  }
  get lineWidth() {
    return this._lineWidth;
  }
  set lineWidth(value: number) {
    this._lineWidth = value;
    this.lineWidths.push(value);
  }

  setTransform() {}
  transform() {}
  save() {}
  restore() {}
  clearRect() {}
  fillRect() {}
  beginPath() {}
  moveTo(x: number, y: number) {
    this.lines.push({ type: 'moveTo', x, y });
  }
  lineTo(x: number, y: number) {
    this.lines.push({ type: 'lineTo', x, y });
  }
  arc(x: number, y: number, r: number) {
    this.arcs.push({ x, y, r });
  }
  stroke(path?: unknown) {
    this.strokes.push(path);
  }
  fill(path?: unknown) {
    this.fills.push(path);
  }
  fillText(text: string) {
    this.fillTexts.push(text);
  }
  setLineDash() {}
}

class FakeResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}

const documentStatus: DocumentStatus = {
  schema: 'camcraft.document',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/board.cmc',
  layerCount: 2,
  toolpathCount: 0,
  boardWidthMm: 100,
  boardHeightMm: 50,
  boardThicknessMm: 1.6
};

function layer(overrides: Record<string, unknown> = {}) {
  return {
    id: 'top',
    name: 'F.Cu',
    role: 'copper_top',
    side: 'top',
    visible: true,
    color: '#e04c4c',
    bounds: { minX: 0, minY: 0, maxX: 100, maxY: 50 },
    contours: [{ points: [0, 0, 100, 0, 100, 50, 0, 50], closed: true }],
    drills: [{ x: 5, y: 5, diameter: 1 }],
    slots: [{ x1: 1, y1: 1, x2: 4, y2: 1, width: 0.5 }],
    ...overrides
  };
}

function geometry(layers = [layer()]) {
  return {
    schema: 'cam-board-geometry@1',
    units: 'mm',
    bounds: { minX: 0, minY: 0, maxX: 100, maxY: 50 },
    layers
  };
}

let ctx: FakeContext;

beforeEach(() => {
  invoke.mockReset();
  ctx = new FakeContext();
  vi.stubGlobal('Path2D', FakePath2D);
  vi.stubGlobal('ResizeObserver', FakeResizeObserver);
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    (() => ctx) as unknown as typeof HTMLCanvasElement.prototype.getContext
  );
  // A real viewport: the canvas only draws once it has a size to draw into.
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(800);
  vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(600);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue({
    x: 0,
    y: 0,
    left: 0,
    top: 0,
    right: 800,
    bottom: 600,
    width: 800,
    height: 600,
    toJSON: () => ({})
  } as DOMRect);
  setDocument(documentStatus);
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

async function mountAndWaitForGeometry() {
  const result = render(BoardCanvas, {});
  await waitFor(() => expect(invoke).toHaveBeenCalledWith('board_geometry'));
  return result;
}

function pointerOrThrow() {
  const pointer = workbenchState.pointer;
  if (!pointer) throw new Error('the viewport published no pointer readout');
  return pointer;
}

function zoomOrThrow() {
  const zoom = workbenchState.viewportZoom;
  if (zoom === null) throw new Error('the viewport published no zoom');
  return zoom;
}

describe('BoardCanvas', () => {
  it('draws the visible layers from board_geometry with their own colour', async () => {
    invoke.mockResolvedValue(geometry());
    await mountAndWaitForGeometry();

    await waitFor(() => expect(ctx.strokes.length).toBeGreaterThan(0));
    expect(ctx.styles).toContain('#e04c4c');
    // One Path2D per layer: the contour path is closed because the payload says `closed: true`.
    const paths = ctx.strokes.filter(
      (path): path is FakePath2D => path instanceof FakePath2D
    );
    expect(paths.length).toBeGreaterThan(0);
    expect(paths.some(path => path.closed)).toBe(true);
    // Drills are circles of radius diameter / 2, in board millimetres, stroked as outlines.
    expect(
      paths.some(path =>
        path.arcs.some(arc => arc.x === 5 && arc.y === 5 && arc.r === 0.5)
      )
    ).toBe(true);
  });

  it('starts a new subpath per drill so no line joins two drill circles', async () => {
    const drills = [
      { x: 5, y: 5, diameter: 1 },
      { x: 20, y: 10, diameter: 2 }
    ];
    invoke.mockResolvedValue(geometry([layer({ drills })]));
    await mountAndWaitForGeometry();

    await waitFor(() => expect(ctx.strokes.length).toBeGreaterThan(0));
    const drillPath = ctx.strokes
      .filter((path): path is FakePath2D => path instanceof FakePath2D)
      .find(path => path.arcs.length === drills.length);
    expect(drillPath).toBeDefined();

    // No segment between the circles: the spurious join Canvas2D draws from the previous drill.
    expect(drillPath?.ops.filter(op => op.type === 'lineTo')).toEqual([]);
    // Each drill begins its own subpath: one `moveTo` at the arc start per drill.
    expect(drillPath?.ops.filter(op => op.type === 'moveTo')).toEqual(
      drills.map(drill => ({
        type: 'moveTo',
        x: drill.x + drill.diameter / 2,
        y: drill.y
      }))
    );
  });

  it('skips a layer whose visible flag is false', async () => {
    invoke.mockResolvedValue(
      geometry([layer({ id: 'bottom', color: '#00ff00', visible: false })])
    );
    await mountAndWaitForGeometry();

    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(ctx.styles).not.toContain('#00ff00');
    // The grid still strokes bare paths; no layer path reaches the context.
    expect(ctx.strokes.filter(path => path instanceof FakePath2D)).toHaveLength(
      0
    );
  });

  it('says so instead of drawing when the command is rejected', async () => {
    invoke.mockRejectedValue(new Error('no bridge'));
    await mountAndWaitForGeometry();

    expect(
      await screen.findByText(/Board geometry error: Error: no bridge/)
    ).toBeTruthy();
    expect(ctx.strokes).toHaveLength(0);
  });

  it('says there is no geometry instead of leaving an empty rectangle', async () => {
    invoke.mockResolvedValue({
      schema: 'cam-board-geometry@1',
      units: 'mm',
      bounds: null,
      layers: []
    });
    await mountAndWaitForGeometry();

    expect(await screen.findByText(/No geometry/)).toBeTruthy();
  });

  it('refetches when the open document changes', async () => {
    invoke.mockResolvedValue(geometry());
    await mountAndWaitForGeometry();
    const callsAfterMount = invoke.mock.calls.filter(
      ([command]) => command === 'board_geometry'
    ).length;

    setDocument({ ...documentStatus, path: '/tmp/other-board.cmc' });

    await waitFor(() =>
      expect(
        invoke.mock.calls.filter(([command]) => command === 'board_geometry')
          .length
      ).toBe(callsAfterMount + 1)
    );
  });

  it('refetches when the page signals a fresh import', async () => {
    invoke.mockResolvedValue(geometry());
    await mountAndWaitForGeometry();
    const callsAfterMount = invoke.mock.calls.filter(
      ([command]) => command === 'board_geometry'
    ).length;

    bumpBoardRevision();

    await waitFor(() =>
      expect(
        invoke.mock.calls.filter(([command]) => command === 'board_geometry')
          .length
      ).toBe(callsAfterMount + 1)
    );
  });

  // 132 S6: a visibility change refetches the same board. Its bounds still include the hidden
  // layer, so the refetch redraws the view without fitting it again or jumping the zoom.
  it('refetches after a visibility revision without changing the fit or zoom', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());

    await fireEvent.wheel(canvas, {
      clientX: 300,
      clientY: 200,
      deltaY: -120
    });
    const zoomed = zoomOrThrow();
    const callsAfterMount = invoke.mock.calls.filter(
      ([command]) => command === 'board_geometry'
    ).length;

    bumpBoardRevision();

    await waitFor(() =>
      expect(
        invoke.mock.calls.filter(([command]) => command === 'board_geometry')
          .length
      ).toBe(callsAfterMount + 1)
    );
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(zoomOrThrow()).toBeCloseTo(zoomed, 9);
  });

  // R3-002: a slower older response must never overwrite the geometry and fit of a newer one.
  it('keeps the newest load when an older request resolves last', async () => {
    const olderBounds = { minX: 0, minY: 0, maxX: 10, maxY: 10 };
    const newerBounds = { minX: 0, minY: 0, maxX: 200, maxY: 100 };
    const older = {
      ...geometry([layer({ color: '#111111', bounds: olderBounds })]),
      bounds: olderBounds
    };
    const newer = {
      ...geometry([layer({ color: '#222222', bounds: newerBounds })]),
      bounds: newerBounds
    };

    let resolveOlder!: (value: unknown) => void;
    let resolveNewer!: (value: unknown) => void;
    invoke
      .mockImplementationOnce(
        () => new Promise(resolve => (resolveOlder = resolve))
      )
      .mockImplementationOnce(
        () => new Promise(resolve => (resolveNewer = resolve))
      );

    render(BoardCanvas, {});
    await waitFor(() => expect(invoke).toHaveBeenCalledTimes(1));
    setDocument({ ...documentStatus, path: '/tmp/newer-board.cmc' });
    await waitFor(() => expect(invoke).toHaveBeenCalledTimes(2));

    resolveNewer(newer);
    await waitFor(() => expect(ctx.styles).toContain('#222222'));

    resolveOlder(older);
    await new Promise(resolve => setTimeout(resolve, 0));

    // The stale payload never reaches the renderer nor re-fits the view.
    expect(ctx.styles).not.toContain('#111111');
    expect(zoomOrThrow()).toBeCloseTo(
      fitToBounds(newerBounds, 800, 600).scale,
      9
    );
  });

  // 131 S9 wiring: the wheel handler is the only path from a wheel event to `zoomAt` and the
  // published zoom. A wheel at a point must keep that board point under the cursor.
  it('zooms around the cursor and publishes the new scale', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());

    await fireEvent.pointerMove(canvas, { clientX: 300, clientY: 200 });
    const underCursor = { ...pointerOrThrow() };
    const zoomBefore = zoomOrThrow();

    await fireEvent.wheel(canvas, {
      clientX: 300,
      clientY: 200,
      deltaY: -120
    });

    expect(workbenchState.viewportZoom).not.toBe(zoomBefore);
    expect(pointerOrThrow().x).toBeCloseTo(underCursor.x, 9);
    expect(pointerOrThrow().y).toBeCloseTo(underCursor.y, 9);
  });

  // 131 S9 wiring + R3-002: the drag handlers are the only path from pointer events to `panBy`.
  // Panning by the pointer delta leaves the dragged board point under the pointer, and the readout
  // is published after the transform, so it reports the post-pan coordinate on the same move.
  it('pans by the pointer delta and publishes the post-pan readout', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());

    await fireEvent.pointerMove(canvas, { clientX: 400, clientY: 300 });
    const anchor = { ...pointerOrThrow() };
    const scale = zoomOrThrow();

    await fireEvent.pointerDown(canvas, {
      clientX: 400,
      clientY: 300,
      button: 0
    });
    await fireEvent.pointerMove(canvas, { clientX: 430, clientY: 320 });

    const after = pointerOrThrow();
    expect(after.x).toBeCloseTo(anchor.x, 6);
    expect(after.y).toBeCloseTo(anchor.y, 6);
    // Without the pan the same move would publish the board point 30/scale mm to the right.
    expect(after.x - anchor.x).not.toBeCloseTo(30 / scale, 6);
  });
});
