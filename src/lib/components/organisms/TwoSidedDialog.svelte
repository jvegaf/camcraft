<script lang="ts">
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Glyph, Icon } from '../atoms';
import {
  addAlignmentFrame,
  closeTwoSided,
  mirrorLayerX,
  refreshCamContext,
  workbenchState
} from '../workbench/workbench.svelte';

// 154 T6 (S6, gap B5): the 2-Sided dialog. FlatCAM's two-sided flow starts with a symmetric
// 4-hole alignment frame (±25, ±20 mm, Ø0.3 mm) on the drill layer and reflects the chosen layers'
// geometry in X about x = 0 so the bottom side lines up when the board is turned over. Both actions
// go through the backend's own geometry commands; every answer installs the returned document
// status and a refusal keeps its own code and message through `normalizeCommandRefusal`.
const DEFAULT_FRAME_X = 25;
const DEFAULT_FRAME_Y = 20;
const DEFAULT_DRILL_DIAMETER = 0.3;
const ALL_LAYERS = '__all__';

let halfWidth = $state(DEFAULT_FRAME_X);
let halfHeight = $state(DEFAULT_FRAME_Y);
let diameter = $state(DEFAULT_DRILL_DIAMETER);
let frameLayerId = $state('');
let mirrorTarget = $state(ALL_LAYERS);
let defaultsApplied = $state(false);
let pending = $state(false);

function isPositiveFinite(raw: unknown): boolean {
  if (typeof raw !== 'number' && typeof raw !== 'string') return false;
  const text = raw.toString().trim();
  const value = Number(text);
  return text !== '' && Number.isFinite(value) && value > 0;
}

async function runPending(action: () => Promise<boolean>) {
  if (pending) return;
  pending = true;
  try {
    await action();
  } finally {
    pending = false;
  }
}

const drillLayerId = $derived(
  workbenchState.browserSources.find(layer => layer.role === 'drill')?.id ??
    null
);
const cornersText = $derived(
  `(${-Number(halfWidth)}, ${Number(halfHeight)}), (${Number(halfWidth)}, ${Number(halfHeight)}), (${-Number(halfWidth)}, ${-Number(halfHeight)}), (${Number(halfWidth)}, ${-Number(halfHeight)})`
);
const frameValid = $derived(
  isPositiveFinite(halfWidth) &&
    isPositiveFinite(halfHeight) &&
    isPositiveFinite(diameter) &&
    frameLayerId !== ''
);

// Only the open flag triggers the read: `refreshCamContext` replaces `browserSources`, so an
// effect that reads the rows would re-read on every answer without ever settling.
$effect(() => {
  if (!workbenchState.twoSidedOpen) return;
  void refreshCamContext();
});

$effect(() => {
  if (!workbenchState.twoSidedOpen) {
    defaultsApplied = false;
    return;
  }
  const rows = workbenchState.browserSources;
  if (rows.length === 0) return;
  const drill = drillLayerId;
  if (!defaultsApplied) {
    frameLayerId = drill ?? rows[0].id;
    mirrorTarget = drill ?? ALL_LAYERS;
    defaultsApplied = true;
  } else {
    if (frameLayerId !== '' && !rows.some(layer => layer.id === frameLayerId)) {
      frameLayerId = drill ?? rows[0].id;
    }
    if (
      mirrorTarget !== ALL_LAYERS &&
      !rows.some(layer => layer.id === mirrorTarget)
    ) {
      mirrorTarget = drill ?? ALL_LAYERS;
    }
  }
});

function handleKeydown(event: KeyboardEvent) {
  if (!workbenchState.twoSidedOpen) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    closeTwoSided();
  }
}

function handleFrame() {
  void runPending(() =>
    addAlignmentFrame({
      layerId: frameLayerId,
      x: Number(halfWidth),
      y: Number(halfHeight),
      diameter: Number(diameter)
    })
  );
}

function handleMirror() {
  const layerIds =
    mirrorTarget === ALL_LAYERS
      ? workbenchState.browserSources.map(layer => layer.id)
      : [mirrorTarget];
  void runPending(() => mirrorLayerX(layerIds));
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
  w: 'min(560px, calc(100vw - 48px))',
  maxW: 'calc(100vw - 48px)',
  maxH: 'min(600px, calc(100vh - 48px))',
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
  textStyle: 'body',
  _motionReduce: {
    '& *': { transition: 'none', animation: 'none' }
  }
});
const titlebar = css({
  display: 'flex',
  alignItems: 'center',
  gap: '10px',
  pl: '16px',
  pr: '12px',
  py: '10px',
  borderBottomWidth: '1px',
  borderBottomStyle: 'solid',
  borderColor: 'hairline',
  flex: 'none'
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
const spacer = css({ flex: '1' });
const closeButton = iconButtonRecipe({ size: 'md' });
const body = css({
  p: '16px',
  overflow: 'auto',
  minH: '0',
  display: 'grid',
  gap: '16px'
});
const section = css({
  display: 'grid',
  gap: '10px',
  p: '12px',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'hairline',
  borderRadius: 'control',
  bg: 'raised/20'
});
const sectionTitle = css({
  m: '0',
  textStyle: 'small',
  color: 'textHi',
  fontWeight: '600'
});
const fields = css({
  display: 'grid',
  gridTemplateColumns: 'repeat(3, minmax(0, 1fr))',
  gap: '10px'
});
const field = css({
  display: 'flex',
  flexDirection: 'column',
  gap: '4px',
  minW: '0'
});
const fieldLabel = css({ textStyle: 'small', color: 'textDim' });
const input = css({
  w: '100%',
  h: '30px',
  px: '8px',
  borderRadius: 'panel',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  bg: 'canvas',
  color: 'textHi',
  fontFamily: 'mono',
  fontSize: '12px',
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const hint = css({
  m: '0',
  fontFamily: 'mono',
  fontSize: '11px',
  color: 'textDim'
});
const action = css({
  justifySelf: 'start',
  h: '32px',
  px: '12px',
  borderRadius: 'control',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  bg: 'raised',
  color: 'textHi',
  textStyle: 'small',
  cursor: 'pointer',
  _hover: { borderColor: 'sel' },
  _disabled: {
    opacity: '0.4',
    cursor: 'default',
    _hover: { borderColor: 'border' }
  },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const empty = css({
  m: '0',
  textStyle: 'small',
  color: 'textOff'
});
const invalidText = css({
  m: '0',
  textStyle: 'small',
  color: 'danger'
});
const refusalText = css({
  m: '0',
  px: '16px',
  py: '12px',
  textStyle: 'small',
  color: 'danger',
  borderTopWidth: '1px',
  borderTopStyle: 'solid',
  borderColor: 'hairline'
});
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.twoSidedOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeTwoSided();
    }}
  >
    <div class={dialog} role="dialog" aria-label="2-Sided">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="origin" />
        </span>
        <h2 class={title}>2-Sided</h2>
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeTwoSided}
        >
          <Glyph name="close" />
        </button>
      </div>
      <div class={body}>
        {#if !workbenchState.document}
          <p class={empty} data-testid="two-sided-empty">
            No document is open. Open a board or project to create an alignment frame or reflect
            geometry.
          </p>
        {/if}
        <section class={section} aria-label="Alignment frame">
          <h3 class={sectionTitle}>Alignment frame</h3>
          <div class={fields}>
            <label class={field}>
              <span class={fieldLabel}>Frame X (mm)</span>
              <input
                class={input}
                type="number"
                step="0.1"
                bind:value={halfWidth}
              />
            </label>
            <label class={field}>
              <span class={fieldLabel}>Frame Y (mm)</span>
              <input
                class={input}
                type="number"
                step="0.1"
                bind:value={halfHeight}
              />
            </label>
            <label class={field}>
              <span class={fieldLabel}>Drill diameter (mm)</span>
              <input
                class={input}
                type="number"
                step="0.01"
                bind:value={diameter}
              />
            </label>
          </div>
          <label class={field}>
            <span class={fieldLabel}>Frame layer</span>
            <select
              class={input}
              value={frameLayerId}
              onchange={event => (frameLayerId = event.currentTarget.value)}
              disabled={!workbenchState.document ||
                workbenchState.browserSources.length === 0}
            >
              {#each workbenchState.browserSources as layer (layer.id)}
                <option value={layer.id}>
                  {layer.name?.trim() ? `${layer.name} (${layer.id})` : layer.id}
                </option>
              {/each}
            </select>
          </label>
          <p class={hint}>{cornersText}</p>
          {#if !frameValid && workbenchState.document}
            <p class={invalidText} data-testid="two-sided-frame-invalid">
              Frame X, Frame Y, and drill diameter must be positive numbers.
            </p>
          {/if}
          <button
            type="button"
            class={action}
            disabled={!workbenchState.document || !frameValid || pending}
            onclick={handleFrame}
          >
            Create alignment frame
          </button>
        </section>
        <section class={section} aria-label="Reflect in X">
          <h3 class={sectionTitle}>Reflect in X</h3>
          <label class={field}>
            <span class={fieldLabel}>Layers to reflect in X</span>
            <select
              class={input}
              value={mirrorTarget}
              onchange={event => (mirrorTarget = event.currentTarget.value)}
              disabled={!workbenchState.document ||
                workbenchState.browserSources.length === 0}
            >
              {#if drillLayerId}
                <option value={drillLayerId}>
                  {workbenchState.browserSources.find(layer => layer.id === drillLayerId)
                    ?.name?.trim() || drillLayerId} ({drillLayerId})
                </option>
              {/if}
              {#each workbenchState.browserSources as layer (layer.id)}
                {#if layer.id !== drillLayerId}
                  <option value={layer.id}>
                    {layer.name?.trim() ? `${layer.name} (${layer.id})` : layer.id}
                  </option>
                {/if}
              {/each}
              <option value={ALL_LAYERS}>All layers</option>
            </select>
          </label>
          <p class={hint}>Mirror about x = 0 as one undoable step</p>
          <button
            type="button"
            class={action}
            disabled={!workbenchState.document || pending}
            onclick={handleMirror}
          >
            Reflect in X
          </button>
        </section>
      </div>
      {#if workbenchState.twoSidedRefusal}
        <p class={refusalText} role="alert" data-testid="two-sided-refusal">
          {workbenchState.twoSidedRefusal.code}: {workbenchState.twoSidedRefusal.message}
        </p>
      {/if}
    </div>
  </div>
{/if}
