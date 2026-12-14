import { render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import {
  DISPLAY_SETTINGS_DEFAULTS,
  setDisplaySettings,
  setPointerPosition,
  setViewportZoom
} from '../workbench/workbench.svelte';
import { workbenchView } from '../workbench/workbenchView.svelte';
import ViewportHud from './ViewportHud.svelte';

// Organism contract (131 T3, S4 + S9). Reference:
// `design/camcraft-workbench-v2/02-floating-studio.html` `.hud` — the viewport label card, the cursor
// card and the zoom card. The label card names the view the app actually draws: a 2D board view in
// millimetres with a 1 mm grid (`BoardCanvas.svelte`), never the removed `3D Viewport`. The cursor
// and zoom values are the ones the canvas publishes; with nothing published the cards state absence
// (`design/system.md` «Accesibilidad y comportamiento»: estados vacíos explícitos) instead of a
// number nobody measured.
describe('ViewportHud', () => {
  beforeEach(() => {
    setPointerPosition(null);
    setViewportZoom(null);
    setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS });
    workbenchView.measureSegment = null;
  });

  it('names the 2D board view it draws and no longer claims a 3D viewport', () => {
    render(ViewportHud, {});

    const hud = screen.getByLabelText('Viewport status');
    expect(hud.textContent).toContain('2D Board');
    expect(hud.textContent).not.toContain('3D Viewport');
  });

  it('states absence instead of inventing cursor coordinates and a zoom', () => {
    render(ViewportHud, {});

    expect(screen.getByText('Cursor —')).toBeTruthy();
    expect(screen.getByText('Zoom —')).toBeTruthy();
  });

  it('reports the cursor in board millimetres and the zoom fed by the canvas', () => {
    setPointerPosition({ x: 12.345, y: -5.6 });
    setViewportZoom(7.52);
    render(ViewportHud, {});

    expect(screen.getByText('X 12.35 · Y -5.60 mm').textContent).toBe(
      'X 12.35 · Y -5.60 mm'
    );
    expect(screen.getByText('Zoom 7.52 px/mm')).toBeTruthy();
  });

  // 145 T3 (S9): the figure the two clicks produce has a home on the HUD, in the same millimetres
  // the cursor card reports, so the operator reads the distance where the coordinates are.
  it('reports the measured distance in millimetres while a segment is published', () => {
    workbenchView.measureSegment = {
      ax: 1,
      ay: 1,
      bx: 4,
      by: 5,
      distanceMm: 5
    };
    render(ViewportHud, {});

    expect(screen.getByText('Distance 5.00 mm')).toBeTruthy();
  });

  it('states the measure card absent while no measurement is on screen', () => {
    render(ViewportHud, {});

    expect(screen.queryByText(/Distance/)).toBeNull();
  });

  // 145 T6 (S17): with `units: "in"` and `unitsPrecision: 3` the readouts are inches with three
  // decimals — 25.4 mm to the inch. The stored settings reach the HUD through the store, so the
  // preference survives a restart without the dialog being opened again.
  it('reports the cursor and the distance in inches with three decimals', () => {
    setDisplaySettings({
      ...DISPLAY_SETTINGS_DEFAULTS,
      units: 'in',
      unitsPrecision: 3
    });
    setPointerPosition({ x: 12.345, y: -5.6 });
    workbenchView.measureSegment = {
      ax: 0,
      ay: 0,
      bx: 25.4,
      by: 0,
      distanceMm: 25.4
    };
    render(ViewportHud, {});

    expect(screen.getByText('X 0.486 · Y -0.220 in').textContent).toBe(
      'X 0.486 · Y -0.220 in'
    );
    expect(screen.getByText('Distance 1.000 in')).toBeTruthy();
  });

  // 145 T6 (S18): the HUD copy follows the stored language through the store, like the units do.
  it('answers in Spanish when the stored language is "es"', () => {
    setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS, language: 'es' });
    workbenchView.measureSegment = {
      ax: 1,
      ay: 1,
      bx: 4,
      by: 5,
      distanceMm: 5
    };
    try {
      render(ViewportHud, {});

      const hud = screen.getByLabelText('Estado del visor');
      expect(hud.textContent).toContain('Placa 2D');
      expect(screen.getByText('Distancia 5.00 mm')).toBeTruthy();
    } finally {
      workbenchView.measureSegment = null;
      setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS });
    }
  });
});
