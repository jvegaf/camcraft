import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import RibbonTab from './RibbonTab.svelte';

// Atom contract (124 T1, S3): one tab of the ribbon strip. It draws the tab and reports the press;
// it never decides which tab is selected. The active indicator is CSS — the `selected` variant class
// — not a second prop.
describe('RibbonTab', () => {
  it('renders a tab button with its label', () => {
    render(RibbonTab, { label: 'Home' });

    const tab = screen.getByRole('tab', { name: 'Home' });
    expect(tab.getAttribute('type')).toBe('button');
    expect(tab.getAttribute('class')).toContain('ribbonTab');
    expect(tab.textContent?.trim()).toBe('Home');
    expect(tab.getAttribute('aria-selected')).toBe('false');
  });

  it('marks the selected tab through aria-selected and the CSS indicator variant', () => {
    render(RibbonTab, { label: 'Home', selected: true });

    const tab = screen.getByRole('tab', { name: 'Home' });
    expect(tab.getAttribute('aria-selected')).toBe('true');
    // The 2px bottom indicator is a variant of the same recipe: one selected state, no extra prop.
    expect(tab.getAttribute('class')).toContain('ribbonTab--selected_true');
  });

  it('reports the press through onclick', async () => {
    const user = userEvent.setup();
    const onclick = vi.fn();
    render(RibbonTab, { label: 'Board', onclick });

    await user.click(screen.getByRole('tab', { name: 'Board' }));

    expect(onclick).toHaveBeenCalledTimes(1);
  });

  it('takes keyboard focus, so the focus-visible ring is reachable', () => {
    render(RibbonTab, { label: 'Home' });

    const tab = screen.getByRole('tab', { name: 'Home' });
    tab.focus();
    expect(document.activeElement).toBe(tab);
  });
});
