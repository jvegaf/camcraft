import { describe, expect, it } from 'vitest';
import {
  centreOn,
  FIT_PADDING_PX,
  fitToBounds,
  formatBoardLength,
  gridStep,
  hasGeometry,
  MAX_SCALE,
  MIN_GRID_PX,
  measureDistanceMm,
  PICK_TOLERANCE_PX,
  panBy,
  parseJumpTarget,
  pickEntityAt,
  pickLayerAt,
  pruneEntitySelection,
  sameBounds,
  screenToWorld,
  snapToGrid,
  type ViewTransform,
  workspaceRectMm,
  worldToScreen,
  zoomAt
} from './boardView';

// Pure geometry core of the 2D board view (131 T3, S4 + S9). These are the numbers the canvas only
// draws: the world is the board in millimetres with Y up, the screen is CSS pixels with Y down.
// Nothing here touches a canvas, so the transform is pinned by arithmetic instead of by a snapshot.
const BOUNDS = { minX: 0, minY: 0, maxX: 100, maxY: 50 };
const WIDTH = 800;
const HEIGHT = 600;
const PADDING = 20;

// Fitted board: scale = min((800 - 40) / 100, (600 - 40) / 50) = min(7.6, 11.2) = 7.6 px/mm.
const EXPECTED_SCALE = 7.6;

describe('fitToBounds', () => {
  it('fits a known board to the viewport with padding and centres it', () => {
    const view = fitToBounds(BOUNDS, WIDTH, HEIGHT, PADDING);

    expect(view.scale).toBeCloseTo(EXPECTED_SCALE, 10);
    // The width is the constrained axis here: the board spans the viewport minus two paddings and
    // is centred vertically (490 = 600 / 2 + 25 mm * 7.6).
    expect(worldToScreen(view, 0, 0).x).toBeCloseTo(PADDING, 10);
    expect(worldToScreen(view, 0, 0).y).toBeCloseTo(490, 10);
    expect(worldToScreen(view, 100, 50).x).toBeCloseTo(WIDTH - PADDING, 10);
    expect(worldToScreen(view, 100, 50).y).toBeCloseTo(110, 10);
  });

  it('keeps the board centred when the viewport is wider than the board', () => {
    // The height now constrains the fit: (600 - 40) / 50 = 11.2 px/mm.
    const view = fitToBounds(BOUNDS, 1600, HEIGHT, PADDING);

    expect(view.scale).toBeCloseTo(11.2, 10);
    const centre = worldToScreen(view, 50, 25);
    expect(centre.x).toBeCloseTo(800, 10);
    expect(centre.y).toBeCloseTo(300, 10);
  });
});

describe('worldToScreen / screenToWorld', () => {
  const view = fitToBounds(BOUNDS, WIDTH, HEIGHT, PADDING);

  it('puts larger world Y at a smaller screen Y (Y up)', () => {
    const low = worldToScreen(view, 10, 20);
    const high = worldToScreen(view, 10, 40);

    expect(low.y).toBeGreaterThan(high.y);
    // X is not mirrored: the same world X maps to the same screen X.
    expect(low.x).toBeCloseTo(high.x, 10);
  });

  it('inverts itself', () => {
    const world = screenToWorld(view, 321, 217);
    const screen = worldToScreen(view, world.x, world.y);

    expect(screen.x).toBeCloseTo(321, 10);
    expect(screen.y).toBeCloseTo(217, 10);
    expect(world.y).toBeCloseTo((490 - 217) / EXPECTED_SCALE, 10);
  });
});

describe('zoomAt', () => {
  const view = fitToBounds(BOUNDS, WIDTH, HEIGHT, PADDING);
  const cursor = { x: 321, y: 217 };

  it('keeps the world point under the cursor while scaling', () => {
    const before = screenToWorld(view, cursor.x, cursor.y);
    const zoomed = zoomAt(view, cursor.x, cursor.y, 2);
    const after = screenToWorld(zoomed, cursor.x, cursor.y);

    expect(zoomed.scale).toBeCloseTo(EXPECTED_SCALE * 2, 10);
    expect(after.x).toBeCloseTo(before.x, 10);
    expect(after.y).toBeCloseTo(before.y, 10);
  });

  it('clamps the scale and still anchors the cursor point when clamped', () => {
    const before = screenToWorld(view, cursor.x, cursor.y);
    const zoomed = zoomAt(view, cursor.x, cursor.y, 1e9);
    const after = screenToWorld(zoomed, cursor.x, cursor.y);

    expect(zoomed.scale).toBe(MAX_SCALE);
    expect(after.x).toBeCloseTo(before.x, 6);
    expect(after.y).toBeCloseTo(before.y, 6);
  });
});

// 145 T1 (S1): the margin the fit leaves is a published constant, not a number the canvas spells.
// The view command fits the board inside the canvas with exactly this margin on the constrained axis.
describe('fit padding', () => {
  it('leaves the fitted board the 24 px margin the criterion names', () => {
    expect(FIT_PADDING_PX).toBe(24);
  });
});

// 145 T1 (S3): the coordinate the operator types and the centring the command applies. The parse is
// the rejection path: a non-numeric value answers `null` and the view is never touched, so one test
// per accepted shape and one sweep over the text that must be refused.
describe('parseJumpTarget', () => {
  it('reads a coordinate with parentheses, with a comma and with a bare space', () => {
    expect(parseJumpTarget('(30, 40)')).toEqual({ x: 30, y: 40 });
    expect(parseJumpTarget('30,40')).toEqual({ x: 30, y: 40 });
    expect(parseJumpTarget('-5 12.5')).toEqual({ x: -5, y: 12.5 });
  });

  it('rejects anything that is not exactly two numbers', () => {
    const rejected = [
      '',
      '   ',
      '(30)',
      '(30, 40, 50)',
      'abc',
      '(30, x)',
      '(, 40)',
      '30,,40',
      'NaN, 1',
      '1e400, 2',
      '30 40 mm'
    ];

    for (const text of rejected) {
      expect(parseJumpTarget(text), text).toBeNull();
    }
  });
});

describe('centreOn', () => {
  const view = fitToBounds(BOUNDS, WIDTH, HEIGHT, PADDING);

  it('puts the board point at the centre and keeps the scale untouched', () => {
    const centred = centreOn(view, 30, 40, WIDTH, HEIGHT);
    const screen = worldToScreen(centred, 30, 40);

    expect(centred.scale).toBe(view.scale);
    expect(screen.x).toBeCloseTo(WIDTH / 2, 10);
    expect(screen.y).toBeCloseTo(HEIGHT / 2, 10);
    // The whole drawing moved with the point: distances and the Y-up direction are unchanged.
    const other = worldToScreen(centred, 31, 41);
    expect(other.x - screen.x).toBeCloseTo(view.scale, 10);
    expect(other.y - screen.y).toBeCloseTo(-view.scale, 10);
  });
});

describe('panBy', () => {
  const view = fitToBounds(BOUNDS, WIDTH, HEIGHT, PADDING);

  it('moves the drawing by exactly the pixel delta', () => {
    const before = worldToScreen(view, 12, 34);
    const panned: ViewTransform = panBy(view, 37, -12);
    const after = worldToScreen(panned, 12, 34);

    expect(after.x - before.x).toBeCloseTo(37, 10);
    expect(after.y - before.y).toBeCloseTo(-12, 10);
    expect(panned.scale).toBe(view.scale);
  });
});

describe('gridStep', () => {
  it('draws a 1 mm minor grid when a millimetre is wide enough', () => {
    expect(gridStep(10)).toEqual({ minor: 1, major: 10 });
    // Exactly the threshold still draws: 4 px per millimetre.
    expect(gridStep(4).minor).toBe(1);
  });

  it('skips minor lines when they would be less than 4 px apart', () => {
    expect(gridStep(3.9)).toEqual({ minor: null, major: 10 });
    expect(gridStep(0.4)).toEqual({ minor: null, major: 10 });
  });

  // The zoom-out limit is 0.05 px/mm (`MIN_SCALE`): a fixed 10 mm major grid would sit 0.5 px from
  // line to line and paint a solid grey field, so the major step climbs the decade series until it
  // clears `minPx`. 100 mm * 0.05 = 5 px.
  it('climbs the major step until it clears the minimum pixel spacing', () => {
    const step = gridStep(0.05);

    expect(step).toEqual({ minor: null, major: 100 });
    expect(step.major * 0.05).toBeGreaterThanOrEqual(MIN_GRID_PX);
  });

  // Arithmetic note for the reviewed example: at 2.4 px/mm a 1 mm minor sits 2.4 px apart, which is
  // below `minPx`, so it cannot be returned without breaking the "no step under minPx" rule. The
  // 10 mm major still clears (24 px), so the view keeps the major grid and skips only the minor.
  it('keeps the 10 mm major grid and skips the minor at 2.4 px/mm', () => {
    expect(gridStep(2.4)).toEqual({ minor: null, major: 10 });
    expect(gridStep(2.4).major * 2.4).toBeGreaterThanOrEqual(MIN_GRID_PX);
  });

  it('skips only the minor when the minor is dense but the major clears', () => {
    const step = gridStep(1);

    expect(step).toEqual({ minor: null, major: 10 });
    expect(step.major * 1).toBeGreaterThanOrEqual(MIN_GRID_PX);
  });

  it('never returns a non-positive or non-finite step', () => {
    const scales = [0, -1, Number.NaN, Number.POSITIVE_INFINITY, 1e-9, 1e9];

    for (const scale of scales) {
      const step = gridStep(scale);
      expect(Number.isFinite(step.major), `major for scale ${scale}`).toBe(
        true
      );
      expect(step.major, `major for scale ${scale}`).toBeGreaterThan(0);
      if (step.minor !== null) {
        expect(Number.isFinite(step.minor), `minor for ${scale}`).toBe(true);
        expect(step.minor, `minor for ${scale}`).toBeGreaterThan(0);
      }
    }
  });
});

describe('hasGeometry', () => {
  const layer = {
    id: 'l1',
    name: 'F.Cu',
    role: 'copper_top',
    side: 'top',
    visible: true,
    color: '#e04c4c',
    bounds: null,
    contours: [{ points: [0, 0, 10, 0, 10, 10], closed: true, id: 'c1' }],
    drills: [],
    slots: []
  };

  it('reports a payload with primitives as geometry', () => {
    expect(
      hasGeometry({
        schema: 'cam-board-geometry@1',
        units: 'mm',
        bounds: BOUNDS,
        layers: [layer]
      })
    ).toBe(true);
  });

  it('reports empty layers, null and no payload as no geometry', () => {
    expect(
      hasGeometry({
        schema: 'cam-board-geometry@1',
        units: 'mm',
        bounds: null,
        layers: []
      })
    ).toBe(false);
    expect(hasGeometry(null)).toBe(false);
  });
});

describe('sameBounds', () => {
  it('compares the four edges and treats two absences as equal', () => {
    expect(sameBounds(BOUNDS, { ...BOUNDS })).toBe(true);
    expect(sameBounds(BOUNDS, { ...BOUNDS, maxX: 101 })).toBe(false);
    expect(sameBounds(null, null)).toBe(true);
    expect(sameBounds(BOUNDS, null)).toBe(false);
  });
});

// 145 T3 (S8): the hit test the canvas click runs. `pickLayerAt` is board arithmetic like the rest
// of this module: the canvas turns a click into a board point and asks which layer owns what the
// operator pressed, so the answer can be pinned here without a canvas. A contour is a stroke, not a
// filled region — the hole inside an outline is empty space — while a drill is its disc and a slot
// its thick body, because those primitives have an area to press.
function layerFixture(overrides: Record<string, unknown> = {}) {
  return {
    id: 'top',
    name: 'F.Cu',
    role: 'copper_top',
    side: 'top',
    visible: true,
    color: '#e04c4c',
    bounds: null,
    contours: [
      { points: [0, 0, 100, 0, 100, 50, 0, 50], closed: true, id: 'c1' }
    ],
    drills: [],
    slots: [],
    ...overrides
  };
}

describe('pickLayerAt', () => {
  const geometry = {
    schema: 'cam-board-geometry@1',
    units: 'mm',
    bounds: { minX: 0, minY: 0, maxX: 100, maxY: 50 },
    layers: [layerFixture()]
  };

  it('answers the id of the layer whose contour passes through the point', () => {
    expect(pickLayerAt(geometry, 50, 0)).toBe('top');
    expect(pickLayerAt(geometry, 0, 0)).toBe('top');
    expect(pickLayerAt(geometry, 100, 25)).toBe('top');
  });

  it('answers none over the gap inside an outline', () => {
    expect(pickLayerAt(geometry, 50, 25)).toBeNull();
  });

  it('answers none outside every primitive', () => {
    expect(pickLayerAt(geometry, -5, -5)).toBeNull();
  });

  it('hits a drill inside its disc and a slot along its body, and none beside them', () => {
    const g = {
      ...geometry,
      layers: [
        layerFixture({
          id: 'drill-layer',
          contours: [],
          drills: [{ x: 20, y: 20, diameter: 2, id: 'h1' }],
          slots: [{ x1: 10, y1: 10, x2: 40, y2: 10, width: 1, id: 's1' }]
        })
      ]
    };

    expect(pickLayerAt(g, 20.5, 20)).toBe('drill-layer');
    expect(pickLayerAt(g, 22, 22)).toBeNull();
    expect(pickLayerAt(g, 30, 10.4)).toBe('drill-layer');
    expect(pickLayerAt(g, 30, 12)).toBeNull();
  });

  it('skips hidden layers and answers the visible one underneath', () => {
    const overlapped = {
      ...geometry,
      layers: [
        layerFixture({ id: 'bottom' }),
        layerFixture({ id: 'top', visible: false })
      ]
    };
    expect(pickLayerAt(overlapped, 50, 0)).toBe('bottom');

    const hidden = {
      ...geometry,
      layers: [layerFixture({ id: 'ghost', visible: false })]
    };
    expect(pickLayerAt(hidden, 50, 0)).toBeNull();
  });

  it('answers the last drawn visible layer when two contours cross the point', () => {
    const stacked = {
      ...geometry,
      layers: [layerFixture({ id: 'first' }), layerFixture({ id: 'second' })]
    };
    expect(pickLayerAt(stacked, 50, 0)).toBe('second');
  });

  it('includes the closing segment of a closed contour, and only then', () => {
    const closed = {
      ...geometry,
      layers: [
        layerFixture({
          contours: [{ points: [0, 0, 100, 0, 0, 50], closed: true, id: 'c1' }]
        })
      ]
    };
    // (0,25) lies only on the segment the closure draws from (0,50) back to (0,0).
    expect(pickLayerAt(closed, 0, 25)).toBe('top');

    const open = {
      ...closed,
      layers: [
        layerFixture({
          contours: [{ points: [0, 0, 100, 0, 0, 50], closed: false, id: 'c1' }]
        })
      ]
    };
    expect(pickLayerAt(open, 0, 25)).toBeNull();
  });

  it('honours the tolerance the caller passes', () => {
    // 0.8 mm off the bottom edge: beyond the 0.5 mm default, inside an explicitly wider one.
    expect(pickLayerAt(geometry, 50, 0.8)).toBeNull();
    expect(pickLayerAt(geometry, 50, 0.8, 1)).toBe('top');
    // A malformed tolerance picks nothing instead of picking everything.
    expect(pickLayerAt(geometry, 50, 0, -1)).toBeNull();
  });
});

// 145 T8 (S20): one entity is addressable. `pickEntityAt` answers the layer AND the entity a click
// presses, so the canvas can select one entity and the delete key can name it to `geometry_delete`.
// It is board arithmetic like `pickLayerAt`, testable without a DOM, and `pickLayerAt` stays
// published on top of it: one hit test, two answers.
describe('pickEntityAt', () => {
  const geometry = {
    schema: 'cam-board-geometry@1',
    units: 'mm',
    bounds: { minX: 0, minY: 0, maxX: 100, maxY: 50 },
    layers: [layerFixture()]
  };

  it('answers the layer and the entity id of the contour the point presses', () => {
    expect(pickEntityAt(geometry, 50, 0)).toEqual({
      layerId: 'top',
      entityId: 'c1'
    });
  });

  it('answers none over the gap inside an outline and outside every primitive', () => {
    expect(pickEntityAt(geometry, 50, 25)).toBeNull();
    expect(pickEntityAt(geometry, -5, -5)).toBeNull();
  });

  it('hits a drill inside its disc and a slot along its body, by their own ids', () => {
    const g = {
      ...geometry,
      layers: [
        layerFixture({
          id: 'drill-layer',
          contours: [],
          drills: [{ x: 20, y: 20, diameter: 2, id: 'h1' }],
          slots: [{ x1: 10, y1: 10, x2: 40, y2: 10, width: 1, id: 's1' }]
        })
      ]
    };
    expect(pickEntityAt(g, 20.5, 20)).toEqual({
      layerId: 'drill-layer',
      entityId: 'h1'
    });
    expect(pickEntityAt(g, 30, 10.4)).toEqual({
      layerId: 'drill-layer',
      entityId: 's1'
    });
  });

  it('answers the last drawn visible layer, and a hidden layer owns nothing', () => {
    const stacked = {
      ...geometry,
      layers: [layerFixture({ id: 'first' }), layerFixture({ id: 'second' })]
    };
    expect(pickEntityAt(stacked, 50, 0)).toEqual({
      layerId: 'second',
      entityId: 'c1'
    });

    const hidden = {
      ...geometry,
      layers: [layerFixture({ id: 'ghost', visible: false })]
    };
    expect(pickEntityAt(hidden, 50, 0)).toBeNull();
  });

  it('honours the tolerance the caller passes, like the layer pick', () => {
    expect(pickEntityAt(geometry, 50, 0.8)).toBeNull();
    expect(pickEntityAt(geometry, 50, 0.8, 1)).toEqual({
      layerId: 'top',
      entityId: 'c1'
    });
    expect(pickEntityAt(geometry, 50, 0, -1)).toBeNull();
  });

  it('answers the same layer `pickLayerAt` does, from one hit test', () => {
    expect(pickLayerAt(geometry, 50, 0)).toBe('top');
    expect(pickLayerAt(geometry, 50, 25)).toBeNull();
  });
});

// 145 T8 (S20): the selection a delete addresses must never outlive its entity. Layer ids are
// positional and entity ids repeat across documents, so a selection carried over a refetch would
// name an entity the document no longer has; pruning against the published payload is the same
// self-healing read `pruneLayerSelection` gives the browser rows.
describe('pruneEntitySelection', () => {
  const geometry = {
    schema: 'cam-board-geometry@1',
    units: 'mm',
    bounds: { minX: 0, minY: 0, maxX: 100, maxY: 50 },
    layers: [layerFixture()]
  };
  const selection = { layerId: 'top', entityId: 'c1' };

  it('keeps a selection the payload still publishes', () => {
    expect(pruneEntitySelection(geometry, selection)).toEqual(selection);
  });

  it('answers none once the payload no longer holds the entity', () => {
    const afterDelete = {
      ...geometry,
      layers: [layerFixture({ contours: [], drills: [], slots: [] })]
    };
    expect(pruneEntitySelection(afterDelete, selection)).toBeNull();
  });

  it('answers none when the layer is gone, or there is no payload', () => {
    expect(
      pruneEntitySelection(geometry, { layerId: 'other', entityId: 'c1' })
    ).toBeNull();
    expect(pruneEntitySelection(null, selection)).toBeNull();
  });
});

// 145 T3 (S8): the canvas converts its own grab radius from screen pixels, so the constant it
// divides by its scale is published here beside the transform, not spelled inside the canvas.
describe('pick tolerance', () => {
  it('keeps the grab radius the canvas converts from pixels to millimetres', () => {
    expect(PICK_TOLERANCE_PX).toBe(6);
  });
});

// 145 T3 (S9): the distance the two-click measurement publishes, in the millimetres the board is
// drawn in.
describe('measureDistanceMm', () => {
  it('measures the millimetre distance between two board points', () => {
    expect(measureDistanceMm(0, 0, 3, 4)).toBe(5);
    expect(measureDistanceMm(1, 1, 1, 1)).toBe(0);
    expect(measureDistanceMm(4, 5, 1, 1)).toBe(5);
  });
});

// 145 T6 (S16): the settings declare `gridX`/`gridY` in millimetres, and the grid step honours the
// configured minor instead of the built-in one. `BoardCanvas` calls it once per axis, passing the
// step of that axis and its decade, so the configured grid reaches both sweeps of the draw.
describe('gridStep with a configured minor step', () => {
  it('draws a 0.5 mm minor grid when `gridX` is 0.5', () => {
    expect(gridStep(10, 0.5, 5)).toEqual({ minor: 0.5, major: 5 });
    // A 0.5 mm minor is 4 px apart exactly at 8 px/mm: the threshold still draws.
    expect(gridStep(8, 0.5, 5).minor).toBe(0.5);
    expect(gridStep(7.9, 0.5, 5).minor).toBeNull();
  });

  it('keeps the built-in 1 mm grid when the caller passes none', () => {
    expect(gridStep(10, 1, 10)).toEqual(gridStep(10));
  });

  it('climbs the configured decade when the configured minor is too dense', () => {
    // 0.5 mm at 0.5 px/mm is 0.25 px: the minor is skipped and its own decade (5 mm) is drawn.
    expect(gridStep(0.5, 0.5, 5)).toEqual({ minor: null, major: 50 });
  });
});

// 145 T6 (S16): snapping is board arithmetic like the rest of this module, so the canvas can turn
// a click into a board point and snap it without a DOM. Each axis snaps independently to the
// nearest multiple of its own grid step when it is within `snapMaxMm`; a point exactly on the grid
// is its own snap, so `snapMax` 0 never moves anything.
describe('snapToGrid', () => {
  it('snaps a point 0.03 mm from the grid with snapMax 0.05', () => {
    expect(snapToGrid(1.03, 5.03, 1, 1, 0.05)).toEqual({ x: 1, y: 5 });
  });

  it('leaves a point 0.07 mm from the grid alone with snapMax 0.05', () => {
    expect(snapToGrid(1.07, 5.07, 1, 1, 0.05)).toEqual({ x: 1.07, y: 5.07 });
  });

  it('never moves anything with the built-in snapMax of 0', () => {
    expect(snapToGrid(1.03, 5.07, 1, 1, 0)).toEqual({ x: 1.03, y: 5.07 });
    // Exactly on the grid: the snap is the identity even at snapMax 0.
    expect(snapToGrid(1, 5, 1, 1, 0)).toEqual({ x: 1, y: 5 });
  });

  it('snaps each axis to its own grid step, independently', () => {
    // X is 0.03 mm from a 0.5 mm line; Y is 0.4 mm from a 1 mm line, beyond snapMax.
    expect(snapToGrid(1.03, 5.4, 0.5, 1, 0.05)).toEqual({ x: 1, y: 5.4 });
  });

  it('snaps to the nearest multiple, including below zero', () => {
    expect(snapToGrid(-0.97, -4.96, 1, 1, 0.05)).toEqual({ x: -1, y: -5 });
  });

  // 147 T2 (S4): a zero step is the off switch for that axis' class of snap, and only for it: the
  // other axis keeps snapping to its own step.
  it('disables the X snap with a zero step and keeps Y snapping', () => {
    expect(snapToGrid(1.03, 5.03, 0, 1, 0.05)).toEqual({ x: 1.03, y: 5 });
  });

  it('disables the Y snap with a zero step and keeps X snapping', () => {
    expect(snapToGrid(1.03, 5.03, 1, 0, 0.05)).toEqual({ x: 1, y: 5.03 });
  });
});

// 145 T6 (S17): the length readouts of the HUD and the status bar are formatted here, once, so the
// two organisms read the same figure for the same board value. Millimetres with two decimals are
// the built-in answer and stay byte-identical with the old `toFixed(2)`.
describe('formatBoardLength', () => {
  it('formats millimetres with two decimals by default, byte-identical to the old readout', () => {
    expect(formatBoardLength(12.345, 'mm', 2)).toBe('12.35');
    expect(formatBoardLength(-5.6, 'mm', 2)).toBe('-5.60');
    expect(formatBoardLength(0.4, 'mm', 2)).toBe('0.40');
  });

  it('formats inches with three decimals when the settings say so', () => {
    // 25.4 mm per inch.
    expect(formatBoardLength(25.4, 'in', 3)).toBe('1.000');
    expect(formatBoardLength(12.345, 'in', 3)).toBe('0.486');
    expect(formatBoardLength(-5.6, 'in', 3)).toBe('-0.220');
  });

  it('clamps the precision into what `toFixed` accepts', () => {
    // `toFixed` throws a RangeError for fractions outside 0..100; the readouts keep working.
    expect(formatBoardLength(1, 'mm', -1)).toBe('1');
    expect(formatBoardLength(1, 'mm', 99)).toBe('1.000000');
  });
});

// 145 T6 (S16): the workspace page is board geometry like everything else, so its rectangle is
// computed here and the canvas only draws it. The sheet is centred on the board origin, and the
// orientation follows the board: a board wider than it is tall lies on a landscape sheet.
describe('workspaceRectMm', () => {
  it('answers nothing unless the workspace is A4', () => {
    expect(workspaceRectMm(null, BOUNDS)).toBeNull();
    expect(workspaceRectMm('Letter', BOUNDS)).toBeNull();
  });

  it('lays a landscape A4 sheet for a board wider than it is tall', () => {
    // BOUNDS is 100×50: wider than tall, so the 297 mm edge lies along X.
    expect(workspaceRectMm('A4', BOUNDS)).toEqual({
      minX: -148.5,
      minY: -105,
      maxX: 148.5,
      maxY: 105
    });
  });

  it('lays a portrait A4 sheet for a tall board or no board at all', () => {
    const tall = { minX: 0, minY: 0, maxX: 50, maxY: 100 };
    expect(workspaceRectMm('A4', tall)).toEqual({
      minX: -105,
      minY: -148.5,
      maxX: 105,
      maxY: 148.5
    });
    expect(workspaceRectMm('A4', null)).toEqual(workspaceRectMm('A4', tall));
  });
});
