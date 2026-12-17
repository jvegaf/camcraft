<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Glyph, Icon } from '../atoms';
import {
  closeAbout,
  normalizeCommandRefusal,
  workbenchState
} from '../workbench/workbench.svelte';

// 149 T2 (S2 · G-UI-18): the About dialog. Both values are answered by the `app_info` command —
// the Tauri manifest's version, parsed from the manifest the backend embeds at build time, and
// `cam_model::DOCUMENT_SCHEMA` — so neither string is typed in this page. A refusal is shown
// verbatim instead of an empty row.

type AppInfo = { version: string; documentSchema: string };

let info = $state<AppInfo | null>(null);
let refusal = $state('');

$effect(() => {
  if (!workbenchState.aboutOpen) return;
  info = null;
  refusal = '';
  invoke<AppInfo>('app_info')
    .then(answer => {
      info = answer;
    })
    .catch(error => {
      refusal = normalizeCommandRefusal(error).message;
    });
});

function handleKeydown(event: KeyboardEvent) {
  if (!workbenchState.aboutOpen) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    closeAbout();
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
  w: 'min(380px, calc(100vw - 48px))',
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
const rows = css({
  m: '0',
  px: '16px',
  py: '14px',
  display: 'grid',
  gap: '10px'
});
const row = css({
  display: 'grid',
  gridTemplateColumns: '130px 1fr',
  gap: '10px',
  alignItems: 'baseline'
});
const term = css({ textStyle: 'small', color: 'textDim' });
const value = css({
  m: '0',
  fontFamily: 'mono',
  fontSize: '12px',
  color: 'textHi',
  overflowWrap: 'anywhere'
});
const message = css({
  m: '0',
  px: '16px',
  py: '14px',
  textStyle: 'small',
  color: 'danger'
});
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.aboutOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeAbout();
    }}
  >
    <div class={dialog} role="dialog" aria-label="About">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="info" />
        </span>
        <h2 class={title}>About Camcraft</h2>
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeAbout}
        >
          <Glyph name="close" />
        </button>
      </div>
      {#if info}
        <dl class={rows}>
          <div class={row}>
            <dt class={term}>Version</dt>
            <dd class={value} data-testid="about-version">{info.version}</dd>
          </div>
          <div class={row}>
            <dt class={term}>Document schema</dt>
            <dd class={value} data-testid="about-schema">
              {info.documentSchema}
            </dd>
          </div>
        </dl>
      {:else if refusal}
        <p class={message} role="alert">{refusal}</p>
      {/if}
    </div>
  </div>
{/if}
