// Icon set used by the workbench chrome (137 T4, S3-S6): solid pictograms chosen from the
// `design/ribbon-bar-icons/02-solid-pictograms.html` artboard. Glyph geometry comes from Phosphor
// Icons `@phosphor-icons/core@2.1.1` (MIT, fill weight, 256×256 viewBox) vendored as path data —
// no runtime dependency, no hand rescale. Glyphs without an upstream Phosphor equivalent
// (`save-as`) are drawn in the same solid language. Shapes are data, not logic: the `Icon` atom
// just renders them.
export type IconName =
  | 'arrow-right'
  | 'calculator'
  | 'export-file'
  | 'folder'
  | 'import'
  | 'layers'
  | 'layers-all'
  | 'layers-none'
  | 'measure'
  | 'panel'
  | 'panel-right'
  | 'hud'
  | 'fullscreen'
  | 'code'
  | 'info'
  | 'origin'
  | 'plus'
  | 'save'
  | 'save-as'
  | 'search'
  | 'settings'
  | 'theme'
  | 'tool-library'
  | 'zoom-fit'
  | 'zoom-in'
  | 'zoom-out';

export type IconShape = { tag: 'path'; d: string };

export type IconDef = {
  // Native coordinate space for the glyph. Phosphor fill paths use 256×256; keep it native so the
  // browser scales once at render time (no hand-rescaled coordinates).
  viewBox: string;
  shapes: IconShape[];
};

const PHOSPHOR_VIEWBOX = '0 0 256 256';

export const ICONS: Record<IconName, IconDef> = {
  'arrow-right': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M221.66,133.66l-72,72A8,8,0,0,1,136,200V136H40a8,8,0,0,1,0-16h96V56a8,8,0,0,1,13.66-5.66l72,72A8,8,0,0,1,221.66,133.66Z'
      }
    ]
  },
  // 149 T1 (S1): the calculator the App group opens. Drawn here in the same solid language as the
  // vendored set (a body with the display and keypad as holes), because the pictogram artboard has
  // no calculator and a command with no drawing would be the affordance lie the ribbon forbids.
  calculator: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M200,24H56A16,16,0,0,0,40,40V216a16,16,0,0,0,16,16H200a16,16,0,0,0,16-16V40A16,16,0,0,0,200,24ZM64,48H192V88H64ZM64,112H96V144H64ZM112,112H144V144H112ZM160,112H192V144H160ZM64,168H96V200H64ZM112,168H144V200H112ZM160,168H192V200H160Z'
      }
    ]
  },
  // 129 T6 (S4 + S9): `Export G-code` writes the program to a file the operator picked, so it
  // draws a document with an arrow going into it — the same rule as `save`/`save-as`: two commands
  // of one band group are two drawings, never one shape relabelled.
  'export-file': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M213.66,82.34l-56-56A8,8,0,0,0,152,24H56A16,16,0,0,0,40,40V216a16,16,0,0,0,16,16H200a16,16,0,0,0,16-16V88A8,8,0,0,0,213.66,82.34Zm-56,83.32-24,24a8,8,0,0,1-11.32,0l-24-24a8,8,0,0,1,11.32-11.32L120,164.69V120a8,8,0,0,1,16,0v44.69l10.34-10.35a8,8,0,0,1,11.32,11.32ZM152,88V44l44,44Z'
      }
    ]
  },
  folder: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M232,88V200.89A15.13,15.13,0,0,1,216.89,216H40a16,16,0,0,1-16-16V64A16,16,0,0,1,40,48H93.33a16.12,16.12,0,0,1,9.6,3.2L130.67,72H216A16,16,0,0,1,232,88Z'
      }
    ]
  },
  import: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M208,32H48A16,16,0,0,0,32,48V208a16,16,0,0,0,16,16H208a16,16,0,0,0,16-16V48A16,16,0,0,0,208,32ZM90.34,114.34a8,8,0,0,1,11.32,0L120,132.69V72a8,8,0,0,1,16,0v60.69l18.34-18.35a8,8,0,0,1,11.32,11.32l-32,32a8,8,0,0,1-11.32,0l-32-32A8,8,0,0,1,90.34,114.34ZM208,208H48V168H76.69L96,187.32A15.89,15.89,0,0,0,107.31,192h41.38A15.86,15.86,0,0,0,160,187.31L179.31,168H208v40Z'
      }
    ]
  },
  // Phosphor names this concept `stack` (there is no `layers-fill`); the Camcraft key stays `layers`.
  layers: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M220,169.09l-92,53.65L36,169.09A8,8,0,0,0,28,182.91l96,56a8,8,0,0,0,8.06,0l96-56A8,8,0,1,0,220,169.09Z'
      },
      {
        tag: 'path',
        d: 'M220,121.09l-92,53.65L36,121.09A8,8,0,0,0,28,134.91l96,56a8,8,0,0,0,8.06,0l96-56A8,8,0,1,0,220,121.09Z'
      },
      {
        tag: 'path',
        d: 'M28,86.91l96,56a8,8,0,0,0,8.06,0l96-56a8,8,0,0,0,0-13.82l-96-56a8,8,0,0,0-8.06,0l-96,56a8,8,0,0,0,0,13.82Z'
      }
    ]
  },
  origin: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M232,120h-8.34A96.14,96.14,0,0,0,136,32.34V24a8,8,0,0,0-16,0v8.34A96.14,96.14,0,0,0,32.34,120H24a8,8,0,0,0,0,16h8.34A96.14,96.14,0,0,0,120,223.66V232a8,8,0,0,0,16,0v-8.34A96.14,96.14,0,0,0,223.66,136H232a8,8,0,0,0,0-16Zm-32,16h7.6A80.15,80.15,0,0,1,136,207.6V200a8,8,0,0,0-16,0v7.6A80.15,80.15,0,0,1,48.4,136H56a8,8,0,0,0,0-16H48.4A80.15,80.15,0,0,1,120,48.4V56a8,8,0,0,0,16,0V48.4A80.15,80.15,0,0,1,207.6,120H200a8,8,0,0,0,0,16Zm-32-8a40,40,0,1,1-40-40A40,40,0,0,1,168,128Z'
      }
    ]
  },
  plus: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M208,32H48A16,16,0,0,0,32,48V208a16,16,0,0,0,16,16H208a16,16,0,0,0,16-16V48A16,16,0,0,0,208,32ZM184,136H136v48a8,8,0,0,1-16,0V136H72a8,8,0,0,1,0-16h48V72a8,8,0,0,1,16,0v48h48a8,8,0,0,1,0,16Z'
      }
    ]
  },
  save: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M219.31,72,184,36.69A15.86,15.86,0,0,0,172.69,32H48A16,16,0,0,0,32,48V208a16,16,0,0,0,16,16H208a16,16,0,0,0,16-16V83.31A15.86,15.86,0,0,0,219.31,72ZM208,208H184V152a16,16,0,0,0-16-16H88a16,16,0,0,0-16,16v56H48V48H172.69L208,83.31ZM160,72a8,8,0,0,1-8,8H96a8,8,0,0,1,0-16h56A8,8,0,0,1,160,72Z'
      }
    ]
  },
  // 095 T5 (L8d): drawn in the same solid language as the Phosphor set — no upstream "save as"
  // fill. Floppy open on its lower-right side, where the pen writes: the file goes to a new path.
  'save-as': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M216,40H84.69A15.86,15.86,0,0,0,73.37,44.69L44.69,73.37A15.86,15.86,0,0,0,40,84.69V216a16,16,0,0,0,16,16H128a8,8,0,0,0,0-16H56V84.69L84.69,56H216v72a8,8,0,0,0,16,0V56A16,16,0,0,0,216,40ZM176,84a8,8,0,0,1-8,8H96a8,8,0,0,1,0-16h72A8,8,0,0,1,176,84Z'
      },
      {
        tag: 'path',
        d: 'M229.66,154.34l-20-20a8,8,0,0,0-11.32,0L140.69,192A15.86,15.86,0,0,0,136,203.31V224a16,16,0,0,0,16,16h20.69a15.86,15.86,0,0,0,11.31-4.69l57.66-57.66A8,8,0,0,0,241.66,154.34ZM172.69,224H152V203.31l48-48L220.69,176Z'
      }
    ]
  },
  search: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M168,112a56,56,0,1,1-56-56A56,56,0,0,1,168,112Zm61.66,117.66a8,8,0,0,1-11.32,0l-50.06-50.07a88,88,0,1,1,11.32-11.31l50.06,50.06A8,8,0,0,1,229.66,229.66ZM112,184a72,72,0,1,0-72-72A72.08,72.08,0,0,0,112,184Z'
      }
    ]
  },
  // 149 T2 (S2): the About mark. The pictogram artboard has no information glyph, so it is drawn
  // here in the same solid language: a disc with the lowercase i cut out of it as a hole.
  info: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M128,24a104,104,0,1,0,0,208a104,104,0,1,0,0-208ZM112,112h32v72h-32ZM128,72a16,16,0,1,1,0,32a16,16,0,1,1,0-32Z'
      }
    ]
  },
  settings: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M216,130.16q.06-2.16,0-4.32l14.92-18.64a8,8,0,0,0,1.48-7.06,107.6,107.6,0,0,0-10.88-26.25,8,8,0,0,0-6-3.93l-23.72-2.64q-1.48-1.56-3-3L186,40.54a8,8,0,0,0-3.94-6,107.29,107.29,0,0,0-26.25-10.86,8,8,0,0,0-7.06,1.48L130.16,40Q128,40,125.84,40L107.2,25.11a8,8,0,0,0-7.06-1.48A107.6,107.6,0,0,0,73.89,34.51a8,8,0,0,0-3.93,6L67.32,64.27q-1.56,1.49-3,3L40.54,70a8,8,0,0,0-6,3.94,107.71,107.71,0,0,0-10.87,26.25,8,8,0,0,0,1.49,7.06L40,125.84Q40,128,40,130.16L25.11,148.8a8,8,0,0,0-1.48,7.06,107.6,107.6,0,0,0,10.88,26.25,8,8,0,0,0,6,3.93l23.72,2.64q1.49,1.56,3,3L70,215.46a8,8,0,0,0,3.94,6,107.71,107.71,0,0,0,26.25,10.87,8,8,0,0,0,7.06-1.49L125.84,216q2.16.06,4.32,0l18.64,14.92a8,8,0,0,0,7.06,1.48,107.21,107.21,0,0,0,26.25-10.88,8,8,0,0,0,3.93-6l2.64-23.72q1.56-1.48,3-3L215.46,186a8,8,0,0,0,6-3.94,107.71,107.71,0,0,0,10.87-26.25,8,8,0,0,0-1.49-7.06ZM128,168a40,40,0,1,1,40-40A40,40,0,0,1,128,168Z'
      }
    ]
  },
  theme: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M235.54,150.21a104.84,104.84,0,0,1-37,52.91A104,104,0,0,1,32,120,103.09,103.09,0,0,1,52.88,57.48a104.84,104.84,0,0,1,52.91-37,8,8,0,0,1,10,10,88.08,88.08,0,0,0,109.8,109.8,8,8,0,0,1,10,10Z'
      }
    ]
  },
  // 041 T2 (S2): library mark shared by the ribbon command and the tool-library window. Same
  // Phosphor wrench-fill glyph as the artboard so ribbon and window keep one drawing.
  'tool-library': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M232,96a72,72,0,0,1-100.94,66L79,222.22c-.12.14-.26.29-.39.42a32,32,0,0,1-45.26-45.26c.14-.13.28-.27.43-.39L94,124.94a72.07,72.07,0,0,1,83.54-98.78,8,8,0,0,1,3.93,13.19L144,80l5.66,26.35L176,112l40.65-37.52a8,8,0,0,1,13.19,3.93A72.6,72.6,0,0,1,232,96Z'
      }
    ]
  },
  // 145 T1 (S2): the three zoom commands of the `View` band. Each draws the same Phosphor
  // magnifier ring `search` already carries — so the ring geometry is still vendored, never
  // redrawn — over its own interior: a fitted frame, a plus and a minus. Three commands of one
  // band group are three drawings, not one glyph relabelled.
  'zoom-fit': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M168,112a56,56,0,1,1-56-56A56,56,0,0,1,168,112Zm61.66,117.66a8,8,0,0,1-11.32,0l-50.06-50.07a88,88,0,1,1,11.32-11.31l50.06,50.06A8,8,0,0,1,229.66,229.66ZM112,184a72,72,0,1,0-72-72A72.08,72.08,0,0,0,112,184Z'
      },
      { tag: 'path', d: 'M96,96h32v32H96Z' }
    ]
  },
  'zoom-in': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M168,112a56,56,0,1,1-56-56A56,56,0,0,1,168,112Zm61.66,117.66a8,8,0,0,1-11.32,0l-50.06-50.07a88,88,0,1,1,11.32-11.31l50.06,50.06A8,8,0,0,1,229.66,229.66ZM112,184a72,72,0,1,0-72-72A72.08,72.08,0,0,0,112,184Z'
      },
      { tag: 'path', d: 'M104,88h16v16h16v16h-16v16h-16v-16H88v-16h16Z' }
    ]
  },
  'zoom-out': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M168,112a56,56,0,1,1-56-56A56,56,0,0,1,168,112Zm61.66,117.66a8,8,0,0,1-11.32,0l-50.06-50.07a88,88,0,1,1,11.32-11.31l50.06,50.06A8,8,0,0,1,229.66,229.66ZM112,184a72,72,0,1,0-72-72A72.08,72.08,0,0,0,112,184Z'
      },
      { tag: 'path', d: 'M80,104h64v16H80Z' }
    ]
  },
  // 145 T2 (S4, S6, S7): the six band commands of the wave — every layer shown, every layer hidden,
  // the panel column, the HUD cards and the four corner brackets of fullscreen. Like `save-as`,
  // they have no upstream Phosphor glyph in this set, so they are drawn here in the same solid
  // language: straight line geometry on the native 256-unit grid, filled in currentColor. Shown and
  // hidden are two drawings and not one glyph relabelled, for the same reason Save and Save as are.
  'layers-all': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M32,40H224V76H32ZM32,108H224V144H32ZM32,176H224V212H32Z'
      }
    ]
  },
  'layers-none': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: [
          'M32,32H224V48H32ZM32,64H224V80H32ZM32,48H48V64H32ZM208,48H224V64H208Z',
          'M32,100H224V116H32ZM32,132H224V148H32ZM32,116H48V132H32ZM208,116H224V132H208Z',
          'M32,168H224V184H32ZM32,200H224V216H32ZM32,184H48V200H32ZM208,184H224V200H208Z'
        ].join('')
      }
    ]
  },
  panel: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M32,32H224V56H32ZM32,200H224V224H32ZM200,56H224V200H200ZM32,56H96V200H32Z'
      }
    ]
  },
  // The Inspector is the same card on the other side, so it gets the mirror of the drawing rather
  // than the same glyph under another name: two panels the operator hides separately.
  'panel-right': {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M32,32H224V56H32ZM32,200H224V224H32ZM32,56H56V200H32ZM160,56H224V200H160Z'
      }
    ]
  },
  hud: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [{ tag: 'path', d: 'M32,48H168V112H32ZM88,144H224V208H88Z' }]
  },
  // 145 T3 (S9): the `Measure` command draws a dimension line — two end ticks joined by a bar —
  // the pictogram for "the distance between two points". Like the 145 T2 glyphs, it has no upstream
  // Phosphor equivalent in this set, so it is drawn here in the same solid language.
  measure: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M40,88H52V168H40ZM204,88H216V168H204ZM64,120H192V136H64Z'
      }
    ]
  },
  fullscreen: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M32,32H104V56H56V104H32ZM224,32V104H200V56H152V32ZM224,224H152V200H200V152H224ZM32,224V152H56V200H104V224Z'
      }
    ]
  },
  // O20, S15 (G-JOB-17): the `Code editor` command draws G-code — lines of text with the first one
  // doubled, the way a header block leads a program. Drawn in the same solid language as the 145
  // T2 glyphs: straight line geometry on the native 256-unit grid, filled in currentColor.
  code: {
    viewBox: PHOSPHOR_VIEWBOX,
    shapes: [
      {
        tag: 'path',
        d: 'M32,40H224V64H32ZM32,88H152V112H32ZM32,136H224V160H32ZM32,184H152V208H32Z'
      }
    ]
  }
};
