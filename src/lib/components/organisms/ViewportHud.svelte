<script lang="ts">
import { css } from 'styled-system/css';
import { catalogueFor } from '$lib/i18n';
import { workbenchState } from '../workbench/workbench.svelte';
import { workbenchView } from '../workbench/workbenchView.svelte';
import { formatBoardLength } from './boardView';

// Organism (131 T3, S4 + S9): the viewport HUD of
// `design/camcraft-workbench-v2/02-floating-studio.html` `.hud`. The label card names what the app
// actually draws: a top-down 2D board view in millimetres with a 1 mm grid (`BoardCanvas.svelte`),
// so the artboard's `2D Board` is now backed and the old `3D Viewport` claim is gone with the 3D
// renderer. The cursor card reports the board point `BoardCanvas` publishes, in millimetres, and the
// zoom card the scale it publishes in pixels per millimetre. With no pointer and no board the cards
// state absence (`design/system.md` «Accesibilidad y comportamiento»: estados vacíos explícitos)
// instead of showing coordinates nobody measured.
const hud = css({
  position: 'absolute',
  right: '356px',
  top: 'calc(var(--ribbon-h) + 16px)',
  display: 'flex',
  gap: '8px',
  zIndex: '20'
});
const card = css({
  px: '10px',
  py: '7px',
  borderRadius: 'panel',
  bg: 'panel',
  border: '1px solid',
  borderColor: 'border',
  textStyle: 'small',
  color: 'textDim',
  boxShadow: 'float',
  '& b': { color: 'text', fontWeight: '500' }
});

// 145 T6 (S17): the readout unit is the stored one. The formatter lives in `boardView` so the HUD
// and the status bar read the same figure for the same board value; with the built-in `mm` and
// two decimals the strings are byte-identical with the old `toFixed(2)` readout.
const displaySettings = $derived(workbenchState.displaySettings);
const units = $derived(displaySettings.units);
const digits = $derived(displaySettings.unitsPrecision);

// 145 T6 (S18): the card copy follows the stored interface language through the store, like the
// units do; the catalogue falls back to English for anything it does not declare.
const copy = $derived(catalogueFor(workbenchState.displaySettings.language));
let cursorLabel = $derived(
  workbenchState.pointer
    ? copy.hudCursor(
        formatBoardLength(workbenchState.pointer.x, units, digits),
        formatBoardLength(workbenchState.pointer.y, units, digits),
        units
      )
    : copy.hudCursorAbsent
);
let zoomLabel = $derived(
  workbenchState.viewportZoom !== null
    ? copy.hudZoom(workbenchState.viewportZoom.toFixed(2))
    : copy.hudZoomAbsent
);
// 145 T3 (S9): the figure the two clicks produce, in the same millimetres the cursor card reports,
// so the distance is read where the coordinates are. Absent while no measurement is on screen.
let distanceLabel = $derived(
  workbenchView.measureSegment
    ? copy.hudDistance(
        formatBoardLength(
          workbenchView.measureSegment.distanceMm,
          units,
          digits
        ),
        units
      )
    : null
);
</script>

<div class={hud} aria-label={copy.hudAriaLabel}>
  <div class={card}><b>{copy.hudView}</b></div>
  <div class={card}>{cursorLabel}</div>
  <div class={card}>{zoomLabel}</div>
  {#if distanceLabel}
    <div class={card}>{distanceLabel}</div>
  {/if}
</div>
