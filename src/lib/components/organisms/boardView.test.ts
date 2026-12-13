import { describe, expect, it } from 'vitest';
import {
  centreOn,
  FIT_PADDING_PX,
  fitToBounds,
  gridStep,
  hasGeometry,
  MAX_SCALE,
  MIN_GRID_PX,
  panBy,
  parseJumpTarget,
  sameBounds,
  screenToWorld,
  type ViewTransform,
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
    contours: [{ points: [0, 0, 10, 0, 10, 10], closed: true }],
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
