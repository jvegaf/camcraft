export type ViewportSelection = {
  kind: 'triangle';
  index: number;
  avgDepthMm: number;
} | null;

/**
 * Board-space point under the pointer, as published by `BoardCanvas`: `x`/`y` are the board plane
 * coordinates in mm and `z` is the height. `null` means the pointer is not over the canvas, so there
 * is no position to report (095 T3).
 */
export type PointerPosition = { x: number; y: number; z: number } | null;

export type DocumentStatus = {
  schema: string;
  documentSchema: string;
  dirty: boolean;
  path: string | null;
  layerCount: number;
  toolpathCount: number;
  boardWidthMm: number;
  boardHeightMm: number;
  boardThicknessMm: number;
};

export type StatusKind = 'ok' | 'error' | 'info';

/**
 * The sections of the Browser (095 T4, S5): the artboard's CAM-object IA, in that order. The id is
 * what the store keeps collapsed, so the panel and the state share one closed set.
 */
export type CamSectionId = 'board' | 'setup' | 'operations' | 'output';

/**
 * One operation (toolpath) as the Browser and the Inspector can honestly know it (095 T4, S5).
 *
 * Every value is nullable on purpose: `document_status` only exposes `toolpathCount`
 * (`src-tauri/src/lib.rs:145-156`), and no command returns an operation's name, type, tool, Z cut,
 * plunge feed, hit count, tool list or duration. A value the app does not have stays `null` so the
 * Inspector prints an em dash instead of a plausible-looking constant.
 */
export type CamOperation = {
  id: string;
  /** 1-based position in the document, used by the artboard's "1 · …" row prefix. */
  index: number;
  name: string | null;
  type: string | null;
  tool: string | null;
  zCutMm: number | null;
  plungeFeedMmPerMin: number | null;
  hitCount: number | null;
  tools: string[] | null;
  durationS: number | null;
};

export type RecentProject = {
  name: string;
  path: string;
  lastOpened: string;
};

/** Provenance a source layer may carry (all fields optional; missing renders as absence). */
export type CamContextProvenance = {
  file?: string | null;
  format?: string | null;
  date?: string | null;
  hash?: string | null;
};

/**
 * One source layer as the extended cam_context publishes it (129 T2a-2 / L10).
 * Only `id` is required for identity; every other field may be missing.
 */
export type CamContextLayer = {
  id: string;
  effectiveName?: string | null;
  role?: string | null;
  side?: string | null;
  visible?: boolean | null;
  entityCount?: number | null;
  provenance?: CamContextProvenance | null;
};

/** One toolpath as cam_context may publish it. */
export type CamContextToolpath = {
  id: string;
  name?: string | null;
  operation?: string | null;
  tool?: string | null;
  provenance?: CamContextProvenance | null;
};

export type BrowserTab = 'sources' | 'toolpaths';

export type BrowserSourceRow = {
  kind: 'source';
  id: string;
  name: string | null;
  role: string | null;
  side: string | null;
  visible: boolean | null;
  entityCount: number | null;
  provenance: CamContextProvenance | null;
};

export type BrowserToolpathRow = {
  kind: 'toolpath';
  id: string;
  name: string | null;
  operation: string | null;
  tool: string | null;
  provenance: CamContextProvenance | null;
};

export type BrowserLoadState =
  | { status: 'idle' }
  | { status: 'loading' }
  | { status: 'ready' }
  | { status: 'error'; message: string };

export type WorkbenchState = {
  selection: ViewportSelection;
  pointer: PointerPosition;
  statusMessage: string;
  statusKind: StatusKind;
  document: DocumentStatus | null;
  recents: RecentProject[];
  settingsOpen: boolean;
  /** Operations the Browser can list; empty until a command exposes them (095 T4). */
  operations: CamOperation[];
  selectedOperationId: string | null;
  selectedBoardObjectId: string | null;
  collapsedSections: CamSectionId[];
  browserSources: BrowserSourceRow[];
  browserToolpaths: BrowserToolpathRow[];
  browserSelectedId: string | null;
  browserTab: BrowserTab;
  browserLoad: BrowserLoadState;
};

export const workbenchState: WorkbenchState = $state({
  selection: null,
  pointer: null,
  statusMessage: 'Ready',
  statusKind: 'ok',
  document: null,
  recents: [],
  settingsOpen: false,
  operations: [],
  selectedOperationId: null,
  selectedBoardObjectId: null,
  collapsedSections: [],
  browserSources: [],
  browserToolpaths: [],
  browserSelectedId: null,
  browserTab: 'sources',
  browserLoad: { status: 'idle' }
});

export function setSelection(selection: ViewportSelection) {
  workbenchState.selection = selection;
}

export function setPointerPosition(pointer: PointerPosition) {
  workbenchState.pointer = pointer;
}

export function setStatus(message: string, kind: StatusKind = 'info') {
  workbenchState.statusMessage = message;
  workbenchState.statusKind = kind;
}

export function setStatusMessage(message: string) {
  const kind: StatusKind = message.toLowerCase().startsWith('error')
    ? 'error'
    : 'info';
  setStatus(message, kind);
}

/**
 * Identity of the installed document as the app can know it today. `document_status` exposes no
 * document id (`src-tauri/src/lib.rs:145-156`), only the path, and an unsaved document has none, so
 * two distinct unsaved documents are indistinguishable here.
 */
function documentIdentity(document: DocumentStatus | null): string | null {
  return document?.path ?? null;
}

export function setDocument(document: DocumentStatus | null) {
  // Browser rows are fixed ids of the open document (`CamObjectBrowser`), so a board-object
  // selection from another document would keep highlighting a row the new document does not own.
  if (
    documentIdentity(document) !== documentIdentity(workbenchState.document)
  ) {
    workbenchState.selectedBoardObjectId = null;
  }
  workbenchState.document = document;
  if (document) {
    workbenchState.statusMessage = document.dirty ? 'Unsaved changes' : 'Ready';
    workbenchState.statusKind = document.dirty ? 'info' : 'ok';
  }
}

export async function refreshDocumentStatus(): Promise<void> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const status = await invoke<DocumentStatus>('document_status');
    setDocument(status);
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

export async function refreshRecents(): Promise<void> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const recents = await invoke<RecentProject[]>('list_recents');
    workbenchState.recents = recents;
  } catch {
    // recents are optional in shell
  }
}

export function openSettings() {
  workbenchState.settingsOpen = true;
}

export function closeSettings() {
  workbenchState.settingsOpen = false;
}

// Browser/Inspector presentation state (095 T4). It is only what the operator picked in the panels:
// no document data is duplicated here, and every setter keeps the panel and the store in one shape.
export function setOperations(operations: CamOperation[]) {
  workbenchState.operations = operations;
  const selected = workbenchState.selectedOperationId;
  if (selected !== null && !operations.some(o => o.id === selected)) {
    workbenchState.selectedOperationId = null;
  }
}

export function selectOperation(id: string | null) {
  workbenchState.selectedOperationId = id;
}

export function selectBoardObject(id: string | null) {
  workbenchState.selectedBoardObjectId = id;
}

export function isSectionCollapsed(id: CamSectionId): boolean {
  return workbenchState.collapsedSections.includes(id);
}

export function toggleSection(id: CamSectionId) {
  workbenchState.collapsedSections = isSectionCollapsed(id)
    ? workbenchState.collapsedSections.filter(section => section !== id)
    : [...workbenchState.collapsedSections, id];
}

function asObject(value: unknown): Record<string, unknown> | null {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) {
    return null;
  }
  return value as Record<string, unknown>;
}

function asString(value: unknown): string | null {
  return typeof value === 'string' ? value : null;
}

function asBool(value: unknown): boolean | null {
  return typeof value === 'boolean' ? value : null;
}

function asNumber(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function normalizeProvenance(value: unknown): CamContextProvenance | null {
  const obj = asObject(value);
  if (!obj) return null;
  const file = asString(obj.file);
  const format = asString(obj.format);
  const date = asString(obj.date);
  const hash = asString(obj.hash);
  if (file === null && format === null && date === null && hash === null) {
    return null;
  }
  return { file, format, date, hash };
}

function normalizeSourceLayer(value: unknown): BrowserSourceRow | null {
  const obj = asObject(value);
  if (!obj) return null;
  const id = asString(obj.id);
  if (!id) return null;
  return {
    kind: 'source',
    id,
    name: asString(obj.effectiveName),
    role: asString(obj.role),
    side: asString(obj.side),
    visible: asBool(obj.visible),
    entityCount: asNumber(obj.entityCount),
    provenance: normalizeProvenance(obj.provenance)
  };
}

function normalizeToolpathRow(value: unknown): BrowserToolpathRow | null {
  const obj = asObject(value);
  if (!obj) return null;
  const id = asString(obj.id);
  if (!id) return null;
  return {
    kind: 'toolpath',
    id,
    name: asString(obj.name),
    operation: asString(obj.operation),
    tool: asString(obj.tool),
    provenance: normalizeProvenance(obj.provenance)
  };
}

/**
 * Normalize the extended cam_context payload defensively.
 * Returns an error when the payload is not the expected shape (no `layers` array),
 * so the panel can report absence instead of fabricating rows.
 */
export function normalizeCamContext(
  payload: unknown
):
  | { sources: BrowserSourceRow[]; toolpaths: BrowserToolpathRow[] }
  | { error: string } {
  const obj = asObject(payload);
  if (!obj) {
    return { error: 'cam_context payload is not an object.' };
  }
  if (!Array.isArray(obj.layers)) {
    return {
      error: 'cam_context payload does not expose per-layer objects (layers).'
    };
  }
  const sources = obj.layers
    .map(normalizeSourceLayer)
    .filter((row): row is BrowserSourceRow => row !== null);

  let toolpaths: BrowserToolpathRow[] = [];
  if (Array.isArray(obj.toolpaths)) {
    toolpaths = obj.toolpaths
      .map(normalizeToolpathRow)
      .filter((row): row is BrowserToolpathRow => row !== null);
  }

  return { sources, toolpaths };
}

export function setBrowserLoading() {
  workbenchState.browserLoad = { status: 'loading' };
}

export function setBrowserError(message: string) {
  workbenchState.browserSources = [];
  workbenchState.browserToolpaths = [];
  workbenchState.browserSelectedId = null;
  workbenchState.browserLoad = { status: 'error', message };
}

export function applyCamContext(payload: unknown) {
  const normalized = normalizeCamContext(payload);
  if ('error' in normalized) {
    setBrowserError(normalized.error);
    return;
  }
  workbenchState.browserSources = normalized.sources;
  workbenchState.browserToolpaths = normalized.toolpaths;
  workbenchState.browserLoad = { status: 'ready' };

  // Keep a single selection across both lists. If the current selection no longer
  // exists, clear it. On load, show the tab that contains the selection.
  const current = workbenchState.browserSelectedId;
  if (current !== null) {
    const inSources = normalized.sources.some(r => r.id === current);
    const inToolpaths = normalized.toolpaths.some(r => r.id === current);
    if (!inSources && !inToolpaths) {
      workbenchState.browserSelectedId = null;
    }
  }
  const selected = workbenchState.browserSelectedId;
  if (selected !== null) {
    const selInSources = normalized.sources.some(r => r.id === selected);
    workbenchState.browserTab = selInSources ? 'sources' : 'toolpaths';
  } else if (
    normalized.sources.length === 0 &&
    normalized.toolpaths.length > 0
  ) {
    workbenchState.browserTab = 'toolpaths';
  } else {
    workbenchState.browserTab = 'sources';
  }
}

export function selectBrowserObject(id: string | null) {
  workbenchState.browserSelectedId = id;
}

export function setBrowserTab(tab: BrowserTab) {
  workbenchState.browserTab = tab;
}

export async function refreshCamContext(): Promise<void> {
  setBrowserLoading();
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const payload = await invoke<unknown>('cam_context');
    applyCamContext(payload);
  } catch (e) {
    if (!('__TAURI_INTERNALS__' in window)) {
      setBrowserError('Project objects are available only in the desktop app.');
      return;
    }
    setBrowserError(`cam_context unavailable: ${String(e)}`);
  }
}
