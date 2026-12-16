import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { closeProgram, openProgram } from '../workbench/workbench.svelte';
import ProgramWindow from './ProgramWindow.svelte';

// O20, S15 (G-JOB-17): the code editor window. The bridge is mocked at `@tauri-apps/api/core` —
// the module the window imports — so the assertions are about the rendered DOM and the command
// that reaches the bridge. The one property the criterion fixes is that the text shown is the
// command's own answer, character for character: whatever `cam_program` returns is what the
// editor renders, with no second rendering in between.

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const programText = {
  schema: 'cam-program@2',
  text: 'G21 G90 G94 G17\nG0 X10.000 Y10.000 Z5.000\nG1 X30.000 Y10.000 Z-0.100 F100.0\nM30\n',
  lines: 4,
  blocks: 7,
  totalTimeS: 12.5,
  travelMm: 40.0,
  cutMm: 20.0
};

describe('ProgramWindow', () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation(async (command: string) => {
      if (command === 'get_settings') {
        return { theme: 'dark', postProcessorPath: '/posts/grbl.pp' };
      }
      if (command === 'cam_program') {
        return programText;
      }
      throw new Error(`unexpected command ${command}`);
    });
    closeProgram();
  });

  it('shows the text the cam_program command answers with, character for character', async () => {
    openProgram();
    render(ProgramWindow);

    await waitFor(() => {
      expect(screen.getByTestId('program-text')).toBeTruthy();
    });

    // The exact text equality, not a substring: the editor renders the command's answer whole.
    expect(screen.getByTestId('program-text').textContent).toBe(
      programText.text
    );

    closeProgram();
  });

  it('reads the program through the real cam_program command with the stored post path', async () => {
    openProgram();
    render(ProgramWindow);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('cam_program', {
        request: { postPath: '/posts/grbl.mp'.replace('mp', 'pp') }
      });
    });

    closeProgram();
  });

  it('re-reads the command on refresh and replaces the shown text', async () => {
    openProgram();
    render(ProgramWindow);

    await waitFor(() => {
      expect(screen.getByTestId('program-text')).toBeTruthy();
    });

    const updated = {
      ...programText,
      text: 'G21 G90 G94 G17\nM30\n'
    };
    invoke.mockImplementation(async (command: string) => {
      if (command === 'get_settings') {
        return { theme: 'dark', postProcessorPath: null };
      }
      if (command === 'cam_program') {
        return updated;
      }
      throw new Error(`unexpected command ${command}`);
    });

    const user = userEvent.setup();
    await user.click(screen.getByRole('button', { name: 'Refresh program' }));

    await waitFor(() => {
      expect(screen.getByTestId('program-text').textContent).toBe(updated.text);
    });

    closeProgram();
  });

  it('states the command refusal instead of inventing a program', async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === 'get_settings') {
        return { theme: 'dark' };
      }
      if (command === 'cam_program') {
        throw new Error('no_toolpaths: the document holds no toolpath');
      }
      throw new Error(`unexpected command ${command}`);
    });
    openProgram();
    render(ProgramWindow);

    await waitFor(() => {
      expect(screen.getByText(/no_toolpaths/)).toBeTruthy();
    });
    expect(screen.queryByTestId('program-text')).toBeFalsy();

    closeProgram();
  });
});

// R3-003 + R4-002: reopening must re-invoke `cam_program` and replace the text, not replay what
// the previous session of the window left on screen.
it('re-invokes the command and replaces the text after close and reopen', async () => {
  const serve = (text: string) =>
    invoke.mockImplementation(async (command: string) => {
      if (command === 'get_settings') return { theme: 'dark' };
      if (command === 'cam_program') return { ...programText, text };
      throw new Error(`unexpected command ${command}`);
    });
  serve(programText.text);

  openProgram();
  render(ProgramWindow);
  await waitFor(() => {
    expect(screen.getByTestId('program-text').textContent).toBe(
      programText.text
    );
  });
  closeProgram();

  serve('G21 G90\nM30\n');
  openProgram();
  await waitFor(() => {
    expect(screen.getByTestId('program-text').textContent).toBe(
      'G21 G90\nM30\n'
    );
  });
  expect(
    invoke.mock.calls.filter(([command]) => command === 'cam_program').length
  ).toBe(2);
  closeProgram();
});
