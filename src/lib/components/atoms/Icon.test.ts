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
    // Phosphor solid pictograms keep their native 256-unit viewBox (no hand rescale).
    expect(svg?.getAttribute('viewBox')).toBe('0 0 256 256');
    expect(svg?.getAttribute('data-icon')).toBe('search');
    expect(svg?.getAttribute('aria-hidden')).toBe('true');
    // Solid set: filled with currentColor, no outline stroke.
    expect(svg?.getAttribute('fill')).toBe('currentColor');
    expect(svg?.getAttribute('stroke')).toBe('none');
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
  });

  // 137 T4 (S3-S6): the recipe carries the solid convention — filled with currentColor, no stroke.
  // The atom must not need an inline style override to get this right.
  it('describes the solid fill convention in the recipe base (no stroke)', () => {
    const recipe = iconRecipe as unknown as {
      description: string;
      base: Record<string, unknown>;
    };

    expect(recipe.description).toBe(
      'Camcraft inline icon (solid, filled in currentColor)'
    );
    expect(recipe.base.fill).toBe('currentColor');
    expect(recipe.base.stroke).toBeUndefined();
    expect(recipe.base.strokeWidth).toBeUndefined();
    expect(recipe.base.strokeLinecap).toBeUndefined();
    expect(recipe.base.strokeLinejoin).toBeUndefined();
    // Size/layout invariants stay.
    expect(recipe.base.flex).toBe('none');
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

  // 137 T4 (S3-S6): tool-library uses the Phosphor wrench-fill pictogram (solid, 256 viewBox),
  // same glyph the ribbon and the tool-library window share via this atom.
  it('draws the tool-library mark with the solid pictogram path', () => {
    render(Icon, { name: 'tool-library' });

    const svg = document.querySelector('svg');
    expect(svg?.getAttribute('data-icon')).toBe('tool-library');
    expect(svg?.getAttribute('viewBox')).toBe('0 0 256 256');
    expect(svg?.querySelectorAll('path').length).toBe(1);
    expect(svg?.querySelector('path')?.getAttribute('d')).toBe(
      'M232,96a72,72,0,0,1-100.94,66L79,222.22c-.12.14-.26.29-.39.42a32,32,0,0,1-45.26-45.26c.14-.13.28-.27.43-.39L94,124.94a72.07,72.07,0,0,1,83.54-98.78,8,8,0,0,1,3.93,13.19L144,80l5.66,26.35L176,112l40.65-37.52a8,8,0,0,1,13.19,3.93A72.6,72.6,0,0,1,232,96Z'
    );
  });

  // 137 T4 (S3, S6): every IconName key renders a non-empty solid shape in its own viewBox.
  it('renders a non-empty shape for every icon name in the solid set', async () => {
    const { ICONS } = await import('./icons');
    const names = Object.keys(ICONS) as Array<keyof typeof ICONS>;
    expect(names.sort()).toEqual(
      [
        'arrow-right',
        'calculator',
        'code',
        'export-file',
        'folder',
        'fullscreen',
        'hud',
        'import',
        'info',
        'layers',
        'layers-all',
        'layers-none',
        'measure',
        'origin',
        'panel',
        'panel-right',
        'plus',
        'save',
        'save-as',
        'search',
        'settings',
        'theme',
        'tool-library',
        'zoom-fit',
        'zoom-in',
        'zoom-out'
      ].sort()
    );
    for (const name of names) {
      const { container, unmount } = render(Icon, { name });
      const svg = container.querySelector('svg');
      expect(svg?.getAttribute('data-icon')).toBe(name);
      expect(svg?.getAttribute('viewBox')).toBe('0 0 256 256');
      expect(svg?.getAttribute('fill')).toBe('currentColor');
      expect(svg?.getAttribute('stroke')).toBe('none');
      expect(
        svg?.querySelectorAll('path').length,
        `${name} has no shapes`
      ).toBeGreaterThan(0);
      unmount();
    }
  });
});
