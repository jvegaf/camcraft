<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { readThemePreference } from '$lib/ds/theme';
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

// 148 T2 (S4 · G-EXP-05): the post selector. The catalog the `list_posts` command answers — the
// crate's embedded dialects plus every `.pp` in the app's data dir, no path typed anywhere — is
// what the selector lists; choosing an entry validates it with `parse_post` through `select_post`
// **before** anything becomes current, and a refusal leaves the current post exactly as it was.
type PostEntry = { name: string; path: string; builtin: boolean };

// 148 T5 (S9 · G-EXP-11): the machining values the dialog remembers. They are ordinary stored
// settings (`SettingsDto.machining`), so the last used set is what a restart puts back and what
// this dialog writes when the operator changes one.
type MachiningSettings = {
  diameterMm?: number | null;
  feedMmPerMin?: number | null;
  plungeMmPerMin?: number | null;
  spindleRpm?: number | null;
};
type MachiningField =
  | 'diameterMm'
  | 'feedMmPerMin'
  | 'plungeMmPerMin'
  | 'spindleRpm';
type SettingsAnswer = {
  theme: string;
  postProcessorPath?: string | null;
  machining?: MachiningSettings | null;
};

const MACHINING_FIELDS: ReadonlyArray<{
  field: MachiningField;
  label: string;
}> = [
  { field: 'diameterMm', label: 'Tool diameter (mm)' },
  { field: 'feedMmPerMin', label: 'Feed rate (mm/min)' },
  { field: 'plungeMmPerMin', label: 'Plunge rate (mm/min)' },
  { field: 'spindleRpm', label: 'Spindle speed (rpm)' }
];
const EMPTY_MACHINING: Record<MachiningField, string> = {
  diameterMm: '',
  feedMmPerMin: '',
  plungeMmPerMin: '',
  spindleRpm: ''
};

let machining = $state<Record<MachiningField, string>>({ ...EMPTY_MACHINING });
let machiningError = $state('');

let posts = $state<PostEntry[]>([]);
let currentPost = $state<string | null>(null);
let previousPost = $state<string | null>(null);
let postError = $state('');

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
    const settings = await invoke<SettingsAnswer>('get_settings');
    const read = await invoke<ProgramText>('cam_program', {
      request: { postPath: settings.postProcessorPath ?? null }
    });
    if (mine !== generation) return;
    program = read;
    // The current post travels with the settings the read already fetched, so the selector shows
    // the dialect this text was emitted in without a second command.
    currentPost = settings.postProcessorPath ?? null;
    previousPost = currentPost;
    applyMachining(settings.machining ?? null);
  } catch (e) {
    if (mine !== generation) return;
    const refusal = normalizeCommandRefusal(e);
    error = `${refusal.code}: ${refusal.message}`;
    program = null;
  } finally {
    if (mine === generation) loading = false;
  }
}

// The stored machining set is the only source of the inputs: absence is an empty field, never a
// zero the operator did not write.
function applyMachining(stored: MachiningSettings | null) {
  machining = {
    diameterMm: stored?.diameterMm == null ? '' : String(stored.diameterMm),
    feedMmPerMin:
      stored?.feedMmPerMin == null ? '' : String(stored.feedMmPerMin),
    plungeMmPerMin:
      stored?.plungeMmPerMin == null ? '' : String(stored.plungeMmPerMin),
    spindleRpm: stored?.spindleRpm == null ? '' : String(stored.spindleRpm)
  };
}

/** One input as a stored number: blank is absence, anything else must be a real non-negative number. */
function machiningValue(raw: string, label: string): number | null {
  const trimmed = raw.trim();
  if (trimmed === '') return null;
  const value = Number(trimmed);
  if (!Number.isFinite(value) || value < 0) {
    throw new Error(`${label} must be a non-negative number.`);
  }
  return value;
}

// Write the whole set the dialog shows through the one settings command, so the value on screen
// after the answer is the value `settings.json` keeps.
//
// R4-001: `update_settings` requires `theme`, but this window is not the theme's owner. It sends
// the stored preference in effect at write time (`readThemePreference`), never the copy it saw
// when it opened and never the resolved palette: `system` and the default `dark` both render
// without the attribute, so deriving it from the DOM would rewrite a stored `system` as `dark`.
//
// Writes are serialized and stamped with a generation, like the program read above: an older
// in-flight answer is discarded instead of applied over a newer edit, and the failure path's
// refetch is discarded the same way so it cannot clobber what the operator is typing.
let machiningGeneration = 0;
let machiningWriteChain: Promise<void> = Promise.resolve();

async function persistMachining() {
  const mine = ++machiningGeneration;
  machiningError = '';
  let payload: MachiningSettings;
  try {
    payload = {
      diameterMm: machiningValue(machining.diameterMm, 'Tool diameter'),
      feedMmPerMin: machiningValue(machining.feedMmPerMin, 'Feed rate'),
      plungeMmPerMin: machiningValue(machining.plungeMmPerMin, 'Plunge rate'),
      spindleRpm: machiningValue(machining.spindleRpm, 'Spindle speed')
    };
  } catch (e) {
    machiningError = e instanceof Error ? e.message : String(e);
    return;
  }
  const write = machiningWriteChain.then(async () => {
    // A newer edit superseded this write before it ran: it is not worth a command.
    if (mine !== machiningGeneration) return;
    try {
      const saved = await invoke<SettingsAnswer>('update_settings', {
        settings: { theme: readThemePreference(), machining: payload }
      });
      if (mine !== machiningGeneration) return;
      applyMachining(saved.machining ?? null);
    } catch (e) {
      if (mine !== machiningGeneration) return;
      const refusal = normalizeCommandRefusal(e);
      machiningError = `${refusal.code}: ${refusal.message}`;
      // The write did not happen: put the stored set back so the inputs never show a value the
      // settings file does not hold. Only the latest write may do it: this refetch is as old as
      // the write that failed, so it never overwrites a newer edit.
      try {
        const stored = await invoke<SettingsAnswer>('get_settings');
        if (mine !== machiningGeneration) return;
        applyMachining(stored.machining ?? null);
      } catch {
        // Keep the last confirmed values; the refusal above is already the operator's answer.
      }
    }
  });
  machiningWriteChain = write.catch(() => undefined);
  await machiningWriteChain;
}

function onMachiningChange(field: MachiningField, value: string) {
  machining = { ...machining, [field]: value };
  void persistMachining();
}

// The catalog is a listing, not the program: its failure is said on its own line and never hides
// or replaces the program text, which the window can still read with a remembered post.
async function loadPosts() {
  try {
    const catalog = await invoke<{ schema: string; posts: PostEntry[] }>(
      'list_posts'
    );
    posts = catalog.posts;
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    postError = `${refusal.code}: ${refusal.message}`;
    posts = [];
  }
}

async function handlePostChange(event: Event) {
  const path = (event.currentTarget as HTMLSelectElement).value;
  if (!path || path === previousPost) return;
  try {
    const settings = await invoke<SettingsAnswer>('select_post', {
      request: { path }
    });
    postError = '';
    currentPost = settings.postProcessorPath ?? path;
    previousPost = currentPost;
    // The dialect changed, so what the editor shows is re-read through it.
    void readProgram();
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    postError = `${refusal.code}: ${refusal.message}`;
    // The command refused before storing anything, so the current post is unchanged and the
    // select goes back to it — the refusal names the file, the selection names the truth.
    currentPost = previousPost;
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
    // The selector starts blank until the settings answer names the current post: nothing is
    // preselected that this session has not confirmed.
    currentPost = null;
    previousPost = null;
    machining = { ...EMPTY_MACHINING };
    machiningError = '';
    void readProgram();
    // The catalog is re-read on every opening too: a `.pp` the operator copied into the data dir
    // while the window was closed appears the next time it opens.
    posts = [];
    postError = '';
    void loadPosts();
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
// 148 T7 (S13 · G-UI-01): the summary of a G-code file opened as a job. It sits above the
// document's program because it describes another file: opening a program never replaces the
// document, so both can be read side by side and neither is presented as the other.
const gcodeSummary = css({
  display: 'flex',
  alignItems: 'center',
  gap: '10px',
  px: '16px',
  py: '8px',
  borderBottomWidth: '1px',
  borderBottomStyle: 'solid',
  borderColor: 'hairline',
  bg: 'cutSoft'
});
const gcodeLabel = css({
  textStyle: 'small',
  color: 'cut',
  fontWeight: '600',
  flex: 'none'
});
const gcodePath = css({
  textStyle: 'mono',
  fontSize: '11px',
  color: 'text',
  minW: '0',
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  whiteSpace: 'nowrap'
});
const gcodeFigures = css({
  textStyle: 'small',
  color: 'textDim',
  whiteSpace: 'nowrap',
  ml: 'auto'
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
const picker = css({
  display: 'flex',
  alignItems: 'center',
  gap: '8px',
  minW: '0'
});
const pickerLabel = css({
  m: '0',
  textStyle: 'small',
  color: 'textDim',
  flex: 'none'
});
const pickerSelect = css({
  maxW: '280px',
  minW: '0',
  textStyle: 'small',
  color: 'text',
  bg: 'app',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'hairline',
  borderRadius: 'full',
  px: '10px',
  py: '4px'
});
const postRefusal = css({
  m: '0',
  px: '16px',
  py: '6px',
  textStyle: 'small',
  color: 'danger',
  whiteSpace: 'nowrap',
  overflow: 'hidden',
  textOverflow: 'ellipsis'
});
const machiningBar = css({
  display: 'flex',
  alignItems: 'center',
  flexWrap: 'wrap',
  gap: '10px',
  px: '16px',
  py: '8px',
  borderBottomWidth: '1px',
  borderBottomStyle: 'solid',
  borderColor: 'hairline'
});
const machiningField = css({
  display: 'flex',
  alignItems: 'center',
  gap: '6px',
  textStyle: 'small',
  color: 'textDim'
});
const machiningInput = css({
  w: '92px',
  h: '28px',
  px: '8px',
  textStyle: 'small',
  color: 'text',
  bg: 'app',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'hairline',
  borderRadius: 'panel',
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const machiningRefusal = css({
  m: '0',
  textStyle: 'small',
  color: 'danger',
  whiteSpace: 'nowrap',
  overflow: 'hidden',
  textOverflow: 'ellipsis'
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
        <!-- 148 T2 (S4 · G-EXP-05): the post selector. What it lists is the `list_posts` catalog;
             choosing runs the command that validates before making anything current, and its
             refusal is the one shown below the bar, naming the file. -->
        {#if posts.length > 0}
          <div class={picker}>
            <label class={pickerLabel} for="post-selector">Post</label>
            <select
              id="post-selector"
              aria-label="Post-processor"
              class={pickerSelect}
              bind:value={currentPost}
              onchange={handlePostChange}
            >
              {#each posts as post (post.path)}
                <option value={post.path}>{post.name}</option>
              {/each}
            </select>
          </div>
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

      {#if postError}
        <!-- The catalog's own refusal, verbatim; the program body below is untouched by it. -->
        <p class={postRefusal} role="alert">{postError}</p>
      {/if}

      <!-- 148 T5 (S9 · G-EXP-11): the last used machining values, prefilled from settings and
           written back through `update_settings` when one changes. -->
      <div class={machiningBar}>
        {#each MACHINING_FIELDS as { field, label } (field)}
          <label class={machiningField}>
            <span>{label}</span>
            <input
              class={machiningInput}
              type="number"
              min="0"
              step="any"
              aria-label={label}
              value={machining[field]}
              onchange={event =>
                onMachiningChange(field, event.currentTarget.value)}
            />
          </label>
        {/each}
        {#if machiningError}
          <p class={machiningRefusal} role="alert">{machiningError}</p>
        {/if}
      </div>

      <div class={body}>
        {#if workbenchState.gcodeFile}
          <!-- The command's own figures for the file it read: its move count and the machine time
               those moves cost, never a number recomputed here. -->
          <div class={gcodeSummary} data-testid="gcode-summary" role="status">
            <span class={gcodeLabel}>Opened G-code</span>
            <span class={gcodePath} title={workbenchState.gcodeFile.path}
              >{workbenchState.gcodeFile.path}</span
            >
            <span class={gcodeFigures}>
              {workbenchState.gcodeFile.moves} moves · {workbenchState.gcodeFile.seconds.toFixed(
                1
              )} s
            </span>
          </div>
        {/if}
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
