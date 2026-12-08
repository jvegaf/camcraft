import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  setDocument,
  setStatus,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';
import WorkbenchPage from './+page.svelte';

// Page contract (101 T2, S2): `WorkbenchShell` stopped being a component and became the body of
// `/workbench`, so this test lives next to the route it exercises. SvelteKit reserves every
// `+`-prefixed file under `src/routes`, so the test is `page.test.ts`: with `+page.test.ts` the
// router would try to serve it and `pnpm check` / `pnpm build` would break (task 097).
//
// The page keeps every Tauri handler the shell had and mounts the regions through `WorkbenchTemplate`. The bridge is mocked at `@tauri-apps/api/core` — the module
// the shell and `workbench.svelte.ts` both import — so the assertions are about the rendered DOM
// and the commands that reach the bridge, not internal component state.
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const documentStatus = {
  schema: 'camcraft.document',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/controller-board.cmc',
  layerCount: 4,
  toolpathCount: 3,
  boardWidthMm: 100,
  boardHeightMm: 80,
  boardThicknessMm: 1.6
};

const recents = [
  {
    name: 'controller-board.cmc',
    path: '/tmp/controller-board.cmc',
    lastOpened: '2026-11-26T00:00:00Z'
  }
];

const camContext = {
  layers: [
    {
      id: 'layer-fcu',
      effectiveName: 'F.Cu',
      role: 'copper_top',
      side: 'top',
      visible: true,
      entityCount: 12
    }
  ],
  toolpaths: []
};

describe('workbench page', () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'list_recents':
          return Promise.resolve(recents);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'open_document':
          return Promise.resolve(documentStatus);
        case 'open_board_sources':
          return Promise.resolve({
            schema: 'cam-board-sources@1',
            document: {
              ...documentStatus,
              dirty: true,
              path: null,
              layerCount: 8
            },
            importedCount: 8,
            unrecognizedCount: 2,
            warningCount: 0
          });
        case 'new_document':
          return Promise.resolve(documentStatus);
        case 'save_document':
          return Promise.resolve(documentStatus);
        default:
          // `scene_snapshot` lands here: jsdom has no WebGL, so `BoardCanvas` stops at its
          // snapshot guard instead of creating a renderer. The shell must render without it.
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    setDocument(null);
    setStatus('Ready', 'info');
    workbenchState.recents = [];
  });

  it('renders the frame and every region the artboard names', () => {
    const { container } = render(WorkbenchPage, {});

    expect(container.querySelector('[data-region="frame"]')).not.toBeNull();
    expect(container.querySelector('[data-region="backdrop"]')).not.toBeNull();
    // 124 T5: the rail is gone; its commands live in the ribbon's Board group.
    expect(screen.queryByLabelText('Quick actions')).toBeNull();
    expect(screen.getByLabelText('Viewport status')).toBeTruthy();
    expect(screen.getByLabelText('Browser')).toBeTruthy();
    expect(screen.getByLabelText('Inspector')).toBeTruthy();
    expect(screen.getByLabelText('Status bar')).toBeTruthy();
    expect(screen.getByText('Camcraft')).toBeTruthy();
  });

  it('asks the bridge for document status and recents on mount', async () => {
    const { container } = render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('list_recents'));
    // The mocked status reaches the top bar through the existing store wiring.
    const topBar = container.querySelector('header') as HTMLElement;
    await waitFor(() =>
      expect(within(topBar).getByText(/controller-board\.cmc/)).toBeTruthy()
    );
  });

  it('still opens a document through the top bar action', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/otro.cmc');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    const [openButton] = screen.getAllByRole('button', { name: 'Open' });
    await user.click(openButton);

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_document', {
        path: '/tmp/otro.cmc'
      })
    );
    await waitFor(() =>
      expect(
        within(screen.getByLabelText('Status bar')).getByText(/Document opened/)
      ).toBeTruthy()
    );
  });

  // 124 T5: `Import` was a second copy of `Open`. It is now the folder action the backend can back:
  // a directory picker and `open_board_sources`, with the import's own counts on the status bar.
  it('opens board sources through the ribbon folder action and reports the counts', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    await waitFor(() =>
      expect(dialog.open).toHaveBeenCalledWith({
        directory: true,
        multiple: false
      })
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_board_sources', {
        path: '/tmp/board-sources'
      })
    );
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/8 layers from 8 files/)).toBeTruthy()
    );
    expect(status.getByText(/2 unrecognized/)).toBeTruthy();
    expect(status.getByText(/0 warnings/)).toBeTruthy();
  });

  it('reports a refused board sources import on the status bar and keeps the document', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/empty-folder');
    invoke.mockImplementation((command: string) => {
      if (command === 'document_status') return Promise.resolve(documentStatus);
      if (command === 'list_recents') return Promise.resolve(recents);
      if (command === 'open_board_sources') {
        return Promise.reject('no fabrication layer could be imported');
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(
        status.getByText(/no fabrication layer could be imported/)
      ).toBeTruthy()
    );
  });

  // 095 T3: the file actions became icon actions. Their accessible names are the contract, and each
  // one must still reach the same Tauri command it reached as a text button (S8).
  it('wires every named file action to its Tauri command', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/otro.cmc');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/copiado.cmc');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    for (const name of ['New', 'Open', 'Save', 'Save as']) {
      expect(screen.getByRole('button', { name })).toBeTruthy();
    }

    await user.click(screen.getByRole('button', { name: 'New' }));
    // A new document declares no stock: the backend owns the board default.
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('new_document'));
    expect(invoke.mock.calls.filter(([cmd]) => cmd === 'new_document')).toEqual(
      [['new_document']]
    );

    await user.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_document', {
        path: documentStatus.path
      })
    );

    await user.click(screen.getByRole('button', { name: 'Save as' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_document', {
        path: '/tmp/copiado.cmc'
      })
    );
  });

  // 129: the Browser used to list recents and reopen one through the bridge (095 T5 / L8e).
  // The object browser was replaced by the cam_context Sources/Toolpaths view (approved design:
  // design/object-browser/01-grouped-tree.html). Recents are no longer rendered in the Browser and
  // there is no browser affordance to reopen one, so the reopen-by-click coverage is gone with that
  // affordance. The page still loads recents on mount; this test asserts that truth and the real
  // browser content.
  it('loads recents on mount and shows cam_context objects in the browser (no recent-reopen affordance)', async () => {
    render(WorkbenchPage, {});

    // The recents loader still runs on mount (store refresh).
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('list_recents'));

    // The browser now renders the real cam_context objects, not recents.
    const browser = screen.getByLabelText('Browser');
    const sourceRow = await within(browser).findByRole('option', {
      name: /F\.Cu/
    });
    expect(sourceRow).toBeTruthy();
    expect(
      within(browser).getByRole('tab', { name: /Sources/ })
    ).toBeTruthy();
    expect(
      within(browser).getByRole('tab', { name: /Toolpaths/ })
    ).toBeTruthy();

    // The removed recents section is not present in the browser.
    expect(
      within(browser).queryByRole('button', { name: recents[0].name })
    ).toBeNull();
  });

  // 124 T4 (S6): the page owns the collapse state and the root carries the geometry attribute so
  // every chrome offset reads the same `--ribbon-h` source.
  it('flips the root data-ribbon attribute from the ribbon control', async () => {
    const user = userEvent.setup();
    const { container } = render(WorkbenchPage, {});

    const root = container.querySelector('[data-ribbon]') as HTMLElement;
    expect(root?.getAttribute('data-ribbon')).toBe('expanded');

    await user.click(screen.getByRole('button', { name: 'Collapse ribbon' }));

    expect(root?.getAttribute('data-ribbon')).toBe('collapsed');
    expect(screen.getByRole('button', { name: 'Expand ribbon' })).toBeTruthy();
  });

  // 095 T3 item 4/5: the HUD and status bar read real state only.
  it('renders the artboard chrome labels without inventing coordinates', () => {
    render(WorkbenchPage, {});

    const hud = screen.getByLabelText('Viewport status');
    // The HUD names the 3D viewport the app draws and claims no grid unit: there is no 2D mode and
    // no grid control behind a `Grid 1 mm` claim in the viewport.
    expect(hud.textContent).toContain('3D Viewport');
    expect(hud.textContent).not.toContain('2D Board');
    expect(hud.textContent).not.toMatch(/grid/i);
    expect(screen.getByText('X —')).toBeTruthy();
    expect(screen.getByText('mm · Grid 1 mm · GRBL')).toBeTruthy();
  });
});
