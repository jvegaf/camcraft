<script lang="ts">
import { workbenchTemplate } from 'styled-system/recipes';
import type { Snippet } from 'svelte';
import { workbenchView } from '../workbench/workbenchView.svelte';

// Template (095 T2, S1 + S4) — the atomic tier that owns layout only.
// Reference: `design/camcraft-workbench-v2/02-floating-studio.html` (`.shell` frame + `.canvas-bg`
// wash). No Tauri calls, no document state, no data logic: the organisms that land in each region
// keep their own behaviour, and pages keep the wiring.
//
// 145 T2 (S5 + S6) gives it the one piece of UI state that *is* layout: which of the three chrome
// regions the operator has on screen. A hidden HUD is a region rendering nothing, and a hidden panel
// is a region whose column the viewport gets back — the canvas is inset by the panels that are
// showing, so the drawing is never behind a card and hiding both leaves no reserved space at all.
interface Props {
  /** Accessible name of the frame landmark. */
  ariaLabel?: string;
  topBar?: Snippet;
  viewport?: Snippet;
  viewportHud?: Snippet;
  browser?: Snippet;
  inspector?: Snippet;
  statusBar?: Snippet;
}

let {
  ariaLabel = 'Camcraft Floating Studio',
  topBar,
  viewport,
  viewportHud,
  browser,
  inspector,
  statusBar
}: Props = $props();

let panels: 'both' | 'browser' | 'inspector' | 'none' = $derived(
  workbenchView.browserVisible
    ? workbenchView.inspectorVisible
      ? 'both'
      : 'browser'
    : workbenchView.inspectorVisible
      ? 'inspector'
      : 'none'
);
const styles = $derived(workbenchTemplate({ panels }));
</script>

<div
  class={styles.root}
  data-region="frame"
  role="application"
  aria-label={ariaLabel}
>
  <div class={styles.backdrop} data-region="backdrop" aria-hidden="true"></div>
  <div class={styles.viewport} data-slot="viewport">{@render viewport?.()}</div>
  <div class={styles.topBar} data-slot="topBar">{@render topBar?.()}</div>
  <div class={styles.viewportHud} data-slot="viewportHud">
    {#if workbenchView.hudVisible}{@render viewportHud?.()}{/if}
  </div>
  <div class={styles.browser} data-slot="browser">
    {#if workbenchView.browserVisible}{@render browser?.()}{/if}
  </div>
  <div class={styles.inspector} data-slot="inspector">
    {#if workbenchView.inspectorVisible}{@render inspector?.()}{/if}
  </div>
  <div class={styles.statusBar} data-slot="statusBar">
    {@render statusBar?.()}
  </div>
</div>
