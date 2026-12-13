<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { ask, open, save as saveDialog } from '@tauri-apps/plugin-dialog';
import { css, cx } from 'styled-system/css';
import { onMount } from 'svelte';
import ToolLibraryDetail from './ToolLibraryDetail.svelte';
import ToolLibraryPage from './ToolLibraryPage.svelte';
import ToolLibraryPreview from './ToolLibraryPreview.svelte';
import ToolLibraryTree from './ToolLibraryTree.svelte';
import type {
  ToolDetail,
  ToolKindOption,
  ToolSaveRequest
} from './toolLibrary';

// Wiring organism (107 S9, S10, S11, S13 + 096 draft semantics): the only place the tool library
// page talks to the backend. It loads the tree through `tool_library_tree` on mount, keeps the
// selected id, loads that tool through `tool_detail`, and composes the three visual organisms into
// `ToolLibraryPage`'s snippet props. Those organisms stay prop-only; no command leaks into them.
//
// The three editable fields are a draft here, never written on edit. `save()` is called by the
// settings dialog from its existing Apply cycle (the same cycle the theme row uses), and only then
// does `tool_library_save` run. The payload is exactly `ToolSaveRequest`: `id`, `name`, `number`,
// `flutes`; the backend denies unknown keys, so the panel cannot offer a read-only field as
// writable. After a successful write the detail is read again, so the form shows the store's record
// rather than the typed draft.
//
// Command failures travel through `onerror` to the dialog's existing error line (assertive, in the
// footer, exactly like a failed theme save). A failed save returns `false`, which tells the dialog
// not to close or report success.
//
// Two reads feed the page and neither of them may pretend: the tree read distinguishes "loaded and
// empty" from "failed to load", so a library nobody could read is never announced as an empty one;
// and `save()` separates the write from the reads that follow it, because a committed write is a
// successful save even when its confirmation read fails.
type ToolRow = {
  id: string;
  number: number | null;
  name: string;
  meta: string;
};

type ToolGroup = {
  kind: string;
  label: string;
  count: number;
  tools: ToolRow[];
};

type ToolTree = { schema: string; groups: ToolGroup[] };

type ToolDetailEdit = {
  name?: string;
  number?: number | null;
  flutes?: number | null;
  kind?: string;
  diameterMm?: number | null;
  cutLengthMm?: number | null;
  shankMm?: number | null;
  overallLengthMm?: number | null;
  includedAngleDeg?: number | null;
  flatDiameterMm?: number | null;
  tipRadiusMm?: number | null;
};

export type ToolLibraryImportResult = {
  schema: string;
  added: number;
  skipped: number;
  replaced: number;
};

export type ToolLibraryExportResult = { schema: string; count: number };

export type ToolLibraryImportPeekResult = {
  schema: string;
  count: number;
  fingerprint: string;
};

export type ToolLibrarySource = {
  tree: () => Promise<ToolTree>;
  detail: (id: string) => Promise<ToolDetail | null>;
  save: (request: ToolSaveRequest) => Promise<ToolDetail>;
  create: (request: { name: string }) => Promise<ToolDetail>;
  duplicate?: (request: { id: string }) => Promise<ToolDetail>;
  kinds?: () => Promise<ToolKindOption[]>;
  import?: (request: {
    path: string;
    mode: 'add' | 'replace';
    expectedFingerprint?: string;
  }) => Promise<ToolLibraryImportResult>;
  export?: (request: { path: string }) => Promise<ToolLibraryExportResult>;
  /** Read a library file's count and fingerprint without importing (for replace confirmation). */
  peekFile?: (path: string) => Promise<ToolLibraryImportPeekResult>;
  pickImportFile?: () => Promise<string | null>;
  pickExportFile?: () => Promise<string | null>;
  confirmReplace?: (message: string) => Promise<boolean>;
};

type Props = {
  /** Reports a command failure to the settings dialog's existing error line. */
  onerror?: (message: string) => void;
  /** Reports a non-error outcome (import/export counts) to the dialog. */
  onnotice?: (message: string) => void;
  /** Reports the loaded tool count (null on load failure). */
  ontoolcount?: (count: number | null) => void;
  /** Filter text from the window search field. */
  query?: string;
  /**
   * Injectable library source (041 S10). Defaults to the real Tauri commands so the app behaves
   * exactly as before when absent; the design sheet supplies DS-only fixtures through this seam.
   */
  source?: ToolLibrarySource;
};

const tauriSource: ToolLibrarySource = {
  tree: () => invoke<ToolTree>('tool_library_tree'),
  detail: id => invoke<ToolDetail | null>('tool_detail', { id }),
  save: request => invoke<ToolDetail>('tool_library_save', { request }),
  create: request => invoke<ToolDetail>('tool_library_create', { request }),
  duplicate: request =>
    invoke<ToolDetail>('tool_library_duplicate', { request }),
  kinds: () => invoke<ToolKindOption[]>('tool_kinds'),
  import: request =>
    invoke<ToolLibraryImportResult>('tool_library_import', {
      request: {
        path: request.path,
        mode: request.mode,
        ...(request.expectedFingerprint
          ? { expectedFingerprint: request.expectedFingerprint }
          : {})
      }
    }),
  export: request =>
    invoke<ToolLibraryExportResult>('tool_library_export', { request }),
  peekFile: path =>
    invoke<ToolLibraryImportPeekResult>('tool_library_import_peek', {
      request: { path, mode: 'replace' }
    }),
  pickImportFile: async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Tool library', extensions: ['json'] }]
    });
    return typeof selected === 'string' ? selected : null;
  },
  pickExportFile: async () => {
    const selected = await saveDialog({
      defaultPath: 'tool-library.json',
      filters: [{ name: 'Tool library', extensions: ['json'] }]
    });
    return typeof selected === 'string' ? selected : null;
  },
  confirmReplace: message =>
    ask(message, { title: 'Replace tool library', kind: 'warning' })
};

let {
  onerror,
  onnotice,
  ontoolcount,
  query = '',
  source = tauriSource
}: Props = $props();

let groups = $state<ToolGroup[]>([]);
let toolKindOptions = $state<ToolKindOption[]>([]);
let selectedKind = $state<string>('all');

const totalCount = $derived(groups.reduce((sum, g) => sum + g.count, 0));

const kindOptions = $derived.by(() => {
  const opts: { kind: string; label: string; count: number }[] = [
    { kind: 'all', label: 'All tools', count: totalCount }
  ];
  for (const g of groups) {
    opts.push({ kind: g.kind, label: g.label, count: g.count });
  }
  return opts;
});

const filteredGroups = $derived.by((): ToolGroup[] => {
  const q = query.trim().toLowerCase();
  const base =
    selectedKind === 'all'
      ? groups
      : groups.filter(g => g.kind === selectedKind);
  if (!q) return base;
  const out: ToolGroup[] = [];
  for (const group of base) {
    const tools = group.tools.filter(tool => {
      const hay =
        `${tool.name} ${tool.number ?? ''} ${tool.meta} ${group.label} ${group.kind}`.toLowerCase();
      return hay.includes(q);
    });
    if (tools.length > 0) out.push({ ...group, count: tools.length, tools });
  }
  return out;
});
// `treeLoaded` is true only after a read that answered. A failed read leaves it false and raises
// `treeFailed`, so the Tools column shows a failure instead of the empty state: an unknown library is
// not an empty one. A failed refresh of a library already loaded keeps the rows it already has.
let treeLoaded = $state(false);
let treeFailed = $state(false);
let selectedId = $state<string | null>(null);
let detail = $state<ToolDetail | null>(null);
let draft = $state<ToolDetailEdit>({});
// Orders detail reads of the tool that is currently selected. The invariant is which tool is
// selected — decided by `selectedId` — not how many loads happened: reselecting the same row is a
// new read of the same tool, so it must not invalidate an authoritative read of that same tool.
let readToken = 0;

/**
 * The one name a brand-new tool starts with. `ToolCreateRequest` accepts a name and nothing else —
 * the store decides the id, the number, the shape and the flutes — and no text prompt exists in this
 * dialog, so the page sends a neutral placeholder and selects the new tool, which puts the operator
 * in the `Name` field of the detail form rather than leaving the tool named by the machine.
 */
const NEW_TOOL_NAME = 'New tool';

/** The detail as the form shows it: the stored record with the unconfirmed draft applied. */
const shownDetail = $derived.by((): ToolDetail | null => {
  if (detail === null) return null;
  const merged = { ...detail, ...draft };
  if (draft.kind !== undefined) {
    const option = toolKindOptions.find(item => item.slug === draft.kind);
    if (option) merged.kindLabel = option.label;
  }
  return merged;
});

/**
 * The `Valid` badge's truth: the library publishes no validity flag, so the only rule the page can
 * own is the one the form can break — a selected tool whose drafted name is not blank. With no
 * selection there is nothing to vouch for, and the badge is not rendered at all.
 */
const valid = $derived(
  detail !== null && (draft.name ?? detail.name).trim() !== ''
);
const dirty = $derived(detail !== null && Object.keys(draft).length > 0);
const hasSelection = $derived(selectedId !== null);

function formatError(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e && typeof e === 'object' && 'message' in e) {
    const err = e as { code?: string; message: string };
    return err.code ? `${err.code}: ${err.message}` : err.message;
  }
  return String(e);
}

async function loadTree() {
  try {
    const tree = await source.tree();
    groups = tree.groups;
    treeLoaded = true;
    treeFailed = false;
    ontoolcount?.(tree.groups.reduce((sum, group) => sum + group.count, 0));
  } catch (e) {
    // Never swallowed: the failure reaches the dialog's error line and, when nothing has ever been
    // read, the column state below. A refresh that fails after a successful read keeps the rows it
    // already has, because those rows are real data rather than a claim about an empty library.
    treeFailed = true;
    ontoolcount?.(null);
    onerror?.(formatError(e));
  }
}

async function loadDetail(id: string) {
  const token = ++readToken;
  try {
    const loaded = await source.detail(id);
    if (token !== readToken || selectedId !== id) return;
    detail = loaded;
    draft = {};
  } catch (e) {
    if (token !== readToken || selectedId !== id) return;
    detail = null;
    draft = {};
    onerror?.(formatError(e));
  }
}

function selectTool(id: string) {
  selectedId = id;
  void loadDetail(id);
}

/**
 * `+ New`: run the library's create command and make the new tool the selection. The result is the
 * store's own record, so it is shown as-is; the tree is read again so the new row appears in its
 * group with the number the store gave it.
 */
async function createTool() {
  try {
    const created = await source.create({ name: NEW_TOOL_NAME });
    // Invalidate any detail read still in flight: it belongs to the previous selection.
    readToken += 1;
    selectedId = created.id;
    detail = created;
    draft = {};
    await loadTree();
  } catch (e) {
    onerror?.(formatError(e));
  }
}

/**
 * Duplicate the selected tool. The store decides the fresh id and number; the copy becomes the
 * selection and the tree is refreshed. A failure is reported and the current tree/selection remain.
 */
async function duplicateTool() {
  if (selectedId === null) return;
  if (!source.duplicate) return;
  try {
    const created = await source.duplicate({ id: selectedId });
    readToken += 1;
    selectedId = created.id;
    detail = created;
    draft = {};
    await loadTree();
  } catch (e) {
    onerror?.(formatError(e));
  }
}

function clearSelection() {
  readToken += 1;
  selectedId = null;
  detail = null;
  draft = {};
}

async function importTools() {
  if (!source.import || !source.pickImportFile) return;
  try {
    const path = await source.pickImportFile();
    if (path === null) return;
    const result = await source.import({ path, mode: 'add' });
    await loadTree();
    onnotice?.(
      `Imported ${result.added} tool${result.added === 1 ? '' : 's'}, skipped ${result.skipped}.`
    );
  } catch (e) {
    onerror?.(formatError(e));
  }
}

async function replaceLibrary() {
  const {
    import: importLibrary,
    pickImportFile,
    peekFile,
    confirmReplace
  } = source;
  if (!importLibrary || !pickImportFile || !peekFile || !confirmReplace) return;
  try {
    const path = await pickImportFile();
    if (path === null) return;
    const currentCount = groups.reduce((sum, g) => sum + g.count, 0);
    const peek = await peekFile(path);
    const fileCount = peek.count;
    const fingerprint = peek.fingerprint;
    // A replace destroys the library, so it is only sent bound to the bytes the operator reviewed.
    // A peek that answers no fingerprint leaves nothing to confirm against: abort through the
    // dialog's error line instead of importing unconfirmed content (135 S5).
    if (!fingerprint) {
      throw new Error(
        'the file could not be fingerprinted, so nothing was replaced; pick the file again'
      );
    }
    const fileLabel = `${fileCount} tool${fileCount === 1 ? '' : 's'}`;
    const message = `Replace the current library (${currentCount} tool${currentCount === 1 ? '' : 's'}) with ${fileLabel}? This removes the current tools.`;
    const confirmed = await confirmReplace(message);
    if (!confirmed) return;
    const result = await importLibrary({
      path,
      mode: 'replace',
      expectedFingerprint: fingerprint
    });
    // Selection may point at a tool that no longer exists (S6).
    clearSelection();
    await loadTree();
    onnotice?.(
      `Replaced library with ${result.added} tool${result.added === 1 ? '' : 's'}.`
    );
  } catch (e) {
    onerror?.(formatError(e));
  }
}

async function exportTools() {
  if (!source.export || !source.pickExportFile) return;
  try {
    const path = await source.pickExportFile();
    if (path === null) return;
    const result = await source.export({ path });
    onnotice?.(
      `Exported ${result.count} tool${result.count === 1 ? '' : 's'}.`
    );
  } catch (e) {
    onerror?.(formatError(e));
  }
}

/** Every edit stays in the draft; nothing here calls a command. */
function editTool(edit: ToolDetailEdit) {
  draft = { ...draft, ...edit };
}

const GEOMETRY_KEYS = [
  'diameterMm',
  'cutLengthMm',
  'shankMm',
  'overallLengthMm',
  'includedAngleDeg',
  'flatDiameterMm',
  'tipRadiusMm'
] as const;
type GeometryKey = (typeof GEOMETRY_KEYS)[number];

const request = (): ToolSaveRequest | null => {
  if (detail === null) return null;
  const body: ToolSaveRequest = {
    id: detail.id,
    name: draft.name ?? detail.name,
    number: draft.number !== undefined ? draft.number : detail.number,
    flutes: draft.flutes !== undefined ? draft.flutes : detail.flutes
  };
  if (draft.kind !== undefined) body.kind = draft.kind;
  // S12: send geometry only when changed (explicit null means "clear"); never the whole record.
  for (const key of GEOMETRY_KEYS as readonly GeometryKey[]) {
    const value = draft[key];
    if (value !== undefined) body[key] = value;
  }
  return body;
};

/**
 * Write the draft, called by the settings dialog when the operator confirms. Returns whether the
 * write succeeded, so the dialog only closes on a real save; the error itself already reached the
 * dialog's error line.
 *
 * The write and the reads that follow it are separate outcomes. Once `tool_library_save` has
 * answered, the library has changed and the save has succeeded: a failing confirmation read must not
 * turn it into a failure that leaves the draft in place for a retry, because that retry would write
 * again what already landed.
 */
export async function save(): Promise<boolean> {
  const body = request();
  if (body === null) return true;

  let written: ToolDetail;
  try {
    written = await source.save(body);
  } catch (e) {
    onerror?.(formatError(e));
    return false;
  }

  // The draft was written, so the form must not keep offering it. Guarded by the selection: if the
  // operator picked another tool while the write was in flight, that tool's draft is not this one.
  if (selectedId === body.id) draft = {};

  // The store is the authority: read the record back instead of trusting the typed draft.
  const token = ++readToken;
  try {
    const stored = await source.detail(body.id);
    // The guard is the selection, not the read count: a reselect of the same tool during the write
    // or its re-read does not make this authoritative read stale, while a response for a tool that is
    // no longer selected is discarded. The bump cancels any same-tool read issued before this one,
    // so a pre-write snapshot cannot paint over the record the store now holds.
    if (selectedId === body.id) {
      readToken += 1;
      detail = stored;
      draft = {};
    }
  } catch (e) {
    // The write landed but the re-read did not. The form shows the record the write answered with,
    // which is what the store now holds, rather than the pre-write snapshot; the failed read is
    // reported on the dialog's error line and the save still reports success.
    if (selectedId === body.id) {
      readToken += 1;
      detail = written;
    }
    onerror?.(formatError(e));
  }

  // The tree is a separate read: refresh it so an edited name or number reaches the left column now
  // instead of on the next remount. It is not rebuilt from the detail payload, so the tree stays the
  // store's projection and keeps its own grouping and meta. A failure here is reported by
  // `loadTree` itself and does not undo the write.
  await loadTree();
  return true;
}

async function loadKinds() {
  if (!source.kinds) return;
  try {
    toolKindOptions = await source.kinds();
  } catch (e) {
    // options are optional; keep the read-only type row rather than blocking the page
    onerror?.(formatError(e));
  }
}

onMount(() => {
  void loadTree();
  void loadKinds();
});

const emptyState = css({
  m: '0',
  px: '8px',
  py: '10px',
  textStyle: 'small',
  color: 'textDim'
});
const railGroup = css({
  m: '10px 8px 6px',
  textStyle: 'caption',
  color: 'textDim',
  _first: { mt: '0' }
});
const railItem = css({
  w: '100%',
  display: 'flex',
  alignItems: 'center',
  gap: '9px',
  px: '10px',
  py: '8px',
  borderRadius: '6px',
  textAlign: 'left',
  fontSize: '13px',
  color: 'text',
  bg: 'transparent',
  border: '0',
  cursor: 'pointer',
  _hover: { bg: 'raised' }
});
const railItemCurrent = css({
  bg: 'selSoft',
  color: 'textHi',
  boxShadow: 'inset 0 0 0 1px token(colors.sel/18)'
});
const railCount = css({
  ml: 'auto',
  fontSize: '11px',
  textStyle: 'mono',
  color: 'textDim'
});
const railWrap = css({
  display: 'flex',
  flexDirection: 'column',
  minH: '100%'
});
const railNote = css({
  m: '0',
  px: '10px',
  py: '8px',
  textStyle: 'small',
  color: 'textDim'
});
</script>

<ToolLibraryPage
  oncreate={createTool}
  onduplicate={duplicateTool}
  onimport={source.import && source.pickImportFile ? importTools : undefined}
  onexport={source.export && source.pickExportFile ? exportTools : undefined}
  onreplace={source.import && source.pickImportFile && source.confirmReplace && source.peekFile ? replaceLibrary : undefined}
  {hasSelection}
  {valid}
  {dirty}
>
  {#snippet rail()}
    <div class={railWrap}>
      <p class={railGroup}>Library</p>
      {#if !treeLoaded}
        <p class={railNote}>Loading…</p>
      {:else}
        {#each kindOptions as opt (opt.kind)}
          <button
            type="button"
            class={cx(railItem, selectedKind === opt.kind && railItemCurrent)}
            aria-current={selectedKind === opt.kind ? 'true' : undefined}
            onclick={() => { selectedKind = opt.kind; }}
          >
            <span>{opt.label}</span>
            <span class={railCount}>{opt.count}</span>
          </button>
        {/each}
      {/if}
    </div>
  {/snippet}
  {#snippet tools()}
    {#if !treeLoaded && treeFailed}
      <p class={emptyState}>The tool library could not be read.</p>
    {:else if !treeLoaded}
      <p class={emptyState}>Loading tools…</p>
    {:else if groups.length === 0}
      <p class={emptyState}>No tools in the library yet.</p>
    {:else if filteredGroups.length === 0}
      <p class={emptyState}>No tools match “{query.trim()}”.</p>
    {:else}
      <ToolLibraryTree
        groups={filteredGroups}
        {selectedId}
        onselect={selectTool}
      />
    {/if}
  {/snippet}

  {#snippet detail()}
    {#if shownDetail}
      <ToolLibraryDetail detail={shownDetail} kindOptions={toolKindOptions} onedit={editTool} />
    {/if}
  {/snippet}

  {#snippet preview()}
    {#if shownDetail}
      <ToolLibraryPreview detail={shownDetail} />
    {/if}
  {/snippet}
</ToolLibraryPage>
