import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  applyCamContext,
  closeOrigin,
  openOrigin,
  setDocument,
  setStatus,
  workbenchState
} from '../workbench/workbench.svelte';
import OriginDialog from './OriginDialog.svelte';
import StatusBar from './StatusBar.svelte';

// 154 T3 (S4, gap B3): the Origin dialog reads `setupOrigin` from `cam_context` and sets it
// through `board_set_origin` as one undoable step, showing the updated value and any refusal.
const documentStatus = {
  schema: 'camcraft.document',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/controller-board.cmc',
  layerCount: 1,
  toolpathCount: 0,
  boardWidthMm: 100,
  boardHeightMm: 50,
  boardThicknessMm: 1.6
};

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

function installBridge(invoke: Invoke): () => void {
  const w = window as unknown as Record<string, unknown>;
  const previous = w.__TAURI_INTERNALS__;
  w.__TAURI_INTERNALS__ = { invoke };
  return () => {
    if (previous === undefined) {
      delete w.__TAURI_INTERNALS__;
    } else {
      w.__TAURI_INTERNALS__ = previous;
    }
  };
}

describe('OriginDialog', () => {
  let restore: (() => void) | null = null;
  let calls: [string, unknown][] = [];
  let origin = 'top_left';

  function loadContext() {
    applyCamContext({
      schema: 'cam-context@2',
      layers: [
        {
          id: 'l1',
          effectiveName: 'top.gtl',
          role: 'copper_top',
          side: 'top',
          visible: true,
          entityCount: 12
        }
      ],
      setupOrigin: origin
    });
  }

  function bridge(
    overrides: Record<
      string,
      (args: Record<string, unknown>) => Promise<unknown>
    > = {}
  ) {
    return installBridge(async (cmd, args = {}) => {
      calls.push([cmd, args]);
      if (overrides[cmd]) return overrides[cmd](args);
      switch (cmd) {
        case 'board_set_origin':
          origin = String(args.corner);
          return { schema: 'cam-geometry@1', document: documentStatus };
        case 'cam_context':
          return {
            schema: 'cam-context@2',
            layers: [
              {
                id: 'l1',
                effectiveName: 'top.gtl',
                role: 'copper_top',
                side: 'top',
                visible: true,
                entityCount: 12
              }
            ],
            setupOrigin: origin
          };
        default:
          throw new Error(`no bridge for ${cmd}`);
      }
    });
  }

  beforeEach(() => {
    calls = [];
    origin = 'top_left';
    setDocument(documentStatus);
    setStatus('Ready', 'ok');
    loadContext();
    openOrigin();
  });

  afterEach(() => {
    closeOrigin();
    restore?.();
    restore = null;
  });

  it('shows the current setupOrigin and the three corners from cam_context', () => {
    restore = bridge();
    render(OriginDialog);

    const dialog = screen.getByRole('dialog', { name: 'Origin' });
    expect(within(dialog).getByTestId('origin-current').textContent).toContain(
      'Top left'
    );
    expect(within(dialog).getByText('top_left')).toBeTruthy();
    const buttons = within(dialog)
      .getAllByRole('button')
      .map(
        button =>
          button.getAttribute('aria-label') ?? button.textContent?.trim()
      );
    expect(buttons).toEqual(['Close', 'Bottom left', 'Top left', 'Center']);
    expect(
      within(dialog)
        .getByRole('button', { name: 'Top left' })
        .getAttribute('aria-pressed')
    ).toBe('true');
  });

  it('calls board_set_origin with the chosen corner and shows the updated value', async () => {
    const user = userEvent.setup();
    restore = bridge();
    render(OriginDialog);
    render(StatusBar);

    await user.click(screen.getByRole('button', { name: 'Center' }));

    await waitFor(() =>
      expect(calls).toContainEqual(['board_set_origin', { corner: 'center' }])
    );
    await waitFor(() => expect(workbenchState.setupOrigin).toBe('center'));
    expect(screen.getByTestId('origin-current').textContent).toContain(
      'Center'
    );
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /Setup origin: Center/
      )
    ).toBeTruthy();
    expect(workbenchState.originRefusal).toBeNull();
  });

  it('shows a refusal readable with normalizeCommandRefusal and keeps the published origin', async () => {
    const user = userEvent.setup();
    restore = bridge({
      board_set_origin: async () => {
        throw {
          code: 'origin_refused',
          message: 'no document is open to set the origin of'
        };
      }
    });
    render(OriginDialog);
    render(StatusBar);

    await user.click(screen.getByRole('button', { name: 'Bottom left' }));

    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('origin_refused');
    expect(alert.textContent).toContain(
      'no document is open to set the origin of'
    );
    expect(
      within(screen.getByLabelText('Status bar')).getByText(/origin_refused/)
    ).toBeTruthy();
    expect(workbenchState.originRefusal).toEqual({
      code: 'origin_refused',
      message: 'no document is open to set the origin of'
    });
    expect(workbenchState.setupOrigin).toBe('top_left');
  });

  it('shows a clear empty state when no document is open', () => {
    restore = bridge();
    setDocument(null);
    applyCamContext({ schema: 'cam-context@2', layers: [], setupOrigin: null });
    render(OriginDialog);

    expect(screen.getByText(/no document is open/i)).toBeTruthy();
    expect(
      (screen.getByRole('button', { name: 'Bottom left' }) as HTMLButtonElement)
        .disabled
    ).toBe(true);
  });

  it('closes on Escape', async () => {
    const user = userEvent.setup();
    restore = bridge();
    render(OriginDialog);

    await user.keyboard('{Escape}');

    expect(workbenchState.originOpen).toBe(false);
    expect(screen.queryByRole('dialog', { name: 'Origin' })).toBeNull();
  });
});
