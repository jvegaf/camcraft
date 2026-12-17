import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { closeSimulation, openSimulation } from '../workbench/workbench.svelte';
import SimulationWindow from './SimulationWindow.svelte';

// S2 · G-DOC-11: the 3D preview window. The bridge is mocked at `@tauri-apps/api/core`, so the
// assertions are about the DOM and the command that reaches it: the mesh shown is the
// `cam_simulation` answer, and a refusal is the command's own sentence, never an invented mesh.

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const mesh = {
  schema: 'cam-simulation@1',
  triangleCount: 1,
  streamTimeS: 2.5,
  moves: 4,
  crashes: 0,
  vertices: [
    { x: 10, y: 10, depth: 20 },
    { x: 30, y: 10, depth: 20 },
    { x: 30, y: 20, depth: 20 }
  ],
  triangles: [[0, 1, 2]]
};

describe('SimulationWindow', () => {
  beforeEach(() => {
    invoke.mockReset();
    closeSimulation();
  });

  it('paints the mesh the cam_simulation command answers with', async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === 'cam_simulation') return mesh;
      throw new Error(`unexpected command ${command}`);
    });
    openSimulation();
    render(SimulationWindow);

    await waitFor(() => {
      expect(screen.getByText(/1 triangles/)).toBeTruthy();
    });
    expect(invoke).toHaveBeenCalledWith('cam_simulation');
    expect(screen.getByText(/4 moves · 0 crashes · 2.5 s/)).toBeTruthy();
    const surface = screen.getByRole('img', { name: 'Projected surface' });
    expect(surface.querySelectorAll('polygon').length).toBe(1);
    expect(surface.querySelector('polygon')?.getAttribute('points')).toBe(
      '10,10 30,10 30,20'
    );

    closeSimulation();
  });

  it('shows the command refusal instead of a mesh', async () => {
    invoke.mockRejectedValue({
      code: 'no_document',
      message: 'no document is open, so there is no surface to simulate'
    });
    openSimulation();
    render(SimulationWindow);

    await waitFor(() => {
      expect(
        screen.getByText(
          'no_document: no document is open, so there is no surface to simulate'
        )
      ).toBeTruthy();
    });
    expect(screen.queryByRole('img', { name: 'Projected surface' })).toBeNull();

    closeSimulation();
  });

  it('keeps the newest answer when an older read resolves late', async () => {
    const user = userEvent.setup();
    const pending: Array<(value: typeof mesh) => void> = [];
    invoke.mockImplementation((command: string) =>
      command === 'cam_simulation'
        ? new Promise(resolve => {
            pending.push(resolve);
          })
        : Promise.reject(new Error(`unexpected command ${command}`))
    );
    openSimulation();
    render(SimulationWindow);
    await waitFor(() => expect(pending.length).toBe(1));

    // Refresh before the first answer lands: the second read supersedes it.
    await user.click(
      screen.getByRole('button', { name: 'Refresh simulation' })
    );
    await waitFor(() => expect(pending.length).toBe(2));

    const newer = { ...mesh, triangleCount: 2, streamTimeS: 9.9 };
    pending[1](newer);
    await waitFor(() => expect(screen.getByText(/2 triangles/)).toBeTruthy());

    // The slower, superseded answer arrives last and must not replace the newer one.
    pending[0](mesh);
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(screen.getByText(/2 triangles/)).toBeTruthy();
    expect(screen.queryByText(/1 triangles/)).toBeNull();

    closeSimulation();
  });
});
