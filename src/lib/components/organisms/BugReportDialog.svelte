<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Button, Glyph, Icon } from '../atoms';
import {
  closeBugReport,
  normalizeCommandRefusal,
  workbenchState
} from '../workbench/workbench.svelte';

// 149 T3 (S3 · G-UI-17): the bug report dialog. The version, the system and the log path are all
// answered by the `bug_report_info` command: the version from the Tauri manifest, the system from
// the Rust target, and the log path only when the panic log was actually written. Without one the
// text says so instead of printing a path that would lead nowhere. The opener plugin reaches the
// log's location when there is one; otherwise the composed text is there to select.

type BugReportInfo = {
  version: string;
  system: string;
  logPath: string | null;
};

let info = $state<BugReportInfo | null>(null);
let refusal = $state('');
let openerRefusal = $state('');

const NO_LOG = 'Log: no log has been written yet.';

let reportText = $derived(
  info === null
    ? ''
    : [
        `Camcraft ${info.version}`,
        `System: ${info.system}`,
        info.logPath === null ? NO_LOG : `Log: ${info.logPath}`
      ].join('\n')
);

$effect(() => {
  if (!workbenchState.bugReportOpen) return;
  info = null;
  refusal = '';
  openerRefusal = '';
  invoke<BugReportInfo>('bug_report_info')
    .then(answer => {
      info = answer;
    })
    .catch(error => {
      refusal = normalizeCommandRefusal(error).message;
    });
});

async function openLogLocation() {
  if (info?.logPath === null || info?.logPath === undefined) return;
  openerRefusal = '';
  try {
    await revealItemInDir(info.logPath);
  } catch (error) {
    openerRefusal = normalizeCommandRefusal(error).message;
  }
}

function handleKeydown(event: KeyboardEvent) {
  if (!workbenchState.bugReportOpen) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    closeBugReport();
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
  w: 'min(520px, calc(100vw - 48px))',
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
  m: '0',
  px: '16px',
  py: '14px',
  display: 'grid',
  gap: '12px'
});
const text = css({
  m: '0',
  p: '10px',
  bg: 'canvas',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  borderRadius: 'panel',
  fontFamily: 'mono',
  fontSize: '12px',
  color: 'textHi',
  whiteSpace: 'pre-wrap',
  overflowWrap: 'anywhere',
  userSelect: 'text'
});
const actions = css({
  display: 'flex',
  alignItems: 'center',
  gap: '10px',
  flexWrap: 'wrap'
});
const message = css({
  m: '0',
  px: '16px',
  py: '14px',
  textStyle: 'small',
  color: 'danger'
});
const hint = css({ m: '0', textStyle: 'small', color: 'textDim' });
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.bugReportOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeBugReport();
    }}
  >
    <div class={dialog} role="dialog" aria-label="Report a bug">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="info" />
        </span>
        <h2 class={title}>Report a bug</h2>
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeBugReport}
        >
          <Glyph name="close" />
        </button>
      </div>
      {#if info}
        <div class={body}>
          <pre class={text} data-testid="bug-report-text">{reportText}</pre>
          <div class={actions}>
            {#if info.logPath !== null}
              <Button size="sm" onclick={() => void openLogLocation()}>
                Open log location
              </Button>
            {:else}
              <p class={hint}>
                The log appears here after the first panic is written; until
                then there is no path to open.
              </p>
            {/if}
          </div>
          {#if openerRefusal}
            <p class={message} role="alert">{openerRefusal}</p>
          {/if}
        </div>
      {:else if refusal}
        <p class={message} role="alert">{refusal}</p>
      {/if}
    </div>
  </div>
{/if}
