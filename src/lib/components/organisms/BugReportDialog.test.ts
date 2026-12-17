import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  closeBugReport,
  openBugReport,
  workbenchState
} from '../workbench/workbench.svelte';
import BugReportDialog from './BugReportDialog.svelte';

// 149 T3 (S3 · G-UI-17): the bug report dialog composes its text from the backend's answer. The
// bridge mock answers values no literal in the dialog could plausibly carry, so a hand-typed
// version or platform would fail these assertions; the log path is the answer's, or the text
// says no log exists instead of printing one.
const { invoke, revealItemInDir } = vi.hoisted(() => ({
  invoke: vi.fn(),
  revealItemInDir: vi.fn()
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-opener', () => ({ revealItemInDir }));

const ANSWER = {
  version: '9.8.7-manifest',
  system: 'plan9 (mips)',
  logPath: '/answer/logs/camcraft.log'
};

describe('BugReportDialog', () => {
  beforeEach(() => {
    invoke.mockReset();
    revealItemInDir.mockReset();
    invoke.mockImplementation(async (command: string) => {
      if (command === 'bug_report_info') return ANSWER;
      throw new Error(`unexpected command ${command}`);
    });
    closeBugReport();
  });

  it('shows nothing while the store says it is closed', () => {
    render(BugReportDialog);

    expect(screen.queryByRole('dialog', { name: 'Report a bug' })).toBeNull();
  });

  it('composes the report from the version, system and log path the command answers', async () => {
    openBugReport();
    render(BugReportDialog);

    await waitFor(() => {
      const text = screen.getByTestId('bug-report-text').textContent ?? '';
      expect(text).toContain(`Camcraft ${ANSWER.version}`);
      expect(text).toContain(`System: ${ANSWER.system}`);
      expect(text).toContain(`Log: ${ANSWER.logPath}`);
    });
    expect(invoke).toHaveBeenCalledWith('bug_report_info');
    // The values this build actually carries are not written in the dialog.
    expect(screen.queryByText(/0\.1\.0/)).toBeNull();
    expect(screen.queryByText(/linux/)).toBeNull();
  });

  it('says no log has been written instead of printing a path', async () => {
    invoke.mockResolvedValue({ ...ANSWER, logPath: null });
    openBugReport();
    render(BugReportDialog);

    await waitFor(() => {
      expect(screen.getByTestId('bug-report-text').textContent).toContain(
        'Log: no log has been written yet.'
      );
    });
    expect(screen.queryByText(/\/answer\/logs/)).toBeNull();
    expect(
      screen.queryByRole('button', { name: 'Open log location' })
    ).toBeNull();
  });

  it('opens the log location with the opener when the log exists', async () => {
    const user = userEvent.setup();
    openBugReport();
    render(BugReportDialog);

    await user.click(
      await screen.findByRole('button', { name: 'Open log location' })
    );

    expect(revealItemInDir).toHaveBeenCalledWith(ANSWER.logPath);
  });

  it('shows the command refusal verbatim', async () => {
    invoke.mockRejectedValue({
      code: 'command_panicked',
      message: 'the command panicked: no data directory'
    });
    openBugReport();
    render(BugReportDialog);

    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain(
        'the command panicked: no data directory'
      );
    });
    expect(screen.queryByTestId('bug-report-text')).toBeNull();
  });

  it('closes on Escape', async () => {
    const user = userEvent.setup();
    openBugReport();
    render(BugReportDialog);

    await user.keyboard('{Escape}');

    expect(workbenchState.bugReportOpen).toBe(false);
  });
});
