import { render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import Page from './+page.svelte';

// Route test for `/` (131 T1, S1). The start screen used to live here; the route now mounts the
// workbench screen, the same screen `/workspace` mounts. The assertions are thin on purpose: they
// prove the workbench is what `/` renders, and that the removed start screen is nowhere in it.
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

describe('root route', () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve({ layers: [], toolpaths: [] });
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve([]);
        default:
          // `board_geometry` lands here: this route test mounts the shell without a board, so
          // `BoardCanvas` takes its no-geometry path and the frame still renders. jsdom also has no
          // 2D context, so the canvas is never painted here.
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
  });

  it('mounts the workbench screen', async () => {
    const { container } = render(Page);

    expect(container.querySelector('[data-region="frame"]')).not.toBeNull();
    expect(screen.getByLabelText('Viewport status')).toBeTruthy();
    expect(screen.getByLabelText('Browser')).toBeTruthy();
    expect(screen.getByLabelText('Inspector')).toBeTruthy();
    expect(screen.getByLabelText('Status bar')).toBeTruthy();
    expect(screen.getByText('Camcraft')).toBeTruthy();

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    const topBar = container.querySelector('header') as HTMLElement;
    await waitFor(() =>
      expect(within(topBar).getByText(/controller-board\.cmc/)).toBeTruthy()
    );
  });

  it('no longer renders the start screen', () => {
    render(Page);

    expect(screen.queryByText('Welcome to the CAM studio')).toBeNull();
    expect(
      screen.queryByRole('button', { name: /New PCB project/ })
    ).toBeNull();
  });
});
