<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Glyph, Icon } from '../atoms';
import Button from '../atoms/Button.svelte';
import {
  closeProgram,
  normalizeCommandRefusal,
  workbenchState
} from '../workbench/workbench.svelte';

// O20, S15 (G-JOB-17): the code editor window. It shows the open document's G-code by reading it
// through the real `cam_program` command — the same command `cam_program_write` emits its file
// from — so what the operator reads is what the export writes, not a second rendering of it.
//
// The command is invoked when the window opens, and again on the Refresh press: the document may
// have changed while the window stayed open, and a stale program beside a live job is worse than
// no program. A refusal is the command's own, repeated on the status line and in the window; no
// program text is invented here.
type ProgramText = {
  schema: string;
  text: string;
  lines: number;
  blocks: number;
  totalTimeS: number;
  travelMm: number;
  cutMm: number;
};

let loading = $state(false);
let error = $state('');
let program = $state<ProgramText | null>(null);

const closeButton = iconButtonRecipe({ size: 'md' });

function handleKeydown(ev: KeyboardEvent) {
  if (!workbenchState.programOpen) return;
  if (ev.code === 'Escape') {
    ev.preventDefault();
    closeProgram();
  }
}

// R4-004: each read is stamped with a generation, so an older in-flight read can never overwrite
// a newer one — only the latest read the operator asked for lands.
let generation = 0;

async function readProgram() {
  const mine = ++generation;
  loading = true;
  error = '';
  try {
    // The post path the settings remembered is the one the export flow stores, so the editor reads
    // the dialect the operator last exported with. Without one, the command answers with its own
    // refusal (`post_not_selected`) and the window says so instead of picking a dialect itself.
    const settings = await invoke<{ postProcessorPath?: string | null }>(
      'get_settings'
    );
    const read = await invoke<ProgramText>('cam_program', {
      request: { postPath: settings.postProcessorPath ?? null }
    });
    if (mine !== generation) return;
    program = read;
  } catch (e) {
    if (mine !== generation) return;
    const refusal = normalizeCommandRefusal(e);
    error = `${refusal.code}: ${refusal.message}`;
    program = null;
  } finally {
    if (mine === generation) loading = false;
  }
}

// Opening reads fresh — and only opening does (R3-003 + R4-002): whatever the previous session of
// the window left on screen (old G-code, or an old refusal) is cleared here, so reopening
// re-invokes `cam_program` and replaces what is shown instead of replaying it. `Refresh` re-reads
// within a session through the same command.
$effect(() => {
  if (workbenchState.programOpen) {
    program = null;
    error = '';
    void readProgram();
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
  w: 'min(1000px, calc(100vw - 48px))',
  h: 'min(760px, calc(100vh - 48px))',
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
const stats = css({
  m: '0',
  textStyle: 'small',
  color: 'textDim',
  whiteSpace: 'nowrap'
});
const body = css({
  minH: '0',
  minW: '0',
  overflow: 'hidden',
  display: 'flex',
  flexDirection: 'column'
});
const editor = css({
  flex: '1',
  minH: '0',
  overflow: 'auto',
  m: '0',
  p: '16px',
  bg: 'app',
  fontFamily: 'mono',
  textStyle: 'mono',
  fontSize: '12px',
  lineHeight: '1.5',
  color: 'text',
  whiteSpace: 'pre'
});
const message = css({
  m: '0',
  p: '16px',
  textStyle: 'small',
  color: 'textDim'
});
const footer = css({
  display: 'flex',
  alignItems: 'center',
  gap: '10px',
  px: '16px',
  py: '10px',
  borderTopWidth: '1px',
  borderTopStyle: 'solid',
  borderColor: 'hairline'
});
const hint = css({ m: '0', textStyle: 'small', color: 'textDim' });
const footerStatus = css({
  flex: '1',
  minW: '0'
});
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.programOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeProgram();
    }}
  >
    <div class={dialog} role="dialog" aria-label="Code editor">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="code" />
        </span>
        <h2 class={title}>Code editor</h2>
        {#if program}
          <span class={count}>{program.lines} lines · {program.blocks} blocks</span>
        {/if}
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Refresh program"
          onclick={() => void readProgram()}
        >
          <Glyph name="refresh" />
        </button>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeProgram}
        >
          <Glyph name="close" />
        </button>
      </div>

      <div class={body}>
        {#if program}
          <pre class={editor} data-testid="program-text">{program.text}</pre>
        {:else if loading}
          <p class={message} aria-live="polite">Reading the program…</p>
        {:else if error}
          <p class={message} aria-live="assertive">{error}</p>
        {:else}
          <p class={message} aria-live="polite">No program read yet.</p>
        {/if}
      </div>

      <div class={footer}>
        <p class={hint}>
          {#if program}
            Time {program.totalTimeS.toFixed(1)} s · Travel {program.travelMm.toFixed(1)} mm · Cut
            {program.cutMm.toFixed(1)} mm
          {:else}
            G-code · cam_program
          {/if}
        </p>
        <div class={footerStatus}></div>
        <Button onclick={closeProgram}>Close</Button>
      </div>
    </div>
  </div>
{/if}
