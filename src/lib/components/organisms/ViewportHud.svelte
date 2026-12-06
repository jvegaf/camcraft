<script lang="ts">
import { css } from 'styled-system/css';
import { workbenchState } from '../workbench/workbench.svelte';

// Organism (095 T3, S4): the viewport HUD of
// `design/camcraft-workbench-v2/02-floating-studio.html` `.hud` — the viewport label card plus the
// selection card. The label card names the view the app actually draws: a three.js 3D viewport
// (`BoardCanvas.svelte`), so the artboard's `2D Board · Grid 1 mm` is not repeated — there is no 2D
// mode and no grid control behind a millimetre claim, and the scene's `GridHelper` cells are not
// millimetres. The selection count is sample data in the artboard, so it is rendered from the real
// selection. With nothing selected the card stays and states `Sin selección` (`design/system.md`
// «Accesibilidad y comportamiento»: estados vacíos explícitos) instead of disappearing and leaving
// the operator to guess.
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
const selText = css({ color: 'sel' });

// The viewport selects one triangle at a time (`workbench.svelte.ts`: `ViewportSelection` is a
// single triangle or nothing), so the card states that single selection instead of counting a set
// the app cannot produce today. The plural branch this used to carry was unreachable and claimed a
// multi-select that does not exist.
let selectionLabel = $derived(
  workbenchState.selection ? '1 triangle selected' : 'No selection'
);
</script>

<div class={hud} aria-label="Viewport status">
  <div class={card}><b>3D Viewport</b></div>
  <div class={card}>
    {#if workbenchState.selection}
      <span class={selText}>{selectionLabel}</span>
    {:else}
      <span>{selectionLabel}</span>
    {/if}
  </div>
</div>
