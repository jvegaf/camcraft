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

// 148 T2 (S4 · G-EXP-05): the catalog the `list_posts` command answers, as the selector lists it:
// the crate's embedded dialects first, then the data dir's `.pp` files, the broken one named by
// its file so the choice-time refusal can name it too.
const postCatalog = {
  schema: 'cam-post-catalog@1',
  posts: [
    { name: 'GRBL (mm) (*.nc)', path: 'builtin:grbl', builtin: true },
    { name: 'Marlin (mm) (*.gcode)', path: 'builtin:marlin', builtin: true },
    {
      name: 'Repetier (mm) (*.gcode)',
      path: 'builtin:repetier',
      builtin: true
    },
    {
      name: 'GRBL (mm) (*.nc)',
      path: '/tmp/posts/my-post.pp',
      builtin: false
    },
    { name: 'broken.pp', path: '/tmp/posts/broken.pp', builtin: false }
  ]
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
      if (command === 'list_posts') {
        return postCatalog;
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

  // 148 T2 (S4 · G-EXP-05): the post selector lists the `list_posts` catalog — the embedded
  // dialects and the data dir's `.pp` files, without a path being typed anywhere — and the current
  // post the settings remember is preselected. The current post here is one the catalog lists (a
  // data-dir file the flow stored before); a current post outside the catalog preselects nothing,
  // which is the honest blank until the operator chooses.
  it('lists the catalog entries in the selector with the current post preselected', async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === 'get_settings') {
        return { theme: 'dark', postProcessorPath: '/tmp/posts/my-post.pp' };
      }
      if (command === 'cam_program') {
        return programText;
      }
      if (command === 'list_posts') {
        return postCatalog;
      }
      throw new Error(`unexpected command ${command}`);
    });
    openProgram();
    render(ProgramWindow);

    const select = (await waitFor(() => {
      const element = screen.getByLabelText('Post-processor');
      expect(element).toBeTruthy();
      return element as HTMLSelectElement;
    })) as HTMLSelectElement;
    const values = [...select.options].map(option => option.value);
    expect(values).toEqual([
      'builtin:grbl',
      'builtin:marlin',
      'builtin:repetier',
      '/tmp/posts/my-post.pp',
      '/tmp/posts/broken.pp'
    ]);
    // The names are the dialects' own POST_NAME, the broken file named by its file.
    expect([...select.options].map(option => option.textContent)).toEqual([
      'GRBL (mm) (*.nc)',
      'Marlin (mm) (*.gcode)',
      'Repetier (mm) (*.gcode)',
      'GRBL (mm) (*.nc)',
      'broken.pp'
    ]);
    await waitFor(() => expect(select.value).toBe('/tmp/posts/my-post.pp'));

    closeProgram();
  });

  it('choosing a post validates it with select_post and re-reads the program with it', async () => {
    let currentPost: string | null = '/tmp/posts/my-post.pp';
    invoke.mockImplementation(
      async (
        command: string,
        args?: { request?: { path?: string; postPath?: string } }
      ) => {
        if (command === 'get_settings') {
          return { theme: 'dark', postProcessorPath: currentPost };
        }
        if (command === 'cam_program') {
          return programText;
        }
        if (command === 'list_posts') {
          return postCatalog;
        }
        if (command === 'select_post') {
          currentPost = args?.request?.path ?? null;
          return { theme: 'dark', postProcessorPath: currentPost };
        }
        throw new Error(`unexpected command ${command}`);
      }
    );
    openProgram();
    render(ProgramWindow);

    const user = userEvent.setup();
    const select = (await waitFor(() => {
      const element = screen.getByLabelText('Post-processor');
      expect(element).toBeTruthy();
      return element as HTMLSelectElement;
    })) as HTMLSelectElement;
    await waitFor(() => expect(select.value).toBe('/tmp/posts/my-post.pp'));

    await user.selectOptions(select, 'builtin:marlin');

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('select_post', {
        request: { path: 'builtin:marlin' }
      })
    );
    // The program was re-read through the chosen post, so what the editor shows is the dialect
    // the selector just validated.
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_program', {
        request: { postPath: 'builtin:marlin' }
      })
    );

    closeProgram();
  });

  it('refuses an invalid .pp naming the file and keeps the selection and the current post', async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === 'get_settings') {
        return { theme: 'dark', postProcessorPath: '/tmp/posts/my-post.pp' };
      }
      if (command === 'cam_program') {
        return programText;
      }
      if (command === 'list_posts') {
        return postCatalog;
      }
      if (command === 'select_post') {
        return Promise.reject({
          code: 'post_invalid',
          message:
            '/tmp/posts/broken.pp: line 1:1: output line "this is not a post" appears before any begin block'
        });
      }
      throw new Error(`unexpected command ${command}`);
    });
    openProgram();
    render(ProgramWindow);

    const user = userEvent.setup();
    const select = (await waitFor(() => {
      const element = screen.getByLabelText('Post-processor');
      expect(element).toBeTruthy();
      return element as HTMLSelectElement;
    })) as HTMLSelectElement;
    await waitFor(() => expect(select.value).toBe('/tmp/posts/my-post.pp'));
    const programReads = invoke.mock.calls.filter(
      ([command]) => command === 'cam_program'
    ).length;

    await user.selectOptions(select, '/tmp/posts/broken.pp');

    // The refusal names the file, exactly as the command answered with it — on its own alert
    // line, not lost among the catalog options.
    await waitFor(() => expect(screen.getByRole('alert')).toBeTruthy());
    const refusalLine = screen.getByRole('alert').textContent ?? '';
    expect(refusalLine).toContain('post_invalid');
    expect(refusalLine).toContain('broken.pp');
    expect(refusalLine).toContain('appears before any begin block');
    // The selection reverted to the current post, which the refusal left in place.
    await waitFor(() => expect(select.value).toBe('/tmp/posts/my-post.pp'));
    // And nothing was re-read: nothing was validated, so nothing changed.
    expect(
      invoke.mock.calls.filter(([command]) => command === 'cam_program').length
    ).toBe(programReads);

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
