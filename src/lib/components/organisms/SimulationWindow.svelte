<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Glyph, Icon } from '../atoms';
import {
  closeSimulation,
  normalizeCommandRefusal,
  workbenchState
} from '../workbench/workbench.svelte';

// S2 · G-DOC-11: the 3D preview of the open document's simulated surface. The host command
// (`cam_simulation`) sweeps the same `MoveStream` the program emitter writes and answers the
// projected mesh; this window only paints what it is handed, and never re-derives a coordinate.
type SimulationVertex = { x: number; y: number; depth: number };
type SimulationMesh = {
  schema: string;
  triangleCount: number;
  streamTimeS: number;
  moves: number;
  crashes: number;
  vertices: SimulationVertex[];
  triangles: [number, number, number][];
};

let loading = $state(false);
let error = $state('');
let mesh = $state<SimulationMesh | null>(null);

const closeButton = iconButtonRecipe({ size: 'md' });

function formatTime(seconds: number): string {
  return `${seconds.toFixed(1)} s`;
}

function points(triangle: [number, number, number]): string {
  if (!mesh) return '';
  return triangle
    .map(index => mesh?.vertices[index])
    .map(vertex => (vertex ? `${vertex.x},${vertex.y}` : ''))
    .join(' ');
}

// One read per opening, and one more per Refresh: the document may have changed while the window
// stayed open, so a stale mesh beside a live document is never shown. Each read stamps a
// generation, so a slower earlier answer can never overwrite a later one.
let generation = 0;

async function readSimulation() {
  const mine = ++generation;
  loading = true;
  error = '';
  try {
    const answer = await invoke<SimulationMesh>('cam_simulation');
    if (mine !== generation) return;
    mesh = answer;
  } catch (e) {
    if (mine !== generation) return;
    const refusal = normalizeCommandRefusal(e);
    error = `${refusal.code}: ${refusal.message}`;
    mesh = null;
  } finally {
    if (mine === generation) loading = false;
  }
}

$effect(() => {
  if (workbenchState.simulationOpen) {
    mesh = null;
    error = '';
    void readSimulation();
  }
});

function handleKeydown(ev: KeyboardEvent) {
  if (!workbenchState.simulationOpen) return;
  if (ev.code === 'Escape') {
    ev.preventDefault();
    closeSimulation();
  }
}

const overlay = css({
  position: 'fixed',
  inset: '0',
  zIndex: '100',
  display: 'grid',
  placeItems: 'center',
  bg: 'rgba(8,10,14,.45)'
});
const dialog = css({
  w: 'min(900px, calc(100vw - 48px))',
  h: 'min(680px, calc(100vh - 48px))',
  maxW: 'calc(100vw - 48px)',
  maxH: 'calc(100vh - 48px)',
  bg: 'panel',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  borderRadius: 'panel',
  boxShadow: 'float',
  display: 'flex',
  flexDirection: 'column',
  overflow: 'hidden',
  color: 'text',
  fontFamily: 'sans',
  textStyle: 'body'
});
const titlebar = css({
  display: 'flex',
  alignItems: 'center',
  gap: '10px',
  pl: '16px',
  pr: '12px',
  borderBottomWidth: '1px',
  borderBottomStyle: 'solid',
  borderColor: 'hairline'
});
const mark = css({
  w: '22px',
  h: '22px',
  borderRadius: '5px',
  bg: 'cutSoft',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'cut/28',
  display: 'grid',
  placeItems: 'center',
  color: 'cut',
  flex: 'none'
});
const title = css({ m: '0', textStyle: 'title', color: 'textHi' });
const count = css({
  fontSize: '11px',
  textStyle: 'mono',
  color: 'textDim',
  px: '7px',
  py: '2px',
  borderRadius: 'full',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'hairline',
  bg: 'app'
});
const spacer = css({ flex: '1' });
const body = css({
  flex: '1',
  minH: '0',
  display: 'flex',
  flexDirection: 'column',
  gap: '8px',
  p: '16px',
  bg: 'app'
});
const stats = css({
  m: '0',
  textStyle: 'small',
  color: 'textDim',
  whiteSpace: 'nowrap'
});
const message = css({ m: '0', textStyle: 'small', color: 'textDim' });
const refusal = css({ m: '0', textStyle: 'small', color: 'danger' });
const canvas = css({
  flex: '1',
  minH: '0',
  w: '100%',
  borderRadius: 'panel',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'hairline',
  bg: '#0d1117'
});
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.simulationOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeSimulation();
    }}
  >
    <div class={dialog} role="dialog" aria-label="3D simulation">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true"><Icon name="hud" /></span>
        <h2 class={title}>3D simulation</h2>
        {#if mesh}
          <span class={count}>
            {mesh.triangleCount} triangles · {formatTime(mesh.streamTimeS)}
          </span>
        {/if}
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Refresh simulation"
          onclick={() => void readSimulation()}
        >
          <Glyph name="refresh" />
        </button>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeSimulation}
        >
          <Glyph name="close" />
        </button>
      </div>
      <div class={body}>
        {#if loading}
          <p class={message}>Simulating…</p>
        {:else if error}
          <p class={refusal}>{error}</p>
        {:else if mesh}
          <p class={stats}>
            {mesh.moves} moves · {mesh.crashes} crashes · {formatTime(mesh.streamTimeS)}
          </p>
          <svg
            class={canvas}
            viewBox="0 0 800 600"
            preserveAspectRatio="xMidYMid meet"
            role="img"
            aria-label="Projected surface"
          >
            {#each mesh.triangles as triangle}
              <polygon points={points(triangle)} fill="#5b8def" opacity="0.35" />
            {/each}
          </svg>
        {/if}
      </div>
    </div>
  </div>
{/if}
