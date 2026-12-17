import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import WorkbenchPage from '../../../routes/workbench/+page.svelte';
import {
  clearProject,
  type DocumentStatus,
  setDocument,
  setStatus,
  workbenchState
} from '../workbench/workbench.svelte';
import {
  FIT_PADDING_PX,
  fitToBounds,
  MAX_SCALE,
  MIN_SCALE,
  screenToWorld,
  worldToScreen,
  ZOOM_STEP
} from './boardView';
import {
  type BoardViewFrame,
  boardViewFrame,
  captureViewPng,
  registerBoardViewSurface,
  setBoardViewFrame
} from './boardViewCommands';

// 145 T1 (S1 + S2 + S3): the three view commands of the ribbon — fit, zoom step and jump to a typed
// coordinate. The test drives the real surface the operator drives (the `View` tab and its
// commands, over a mounted `BoardCanvas`) and reads the frame the canvas publishes, never a canvas
// internal. jsdom has no 2D context, so it is stubbed minimally: the numbers under test are the
// transform, and `boardView.test.ts` owns the arithmetic.
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const VIEWPORT_WIDTH = 800;
const VIEWPORT_HEIGHT = 600;
const BOARD = { minX: 0, minY: 0, maxX: 100, maxY: 80 };

class FakePath2D {
  moveTo() {}
  lineTo() {}
  closePath() {}
  arc() {}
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
  layerCount: 1,
  toolpathCount: 0,
  boardWidthMm: BOARD.maxX,
  boardHeightMm: BOARD.maxY,
  boardThicknessMm: 1.6
};

function geometry() {
  return {
    schema: 'cam-board-geometry@1',
    units: 'mm',
    bounds: BOARD,
    layers: [
      {
        id: 'top',
        name: 'F.Cu',
        role: 'copper_top',
        side: 'top',
        visible: true,
        color: '#e04c4c',
        bounds: BOARD,
        contours: [{ points: [0, 0, 100, 0, 100, 80, 0, 80], closed: true }],
        drills: [],
        slots: []
      }
    ]
  };
}

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((command: string) => {
    switch (command) {
      case 'board_geometry':
        return Promise.resolve(geometry());
      case 'document_status':
        return Promise.resolve(documentStatus);
      case 'cam_context':
        return Promise.resolve({ layers: [], toolpaths: [] });
      case 'cam_operations':
        return Promise.resolve({ operations: [] });
      case 'list_recents':
        return Promise.resolve([]);
      default:
        return Promise.reject(new Error(`no bridge for ${command}`));
    }
  });
  vi.stubGlobal('Path2D', FakePath2D);
  vi.stubGlobal('ResizeObserver', FakeResizeObserver);
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    () =>
      ({
        setTransform() {},
        clearRect() {},
        fillRect() {},
        save() {},
        restore() {},
        transform() {},
        beginPath() {},
        moveTo() {},
        lineTo() {},
        arc() {},
        stroke() {},
        fillText() {},
        fillStyle: '',
        strokeStyle: '',
        lineWidth: 1,
        lineCap: 'butt',
        font: ''
      }) as unknown as CanvasRenderingContext2D
  );
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(
    VIEWPORT_WIDTH
  );
  vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(
    VIEWPORT_HEIGHT
  );
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue({
    x: 0,
    y: 0,
    left: 0,
    top: 0,
    right: VIEWPORT_WIDTH,
    bottom: VIEWPORT_HEIGHT,
    width: VIEWPORT_WIDTH,
    height: VIEWPORT_HEIGHT,
    toJSON: () => ({})
  } as DOMRect);
  clearProject();
  setBoardViewFrame(null);
  setStatus('Ready', 'ok');
  setDocument(documentStatus);
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function frame(): BoardViewFrame {
  const published = boardViewFrame();
  if (!published) throw new Error('the canvas published no view frame');
  return published;
}

async function mountWorkbench() {
  const result = render(WorkbenchPage, {});
  await waitFor(() => expect(boardViewFrame()).not.toBeNull());
  return result;
}

async function openViewTab() {
  const user = userEvent.setup();
  await user.click(screen.getByRole('tab', { name: 'View' }));
  return user;
}

function canvasOf(container: HTMLElement): HTMLCanvasElement {
  const canvas = container.querySelector('canvas');
  if (!canvas) throw new Error('the workbench rendered no board canvas');
  return canvas;
}

describe('board view commands', () => {
  // 145 S1: «Encuadrar con el tablero en 100×80 deja sus bordes dentro del lienzo con 24 px de
  // margen y la misma escala en ambos ejes.» The automatic fit at load is not the command, so the
  // test zooms away first and asks the command to bring the board back.
  it('fits a 100×80 board inside the canvas with its 24 px margin on both axes', async () => {
    const { container } = await mountWorkbench();
    await fireEvent.wheel(canvasOf(container), {
      clientX: 200,
      clientY: 150,
      deltaY: -240
    });
    const user = await openViewTab();
    await user.click(screen.getByRole('button', { name: 'Zoom fit' }));

    const view = frame();
    const fit = fitToBounds(BOARD, VIEWPORT_WIDTH, VIEWPORT_HEIGHT);
    expect(view.scale).toBeCloseTo(fit.scale, 9);

    for (const [x, y] of [
      [BOARD.minX, BOARD.minY],
      [BOARD.maxX, BOARD.minY],
      [BOARD.minX, BOARD.maxY],
      [BOARD.maxX, BOARD.maxY]
    ]) {
      const corner = worldToScreen(view, x, y);
      expect(corner.x).toBeGreaterThanOrEqual(FIT_PADDING_PX - 1e-9);
      expect(corner.x).toBeLessThanOrEqual(
        VIEWPORT_WIDTH - FIT_PADDING_PX + 1e-9
      );
      expect(corner.y).toBeGreaterThanOrEqual(FIT_PADDING_PX - 1e-9);
      expect(corner.y).toBeLessThanOrEqual(
        VIEWPORT_HEIGHT - FIT_PADDING_PX + 1e-9
      );
    }

    // 80 mm is the constrained axis at this viewport, so it wears the margin exactly. Y grows
    // upwards, so the board's top edge (`maxY`) is the canvas edge at 24 px, not the origin.
    expect(worldToScreen(view, 0, 0).y).toBeCloseTo(
      VIEWPORT_HEIGHT - FIT_PADDING_PX,
      9
    );
    expect(worldToScreen(view, 0, 80).y).toBeCloseTo(FIT_PADDING_PX, 9);
    // One scale for both axes: one millimetre is the same number of pixels in X and in Y.
    const pxPerMillimetreX =
      worldToScreen(view, 1, 0).x - worldToScreen(view, 0, 0).x;
    const pxPerMillimetreY =
      worldToScreen(view, 0, 0).y - worldToScreen(view, 0, 1).y;
    expect(pxPerMillimetreX).toBeCloseTo(pxPerMillimetreY, 12);
    expect(pxPerMillimetreX).toBeCloseTo(view.scale, 12);
  });

  // 145 S2: «Cada pulsación multiplica la escala por 1,5 y el encuadre se mantiene; veinte
  // pulsaciones no cruzan el límite de 0,05–500 px/mm.» One press is one click of the command; the
  // frame is the board point at the canvas centre, which the zoom keeps.
  it('multiplies the scale by 1.5 per press and never crosses the 0.05–500 limit', async () => {
    await mountWorkbench();
    const user = await openViewTab();
    const zoomIn = screen.getByRole('button', { name: 'Zoom in' });

    const start = frame();
    const centreBefore = screenToWorld(
      start,
      VIEWPORT_WIDTH / 2,
      VIEWPORT_HEIGHT / 2
    );
    let previous = start.scale;

    for (let press = 1; press <= 20; press += 1) {
      await user.click(zoomIn);
      const after = frame();
      expect(after.scale, `press ${press}`).toBeLessThanOrEqual(MAX_SCALE);
      expect(after.scale, `press ${press}`).toBeGreaterThanOrEqual(MIN_SCALE);
      if (previous * ZOOM_STEP <= MAX_SCALE) {
        expect(after.scale, `press ${press}`).toBeCloseTo(
          previous * ZOOM_STEP,
          9
        );
      }
      const centre = screenToWorld(
        after,
        VIEWPORT_WIDTH / 2,
        VIEWPORT_HEIGHT / 2
      );
      expect(centre.x, `press ${press}`).toBeCloseTo(centreBefore.x, 9);
      expect(centre.y, `press ${press}`).toBeCloseTo(centreBefore.y, 9);
      previous = after.scale;
    }

    // Twenty presses from the fit (6.9 px/mm) would reach ~22 900 px/mm: the twentieth press is
    // the one that must have been clamped, not a scale that merely stayed under the ceiling.
    expect(previous).toBe(MAX_SCALE);

    // Back to the fit so the zoom-out direction starts from a scale twenty steps can take below
    // the floor; 6.9 / 1.5^20 is ~0.002 px/mm, so the floor is what the presses must meet.
    await user.click(screen.getByRole('button', { name: 'Zoom fit' }));
    previous = frame().scale;
    const zoomOut = screen.getByRole('button', { name: 'Zoom out' });
    for (let press = 1; press <= 20; press += 1) {
      await user.click(zoomOut);
      const after = frame();
      expect(after.scale, `out press ${press}`).toBeLessThanOrEqual(MAX_SCALE);
      expect(after.scale, `out press ${press}`).toBeGreaterThanOrEqual(
        MIN_SCALE
      );
      if (previous / ZOOM_STEP >= MIN_SCALE) {
        expect(after.scale, `out press ${press}`).toBeCloseTo(
          previous / ZOOM_STEP,
          9
        );
      }
      previous = after.scale;
    }

    expect(previous).toBe(MIN_SCALE);
  });

  // 145 S3: «Teclear (30, 40) deja ese punto en el centro del lienzo con el zoom intacto y un valor
  // no numérico se rechaza sin mover la vista.»
  it('centres the typed coordinate without touching the zoom', async () => {
    const { container } = await mountWorkbench();
    await fireEvent.wheel(canvasOf(container), {
      clientX: 200,
      clientY: 150,
      deltaY: -120
    });
    const user = await openViewTab();
    const before = frame();

    await user.type(
      screen.getByRole('textbox', { name: 'Jump to location (x, y)' }),
      '(30, 40)'
    );
    await user.click(screen.getByRole('button', { name: 'Jump to location' }));

    const after = frame();
    expect(after.scale).toBe(before.scale);
    const centre = worldToScreen(after, 30, 40);
    expect(centre.x).toBeCloseTo(VIEWPORT_WIDTH / 2, 9);
    expect(centre.y).toBeCloseTo(VIEWPORT_HEIGHT / 2, 9);
  });

  it('rejects a non-numeric coordinate without moving the view', async () => {
    await mountWorkbench();
    const user = await openViewTab();
    const before = frame();

    await user.type(
      screen.getByRole('textbox', { name: 'Jump to location (x, y)' }),
      'abc'
    );
    await user.click(screen.getByRole('button', { name: 'Jump to location' }));

    expect(frame()).toEqual(before);
    expect(workbenchState.statusKind).toBe('error');
    expect(workbenchState.statusMessage).toMatch(/coordinate/i);
  });
});

// DEBT-009: the capture crosses the IPC boundary as the base64 string the canvas encoded. It used
// to be decoded here into an array of numbers, a decimal number and a comma per byte allocated on
// the UI thread; the host decodes it once now.
describe('captureViewPng', () => {
  // The 1×1 RGBA PNG `toDataURL('image/png')` spells for the canvas.
  const PNG_DATA_URL =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';
  const PNG_BASE64 = PNG_DATA_URL.slice('data:image/png;base64,'.length);

  it('hands over the base64 the canvas encoded, undecoded', async () => {
    await mountWorkbench();
    vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue(
      PNG_DATA_URL
    );

    expect(captureViewPng()).toBe(PNG_BASE64);
  });

  it('has nothing to capture when no view is showing', () => {
    registerBoardViewSurface(null);

    expect(captureViewPng()).toBeNull();
  });

  it('refuses a capture that is not a PNG data URL', async () => {
    await mountWorkbench();
    vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue(
      'data:image/jpeg;base64,AAAA'
    );

    expect(captureViewPng()).toBeNull();
  });
});
