import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import {
  DISPLAY_SETTINGS_DEFAULTS,
  setDisplaySettings
} from '../workbench/workbench.svelte';
import BoardEmptyState from './BoardEmptyState.svelte';

// Empty viewport state (131 T1, S8 + S12): with no document open the viewport declares absence and
// offers the real actions, never a placeholder board. The recents list is the start screen's
// behaviour kept alive (`src/routes/+page.svelte` before 131): entries only when there are any, and
// each one reopens its own path.
const recent = {
  name: 'controller-board.cmc',
  path: '/tmp/controller-board.cmc',
  lastOpened: '2026-11-26T00:00:00Z'
};

describe('board empty state', () => {
  it('declares no board is open and wires the folder and document actions', async () => {
    const onopenboardfolder = vi.fn();
    const onopenproject = vi.fn();
    const user = userEvent.setup();
    render(BoardEmptyState, { onopenboardfolder, onopenproject });

    expect(screen.getByText(/No board is open/)).toBeTruthy();

    await user.click(screen.getByRole('button', { name: 'Open board folder' }));
    expect(onopenboardfolder).toHaveBeenCalledTimes(1);

    await user.click(
      screen.getByRole('button', { name: 'Open project (.cmc)' })
    );
    expect(onopenproject).toHaveBeenCalledTimes(1);
  });

  it('renders no recent list when there are no entries', () => {
    render(BoardEmptyState, { recents: [] });

    expect(screen.queryByRole('list', { name: 'Recent projects' })).toBeNull();
    expect(screen.queryByText(recent.name)).toBeNull();
  });

  it('lists the recent projects and reopens one by its path', async () => {
    const onopenrecent = vi.fn();
    const user = userEvent.setup();
    render(BoardEmptyState, { recents: [recent], onopenrecent });

    await user.click(await screen.findByText(recent.name));

    expect(onopenrecent).toHaveBeenCalledWith(recent.path);
  });

  // 145 T6 (S18): the criterion's own test — the stored language preference reaches the empty
  // state through the store, so changing it to "es" is compared on the empty-state title.
  it('answers the Spanish empty-state title when the stored language is "es"', () => {
    setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS, language: 'es' });
    try {
      render(BoardEmptyState, {});

      expect(
        screen.getByRole('heading', { name: 'No hay ninguna placa abierta' })
      ).toBeTruthy();
    } finally {
      setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS });
    }
  });
});
