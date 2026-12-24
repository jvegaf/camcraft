import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  clearConsole,
  closeConsole,
  openConsole,
  setDocument,
  setStatus,
  workbenchState
} from '../workbench/workbench.svelte';
import ConsoleDialog from './ConsoleDialog.svelte';
import StatusBar from './StatusBar.svelte';

// 154 T7 (S7, gap B6): the command console. It is FlatCAM's TCL Shell equivalent: the operator
// types cam-cli script lines over the open document, sees every line it ran and the report or
// refusal that line produced, and clears the session log on demand.
const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

const documentStatus = {
  schema: 'camcraft.document',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/controller-board.cmc',
  layerCount: 2,
  toolpathCount: 0,
  boardWidthMm: 100,
  boardHeightMm: 50,
  boardThicknessMm: 1.6
};

const camContext = {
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
  ]
};

function bridge(overrides: Record<string, unknown> = {}) {
  invokeMock.mockImplementation((command: string) => {
    switch (command) {
      case 'document_status':
        return Promise.resolve(documentStatus);
      case 'cam_context':
        return Promise.resolve(camContext);
      case 'script_run_inline':
        return Promise.resolve({
          schema: 'cam-script-run@1',
          report: 'valid: document is valid',
          notices: ''
        });
      default:
        return Promise.reject(new Error(`no bridge for ${command}`));
    }
  });
  for (const [command, answer] of Object.entries(overrides)) {
    // Capture the current implementation before replacing it: reading it inside the replacement
    // would recurse into the override itself for every other command.
    const previous = invokeMock.getMockImplementation();
    invokeMock.mockImplementation((cmd: string) =>
      cmd === command
        ? typeof answer === 'function'
          ? (answer as () => unknown)()
          : Promise.resolve(answer)
        : previous?.(cmd)
    );
  }
}

describe('ConsoleDialog', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    bridge();
    setDocument(documentStatus);
    setStatus('Ready', 'ok');
    clearConsole();
    openConsole();
  });

  afterEach(() => {
    closeConsole();
    clearConsole();
  });

  it('opens and closes on the store flag and on Escape', async () => {
    const user = userEvent.setup();
    render(ConsoleDialog);

    expect(screen.getByRole('dialog', { name: 'Console' })).toBeTruthy();

    await user.keyboard('{Escape}');
    expect(workbenchState.consoleOpen).toBe(false);
    expect(screen.queryByRole('dialog', { name: 'Console' })).toBeNull();

    openConsole();
    await tick();
    expect(screen.getByRole('dialog', { name: 'Console' })).toBeTruthy();
  });

  it('shows a help state naming the cam-cli script commands when the log is empty', () => {
    render(ConsoleDialog);

    const help = screen.getByTestId('console-help');
    for (const word of [
      'open',
      'import',
      'isolate',
      'ncc',
      'drill',
      'cutout',
      'export',
      'validate',
      'save'
    ]) {
      expect(help.textContent, word).toContain(word);
    }
    expect(screen.getByTestId('console-log').textContent).not.toContain(
      'valid:'
    );
  });

  it('runs typed lines through script_run_inline with { request: { text } } on Run', async () => {
    const user = userEvent.setup();
    render(ConsoleDialog);
    render(StatusBar);

    const textarea = within(
      screen.getByRole('dialog', { name: 'Console' })
    ).getByRole('textbox', { name: 'Script text' });
    await user.type(textarea, 'validate');
    await user.click(screen.getByRole('button', { name: 'Run' }));

    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'script_run_inline')
      ).toEqual([['script_run_inline', { request: { text: 'validate' } }]])
    );
    const entries = screen.getAllByTestId('console-entry');
    expect(entries).toHaveLength(1);
    expect(entries[0].textContent).toContain('validate');
    expect(entries[0].textContent).toContain('valid: document is valid');
    expect(workbenchState.consoleEntries).toEqual([
      { text: 'validate', ok: true, output: 'valid: document is valid' }
    ]);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /valid: document is valid/
      )
    ).toBeTruthy();
  });

  it('runs typed lines on Ctrl+Enter and keeps the log across runs', async () => {
    const user = userEvent.setup();
    render(ConsoleDialog);

    const textarea = screen.getByRole('textbox', { name: 'Script text' });
    await user.type(textarea, 'validate');
    await user.keyboard('{Control>}{Enter}{/Control}');

    await waitFor(() => expect(workbenchState.consoleEntries).toHaveLength(1));
    await user.type(textarea, 'cutlist');
    await user.keyboard('{Control>}{Enter}{/Control}');

    await waitFor(() => expect(workbenchState.consoleEntries).toHaveLength(2));
    expect(
      invokeMock.mock.calls
        .filter(([cmd]) => cmd === 'script_run_inline')
        .map(([, args]) => args)
    ).toEqual([
      { request: { text: 'validate' } },
      { request: { text: 'cutlist' } }
    ]);
    expect(screen.getAllByTestId('console-entry')).toHaveLength(2);
  });

  it('shows the refusal with its line diagnostic in the log and on the status bar', async () => {
    const user = userEvent.setup();
    bridge({
      script_run_inline: () =>
        Promise.reject({
          code: 'script_refused',
          message: 'line 1:1: unknown command "validte"'
        })
    });
    render(ConsoleDialog);
    render(StatusBar);

    await user.type(
      screen.getByRole('textbox', { name: 'Script text' }),
      'validte'
    );
    await user.click(screen.getByRole('button', { name: 'Run' }));

    const entry = await screen.findByTestId('console-entry');
    expect(entry.textContent).toContain('validte');
    expect(entry.textContent).toContain('script_refused');
    expect(entry.textContent).toContain('line 1:1: unknown command "validte"');
    expect(workbenchState.consoleEntries).toEqual([
      {
        text: 'validte',
        ok: false,
        output: 'script_refused: line 1:1: unknown command "validte"'
      }
    ]);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(/line 1:1/)
    ).toBeTruthy();
    // The typed text stays so the operator can fix the line and rerun it.
    expect(
      (
        screen.getByRole('textbox', {
          name: 'Script text'
        }) as HTMLTextAreaElement
      ).value
    ).toBe('validte');
  });

  it('keeps the success entry and clears the text when the document refresh fails', async () => {
    const user = userEvent.setup();
    bridge({
      document_status: () =>
        Promise.reject(new Error('document refresh offline'))
    });
    render(ConsoleDialog);
    render(StatusBar);

    const textarea = screen.getByRole('textbox', { name: 'Script text' });
    await user.type(textarea, 'import board.dxf');
    await user.click(screen.getByRole('button', { name: 'Run' }));

    const entries = await screen.findAllByTestId('console-entry');
    expect(entries).toHaveLength(1);
    expect(entries[0].textContent).toContain('import board.dxf');
    expect(entries[0].textContent).toContain('valid: document is valid');
    expect(entries[0].querySelector('[data-ok]')?.getAttribute('data-ok')).toBe(
      'true'
    );
    expect(workbenchState.consoleEntries).toEqual([
      { text: 'import board.dxf', ok: true, output: 'valid: document is valid' }
    ]);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /script ran, but refreshing the view failed: .*document refresh offline/i
      )
    ).toBeTruthy();
    expect((textarea as HTMLTextAreaElement).value).toBe('');
    expect(
      invokeMock.mock.calls.filter(([cmd]) => cmd === 'script_run_inline')
    ).toHaveLength(1);
  });

  it('keeps the success entry and clears the text when cam_context refresh fails', async () => {
    const user = userEvent.setup();
    bridge({
      cam_context: () => Promise.reject(new Error('cam_context offline'))
    });
    render(ConsoleDialog);
    render(StatusBar);

    const textarea = screen.getByRole('textbox', { name: 'Script text' });
    await user.type(textarea, 'ncc');
    await user.click(screen.getByRole('button', { name: 'Run' }));

    const entries = await screen.findAllByTestId('console-entry');
    expect(entries).toHaveLength(1);
    expect(workbenchState.consoleEntries).toEqual([
      { text: 'ncc', ok: true, output: 'valid: document is valid' }
    ]);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /script ran, but refreshing the view failed: .*desktop app/i
      )
    ).toBeTruthy();
    expect((textarea as HTMLTextAreaElement).value).toBe('');
    expect(
      invokeMock.mock.calls.filter(([cmd]) => cmd === 'script_run_inline')
    ).toHaveLength(1);
  });

  it('shows the script report after a prior refusal when the refreshes are healthy', async () => {
    const user = userEvent.setup();
    let calls = 0;
    bridge({
      script_run_inline: () => {
        calls += 1;
        if (calls === 1) {
          return Promise.reject({
            code: 'script_refused',
            message: 'line 1:1: unknown command "validte"'
          });
        }
        return Promise.resolve({
          schema: 'cam-script-run@1',
          report: 'valid: document is valid',
          notices: ''
        });
      },
      // A refresh that succeeds without publishing a document leaves the status line untouched,
      // so the refusal's error status from the first run is still there before this run starts.
      document_status: () =>
        calls === 1 ? Promise.resolve(documentStatus) : Promise.resolve(null)
    });
    render(ConsoleDialog);
    render(StatusBar);

    const textarea = screen.getByRole('textbox', { name: 'Script text' });
    await user.type(textarea, 'validte');
    await user.click(screen.getByRole('button', { name: 'Run' }));

    await waitFor(() =>
      expect(workbenchState.statusMessage).toBe(
        'Error: script_refused: line 1:1: unknown command "validte"'
      )
    );
    expect(workbenchState.statusKind).toBe('error');

    await user.clear(textarea);
    await user.type(textarea, 'validate');
    await user.click(screen.getByRole('button', { name: 'Run' }));

    await waitFor(() =>
      expect(workbenchState.consoleEntries).toEqual([
        {
          text: 'validte',
          ok: false,
          output: 'script_refused: line 1:1: unknown command "validte"'
        },
        {
          text: 'validate',
          ok: true,
          output: 'valid: document is valid'
        }
      ])
    );
    await waitFor(() =>
      expect(workbenchState.statusMessage).toBe('valid: document is valid')
    );
    expect(workbenchState.statusKind).toBe('ok');
    const bar = within(screen.getByLabelText('Status bar'));
    expect(bar.getByText('valid: document is valid')).toBeTruthy();
    expect(bar.queryByText(/refreshing the view failed/i)).toBeNull();
  });

  it('still reports a real refresh failure after a prior refusal', async () => {
    const user = userEvent.setup();
    let calls = 0;
    bridge({
      script_run_inline: () => {
        calls += 1;
        if (calls === 1) {
          return Promise.reject({
            code: 'script_refused',
            message: 'line 1:1: unknown command "validte"'
          });
        }
        return Promise.resolve({
          schema: 'cam-script-run@1',
          report: 'import: board imported',
          notices: ''
        });
      },
      document_status: () =>
        calls === 1
          ? Promise.resolve(documentStatus)
          : Promise.reject(new Error('document refresh offline'))
    });
    render(ConsoleDialog);
    render(StatusBar);

    const textarea = screen.getByRole('textbox', { name: 'Script text' });
    await user.type(textarea, 'validte');
    await user.click(screen.getByRole('button', { name: 'Run' }));
    await waitFor(() => expect(workbenchState.statusKind).toBe('error'));

    await user.clear(textarea);
    await user.type(textarea, 'import board.dxf');
    await user.click(screen.getByRole('button', { name: 'Run' }));

    await waitFor(() =>
      expect(workbenchState.statusMessage).toBe(
        'Script ran, but refreshing the view failed: document refresh offline'
      )
    );
    expect(workbenchState.statusKind).toBe('error');
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /script ran, but refreshing the view failed: .*document refresh offline/i
      )
    ).toBeTruthy();
  });

  it('empties the log with Clear log', async () => {
    const user = userEvent.setup();
    render(ConsoleDialog);

    await user.type(
      screen.getByRole('textbox', { name: 'Script text' }),
      'validate'
    );
    await user.click(screen.getByRole('button', { name: 'Run' }));
    await waitFor(() => expect(workbenchState.consoleEntries).toHaveLength(1));

    await user.click(screen.getByRole('button', { name: 'Clear log' }));
    expect(workbenchState.consoleEntries).toEqual([]);
    expect(screen.queryByTestId('console-entry')).toBeNull();
    expect(screen.getByTestId('console-help')).toBeTruthy();
  });

  it('disables running with a clear reason when no document is open', () => {
    setDocument(null);
    render(ConsoleDialog);

    expect(
      (
        screen.getByRole('textbox', {
          name: 'Script text'
        }) as HTMLTextAreaElement
      ).disabled
    ).toBe(true);
    expect(
      (screen.getByRole('button', { name: 'Run' }) as HTMLButtonElement)
        .disabled
    ).toBe(true);
    expect(screen.getByTestId('console-no-document').textContent).toMatch(
      /no document is open/i
    );
  });
});
