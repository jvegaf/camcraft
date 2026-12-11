import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ribbonCommandRecipe } from '../../ds/primitives';
import RibbonCommand from './RibbonCommand.svelte';

// Atom contract (124 T1, S3 + S5): one command of the ribbon band. It draws a real button and its
// accessible name always comes from `aria-label`, so the collapsed `mini` strip can drop the visible
// label without losing its name, and a disabled command can carry its reason as text in the DOM
// without that text renaming the button. No store, no Tauri, no app state.
describe('RibbonCommand', () => {
  it('renders a real button named by its aria-label', () => {
    render(RibbonCommand, { icon: 'folder', label: 'New' });

    const button = screen.getByRole('button', { name: 'New' });
    expect(button.getAttribute('type')).toBe('button');
    expect(button.getAttribute('class')).toContain('ribbonCommand');
    expect(button.getAttribute('class')).toContain('ribbonCommand--size_big');
    expect(button.getAttribute('aria-label')).toBe('New');
    expect(button.hasAttribute('disabled')).toBe(false);
  });

  it('draws the 24px icon and the visible label in the big size', () => {
    render(RibbonCommand, { icon: 'folder', label: 'New' });

    const button = screen.getByRole('button', { name: 'New' });
    const svg = button.querySelector('svg');
    expect(svg).not.toBeNull();
    expect(svg?.getAttribute('class')).toContain('icon--size_lg');
    // The icon is decoration: the button already owns the name.
    expect(svg?.getAttribute('aria-hidden')).toBe('true');
    expect(button.textContent?.trim()).toBe('New');
  });

  // 137 T3 (S1 + S4) + T3b (S1 horizontal): the big command is at least 72px wide (never a fixed
  // width — a long label grows the box instead of spilling into its neighbour) and 62px high, with
  // two fixed rows — 26px glyph, 14px label — a 7px gap, and 8px horizontal padding so a wide label
  // never touches the box edge. The fixed row pair keeps the label from sharing pixels with the
  // glyph; the min-width keeps it from sharing pixels with the next command. The label is 12px with
  // a unitless line-height of 1 and is never truncated (no ellipsis, no overflow clip).
  it('declares the S4 big geometry: minW 72×62, 26px/14px rows, 7px gap, 8px padding, 12px label line-height 1, no truncation', () => {
    const recipe = ribbonCommandRecipe as unknown as {
      base: Record<string, unknown> & { '& span'?: Record<string, unknown> };
      variants: { size: Record<string, Record<string, string>> };
    };

    expect(recipe.variants.size.big).toEqual({
      minW: '72px',
      h: '62px',
      gridTemplateRows: '26px 14px',
      px: '8px'
    });
    expect(recipe.variants.size.big).not.toHaveProperty('w');
    expect(recipe.base.gap).toBe('7px');
    expect(recipe.base['& span']?.fontSize).toBe('12px');
    expect(recipe.base['& span']?.lineHeight).toBe('1');
    expect(recipe.base['& span']?.whiteSpace).toBe('nowrap');
    // The label grows the box; it is never clipped or ellipsised.
    expect(recipe.base['& span']).not.toHaveProperty('overflow');
    expect(recipe.base['& span']).not.toHaveProperty('textOverflow');
    expect(recipe.base).not.toHaveProperty('overflow');
    // Mini stays the 34px-strip icon-only command (S7): small glyph row, no label.
    expect(recipe.variants.size.mini).toEqual({
      w: '28px',
      h: '24px',
      gridTemplateRows: '14px'
    });
  });

  it('renders the collapsed mini size icon-only and keeps the accessible name', () => {
    render(RibbonCommand, { icon: 'save', label: 'Save', size: 'mini' });

    const button = screen.getByRole('button', { name: 'Save' });
    expect(button.getAttribute('class')).toContain('ribbonCommand--size_mini');
    expect(button.querySelector('svg')?.getAttribute('class')).toContain(
      'icon--size_sm'
    );
    // No visible label, no stray text: the name survives only through `aria-label`.
    expect(button.textContent?.trim()).toBe('');
  });

  it('calls onclick once per press', async () => {
    const user = userEvent.setup();
    const onclick = vi.fn();
    render(RibbonCommand, { icon: 'save', label: 'Save', onclick });

    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(onclick).toHaveBeenCalledTimes(1);
  });

  it('draws the cut primary tone and keeps it on a disabled command', async () => {
    const { rerender } = render(RibbonCommand, {
      icon: 'arrow-right',
      label: 'Generate plan',
      tone: 'cut'
    });

    const button = screen.getByRole('button', { name: 'Generate plan' });
    expect(button.getAttribute('class')).toContain('ribbonCommand--tone_cut');
    expect(button.getAttribute('class')).not.toContain(
      'ribbonCommand--tone_default'
    );

    await rerender({
      icon: 'arrow-right',
      label: 'Generate plan',
      tone: 'cut',
      disabled: true,
      reason:
        '— not available yet: the backend does not expose plan generation.'
    });

    const disabled = screen.getByRole('button', { name: 'Generate plan' });
    expect(disabled.getAttribute('class')).toContain('ribbonCommand--tone_cut');
    expect(disabled.hasAttribute('disabled')).toBe(true);
  });

  it('states the reason to the pointer through the native title, keeping the hidden text', () => {
    render(RibbonCommand, {
      icon: 'layers',
      label: 'Layers',
      disabled: true,
      reason: '— not available yet: the layer tree is not wired.'
    });

    const button = screen.getByRole('button', { name: 'Layers' });
    const hidden = screen.getByText(
      '— not available yet: the layer tree is not wired.'
    );
    expect(button.contains(hidden)).toBe(true);
    expect(button.getAttribute('title')).toBe(
      '— not available yet: the layer tree is not wired.'
    );
  });

  it('draws no title when a command is enabled or carries no reason', () => {
    render(RibbonCommand, { icon: 'folder', label: 'New' });

    expect(
      screen.getByRole('button', { name: 'New' }).getAttribute('title')
    ).toBeNull();
  });

  it('renders a disabled command with its reason as text in the DOM', async () => {
    const user = userEvent.setup();
    const onclick = vi.fn();
    render(RibbonCommand, {
      icon: 'layers',
      label: 'Layers',
      disabled: true,
      reason: '— not available yet: the layer tree is not wired.',
      onclick
    });

    const button = screen.getByRole('button', { name: 'Layers' });
    expect(button.hasAttribute('disabled')).toBe(true);

    // The reason is text in the DOM for a screen reader and the same text is the native `title`,
    // so an operator looking at a dead button is told why it is dead. Two channels, one wording:
    // the hidden span does not rename the command, because `aria-label` stays the accessible name.
    const reason = screen.getByText(/not available yet/);
    expect(reason.textContent).toBe(
      '— not available yet: the layer tree is not wired.'
    );
    expect(button.contains(reason)).toBe(true);
    expect(button.getAttribute('title')).toBe(
      '— not available yet: the layer tree is not wired.'
    );
    expect(button.getAttribute('aria-label')).toBe('Layers');

    // A disabled command keeps native disabled semantics: no focus, no press.
    button.focus();
    expect(document.activeElement).not.toBe(button);
    await user.click(button);
    expect(onclick).not.toHaveBeenCalled();
  });
});
