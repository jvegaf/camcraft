import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import StartScreen from './StartScreen.svelte';

// The start screen has one action per file verb (127): `New PCB project` creates the project in one
// press. The stock form from the old campilot shell is gone — a board arrives by opening its
// sources, not by typing its measurements — so the component must call its handler directly and
// render no form.
describe('start screen new project action', () => {
  it('creates the project with one press and renders no stock form', async () => {
    const onCreate = vi.fn();
    const user = userEvent.setup();
    render(StartScreen, { onCreate });

    expect(screen.queryByLabelText('Width (mm)')).toBeNull();
    expect(screen.queryByLabelText('Height (mm)')).toBeNull();
    expect(screen.queryByLabelText('Thickness (mm)')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Create' })).toBeNull();

    await user.click(screen.getByRole('button', { name: /New PCB project/ }));

    expect(onCreate).toHaveBeenCalledTimes(1);
  });

  it('describes the project it creates without promising a form', () => {
    render(StartScreen, {});

    expect(
      screen.getByText('Start empty, then open the board sources')
    ).toBeTruthy();
  });

  it('does not claim Open project accepts board sources', () => {
    render(StartScreen, {});

    expect(screen.queryByText('.cam or board sources')).toBeNull();
    // `Open project` opens the `.cmc` document; sources have their own action.
    expect(screen.getByText('Camcraft project (.cmc)')).toBeTruthy();
  });

  it('opens board sources from its own start screen action', async () => {
    const onOpenBoardSources = vi.fn();
    const user = userEvent.setup();
    render(StartScreen, { onOpenBoardSources });

    await user.click(
      screen.getByRole('button', { name: /Open board sources/ })
    );

    expect(onOpenBoardSources).toHaveBeenCalledTimes(1);
  });
});
