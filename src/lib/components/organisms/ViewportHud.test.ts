import { render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import { setSelection } from '../workbench/workbench.svelte';
import ViewportHud from './ViewportHud.svelte';

// Organism contract (095 T3, S4 + S6 follow-up). Reference:
// `design/camcraft-workbench-v2/02-floating-studio.html` `.hud` — the viewport label card and the
// selection card. The label card names the view the app actually draws, never the artboard's
// chrome: there is no 2D mode and no grid control to back a `Grid 1 mm` claim. The selection count
// is sample data in the artboard, so it is rendered from the real selection. With nothing selected
// the selection card must still be there and say so (`design/system.md` «Accesibilidad y
// comportamiento»: estados vacíos explícitos) instead of disappearing.
describe('ViewportHud', () => {
  beforeEach(() => setSelection(null));

  it('names the 3D viewport it draws and claims no grid unit', () => {
    render(ViewportHud, {});

    const hud = screen.getByLabelText('Viewport status');
    expect(hud.textContent).toContain('3D Viewport');
    // Neither the artboard's 2D mode nor an unbacked grid unit: the scene has no grid control and
    // its `GridHelper` cells are not millimetres.
    expect(hud.textContent).not.toContain('2D Board');
    expect(hud.textContent).not.toMatch(/grid/i);
  });

  it('states No selection instead of dropping the selection card', () => {
    render(ViewportHud, {});

    const hud = screen.getByLabelText('Viewport status');
    expect(hud.textContent).toContain('No selection');
    // The empty state is text, never a made-up count.
    expect(hud.textContent).not.toMatch(/triangle/);
  });

  // The viewport selects one triangle per click (`workbench.svelte.ts`), so the card states that
  // single selection. It never guesses a set the app cannot have: no plural wording, no count.
  it('states the single selection the app can make, without a count it cannot have', () => {
    setSelection({ kind: 'triangle', index: 3, avgDepthMm: 0.4 });
    render(ViewportHud, {});

    const hud = screen.getByLabelText('Viewport status');
    expect(hud.textContent).toContain('3D Viewport');
    // Exactly the single-selection wording: no count, no plural.
    expect(screen.getByText('1 triangle selected').textContent).toBe(
      '1 triangle selected'
    );
    expect(hud.textContent).not.toMatch(/triangles/);
    expect(screen.queryByText('No selection')).toBeNull();
  });
});
