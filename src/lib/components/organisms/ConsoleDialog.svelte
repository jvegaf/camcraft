<script module lang="ts">
// The words of the cam-cli script command table in
// `src-tauri/crates/cam-cli/src/script.rs` (`COMMANDS`), which the engine dispatches and prints in
// its unknown-command refusal. Kept here as one list so the console help is derived from it rather
// than a second hand-copied string; when the table grows, update this list with it.
export const SCRIPT_COMMANDS = [
  'open',
  'import',
  'isolate',
  'ncc',
  'drill',
  'cutout',
  'export',
  'validate',
  'save',
  'sheet',
  'part',
  'parts',
  'cutlist'
] as const;
</script>

<script lang="ts">
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Button, Glyph, Icon } from '../atoms';
import {
  clearConsole,
  closeConsole,
  runConsoleScript,
  workbenchState
} from '../workbench/workbench.svelte';

// 154 T7 (S7, gap B6): the command console, FlatCAM's TCL Shell equivalent. The operator types
// cam-cli script lines over the open document and every run is logged with the text it sent and
// the engine's report or refusal. `script_run_inline` is one transaction over the open document,
// so the store owns the command and the refresh; this dialog only owns the input and the view.
const NO_DOCUMENT_REASON =
  'No document is open. Open a board or project to run script lines on.';
const scriptCommandsHelp = SCRIPT_COMMANDS.join(', ');

let scriptText = $state('');
let running = $state(false);
let logElement = $state<HTMLDivElement>();

const hasDocument = $derived(workbenchState.document !== null);
const canRun = $derived(hasDocument && scriptText.trim() !== '' && !running);

$effect(() => {
  // Follow new entries, not the open flag: the log is kept across opens for the session.
  const entries = workbenchState.consoleEntries;
  if (entries.length > 0 && logElement) {
    logElement.scrollTop = logElement.scrollHeight;
  }
});

function handleKeydown(event: KeyboardEvent) {
  if (!workbenchState.consoleOpen) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    closeConsole();
  }
}

function handleTextareaKeydown(event: KeyboardEvent) {
  if (event.ctrlKey && event.key === 'Enter') {
    event.preventDefault();
    void handleRun();
  }
}

async function handleRun() {
  if (!canRun) return;
  const text = scriptText;
  running = true;
  try {
    if (await runConsoleScript(text)) scriptText = '';
  } finally {
    running = false;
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
  w: 'min(680px, calc(100vw - 48px))',
  maxW: 'calc(100vw - 48px)',
  maxH: 'min(620px, calc(100vh - 48px))',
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
  display: 'grid',
  gap: '12px',
  minH: '0',
  overflow: 'hidden'
});
const noDocument = css({
  m: '0',
  px: '12px',
  py: '8px',
  borderRadius: 'control',
  bg: 'raised',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  textStyle: 'small',
  color: 'textDim'
});
const log = css({
  flex: '1',
  minH: '220px',
  maxH: '340px',
  overflow: 'auto',
  p: '12px',
  borderRadius: 'control',
  bg: 'canvas',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  display: 'grid',
  alignContent: 'start',
  gap: '10px',
  fontFamily: 'mono',
  fontSize: '12px'
});
const help = css({ display: 'grid', gap: '6px', color: 'textOff' });
const helpTitle = css({
  m: '0',
  textStyle: 'small',
  color: 'textHi',
  fontWeight: '600'
});
const helpText = css({ m: '0', lineHeight: '1.6', color: 'textDim' });
const helpHint = css({ m: '0', fontSize: '11px' });
const entry = css({
  display: 'grid',
  gap: '4px',
  pb: '10px',
  borderBottomWidth: '1px',
  borderBottomStyle: 'solid',
  borderColor: 'hairline',
  '&:last-child': { borderBottom: 'none', pb: '0' }
});
const entryCommand = css({ color: 'textHi', fontWeight: '600' });
const entryOutput = css({
  m: '0',
  whiteSpace: 'pre-wrap',
  wordBreak: 'break-word',
  color: 'textDim',
  '&[data-ok="false"]': { color: 'danger' }
});
const composer = css({ display: 'grid', gap: '6px' });
const fieldLabel = css({ textStyle: 'small', color: 'textDim' });
const input = css({
  w: '100%',
  minH: '86px',
  p: '8px',
  borderRadius: 'panel',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  bg: 'canvas',
  color: 'textHi',
  fontFamily: 'mono',
  fontSize: '12px',
  resize: 'vertical',
  _placeholder: { color: 'textOff' },
  _disabled: { opacity: '0.5', cursor: 'default' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const actions = css({ display: 'flex', alignItems: 'center', gap: '8px' });
const hint = css({ fontSize: '11px', color: 'textOff' });
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.consoleOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeConsole();
    }}
  >
    <div class={dialog} role="dialog" aria-label="Console">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="code" />
        </span>
        <h2 class={title}>Command console</h2>
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeConsole}
        >
          <Glyph name="close" />
        </button>
      </div>
      <div class={body}>
        {#if !hasDocument}
          <p class={noDocument} data-testid="console-no-document">
            {NO_DOCUMENT_REASON}
          </p>
        {/if}
        <div
          class={log}
          role="log"
          aria-label="Command log"
          data-testid="console-log"
          bind:this={logElement}
        >
          {#if workbenchState.consoleEntries.length === 0}
            <div class={help} data-testid="console-help">
              <p class={helpTitle}>cam-cli script commands</p>
              <p class={helpText}>{scriptCommandsHelp}</p>
              <p class={helpHint}>
                One command per line; # comments; Ctrl+Enter runs.
              </p>
            </div>
          {:else}
            {#each workbenchState.consoleEntries as line, index (index)}
              <div class={entry} data-testid="console-entry">
                <div class={entryCommand}>{line.text}</div>
                <pre class={entryOutput} data-ok={line.ok}>{line.output}</pre>
              </div>
            {/each}
          {/if}
        </div>
        <div class={composer}>
          <label class={fieldLabel} for="console-script-text">Script text</label>
          <textarea
            id="console-script-text"
            class={input}
            aria-label="Script text"
            data-testid="console-textarea"
            placeholder="validate"
            bind:value={scriptText}
            onkeydown={handleTextareaKeydown}
            disabled={!hasDocument || running}
          ></textarea>
          <div class={actions}>
            <Button size="sm" disabled={!canRun} onclick={() => void handleRun()}>
              Run
            </Button>
            <Button
              size="sm"
              disabled={workbenchState.consoleEntries.length === 0}
              onclick={clearConsole}
            >
              Clear log
            </Button>
            <span class={spacer}></span>
            <span class={hint}>Ctrl+Enter runs</span>
          </div>
        </div>
      </div>
    </div>
  </div>
{/if}
