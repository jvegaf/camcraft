<script lang="ts">
import { css } from 'styled-system/css';
import { workbenchState } from '../workbench/workbench.svelte';
import { workbenchView } from '../workbench/workbenchView.svelte';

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

function millimetres(value: number): string {
  return value.toFixed(2);
}

let cursorLabel = $derived(
  workbenchState.pointer
    ? `X ${millimetres(workbenchState.pointer.x)} · Y ${millimetres(workbenchState.pointer.y)} mm`
    : 'Cursor —'
);
let zoomLabel = $derived(
  workbenchState.viewportZoom !== null
    ? `Zoom ${workbenchState.viewportZoom.toFixed(2)} px/mm`
    : 'Zoom —'
);
// 145 T3 (S9): the figure the two clicks produce, in the same millimetres the cursor card reports,
// so the distance is read where the coordinates are. Absent while no measurement is on screen.
let distanceLabel = $derived(
  workbenchView.measureSegment
    ? `Distance ${workbenchView.measureSegment.distanceMm.toFixed(2)} mm`
    : null
);
</script>

<div class={hud} aria-label="Viewport status">
  <div class={card}><b>2D Board</b></div>
  <div class={card}>{cursorLabel}</div>
  <div class={card}>{zoomLabel}</div>
  {#if distanceLabel}
    <div class={card}>{distanceLabel}</div>
  {/if}
</div>
