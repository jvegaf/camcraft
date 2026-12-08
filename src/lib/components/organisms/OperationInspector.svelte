<script lang="ts">
import { css, cx } from 'styled-system/css';
import { input as inputRecipe } from 'styled-system/recipes';
import { onMount } from 'svelte';
import { Button } from '../atoms';
import { FloatCard, PanelSection } from '../molecules';
import type { CamOperation } from '../workbench/workbench.svelte';
import {
  deleteToolpath,
  renameToolpath,
  retoolToolpath,
  workbenchState
} from '../workbench/workbench.svelte';

// Organism (095 T4, S5 + S7 / 129 T4, S4 + S6) — the Inspector of
// `design/camcraft-workbench-v2/02-floating-studio.html` (`.float.inspector`) as an *operation*
// inspector: «Operación» (Tipo, Herramienta, Z cut, Feed plunge, Spindle, Hits, Tiempo) plus a
// «Toolpath» block that edits it and the «Estado» block, with the artboard's exact labels.
//
// The subject is `CamOperationDto` (`src-tauri/src/lib.rs:273-296`), which the five authoring
// commands and `cam_operations` all answer. Every value the payload does not carry is `null` and
// renders as an em dash — never as a zero, never as the artboard's sample numbers.
//
// What this panel may edit is what the IPC publishes whole:
//
// - the name (`toolpath_set_name { toolpathId, name }`) and the bound tool
//   (`toolpath_set_tool { toolpathId, toolId, toolNumber }`), whose whole input the payload and
//   `tool_library_tree` carry;
// - not the operation. `cam-operations@1` publishes the operation's kind and cut depth only, while
//   `toolpath_set_operation` needs the whole variant (passes, overlap, direction, tabs, …). Sending
//   one would mean inventing the values the backend never sent (S6), so no control offers it and
//   the panel says why.
//
// Every answer is rendered, not assumed: after a mutation the list the command returned replaces the
// panel's state, and a refusal (`{ code, message }`) is shown as the crate wrote it while the list
// stays as it was.
const UNKNOWN = '—';

const panelPos = css({
  top: 'calc(var(--ribbon-h) + 16px)',
  right: '16px',
  w: '324px',
  maxH: 'calc(100% - var(--ribbon-h) - 66px)'
});
const field = css({ display: 'grid', gap: '4px', mb: '10px' });
const fieldLabel = css({
  textStyle: 'small',
  color: 'textDim',
  px: '1px'
});
const fieldValue = css({
  h: '30px',
  px: '10px',
  display: 'flex',
  alignItems: 'center',
  justifyContent: 'space-between',
  gap: '8px',
  borderRadius: 'control',
  background: 'app',
  border: '1px solid',
  borderColor: 'border',
  textStyle: 'small',
  color: 'text'
});
const unit = css({
  flex: 'none',
  textStyle: 'mono',
  color: 'textOff'
});
const kv = css({
  display: 'grid',
  gridTemplateColumns: '1fr auto',
  gap: '6px 12px',
  m: '0',
  pt: '10px',
  borderTop: '1px solid',
  borderColor: 'hairline',
  textStyle: 'small',
  '& dt': { color: 'textDim' },
  '& dd': { m: '0', textStyle: 'mono', color: 'text' }
});
const empty = css({
  px: '8px',
  py: '6px',
  textStyle: 'small',
  lineHeight: '1.45',
  color: 'textOff'
});
const stateCard = css({
  p: '10px',
  borderRadius: 'panel',
  border: '1px solid',
  textStyle: 'small',
  lineHeight: '1.45',
  color: 'text'
});
const stateOk = css({ background: 'ok/8', borderColor: 'ok/22' });
const stateError = css({ background: 'danger/8', borderColor: 'danger/22' });
const stateInfo = css({
  background: 'raised',
  borderColor: 'hairline',
  color: 'textDim'
});
const inputBox = css({
  h: '30px',
  px: '10px',
  py: '0',
  bg: 'panel',
  borderColor: 'border',
  textStyle: 'small',
  minW: '0'
});
const inputClass = cx(inputRecipe(), inputBox);
const actions = css({
  display: 'flex',
  alignItems: 'center',
  gap: '8px',
  mt: '2px'
});
const note = css({
  m: '0 0 10px',
  textStyle: 'small',
  lineHeight: '1.45',
  color: 'textOff'
});

/** One tool row of `tool_library_tree`, the only published list of bindable tools. */
type ToolRow = { id: string; number: number | null; name: string };
type ToolTree = {
  groups: { tools: { id: string; number: number | null; name: string }[] }[];
};

let operation = $derived(
  workbenchState.operations.find(
    candidate => candidate.id === workbenchState.selectedOperationId
  ) ?? null
);
let stateClass = $derived(
  cx(
    stateCard,
    workbenchState.statusKind === 'ok'
      ? stateOk
      : workbenchState.statusKind === 'error'
        ? stateError
        : stateInfo
  )
);

// The name draft is keyed by the toolpath it belongs to, so selecting another toolpath or receiving
// another document never shows one row's edit on another row. `null` means "show what the payload
// says", which is also the state a refusal returns to.
let draft = $state<{ id: string; name: string } | null>(null);
let nameValue = $derived(
  draft !== null && draft.id === operation?.id
    ? draft.name
    : (operation?.name ?? '')
);
let nameDirty = $derived(operation !== null && nameValue !== operation.name);

let tools = $state<ToolRow[]>([]);
let toolsLoad = $state<'loading' | 'ready' | 'unavailable'>('loading');
let toolsUnavailable = $state<string | null>(null);

onMount(() => {
  void loadTools();
});

async function loadTools() {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const payload = await invoke<unknown>('tool_library_tree');
    tools = readToolRows(payload);
    if (tools.length === 0) {
      toolsUnavailable =
        'The tool list is empty: the library holds no tool to bind.';
      toolsLoad = 'unavailable';
      return;
    }
    toolsUnavailable = null;
    toolsLoad = 'ready';
  } catch (e) {
    toolsUnavailable = `The tool list is not available: ${String(e)}`;
    toolsLoad = 'unavailable';
  }
}

/** The tree's rows flattened, in the library's own order; a row without an id is not a row. */
function readToolRows(payload: unknown): ToolRow[] {
  const tree = payload as ToolTree | null;
  if (!tree || !Array.isArray(tree.groups)) return [];
  const rows: ToolRow[] = [];
  for (const group of tree.groups) {
    if (!group || !Array.isArray(group.tools)) continue;
    for (const tool of group.tools) {
      if (!tool || typeof tool.id !== 'string' || typeof tool.name !== 'string')
        continue;
      rows.push({
        id: tool.id,
        number: typeof tool.number === 'number' ? tool.number : null,
        name: tool.name
      });
    }
  }
  return rows;
}

/** The option the payload's `tool` names: a library id, or the number in `T` notation. */
function selectedToolId(current: CamOperation): string {
  const match = tools.find(
    tool =>
      tool.id === current.tool ||
      (tool.number !== null && `T${tool.number}` === current.tool)
  );
  return match?.id ?? '';
}

function optionLabel(tool: ToolRow): string {
  if (tool.number === null) {
    return `${tool.name} — no tool number, so it cannot be bound`;
  }
  return `T${tool.number} · ${tool.name}`;
}

async function applyName() {
  if (!operation) return;
  const target = operation.id;
  const name = nameValue;
  // Drop the draft first: whatever the command answers (a document or a refusal) is what the field
  // must show afterwards, not the text that was typed into it.
  draft = null;
  await renameToolpath(target, name);
}

async function bindTool(event: Event) {
  if (!operation) return;
  const id = (event.currentTarget as HTMLSelectElement).value;
  const tool = tools.find(candidate => candidate.id === id);
  if (!tool || tool.number === null) return;
  await retoolToolpath(operation.id, tool.id, tool.number);
}

async function removeToolpath() {
  if (!operation) return;
  await deleteToolpath(operation.id);
}

/** The artboard prints `0:42`; minutes plus zero-padded seconds keeps that shape for real values. */
function timecode(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`;
}
</script>

<FloatCard
  title="Inspector"
  meta={operation?.name ?? undefined}
  class={panelPos}
  ariaLabel="Inspector"
>
  <PanelSection title="Operation">
    {#if workbenchState.operationsRefusal}
      <p
        class={cx(stateCard, stateError)}
        data-refusal="true"
        data-code={workbenchState.operationsRefusal.code}
        role="alert"
      >
        {workbenchState.operationsRefusal.message}
      </p>
    {/if}
    {#if workbenchState.operationsLoad.status === 'error'}
      <p class={empty} data-error="operations">{workbenchState.operationsLoad.message}</p>
    {:else if operation}
      <div class={field} data-field="type">
        <span class={fieldLabel}>Type</span>
        <div class={fieldValue}>
          <span
            aria-label={operation.operationType === null
              ? 'Operation type not reported'
              : undefined}>{operation.operationType ?? UNKNOWN}</span
          >
        </div>
      </div>
      <div class={field} data-field="tool">
        <span class={fieldLabel}>Tool</span>
        <div class={fieldValue}>
          <span
            aria-label={operation.tool === null
              ? 'Tool not reported'
              : undefined}>{operation.tool ?? UNKNOWN}</span
          >
        </div>
      </div>
      <div class={field} data-field="z-cut">
        <span class={fieldLabel}>Z cut</span>
        <div class={fieldValue}>
          <span>{operation.zCutMm ?? UNKNOWN}</span>
          {#if operation.zCutMm !== null}<span class={unit}>mm</span>{/if}
        </div>
      </div>
      <div class={field} data-field="feed-plunge">
        <span class={fieldLabel}>Feed plunge</span>
        <div class={fieldValue}>
          <span>{operation.plungeFeedMmPerMin ?? UNKNOWN}</span>
          {#if operation.plungeFeedMmPerMin !== null}<span class={unit}>mm/min</span>{/if}
        </div>
      </div>
      <div class={field} data-field="spindle">
        <span class={fieldLabel}>Spindle</span>
        <div class={fieldValue}>
          <span>{operation.spindleRpm ?? UNKNOWN}</span>
          {#if operation.spindleRpm !== null}<span class={unit}>rpm</span>{/if}
        </div>
      </div>
      <dl class={kv}>
        <dt>Hits</dt>
        <dd>{operation.hits ?? UNKNOWN}</dd>
        <dt>Time</dt>
        <dd>{operation.durationS === null ? UNKNOWN : timecode(operation.durationS)}</dd>
      </dl>
      <p class={note} data-unavailable="operation-parameters">
        The operation's parameters are not published: cam-operations@1 carries its kind and Z cut,
        while saving one needs the whole variant. Editing it here would send values the backend
        never sent, so it stays read-only.
      </p>
    {:else}
      <p class={empty} data-empty="operation">
        No toolpath selected. Pick one in the Browser to edit it.
      </p>
    {/if}
  </PanelSection>

  {#if operation}
    <PanelSection title="Toolpath">
      <div class={field} data-field="name">
        <label class={fieldLabel} for="inspector-toolpath-name">Name</label>
        <input
          class={inputClass}
          id="inspector-toolpath-name"
          value={nameValue}
          oninput={event => {
            if (!operation) return;
            draft = { id: operation.id, name: event.currentTarget.value };
          }}
        />
      </div>
      <div class={actions}>
        <Button
          variant="secondary"
          size="sm"
          disabled={!nameDirty}
          onclick={() => void applyName()}
        >
          Apply
        </Button>
      </div>
      {#if draft !== null && !nameDirty}
        <p class={note} data-unavailable="name-unchanged">
          Nothing to apply: the draft matches the stored name.
        </p>
      {/if}

      <div class={field} data-field="bind-tool">
        {#if toolsLoad === 'loading'}
          <p class={note} data-unavailable="tool-list">Reading the tool list…</p>
        {:else if toolsUnavailable}
          <p class={note} data-unavailable="tool-list">{toolsUnavailable}</p>
        {:else}
          <label class={fieldLabel} for="inspector-toolpath-tool">Tool</label>
          <select
            class={inputClass}
            id="inspector-toolpath-tool"
            value={selectedToolId(operation)}
            onchange={event => void bindTool(event)}
          >
            {#if selectedToolId(operation) === ''}
              <option value="">{UNKNOWN}</option>
            {/if}
            {#each tools as tool (tool.id)}
              <option value={tool.id} disabled={tool.number === null}>
                {optionLabel(tool)}
              </option>
            {/each}
          </select>
        {/if}
      </div>

      <div class={actions}>
        <Button variant="ghost" size="sm" onclick={() => void removeToolpath()}>
          Delete toolpath
        </Button>
      </div>
    </PanelSection>
  {/if}

  <PanelSection title="Status">
    <div class={stateClass}>{workbenchState.statusMessage}</div>
  </PanelSection>
</FloatCard>
