import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  closeAbout,
  openAbout,
  workbenchState
} from '../workbench/workbench.svelte';
import AboutDialog from './AboutDialog.svelte';

// 149 T2 (S2 · G-UI-18): the About dialog shows the Tauri manifest's version and the document
// schema, both answered by the backend. The bridge mock answers values no literal in the dialog
// could plausibly carry, so a hand-typed string would fail these assertions.
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const ANSWER = {
  version: '9.8.7-manifest',
  documentSchema: 'camcraft/document@test'
};

describe('AboutDialog', () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation(async (command: string) => {
      if (command === 'app_info') return ANSWER;
      throw new Error(`unexpected command ${command}`);
    });
    closeAbout();
  });

  it('shows nothing while the store says it is closed', () => {
    render(AboutDialog);

    expect(screen.queryByRole('dialog', { name: 'About' })).toBeNull();
  });

  it('shows the version and schema the command answers, never a typed literal', async () => {
    openAbout();
    render(AboutDialog);

    await waitFor(() => {
      expect(screen.getByTestId('about-version').textContent).toBe(
        ANSWER.version
      );
      expect(screen.getByTestId('about-schema').textContent).toBe(
        ANSWER.documentSchema
      );
    });
    expect(invoke).toHaveBeenCalledWith('app_info');
    // The values this build actually carries are not written in the dialog.
    expect(screen.queryByText('0.1.0')).toBeNull();
    expect(screen.queryByText('camcraft/document@1')).toBeNull();
  });

  it('shows the command refusal verbatim', async () => {
    invoke.mockRejectedValue({
      code: 'command_panicked',
      message: 'the command panicked: the Tauri manifest has no version'
    });
    openAbout();
    render(AboutDialog);

    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain(
        'the command panicked: the Tauri manifest has no version'
      );
    });
    expect(screen.queryByTestId('about-version')).toBeNull();
  });

  it('closes on Escape', async () => {
    const user = userEvent.setup();
    openAbout();
    render(AboutDialog);

    await user.keyboard('{Escape}');

    expect(workbenchState.aboutOpen).toBe(false);
  });
});
