import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import RibbonTabs from './RibbonTabs.svelte';

const tabs = [
  { id: 'home', label: 'Home' },
  { id: 'board', label: 'Board' }
];

// Molecule contract (124 T2, S3): the ribbon tab strip. It composes `RibbonTab`s, receives the active
// id and reports the press; it owns no selection state and makes no host calls.
describe('RibbonTabs', () => {
  it('renders a labelled tablist with one tab per item', () => {
    render(RibbonTabs, { tabs, active: 'home' });

    const tablist = screen.getByRole('tablist');
    expect(tablist.getAttribute('aria-label')).toBe('Command tabs');
    expect(
      screen.getAllByRole('tab').map(tab => tab.textContent?.trim())
    ).toEqual(['Home', 'Board']);
  });

  it('marks the active tab as selected and the others as idle', () => {
    render(RibbonTabs, { tabs, active: 'board' });

    expect(
      screen.getByRole('tab', { name: 'Home' }).getAttribute('aria-selected')
    ).toBe('false');
    expect(
      screen.getByRole('tab', { name: 'Board' }).getAttribute('aria-selected')
    ).toBe('true');
  });

  it('reports the clicked id through onselect', async () => {
    const user = userEvent.setup();
    const onselect = vi.fn();
    render(RibbonTabs, { tabs, active: 'home', onselect });

    await user.click(screen.getByRole('tab', { name: 'Board' }));

    expect(onselect).toHaveBeenCalledTimes(1);
    expect(onselect).toHaveBeenCalledWith('board');
  });

  it('owns no selection state: the active tab does not move on its own', async () => {
    const user = userEvent.setup();
    render(RibbonTabs, { tabs, active: 'home' });

    await user.click(screen.getByRole('tab', { name: 'Board' }));

    expect(
      screen.getByRole('tab', { name: 'Home' }).getAttribute('aria-selected')
    ).toBe('true');
    expect(
      screen.getByRole('tab', { name: 'Board' }).getAttribute('aria-selected')
    ).toBe('false');
  });
});
