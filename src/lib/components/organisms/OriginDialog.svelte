<script lang="ts">
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Glyph, Icon } from '../atoms';
import {
  closeOrigin,
  ORIGIN_CORNERS,
  originLabel,
  refreshCamContext,
  setBoardOrigin,
  workbenchState
} from '../workbench/workbench.svelte';

// 154 T3 (S4, gap B3): the Origin dialog. It shows the `setupOrigin` published by `cam_context`
// and sets one of the three corners through `board_set_origin`, one undoable step. The document
// status and re-read `cam_context` are the answer; a refusal keeps its own code and message through
// `normalizeCommandRefusal` and is shown in the dialog and on the status bar.

$effect(() => {
  if (!workbenchState.originOpen) return;
  void refreshCamContext();
});

function handleKeydown(event: KeyboardEvent) {
  if (!workbenchState.originOpen) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    closeOrigin();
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
  w: 'min(440px, calc(100vw - 48px))',
  maxW: 'calc(100vw - 48px)',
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
const spacer = css({ flex: '1' });
const closeButton = iconButtonRecipe({ size: 'md' });
const body = css({
  p: '16px',
  display: 'grid',
  gap: '14px'
});
const current = css({
  display: 'flex',
  alignItems: 'baseline',
  gap: '8px',
  fontSize: '12px',
  color: 'textDim'
});
const currentValue = css({
  fontFamily: 'mono',
  color: 'textHi',
  fontWeight: '600'
});
const wireValue = css({
  fontFamily: 'mono',
  fontSize: '11px',
  color: 'textOff'
});
const fieldLabel = css({ textStyle: 'small', color: 'textDim' });
const corners = css({ display: 'grid', gap: '8px' });
const corner = css({
  h: '34px',
  px: '12px',
  borderRadius: 'control',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  bg: 'raised',
  color: 'text',
  textStyle: 'small',
  textAlign: 'left',
  cursor: 'pointer',
  _hover: { borderColor: 'sel', color: 'textHi' },
  _disabled: {
    opacity: '0.4',
    cursor: 'default',
    _hover: { borderColor: 'border', color: 'text' }
  },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const cornerActive = css({
  borderColor: 'sel',
  bg: 'selSoft',
  color: 'textHi'
});
const empty = css({
  m: '0',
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

{#if workbenchState.originOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeOrigin();
    }}
  >
    <div class={dialog} role="dialog" aria-label="Origin">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="origin" />
        </span>
        <h2 class={title}>Setup origin</h2>
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeOrigin}
        >
          <Glyph name="close" />
        </button>
      </div>
      <div class={body}>
        {#if !workbenchState.document}
          <p class={empty} data-testid="origin-empty">
            No document is open. Open a board or project to set its setup origin.
          </p>
        {:else}
          <div class={current}>
            <span>Current origin:</span>
            <span class={currentValue} data-testid="origin-current">
              {originLabel(workbenchState.setupOrigin)}
            </span>
            {#if workbenchState.setupOrigin}
              <span class={wireValue}>{workbenchState.setupOrigin}</span>
            {/if}
          </div>
        {/if}
        <span class={fieldLabel}>Machine XY origin corner</span>
        <div class={corners} role="group" aria-label="Origin corners">
          {#each ORIGIN_CORNERS as option (option.corner)}
            <button
              type="button"
              class={`${corner} ${workbenchState.setupOrigin === option.corner ? cornerActive : ''}`}
              aria-pressed={workbenchState.setupOrigin === option.corner}
              disabled={!workbenchState.document}
              onclick={() => void setBoardOrigin(option.corner)}
            >
              {option.label}
            </button>
          {/each}
        </div>
      </div>
      {#if workbenchState.originRefusal}
        <p class={refusalText} role="alert" data-testid="origin-refusal">
          {workbenchState.originRefusal.code}: {workbenchState.originRefusal.message}
        </p>
      {/if}
    </div>
  </div>
{/if}
