<script lang="ts">
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Glyph, Icon } from '../atoms';
import Button from '../atoms/Button.svelte';
import {
  closeToolLibrary,
  workbenchState
} from '../workbench/workbench.svelte';
import type { ToolLibrarySource } from './ToolLibraryPanel.svelte';
import ToolLibraryPanel from './ToolLibraryPanel.svelte';

type ToolLibraryPanelApi = { save: () => Promise<boolean> };

type Props = {
  /**
   * Injectable library source forwarded to the panel (041 S10). Absent = real Tauri commands.
   */
  source?: ToolLibrarySource;
};

let { source }: Props = $props();

let panel: ToolLibraryPanelApi | undefined = $state();
let error = $state('');
let notice = $state('');
let toolCount = $state<number | null>(null);
let query = $state('');

const closeButton = iconButtonRecipe({ size: 'md' });

let searchInput: HTMLInputElement | undefined = $state();

function handleKeydown(ev: KeyboardEvent) {
  if (!workbenchState.toolLibraryOpen) return;
  if (ev.code === 'Escape') {
    ev.preventDefault();
    closeToolLibrary();
  }
  if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === 'f') {
    ev.preventDefault();
    searchInput?.focus();
    searchInput?.select();
  }
}

async function saveAndClose() {
  error = '';
  if (panel) {
    const saved = await panel.save();
    if (saved === false) return;
  }
  closeToolLibrary();
}

$effect(() => {
  if (workbenchState.toolLibraryOpen) {
    error = '';
    notice = '';
    toolCount = null;
  }
});

const overlay = css({
  position: 'fixed',
  inset: '0',
  zIndex: '100',
  display: 'grid',
  placeItems: 'center',
  bg: 'rgba(8,10,14,.45)'
});
const dialog = css({
  w: 'min(1328px, calc(100vw - 48px))',
  h: 'min(812px, calc(100vh - 48px))',
  maxW: 'calc(100vw - 48px)',
  maxH: 'calc(100vh - 48px)',
  bg: 'panel',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  borderRadius: 'dialog',
  boxShadow: '0 1px 0 rgba(255,255,255,.03), 0 16px 48px rgba(0,0,0,.5)',
  display: 'grid',
  gridTemplateRows: '52px 1fr 56px',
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
  borderBottomWidth: '1px',
  borderBottomStyle: 'solid',
  borderColor: 'hairline'
});
const search = css({
  ml: 'auto',
  w: '240px',
  h: '30px',
  borderRadius: '6px',
  bg: 'app',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  display: 'flex',
  alignItems: 'center',
  gap: '8px',
  px: '10px',
  color: 'textDim',
  fontSize: '12px'
});
const searchInputStyle = css({
  flex: '1',
  minW: '0',
  bg: 'transparent',
  border: '0',
  outline: 'none',
  color: 'text',
  fontSize: '12px',
  _placeholder: { color: 'textDim' }
});
const kbdHint = css({
  ml: 'auto',
  fontSize: '11px',
  textStyle: 'mono',
  color: 'textDim',
  px: '5px',
  py: '1px',
  borderRadius: '3px',
  bg: 'raised',
  borderWidth: '1px',
  borderStyle: 'solid',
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
  minH: '0',
  minW: '0',
  overflow: 'hidden',
  display: 'flex',
  flexDirection: 'column'
});
const footer = css({
  display: 'flex',
  alignItems: 'center',
  gap: '10px',
  px: '16px',
  borderTopWidth: '1px',
  borderTopStyle: 'solid',
  borderColor: 'hairline',
  bg: 'app/50'
});
const footerStatus = css({
  flex: '1',
  minW: '0',
  display: 'flex',
  alignItems: 'center',
  overflow: 'hidden'
});
const errorText = css({
  m: '0',
  textStyle: 'small',
  color: 'danger',
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  whiteSpace: 'nowrap'
});
const noticeText = css({
  m: '0',
  textStyle: 'small',
  color: 'textDim',
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  whiteSpace: 'nowrap'
});
const hint = css({ m: '0', textStyle: 'small', color: 'textDim' });
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.toolLibraryOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeToolLibrary();
    }}
  >
    <div class={dialog} role="dialog" aria-label="Tool library">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="tool-library" />
        </span>
        <h2 class={title}>Tool library</h2>
        {#if toolCount !== null}
          <span class={count}>{toolCount} tools</span>
        {/if}
        <label class={search}>
          <Icon name="search" />
          <input
            bind:this={searchInput}
            bind:value={query}
            class={searchInputStyle}
            type="search"
            aria-label="Search tools"
            placeholder="Search tools, number, diameter…"
          />
          <span class={kbdHint} aria-hidden="true">⌘F</span>
        </label>
        <div class={css({ display: 'flex', gap: '2px', ml: '4px', pl: '8px', borderLeftWidth: '1px', borderLeftStyle: 'solid', borderColor: 'hairline' })}>
          <button
            type="button"
            class={closeButton}
            aria-label="Close"
            onclick={closeToolLibrary}
          >
            <Glyph name="close" />
          </button>
        </div>
      </div>

      <div class={body}>
        <ToolLibraryPanel
          bind:this={panel}
          {query}
          {source}
          ontoolcount={count => {
            toolCount = count;
          }}
          onerror={message => {
            error = message;
            notice = '';
          }}
          onnotice={message => {
            notice = message;
            error = '';
          }}
        />
      </div>

      <div class={footer}>
        <p class={hint}>Library · Machine</p>
        <div class={footerStatus}>
          {#if error}
            <p class={errorText} aria-live="assertive">{error}</p>
          {:else if notice}
            <p class={noticeText} aria-live="polite">{notice}</p>
          {/if}
        </div>
        <Button onclick={closeToolLibrary}>Close</Button>
        <Button variant="primary" onclick={saveAndClose}>Save changes</Button>
      </div>
    </div>
  </div>
{/if}
