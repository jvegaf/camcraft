import { describe, expect, it } from 'vitest';
import { catalogueFor, en } from './i18n';

// The UI copy catalogue (145 T6, S18). The English catalogue must reproduce the strings the
// components printed before the catalogue existed byte for byte, so every expectation pinned in
// English keeps passing when the language is the default. The Spanish catalogue covers the three
// surfaces the criterion names: the empty state, the HUD and the status bar. An unknown or absent
// catalogue falls back to English without an error — the lookup never throws and never invents.
describe('i18n catalogue (145 T6, S18)', () => {
  it("reproduces today's English strings byte for byte", () => {
    expect(en.emptyStateEyebrow).toBe('Camera view');
    expect(en.emptyStateTitle).toBe('No board is open');
    expect(en.emptyStateLead).toBe(
      'Open the folder that holds the Gerber and Excellon files to see its layers, or open a saved Camcraft project.'
    );
    expect(en.emptyStateOpenBoardFolder).toBe('Open board folder');
    expect(en.emptyStateOpenProject).toBe('Open project (.cmc)');
    expect(en.emptyStateRecents).toBe('Recent projects');
    expect(en.hudAriaLabel).toBe('Viewport status');
    expect(en.hudView).toBe('2D Board');
    expect(en.hudCursorAbsent).toBe('Cursor —');
    expect(en.hudZoomAbsent).toBe('Zoom —');
    expect(en.hudCursor('12.35', '-5.60', 'mm')).toBe('X 12.35 · Y -5.60 mm');
    expect(en.hudZoom('7.52')).toBe('Zoom 7.52 px/mm');
    expect(en.hudDistance('5.00', 'mm')).toBe('Distance 5.00 mm');
    expect(en.statusBarAriaLabel).toBe('Status bar');
    expect(en.statusBarUnitsBlock('mm', '1')).toBe('mm · Grid 1 mm · GRBL');
    // 147 T2 (S4): a zero grid step switches that class of snap off, and the chip says so with
    // `Grid —` instead of a number — no "mm" after the dash, because no step is shown.
    expect(en.statusBarUnitsBlock('mm', null)).toBe('mm · Grid — · GRBL');
    expect(en.statusBarTri(3)).toBe('Tri 3');
    expect(en.statusBarNoErrors).toBe('● No errors');
  });

  it('answers the Spanish catalogue for "es"', () => {
    const es = catalogueFor('es');
    expect(es.emptyStateTitle).toBe('No hay ninguna placa abierta');
    expect(es.hudAriaLabel).toBe('Estado del visor');
    expect(es.hudView).toBe('Placa 2D');
    expect(es.hudDistance('5.00', 'mm')).toBe('Distancia 5.00 mm');
    expect(es.statusBarAriaLabel).toBe('Barra de estado');
    expect(es.statusBarUnitsBlock('mm', '1')).toBe('mm · Rejilla 1 mm · GRBL');
    // 147 T2 (S4): the zero step is said the same way in Spanish.
    expect(es.statusBarUnitsBlock('mm', null)).toBe('mm · Rejilla — · GRBL');
    expect(es.statusBarNoErrors).toBe('● Sin errores');
  });

  it('falls back to English without an error for an absent or unknown catalogue', () => {
    // The criterion: an absent catalogue leaves the interface in English and the app keeps
    // working. The lookup answers the English catalogue for anything it does not declare.
    for (const absent of ['fr', 'de', '', 'ES', null, undefined]) {
      expect(catalogueFor(absent).emptyStateTitle).toBe('No board is open');
      expect(catalogueFor(absent).hudView).toBe('2D Board');
    }
  });

  it('keeps every catalogue complete against the English one', () => {
    const keys = Object.keys(en).sort();
    expect(Object.keys(catalogueFor('es')).sort()).toEqual(keys);
  });
});
