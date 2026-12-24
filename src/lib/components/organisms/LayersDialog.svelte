<script lang="ts">
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Glyph, Icon } from '../atoms';
import {
  closeLayers,
  refreshCamContext,
  renameLayer,
  setLayerColor,
  setLayerRole,
  setLayerSide,
  setLayerVisible,
  workbenchState
} from '../workbench/workbench.svelte';

// 154 T3 (S4, gap B3): the Layers dialog. It lists the open document's layers from `cam_context`
// and edits each property through the same commands the Browser's layer form uses; every write
// installs the returned document status and re-reads `cam_context`, so the rows shown are always
// what the backend published. Refusals are kept verbatim through `normalizeCommandRefusal`.

// The model's own serde vocabularies (`cam_model::LayerRole` / `cam_model::Side`, snake_case),
// mirroring the Browser's layer form so the dialog offers exactly what the commands can apply.
const LAYER_ROLES = [
  'copper_top',
  'copper_bottom',
  'copper_inner1',
  'copper_inner2',
  'mask',
  'silk',
  'outline',
  'drill',
  'keepout'
];
const LAYER_SIDES = ['top', 'bottom', 'both'];

/** The vocabulary plus the published value, so an absent or unknown value still shows it. */
function propertyOptions(
  vocabulary: string[],
  current: string | null
): string[] {
  if (current !== null && vocabulary.includes(current)) return vocabulary;
  return [current ?? '', ...vocabulary];
}

function displayName(name: string | null, fallback: string): string {
  return name?.trim() ? name : fallback;
}

$effect(() => {
  if (!workbenchState.layersOpen) return;
  void refreshCamContext();
});

function handleKeydown(event: KeyboardEvent) {
  if (!workbenchState.layersOpen) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    closeLayers();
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
  w: 'min(760px, calc(100vw - 48px))',
  maxW: 'calc(100vw - 48px)',
  maxH: 'min(560px, calc(100vh - 48px))',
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
  gap: '10px'
});
const tableHead = css({
  display: 'grid',
  gridTemplateColumns: '1.5fr 1fr 0.8fr 0.6fr 0.8fr 0.6fr',
  gap: '10px',
  px: '10px',
  textStyle: 'small',
  color: 'textDim'
});
const layerRow = css({
  display: 'grid',
  gridTemplateColumns: '1.5fr 1fr 0.8fr 0.6fr 0.8fr 0.6fr',
  gap: '10px',
  alignItems: 'end',
  px: '10px',
  py: '10px',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'hairline',
  borderRadius: 'control',
  background: 'raised/20'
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
  _placeholder: { color: 'textOff' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const visibleField = css({
  display: 'flex',
  alignItems: 'center',
  gap: '6px',
  h: '30px',
  fontSize: '12px',
  color: 'text',
  cursor: 'pointer'
});
const count = css({
  h: '30px',
  display: 'flex',
  alignItems: 'center',
  fontFamily: 'mono',
  fontSize: '12px',
  color: 'textDim'
});
const empty = css({
  m: '0',
  p: '16px',
  textStyle: 'small',
  color: 'textOff'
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

{#if workbenchState.layersOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeLayers();
    }}
  >
    <div class={dialog} role="dialog" aria-label="Layers">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="layers" />
        </span>
        <h2 class={title}>Layers</h2>
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeLayers}
        >
          <Glyph name="close" />
        </button>
      </div>
      <div class={body}>
        {#if !workbenchState.document}
          <p class={empty} data-testid="layers-empty">
            No document is open. Open a board or project to configure its layers.
          </p>
        {:else if workbenchState.browserLoad.status === 'error'}
          <p class={empty} role="alert">{workbenchState.browserLoad.message}</p>
        {:else if workbenchState.browserLoad.status === 'loading' || workbenchState.browserLoad.status === 'idle'}
          <p class={empty}>Loading layers from cam_context…</p>
        {:else if workbenchState.browserSources.length === 0}
          <p class={empty}>No layers reported by cam_context.</p>
        {:else}
          <div class={tableHead} aria-hidden="true">
            <span>Name</span>
            <span>Role</span>
            <span>Side</span>
            <span>Visible</span>
            <span>Color</span>
            <span>Entities</span>
          </div>
          <div role="list" aria-label="Document layers">
            {#each workbenchState.browserSources as item (item.id)}
              {@const display = displayName(item.name, item.id)}
              <div class={layerRow} role="listitem" data-layer-row={item.id}>
                <label class={field}>
                  <span class={fieldLabel}>Name</span>
                  <input
                    class={input}
                    type="text"
                    aria-label={`Name of ${display}`}
                    value={item.name ?? ''}
                    onchange={(event) =>
                      void renameLayer(item.id, event.currentTarget.value.trim())}
                  />
                </label>
                <label class={field}>
                  <span class={fieldLabel}>Role</span>
                  <select
                    class={input}
                    aria-label={`Role of ${display}`}
                    value={item.role ?? ''}
                    onchange={(event) =>
                      void setLayerRole(item.id, event.currentTarget.value)}
                  >
                    {#each propertyOptions(LAYER_ROLES, item.role) as option (option)}
                      <option value={option}>{option === '' ? '—' : option}</option>
                    {/each}
                  </select>
                </label>
                <label class={field}>
                  <span class={fieldLabel}>Side</span>
                  <select
                    class={input}
                    aria-label={`Side of ${display}`}
                    value={item.side ?? ''}
                    onchange={(event) =>
                      void setLayerSide(item.id, event.currentTarget.value)}
                  >
                    {#each propertyOptions(LAYER_SIDES, item.side) as option (option)}
                      <option value={option}>{option === '' ? '—' : option}</option>
                    {/each}
                  </select>
                </label>
                <label class={visibleField}>
                  <input
                    type="checkbox"
                    aria-label={`Visible of ${display}`}
                    checked={item.visible !== false}
                    onchange={(event) =>
                      void setLayerVisible(item.id, event.currentTarget.checked)}
                  />
                  <span>Show</span>
                </label>
                <label class={field}>
                  <span class={fieldLabel}>Color</span>
                  <input
                    class={input}
                    type="text"
                    spellcheck="false"
                    aria-label={`Color of ${display}`}
                    value={item.color ?? ''}
                    onchange={(event) =>
                      void setLayerColor(item.id, event.currentTarget.value.trim())}
                  />
                </label>
                <div
                  class={count}
                  aria-label={`${item.entityCount ?? 'Unknown'} geometry entities`}
                >
                  {item.entityCount ?? '—'}
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
      {#if workbenchState.layerRefusal}
        <p class={refusalText} role="alert" data-testid="layers-refusal">
          {workbenchState.layerRefusal.code}: {workbenchState.layerRefusal.message}
        </p>
      {/if}
    </div>
  </div>
{/if}
