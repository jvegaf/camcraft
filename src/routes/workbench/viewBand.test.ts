import {
  fireEvent,
  render,
  screen,
  waitFor,
  within
} from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { workbenchTemplate } from 'styled-system/recipes';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { boardViewFrame } from '$lib/components/organisms/boardViewCommands';
import {
  clearProject,
  type DocumentStatus,
  setDocument,
  setStatus,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';
import { workbenchView } from '$lib/components/workbench/workbenchView.svelte';
import WorkbenchPage from './+page.svelte';

// 145 T2 (S4 + S5 + S6 + S7): the `View` band of the workbench page — show/hide every layer at
// once, collapse the two panels, hide the HUD and toggle fullscreen.
//
// Everything here is driven through what the operator touches (the band's buttons and the page) and
// read back from what the app already publishes: the `cam_context` rows the Browser renders, the
// view frame `BoardCanvas` publishes, the regions `WorkbenchTemplate` renders and the commands that
// cross the bridge. No component internal is inspected, and jsdom has no layout: the canvas keeps
// its own 2D context stub, whose `clearRect` starts a draw, so "the canvas drew three contours" is
// asked of the renderer instead of a data attribute invented for the test.
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const VIEWPORT_WIDTH = 800;
const VIEWPORT_HEIGHT = 600;
const BOARD = { minX: 0, minY: 0, maxX: 100, maxY: 80 };

// Three source layers, each with one closed contour: the smallest document S4 names ("con tres
// capas"). They start hidden so «mostrar todas» has three layers to show and «ocultar todas» three
// contours to take away.
const LAYERS = [
  {
    id: 'top',
    name: 'F.Cu',
    role: 'copper_top',
    side: 'top',
    color: '#e04c4c'
  },
  {
    id: 'inner',
    name: 'In1.Cu',
    role: 'copper_inner',
    side: 'top',
    color: '#43a047'
  },
  {
    id: 'bottom',
    name: 'B.Cu',
    role: 'copper_bottom',
    side: 'bottom',
    color: '#4c8ce0'
  }
] as const;
const LAYER_COLORS = new Set<string>(LAYERS.map(layer => layer.color));

let layerVisible: Record<string, boolean> = {};

const documentStatus: DocumentStatus = {
  schema: 'camcraft.document',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/three-layers.cmc',
  layerCount: LAYERS.length,
  toolpathCount: 0,
  boardWidthMm: BOARD.maxX,
  boardHeightMm: BOARD.maxY,
  boardThicknessMm: 1.6
};

type DrawnStroke = { style: string; path: unknown };

/**
 * The 2D context `BoardCanvas` draws on. A draw starts with `clearRect`, so the strokes recorded
 * after the last `clearRect` are exactly the strokes of the most recent frame — the grid and
 * whatever layer contours survived the visibility filter.
 */
class RecordingContext {
  draws: DrawnStroke[][] = [];
  private current: DrawnStroke[] = [];
  private style = '';
  lineWidth = 1;
  lineCap = 'butt';
  font = '';
  fillStyle = '';

  get strokeStyle() {
    return this.style;
  }
  set strokeStyle(value: string) {
    this.style = value;
  }
  setTransform() {}
  clearRect() {
    this.current = [];
    this.draws.push(this.current);
  }
  fillRect() {}
  save() {}
  restore() {}
  transform() {}
  beginPath() {}
  moveTo() {}
  lineTo() {}
  arc() {}
  stroke(path?: unknown) {
    this.current.push({ style: this.style, path });
  }
  fillText() {}
}

let context: RecordingContext;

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

function geometry() {
  return {
    schema: 'cam-board-geometry@1',
    units: 'mm',
    bounds: BOARD,
    layers: LAYERS.map(layer => ({
      id: layer.id,
      name: layer.name,
      role: layer.role,
      side: layer.side,
      visible: layerVisible[layer.id] === true,
      color: layer.color,
      bounds: BOARD,
      contours: [{ points: [0, 0, 100, 0, 100, 80, 0, 80], closed: true }],
      drills: [],
      slots: []
    }))
  };
}

beforeEach(() => {
  layerVisible = Object.fromEntries(LAYERS.map(layer => [layer.id, false]));
  invoke.mockReset();
  invoke.mockImplementation(
    (command: string, args?: Record<string, unknown>) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'board_geometry':
          return Promise.resolve(geometry());
        case 'cam_context':
          return Promise.resolve({
            layers: LAYERS.map(layer => ({
              id: layer.id,
              effectiveName: layer.name,
              role: layer.role,
              side: layer.side,
              visible: layerVisible[layer.id] === true,
              entityCount: 1
            })),
            toolpaths: []
          });
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve([]);
        case 'layer_set_visible':
          layerVisible[String(args?.layerId)] = args?.visible === true;
          return Promise.resolve({
            schema: 'cam-geometry@1',
            document: { ...documentStatus, dirty: true },
            historyDepth: 1,
            canUndo: true
          });
        case 'window_set_fullscreen':
          return Promise.resolve(args?.fullscreen === true);
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    }
  );
  vi.stubGlobal('Path2D', FakePath2D);
  vi.stubGlobal('ResizeObserver', FakeResizeObserver);
  context = new RecordingContext();
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    () => context as unknown as CanvasRenderingContext2D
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
  // The chrome is operator state that outlives a document, so a test that hid a panel would leak
  // into the next one: every test starts with the workbench as it ships.
  workbenchView.hudVisible = true;
  workbenchView.browserVisible = true;
  workbenchView.inspectorVisible = true;
  workbenchView.fullscreen = false;
  setStatus('Ready', 'ok');
  setDocument(documentStatus);
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

/** The strokes of the most recent draw the canvas asked its context for. */
function latestDraw(): DrawnStroke[] {
  const draw = context.draws.at(-1);
  if (!draw) throw new Error('the canvas never drew');
  return draw;
}

function contourCount(draw: DrawnStroke[]): number {
  return draw.filter(stroke => LAYER_COLORS.has(stroke.style)).length;
}

function gridCount(draw: DrawnStroke[]): number {
  return draw.filter(stroke => stroke.style.startsWith('rgba(')).length;
}

async function mountWorkbench() {
  const result = render(WorkbenchPage, {});
  await waitFor(() => expect(boardViewFrame()).not.toBeNull());
  return result;
}

async function openViewBand() {
  const user = userEvent.setup();
  await user.click(screen.getByRole('tab', { name: 'View' }));
  return user;
}

function viewportRegion(container: HTMLElement): HTMLElement {
  const region = container.querySelector('[data-slot="viewport"]');
  if (!region) throw new Error('the page rendered no viewport region');
  return region as HTMLElement;
}

function visibleCommands(name: string): unknown[] {
  return invoke.mock.calls
    .filter(call => call[0] === name)
    .map(call => call[1]);
}

// Every command that installs or writes a document. Fullscreen is chrome: none of these may follow
// a window command, because "el estado no se escribe en el documento".
const DOCUMENT_WRITES = new Set([
  'save_document',
  'open_document',
  'open_board_sources',
  'new_document',
  'update_settings',
  'layer_set_visible'
]);

const isDocumentWrite = (command: string) => DOCUMENT_WRITES.has(command);

describe('View band — global layer visibility (145 S4)', () => {
  // 145 S4: «Con tres capas, «mostrar todas» deja `visible: true` en las tres y el lienzo dibuja
  // tres contornos; «ocultar todas» deja el lienzo con la rejilla y ningún contorno.»
  it('shows all three layers, draws three contours and takes them away again', async () => {
    const { container } = await mountWorkbench();
    expect(container.querySelector('canvas')).not.toBeNull();
    await waitFor(() => expect(contourCount(latestDraw())).toBe(0));

    const user = await openViewBand();
    await user.click(screen.getByRole('button', { name: 'Show all layers' }));

    await waitFor(() => expect(contourCount(latestDraw())).toBe(3));
    // The command crossed the boundary once per hidden layer, in document order.
    expect(visibleCommands('layer_set_visible')).toEqual([
      { layerId: 'top', visible: true },
      { layerId: 'inner', visible: true },
      { layerId: 'bottom', visible: true }
    ]);
    // `visible: true` in all three, as the operator reads it in the Browser the command refreshed.
    const browser = screen.getByLabelText('Browser');
    for (const layer of LAYERS) {
      const row = await within(browser).findByRole('button', {
        name: `Visibility of layer ${layer.name}`
      });
      expect(row.getAttribute('aria-pressed'), layer.name).toBe('true');
    }

    await user.click(screen.getByRole('button', { name: 'Hide all layers' }));

    await waitFor(() => expect(contourCount(latestDraw())).toBe(0));
    expect(visibleCommands('layer_set_visible')).toHaveLength(6);
    expect(visibleCommands('layer_set_visible').slice(3)).toEqual([
      { layerId: 'top', visible: false },
      { layerId: 'inner', visible: false },
      { layerId: 'bottom', visible: false }
    ]);
    // The grid is still drawn: hiding every layer is not hiding the board view.
    expect(gridCount(latestDraw())).toBeGreaterThan(0);
    for (const layer of LAYERS) {
      const row = await within(screen.getByLabelText('Browser')).findByRole(
        'button',
        { name: `Visibility of layer ${layer.name}` }
      );
      expect(row.getAttribute('aria-pressed'), layer.name).toBe('false');
    }
  });

  it('offers the bulk commands only while a document with layers is open', async () => {
    const { unmount } = await mountWorkbench();
    await openViewBand();
    expect(
      (
        screen.getByRole('button', {
          name: 'Show all layers'
        }) as HTMLButtonElement
      ).disabled
    ).toBe(false);
    unmount();

    // A document with no layers keeps the band's layout and says why the command cannot run.
    clearProject();
    const empty = { ...documentStatus, path: null, layerCount: 0 };
    invoke.mockImplementation((command: string) =>
      command === 'document_status'
        ? Promise.resolve(empty)
        : command === 'cam_context'
          ? Promise.resolve({ layers: [], toolpaths: [] })
          : command === 'cam_operations'
            ? Promise.resolve({ operations: [] })
            : command === 'list_recents'
              ? Promise.resolve([])
              : Promise.reject(new Error(`no bridge for ${command}`))
    );
    render(WorkbenchPage, {});
    const second = userEvent.setup();
    await second.click(screen.getByRole('tab', { name: 'View' }));
    await waitFor(() => expect(workbenchState.document?.layerCount).toBe(0));

    for (const label of ['Show all layers', 'Hide all layers']) {
      const command = screen.getByRole('button', { name: label });
      expect((command as HTMLButtonElement).disabled, label).toBe(true);
      expect(command.textContent, label).toContain('— no board is open.');
    }
  });
});

describe('View band — the HUD (145 S5)', () => {
  // 145 S5: «Ocultar el HUD lo retira y el lienzo conserva su encuadre; mostrarlo lo devuelve con
  // las mismas coordenadas que antes.»
  it('hides the HUD without moving the view and brings it back with the same numbers', async () => {
    await mountWorkbench();
    const hud = screen.getByLabelText('Viewport status');
    const numbersBefore = hud.textContent;
    const frameBefore = boardViewFrame();

    const user = await openViewBand();
    await user.click(screen.getByRole('button', { name: 'Toggle HUD' }));

    expect(screen.queryByLabelText('Viewport status')).toBeNull();
    expect(boardViewFrame()).toEqual(frameBefore);

    await user.click(screen.getByRole('button', { name: 'Toggle HUD' }));

    expect(screen.getByLabelText('Viewport status').textContent).toBe(
      numbersBefore
    );
    expect(boardViewFrame()).toEqual(frameBefore);
  });
});

describe('View band — the two panels (145 S6)', () => {
  // 145 S6: «Ocultar el browser deja el lienzo con el ancho liberado y el botón vuelve a mostrarlo;
  // ocultar los dos paneles no deja ninguna zona muerta sobre el dibujo.»
  it('takes the browser out, gives the canvas its width back and returns it', async () => {
    const { container } = await mountWorkbench();
    expect(screen.getByLabelText('Browser')).toBeTruthy();
    // The canvas starts to the right of the browser's column, so the drawing is not behind the card.
    expect(viewportRegion(container).getAttribute('class')).toContain(
      workbenchTemplate({ panels: 'both' }).viewport
    );

    const user = await openViewBand();
    await user.click(screen.getByRole('button', { name: 'Toggle browser' }));

    expect(screen.queryByLabelText('Browser')).toBeNull();
    // The browser's column is no longer reserved: the canvas wears the inspector-only inset.
    expect(viewportRegion(container).getAttribute('class')).toContain(
      workbenchTemplate({ panels: 'inspector' }).viewport
    );
    expect(boardViewFrame()).not.toBeNull();

    await user.click(screen.getByRole('button', { name: 'Toggle browser' }));
    expect(screen.getByLabelText('Browser')).toBeTruthy();
    expect(viewportRegion(container).getAttribute('class')).toContain(
      workbenchTemplate({ panels: 'both' }).viewport
    );
  });

  it('leaves no dead zone over the drawing when both panels are hidden', async () => {
    const { container } = await mountWorkbench();
    const user = await openViewBand();

    await user.click(screen.getByRole('button', { name: 'Toggle browser' }));
    await user.click(screen.getByRole('button', { name: 'Toggle inspector' }));

    expect(screen.queryByLabelText('Browser')).toBeNull();
    expect(screen.queryByLabelText('Inspector')).toBeNull();
    expect(viewportRegion(container).getAttribute('class')).toContain(
      workbenchTemplate({ panels: 'none' }).viewport
    );
  });
});

describe('View band — fullscreen (145 S7)', () => {
  // 145 S7: «El comando entra y sale de pantalla completa y la ribbon y el lienzo siguen ocupando
  // el alto disponible; el estado no se escribe en el documento.»
  it('enters and leaves fullscreen while the ribbon and the canvas keep the available height', async () => {
    const { container } = await mountWorkbench();
    const regionBefore = viewportRegion(container).getAttribute('class');
    const documentBefore = { ...workbenchState.document };
    invoke.mockClear();

    const user = await openViewBand();
    await user.click(screen.getByRole('button', { name: 'Toggle fullscreen' }));

    await waitFor(() =>
      expect(visibleCommands('window_set_fullscreen')).toEqual([
        { fullscreen: true }
      ])
    );
    // The ribbon band and the canvas are still there, and the canvas region still starts under the
    // ribbon and reaches the bottom gutter: entering fullscreen removes the window's chrome, never
    // the app's own.
    expect(
      screen.getByRole('tabpanel', { name: 'View commands' })
    ).toBeTruthy();
    expect(container.querySelector('canvas')).not.toBeNull();
    expect(viewportRegion(container).getAttribute('class')).toBe(regionBefore);
    expect(boardViewFrame()).not.toBeNull();

    // The state is not written into the document: no command that writes a document crossed the
    // boundary, and the document the page holds is the same one.
    expect(
      [...invoke.mock.calls].map(call => call[0]).filter(isDocumentWrite)
    ).toEqual([]);
    expect(workbenchState.document).toEqual(documentBefore);

    await user.click(screen.getByRole('button', { name: 'Toggle fullscreen' }));
    await waitFor(() =>
      expect(visibleCommands('window_set_fullscreen')).toEqual([
        { fullscreen: true },
        { fullscreen: false }
      ])
    );
    expect(workbenchState.document).toEqual(documentBefore);
  });

  it('reports a refused fullscreen change on the status line without touching the document', async () => {
    await mountWorkbench();
    const documentBefore = { ...workbenchState.document };
    invoke.mockImplementation((command: string) => {
      if (command === 'window_set_fullscreen') {
        return Promise.reject({
          code: 'window_fullscreen_failed',
          message: 'the window manager refused'
        });
      }
      if (command === 'document_status') return Promise.resolve(documentBefore);
      if (command === 'list_recents') return Promise.resolve([]);
      if (command === 'cam_operations')
        return Promise.resolve({ operations: [] });
      if (command === 'cam_context')
        return Promise.resolve({ layers: [], toolpaths: [] });
      if (command === 'board_geometry') return Promise.resolve(geometry());
      return Promise.reject(new Error(`no bridge for ${command}`));
    });

    const user = await openViewBand();
    await user.click(screen.getByRole('button', { name: 'Toggle fullscreen' }));

    await waitFor(() => expect(workbenchState.statusKind).toBe('error'));
    expect(workbenchState.statusMessage).toMatch(/fullscreen/i);
    expect(workbenchView.fullscreen).toBe(false);
    expect(workbenchState.document).toEqual(documentBefore);
  });
});

// 148 T1 (S2 · G-EXP-03): `Save view` writes the file the save dialog returned, with the bytes the
// canvas itself encoded — the canvas's own pixels, so the framing is the screen's by construction.
describe('View band — save the view (148 T1, S2)', () => {
  // The 1×1 RGBA PNG the mocked capture answers with, and the byte array the wire format carries:
  // `data:image/png;base64,` + base64, sent as the array of bytes it spells.
  const PNG_DATA_URL =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';
  const PNG_BYTES = Array.from(
    atob(PNG_DATA_URL.slice('data:image/png;base64,'.length)),
    char => char.charCodeAt(0)
  );

  function bridgeWithViewWrite() {
    invoke.mockImplementation(
      (command: string, args?: Record<string, unknown>) => {
        switch (command) {
          case 'document_status':
            return Promise.resolve(documentStatus);
          case 'board_geometry':
            return Promise.resolve(geometry());
          case 'cam_context':
            return Promise.resolve({ layers: [], toolpaths: [] });
          case 'cam_operations':
            return Promise.resolve({ operations: [] });
          case 'list_recents':
            return Promise.resolve([]);
          case 'view_image_write':
            return Promise.resolve({
              schema: 'cam-view-image@1',
              path:
                args?.request && (args.request as { outPath: string }).outPath,
              bytes: PNG_BYTES.length
            });
          default:
            return Promise.reject(new Error(`no bridge for ${command}`));
        }
      }
    );
  }

  it('writes the captured PNG through the save dialog and reports the file', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/vista.png');
    bridgeWithViewWrite();
    vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue(
      PNG_DATA_URL
    );
    const { container } = await mountWorkbench();
    const user = await openViewBand();

    await user.click(screen.getByRole('button', { name: 'Save view' }));

    expect(container.querySelector('canvas')).not.toBeNull();
    // The dialog is the view file's shape: a PNG, and nothing else.
    expect(dialog.save).toHaveBeenCalledWith({
      filters: [{ name: 'PNG image', extensions: ['png'] }]
    });
    // The request shape is the Rust `ViewImageWriteRequest`: the path the dialog returned and the
    // bytes the canvas's own encoder produced, nothing derived in between.
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('view_image_write', {
        request: { outPath: '/tmp/vista.png', bytes: PNG_BYTES }
      })
    );
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() => expect(status.getByText(/vista\.png/)).toBeTruthy());
    expect(workbenchState.statusKind).toBe('ok');
  });

  it('does nothing at all when the save dialog is cancelled', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.save).mockResolvedValue(null);
    bridgeWithViewWrite();
    const toDataUrl = vi
      .spyOn(HTMLCanvasElement.prototype, 'toDataURL')
      .mockReturnValue(PNG_DATA_URL);
    await mountWorkbench();
    const user = await openViewBand();

    await user.click(screen.getByRole('button', { name: 'Save view' }));

    await waitFor(() => expect(dialog.save).toHaveBeenCalled());
    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'view_image_write'
    );
    expect(workbenchState.statusMessage).toBe('Ready');
    expect(toDataUrl).not.toHaveBeenCalled();
  });
});

// PRESERVE: the pan and zoom the view already had still work with the band's new neighbours, and
// the frame the earlier view commands publish is untouched by any of them.
describe('the O7 view commands next to the new band groups', () => {
  it('keeps the zoom step and the wheel working after the band grew', async () => {
    const { container } = await mountWorkbench();
    const scaleBefore = boardViewFrame()?.scale ?? 0;
    const user = await openViewBand();
    await user.click(screen.getByRole('button', { name: 'Zoom in' }));
    expect(boardViewFrame()?.scale).toBeCloseTo(scaleBefore * 1.5, 9);

    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    await fireEvent.wheel(canvas, { clientX: 200, clientY: 150, deltaY: -120 });
    expect(boardViewFrame()?.scale).toBeGreaterThan(scaleBefore * 1.5);
  });
});
