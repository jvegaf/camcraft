import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { PlanOverlay } from '../workbench/workbench.svelte';
import {
  applyCamContext,
  bumpBoardRevision,
  DISPLAY_SETTINGS_DEFAULTS,
  type DocumentStatus,
  selectBrowserObject,
  setDisplaySettings,
  setDocument,
  workbenchState
} from '../workbench/workbench.svelte';
import {
  toggleMeasure,
  workbenchView
} from '../workbench/workbenchView.svelte';
import BoardCanvas, {
  buildPlanPaths,
  PLAN_CUT_COLOUR,
  PLAN_TRAVEL_COLOUR
} from './BoardCanvas.svelte';
import { fitToBounds, measureDistanceMm, worldToScreen } from './boardView';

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
  dashes: unknown[] = [];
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
  // 145 T6 (S16): the workspace sheet is stroked as a rectangle, not as a path.
  strokeRect() {}
  fill(path?: unknown) {
    this.fills.push(path);
  }
  fillText(text: string) {
    this.fillTexts.push(text);
  }
  setLineDash(pattern?: unknown) {
    this.dashes.push(pattern);
  }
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
    contours: [
      { points: [0, 0, 100, 0, 100, 50, 0, 50], closed: true, id: 'c1' }
    ],
    drills: [{ x: 5, y: 5, diameter: 1, id: 'h1' }],
    slots: [{ x1: 1, y1: 1, x2: 4, y2: 1, width: 0.5, id: 's1' }],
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
  // 145 T6 (S16/S17): the canvas draws the configured grid and the workspace page, so every test
  // starts from the built-in display settings, never from another test's leftover.
  setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS });
  // 145 T3: the canvas click and the keyboard own the browser selection and the measure chrome, so
  // every test starts from an unselected, non-measuring panel.
  workbenchState.browserSources = [];
  workbenchState.browserSelectedId = null;
  workbenchView.measuring = false;
  workbenchView.measureAnchor = null;
  workbenchView.measureSegment = null;
  workbenchView.layerSelection = [];
  // 145 T8 (S20): the canvas click and the delete key own the entity selection, so every test
  // starts from a selection no entity is named by.
  workbenchView.entitySelection = null;
  workbenchState.plan = null;
  workbenchState.planRefusal = null;
  workbenchState.planRevision = 0;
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

// The measurement trace colour BoardCanvas draws the segment and the anchor mark with, kept here so
// the "no trace after Esc" check reads the same stroke the renderer pushes.
const MEASURE_TRACE_COLOUR = '#ffd166';

// The workspace sheet stroke (145 T6, S16): a distinct cool tone the grid and the origin axes do
// not use, kept beside the measure colour so the assertions read the same stroke the renderer
// pushes.
const WORKSPACE_COLOUR = 'rgba(150,190,160,0.6)';

// The entity highlight stroke (145 T8, S20): a distinct cool tone neither the grid, the measure
// trace nor the workspace sheet use, so the selected entity never reads as chrome or as other
// geometry.
const SELECTION_COLOUR = 'rgba(124,199,255,0.95)';

// The answer `geometry_delete` crosses the boundary with, as the page would install it.
const deleteAnswer = {
  schema: 'cam-geometry@1',
  document: documentStatus,
  historyDepth: 1,
  canUndo: true,
  canRedo: false,
  createdEntities: [],
  removedEntities: ['c1']
};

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
      { x: 5, y: 5, diameter: 1, id: 'h1' },
      { x: 20, y: 10, diameter: 2, id: 'h2' }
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
  // (145 T6: the mount now also reads the display settings, so the calls are counted per command.)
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
    const geometryCalls = () =>
      invoke.mock.calls.filter(([command]) => command === 'board_geometry')
        .length;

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
    await waitFor(() => expect(geometryCalls()).toBe(1));
    setDocument({ ...documentStatus, path: '/tmp/newer-board.cmc' });
    await waitFor(() => expect(geometryCalls()).toBe(2));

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

  // 145 T3 (S8): «Un clic sobre un contorno selecciona su capa y su entidad, la fila
  // correspondiente del browser queda seleccionada y un clic en vacío limpia la selección.» The
  // known coordinate is the board point (50, 0), on the bottom edge of the fitted outline.
  it('selects the layer a contour click lands on through the browser selection channel', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());

    const view = fitToBounds(geometry().bounds, 800, 600);
    const onTheEdge = worldToScreen(view, 50, 0);
    await fireEvent.pointerDown(canvas, {
      clientX: onTheEdge.x,
      clientY: onTheEdge.y,
      button: 0
    });
    await fireEvent.pointerUp(canvas, {
      clientX: onTheEdge.x,
      clientY: onTheEdge.y,
      button: 0
    });

    expect(workbenchState.browserSelectedId).toBe('top');
  });

  // 145 T3 (S8): the hole inside the outline is empty space — the click clears the selection.
  it('clears the selection when a click lands on the gap inside an outline', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());
    selectBrowserObject('top');

    const view = fitToBounds(geometry().bounds, 800, 600);
    const inTheHole = worldToScreen(view, 50, 25);
    await fireEvent.pointerDown(canvas, {
      clientX: inTheHole.x,
      clientY: inTheHole.y,
      button: 0
    });
    await fireEvent.pointerUp(canvas, {
      clientX: inTheHole.x,
      clientY: inTheHole.y,
      button: 0
    });

    expect(workbenchState.browserSelectedId).toBeNull();
  });

  // 145 T8 (S20): the click names the entity as well as its layer, so the delete key and the
  // highlight have one entity to act on. The same known coordinate is the board point (50, 0).
  it('selects the entity a contour click lands on, beside its layer row', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());

    const view = fitToBounds(geometry().bounds, 800, 600);
    const onTheEdge = worldToScreen(view, 50, 0);
    await fireEvent.pointerDown(canvas, {
      clientX: onTheEdge.x,
      clientY: onTheEdge.y,
      button: 0
    });
    await fireEvent.pointerUp(canvas, {
      clientX: onTheEdge.x,
      clientY: onTheEdge.y,
      button: 0
    });

    expect(workbenchView.entitySelection).toEqual({
      layerId: 'top',
      entityId: 'c1'
    });
    expect(workbenchState.browserSelectedId).toBe('top');
  });

  // 145 T8 (S20): the hole inside the outline is empty space for the entity selection too.
  it('clears the entity selection when a click lands on the gap inside an outline', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());
    workbenchView.entitySelection = { layerId: 'top', entityId: 'c1' };

    const view = fitToBounds(geometry().bounds, 800, 600);
    const inTheHole = worldToScreen(view, 50, 25);
    await fireEvent.pointerDown(canvas, {
      clientX: inTheHole.x,
      clientY: inTheHole.y,
      button: 0
    });
    await fireEvent.pointerUp(canvas, {
      clientX: inTheHole.x,
      clientY: inTheHole.y,
      button: 0
    });

    expect(workbenchView.entitySelection).toBeNull();
    expect(workbenchState.browserSelectedId).toBeNull();
  });

  // 145 T8 (S20): the canvas highlights the one entity the selection names — a second stroke the
  // board did not draw before the selection existed, in a tone nothing else uses.
  it('highlights the selected entity and nothing before a selection exists', async () => {
    invoke.mockResolvedValue(geometry([layer({ drills: [], slots: [] })]));
    await mountAndWaitForGeometry();
    await waitFor(() => expect(ctx.strokes.length).toBeGreaterThan(0));
    expect(ctx.styles).not.toContain(SELECTION_COLOUR);
    const pathsBefore = ctx.strokes.filter(
      (path): path is FakePath2D => path instanceof FakePath2D
    ).length;

    workbenchView.entitySelection = { layerId: 'top', entityId: 'c1' };
    await tick();
    await tick();

    expect(ctx.styles).toContain(SELECTION_COLOUR);
    // The selection's one redraw strokes the layer path again and the highlight over it, so the
    // count grows by two — the highlight is the path the board did not draw before.
    const pathsAfter = ctx.strokes.filter(
      (path): path is FakePath2D => path instanceof FakePath2D
    ).length;
    expect(pathsAfter).toBe(pathsBefore + 2);
  });

  // 145 T8 (S20): `Delete` removes the selected entity through the registered command — the one
  // delete path — and the command's answer (the document it wrote) clears the selection.
  it('deletes the selected entity with the Delete key through geometry_delete', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'board_geometry') return Promise.resolve(geometry());
      if (command === 'geometry_delete') return Promise.resolve(deleteAnswer);
      if (command === 'cam_context') {
        return Promise.resolve({ layers: [], toolpaths: [] });
      }
      return Promise.reject(new Error(`unexpected command ${command}`));
    });
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());
    workbenchView.entitySelection = { layerId: 'top', entityId: 'c1' };
    const revision = workbenchState.boardRevision;

    await fireEvent.keyDown(canvas, { key: 'Delete' });
    await waitFor(() =>
      expect(
        invoke.mock.calls.filter(([cmd]) => cmd === 'geometry_delete').length
      ).toBe(1)
    );

    const deleteCall = invoke.mock.calls.find(
      ([cmd]) => cmd === 'geometry_delete'
    );
    expect(deleteCall?.[1]).toEqual({ request: { entityIds: ['c1'] } });
    expect(workbenchView.entitySelection).toBeNull();
    expect(workbenchState.boardRevision).toBe(revision + 1);
  });

  // 145 T8 (S20): `Backspace` reaches the same one command.
  it('deletes the selected entity with Backspace too', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'board_geometry') return Promise.resolve(geometry());
      if (command === 'geometry_delete') return Promise.resolve(deleteAnswer);
      if (command === 'cam_context') {
        return Promise.resolve({ layers: [], toolpaths: [] });
      }
      return Promise.reject(new Error(`unexpected command ${command}`));
    });
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());
    workbenchView.entitySelection = { layerId: 'top', entityId: 'c1' };

    await fireEvent.keyDown(canvas, { key: 'Backspace' });
    await waitFor(() =>
      expect(
        invoke.mock.calls.filter(([cmd]) => cmd === 'geometry_delete').length
      ).toBe(1)
    );
  });

  // 145 T8 (S20): an empty selection or an empty document answers without error and without
  // touching the command.
  it('invokes nothing when Delete is pressed with nothing selected', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());

    await fireEvent.keyDown(canvas, { key: 'Delete' });
    await fireEvent.keyDown(canvas, { key: 'Backspace' });
    await tick();

    expect(
      invoke.mock.calls.filter(([cmd]) => cmd === 'geometry_delete')
    ).toHaveLength(0);
  });

  // 145 T8 (S20): the guard keeps the delete key out of a field the operator is typing in.
  it('does not delete while the operator types in a text field', async () => {
    invoke.mockResolvedValue(geometry());
    await mountAndWaitForGeometry();
    workbenchView.entitySelection = { layerId: 'top', entityId: 'c1' };
    const input = document.createElement('input');
    document.body.appendChild(input);

    await fireEvent.keyDown(input, { key: 'Backspace' });
    await tick();

    expect(
      invoke.mock.calls.filter(([cmd]) => cmd === 'geometry_delete')
    ).toHaveLength(0);
    input.remove();
  });

  // 145 T8 (S20): a refusal is the command's own sentence — the entity and the toolpath it cites —
  // and nothing moves: the selection, the document and the revision stay as they were.
  it('shows the cited-entity refusal and leaves the selection and document alone', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'board_geometry') return Promise.resolve(geometry());
      if (command === 'geometry_delete') {
        return Promise.reject({
          code: 'geometry_entity_cited',
          message:
            'entity "c1" is cited by toolpath ["TP1"]; re-point or delete the toolpath first'
        });
      }
      return Promise.reject(new Error(`unexpected command ${command}`));
    });
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());
    workbenchView.entitySelection = { layerId: 'top', entityId: 'c1' };
    const revision = workbenchState.boardRevision;
    const documentBefore = workbenchState.document;

    await fireEvent.keyDown(canvas, { key: 'Delete' });
    await waitFor(() => expect(workbenchState.statusKind).toBe('error'));

    expect(workbenchState.statusMessage).toContain(
      'entity "c1" is cited by toolpath ["TP1"]; re-point or delete the toolpath first'
    );
    expect(workbenchView.entitySelection).toEqual({
      layerId: 'top',
      entityId: 'c1'
    });
    expect(workbenchState.document).toEqual(documentBefore);
    expect(workbenchState.boardRevision).toBe(revision);
  });

  // A drag that pans is not a click: the pointer has to come back near where it went down.
  it('does not treat a pan that ends far from its start as a click', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());
    selectBrowserObject('top');

    const view = fitToBounds(geometry().bounds, 800, 600);
    const onTheEdge = worldToScreen(view, 50, 0);
    await fireEvent.pointerDown(canvas, {
      clientX: onTheEdge.x,
      clientY: onTheEdge.y,
      button: 0
    });
    await fireEvent.pointerMove(canvas, {
      clientX: onTheEdge.x + 120,
      clientY: onTheEdge.y
    });
    await fireEvent.pointerUp(canvas, {
      clientX: onTheEdge.x + 120,
      clientY: onTheEdge.y,
      button: 0
    });

    // The pan moved the view; it did not re-run the hit test under the release point.
    expect(workbenchState.browserSelectedId).toBe('top');
  });

  // 145 T3 (S9): «Dos clics sobre el lienzo dan la distancia en mm con la misma cifra que el HUD
  // para las mismas coordenadas.» The segment's endpoints are the very readouts the HUD published
  // for the two clicks, so its distance is the figure those coordinates give.
  it('measures two clicks with the distance the HUD figures give for the same coordinates', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());
    toggleMeasure();

    await fireEvent.pointerMove(canvas, { clientX: 300, clientY: 200 });
    const first = pointerOrThrow();
    await fireEvent.pointerDown(canvas, {
      clientX: 300,
      clientY: 200,
      button: 0
    });
    await fireEvent.pointerUp(canvas, {
      clientX: 300,
      clientY: 200,
      button: 0
    });
    expect(workbenchView.measureAnchor).not.toBeNull();
    expect(workbenchView.measureSegment).toBeNull();

    await fireEvent.pointerMove(canvas, { clientX: 500, clientY: 400 });
    const second = pointerOrThrow();
    await fireEvent.pointerDown(canvas, {
      clientX: 500,
      clientY: 400,
      button: 0
    });
    await fireEvent.pointerUp(canvas, {
      clientX: 500,
      clientY: 400,
      button: 0
    });

    const segment = workbenchView.measureSegment;
    if (!segment) throw new Error('the second click published no segment');
    expect(segment.ax).toBeCloseTo(first.x, 12);
    expect(segment.ay).toBeCloseTo(first.y, 12);
    expect(segment.bx).toBeCloseTo(second.x, 12);
    expect(segment.by).toBeCloseTo(second.y, 12);
    expect(segment.distanceMm).toBeCloseTo(
      measureDistanceMm(first.x, first.y, second.x, second.y),
      12
    );
  });

  // 145 T3 (S9): «…y Esc cancela sin dejar trazo.» The trace is the stroke the canvas draws in the
  // measure colour; after the cancel the redraw adds none.
  it('cancels the measurement with Esc and leaves no trace', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());
    toggleMeasure();
    await fireEvent.pointerMove(canvas, { clientX: 300, clientY: 200 });
    await fireEvent.pointerDown(canvas, {
      clientX: 300,
      clientY: 200,
      button: 0
    });
    await fireEvent.pointerUp(canvas, {
      clientX: 300,
      clientY: 200,
      button: 0
    });
    await fireEvent.pointerMove(canvas, { clientX: 500, clientY: 400 });
    await fireEvent.pointerDown(canvas, {
      clientX: 500,
      clientY: 400,
      button: 0
    });
    await fireEvent.pointerUp(canvas, {
      clientX: 500,
      clientY: 400,
      button: 0
    });
    await waitFor(() => expect(workbenchView.measureSegment).not.toBeNull());

    // The measure trace reached the renderer while the segment was up.
    const tracedWith = (colour: string) =>
      ctx.styles.filter(style => style === colour).length;
    expect(tracedWith(MEASURE_TRACE_COLOUR)).toBeGreaterThan(0);
    const tracesBefore = tracedWith(MEASURE_TRACE_COLOUR);

    await fireEvent.keyDown(canvas, { key: 'Escape' });
    await tick();
    expect(workbenchView.measuring).toBe(false);
    expect(workbenchView.measureAnchor).toBeNull();
    expect(workbenchView.measureSegment).toBeNull();
    // The redraw the cancel triggers drew the board again without the trace.
    await tick();
    expect(tracedWith(MEASURE_TRACE_COLOUR)).toBe(tracesBefore);
  });

  // 145 T3 (S10): with no measurement running, `Esc` empties the panel's selection — both channels.
  it('clears the panel selection with Esc when no measurement is running', async () => {
    applyCamContext({
      layers: [
        { id: 'l1', effectiveName: 'top.gtl', visible: true },
        { id: 'l2', effectiveName: 'bottom.gtl', visible: true }
      ],
      toolpaths: []
    });
    selectBrowserObject('l1');
    workbenchView.layerSelection = ['l1', 'l2'];
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;

    await fireEvent.keyDown(canvas, { key: 'Escape' });

    expect(workbenchState.browserSelectedId).toBeNull();
    expect(workbenchView.layerSelection).toEqual([]);
  });

  // 145 T3 (S10): «Ctrl+A selecciona todas las capas visibles …»
  it('selects every visible layer with Ctrl+A and leaves the hidden one out', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    applyCamContext({
      layers: [
        { id: 'l1', effectiveName: 'top.gtl', visible: true },
        { id: 'l2', effectiveName: 'mid.gtl', visible: false },
        { id: 'l3', effectiveName: 'bottom.gtl', visible: true }
      ],
      toolpaths: []
    });
    selectBrowserObject('l1');

    await fireEvent.keyDown(canvas, { key: 'a', ctrlKey: true });

    expect(workbenchView.layerSelection).toEqual(['l1', 'l3']);
    expect(workbenchState.browserSelectedId).toBeNull();
  });

  // 145 T3 (S10): «…con el documento vacío ambas responden sin error.»
  it('answers Ctrl+A without error when the document has no layers', async () => {
    invoke.mockResolvedValue(geometry());
    const { container } = await mountAndWaitForGeometry();
    const canvas = container.querySelector('canvas') as HTMLCanvasElement;

    await fireEvent.keyDown(canvas, { key: 'a', ctrlKey: true });

    expect(workbenchView.layerSelection).toEqual([]);
  });

  // 145 T6 (S16): the configured `gridX` reaches the draw: with `gridX: 0.5` every vertical line
  // sits on a multiple of 0.5 mm in board coordinates, not on the built-in 1 mm lattice.
  it('draws the vertical grid lines at the configured gridX of 0.5 mm', async () => {
    setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS, gridX: 0.5 });
    invoke.mockResolvedValue(geometry());
    await mountAndWaitForGeometry();
    await waitFor(() => expect(workbenchState.viewportZoom).not.toBeNull());

    const view = fitToBounds(geometry().bounds, 800, 600);
    const verticals = new Set<number>();
    for (const op of ctx.lines) {
      // A vertical grid line is a `moveTo` at the top edge (y = 0); horizontal sweeps move to
      // (0, sy) instead.
      if (op.type === 'moveTo' && op.y === 0) verticals.add(op.x);
    }
    expect(verticals.size).toBeGreaterThan(0);
    for (const x of verticals) {
      const worldX = (x - view.offsetX) / view.scale;
      const steps = worldX / 0.5;
      expect(
        Math.abs(steps - Math.round(steps)),
        `x ${x} is world ${worldX}`
      ).toBeLessThan(1e-6);
    }
  });

  // 145 T6 (S16): «con workspace: "A4" el lienzo dibuja el rectángulo de la página.» The sheet is
  // drawn with its own stroke and an A4 label, so the page is findable next to the grid.
  it('draws the A4 page rectangle when the workspace setting says so', async () => {
    setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS, workspace: 'A4' });
    invoke.mockResolvedValue(geometry());
    await mountAndWaitForGeometry();

    await waitFor(() => expect(ctx.fillTexts).toContain('A4'));
    expect(ctx.styles).toContain(WORKSPACE_COLOUR);
  });

  it('draws no page rectangle when the workspace setting is absent', async () => {
    invoke.mockResolvedValue(geometry());
    await mountAndWaitForGeometry();

    await waitFor(() => expect(ctx.strokes.length).toBeGreaterThan(0));
    expect(ctx.fillTexts).not.toContain('A4');
    expect(ctx.styles).not.toContain(WORKSPACE_COLOUR);
  });
});

// 154 T4 (S2, gap B1): the generated plan is drawn over the layers — cut moves in one solid tone,
// rapid/retract moves in a fainter dashed tone — and an arc is sampled along the centre the DTO
// names rather than reduced to a chord that would hide the curve.
const plan: PlanOverlay = {
  schema: 'cam-plan@1',
  segments: [
    {
      name: 'Clear non-copper',
      toolNumber: 1,
      moves: [
        {
          kind: 'rapid',
          from: [0, 0, 5],
          to: [10, 0, 5],
          arc: null
        },
        {
          kind: 'cut',
          from: [10, 0, -0.1],
          to: [20, 0, -0.1],
          arc: null
        },
        {
          kind: 'cut',
          from: [10, 0, -0.1],
          to: [0, 10, -0.1],
          arc: { center: [0, 0], ccw: true }
        },
        {
          kind: 'retract',
          from: [0, 10, -0.1],
          to: [0, 10, 5],
          arc: null
        }
      ]
    }
  ],
  timeS: 12.5,
  cutMm: 120,
  travelMm: 30
};

describe('BoardCanvas plan overlay (154 T4, S2)', () => {
  it('builds separate cut and travel paths and samples an arc', () => {
    const paths = buildPlanPaths(plan);

    const travel = paths.travel as FakePath2D;
    const cut = paths.cut as FakePath2D;
    expect(travel.ops).toEqual([
      { type: 'moveTo', x: 0, y: 0 },
      { type: 'lineTo', x: 10, y: 0 },
      { type: 'moveTo', x: 0, y: 10 },
      { type: 'lineTo', x: 0, y: 10 }
    ]);
    expect(cut.ops[0]).toEqual({ type: 'moveTo', x: 10, y: 0 });
    expect(cut.ops[1]).toEqual({ type: 'lineTo', x: 20, y: 0 });
    // The quarter-circle arc around (0, 0) is sampled, not drawn as one chord.
    const arcLines = cut.ops.filter(op => op.type === 'lineTo').slice(1);
    expect(arcLines.length).toBeGreaterThan(2);
    const last = arcLines.at(-1);
    expect(last?.x).toBeCloseTo(0, 6);
    expect(last?.y).toBeCloseTo(10, 6);
    for (const point of arcLines) {
      expect(Math.hypot(point.x, point.y)).toBeCloseTo(10, 6);
    }
  });

  it('falls back to a straight chord when from and to have different arc radii', () => {
    const skewed: PlanOverlay = {
      ...plan,
      segments: [
        {
          ...plan.segments[0],
          moves: [
            {
              kind: 'cut',
              from: [10, 0, 0],
              to: [0, 20, 0],
              arc: { center: [0, 0], ccw: true }
            }
          ]
        }
      ]
    };
    const cut = buildPlanPaths(skewed).cut as FakePath2D;
    expect(cut.ops).toEqual([
      { type: 'moveTo', x: 10, y: 0 },
      { type: 'lineTo', x: 0, y: 20 }
    ]);
  });

  it('draws the plan over the layers when planRevision changes and clears it on a refusal', async () => {
    invoke.mockImplementation(command =>
      command === 'board_geometry'
        ? Promise.resolve(geometry())
        : Promise.reject(new Error(`unexpected command ${command}`))
    );
    await mountAndWaitForGeometry();
    await waitFor(() => expect(ctx.strokes.length).toBeGreaterThan(0));
    expect(ctx.styles).not.toContain(PLAN_CUT_COLOUR);
    expect(ctx.styles).not.toContain(PLAN_TRAVEL_COLOUR);

    workbenchState.plan = plan;
    workbenchState.planRevision += 1;
    await tick();
    await tick();

    expect(ctx.styles).toContain('#e04c4c');
    expect(ctx.styles).toContain(PLAN_CUT_COLOUR);
    expect(ctx.styles).toContain(PLAN_TRAVEL_COLOUR);
    // The travel path is stroked dashed, the cut path solid.
    expect(
      ctx.dashes.some(pattern => Array.isArray(pattern) && pattern.length > 0)
    ).toBe(true);
    expect(
      ctx.dashes.some(pattern => Array.isArray(pattern) && pattern.length === 0)
    ).toBe(true);

    ctx.styles.length = 0;
    ctx.strokes.length = 0;
    workbenchState.plan = null;
    workbenchState.planRefusal = {
      code: 'no_toolpaths',
      message: 'no toolpath'
    };
    workbenchState.planRevision += 1;
    await tick();
    await tick();

    expect(ctx.styles).toContain('#e04c4c');
    expect(ctx.styles).not.toContain(PLAN_CUT_COLOUR);
    expect(ctx.styles).not.toContain(PLAN_TRAVEL_COLOUR);
  });
});
