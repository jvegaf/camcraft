export type ViewportSelection = {
  kind: 'triangle';
  index: number;
  avgDepthMm: number;
} | null;

/**
 * Board-space point under the pointer, as published by `BoardCanvas`: `x`/`y` are the board plane
 * coordinates in mm. `z` is the height and has no value in the 2D board view (131 T3), so it is
 * absent there and the status bar keeps its em dash instead of claiming a height nobody measured.
 * `null` means the pointer is not over the canvas, so there is no position to report (095 T3).
 */
export type PointerPosition = { x: number; y: number; z?: number } | null;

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
 * One operation (toolpath) as the five authoring commands publish it (129 T4).
 *
 * The shape is `CamOperationDto` verbatim (`src-tauri/src/lib.rs:267-299`): the document carries the
 * id, the 1-based index, the name, the operation's own serde tag, the single tool it is bound to,
 * its cut depth and — from `cam-operations@2` — the operation object itself, with its variant's own
 * parameters. The rest of the fields are `null` today — the document stores no feed, spindle speed,
 * hit count or machine time — and a `null` is rendered as absence, never as a zero.
 */
export type CamOperation = {
  id: string;
  /** 1-based position in the document, used by the artboard's "1 · …" row prefix. */
  index: number;
  name: string;
  /** The operation's serde tag: `isolation`, `cutout`, `drilling`, … or absence. */
  operationType: string | null;
  /** The bound tool's library id, or its number in `T` notation. One value, not a list. */
  tool: string | null;
  /**
   * The operation exactly as the model stores it, in the same serde shape
   * `toolpath_set_operation` accepts: the variant's `kind` tag plus its own fields.
   *
   * This is the shape the page edits and sends back whole; it is never re-spelled here, and a
   * payload without it is absence (`null`), not an empty operation.
   */
  operation: Record<string, unknown> | null;
  zCutMm: number | null;
  plungeFeedMmPerMin: number | null;
  spindleRpm: number | null;
  hits: number | null;
  durationS: number | null;
};

/**
 * A command refusal exactly as it crossed the boundary: `{ code, message }`.
 *
 * The message is the crate's own sentence, written for an operator, so the panels show it verbatim
 * instead of re-wording it (`src-tauri/src/lib.rs:414-431`).
 */
export type CommandRefusal = { code: string; message: string };

/**
 * 154 T7 (S7, gap B6): one line (or block) the operator ran in the command console, with the
 * engine's report or the refusal's `{ code, message }` formatted with `normalizeCommandRefusal`.
 */
export type ConsoleEntry = { text: string; ok: boolean; output: string };

/** Upper bound of the console's session log, so a long session cannot grow without limit. */
export const CONSOLE_MAX_ENTRIES = 100;

/**
 * 154 T4 (S2, gap B1): one move of the machining plan as `cam_plan_generate` publishes it.
 * Coordinates are board millimetres `[x, y, z]`; `arc` names a circular move's centre and
 * orientation in the XY plane, or `null` for a straight move.
 */
export type PlanMove = {
  kind: 'rapid' | 'cut' | 'retract';
  from: [number, number, number];
  to: [number, number, number];
  arc: { center: [number, number]; ccw: boolean } | null;
};

/** One named, tool-bound run of moves in `cam-plan@1`. */
export type PlanSegment = {
  name: string;
  toolNumber: number;
  moves: PlanMove[];
};

/**
 * The `cam-plan@1` payload verbatim: the segments to draw and the totals the backend measured.
 * It is a plan, not a program: nothing here invents moves the command did not publish.
 */
export type PlanOverlay = {
  schema: 'cam-plan@1';
  segments: PlanSegment[];
  timeS: number;
  cutMm: number;
  travelMm: number;
};

/**
 * 148 T7 (S13 · G-UI-01): what the `open_gcode` command answers for a program it read: the file,
 * its move count and the machine time those moves cost.
 */
export type GcodeFileSummary = {
  path: string;
  moves: number;
  seconds: number;
};

export type RecentProject = {
  name: string;
  path: string;
  lastOpened: string;
};

/**
 * The display settings the organisms read (145 T6, S16 + S17): the grid the canvas draws and snaps
 * to, the workspace page it lays, and the units and precision its length readouts use.
 *
 * These are the effective values: absence in the stored file is the built-in default, and the
 * defaults here mirror `SettingsDto`'s (`src-tauri/src/lib.rs`), which is what a payload that
 * names none of them resolves to. The type lives beside the store because every organism — the
 * HUD, the status bar and the canvas — reads one shared copy, never its own guess.
 */
export type DisplaySettings = {
  /** Spacing of the minor grid lines along X, in millimetres (S16). */
  gridX: number;
  /** Spacing of the minor grid lines along Y, in millimetres (S16). */
  gridY: number;
  /** Distance within which a board point snaps to the grid; 0 never snaps (S16). */
  snapMax: number;
  /** The page rectangle to draw, or `null` for none. Only `A4` is declared today. */
  workspace: 'A4' | null;
  /** The unit the length readouts name (S17); the board itself stays in millimetres. */
  units: 'mm' | 'in';
  /** Decimals of the unit readouts (S17). */
  unitsPrecision: number;
  /** The interface language of the copy (S18); an unknown value falls back to `"en"`. */
  language: string;
};

export const DISPLAY_SETTINGS_DEFAULTS: DisplaySettings = {
  gridX: 1,
  gridY: 1,
  snapMax: 0,
  workspace: null,
  units: 'mm',
  unitsPrecision: 2,
  language: 'en'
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
  /**
   * Display color exactly as the model stores it (`#RRGGBB`). The layer form reads it from
   * `cam_context` (145 T5, S15); absent on a payload that cannot say.
   */
  color?: string | null;
  visible?: boolean | null;
  entityCount?: number | null;
  /**
   * The operations this layer can carry, by the model's own tags (129 T3, S7). The guard's own
   * matrix, read once by `cam_app::authoring` and published per layer, so the panel enables an
   * operation from this list instead of deciding which roles and entity kinds a tool may enter.
   * Absent on a payload that cannot say; empty when the layer carries nothing.
   */
  authorableOperations?: string[] | null;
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

/**
 * 154 T3 (S4, gap B3): the model's `OriginCorner` serde spelling on the wire (`cam_context.setupOrigin`
 * and `board_set_origin.corner`), kept as one closed set so the dialog offers only what the command
 * can apply.
 */
export type OriginCorner = 'bottom_left' | 'top_left' | 'center';

export type BrowserSourceRow = {
  kind: 'source';
  id: string;
  name: string | null;
  role: string | null;
  side: string | null;
  /** Display color as `cam_context` published it (`#RRGGBB`); optional so an older payload row still typechecks. */
  color?: string | null;
  visible: boolean | null;
  entityCount: number | null;
  /**
   * Operations the layer can carry, as `cam_context` published them; `null` when the payload did not
   * say. The Inspector offers exactly this list (129 T3, S7) and keeps no rule of its own.
   */
  authorableOperations?: string[] | null;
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
  /**
   * Zoom of the 2D board view in pixels per millimetre, as `BoardCanvas` publishes it (131 T3).
   * `null` means no view is showing a board, so the HUD reports absence instead of a number.
   */
  viewportZoom: number | null;
  /**
   * The display settings the HUD, the status bar and the canvas read (145 T6, S16 + S17), kept
   * effective: absence in the stored file already resolved to `DISPLAY_SETTINGS_DEFAULTS`.
   */
  displaySettings: DisplaySettings;
  /**
   * Bumped by the page after a fresh import (131 T3). Importing a folder replaces the document but
   * may keep the same path (`null`) and layer count, so a revision is the only signal that the
   * geometry is a new board the viewport has to read again.
   */
  boardRevision: number;
  statusMessage: string;
  statusKind: StatusKind;
  document: DocumentStatus | null;
  recents: RecentProject[];
  settingsOpen: boolean;
  toolLibraryOpen: boolean;
  /** 149 T1 (S1 · G-UI-22): whether the V-bit depth calculator is showing. */
  calculatorsOpen: boolean;
  /** 149 T2 (S2 · G-UI-18): whether the About dialog is showing. */
  aboutOpen: boolean;
  /** 149 T3 (S3 · G-UI-17): whether the Report a bug dialog is showing. */
  bugReportOpen: boolean;
  /** 154 T3 (S4, gap B3): whether the Layers dialog is showing. */
  layersOpen: boolean;
  /** 154 T3 (S4, gap B3): whether the Origin dialog is showing. */
  originOpen: boolean;
  /** 154 T6 (S6, gap B5): whether the 2-Sided dialog is showing. */
  twoSidedOpen: boolean;
  /** 154 T7 (S7, gap B6): whether the command console is showing. */
  consoleOpen: boolean;
  /** 154 T7 (S7, gap B6): the bounded session log of script runs and their reports/refusals. */
  consoleEntries: ConsoleEntry[];
  /** `cam_context.setupOrigin`, the corner the machine's XY origin sits on. */
  setupOrigin: OriginCorner | null;
  /** Last refusal of a layer edit, verbatim as `{ code, message }`. */
  layerRefusal: CommandRefusal | null;
  /** Last `board_set_origin` refusal, verbatim as `{ code, message }`. */
  originRefusal: CommandRefusal | null;
  /** Last 2-Sided geometry edit refusal, verbatim as `{ code, message }`. */
  twoSidedRefusal: CommandRefusal | null;
  /** O20, S15: whether the G-code editor window is showing (`Toggle Code Editor`, Shift+E). */
  programOpen: boolean;
  /** S2 · G-DOC-11: whether the 3D simulation window is showing. */
  simulationOpen: boolean;
  /**
   * 148 T7 (S13 · G-UI-01): the summary of the last G-code file opened, shown by the code editor
   * window. A program is not a document, so opening one never touches `document`: it only replaces
   * this summary (and `null` is nothing opened in this session).
   */
  gcodeFile: GcodeFileSummary | null;
  /** Toolpaths as `cam_operations` and the authoring commands publish them (129 T4). */
  operations: CamOperation[];
  /** Whether the operations document has been read yet, and why it could not be. */
  operationsLoad: BrowserLoadState;
  /**
   * The last refusal a mutation crossed the boundary with; a successful answer clears it, a refusal
   * sets it.
   */
  operationsRefusal: CommandRefusal | null;
  /** 154 T4 (S2, gap B1): the generated machining plan drawn by `BoardCanvas`, or absence. */
  plan: PlanOverlay | null;
  /** The last `cam_plan_generate` refusal, verbatim as `{ code, message }`. */
  planRefusal: CommandRefusal | null;
  /** Bumped on every `refreshPlan` so the 2D view redraws even when a refusal clears the plan. */
  planRevision: number;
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
  viewportZoom: null,
  displaySettings: { ...DISPLAY_SETTINGS_DEFAULTS },
  boardRevision: 0,
  statusMessage: 'Ready',
  statusKind: 'ok',
  document: null,
  recents: [],
  settingsOpen: false,
  toolLibraryOpen: false,
  calculatorsOpen: false,
  aboutOpen: false,
  bugReportOpen: false,
  layersOpen: false,
  originOpen: false,
  twoSidedOpen: false,
  consoleOpen: false,
  consoleEntries: [],
  setupOrigin: null,
  layerRefusal: null,
  originRefusal: null,
  twoSidedRefusal: null,
  programOpen: false,
  simulationOpen: false,
  gcodeFile: null,
  operations: [],
  operationsLoad: { status: 'idle' },
  operationsRefusal: null,
  plan: null,
  planRefusal: null,
  planRevision: 0,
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

/** Published by `BoardCanvas` whenever its scale changes (fit, zoom). */
export function setViewportZoom(zoom: number | null) {
  workbenchState.viewportZoom = zoom;
}

/** Signals a fresh board import so the 2D view reads the geometry again (131 T3). */
export function bumpBoardRevision() {
  workbenchState.boardRevision += 1;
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

/**
 * Close the open project locally (131 T1, S12). `Back` used to leave for the start screen; with no
 * start screen to return to, it empties the workbench instead. Everything an open document installs
 * goes with it — the document status, the cam_context layer rows, the toolpath rows and their
 * selections — so the viewport falls back to its empty state and no panel keeps a row that no
 * document owns.
 */
export function clearProject() {
  workbenchState.layersOpen = false;
  workbenchState.originOpen = false;
  workbenchState.twoSidedOpen = false;
  workbenchState.consoleOpen = false;
  workbenchState.setupOrigin = null;
  workbenchState.layerRefusal = null;
  workbenchState.originRefusal = null;
  workbenchState.twoSidedRefusal = null;
  workbenchState.document = null;
  workbenchState.selection = null;
  workbenchState.pointer = null;
  workbenchState.viewportZoom = null;
  workbenchState.operations = [];
  workbenchState.operationsLoad = { status: 'idle' };
  workbenchState.operationsRefusal = null;
  workbenchState.plan = null;
  workbenchState.planRefusal = null;
  workbenchState.selectedOperationId = null;
  workbenchState.selectedBoardObjectId = null;
  workbenchState.browserSources = [];
  workbenchState.browserToolpaths = [];
  workbenchState.browserSelectedId = null;
  workbenchState.browserLoad = { status: 'idle' };
}

export function openSettings() {
  workbenchState.settingsOpen = true;
}

export function closeSettings() {
  workbenchState.settingsOpen = false;
}

export function openToolLibrary() {
  workbenchState.toolLibraryOpen = true;
}

export function closeToolLibrary() {
  workbenchState.toolLibraryOpen = false;
}

/**
 * 149 T1 (S1 · G-UI-22): the V-bit depth calculator. Like the settings and tool library windows it
 * is a boolean in the store, so the layout mounts it once and the ribbon opens it from any route.
 */
export function openCalculators() {
  workbenchState.calculatorsOpen = true;
}

export function closeCalculators() {
  workbenchState.calculatorsOpen = false;
}

/**
 * 149 T2 (S2 · G-UI-18): the About dialog. Like the other windows it is a boolean in the store, so
 * the layout mounts it once and the ribbon opens it from any route.
 */
export function openAbout() {
  workbenchState.aboutOpen = true;
}

export function closeAbout() {
  workbenchState.aboutOpen = false;
}

/**
 * 149 T3 (S3 · G-UI-17): the Report a bug dialog. Like the other windows it is a boolean in the
 * store, so the layout mounts it once and the ribbon opens it from any route.
 */
export function openBugReport() {
  workbenchState.bugReportOpen = true;
}

export function closeBugReport() {
  workbenchState.bugReportOpen = false;
}

/** 154 T3 (S4, gap B3): the Layers and Origin dialogs, opened from the ribbon's Board group. */
export function openLayers() {
  workbenchState.layersOpen = true;
}

export function closeLayers() {
  workbenchState.layersOpen = false;
  workbenchState.layerRefusal = null;
}

export function openOrigin() {
  workbenchState.originOpen = true;
}

export function closeOrigin() {
  workbenchState.originOpen = false;
  workbenchState.originRefusal = null;
}

/** 154 T6 (S6, gap B5): the 2-Sided alignment-frame / X-reflection dialog. */
export function openTwoSided() {
  workbenchState.twoSidedOpen = true;
}

export function closeTwoSided() {
  workbenchState.twoSidedOpen = false;
  workbenchState.twoSidedRefusal = null;
}

/** 154 T7 (S7, gap B6): the command console, whose log belongs to the session, not to one open. */
export function openConsole() {
  workbenchState.consoleOpen = true;
}

export function closeConsole() {
  workbenchState.consoleOpen = false;
}

export function clearConsole() {
  workbenchState.consoleEntries = [];
}

/**
 * O20, S15 (G-JOB-17): the code editor window. It is a boolean in the store, not a page state,
 * because it lives across routes the way `settingsOpen` and `toolLibraryOpen` do.
 */
export function openProgram() {
  workbenchState.programOpen = true;
}

/// S2 · G-DOC-11: the 3D simulation window, a boolean in the store like the code editor's, so the
/// layout mounts it once and the ribbon opens it from any route.
export function openSimulation() {
  workbenchState.simulationOpen = true;
}

export function closeSimulation() {
  workbenchState.simulationOpen = false;
}

export function closeProgram() {
  workbenchState.programOpen = false;
  // The summary belongs to the window's session: closing it forgets the opened program, so
  // reopening shows the document's program again instead of a stale file's figures.
  workbenchState.gcodeFile = null;
}

/** 148 T7 (S13 · G-UI-01): the summary the code editor window shows after `Open G-Code`. */
export function setGcodeFile(file: GcodeFileSummary | null) {
  workbenchState.gcodeFile = file;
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

/** A published list of operation tags, or `null` when the payload did not publish one. */
function asStringList(value: unknown): string[] | null {
  if (!Array.isArray(value)) return null;
  return value.filter((entry): entry is string => typeof entry === 'string');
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
    color: asString(obj.color),
    visible: asBool(obj.visible),
    entityCount: asNumber(obj.entityCount),
    authorableOperations: asStringList(obj.authorableOperations),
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
function normalizeOriginCorner(value: unknown): OriginCorner | null {
  return value === 'bottom_left' || value === 'top_left' || value === 'center'
    ? value
    : null;
}

export function normalizeCamContext(payload: unknown):
  | {
      sources: BrowserSourceRow[];
      toolpaths: BrowserToolpathRow[];
      setupOrigin: OriginCorner | null;
    }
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

  return {
    sources,
    toolpaths,
    setupOrigin: normalizeOriginCorner(obj.setupOrigin)
  };
}

export function setBrowserLoading() {
  workbenchState.browserLoad = { status: 'loading' };
}

export function setBrowserError(message: string) {
  workbenchState.browserSources = [];
  workbenchState.browserToolpaths = [];
  workbenchState.browserSelectedId = null;
  workbenchState.setupOrigin = null;
  workbenchState.browserLoad = { status: 'error', message };
}

export function applyCamContext(payload: unknown) {
  const normalized = normalizeCamContext(payload);
  if ('error' in normalized) {
    setBrowserError(normalized.error);
    return;
  }
  workbenchState.browserSources = normalized.sources;
  workbenchState.setupOrigin = normalized.setupOrigin;
  // `cam_context` publishes layers, not toolpaths: `CamContextDto` has no `toolpaths` field
  // (`src-tauri/src/lib.rs:208-232`). Absence is not an empty list, so a payload that carries none
  // leaves the rows `cam_operations` published (`applyOperationsPayload`) in place.
  if (Array.isArray(asObject(payload)?.toolpaths)) {
    applyToolpathRows(normalized.toolpaths);
  }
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
  // One selection across both lists (L10): a toolpath row is also the Inspector's subject, and a
  // source row is not a toolpath, so the Inspector shows none rather than the last one picked.
  const isOperation =
    id !== null &&
    workbenchState.operations.some(operation => operation.id === id);
  workbenchState.selectedOperationId = isOperation ? id : null;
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

/** The answer every document mutation crosses the boundary with (`GeometryEditDto`). */
type GeometryEdit = { document: DocumentStatus };

/**
 * Hide or show one source layer (`layer_set_visible`), as one undoable document step.
 *
 * The command answers the document it wrote, so its status is installed and the Browser re-reads
 * `cam_context` instead of flipping the row locally. The board revision refetches the 2D view: the
 * hidden layer keeps its place in the board bounds, so the view redraws without refitting.
 *
 * A refusal answers `false` and writes nothing: the row keeps its displayed state and the board is
 * not refetched. `invokeLayerEdit` keeps the refusal readable on the status line.
 */
export async function setLayerVisible(
  layerId: string,
  visible: boolean
): Promise<boolean> {
  return invokeLayerEdit('layer_set_visible', { layerId, visible });
}

// The toolpath document (129 T4, S4 + S6). Five commands author a toolpath — `toolpath_add`,
// `toolpath_set_operation`, `toolpath_set_name`, `toolpath_set_tool`, `toolpath_delete` — and every
// one of them answers the same `cam-operations@2` payload `cam_operations` publishes
// (`src-tauri/src/lib.rs:354-392`: one reading, shared by the list command and the five mutations).
// So the answer is the state: the panels render what the command returned and never patch a row from
// the request, and a refusal leaves the list exactly as it was.

/** One row of `cam-operations@2`, or `null` when it has no identity to address it by. */
function normalizeOperation(value: unknown): CamOperation | null {
  const obj = asObject(value);
  if (!obj) return null;
  const id = asString(obj.id);
  const name = asString(obj.name);
  const operationType = asString(obj.operationType);
  const tool = asString(obj.tool);
  const index = asNumber(obj.index);
  if (!id || name === null || index === null) {
    return null;
  }
  return {
    id,
    index,
    name,
    operationType,
    tool,
    operation: asObject(obj.operation),
    zCutMm: asNumber(obj.zCutMm),
    plungeFeedMmPerMin: asNumber(obj.plungeFeedMmPerMin),
    spindleRpm: asNumber(obj.spindleRpm),
    hits: asNumber(obj.hits),
    durationS: asNumber(obj.durationS)
  };
}

/**
 * Normalize the `cam-operations@2` payload.
 *
 * Returns an error only when the payload is not the operations document (not an object, or without
 * an `operations` array); that is the fact "unreadable", which the panel reports instead of showing
 * an empty list. A row that is not an object, or has no id, name, or 1-based index, cannot be
 * addressed as a toolpath and is skipped. Every other missing field stays `null` (absence), so a
 * real toolpath is never hidden because its operation type or tool is absent.
 */
export function normalizeOperationsPayload(
  payload: unknown
): { operations: CamOperation[] } | { error: string } {
  const obj = asObject(payload);
  if (!obj) {
    return { error: 'cam_operations payload is not an object.' };
  }
  if (!Array.isArray(obj.operations)) {
    return {
      error:
        'cam_operations payload does not expose a toolpath list (operations).'
    };
  }
  const operations = obj.operations
    .map(normalizeOperation)
    .filter((operation): operation is CamOperation => operation !== null);
  return { operations };
}

/** A refusal as the command crossed the boundary with it, or the real cause of anything else. */
export function normalizeCommandRefusal(error: unknown): CommandRefusal {
  const obj = asObject(error);
  const code = asString(obj?.code);
  const message = asString(obj?.message);
  if (code !== null && message !== null) {
    return { code, message };
  }
  return { code: 'command_failed', message: String(error) };
}

/** The Browser's toolpath rows, read off the same payload the Inspector renders. */
function toolpathRow(operation: CamOperation): BrowserToolpathRow {
  return {
    kind: 'toolpath',
    id: operation.id,
    name: operation.name,
    operation: operation.operationType,
    tool: operation.tool,
    provenance: null
  };
}

/**
 * Install the toolpath rows and drop a selection the new list no longer holds.
 *
 * A selection that pointed at a toolpath the document has removed would keep a panel editing
 * something that is not there; a source selection is left alone because these rows never removed it.
 */
function applyToolpathRows(rows: BrowserToolpathRow[]) {
  const previous = workbenchState.browserToolpaths;
  workbenchState.browserToolpaths = rows;
  const selected = workbenchState.browserSelectedId;
  if (
    selected !== null &&
    previous.some(row => row.id === selected) &&
    !rows.some(row => row.id === selected)
  ) {
    workbenchState.browserSelectedId = null;
  }
}

/** Install an operations document, or report why it is not one. */
function applyOperationsPayload(payload: unknown) {
  // Every successful command answer passes through here, so an earlier refusal is stale: the
  // document has just been re-read, and the panel must not keep an error about a state that no
  // longer exists. Only a refused command sets a refusal again (in `invokeToolpathCommand`).
  workbenchState.operationsRefusal = null;
  const normalized = normalizeOperationsPayload(payload);
  if ('error' in normalized) {
    workbenchState.operations = [];
    workbenchState.selectedOperationId = null;
    applyToolpathRows([]);
    workbenchState.operationsLoad = {
      status: 'error',
      message: normalized.error
    };
    return;
  }
  setOperations(normalized.operations);
  applyToolpathRows(normalized.operations.map(toolpathRow));
  workbenchState.operationsLoad = { status: 'ready' };
}

function setOperationsError(message: string) {
  workbenchState.operations = [];
  workbenchState.selectedOperationId = null;
  applyToolpathRows([]);
  workbenchState.operationsLoad = { status: 'error', message };
}

function asPoint3(value: unknown): [number, number, number] | null {
  if (!Array.isArray(value) || value.length !== 3) return null;
  const x = asNumber(value[0]);
  const y = asNumber(value[1]);
  const z = asNumber(value[2]);
  if (x === null || y === null || z === null) return null;
  return [x, y, z];
}

function asPoint2(value: unknown): [number, number] | null {
  if (!Array.isArray(value) || value.length !== 2) return null;
  const x = asNumber(value[0]);
  const y = asNumber(value[1]);
  if (x === null || y === null) return null;
  return [x, y];
}

function normalizePlanMove(
  value: unknown,
  where: string
): PlanMove | { error: string } {
  const obj = asObject(value);
  if (!obj) return { error: `${where} is not an object.` };
  const kind = obj.kind;
  if (kind !== 'rapid' && kind !== 'cut' && kind !== 'retract') {
    return { error: `${where} has an unknown move kind.` };
  }
  const from = asPoint3(obj.from);
  const to = asPoint3(obj.to);
  if (!from || !to) return { error: `${where} has invalid coordinates.` };
  let arc: PlanMove['arc'] = null;
  if (obj.arc !== null && obj.arc !== undefined) {
    const arcObj = asObject(obj.arc);
    const center = arcObj ? asPoint2(arcObj.center) : null;
    const ccw = arcObj ? asBool(arcObj.ccw) : null;
    if (!center || ccw === null) {
      return { error: `${where} has an invalid arc.` };
    }
    arc = { center, ccw };
  }
  return { kind, from, to, arc };
}

/**
 * Normalize the `cam-plan@1` payload defensively.
 *
 * A malformed plan is reported as an error rather than installed: a move with a wrong kind or a
 * coordinate that is not a finite number would draw geometry the backend never generated. Missing
 * `arc` is treated as the DTO's `null` (no arc), while a present malformed `arc` is refused.
 */
export function normalizePlanPayload(
  payload: unknown
): { plan: PlanOverlay } | { error: string } {
  const obj = asObject(payload);
  if (!obj) {
    return { error: 'cam_plan_generate payload is not an object.' };
  }
  if (obj.schema !== 'cam-plan@1') {
    return { error: 'cam_plan_generate payload is not a cam-plan@1 plan.' };
  }
  if (!Array.isArray(obj.segments)) {
    return {
      error:
        'cam_plan_generate payload does not expose a segment list (segments).'
    };
  }
  const timeS = asNumber(obj.timeS);
  const cutMm = asNumber(obj.cutMm);
  const travelMm = asNumber(obj.travelMm);
  if (timeS === null || cutMm === null || travelMm === null) {
    return {
      error: 'cam_plan_generate payload does not publish numeric totals.'
    };
  }
  const segments: PlanSegment[] = [];
  for (const [index, entry] of obj.segments.entries()) {
    const segment = asObject(entry);
    const name = segment ? asString(segment.name) : null;
    const toolNumber = segment ? asNumber(segment.toolNumber) : null;
    const moves = segment ? segment.moves : null;
    if (name === null || toolNumber === null || !Array.isArray(moves)) {
      return { error: `cam_plan_generate segment ${index} is malformed.` };
    }
    const normalizedMoves: PlanMove[] = [];
    for (const [moveIndex, rawMove] of moves.entries()) {
      const move = normalizePlanMove(
        rawMove,
        `cam_plan_generate segment ${index} move ${moveIndex}`
      );
      if ('error' in move) return move;
      normalizedMoves.push(move);
    }
    segments.push({ name, toolNumber, moves: normalizedMoves });
  }
  return { plan: { schema: 'cam-plan@1', segments, timeS, cutMm, travelMm } };
}

/**
 * 154 T4 (S2, gap B1): generate the machining plan through `cam_plan_generate` and publish it to
 * the canvas. A refusal (for example `no_toolpaths`) clears any stale plan, is kept verbatim via
 * `normalizeCommandRefusal` and is shown on the status line; either way the revision is bumped so
 * the view never keeps an old overlay after a failed regeneration.
 */
export async function refreshPlan(): Promise<void> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const payload = await invoke<unknown>('cam_plan_generate');
    const normalized = normalizePlanPayload(payload);
    if ('error' in normalized) {
      workbenchState.plan = null;
      workbenchState.planRefusal = {
        code: 'plan_invalid',
        message: normalized.error
      };
      setStatus(`Error: plan_invalid: ${normalized.error}`, 'error');
    } else {
      workbenchState.plan = normalized.plan;
      workbenchState.planRefusal = null;
    }
  } catch (error) {
    const refusal = normalizeCommandRefusal(error);
    workbenchState.plan = null;
    workbenchState.planRefusal = refusal;
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
  } finally {
    workbenchState.planRevision += 1;
  }
}

/**
 * Run one toolpath command and render the document it answers with.
 *
 * A refusal is kept as `{ code, message }` and the list is left untouched: the refusal is the
 * command's own sentence, so nothing here re-words it or compensates for it.
 *
 * Answers whether the document was applied, so the caller can act on the state the command
 * returned and never on what it hoped was written.
 */
async function invokeToolpathCommand(
  command: string,
  args: Record<string, unknown>
): Promise<boolean> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const payload = await invoke<unknown>(command, args);
    applyOperationsPayload(payload);
    return true;
  } catch (error) {
    workbenchState.operationsRefusal = normalizeCommandRefusal(error);
    return false;
  }
}

/** Read the toolpath list the commands publish. */
export async function refreshOperations(): Promise<void> {
  workbenchState.operationsLoad = { status: 'loading' };
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const payload = await invoke<unknown>('cam_operations');
    applyOperationsPayload(payload);
  } catch (e) {
    if (!('__TAURI_INTERNALS__' in window)) {
      setOperationsError('Toolpaths are available only in the desktop app.');
      return;
    }
    setOperationsError(`cam_operations unavailable: ${String(e)}`);
  }
}

/** `toolpath_set_name` `{ toolpathId, name }`: a blank name is the command's refusal to make. */
export async function renameToolpath(
  toolpathId: string,
  name: string
): Promise<void> {
  await invokeToolpathCommand('toolpath_set_name', { toolpathId, name });
}

/** `toolpath_set_tool` `{ toolpathId, toolId, toolNumber }`. */
export async function retoolToolpath(
  toolpathId: string,
  toolId: string | null,
  toolNumber: number
): Promise<void> {
  await invokeToolpathCommand('toolpath_set_tool', {
    toolpathId,
    toolId,
    toolNumber
  });
}

/** `toolpath_delete` `{ toolpathId }`. */
export async function deleteToolpath(toolpathId: string): Promise<void> {
  await invokeToolpathCommand('toolpath_delete', { toolpathId });
}

/**
 * The identifier a new toolpath gets, derived from what the operator typed and nothing else.
 *
 * `toolpath_add` requires the caller to supply `toolpathId`, and an identifier is not a measurement,
 * so it is a deterministic function of the name: upper-cased, runs of anything that is not a letter
 * or a digit collapsed to `-`. Two different names can derive the same id ("Top isolation" and
 * "top-isolation"), and that is safe to surface: the command refuses a duplicate id in its own
 * sentence and the panel shows it verbatim, so the operator renames instead of the UI silently
 * appending a counter that nothing chose.
 *
 * A name with no letter or digit has no slug to derive, so the trimmed name itself is used: still
 * the operator's input, never a generated number.
 */
export function toolpathIdFor(name: string): string {
  const trimmed = name.trim();
  const slug = trimmed
    .toUpperCase()
    .replace(/[^A-Z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
  return `TP-${slug === '' ? trimmed : slug}`;
}

/** One request to author a toolpath from the selected layer (129 T4, S4 + S6). */
export type AddToolpathRequest = {
  toolpathId: string;
  name: string;
  /** The layer the selection addresses; `entityIds` is the other, mutually exclusive mode. */
  layerId: string;
  toolId: string | null;
  toolNumber: number;
  /** The variant's own serde shape, exactly as the Inspector built it. */
  operation: Record<string, unknown>;
};

/**
 * `toolpath_add` `{ request: { toolpathId, name, layerId, toolId, toolNumber, operation } }`.
 *
 * The new toolpath becomes the Inspector's subject only when the document the command returned
 * holds it: a refused add leaves the selection where it was, and the refusal is on screen.
 */
export async function addToolpath(request: AddToolpathRequest): Promise<void> {
  const applied = await invokeToolpathCommand('toolpath_add', {
    request: { ...request }
  });
  if (
    applied &&
    workbenchState.operations.some(o => o.id === request.toolpathId)
  ) {
    selectBrowserObject(request.toolpathId);
  }
}

/** `toolpath_set_operation` `{ toolpathId, operation }`: the whole object, as published. */
export async function setToolpathOperation(
  toolpathId: string,
  operation: Record<string, unknown>
): Promise<void> {
  await invokeToolpathCommand('toolpath_set_operation', {
    toolpathId,
    operation
  });
}

// --- 145 T5 (S14): the autosave tick -----------------------------------------------------------
//
// Autosave is a flag plus one command: the host decides whether a tick writes (autosave on, unsaved
// changes, a file to write into), and the page only offers ticks on a timer. This module keeps the
// one offer the page makes and the constant it installs, so the timer wiring in `+page.svelte` is
// two lines and the behaviour is testable without fake timers.

/** How often the page offers the host an autosave tick. */
export const AUTOSAVE_INTERVAL_MS = 30_000;

/**
 * One autosave tick: ask the host to write the open document to disk under the command's own rules.
 *
 * The page never decides what may be written — `autosave_document` answers the document status
 * either way, and this offer only relays it. An answer whose dirty flag went false is an autosave
 * that happened; an answer that still says dirty is a tick that did nothing (no flag, no changes,
 * no file to write into), and it is not claimed as one. A refusal is surfaced verbatim and the
 * document on screen stays exactly as it was: a failed write never claims "saved".
 *
 * Answers whether the command was reached, so a caller can tell a silent no-document tick from a
 * relayed answer.
 */
export async function runAutosave(): Promise<boolean> {
  if (!workbenchState.document) return false;
  const wasDirty = workbenchState.document.dirty;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const status = await invoke<DocumentStatus>('autosave_document');
    setDocument(status);
    if (wasDirty && !status.dirty) {
      setStatus('Autosaved', 'ok');
    }
    return true;
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
    return false;
  }
}

// --- 145 T5 (S15): the layer form's writable properties -----------------------------------------
//
// A layer carries four writable properties and each answers to its own command: `layer_set_visible`
// (already above), `layer_set_role`, `layer_set_side` and `layer_set_color`. Every one of them
// answers the same `cam-geometry@1` payload the visibility command answers, so the Browser's rows
// after a write are the re-read `cam_context` rows — never a locally patched row — and a refusal
// writes nothing: the row keeps its displayed state and the board is not refetched.

/**
 * One layer-property mutation: send the command, install the document it answered with, and let
 * the Browser re-read `cam_context` for its rows.
 *
 * The board revision is bumped with the document status because a hidden layer still counts
 * towards the board bounds (`setLayerVisible` above shows the same pattern). A refusal answers
 * `false` and the refusal sentence is the command's own, kept for the panels that show it.
 */
async function invokeLayerEdit(
  command: string,
  args: Record<string, unknown>
): Promise<boolean> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const edit = await invoke<GeometryEdit>(command, args);
    setDocument(edit.document);
    bumpBoardRevision();
    workbenchState.layerRefusal = null;
    await refreshCamContext();
    return true;
  } catch (error) {
    const refusal = normalizeCommandRefusal(error);
    workbenchState.layerRefusal = refusal;
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
    return false;
  }
}

/** `layer_rename` `{ layerId, name }`: a blank or duplicate name is the command's refusal. */
export async function renameLayer(
  layerId: string,
  name: string
): Promise<boolean> {
  return invokeLayerEdit('layer_rename', { layerId, name });
}

/** `layer_set_role` `{ layerId, role }`: the model's own serde tag, never a free-text guess. */
export async function setLayerRole(
  layerId: string,
  role: string
): Promise<boolean> {
  return invokeLayerEdit('layer_set_role', { layerId, role });
}

/** `layer_set_side` `{ layerId, side }`: the model's own serde tag, never a free-text guess. */
export async function setLayerSide(
  layerId: string,
  side: string
): Promise<boolean> {
  return invokeLayerEdit('layer_set_side', { layerId, side });
}

/** `layer_set_color` `{ layerId, color }`: a value that is not `#RRGGBB` is the command's refusal. */
export async function setLayerColor(
  layerId: string,
  color: string
): Promise<boolean> {
  return invokeLayerEdit('layer_set_color', { layerId, color });
}

// --- 154 T3 (S4, gap B3): the setup origin -----------------------------------------------------

/** The three corners `board_set_origin` accepts, paired with their operator-facing names. */
export const ORIGIN_CORNERS: { corner: OriginCorner; label: string }[] = [
  { corner: 'bottom_left', label: 'Bottom left' },
  { corner: 'top_left', label: 'Top left' },
  { corner: 'center', label: 'Center' }
];

export function originLabel(corner: OriginCorner | null): string {
  return ORIGIN_CORNERS.find(item => item.corner === corner)?.label ?? '—';
}

/**
 * Set the board's machine XY origin (`board_set_origin`) as one undoable document step.
 *
 * The command answers the same `GeometryEditDto` the layer commands answer, so its document status
 * is installed and `cam_context` is re-read for the value the dialog and status bar show. A refusal
 * is kept verbatim through `normalizeCommandRefusal` and leaves the published origin untouched.
 */
export async function setBoardOrigin(corner: OriginCorner): Promise<boolean> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const edit = await invoke<GeometryEdit>('board_set_origin', { corner });
    setDocument(edit.document);
    bumpBoardRevision();
    workbenchState.originRefusal = null;
    await refreshCamContext();
    setStatus(`Setup origin: ${originLabel(workbenchState.setupOrigin)}`, 'ok');
    return true;
  } catch (error) {
    const refusal = normalizeCommandRefusal(error);
    workbenchState.originRefusal = refusal;
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
    return false;
  }
}

// --- 154 T6 (S6, gap B5): the 2-Sided alignment frame and X reflection --------------------------
//
// The board's actual entity ids live in `board_geometry` (layer contours, drills and slots), which
// is the payload the 2D canvas reads, so both commands address exactly the geometry the backend
// holds — never an id guessed from a layer's entity count. Every successful answer is the same
// `GeometryEditDto` the layer commands answer; a refusal is kept verbatim and writes nothing.

type GeometryEntityRef = { id: string };
type GeometryLayerPayload = {
  id: string;
  contours?: GeometryEntityRef[];
  drills?: GeometryEntityRef[];
  slots?: GeometryEntityRef[];
};
type BoardGeometryPayload = { layers?: GeometryLayerPayload[] };

/** The entity ids published for the requested layers, in payload order and without repeats. */
function entityIdsOfLayers(
  layers: GeometryLayerPayload[],
  layerIds: string[]
): string[] {
  const ids = new Set<string>();
  for (const layer of layers) {
    if (!layerIds.includes(layer.id)) continue;
    for (const group of [layer.contours, layer.drills, layer.slots]) {
      for (const entity of group ?? []) ids.add(entity.id);
    }
  }
  return [...ids];
}

/** Fresh `frame1..` ids, skipping any prefix collision in the open document. */
function mintFrameIds(usedIds: Iterable<string>, count = 4): string[] {
  const taken = new Set(usedIds);
  const minted: string[] = [];
  for (let n = 1; minted.length < count; n += 1) {
    const candidate = `frame${n}`;
    if (!taken.has(candidate)) {
      taken.add(candidate);
      minted.push(candidate);
    }
  }
  return minted;
}

/** One request to create the four symmetric alignment drills (FlatCAM's ±25, ±20, Ø0.3 mm). */
export type AlignmentFrameRequest = {
  layerId: string;
  x: number;
  y: number;
  diameter: number;
};

/**
 * Create the 4-hole alignment frame through four `geometry_add_drill` calls, one drill each.
 *
 * The ids are minted against the document's own entity ids so an existing `frame1` cannot clash;
 * the document status installed is the one the backend answered with, and the board revision and
 * `cam_context` are refreshed only after the writes succeeded. If a later add fails, the drills
 * already created in this attempt are removed through one compensating `geometry_delete` so a
 * retry can reuse the same ids; the original refusal is still the one reported on the status line.
 * A refusal answers `false` and is shown verbatim.
 */
export async function addAlignmentFrame(
  request: AlignmentFrameRequest
): Promise<boolean> {
  const createdIds: string[] = [];
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const geometry = await invoke<BoardGeometryPayload>('board_geometry');
    const layers = geometry?.layers ?? [];
    const ids = mintFrameIds(
      entityIdsOfLayers(
        layers,
        layers.map(layer => layer.id)
      )
    );
    const corners = [
      { x: -request.x, y: request.y },
      { x: request.x, y: request.y },
      { x: -request.x, y: -request.y },
      { x: request.x, y: -request.y }
    ];
    for (const [index, corner] of corners.entries()) {
      const edit = await invoke<GeometryEdit>('geometry_add_drill', {
        request: {
          layerId: request.layerId,
          entityId: ids[index],
          x: corner.x,
          y: corner.y,
          diameter: request.diameter
        }
      });
      createdIds.push(ids[index]);
      setDocument(edit.document);
    }
    bumpBoardRevision();
    workbenchState.twoSidedRefusal = null;
    await refreshCamContext();
    setStatus(`Alignment frame: 4 drills added to ${request.layerId}`, 'ok');
    return true;
  } catch (error) {
    const refusal = normalizeCommandRefusal(error);
    workbenchState.twoSidedRefusal = refusal;
    let rolledBack = true;
    if (createdIds.length > 0) {
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const reverted = await invoke<GeometryEdit>('geometry_delete', {
          request: { entityIds: createdIds }
        });
        setDocument(reverted.document);
      } catch {
        rolledBack = false;
      }
      bumpBoardRevision();
      await refreshCamContext();
      setStatus(
        rolledBack
          ? `Error: ${refusal.code}: ${refusal.message}`
          : `Error: ${refusal.code}: ${refusal.message} (${createdIds.length} of 4 drills added; rollback failed)`,
        'error'
      );
    } else {
      setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
    }
    return false;
  }
}

/**
 * Mirror the entity ids of the chosen layers about x = 0 (`axis: 'X'`) as one undoable step.
 *
 * The command's own refusal (for example an empty selection) is shown verbatim and leaves the
 * document, the board revision and `cam_context` untouched.
 */
export async function mirrorLayerX(layerIds: string[]): Promise<boolean> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const geometry = await invoke<BoardGeometryPayload>('board_geometry');
    const entityIds = entityIdsOfLayers(geometry?.layers ?? [], layerIds);
    const edit = await invoke<GeometryEdit>('geometry_mirror', {
      request: { entityIds, x: 0, y: 0, axis: 'X' }
    });
    setDocument(edit.document);
    bumpBoardRevision();
    workbenchState.twoSidedRefusal = null;
    await refreshCamContext();
    setStatus(`Reflected in X: ${entityIds.length} entities mirrored`, 'ok');
    return true;
  } catch (error) {
    const refusal = normalizeCommandRefusal(error);
    workbenchState.twoSidedRefusal = refusal;
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
    return false;
  }
}

// --- 145 T6 (S16 + S17): the display settings the organisms read --------------------------------
//
// The grid steps, the snap distance, the workspace page and the units are one stored block the
// host publishes through `get_settings`. The store keeps the effective values — absence in the
// stored file already resolved to the built-in defaults — so the HUD, the status bar and the
// canvas never guess them apart and never each read the file on their own.

/** Install the display settings the store publishes; used by the loader and the tests. */
export function setDisplaySettings(displaySettings: DisplaySettings) {
  workbenchState.displaySettings = displaySettings;
}

/**
 * Resolve a `get_settings` payload into the effective display settings: only the values the app
 * declares survive, everything else falls back to the built-in default it mirrors. A malformed
 * number never reaches the grid, an unknown unit is not an inch, an unknown page is not a sheet,
 * and the precision stays inside the range the readouts accept.
 */
export function normalizeDisplaySettings(payload: unknown): DisplaySettings {
  const obj = asObject(payload) ?? {};
  const gridX = asNumber(obj.gridX);
  const gridY = asNumber(obj.gridY);
  const snapMax = asNumber(obj.snapMax);
  const precision = asNumber(obj.unitsPrecision);
  return {
    gridX:
      gridX !== null && gridX > 0 ? gridX : DISPLAY_SETTINGS_DEFAULTS.gridX,
    gridY:
      gridY !== null && gridY > 0 ? gridY : DISPLAY_SETTINGS_DEFAULTS.gridY,
    snapMax:
      snapMax !== null && snapMax >= 0
        ? snapMax
        : DISPLAY_SETTINGS_DEFAULTS.snapMax,
    workspace: obj.workspace === 'A4' ? 'A4' : null,
    units: obj.units === 'in' ? 'in' : DISPLAY_SETTINGS_DEFAULTS.units,
    unitsPrecision:
      precision !== null && precision >= 0 && precision <= 6
        ? precision
        : DISPLAY_SETTINGS_DEFAULTS.unitsPrecision,
    // 145 T6 (S18): an unknown or absent language is English, and nothing throws — an absent
    // catalogue leaves the interface in English. The catalogue lookup itself falls back too, so
    // the guard here and the one in `i18n` are the same rule at two depths.
    language: obj.language === 'es' ? 'es' : DISPLAY_SETTINGS_DEFAULTS.language
  };
}

/**
 * Read the display settings the host stores into the workbench store.
 *
 * A failed read keeps whatever the store had: a refusal is never a silent reset to the defaults.
 * The canvas offers this on mount, so the stored grid and units are in place before the operator
 * opens the dialog again.
 */
export async function refreshDisplaySettings(): Promise<boolean> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const payload = await invoke<unknown>('get_settings');
    setDisplaySettings(normalizeDisplaySettings(payload));
    return true;
  } catch {
    return false;
  }
}

// --- 154 T7 (S7, gap B6): the command console --------------------------------------------------

type InlineScriptResult = {
  schema: string;
  report: string;
  notices: string;
};

function appendConsoleEntry(entry: ConsoleEntry): void {
  workbenchState.consoleEntries = [
    ...workbenchState.consoleEntries,
    entry
  ].slice(-CONSOLE_MAX_ENTRIES);
}

/**
 * Run the operator's script text over the open document as one transaction.
 *
 * `script_run_inline` replaces the document only when every line was accepted, and answers the
 * engine's report and notices; a refusal is `{ code, message }` with the `line L:C` diagnostic
 * naming the line that stopped the run. Every attempt appends one entry to the bounded session
 * log, and a successful run refreshes `document` and `cam_context` the same way `invokeLayerEdit`
 * does, because a script may have changed the open document.
 *
 * The invoke and the post-commit refresh are separate phases: once `script_run_inline` resolves,
 * the command is already committed (possibly non-idempotent), so a refresh failure is reported on
 * the status line alone and never turns the run into a refusal the operator could retry.
 */
export async function runConsoleScript(text: string): Promise<boolean> {
  let result: InlineScriptResult;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    result = await invoke<InlineScriptResult>('script_run_inline', {
      request: { text }
    });
  } catch (error) {
    const refusal = normalizeCommandRefusal(error);
    const output = `${refusal.code}: ${refusal.message}`;
    appendConsoleEntry({ text, ok: false, output });
    setStatus(`Error: ${output}`, 'error');
    return false;
  }

  const output = [result.report, result.notices]
    .filter(part => typeof part === 'string' && part.trim() !== '')
    .join('\n');
  appendConsoleEntry({ text, ok: true, output });

  // Establish the committed run's own status before refreshing: an error left on the status bar
  // by an earlier refusal is not a refresh failure of this run, and only a new error (or a new
  // browser-load failure) produced during this refresh phase counts as one.
  const priorBrowserLoad = workbenchState.browserLoad;
  setStatus(output || 'Script ran', 'ok');
  let refreshError: string | null = null;
  try {
    await refreshDocumentStatus();
    bumpBoardRevision();
    await refreshCamContext();
  } catch (error) {
    const refusal = normalizeCommandRefusal(error);
    refreshError = `${refusal.code}: ${refusal.message}`;
  }
  // Both refresh helpers report their own bridge errors instead of throwing: one through the
  // status line, the other through the browser load state. Keep either visible rather than
  // overwriting it with the script's report.
  if (refreshError === null && workbenchState.statusKind === 'error') {
    refreshError = workbenchState.statusMessage.replace(/^(?:Error:\s*)+/, '');
  }
  if (
    refreshError === null &&
    workbenchState.browserLoad.status === 'error' &&
    workbenchState.browserLoad !== priorBrowserLoad
  ) {
    refreshError = workbenchState.browserLoad.message;
  }
  if (refreshError !== null) {
    setStatus(
      `Script ran, but refreshing the view failed: ${refreshError}`,
      'error'
    );
    return true;
  }
  setStatus(output || 'Script ran', 'ok');
  return true;
}
