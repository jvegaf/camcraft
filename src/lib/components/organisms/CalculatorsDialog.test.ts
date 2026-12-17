import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  closeCalculators,
  openCalculators,
  workbenchState
} from '../workbench/workbench.svelte';
import CalculatorsDialog from './CalculatorsDialog.svelte';

// 149 T1 (S1 · G-UI-22): the V-bit depth calculator. The bridge is mocked at the module the dialog
// imports, so the assertions are about what the operator sees and which command reaches it: the
// depth shown is the command's answer, never a formula the dialog runs itself.
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));

describe('CalculatorsDialog', () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation(async (command: string) => {
      if (command === 'vbit_isolation_depth') return 1.4928;
      throw new Error(`unexpected command ${command}`);
    });
    closeCalculators();
  });

  it('shows nothing while the store says it is closed', () => {
    render(CalculatorsDialog);

    expect(screen.queryByRole('dialog', { name: 'Calculators' })).toBeNull();
  });

  it('renders the depth the command answers for the entered numbers', async () => {
    const user = userEvent.setup();
    openCalculators();
    render(CalculatorsDialog);

    await user.type(screen.getByLabelText('Cut width (mm)'), '1');
    await user.type(screen.getByLabelText('Included angle (deg)'), '30');
    await user.type(screen.getByLabelText('Tip diameter (mm)'), '0.2');
    await user.click(screen.getByRole('button', { name: 'Calculate' }));

    await waitFor(() => {
      expect(screen.getByTestId('vbit-depth').textContent).toContain('1.4928');
    });
    expect(invoke).toHaveBeenCalledWith('vbit_isolation_depth', {
      targetDiameterMm: 1,
      includedAngleDeg: 30,
      tipDiameterMm: 0.2
    });
  });

  it('shows the command refusal verbatim', async () => {
    const user = userEvent.setup();
    invoke.mockRejectedValue({
      code: 'vbit_depth_refused',
      message:
        'edit refused: a V-bit cannot cut an isolation width smaller than its tip diameter'
    });
    openCalculators();
    render(CalculatorsDialog);

    await user.type(screen.getByLabelText('Cut width (mm)'), '0.1');
    await user.type(screen.getByLabelText('Included angle (deg)'), '30');
    await user.type(screen.getByLabelText('Tip diameter (mm)'), '0.2');
    await user.click(screen.getByRole('button', { name: 'Calculate' }));

    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain(
        'edit refused: a V-bit cannot cut an isolation width smaller than its tip diameter'
      );
    });
    expect(screen.queryByTestId('vbit-depth')).toBeNull();
  });

  it('refuses an empty field instead of defaulting it to zero', async () => {
    const user = userEvent.setup();
    openCalculators();
    render(CalculatorsDialog);

    await user.type(screen.getByLabelText('Included angle (deg)'), '30');
    await user.click(screen.getByRole('button', { name: 'Calculate' }));

    expect(screen.getByRole('alert').textContent).toContain(
      'Enter a number in every field.'
    );
    expect(invoke).not.toHaveBeenCalled();
  });

  it('forgets an answer once its numbers change', async () => {
    const user = userEvent.setup();
    openCalculators();
    render(CalculatorsDialog);

    const width = screen.getByLabelText('Cut width (mm)');
    await user.type(width, '1');
    await user.type(screen.getByLabelText('Included angle (deg)'), '30');
    await user.type(screen.getByLabelText('Tip diameter (mm)'), '0.2');
    await user.click(screen.getByRole('button', { name: 'Calculate' }));
    await waitFor(() => {
      expect(screen.getByTestId('vbit-depth')).toBeTruthy();
    });

    await user.type(width, '0');

    expect(screen.queryByTestId('vbit-depth')).toBeNull();
  });

  it('closes on Escape', async () => {
    const user = userEvent.setup();
    openCalculators();
    render(CalculatorsDialog);

    await user.keyboard('{Escape}');

    expect(workbenchState.calculatorsOpen).toBe(false);
  });
});
