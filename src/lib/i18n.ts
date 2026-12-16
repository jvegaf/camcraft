// The UI copy catalogue (145 T6, S18). The criterion names three surfaces — the viewport empty
// state, the HUD and the status bar — and requires an absent catalogue to leave the interface in
// English without an error. This module is deliberately small: two records and a lookup function,
// no framework and no dependency, because only these three surfaces are translated this wave.
//
// The `en` record reproduces the strings the components printed before the catalogue existed byte
// for byte, so every expectation pinned in English keeps passing when the language is the default.
// The stored language reaches the components through the workbench store
// (`workbenchState.displaySettings.language`), the same path the units travel.

/** The strings the three translated surfaces print, with the variable parts as parameters. */
export type Catalogue = {
  // Viewport empty state (`BoardEmptyState.svelte`).
  emptyStateEyebrow: string;
  emptyStateTitle: string;
  emptyStateLead: string;
  emptyStateOpenBoardFolder: string;
  emptyStateOpenProject: string;
  emptyStateRecents: string;
  // Viewport HUD (`ViewportHud.svelte`).
  hudAriaLabel: string;
  hudView: string;
  hudCursorAbsent: string;
  hudZoomAbsent: string;
  hudCursor: (x: string, y: string, unit: string) => string;
  hudZoom: (zoom: string) => string;
  hudDistance: (distance: string, unit: string) => string;
  // Status bar (`StatusBar.svelte`).
  statusBarAriaLabel: string;
  /**
   * The units block of the status bar. `gridMm` is the grid step the chip shows as text, or `null`
   * when the step is zero: a zero step switches that class of snap off and the chip says `Grid —`
   * instead of a number (147 S4).
   */
  statusBarUnitsBlock: (unit: string, gridMm: string | null) => string;
  statusBarTri: (index: number) => string;
  statusBarNoErrors: string;
};

/** Today's exact copy: the fallback every unknown or absent language resolves to. */
export const en: Catalogue = {
  emptyStateEyebrow: 'Camera view',
  emptyStateTitle: 'No board is open',
  emptyStateLead:
    'Open the folder that holds the Gerber and Excellon files to see its layers, or open a saved Camcraft project.',
  emptyStateOpenBoardFolder: 'Open board folder',
  emptyStateOpenProject: 'Open project (.cmc)',
  emptyStateRecents: 'Recent projects',
  hudAriaLabel: 'Viewport status',
  hudView: '2D Board',
  hudCursorAbsent: 'Cursor —',
  hudZoomAbsent: 'Zoom —',
  hudCursor: (x, y, unit) => `X ${x} · Y ${y} ${unit}`,
  hudZoom: zoom => `Zoom ${zoom} px/mm`,
  hudDistance: (distance, unit) => `Distance ${distance} ${unit}`,
  statusBarAriaLabel: 'Status bar',
  statusBarUnitsBlock: (unit, gridMm) =>
    gridMm === null
      ? `${unit} · Grid — · GRBL`
      : `${unit} · Grid ${gridMm} mm · GRBL`,
  statusBarTri: index => `Tri ${index}`,
  statusBarNoErrors: '● No errors'
};

/** The Spanish copy for the three surfaces the criterion names. */
export const es: Catalogue = {
  emptyStateEyebrow: 'Vista de cámara',
  emptyStateTitle: 'No hay ninguna placa abierta',
  emptyStateLead:
    'Abre la carpeta que contiene los ficheros Gerber y Excellon para ver sus capas, o abre un proyecto de Camcraft guardado.',
  emptyStateOpenBoardFolder: 'Abrir carpeta de placas',
  emptyStateOpenProject: 'Abrir proyecto (.cmc)',
  emptyStateRecents: 'Proyectos recientes',
  hudAriaLabel: 'Estado del visor',
  hudView: 'Placa 2D',
  hudCursorAbsent: 'Cursor —',
  hudZoomAbsent: 'Zoom —',
  hudCursor: (x, y, unit) => `X ${x} · Y ${y} ${unit}`,
  hudZoom: zoom => `Zoom ${zoom} px/mm`,
  hudDistance: (distance, unit) => `Distancia ${distance} ${unit}`,
  statusBarAriaLabel: 'Barra de estado',
  statusBarUnitsBlock: (unit, gridMm) =>
    gridMm === null
      ? `${unit} · Rejilla — · GRBL`
      : `${unit} · Rejilla ${gridMm} mm · GRBL`,
  statusBarTri: index => `Tri ${index}`,
  statusBarNoErrors: '● Sin errores'
};

const CATALOGUES: Record<string, Catalogue> = { en, es };

/**
 * The catalogue the stored language answers with. An unknown or absent language falls back to
 * English without an error — the criterion says so explicitly — and the lookup never throws and
 * never invents a catalogue the app does not declare.
 */
export function catalogueFor(language: string | null | undefined): Catalogue {
  return (
    (language !== null && language !== undefined && CATALOGUES[language]) || en
  );
}
