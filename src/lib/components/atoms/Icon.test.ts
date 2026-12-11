import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { iconRecipe } from '../../ds/primitives';
import Icon from './Icon.svelte';

// Atom contract: an inline svg drawn in currentColor, decorative by default, with an accessible
// name only when the caller asks for one.
describe('Icon', () => {
  it('renders a decorative inline svg that inherits the current text color', () => {
    render(Icon, { name: 'search' });

    const svg = document.querySelector('svg');
    expect(svg).not.toBeNull();
    expect(svg?.getAttribute('viewBox')).toBe('0 0 24 24');
    expect(svg?.getAttribute('data-icon')).toBe('search');
    expect(svg?.getAttribute('aria-hidden')).toBe('true');
    expect(svg?.getAttribute('stroke')).toBe('currentColor');
    expect(svg?.getAttribute('fill')).toBe('none');
    expect(svg?.querySelectorAll('path, circle, rect').length).toBeGreaterThan(
      0
    );
    expect(svg?.getAttribute('class')).toContain('icon');
  });

  it('exposes an accessible name when a label is provided', () => {
    render(Icon, { name: 'origin', label: 'Origin' });

    const svg = screen.getByRole('img', { name: 'Origin' });
    expect(svg.getAttribute('aria-hidden')).toBeNull();
  });

  it('applies the size variant class', () => {
    render(Icon, { name: 'plus', size: 'sm' });

    expect(document.querySelector('svg')?.getAttribute('class')).toContain(
      'icon--size_sm'
    );
  });

  // 137 T3 (S4): the big ribbon command's glyph box is 24×24 px. The `lg` size is that box; `sm`
  // stays the mini-strip glyph.
  it('declares the lg glyph box as 24px and keeps sm/md unchanged', () => {
    const recipe = iconRecipe as unknown as {
      base: Record<string, unknown>;
      variants: { size: Record<string, { w: string; h: string }> };
    };

    expect(recipe.variants.size.lg).toEqual({ w: '24px', h: '24px' });
    expect(recipe.variants.size.md).toEqual({ w: '16px', h: '16px' });
    expect(recipe.variants.size.sm).toEqual({ w: '14px', h: '14px' });
    // The recipe still owns the drawing contract (stroke, currentColor).
    expect(recipe.base.stroke).toBe('currentColor');
  });

  // 095 T5 (L8d): «Guardar» and «Guardar como» were sharing the import glyph because the set had no
  // save shape. Each action now draws its own: the two svgs must differ in their path data, not only
  // in the `data-icon` label.
  it('draws Save and Save as as two different shapes', () => {
    const save = render(Icon, { name: 'save' }).container.querySelector('svg');
    const saveAs = render(Icon, { name: 'save-as' }).container.querySelector(
      'svg'
    );

    expect(save?.getAttribute('data-icon')).toBe('save');
    expect(saveAs?.getAttribute('data-icon')).toBe('save-as');

    const drawn = (svg: SVGSVGElement | null) =>
      Array.from(svg?.querySelectorAll('path, circle, rect') ?? []).map(
        shape => shape.getAttribute('d') ?? shape.tagName
      );

    expect(drawn(save).length).toBeGreaterThan(0);
    expect(drawn(saveAs).length).toBeGreaterThan(0);
    expect(drawn(save)).not.toEqual(drawn(saveAs));
  });

  // 041 T2 (S2): the tool library window's mark is the artboard's appmark glyph. The same drawing
  // is used for the ribbon command and the window, so the icon set must expose it by name with that
  // exact path.
  it('draws the tool-library mark with the artboard path', () => {
    render(Icon, { name: 'tool-library' });

    const svg = document.querySelector('svg');
    expect(svg?.getAttribute('data-icon')).toBe('tool-library');
    expect(svg?.querySelectorAll('path, circle, rect').length).toBe(1);
    expect(svg?.querySelector('path')?.getAttribute('d')).toBe(
      'M14.7 6.3a4 4 0 0 0-5.66 5.66L3 18l3 3 6.04-6.04a4 4 0 0 0 5.66-5.66l-3 3-2.7-2.7z'
    );
  });

  // Shape validity: every named icon renders a non-empty drawing.
  it('renders a non-empty shape for every icon name', async () => {
    const { ICONS } = await import('./icons');
    const names = Object.keys(ICONS) as Array<keyof typeof ICONS>;
    expect(names.length).toBeGreaterThan(0);
    for (const name of names) {
      const { container, unmount } = render(Icon, { name });
      const svg = container.querySelector('svg');
      expect(svg?.getAttribute('data-icon')).toBe(name);
      expect(
        svg?.querySelectorAll('path, circle, rect').length,
        `${name} has no shapes`
      ).toBeGreaterThan(0);
      unmount();
    }
  });
});
