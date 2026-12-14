<script lang="ts">
import { css } from 'styled-system/css';
import { FloatCard } from '../molecules';
import type {
  BrowserSourceRow,
  BrowserToolpathRow
} from '../workbench/workbench.svelte';
import {
  setBrowserTab,
  setLayerColor,
  setLayerRole,
  setLayerSide,
  setLayerVisible,
  workbenchState
} from '../workbench/workbench.svelte';
import {
  clearBrowserSelection,
  pruneLayerSelection,
  selectBoardObjectAt,
  workbenchView
} from '../workbench/workbenchView.svelte';

// 129 T2b (L10): real Browser panel. Rows come from cam_context via Tauri; no row is invented.
// Visual spec: design/object-browser/01-grouped-tree.html (never copied). Tokens: design/system.md.

// Non-token role dot colours. design/system.md states these have no token and live only in the
// artboard (see "Color" / "StatusDot" note). Named here so the exception is explicit.
const COPPER_DOT = '#c47a2c';
const DRILL_DOT = '#7cc7ff';

const panelPos = css({
  top: 'calc(var(--ribbon-h) + 16px)',
  left: '16px',
  w: '320px',
  maxH: 'calc(100% - var(--ribbon-h) - 66px)'
});
const tabBar = css({
  display: 'flex',
  gap: '2px',
  px: '10px',
  pt: '8px',
  borderBottom: '1px solid',
  borderColor: 'hairline',
  background: 'raised/20',
  flex: 'none'
});
const tabBtn = css({
  flex: '1',
  display: 'inline-flex',
  alignItems: 'center',
  justifyContent: 'center',
  gap: '6px',
  px: '8px',
  py: '7px',
  fontSize: '11px',
  fontWeight: '500',
  color: 'textDim',
  border: '1px solid transparent',
  borderBottom: 'none',
  borderRadius: '6px 6px 0 0',
  mb: '-1px',
  minW: '0',
  cursor: 'pointer',
  _hover: { color: 'text', background: 'raised' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const tabBtnActive = css({
  color: 'textHi',
  background: 'panel',
  borderColor: 'hairline',
  boxShadow: 'inset 0 2px 0 token(colors.sel)'
});
const tabCount = css({
  fontSize: '11px',
  fontFamily: 'mono',
  color: 'textOff',
  fontWeight: '400'
});
const tabCountActive = css({ color: 'textDim' });
const body = css({ p: '10px', overflow: 'auto', minH: '0' });
const groupHead = css({
  display: 'flex',
  alignItems: 'center',
  gap: '6px',
  px: '8px',
  py: '4px',
  pl: '6px',
  fontSize: '11px',
  fontWeight: '500',
  color: 'textDim'
});
const groupName = css({ flex: '1', minW: '0' });
const groupCount = css({
  fontSize: '11px',
  fontFamily: 'mono',
  color: 'textOff',
  whiteSpace: 'nowrap'
});
const rowItem = css({
  display: 'flex',
  alignItems: 'center',
  gap: '2px'
});
const row = css({
  flex: '1',
  minW: '0',
  display: 'flex',
  alignItems: 'center',
  gap: '8px',
  px: '8px',
  py: '6px',
  borderRadius: '5px',
  textAlign: 'left',
  fontSize: '12px',
  color: 'text',
  borderLeft: '2px solid transparent',
  cursor: 'pointer',
  _hover: { background: 'raised' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const rowSelected = css({
  background: 'selSoft',
  color: 'textHi',
  borderLeftColor: 'sel'
});
const dot = css({
  w: '8px',
  h: '8px',
  borderRadius: '50%',
  flex: 'none',
  background: 'border'
});
const rowName = css({
  flex: '1',
  minW: '0',
  whiteSpace: 'nowrap',
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  fontSize: '12px'
});
const meta = css({
  fontSize: '11px',
  color: 'textDim',
  fontFamily: 'mono',
  whiteSpace: 'nowrap',
  display: 'inline-flex',
  alignItems: 'baseline',
  gap: '3px'
});
const metaUnit = css({
  fontSize: '10px',
  lineHeight: '1',
  color: 'textOff',
  fontFamily: 'sans',
  letterSpacing: '0.01em'
});
const kindBadge = css({
  fontSize: '10px',
  px: '5px',
  py: '1px',
  borderRadius: '999px',
  border: '1px solid',
  borderColor: 'hairline',
  color: 'textDim',
  whiteSpace: 'nowrap'
});
const detail = css({
  m: '2px 0 6px 8px',
  p: '8px 10px',
  background: 'selSoft',
  border: '1px solid',
  borderColor: 'sel/20',
  borderRadius: 'control',
  fontSize: '11px',
  color: 'textDim'
});
const detailLine = css({ display: 'flex', gap: '8px', lineHeight: '1.6' });
const detailKey = css({ color: 'textOff', minW: '52px', flex: '0 0 auto' });
const detailVal = css({ color: 'text', minW: '0' });
// 145 T5 (S15): the form fields of the writable layer properties. They sit in the detail block's
// own line rhythm, small enough to stay out of the rows' way.
const field = css({
  flex: '1',
  minW: '0',
  fontSize: '11px',
  color: 'text',
  background: 'panel',
  border: '1px solid',
  borderColor: 'hairline',
  borderRadius: '4px',
  px: '6px',
  py: '3px',
  cursor: 'pointer',
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const empty = css({
  px: '8px',
  py: '8px',
  fontSize: '12px',
  lineHeight: '1.45',
  color: 'textOff'
});
const visIcon = css({
  w: '14px',
  h: '14px',
  flex: '0 0 auto',
  color: 'textDim'
});
const visToggle = css({
  w: '24px',
  h: '24px',
  flex: '0 0 auto',
  display: 'inline-flex',
  alignItems: 'center',
  justifyContent: 'center',
  padding: '0',
  border: '1px solid transparent',
  borderRadius: '4px',
  background: 'transparent',
  color: 'textDim',
  cursor: 'pointer',
  _hover: { color: 'text', background: 'raised' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
// 145 T3 (S10): the clear button sits in the tab strip, quiet until there is something to clear.
const clearBtn = css({
  flex: 'none',
  display: 'inline-flex',
  alignItems: 'center',
  justifyContent: 'center',
  w: '24px',
  h: '24px',
  mr: '2px',
  border: '1px solid transparent',
  borderRadius: '4px',
  background: 'transparent',
  color: 'textDim',
  cursor: 'pointer',
  _hover: { color: 'text', background: 'raised' },
  _disabled: {
    opacity: '0.4',
    cursor: 'default',
    _hover: { background: 'transparent', color: 'textDim' }
  },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});

let sources = $derived(workbenchState.browserSources);
let toolpaths = $derived(workbenchState.browserToolpaths);
let selectedId = $derived(workbenchState.browserSelectedId);
// 145 T3 (S10): the layer set `Ctrl+A` picked. A row is selected when the single selection — the
// canvas click, the row click — named it, or when the set holds it. The provenance detail stays a
// single-selection affordance: the set highlights rows, it opens no per-row form.
// The set is read pruned: layer ids are positional (`l1`, `l2`, …) and collide across documents, so
// only the ids the installed document still publishes can highlight a row.
let layerSelection = $derived(pruneLayerSelection());
let hasSelection = $derived(selectedId !== null || layerSelection.length > 0);
let activeTab = $derived(workbenchState.browserTab);
let load = $derived(workbenchState.browserLoad);

// The stored selection heals at the panel that renders it: ids the current document no longer
// publishes are dropped from the store too, so the panel and the store never disagree about what
// is selected. Idempotent by construction — it writes only when something was dropped.
$effect(() => {
  const pruned = pruneLayerSelection();
  if (pruned.length !== workbenchView.layerSelection.length) {
    workbenchView.layerSelection = pruned;
  }
});

type SourceGroup = {
  role: string | null;
  label: string;
  items: BrowserSourceRow[];
};

let sourceGroups = $derived.by((): SourceGroup[] => {
  const groups: SourceGroup[] = [];
  for (const item of sources) {
    const key = item.role;
    const last = groups[groups.length - 1];
    if (last && last.role === key) {
      last.items.push(item);
    } else {
      groups.push({ role: key, label: roleLabel(key), items: [item] });
    }
  }
  return groups;
});

function roleLabel(role: string | null): string {
  if (!role) return 'Unknown role';
  // Turn snake_case / kebab-case into a readable label without inventing data.
  return role.replace(/[_-]+/g, ' ').replace(/\b\w/g, c => c.toUpperCase());
}

function roleDotColor(role: string | null): string | null {
  if (!role) return null;
  const r = role.toLowerCase();
  if (r.includes('copper')) return COPPER_DOT;
  if (r.includes('drill')) return DRILL_DOT;
  if (r.includes('mask')) return null; // uses default token dot
  if (r.includes('silk')) return null;
  if (r.includes('outline')) return null;
  return null;
}

function roleDotTone(role: string | null): string {
  if (!role) return 'neutral';
  const r = role.toLowerCase();
  if (r.includes('outline')) return 'warn';
  if (r.includes('silk')) return 'neutral';
  if (r.includes('mask')) return 'neutral';
  if (r.includes('copper')) return 'copper';
  if (r.includes('drill')) return 'drill';
  return 'neutral';
}

function dotStyle(role: string | null): string {
  const color = roleDotColor(role);
  if (color) return `background:${color}`;
  // Map known roles to existing tokens via inline style only for the two non-token cases.
  // Others fall back to token-based backgrounds via data attributes handled in CSS.
  const r = (role ?? '').toLowerCase();
  if (r.includes('outline')) return 'background:var(--warn)';
  if (r.includes('silk')) return 'background:var(--text)';
  if (r.includes('mask')) return 'background:var(--text-dim)';
  return 'background:var(--line-strong)';
}

function entityLabel(count: number | null): string {
  if (count === null) return 'entity count unknown';
  return `${count.toLocaleString('en-US')} geometry ${count === 1 ? 'entity' : 'entities'}`;
}

function entityTitle(count: number | null): string {
  if (count === null) return 'Entity count not reported';
  return `${count.toLocaleString('en-US')} geometry ${count === 1 ? 'entity' : 'entities'}`;
}

function entityText(count: number | null): string {
  if (count === null) return '—';
  return count.toLocaleString('en-US');
}

function displayName(name: string | null, fallback: string): string {
  return name?.trim() ? name : fallback;
}

function layerVisibilityName(item: BrowserSourceRow): string {
  return `Visibility of layer ${displayName(item.name, 'Unnamed source')}`;
}

function layerVisibilityAction(item: BrowserSourceRow): string {
  const action = item.visible === false ? 'Show' : 'Hide';
  return `${action} layer ${displayName(item.name, 'Unnamed source')}`;
}

// 145 T5 (S15): the layer form's writable properties. The role and side options are the model's
// own serde vocabulary (`cam_model::LayerRole` / `cam_model::Side`, both snake_case), so the form
// offers exactly the values `layer_set_role` / `layer_set_side` can apply and nothing else. The
// color is the value cam_context published, written back through `layer_set_color`; a value that
// is not `#RRGGBB` is that command's refusal, and the row keeps the published color.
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

/** The vocabulary plus the published value, so a row whose value is absent or unknown still shows it. */
function propertyOptions(
  vocabulary: string[],
  current: string | null
): string[] {
  if (current !== null && vocabulary.includes(current)) return vocabulary;
  return [current ?? '', ...vocabulary];
}

function toggleLayerVisibility(item: BrowserSourceRow) {
  void setLayerVisible(item.id, item.visible === false);
}

function provenanceEntries(
  row: BrowserSourceRow | BrowserToolpathRow
): { key: string; value: string }[] {
  const p = row.provenance;
  if (!p) return [];
  const entries: { key: string; value: string }[] = [];
  if (p.file) entries.push({ key: 'File', value: p.file });
  if (p.format) entries.push({ key: 'Format', value: p.format });
  if (p.date) entries.push({ key: 'Date', value: p.date });
  return entries;
}

function hasProvenance(row: BrowserSourceRow | BrowserToolpathRow): boolean {
  return provenanceEntries(row).length > 0;
}

function tabId(tab: 'sources' | 'toolpaths'): string {
  return `browser-tab-${tab}`;
}
function panelId(tab: 'sources' | 'toolpaths'): string {
  return `browser-panel-${tab}`;
}
</script>

<FloatCard title="Browser" class={panelPos} ariaLabel="Browser">
  <div class={tabBar} role="tablist" aria-label="Object view">
    <button
      type="button"
      role="tab"
      id={tabId('sources')}
      aria-selected={activeTab === 'sources'}
      aria-controls={panelId('sources')}
      tabindex={activeTab === 'sources' ? 0 : -1}
      class={`${tabBtn} ${activeTab === 'sources' ? tabBtnActive : ''}`}
      onclick={() => setBrowserTab('sources')}
    >
      <span>Sources</span>
      <span class={`${tabCount} ${activeTab === 'sources' ? tabCountActive : ''}`} aria-label={`${sources.length} ${sources.length === 1 ? 'source' : 'sources'}`} title={`${sources.length} ${sources.length === 1 ? 'source' : 'sources'}`}>{sources.length}</span>
    </button>
    <button
      type="button"
      role="tab"
      id={tabId('toolpaths')}
      aria-selected={activeTab === 'toolpaths'}
      aria-controls={panelId('toolpaths')}
      tabindex={activeTab === 'toolpaths' ? 0 : -1}
      class={`${tabBtn} ${activeTab === 'toolpaths' ? tabBtnActive : ''}`}
      onclick={() => setBrowserTab('toolpaths')}
    >
      <span>Toolpaths</span>
      <span class={`${tabCount} ${activeTab === 'toolpaths' ? tabCountActive : ''}`} aria-label={`${toolpaths.length} ${toolpaths.length === 1 ? 'toolpath' : 'toolpaths'}`} title={`${toolpaths.length} ${toolpaths.length === 1 ? 'toolpath' : 'toolpaths'}`}>{toolpaths.length}</span>
    </button>
    <button
      type="button"
      class={clearBtn}
      aria-label="Clear selection"
      title="Clear selection"
      disabled={!hasSelection}
      onclick={clearBrowserSelection}
    >
      <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
        <path d="M4 4l8 8" />
        <path d="M12 4l-8 8" />
      </svg>
    </button>
  </div>

  <div class={body}>
    {#if load.status === 'error'}
      <p class={empty} data-browser-error="true">{load.message}</p>
    {:else if load.status === 'loading' || load.status === 'idle'}
      <p class={empty} data-browser-loading="true">Loading objects from cam_context…</p>
    {:else}
      <div
        id={panelId('sources')}
        role="tabpanel"
        aria-labelledby={tabId('sources')}
        tabindex={0}
        hidden={activeTab !== 'sources'}
      >
        {#if sources.length === 0}
          <p class={empty} data-empty="sources">No source objects reported by cam_context.</p>
        {:else}
          <div role="list" aria-label="Source objects">
            {#each sourceGroups as group (`${group.items[0].id}:${group.label}`)}
              <div class={groupHead}>
                <span class={dot} style={dotStyle(group.role)} aria-hidden="true"></span>
                <span class={groupName}>{group.label}</span>
                <span class={groupCount} aria-label={`${group.items.length} ${group.items.length === 1 ? 'source' : 'sources'}`} title={`${group.items.length} ${group.items.length === 1 ? 'source' : 'sources'}`}>{group.items.length}</span>
              </div>
              {#each group.items as item (item.id)}
                {@const selected =
                  selectedId === item.id || layerSelection.includes(item.id)}
                {@const singleSelected = selectedId === item.id}
                {@const visibilityName = layerVisibilityName(item)}
                {@const visibilityAction = layerVisibilityAction(item)}
                <div role="listitem">
                  <div class={rowItem}>
                    <button
                      type="button"
                      class={visToggle}
                      aria-label={visibilityName}
                      aria-pressed={item.visible !== false}
                      title={visibilityAction}
                      data-layer-visibility={item.id}
                      onclick={() => toggleLayerVisibility(item)}
                    >
                      <svg class={visIcon} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true">
                        {#if item.visible === false}
                          <path d="M2 8s2.2-3.5 6-3.5 6 3.5 6 3.5-2.2 3.5-6 3.5-6-3.5-6-3.5z" />
                          <path d="M4 4l8 8" />
                        {:else}
                          <path d="M1.5 8s2.2-3.5 6.5-3.5S14.5 8 14.5 8s-2.2 3.5-6.5 3.5S1.5 8 1.5 8z" />
                          <circle cx="8" cy="8" r="2" />
                        {/if}
                      </svg>
                    </button>
                    <button
                      type="button"
                      aria-current={selected ? 'true' : undefined}
                      class={`${row} ${selected ? rowSelected : ''}`}
                      onclick={() => selectBoardObjectAt(item.id)}
                    >
                      <span class={rowName}>{displayName(item.name, 'Unnamed source')}</span>
                      <span class={meta} title={entityTitle(item.entityCount)} aria-label={entityLabel(item.entityCount)}>
                        <span>{entityText(item.entityCount)}</span>
                        <span class={metaUnit} aria-hidden="true">ent.</span>
                      </span>
                    </button>
                  </div>
                  {#if singleSelected}
                    <!-- 145 T5 (S15): the single-selection detail block is the layer form. Its
                         role, side, color and visible are read from cam_context, every writable
                         field sends its own command, and the rows after a write are the re-read
                         cam_context rows. Provenance stays below as read-only context. -->
                    <form
                      class={detail}
                      aria-label="Selected object details"
                      data-layer-form={item.id}
                      onsubmit={(event) => event.preventDefault()}
                    >
                      <div class={detailLine}>
                        <span class={detailKey}>Role</span>
                        <select
                          class={field}
                          aria-label="Role"
                          value={item.role ?? ''}
                          onchange={(event) =>
                            void setLayerRole(item.id, event.currentTarget.value)}
                        >
                          {#each propertyOptions(LAYER_ROLES, item.role) as option (option)}
                            <option value={option}>{option === '' ? '—' : roleLabel(option)}</option>
                          {/each}
                        </select>
                      </div>
                      <div class={detailLine}>
                        <span class={detailKey}>Side</span>
                        <select
                          class={field}
                          aria-label="Side"
                          value={item.side ?? ''}
                          onchange={(event) =>
                            void setLayerSide(item.id, event.currentTarget.value)}
                        >
                          {#each propertyOptions(LAYER_SIDES, item.side) as option (option)}
                            <option value={option}>{option === '' ? '—' : roleLabel(option)}</option>
                          {/each}
                        </select>
                      </div>
                      <div class={detailLine}>
                        <span class={detailKey}>Color</span>
                        <input
                          class={field}
                          type="text"
                          aria-label="Color"
                          spellcheck="false"
                          value={item.color ?? ''}
                          onchange={(event) =>
                            void setLayerColor(item.id, event.currentTarget.value.trim())}
                        />
                      </div>
                      <div class={detailLine}>
                        <span class={detailKey}>Visible</span>
                        <input
                          type="checkbox"
                          aria-label="Visible"
                          checked={item.visible !== false}
                          onchange={(event) =>
                            void setLayerVisible(item.id, event.currentTarget.checked)}
                        />
                      </div>
                      {#if hasProvenance(item)}
                        {#each provenanceEntries(item) as entry (entry.key)}
                          <div class={detailLine}><span class={detailKey}>{entry.key}</span><span class={detailVal}>{entry.value}</span></div>
                        {/each}
                      {:else}
                        <div class={detailLine}><span class={detailKey}>File</span><span class={detailVal}>—</span></div>
                        <div class={detailLine}><span class={detailKey}>Format</span><span class={detailVal}>—</span></div>
                        <div class={detailLine}><span class={detailKey}>Date</span><span class={detailVal}>—</span></div>
                      {/if}
                    </form>
                  {/if}
                </div>
              {/each}
            {/each}
          </div>
        {/if}
      </div>

      <div
        id={panelId('toolpaths')}
        role="tabpanel"
        aria-labelledby={tabId('toolpaths')}
        tabindex={0}
        hidden={activeTab !== 'toolpaths'}
      >
        {#if toolpaths.length === 0}
          <p class={empty} data-empty="toolpaths">No toolpaths reported by cam_context.</p>
        {:else}
          <div role="listbox" aria-label="Toolpath objects">
            {#each toolpaths as item (item.id)}
              {@const selected = selectedId === item.id}
              <button
                type="button"
                role="option"
                aria-selected={selected}
                class={`${row} ${selected ? rowSelected : ''}`}
                onclick={() => selectBoardObjectAt(item.id)}
              >
                <span class={rowName}>{displayName(item.name, 'Unnamed toolpath')}</span>
                {#if item.operation}
                  <span class={kindBadge}>{item.operation}</span>
                {:else}
                  <span class={kindBadge} aria-label="Operation unknown">—</span>
                {/if}
              </button>
              {#if selected}
                <div class={detail} aria-label="Selected object details">
                  <div class={detailLine}><span class={detailKey}>Operation</span><span class={detailVal}>{item.operation ?? '—'}</span></div>
                  <div class={detailLine}><span class={detailKey}>Tool</span><span class={detailVal}>{item.tool ?? '—'}</span></div>
                  {#if hasProvenance(item)}
                    {#each provenanceEntries(item) as entry (entry.key)}
                      <div class={detailLine}><span class={detailKey}>{entry.key}</span><span class={detailVal}>{entry.value}</span></div>
                    {/each}
                  {/if}
                </div>
              {/if}
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>
</FloatCard>
