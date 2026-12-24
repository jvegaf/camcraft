import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { CamOperation, DocumentStatus } from './workbench.svelte';
import {
  AUTOSAVE_INTERVAL_MS,
  addAlignmentFrame,
  addToolpath,
  applyCamContext,
  CONSOLE_MAX_ENTRIES,
  clearConsole,
  clearProject,
  closeAbout,
  closeBugReport,
  closeCalculators,
  closeConsole,
  closeLayers,
  closeOrigin,
  closeToolLibrary,
  closeTwoSided,
  DISPLAY_SETTINGS_DEFAULTS,
  deleteToolpath,
  mirrorLayerX,
  normalizeCamContext,
  normalizeCommandRefusal,
  normalizeDisplaySettings,
  normalizeOperationsPayload,
  normalizePlanPayload,
  openAbout,
  openBugReport,
  openCalculators,
  openConsole,
  openLayers,
  openOrigin,
  openToolLibrary,
  openTwoSided,
  refreshCamContext,
  refreshDisplaySettings,
  refreshOperations,
  refreshPlan,
  renameLayer,
  renameToolpath,
  retoolToolpath,
  runAutosave,
  runConsoleScript,
  selectBoardObject,
  selectBrowserObject,
  selectOperation,
  setBoardOrigin,
  setBrowserTab,
  setDisplaySettings,
  setDocument,
  setLayerColor,
  setLayerRole,
  setLayerSide,
  setLayerVisible,
  setOperations,
  setPointerPosition,
  setStatus,
  setStatusMessage,
  setToolpathOperation,
  toggleSection,
  toolpathIdFor,
  workbenchState
} from './workbench.svelte';
import {
  cancelMeasure,
  clearBrowserSelection,
  deleteSelectedEntity,
  pruneLayerSelection,
  recordMeasurePoint,
  selectAllVisibleLayers,
  selectBoardObjectAt,
  selectEntityAt,
  toggleMeasure,
  workbenchView
} from './workbenchView.svelte';

// Vitest runs with `passWithNoTests: false`, so this file is also the proof that the frontend gate has
// something to run: an empty suite is a gate that says "green" without having looked at anything.
describe('workbench status line', () => {
  beforeEach(() => {
    setStatus('Listo', 'ok');
  });

  it('reads a message that starts with "error" as an error', () => {
    setStatusMessage('Error: no project open');

    expect(workbenchState.statusMessage).toBe('Error: no project open');
    expect(workbenchState.statusKind).toBe('error');
  });

  it('leaves an ordinary message as info', () => {
    setStatusMessage('Listo');

    expect(workbenchState.statusKind).toBe('info');
  });
});

// The status bar coordinates (095 T3) come from the canvas pointer, so the store needs a real place
// to keep the point the renderer publishes and to clear it when the pointer leaves the canvas.
describe('workbench pointer position', () => {
  it('starts unknown and keeps the point the canvas publishes', () => {
    setPointerPosition(null);
    expect(workbenchState.pointer).toBeNull();

    setPointerPosition({ x: 42.8, y: 31.2, z: 0 });
    expect(workbenchState.pointer).toEqual({ x: 42.8, y: 31.2, z: 0 });

    setPointerPosition(null);
    expect(workbenchState.pointer).toBeNull();
  });
});

// The Browser and the Inspector need presentation state that belongs to the workbench store (095
// T4): which sections are collapsed, which board object and which operation are selected. Nothing
// here duplicates document data; it is only what the operators picked in the panels.
// The shape is `CamOperationDto` verbatim (`src-tauri/src/lib.rs:273-296`), which is the only
// operation the app can know: `operationType`, one bound `tool`, and the parameters the document
// carries. Everything the document does not carry is `null` and must render as absence.
const operation: CamOperation = {
  id: 'op-1',
  index: 1,
  name: 'Profile outline',
  operationType: 'cutout',
  tool: 'T1',
  operation: null,
  zCutMm: null,
  plungeFeedMmPerMin: null,
  spindleRpm: null,
  hits: null,
  durationS: null
};

describe('workbench CAM object presentation state', () => {
  beforeEach(() => {
    workbenchState.operations = [];
    workbenchState.selectedOperationId = null;
    workbenchState.selectedBoardObjectId = null;
    workbenchState.collapsedSections = [];
  });

  it('toggles a browser section open and closed', () => {
    toggleSection('board');
    expect(workbenchState.collapsedSections).toEqual(['board']);

    toggleSection('setup');
    expect(workbenchState.collapsedSections).toEqual(['board', 'setup']);

    toggleSection('board');
    expect(workbenchState.collapsedSections).toEqual(['setup']);
  });

  it('keeps the selected board object and operation', () => {
    selectBoardObject('size');
    selectOperation('op-1');

    expect(workbenchState.selectedBoardObjectId).toBe('size');
    expect(workbenchState.selectedOperationId).toBe('op-1');

    selectBoardObject(null);
    selectOperation(null);
    expect(workbenchState.selectedBoardObjectId).toBeNull();
    expect(workbenchState.selectedOperationId).toBeNull();
  });

  it('drops an operation selection the new operation list no longer has', () => {
    setOperations([operation]);
    selectOperation('op-1');
    expect(workbenchState.selectedOperationId).toBe('op-1');

    setOperations([]);
    expect(workbenchState.selectedOperationId).toBeNull();
  });
});

// The tool library window mirrors the settings window: it is just presentation state the
// workbench store owns, so the layout can mount it once and any route/command can open it.
describe('workbench tool library window state', () => {
  beforeEach(() => {
    closeToolLibrary();
  });

  it('starts closed and toggles open/closed', () => {
    expect(workbenchState.toolLibraryOpen).toBe(false);

    openToolLibrary();
    expect(workbenchState.toolLibraryOpen).toBe(true);

    closeToolLibrary();
    expect(workbenchState.toolLibraryOpen).toBe(false);
  });
});

// The calculators dialog is the same kind of state: the layout mounts it once and the ribbon
// opens it, so no route owns it.
describe('workbench calculators dialog state', () => {
  beforeEach(() => {
    closeCalculators();
  });

  it('starts closed and toggles open/closed', () => {
    expect(workbenchState.calculatorsOpen).toBe(false);

    openCalculators();
    expect(workbenchState.calculatorsOpen).toBe(true);

    closeCalculators();
    expect(workbenchState.calculatorsOpen).toBe(false);
  });
});

// The About dialog is the same kind of state: the layout mounts it once and the ribbon opens it,
// so no route owns it.
describe('workbench about dialog state', () => {
  beforeEach(() => {
    closeAbout();
  });

  it('starts closed and toggles open/closed', () => {
    expect(workbenchState.aboutOpen).toBe(false);

    openAbout();
    expect(workbenchState.aboutOpen).toBe(true);

    closeAbout();
    expect(workbenchState.aboutOpen).toBe(false);
  });
});

// The bug report dialog is the same kind of state: the layout mounts it once and the ribbon opens
// it, so no route owns it.
describe('workbench bug report dialog state', () => {
  beforeEach(() => {
    closeBugReport();
  });

  it('starts closed and toggles open/closed', () => {
    expect(workbenchState.bugReportOpen).toBe(false);

    openBugReport();
    expect(workbenchState.bugReportOpen).toBe(true);

    closeBugReport();
    expect(workbenchState.bugReportOpen).toBe(false);
  });
});

// The board-object rows are fixed ids of the document that is open (`WorkbenchShell` installs it
// from `document_status`), so a selection kept across a document swap points at a row the new
// document does not own. The selection is scoped to the document identity.
const documentStatus: DocumentStatus = {
  schema: 'cam-document-status@1',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/controller-board.cmc',
  layerCount: 4,
  toolpathCount: 3,
  boardWidthMm: 100,
  boardHeightMm: 80,
  boardThicknessMm: 1.6
};

describe('workbench selection scoped to the document', () => {
  beforeEach(() => {
    setDocument(null);
    workbenchState.selectedBoardObjectId = null;
  });

  it('drops the board-object selection when a second document is installed', () => {
    setDocument(documentStatus);
    selectBoardObject('size');
    expect(workbenchState.selectedBoardObjectId).toBe('size');

    setDocument({ ...documentStatus, path: '/tmp/panel-front.cmc' });

    expect(workbenchState.selectedBoardObjectId).toBeNull();
  });

  it('keeps the board-object selection while the same document stays installed', () => {
    setDocument(documentStatus);
    selectBoardObject('size');

    // A save flips `dirty` (and may change counts) without swapping the document.
    setDocument({ ...documentStatus, dirty: true, layerCount: 5 });

    expect(workbenchState.selectedBoardObjectId).toBe('size');
  });

  it('drops the board-object selection when no document is installed anymore', () => {
    setDocument(documentStatus);
    selectBoardObject('size');

    setDocument(null);

    expect(workbenchState.selectedBoardObjectId).toBeNull();
  });
});

// 129 T2b / L10: browser rows come from cam_context (extended per-layer payload).
// Missing fields render as absence; old/invalid payload is an error (no fabricated rows).
describe('workbench browser cam_context adapter', () => {
  beforeEach(() => {
    workbenchState.browserSources = [];
    workbenchState.browserToolpaths = [];
    workbenchState.browserSelectedId = null;
    workbenchState.browserTab = 'sources';
    workbenchState.browserLoad = { status: 'idle' };
  });

  it('normalizes extended cam_context layers and toolpaths', () => {
    const result = normalizeCamContext({
      schema: 'cam-context@1',
      layers: [
        {
          id: 'layer-1',
          effectiveName: 'top.gtl',
          role: 'copper_top',
          side: 'top',
          visible: true,
          entityCount: 1284,
          // 129 T3 (S7): the operations the guard lets this layer carry, published per layer.
          authorableOperations: ['isolation', 'non_copper_clear', 'cutout'],
          provenance: {
            file: 'top.gtl',
            format: 'gerber',
            date: '2026-01-01',
            hash: 'abc'
          }
        },
        {
          id: 'layer-2',
          effectiveName: 'outline.gm1',
          role: 'board_outline',
          side: null,
          visible: false,
          entityCount: 1,
          provenance: {
            file: 'outline.gm1',
            format: null,
            date: null,
            hash: null
          }
        }
      ],
      toolpaths: [
        { id: 'tp-1', name: 'top_iso', operation: 'isolation', tool: 'T1' }
      ]
    });
    expect('error' in result).toBe(false);
    if ('error' in result) return;
    expect(result.sources).toHaveLength(2);
    expect(result.sources[0]).toEqual({
      kind: 'source',
      id: 'layer-1',
      name: 'top.gtl',
      role: 'copper_top',
      side: 'top',
      color: null,
      visible: true,
      entityCount: 1284,
      authorableOperations: ['isolation', 'non_copper_clear', 'cutout'],
      provenance: {
        file: 'top.gtl',
        format: 'gerber',
        date: '2026-01-01',
        hash: 'abc'
      }
    });
    // A layer that published no list keeps absence instead of an empty list: an empty list means
    // "this layer carries nothing", which is a different fact (129 T3).
    expect(result.sources[1].authorableOperations).toBeNull();
    expect(result.sources[1].name).toBe('outline.gm1');
    expect(result.sources[1].visible).toBe(false);
    expect(result.sources[1].provenance).toEqual({
      file: 'outline.gm1',
      format: null,
      date: null,
      hash: null
    });
    expect(result.toolpaths).toEqual([
      {
        kind: 'toolpath',
        id: 'tp-1',
        name: 'top_iso',
        operation: 'isolation',
        tool: 'T1',
        provenance: null
      }
    ]);
  });

  it('maps missing optional fields to null (absence, no invention)', () => {
    const result = normalizeCamContext({
      layers: [{ id: 'layer-x' }]
    });
    expect('error' in result).toBe(false);
    if ('error' in result) return;
    expect(result.sources[0]).toEqual({
      kind: 'source',
      id: 'layer-x',
      name: null,
      role: null,
      side: null,
      color: null,
      visible: null,
      entityCount: null,
      authorableOperations: null,
      provenance: null
    });
    expect(result.toolpaths).toEqual([]);
  });

  it('rejects old/invalid payloads (no layers array) instead of fabricating rows', () => {
    expect(
      'error' in
        normalizeCamContext({ schema: 'cam-context@1', layer_names: ['a'] })
    ).toBe(true);
    expect('error' in normalizeCamContext(null)).toBe(true);
    expect('error' in normalizeCamContext('nope')).toBe(true);
    expect('error' in normalizeCamContext({})).toBe(true);
  });

  it('skips layer objects without a stable id', () => {
    const result = normalizeCamContext({
      layers: [{ effectiveName: 'no-id' }, { id: 'ok', effectiveName: 'yes' }]
    });
    expect('error' in result).toBe(false);
    if ('error' in result) return;
    expect(result.sources.map(s => s.id)).toEqual(['ok']);
  });

  it('applyCamContext sets ready state and keeps selection tab visible on load', () => {
    workbenchState.browserSelectedId = 'tp-1';
    workbenchState.browserTab = 'sources';
    applyCamContext({
      layers: [{ id: 'l1', effectiveName: 'top.gtl', role: 'copper_top' }],
      toolpaths: [
        { id: 'tp-1', name: 'iso', operation: 'isolation', tool: 'T1' }
      ]
    });
    expect(workbenchState.browserLoad.status).toBe('ready');
    expect(workbenchState.browserSources).toHaveLength(1);
    expect(workbenchState.browserToolpaths).toHaveLength(1);
    expect(workbenchState.browserSelectedId).toBe('tp-1');
    expect(workbenchState.browserTab).toBe('toolpaths');
  });

  it('applyCamContext clears a selection that no longer exists', () => {
    workbenchState.browserSelectedId = 'gone';
    workbenchState.browserTab = 'toolpaths';
    applyCamContext({ layers: [{ id: 'l1' }], toolpaths: [] });
    expect(workbenchState.browserSelectedId).toBeNull();
    expect(workbenchState.browserTab).toBe('sources');
  });

  it('applyCamContext on invalid payload sets error and no rows', () => {
    workbenchState.browserSources = [
      {
        kind: 'source',
        id: 'old',
        name: 'old',
        role: null,
        side: null,
        visible: null,
        entityCount: null,
        provenance: null
      }
    ];
    applyCamContext({ schema: 'cam-context@1', layer_names: ['old'] });
    expect(workbenchState.browserLoad.status).toBe('error');
    expect(workbenchState.browserSources).toEqual([]);
    expect(workbenchState.browserToolpaths).toEqual([]);
    expect(workbenchState.browserSelectedId).toBeNull();
  });

  it('tab state and selection are independent', () => {
    workbenchState.browserSources = [
      {
        kind: 'source',
        id: 'l1',
        name: 'a',
        role: null,
        side: null,
        visible: null,
        entityCount: null,
        provenance: null
      }
    ];
    workbenchState.browserToolpaths = [
      {
        kind: 'toolpath',
        id: 't1',
        name: 'b',
        operation: null,
        tool: null,
        provenance: null
      }
    ];
    setBrowserTab('toolpaths');
    selectBrowserObject('l1');
    expect(workbenchState.browserTab).toBe('toolpaths');
    expect(workbenchState.browserSelectedId).toBe('l1');
    // changing tab does not change selection
    setBrowserTab('sources');
    expect(workbenchState.browserSelectedId).toBe('l1');
  });

  it('reports a human message when the desktop bridge is absent', async () => {
    const prev = (window as unknown as Record<string, unknown>)
      .__TAURI_INTERNALS__;
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    try {
      await refreshCamContext();
      expect(workbenchState.browserLoad).toEqual({
        status: 'error',
        message: 'Project objects are available only in the desktop app.'
      });
    } finally {
      if (prev === undefined) {
        delete (window as unknown as Record<string, unknown>)
          .__TAURI_INTERNALS__;
      } else {
        (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ =
          prev;
      }
    }
  });

  it('surfaces the real cause when the command fails inside the desktop app', async () => {
    const prev = (window as unknown as Record<string, unknown>)
      .__TAURI_INTERNALS__;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      invoke: async () => {
        throw new Error('backend exploded');
      }
    };
    try {
      await refreshCamContext();
      expect(workbenchState.browserLoad.status).toBe('error');
      if (workbenchState.browserLoad.status !== 'error') return;
      expect(workbenchState.browserLoad.message).toContain('backend exploded');
      expect(workbenchState.browserLoad.message).not.toBe(
        'Project objects are available only in the desktop app.'
      );
    } finally {
      if (prev === undefined) {
        delete (window as unknown as Record<string, unknown>)
          .__TAURI_INTERNALS__;
      } else {
        (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ =
          prev;
      }
    }
  });
});

// 129 T4 (S4, S6): the five toolpath commands are the only writers, and every one of them answers
// the same `cam-operations@1` document. That answer is what the panels render: the store never
// builds an operation out of what it hoped the command did. A refusal is `{ code, message }` and
// leaves the list exactly as it was.

/** One `CamOperationDto` as the command serializes it (`src-tauri/src/lib.rs:273-296`). */
/** The isolation operation as `cam-operations@2` publishes it verbatim. */
const isolationOperation = {
  kind: 'isolation',
  passes: 1,
  overlap: 0.5,
  direction: 'climb',
  isolation_kind: 'full',
  cut_depth: 0.1,
  keep_pours: false
};

function operationRow(over: Record<string, unknown> = {}) {
  return {
    id: 'TP1',
    index: 1,
    name: 'Top isolation',
    operationType: 'isolation',
    tool: 'T1',
    operation: isolationOperation,
    zCutMm: 0.1,
    plungeFeedMmPerMin: null,
    spindleRpm: null,
    hits: null,
    durationS: null,
    ...over
  };
}

const operationsPayload = (operations: unknown[]) => ({
  schema: 'cam-operations@2',
  operations
});

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

/** The desktop bridge `@tauri-apps/api/core` talks to, so a test sees the exact request body. */
function installBridge(invoke: Invoke): () => void {
  const w = window as unknown as Record<string, unknown>;
  const previous = w.__TAURI_INTERNALS__;
  w.__TAURI_INTERNALS__ = { invoke };
  return () => {
    if (previous === undefined) {
      delete w.__TAURI_INTERNALS__;
    } else {
      w.__TAURI_INTERNALS__ = previous;
    }
  };
}

describe('workbench operations document (129 T4)', () => {
  let restore: (() => void) | null = null;

  beforeEach(() => {
    workbenchState.operations = [];
    workbenchState.selectedOperationId = null;
    workbenchState.browserToolpaths = [];
    workbenchState.browserSelectedId = null;
    workbenchState.operationsLoad = { status: 'idle' };
    workbenchState.operationsRefusal = null;
  });

  afterEach(() => {
    restore?.();
    restore = null;
  });

  it('normalizes the cam-operations payload verbatim, keeping every null as absence', () => {
    const result = normalizeOperationsPayload(
      operationsPayload([
        operationRow(),
        operationRow({
          id: 'TP2',
          index: 2,
          name: 'Drill 0.8',
          operationType: 'drilling',
          tool: 'T2',
          zCutMm: -1.8,
          plungeFeedMmPerMin: 120,
          spindleRpm: 12000,
          hits: 6,
          durationS: 42
        })
      ])
    );
    expect('error' in result).toBe(false);
    if ('error' in result) return;

    expect(result.operations[0]).toEqual({
      id: 'TP1',
      index: 1,
      name: 'Top isolation',
      operationType: 'isolation',
      tool: 'T1',
      operation: isolationOperation,
      zCutMm: 0.1,
      plungeFeedMmPerMin: null,
      spindleRpm: null,
      hits: null,
      durationS: null
    });
    expect(result.operations[1]).toMatchObject({
      spindleRpm: 12000,
      hits: 6,
      durationS: 42
    });
  });

  it('keeps a toolpath whose operation type or tool is absent, with absence in that field', async () => {
    restore = installBridge(async () =>
      operationsPayload([
        operationRow({ id: 'TP1', operationType: undefined }),
        operationRow({ id: 'TP2', index: 2, tool: undefined })
      ])
    );

    await refreshOperations();

    // The backend reported both rows; a missing field is absence, not a reason to hide the row.
    expect(workbenchState.operations.map(o => o.id)).toEqual(['TP1', 'TP2']);
    expect(workbenchState.operations[0].operationType).toBeNull();
    expect(workbenchState.operations[1].tool).toBeNull();
    expect(workbenchState.browserToolpaths).toEqual([
      {
        kind: 'toolpath',
        id: 'TP1',
        name: 'Top isolation',
        operation: null,
        tool: 'T1',
        provenance: null
      },
      {
        kind: 'toolpath',
        id: 'TP2',
        name: 'Top isolation',
        operation: 'isolation',
        tool: null,
        provenance: null
      }
    ]);
  });

  it('refuses a payload that is not the operations document instead of inventing one', () => {
    expect('error' in normalizeOperationsPayload({})).toBe(true);
    expect('error' in normalizeOperationsPayload(null)).toBe(true);
    expect(
      'error' in normalizeOperationsPayload({ schema: 'cam-operations@1' })
    ).toBe(true);
    // A row without a stable id is not a row the panels can render or address.
    const noId = normalizeOperationsPayload({ operations: [{ name: 'x' }] });
    expect('error' in noId).toBe(false);
    if ('error' in noId) return;
    expect(noId.operations).toEqual([]);
  });

  it('reads the refusal the command crossed the boundary with, words and code', () => {
    expect(
      normalizeCommandRefusal({
        code: 'toolpath_command_refused',
        message: "a toolpath's name must not be empty"
      })
    ).toEqual({
      code: 'toolpath_command_refused',
      message: "a toolpath's name must not be empty"
    });

    // Anything that is not the refusal contract still yields the real cause, not a fabricated code.
    expect(normalizeCommandRefusal(new Error('backend exploded'))).toEqual({
      code: 'command_failed',
      message: 'Error: backend exploded'
    });
  });

  it('refreshOperations reads cam_operations and renders that list in the Browser too', async () => {
    const calls: string[] = [];
    restore = installBridge(async cmd => {
      calls.push(cmd);
      return operationsPayload([
        operationRow(),
        operationRow({
          id: 'TP2',
          index: 2,
          name: 'Drill 0.8',
          operationType: 'drilling'
        })
      ]);
    });

    await refreshOperations();

    expect(calls).toEqual(['cam_operations']);
    expect(workbenchState.operations.map(o => o.id)).toEqual(['TP1', 'TP2']);
    expect(workbenchState.operationsLoad).toEqual({ status: 'ready' });
    // The Browser's toolpath rows come from the published list, not from a placeholder.
    expect(workbenchState.browserToolpaths).toEqual([
      {
        kind: 'toolpath',
        id: 'TP1',
        name: 'Top isolation',
        operation: 'isolation',
        tool: 'T1',
        provenance: null
      },
      {
        kind: 'toolpath',
        id: 'TP2',
        name: 'Drill 0.8',
        operation: 'drilling',
        tool: 'T1',
        provenance: null
      }
    ]);
  });

  it('clears a stale command refusal on a successful refreshOperations', async () => {
    workbenchState.operationsRefusal = {
      code: 'toolpath_command_refused',
      message: "a toolpath's name must not be empty"
    };
    workbenchState.operationsLoad = { status: 'error', message: 'stale' };
    restore = installBridge(async () => operationsPayload([operationRow()]));

    await refreshOperations();

    // The read succeeded, so the condition the refusal described no longer exists.
    expect(workbenchState.operationsRefusal).toBeNull();
    expect(workbenchState.operationsLoad).toEqual({ status: 'ready' });
    expect(workbenchState.operations.map(o => o.id)).toEqual(['TP1']);
  });

  it('reports an unreadable operations payload as an error, not as an empty list', async () => {
    restore = installBridge(async () => ({ schema: 'cam-operations@1' }));

    await refreshOperations();

    expect(workbenchState.operations).toEqual([]);
    expect(workbenchState.operationsLoad).toEqual({
      status: 'error',
      message:
        'cam_operations payload does not expose a toolpath list (operations).'
    });
  });

  it('refreshOperations says why the list is unavailable outside the desktop app', async () => {
    const w = window as unknown as Record<string, unknown>;
    const prev = w.__TAURI_INTERNALS__;
    delete w.__TAURI_INTERNALS__;
    try {
      await refreshOperations();
      expect(workbenchState.operationsLoad).toEqual({
        status: 'error',
        message: 'Toolpaths are available only in the desktop app.'
      });
      expect(workbenchState.operations).toEqual([]);
    } finally {
      if (prev !== undefined) w.__TAURI_INTERNALS__ = prev;
    }
  });

  it('renameToolpath sends the flat body and renders the document the command returned', async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      // The answer is the whole list: TP1 keeps what the rename stored, and the panel must render
      // this document (index and cut depth included), never a local guess built from the request.
      return operationsPayload([
        operationRow({ name: 'Spindle side', index: 1, zCutMm: 0.1 }),
        operationRow({
          id: 'TP2',
          index: 2,
          name: 'Drill 0.8',
          operationType: 'drilling'
        })
      ]);
    });

    await renameToolpath('TP1', 'Spindle side');

    expect(calls).toEqual([
      ['toolpath_set_name', { toolpathId: 'TP1', name: 'Spindle side' }]
    ]);
    expect(workbenchState.operations.map(o => o.name)).toEqual([
      'Spindle side',
      'Drill 0.8'
    ]);
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('retoolToolpath sends { toolpathId, toolId, toolNumber } and renders the answer', async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      return operationsPayload([operationRow({ tool: 'tool-2' })]);
    });

    await retoolToolpath('TP1', 'tool-2', 2);

    expect(calls).toEqual([
      [
        'toolpath_set_tool',
        { toolpathId: 'TP1', toolId: 'tool-2', toolNumber: 2 }
      ]
    ]);
    expect(workbenchState.operations[0].tool).toBe('tool-2');
  });

  it('deleteToolpath sends { toolpathId } and drops the selection it removed', async () => {
    workbenchState.operations = [
      {
        id: 'TP1',
        index: 1,
        name: 'Top isolation',
        operationType: 'isolation',
        tool: 'T1',
        operation: isolationOperation,
        zCutMm: 0.1,
        plungeFeedMmPerMin: null,
        spindleRpm: null,
        hits: null,
        durationS: null
      }
    ];
    workbenchState.browserToolpaths = [
      {
        kind: 'toolpath',
        id: 'TP1',
        name: 'Top isolation',
        operation: 'isolation',
        tool: 'T1',
        provenance: null
      }
    ];
    selectBrowserObject('TP1');
    expect(workbenchState.selectedOperationId).toBe('TP1');

    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      return operationsPayload([]);
    });

    await deleteToolpath('TP1');

    expect(calls).toEqual([['toolpath_delete', { toolpathId: 'TP1' }]]);
    expect(workbenchState.operations).toEqual([]);
    expect(workbenchState.browserToolpaths).toEqual([]);
    expect(workbenchState.selectedOperationId).toBeNull();
    expect(workbenchState.browserSelectedId).toBeNull();
  });

  it('a refused mutation leaves the list untouched and keeps the sentence as written', async () => {
    const before = normalizeOperationsPayload(
      operationsPayload([operationRow()])
    );
    if ('error' in before) throw new Error('fixture is valid');
    workbenchState.operations = before.operations;

    restore = installBridge(async () => {
      throw {
        code: 'toolpath_command_refused',
        message: "a toolpath's name must not be empty"
      };
    });

    await renameToolpath('TP1', '   ');

    expect(workbenchState.operationsRefusal).toEqual({
      code: 'toolpath_command_refused',
      message: "a toolpath's name must not be empty"
    });
    // Unchanged: not cleared, not renamed, not re-derived.
    expect(workbenchState.operations).toEqual(before.operations);
  });

  it('selecting a toolpath in the Browser selects it for the Inspector, sources select none', () => {
    workbenchState.operations = [
      {
        id: 'TP1',
        index: 1,
        name: 'Top isolation',
        operationType: 'isolation',
        tool: 'T1',
        operation: isolationOperation,
        zCutMm: 0.1,
        plungeFeedMmPerMin: null,
        spindleRpm: null,
        hits: null,
        durationS: null
      }
    ];

    selectBrowserObject('TP1');
    expect(workbenchState.selectedOperationId).toBe('TP1');

    selectBrowserObject('layer-1');
    expect(workbenchState.browserSelectedId).toBe('layer-1');
    expect(workbenchState.selectedOperationId).toBeNull();
  });

  it('keeps the toolpaths cam_operations published when cam_context carries none', () => {
    workbenchState.browserToolpaths = [
      {
        kind: 'toolpath',
        id: 'TP1',
        name: 'Top isolation',
        operation: 'isolation',
        tool: 'T1',
        provenance: null
      }
    ];

    // cam_context publishes layers, not toolpaths: absence is not an empty list.
    applyCamContext({ layers: [{ id: 'l1', effectiveName: 'top.gtl' }] });
    expect(workbenchState.browserToolpaths.map(r => r.id)).toEqual(['TP1']);

    // When it does carry the array, it is the answer and replaces the rows.
    applyCamContext({ layers: [{ id: 'l1' }], toolpaths: [] });
    expect(workbenchState.browserToolpaths).toEqual([]);
  });
});

// 129 T4 (S4, S6): the UI authors a toolpath from the selected layer. `toolpath_add` takes the
// layer (a PCB toolpath addresses a whole layer, not entity ids), the name the operator typed, the
// bound tool and the operation's whole parameter object. `toolpathId` is the UI's to supply, so it
// is derived from what the operator typed; a collision is the command's refusal to make.
describe('authoring a toolpath from the selected layer (129 T4)', () => {
  let restore: (() => void) | null = null;

  beforeEach(() => {
    workbenchState.operations = [];
    workbenchState.selectedOperationId = null;
    workbenchState.browserToolpaths = [];
    workbenchState.browserSelectedId = null;
    workbenchState.operationsLoad = { status: 'idle' };
    workbenchState.operationsRefusal = null;
  });

  afterEach(() => {
    restore?.();
    restore = null;
  });

  it('derives a deterministic toolpath id from the typed name alone', () => {
    expect(toolpathIdFor('Top isolation')).toBe('TP-TOP-ISOLATION');
    expect(toolpathIdFor('  Top   isolation ')).toBe('TP-TOP-ISOLATION');
    expect(toolpathIdFor('Cut/out (2nd)')).toBe('TP-CUT-OUT-2ND');
    expect(toolpathIdFor('Top isolation')).toBe(toolpathIdFor('top ISOLATION'));
    // Nothing to slug: the id still comes from what was typed, never from a counter or a guess.
    expect(toolpathIdFor('***')).toBe('TP-***');
  });

  it('addToolpath sends the nested request with layerId and renders the returned document', async () => {
    workbenchState.browserSources = [
      {
        kind: 'source',
        id: 'l1',
        name: 'top.gtl',
        role: 'copper_top',
        side: 'top',
        visible: true,
        entityCount: 12,
        provenance: null
      }
    ];
    const created = {
      kind: 'isolation',
      passes: 2,
      overlap: 0.25,
      direction: 'conventional',
      isolation_kind: 'exterior',
      cut_depth: 0.18,
      keep_pours: true
    };

    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      // The answer is the whole document: the new toolpath is the one the command stored.
      return operationsPayload([
        operationRow({
          id: 'TP-TOP-ISOLATION',
          name: 'Top isolation',
          operation: created,
          zCutMm: 0.18
        })
      ]);
    });

    await addToolpath({
      toolpathId: 'TP-TOP-ISOLATION',
      name: 'Top isolation',
      layerId: 'l1',
      toolId: 'tool-1',
      toolNumber: 1,
      operation: created
    });

    expect(calls).toEqual([
      [
        'toolpath_add',
        {
          request: {
            toolpathId: 'TP-TOP-ISOLATION',
            name: 'Top isolation',
            layerId: 'l1',
            toolId: 'tool-1',
            toolNumber: 1,
            operation: created
          }
        }
      ]
    ]);
    // Rendered from the answer, including the index and the cut depth the model recomputed.
    expect(
      workbenchState.operations.map(o => [o.id, o.index, o.zCutMm])
    ).toEqual([['TP-TOP-ISOLATION', 1, 0.18]]);
    expect(workbenchState.operations[0].operation).toEqual(created);
    // The new toolpath is the Inspector's subject, because the answer holds it.
    expect(workbenchState.browserSelectedId).toBe('TP-TOP-ISOLATION');
    expect(workbenchState.selectedOperationId).toBe('TP-TOP-ISOLATION');
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('a refused add shows the command sentence and leaves every row as it was', async () => {
    workbenchState.operations = [
      {
        id: 'TP1',
        index: 1,
        name: 'Top isolation',
        operationType: 'isolation',
        tool: 'T1',
        operation: isolationOperation,
        zCutMm: 0.1,
        plungeFeedMmPerMin: null,
        spindleRpm: null,
        hits: null,
        durationS: null
      }
    ];

    restore = installBridge(async () => {
      // What a colliding id lands as: the authoring guard passes the command's own sentence through.
      throw {
        code: 'toolpath_command_refused',
        message: 'toolpath "TP-TOP-ISOLATION" already exists'
      };
    });

    await addToolpath({
      toolpathId: 'TP-TOP-ISOLATION',
      name: 'Top isolation',
      layerId: 'l1',
      toolId: null,
      toolNumber: 1,
      operation: isolationOperation
    });

    expect(workbenchState.operationsRefusal).toEqual({
      code: 'toolpath_command_refused',
      message: 'toolpath "TP-TOP-ISOLATION" already exists'
    });
    // Unchanged: nothing was added, nothing was re-derived.
    expect(workbenchState.operations.map(o => o.id)).toEqual(['TP1']);
  });

  // 129 T3 (S7): the selector offers only what the layer carries, but the rule that refuses stays the
  // server's. A request that slips past the selector is answered with the guard's own sentence — it
  // names the entity and both kinds — and nothing is written, so enabling can never become the only
  // enforcement.
  it('surfaces the guard refusal when an operation slips past the selector', async () => {
    const message =
      'toolpath "TP-TOP-ISOLATION" cites entity "h1", which is a drill hole, not a contour';
    restore = installBridge(async () => {
      throw { code: 'toolpath_entity_kind_mismatch', message };
    });

    await addToolpath({
      toolpathId: 'TP-TOP-ISOLATION',
      name: 'Top isolation',
      layerId: 'l1',
      toolId: null,
      toolNumber: 1,
      operation: isolationOperation
    });

    expect(workbenchState.operationsRefusal).toEqual({
      code: 'toolpath_entity_kind_mismatch',
      message
    });
    expect(workbenchState.operations).toEqual([]);
  });

  it('setToolpathOperation sends the whole operation object and renders the answer', async () => {
    const edited = { ...isolationOperation, passes: 3 };
    workbenchState.operations = [
      {
        id: 'TP1',
        index: 1,
        name: 'Top isolation',
        operationType: 'isolation',
        tool: 'T1',
        operation: isolationOperation,
        zCutMm: 0.1,
        plungeFeedMmPerMin: null,
        spindleRpm: null,
        hits: null,
        durationS: null
      }
    ];

    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      return operationsPayload([operationRow({ operation: edited })]);
    });

    await setToolpathOperation('TP1', edited);

    expect(calls).toEqual([
      ['toolpath_set_operation', { toolpathId: 'TP1', operation: edited }]
    ]);
    // The panel shows the answer: the object the command published, not the one that was sent.
    expect(workbenchState.operations[0].operation).toEqual(edited);
    expect(workbenchState.operationsRefusal).toBeNull();
  });
});

// 132 T2 + T3 (S5, S6, S7, S8): the row's visibility control is a document mutation. The command
// answers the same `GeometryEditDto` as the geometry edits, and the Browser re-reads `cam_context`
// so the row renders the stored `visible` instead of a guess. A refusal changes nothing on screen.
describe('layer visibility (132 T2)', () => {
  let restore: (() => void) | null = null;

  const documentStatus: DocumentStatus = {
    schema: 'cam-document-status@1',
    documentSchema: 'camcraft.document',
    dirty: true,
    path: null,
    layerCount: 1,
    toolpathCount: 0,
    boardWidthMm: 100,
    boardHeightMm: 50,
    boardThicknessMm: 1.6
  };

  const sourceRow = {
    kind: 'source' as const,
    id: 'l1',
    name: 'top.gtl',
    role: 'copper_top',
    side: 'top',
    visible: true,
    entityCount: 12,
    provenance: null
  };

  beforeEach(() => {
    workbenchState.browserSources = [{ ...sourceRow }];
    workbenchState.browserToolpaths = [];
    workbenchState.browserSelectedId = 'l1';
    workbenchState.browserTab = 'sources';
    workbenchState.browserLoad = { status: 'ready' };
    workbenchState.document = null;
  });

  afterEach(() => {
    restore?.();
    restore = null;
  });

  it('applies the returned document, refreshes cam_context and bumps the board revision', async () => {
    const calls: [string, unknown][] = [];
    const revision = workbenchState.boardRevision;

    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_visible') {
        return {
          schema: 'cam-geometry@1',
          document: documentStatus,
          historyDepth: 1,
          canUndo: true,
          canRedo: false,
          createdEntities: [],
          removedEntities: []
        };
      }
      if (cmd === 'cam_context') {
        return {
          schema: 'cam-context@2',
          layers: [{ ...sourceRow, visible: false }],
          toolpaths: []
        };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await setLayerVisible('l1', false);

    expect(applied).toBe(true);
    expect(calls[0]).toEqual([
      'layer_set_visible',
      { layerId: 'l1', visible: false }
    ]);
    expect(calls.map(([cmd]) => cmd)).toEqual([
      'layer_set_visible',
      'cam_context'
    ]);
    expect(workbenchState.document).toEqual(documentStatus);
    expect(workbenchState.boardRevision).toBe(revision + 1);
    expect(workbenchState.browserSources[0].visible).toBe(false);
    expect(workbenchState.browserSelectedId).toBe('l1');
  });

  it('a refusal leaves the displayed row, document and board revision untouched', async () => {
    const before = [{ ...sourceRow }];
    workbenchState.browserSources = before;
    const beforeDocument = { ...documentStatus };
    workbenchState.document = beforeDocument;
    const revision = workbenchState.boardRevision;
    const calls: string[] = [];

    restore = installBridge(async cmd => {
      calls.push(cmd);
      throw {
        code: 'layer_unknown',
        message: 'layer "missing" does not exist'
      };
    });

    const applied = await setLayerVisible('missing', false);

    expect(applied).toBe(false);
    expect(calls).toEqual(['layer_set_visible']);
    expect(workbenchState.browserSources).toEqual(before);
    expect(workbenchState.document).toEqual(beforeDocument);
    expect(workbenchState.boardRevision).toBe(revision);
  });
});

// 145 T3 (S10): the multi-selection the browser panel highlights. The single selection stays in
// `workbenchState.browserSelectedId`; the set of layers `Ctrl+A` picks is presentation state of the
// same kind the O8 chrome lives in, and the two channels are mutually exclusive: one click on the
// canvas or a row replaces the set, a select-all replaces the single one.
describe('browser layer multi-selection (145 T3, S10)', () => {
  beforeEach(() => {
    workbenchView.layerSelection = [];
    workbenchState.browserSelectedId = null;
    applyCamContext({
      layers: [
        { id: 'l1', effectiveName: 'top.gtl', visible: true },
        { id: 'l2', effectiveName: 'mid.gtl', visible: false },
        { id: 'l3', effectiveName: 'bottom.gtl', visible: true }
      ],
      toolpaths: []
    });
  });

  it('selects every visible layer and replaces a single selection with the set', () => {
    selectBrowserObject('l1');

    expect(selectAllVisibleLayers()).toEqual(['l1', 'l3']);
    expect(workbenchView.layerSelection).toEqual(['l1', 'l3']);
    expect(workbenchState.browserSelectedId).toBeNull();
  });

  it('answers an empty selection without error when the document is empty', () => {
    workbenchState.browserSources = [];

    expect(selectAllVisibleLayers()).toEqual([]);
    expect(workbenchView.layerSelection).toEqual([]);
  });

  it('empties both selection channels and answers again with nothing to clear', () => {
    workbenchView.layerSelection = ['l1', 'l3'];
    selectBrowserObject('t1');

    clearBrowserSelection();
    expect(workbenchView.layerSelection).toEqual([]);
    expect(workbenchState.browserSelectedId).toBeNull();

    clearBrowserSelection();
    expect(workbenchView.layerSelection).toEqual([]);
    expect(workbenchState.browserSelectedId).toBeNull();
  });

  it('replaces a multi-selection with the single object a click named', () => {
    workbenchView.layerSelection = ['l1', 'l3'];

    selectBoardObjectAt('l2');
    expect(workbenchView.layerSelection).toEqual([]);
    expect(workbenchState.browserSelectedId).toBe('l2');

    // The empty-space click clears through the same channel.
    selectBoardObjectAt(null);
    expect(workbenchState.browserSelectedId).toBeNull();
  });

  // Layer ids are positional (`l1`, `l2`, …), so they collide across documents: a set carried over
  // an import, a clear or a switch must not claim rows the operator never picked in this document.
  // The published rows are the definition of "the current document's layers".
  it('prunes the selection to the ids the installed document still publishes', () => {
    expect(selectAllVisibleLayers()).toEqual(['l1', 'l3']);

    // A different document publishes `l1` only: `l3` belongs to the previous document.
    applyCamContext({
      layers: [{ id: 'l1', effectiveName: 'other.gtl', visible: true }],
      toolpaths: []
    });
    expect(pruneLayerSelection()).toEqual(['l1']);
  });

  it('prunes to nothing when the project is cleared, without error', () => {
    selectAllVisibleLayers();

    clearProject();

    expect(pruneLayerSelection()).toEqual([]);
    // An empty document prunes to nothing every time it is asked, and answers again unchanged.
    expect(pruneLayerSelection()).toEqual([]);
  });
});

// 145 T8 (S20): the entity a canvas click names and the delete that removes it. The selection is
// presentation state like the layer set above — nothing here is saved — and the delete is the one
// registered command, `geometry_delete`, so there is no second delete path: its answer installs the
// document, its refusal is the command's own sentence naming the toolpath, and an empty selection
// invokes nothing.
describe('entity selection and its delete (145 T8, S20)', () => {
  const documentStatus: DocumentStatus = {
    schema: 'cam-document-status@1',
    documentSchema: 'camcraft.document/1',
    dirty: true,
    path: null,
    layerCount: 1,
    toolpathCount: 1,
    boardWidthMm: 100,
    boardHeightMm: 50,
    boardThicknessMm: 1.6
  };

  let restore: (() => void) | null = null;

  beforeEach(() => {
    workbenchView.entitySelection = null;
    workbenchState.browserSelectedId = null;
    workbenchView.layerSelection = [];
  });

  afterEach(() => {
    restore?.();
    restore = null;
    workbenchView.entitySelection = null;
  });

  it('names the entity and its layer through the one browser selection channel', () => {
    workbenchView.layerSelection = ['l1', 'l2'];

    selectEntityAt({ layerId: 'l1', entityId: 'c1' });
    expect(workbenchView.entitySelection).toEqual({
      layerId: 'l1',
      entityId: 'c1'
    });
    expect(workbenchState.browserSelectedId).toBe('l1');
    expect(workbenchView.layerSelection).toEqual([]);

    // The empty-space click clears both channels at once.
    selectEntityAt(null);
    expect(workbenchView.entitySelection).toBeNull();
    expect(workbenchState.browserSelectedId).toBeNull();
  });

  it('deletes the selected entity through geometry_delete and installs the document it answers', async () => {
    const calls: [string, unknown][] = [];
    const revision = workbenchState.boardRevision;
    workbenchState.document = documentStatus;
    workbenchView.entitySelection = { layerId: 'l1', entityId: 'c1' };

    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'geometry_delete') {
        return {
          schema: 'cam-geometry@1',
          document: documentStatus,
          historyDepth: 1,
          canUndo: true,
          canRedo: false,
          createdEntities: [],
          removedEntities: ['c1']
        };
      }
      if (cmd === 'cam_context') {
        return { layers: [], toolpaths: [] };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await deleteSelectedEntity();

    expect(applied).toBe(true);
    expect(calls[0]).toEqual([
      'geometry_delete',
      { request: { entityIds: ['c1'] } }
    ]);
    expect(calls.map(([cmd]) => cmd)).toEqual([
      'geometry_delete',
      'cam_context'
    ]);
    expect(workbenchState.document).toEqual(documentStatus);
    expect(workbenchState.boardRevision).toBe(revision + 1);
    expect(workbenchView.entitySelection).toBeNull();
  });

  it('answers without invoking anything when nothing is selected', async () => {
    const calls: string[] = [];
    restore = installBridge(async cmd => {
      calls.push(cmd);
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await deleteSelectedEntity();

    expect(applied).toBe(false);
    expect(calls).toEqual([]);
  });

  it('a cited refusal shows the command sentence naming the toolpath and leaves the document alone', async () => {
    setStatus('Ready', 'ok');
    workbenchState.document = { ...documentStatus };
    const before = workbenchState.document;
    const revision = workbenchState.boardRevision;
    workbenchView.entitySelection = { layerId: 'l1', entityId: 'c1' };
    const calls: string[] = [];

    restore = installBridge(async cmd => {
      calls.push(cmd);
      throw {
        code: 'geometry_entity_cited',
        message:
          'entity "c1" is cited by toolpath ["TP1"]; re-point or delete the toolpath first'
      };
    });

    const applied = await deleteSelectedEntity();

    expect(applied).toBe(false);
    expect(calls).toEqual(['geometry_delete']);
    expect(workbenchState.statusMessage).toBe(
      'Error: geometry_entity_cited: entity "c1" is cited by toolpath ["TP1"]; re-point or delete the toolpath first'
    );
    expect(workbenchState.statusKind).toBe('error');
    expect(workbenchState.document).toEqual(before);
    expect(workbenchState.boardRevision).toBe(revision);
    expect(workbenchView.entitySelection).toEqual({
      layerId: 'l1',
      entityId: 'c1'
    });
  });
});

// 145 T3 (S9): the two-click measurement state. The distance itself is `measureDistanceMm`'s
// (`boardView.test.ts`); here the chrome keeps the anchor, the finished segment and the mode.
describe('measure chrome (145 T3, S9)', () => {
  beforeEach(() => {
    workbenchView.measuring = false;
    workbenchView.measureAnchor = null;
    workbenchView.measureSegment = null;
  });

  it('enters the mode on toggle and leaves nothing on exit', () => {
    expect(toggleMeasure()).toBe(true);
    expect(workbenchView.measuring).toBe(true);

    recordMeasurePoint(1, 2);
    expect(workbenchView.measureAnchor).toEqual({ x: 1, y: 2 });

    expect(toggleMeasure()).toBe(false);
    expect(workbenchView.measuring).toBe(false);
    expect(workbenchView.measureAnchor).toBeNull();
    expect(workbenchView.measureSegment).toBeNull();
  });

  it('publishes the segment with the distance in mm on the second click', () => {
    toggleMeasure();

    expect(recordMeasurePoint(1, 1)).toBeNull();
    expect(workbenchView.measureAnchor).toEqual({ x: 1, y: 1 });

    const segment = recordMeasurePoint(4, 5);
    expect(segment).toEqual({
      ax: 1,
      ay: 1,
      bx: 4,
      by: 5,
      distanceMm: 5
    });
    expect(workbenchView.measureAnchor).toBeNull();
  });

  it('starts a fresh measurement on the click after a finished segment', () => {
    toggleMeasure();
    recordMeasurePoint(1, 1);
    recordMeasurePoint(4, 5);

    expect(recordMeasurePoint(10, 10)).toBeNull();
    expect(workbenchView.measureAnchor).toEqual({ x: 10, y: 10 });
    expect(workbenchView.measureSegment).toBeNull();
  });

  it('leaves nothing behind when the measurement is cancelled', () => {
    toggleMeasure();
    recordMeasurePoint(1, 1);
    recordMeasurePoint(4, 5);

    cancelMeasure();
    expect(workbenchView.measuring).toBe(false);
    expect(workbenchView.measureAnchor).toBeNull();
    expect(workbenchView.measureSegment).toBeNull();
  });
});

// 145 T5 (S14): autosave is one command the page offers on a timer. The tick asks the host to write
// the open document under the host's own rules — autosave on, unsaved changes, a file to write
// into — and the page claims an autosave only from a dirty flag that actually went false: a
// refusal or a tick that did nothing never says "Autosaved".
describe('workbench autosave (145 T5, S14)', () => {
  const savedStatus: DocumentStatus = {
    schema: 'cam-document-status@1',
    documentSchema: 'camcraft.document/1',
    dirty: false,
    path: '/tmp/project.cmc',
    layerCount: 1,
    toolpathCount: 0,
    boardWidthMm: 100,
    boardHeightMm: 80,
    boardThicknessMm: 1.6
  };

  afterEach(() => {
    clearProject();
  });

  it('asks the host to autosave and installs the document it answers with', async () => {
    setDocument({ ...savedStatus, dirty: true });
    const restore = installBridge(command => {
      if (command === 'autosave_document') return Promise.resolve(savedStatus);
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    try {
      const offered = await runAutosave();

      expect(offered).toBe(true);
      expect(workbenchState.document).toEqual(savedStatus);
      expect(workbenchState.statusMessage).toBe('Autosaved');
      expect(workbenchState.statusKind).toBe('ok');
    } finally {
      restore();
    }
  });

  it('invokes nothing while no document is open', async () => {
    clearProject();
    const calls: string[] = [];
    const restore = installBridge(async command => {
      calls.push(command);
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    try {
      const offered = await runAutosave();

      expect(offered).toBe(false);
      expect(calls).toEqual([]);
    } finally {
      restore();
    }
  });

  it('claims nothing when the tick ran but did not write', async () => {
    setDocument({ ...savedStatus, dirty: true });
    const restore = installBridge(command => {
      // The command answers its snapshot unchanged when autosave is off, the document is clean or
      // it has no path — so the answer still says dirty and the page must not celebrate.
      if (command === 'autosave_document') {
        return Promise.resolve({ ...savedStatus, dirty: true });
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    try {
      const offered = await runAutosave();

      expect(offered).toBe(true);
      expect(workbenchState.document).toEqual({ ...savedStatus, dirty: true });
      expect(workbenchState.statusMessage).not.toBe('Autosaved');
      expect(workbenchState.statusMessage).toBe('Unsaved changes');
    } finally {
      restore();
    }
  });

  it('surfaces the refusal verbatim and keeps the dirty document', async () => {
    setDocument({ ...savedStatus, dirty: true });
    const restore = installBridge(command => {
      if (command === 'autosave_document') {
        return Promise.reject({
          code: 'document_save_failed',
          message: 'the file is read-only'
        });
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    try {
      const offered = await runAutosave();

      expect(offered).toBe(false);
      // A failed write is not a save: the document the command could not replace stays installed,
      // and the status names the refusal instead of claiming anything was written.
      expect(workbenchState.document).toEqual({ ...savedStatus, dirty: true });
      expect(workbenchState.statusKind).toBe('error');
      expect(workbenchState.statusMessage).toContain('document_save_failed');
      expect(workbenchState.statusMessage).toContain('the file is read-only');
      expect(workbenchState.statusMessage).not.toBe('Autosaved');
    } finally {
      restore();
    }
  });

  it('autosaves on a documented thirty-second interval', () => {
    // The page and this file read the same constant, so the timer test advances exactly the
    // interval the page installs. Thirty seconds is slow enough never to interrupt typing and fast
    // enough that a crash loses seconds of work, not the session.
    expect(AUTOSAVE_INTERVAL_MS).toBe(30_000);
  });
});

// 145 T5 (S15): the layer form's writable properties. Each one sends its own command, installs the
// document the command answered with and lets the Browser re-read `cam_context` — a refusal writes
// nothing, exactly like the visibility command it sits beside.
describe('layer properties (145 T5, S15)', () => {
  let restore: (() => void) | null = null;

  const documentStatus: DocumentStatus = {
    schema: 'cam-document-status@1',
    documentSchema: 'camcraft.document',
    dirty: true,
    path: null,
    layerCount: 1,
    toolpathCount: 0,
    boardWidthMm: 100,
    boardHeightMm: 50,
    boardThicknessMm: 1.6
  };

  const sourceRow = {
    kind: 'source' as const,
    id: 'l1',
    name: 'top.gtl',
    role: 'copper_top',
    side: 'top',
    color: '#dc5a5a',
    visible: true,
    entityCount: 12,
    provenance: null
  };

  function editAnswer(): {
    schema: string;
    document: DocumentStatus;
    historyDepth: number;
    canUndo: boolean;
    canRedo: boolean;
    createdEntities: never[];
    removedEntities: never[];
  } {
    return {
      schema: 'cam-geometry@1',
      document: documentStatus,
      historyDepth: 1,
      canUndo: true,
      canRedo: false,
      createdEntities: [],
      removedEntities: []
    };
  }

  beforeEach(() => {
    workbenchState.browserSources = [{ ...sourceRow }];
    workbenchState.browserToolpaths = [];
    workbenchState.browserSelectedId = 'l1';
    workbenchState.browserTab = 'sources';
    workbenchState.browserLoad = { status: 'ready' };
    workbenchState.document = null;
  });

  afterEach(() => {
    restore?.();
    restore = null;
  });

  it('setLayerRole sends { layerId, role } and renders the row cam_context re-published', async () => {
    const calls: [string, unknown][] = [];
    const revision = workbenchState.boardRevision;
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_role') {
        expect(args).toEqual({ layerId: 'l1', role: 'drill' });
        return editAnswer();
      }
      if (cmd === 'cam_context') {
        return {
          schema: 'cam-context@2',
          layers: [{ ...sourceRow, role: 'drill' }],
          toolpaths: []
        };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await setLayerRole('l1', 'drill');

    expect(applied).toBe(true);
    expect(calls.map(([cmd]) => cmd)).toEqual([
      'layer_set_role',
      'cam_context'
    ]);
    expect(workbenchState.browserSources[0].role).toBe('drill');
    expect(workbenchState.boardRevision).toBe(revision + 1);
  });

  it('setLayerSide sends { layerId, side } and renders the row cam_context re-published', async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_side') {
        expect(args).toEqual({ layerId: 'l1', side: 'bottom' });
        return editAnswer();
      }
      if (cmd === 'cam_context') {
        return {
          schema: 'cam-context@2',
          layers: [{ ...sourceRow, side: 'bottom' }],
          toolpaths: []
        };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await setLayerSide('l1', 'bottom');

    expect(applied).toBe(true);
    expect(calls.map(([cmd]) => cmd)).toEqual([
      'layer_set_side',
      'cam_context'
    ]);
    expect(workbenchState.browserSources[0].side).toBe('bottom');
  });

  it('setLayerColor sends { layerId, color } and renders the row cam_context re-published', async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_color') {
        expect(args).toEqual({ layerId: 'l1', color: '#12ab34' });
        return editAnswer();
      }
      if (cmd === 'cam_context') {
        return {
          schema: 'cam-context@2',
          layers: [{ ...sourceRow, color: '#12ab34' }],
          toolpaths: []
        };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await setLayerColor('l1', '#12ab34');

    expect(applied).toBe(true);
    expect(calls.map(([cmd]) => cmd)).toEqual([
      'layer_set_color',
      'cam_context'
    ]);
    expect(workbenchState.browserSources[0].color).toBe('#12ab34');
  });

  it('a refused color write leaves the displayed row, document and board revision untouched', async () => {
    const before = [{ ...sourceRow }];
    workbenchState.browserSources = before;
    const beforeDocument: DocumentStatus = { ...documentStatus };
    workbenchState.document = beforeDocument;
    const revision = workbenchState.boardRevision;
    const calls: string[] = [];

    restore = installBridge(async cmd => {
      calls.push(cmd);
      throw {
        code: 'layer_color_invalid',
        message: 'a layer\'s color must be #RRGGBB, got "red"'
      };
    });

    const applied = await setLayerColor('l1', 'red');

    expect(applied).toBe(false);
    expect(calls).toEqual(['layer_set_color']);
    expect(workbenchState.browserSources).toEqual(before);
    expect(workbenchState.document).toEqual(beforeDocument);
    expect(workbenchState.boardRevision).toBe(revision);
  });
});

// --- 145 T6 (S16 + S17): the display settings the organisms read --------------------------------
//
// The grid steps, the snap distance, the workspace page and the units are one stored block the
// host publishes through `get_settings`. The store keeps the effective values — absence is the
// built-in default — so the HUD, the status bar and the canvas never guess them apart.

describe('display settings in the store (145 T6)', () => {
  let restore: (() => void) | null = null;

  afterEach(() => {
    restore?.();
    setDisplaySettings({ ...DISPLAY_SETTINGS_DEFAULTS });
  });

  it('starts on the built-in defaults', () => {
    expect(workbenchState.displaySettings).toEqual(DISPLAY_SETTINGS_DEFAULTS);
    expect(DISPLAY_SETTINGS_DEFAULTS).toEqual({
      gridX: 1,
      gridY: 1,
      snapMax: 0,
      workspace: null,
      units: 'mm',
      unitsPrecision: 2,
      language: 'en'
    });
  });

  it('installs the effective settings the host answers with', async () => {
    restore = installBridge(command => {
      if (command === 'get_settings') {
        return Promise.resolve({
          theme: 'dark',
          gridX: 0.5,
          gridY: 2,
          snapMax: 0.05,
          workspace: 'A4',
          units: 'in',
          unitsPrecision: 3
        });
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });

    const read = await refreshDisplaySettings();

    expect(read).toBe(true);
    expect(workbenchState.displaySettings).toEqual({
      gridX: 0.5,
      gridY: 2,
      snapMax: 0.05,
      workspace: 'A4',
      units: 'in',
      unitsPrecision: 3,
      // The payload names no language, so the effective value is the built-in English (S18).
      language: 'en'
    });
  });

  it('falls back to the defaults for a payload that names none of them', async () => {
    setDisplaySettings({
      ...DISPLAY_SETTINGS_DEFAULTS,
      units: 'in',
      gridX: 0.5
    });
    restore = installBridge(command => {
      if (command === 'get_settings') return Promise.resolve({ theme: 'dark' });
      return Promise.reject(new Error(`no bridge for ${command}`));
    });

    const read = await refreshDisplaySettings();

    expect(read).toBe(true);
    expect(workbenchState.displaySettings).toEqual(DISPLAY_SETTINGS_DEFAULTS);
  });

  it('keeps whatever it had when the read fails, so a refusal is not a silent reset', async () => {
    setDisplaySettings({
      ...DISPLAY_SETTINGS_DEFAULTS,
      units: 'in',
      gridX: 0.5
    });
    restore = installBridge(async () => {
      throw new Error('state poisoned');
    });

    const read = await refreshDisplaySettings();

    expect(read).toBe(false);
    expect(workbenchState.displaySettings).toEqual({
      ...DISPLAY_SETTINGS_DEFAULTS,
      units: 'in',
      gridX: 0.5
    });
  });

  it('normalizes what it accepts: only the values the app declares survive', () => {
    // An unknown unit is not an inch and an unknown page is not a sheet: both fall back to the
    // built-ins instead of reaching the readouts. The precision is clamped into what `toFixed`
    // accepts, and a malformed number never reaches the grid. An unknown language falls back to
    // English without an error (145 T6, S18): an absent catalogue leaves the interface in English.
    expect(
      normalizeDisplaySettings({
        gridX: -3,
        gridY: Number.NaN,
        snapMax: -1,
        workspace: 'Letter',
        units: 'cm',
        unitsPrecision: 99,
        language: 'xx'
      })
    ).toEqual(DISPLAY_SETTINGS_DEFAULTS);
  });

  // 145 T6 (S18): the language is a stored preference like the units — the host publishes it, the
  // store keeps the effective value, and absence resolves to English.
  it('installs the stored language the host answers with', async () => {
    restore = installBridge(command => {
      if (command === 'get_settings') {
        return Promise.resolve({ theme: 'dark', language: 'es' });
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });

    const read = await refreshDisplaySettings();

    expect(read).toBe(true);
    expect(workbenchState.displaySettings.language).toBe('es');
  });

  it('resolves an absent language to English', async () => {
    setDisplaySettings({
      ...DISPLAY_SETTINGS_DEFAULTS,
      language: 'es'
    });
    restore = installBridge(command => {
      if (command === 'get_settings') return Promise.resolve({ theme: 'dark' });
      return Promise.reject(new Error(`no bridge for ${command}`));
    });

    const read = await refreshDisplaySettings();

    expect(read).toBe(true);
    expect(workbenchState.displaySettings.language).toBe('en');
  });
});

// 154 T4 (S2, gap B1): `cam_plan_generate` publishes the machining plan as `cam-plan@1`. The store
// validates the DTO instead of trusting it, keeps a refusal verbatim through `normalizeCommandRefusal`,
// and bumps a revision so the 2D canvas knows when to redraw its overlay.
const planPayload = {
  schema: 'cam-plan@1',
  segments: [
    {
      name: 'Clear non-copper',
      toolNumber: 1,
      moves: [
        {
          kind: 'rapid',
          from: [0, 0, 5],
          to: [10, 0, 5],
          arc: null
        },
        {
          kind: 'cut',
          from: [10, 0, -0.1],
          to: [10, 10, -0.1],
          arc: { center: [0, 0], ccw: true }
        },
        { kind: 'retract', from: [10, 10, -0.1], to: [10, 10, 5], arc: null }
      ]
    }
  ],
  timeS: 12.5,
  cutMm: 120,
  travelMm: 30
};

describe('workbench machining plan (154 T4, S2)', () => {
  let restore: (() => void) | null = null;

  beforeEach(() => {
    workbenchState.plan = null;
    workbenchState.planRefusal = null;
    workbenchState.planRevision = 0;
    setStatus('Ready', 'ok');
  });

  afterEach(() => {
    restore?.();
    restore = null;
  });

  it('normalizes a cam-plan@1 payload without losing a move or an arc', () => {
    expect(normalizePlanPayload(planPayload)).toEqual({ plan: planPayload });
  });

  it('rejects a payload that is not a cam-plan@1 plan instead of fabricating geometry', () => {
    for (const payload of [
      null,
      { schema: 'cam-plan@2', segments: [], timeS: 0, cutMm: 0, travelMm: 0 },
      { schema: 'cam-plan@1', timeS: 0, cutMm: 0, travelMm: 0 },
      { ...planPayload, timeS: '12.5' },
      {
        ...planPayload,
        segments: [
          {
            ...planPayload.segments[0],
            moves: [
              {
                kind: 'cut',
                from: [0, 0, 0],
                to: [1, 1, 0],
                arc: { center: [0], ccw: true }
              }
            ]
          }
        ]
      },
      {
        ...planPayload,
        segments: [
          {
            ...planPayload.segments[0],
            moves: [
              { kind: 'plunge', from: [0, 0, 0], to: [1, 1, 0], arc: null }
            ]
          }
        ]
      }
    ]) {
      const result = normalizePlanPayload(payload);
      expect('error' in result).toBe(true);
    }
  });

  it('invokes cam_plan_generate with no args, stores the plan and bumps the revision', async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (command, args) => {
      calls.push([command, args]);
      return planPayload;
    });

    await refreshPlan();

    // `@tauri-apps/api/core` passes `{}` when no args object is given.
    expect(calls).toEqual([['cam_plan_generate', {}]]);
    expect(workbenchState.plan).toEqual(planPayload);
    expect(workbenchState.planRefusal).toBeNull();
    expect(workbenchState.planRevision).toBe(1);
  });

  it('formats a structured refusal, clears any stale plan and still bumps the revision', async () => {
    workbenchState.plan = planPayload;
    workbenchState.planRevision = 4;
    restore = installBridge(async () => {
      throw {
        code: 'no_toolpaths',
        message: 'the document holds no toolpath to generate a plan from'
      };
    });

    await refreshPlan();

    expect(workbenchState.plan).toBeNull();
    expect(workbenchState.planRefusal).toEqual({
      code: 'no_toolpaths',
      message: 'the document holds no toolpath to generate a plan from'
    });
    expect(workbenchState.planRevision).toBe(5);
    expect(workbenchState.statusMessage).toBe(
      'Error: no_toolpaths: the document holds no toolpath to generate a plan from'
    );
    expect(workbenchState.statusKind).toBe('error');
  });

  it('reports an invalid payload as a refusal instead of installing it', async () => {
    restore = installBridge(async () => ({ schema: 'not-a-plan' }));

    await refreshPlan();

    expect(workbenchState.plan).toBeNull();
    expect(workbenchState.planRefusal?.code).toBe('plan_invalid');
    expect(workbenchState.planRevision).toBe(1);
  });
});

// --- 154 T3 (S4, gap B3): Layers and Origin commands -------------------------------------------

describe('layers and origin commands (154 T3, S4)', () => {
  let restore: (() => void) | null = null;
  const documentStatus: DocumentStatus = {
    schema: 'camcraft.document',
    documentSchema: 'camcraft.document/1',
    dirty: false,
    path: '/tmp/board.cmc',
    layerCount: 1,
    toolpathCount: 0,
    boardWidthMm: 100,
    boardHeightMm: 50,
    boardThicknessMm: 1.6
  };

  beforeEach(() => {
    setDocument(documentStatus);
    setStatus('Ready', 'ok');
    applyCamContext({
      schema: 'cam-context@2',
      layers: [],
      setupOrigin: 'bottom_left'
    });
    closeLayers();
    closeOrigin();
  });

  afterEach(() => {
    restore?.();
    restore = null;
    closeLayers();
    closeOrigin();
  });

  it('publishes setupOrigin from cam_context and clears it on clearProject', () => {
    applyCamContext({
      schema: 'cam-context@2',
      layers: [{ id: 'l1', effectiveName: 'top.gtl' }],
      setupOrigin: 'top_left',
      setupSideUp: 'top'
    });
    expect(workbenchState.setupOrigin).toBe('top_left');

    clearProject();
    expect(workbenchState.setupOrigin).toBeNull();
  });

  it('ignores an unknown setupOrigin instead of inventing a corner', () => {
    applyCamContext({
      schema: 'cam-context@2',
      layers: [],
      setupOrigin: 'upper_left'
    });
    expect(workbenchState.setupOrigin).toBeNull();
  });

  it('setBoardOrigin sends { corner }, installs the edit and re-reads cam_context', async () => {
    const calls: [string, unknown][] = [];
    let origin = 'bottom_left';
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'board_set_origin') {
        origin = String(args?.corner);
        return {
          schema: 'cam-geometry@1',
          document: { ...documentStatus, dirty: true }
        };
      }
      if (cmd === 'cam_context') {
        return { schema: 'cam-context@2', layers: [], setupOrigin: origin };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await setBoardOrigin('center');

    expect(applied).toBe(true);
    expect(calls).toEqual([
      ['board_set_origin', { corner: 'center' }],
      ['cam_context', {}]
    ]);
    expect(workbenchState.setupOrigin).toBe('center');
    expect(workbenchState.document?.dirty).toBe(true);
    expect(workbenchState.statusMessage).toBe('Setup origin: Center');
    expect(workbenchState.statusKind).toBe('ok');
    expect(workbenchState.originRefusal).toBeNull();
  });

  it('setBoardOrigin surfaces a refusal through normalizeCommandRefusal and writes nothing', async () => {
    const calls: string[] = [];
    restore = installBridge(async cmd => {
      calls.push(cmd);
      throw {
        code: 'origin_refused',
        message: 'the origin cannot be set without a document'
      };
    });

    const applied = await setBoardOrigin('top_left');

    expect(applied).toBe(false);
    expect(calls).toEqual(['board_set_origin']);
    expect(workbenchState.setupOrigin).toBe('bottom_left');
    expect(workbenchState.originRefusal).toEqual({
      code: 'origin_refused',
      message: 'the origin cannot be set without a document'
    });
    expect(workbenchState.statusMessage).toBe(
      'Error: origin_refused: the origin cannot be set without a document'
    );
    expect(workbenchState.statusKind).toBe('error');
  });

  it('renameLayer sends { layerId, name } and surfaces a refusal on the status line', async () => {
    const calls: [string, unknown][] = [];
    let name = 'top.gtl';
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_rename') {
        if (args?.name === '') {
          throw {
            code: 'layer_name_empty',
            message: 'a layer name cannot be blank'
          };
        }
        name = String(args?.name);
        return { schema: 'cam-geometry@1', document: documentStatus };
      }
      if (cmd === 'cam_context') {
        return {
          schema: 'cam-context@2',
          layers: [{ id: 'l1', effectiveName: name }],
          setupOrigin: 'bottom_left'
        };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    expect(await renameLayer('l1', 'front copper')).toBe(true);
    expect(calls[0]).toEqual([
      'layer_rename',
      { layerId: 'l1', name: 'front copper' }
    ]);
    expect(workbenchState.browserSources[0].name).toBe('front copper');
    expect(workbenchState.layerRefusal).toBeNull();

    expect(await renameLayer('l1', '')).toBe(false);
    expect(workbenchState.browserSources[0].name).toBe('front copper');
    expect(workbenchState.layerRefusal).toEqual({
      code: 'layer_name_empty',
      message: 'a layer name cannot be blank'
    });
    expect(workbenchState.statusMessage).toBe(
      'Error: layer_name_empty: a layer name cannot be blank'
    );
  });

  it('opens and closes the Layers and Origin dialogs', () => {
    openLayers();
    openOrigin();
    expect(workbenchState.layersOpen).toBe(true);
    expect(workbenchState.originOpen).toBe(true);
    closeLayers();
    closeOrigin();
    expect(workbenchState.layersOpen).toBe(false);
    expect(workbenchState.originOpen).toBe(false);
  });
});

// 154 T6 (S6, gap B5): the 2-Sided dialog's two geometry flows — the 4-hole alignment frame and
// the X reflection — go through the backend's own commands and answer with `GeometryEditDto`.
describe('workbench 2-Sided geometry edits', () => {
  let restore: (() => void) | null = null;
  const documentStatus: DocumentStatus = {
    schema: 'camcraft.document',
    documentSchema: 'camcraft.document/1',
    dirty: false,
    path: '/tmp/board.cmc',
    layerCount: 2,
    toolpathCount: 0,
    boardWidthMm: 100,
    boardHeightMm: 50,
    boardThicknessMm: 1.6
  };
  const geometryEdit = (dirty = true) => ({
    schema: 'cam-geometry@1',
    document: { ...documentStatus, dirty },
    historyDepth: 1,
    canUndo: true,
    canRedo: false,
    createdEntities: [],
    removedEntities: []
  });
  const geometry = {
    schema: 'cam-board-geometry@1',
    units: 'mm',
    bounds: null,
    layers: [
      {
        id: 'top',
        name: 'F.Cu',
        role: 'copper_top',
        side: 'top',
        visible: true,
        color: '#f00',
        bounds: null,
        contours: [{ id: 'c1', points: [], closed: true }],
        drills: [],
        slots: []
      },
      {
        id: 'drill',
        name: 'Excellon',
        role: 'drill',
        side: 'both',
        visible: true,
        color: '#0f0',
        bounds: null,
        contours: [],
        drills: [{ id: 'D1', x: -25, y: 20, diameter: 0.3 }],
        slots: [{ id: 'S1', x1: 0, y1: 0, x2: 1, y2: 0, width: 0.5 }]
      }
    ]
  };

  beforeEach(() => {
    setDocument(documentStatus);
    setStatus('Ready', 'ok');
    applyCamContext({
      schema: 'cam-context@2',
      layers: [
        { id: 'top', effectiveName: 'F.Cu', role: 'copper_top' },
        { id: 'drill', effectiveName: 'Excellon', role: 'drill' }
      ]
    });
    closeTwoSided();
    workbenchState.boardRevision = 0;
  });

  afterEach(() => {
    restore?.();
    restore = null;
    closeTwoSided();
  });

  it('opens and closes the 2-Sided dialog and clears its refusal and open flag on clearProject', () => {
    workbenchState.twoSidedRefusal = {
      code: 'geometry_refused',
      message: 'a test refusal'
    };
    openTwoSided();
    expect(workbenchState.twoSidedOpen).toBe(true);
    closeTwoSided();
    expect(workbenchState.twoSidedOpen).toBe(false);
    expect(workbenchState.twoSidedRefusal).toBeNull();

    openTwoSided();
    clearProject();
    expect(workbenchState.twoSidedOpen).toBe(false);
    expect(workbenchState.twoSidedRefusal).toBeNull();
  });

  it('addAlignmentFrame sends four geometry_add_drill payloads with distinct ids and installs the edit', async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'board_geometry') return geometry;
      if (cmd === 'geometry_add_drill') return geometryEdit();
      if (cmd === 'cam_context') {
        return {
          schema: 'cam-context@2',
          layers: [{ id: 'drill', role: 'drill', entityCount: 5 }]
        };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await addAlignmentFrame({
      layerId: 'drill',
      x: 25,
      y: 20,
      diameter: 0.3
    });

    expect(applied).toBe(true);
    expect(calls).toEqual([
      ['board_geometry', {}],
      [
        'geometry_add_drill',
        {
          request: {
            layerId: 'drill',
            entityId: 'frame1',
            x: -25,
            y: 20,
            diameter: 0.3
          }
        }
      ],
      [
        'geometry_add_drill',
        {
          request: {
            layerId: 'drill',
            entityId: 'frame2',
            x: 25,
            y: 20,
            diameter: 0.3
          }
        }
      ],
      [
        'geometry_add_drill',
        {
          request: {
            layerId: 'drill',
            entityId: 'frame3',
            x: -25,
            y: -20,
            diameter: 0.3
          }
        }
      ],
      [
        'geometry_add_drill',
        {
          request: {
            layerId: 'drill',
            entityId: 'frame4',
            x: 25,
            y: -20,
            diameter: 0.3
          }
        }
      ],
      ['cam_context', {}]
    ]);
    expect(workbenchState.document?.dirty).toBe(true);
    expect(workbenchState.boardRevision).toBe(1);
    expect(workbenchState.browserSources[0].entityCount).toBe(5);
    expect(workbenchState.twoSidedRefusal).toBeNull();
    expect(workbenchState.statusMessage).toBe(
      'Alignment frame: 4 drills added to drill'
    );
    expect(workbenchState.statusKind).toBe('ok');
  });

  it('addAlignmentFrame mints unique frame ids when the prefix already exists', async () => {
    // The document's entity ids come from `board_geometry`: occupy frame1..frame4 there.
    const used = new Set(['frame1', 'frame2', 'frame3', 'frame4']);
    const added: string[] = [];
    const occupied = {
      ...geometry,
      layers: geometry.layers.map((layer, index) =>
        index === 1
          ? {
              ...layer,
              drills: [
                ...layer.drills,
                ...[...used].map(id => ({
                  id,
                  x: 0,
                  y: 0,
                  diameter: 0.3
                }))
              ]
            }
          : layer
      )
    };
    restore = installBridge(async (cmd, args) => {
      if (cmd === 'board_geometry') return occupied;
      if (cmd === 'geometry_add_drill') {
        const id = (args as { request: { entityId: string } }).request.entityId;
        expect(used.has(id)).toBe(false);
        added.push(id);
        used.add(id);
        return geometryEdit();
      }
      if (cmd === 'cam_context') return { schema: 'cam-context@2', layers: [] };
      throw new Error(`unexpected command ${cmd}`);
    });

    expect(
      await addAlignmentFrame({ layerId: 'drill', x: 25, y: 20, diameter: 0.3 })
    ).toBe(true);
    expect(added).toEqual(['frame5', 'frame6', 'frame7', 'frame8']);
  });

  it('addAlignmentFrame surfaces a refusal verbatim and writes nothing', async () => {
    const calls: string[] = [];
    restore = installBridge(async cmd => {
      calls.push(cmd);
      if (cmd === 'board_geometry') return geometry;
      throw {
        code: 'unknown_layer',
        message: 'layer "drill" is not in the document'
      };
    });

    const applied = await addAlignmentFrame({
      layerId: 'drill',
      x: 25,
      y: 20,
      diameter: 0.3
    });

    expect(applied).toBe(false);
    expect(calls).toEqual(['board_geometry', 'geometry_add_drill']);
    expect(workbenchState.document?.dirty).toBe(false);
    expect(workbenchState.boardRevision).toBe(0);
    expect(workbenchState.twoSidedRefusal).toEqual({
      code: 'unknown_layer',
      message: 'layer "drill" is not in the document'
    });
    expect(workbenchState.statusMessage).toBe(
      'Error: unknown_layer: layer "drill" is not in the document'
    );
    expect(workbenchState.statusKind).toBe('error');
  });

  it('addAlignmentFrame rolls back drills added before a later failure and reports the original refusal', async () => {
    const calls: [string, unknown][] = [];
    const live = new Set(['c1', 'D1', 'S1']);
    const refusal = {
      code: 'geometry_refused',
      message: 'drill layer is full'
    };
    let rejectThird = true;
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'board_geometry') {
        return {
          ...geometry,
          layers: geometry.layers.map(layer => ({
            ...layer,
            contours: (layer.contours ?? []).filter(e => live.has(e.id)),
            drills: (layer.drills ?? []).filter(e => live.has(e.id)),
            slots: (layer.slots ?? []).filter(e => live.has(e.id))
          }))
        };
      }
      if (cmd === 'geometry_add_drill') {
        const id = (args as { request: { entityId: string } }).request.entityId;
        if (live.has(id)) {
          throw { code: 'duplicate_entity', message: `id ${id} taken` };
        }
        if (rejectThird && id === 'frame3') throw refusal;
        live.add(id);
        return geometryEdit();
      }
      if (cmd === 'geometry_delete') {
        for (const id of (args as { request: { entityIds: string[] } }).request
          .entityIds) {
          live.delete(id);
        }
        return geometryEdit(false);
      }
      if (cmd === 'cam_context') {
        return { schema: 'cam-context@2', layers: [] };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await addAlignmentFrame({
      layerId: 'drill',
      x: 25,
      y: 20,
      diameter: 0.3
    });

    expect(applied).toBe(false);
    expect(calls.map(([cmd]) => cmd)).toEqual([
      'board_geometry',
      'geometry_add_drill',
      'geometry_add_drill',
      'geometry_add_drill',
      'geometry_delete',
      'cam_context'
    ]);
    expect(calls[4]).toEqual([
      'geometry_delete',
      { request: { entityIds: ['frame1', 'frame2'] } }
    ]);
    expect(workbenchState.twoSidedRefusal).toEqual(refusal);
    expect(workbenchState.statusMessage).toBe(
      'Error: geometry_refused: drill layer is full'
    );
    expect(workbenchState.statusKind).toBe('error');
    expect(workbenchState.document?.dirty).toBe(false);
    expect([...live].sort()).toEqual(['D1', 'S1', 'c1']);

    // The compensating delete freed frame1 and frame2, so a retry can reuse them.
    rejectThird = false;
    calls.length = 0;
    expect(
      await addAlignmentFrame({
        layerId: 'drill',
        x: 25,
        y: 20,
        diameter: 0.3
      })
    ).toBe(true);
    expect(
      calls
        .filter(([cmd]) => cmd === 'geometry_add_drill')
        .map(
          ([, args]) =>
            (args as { request: { entityId: string } }).request.entityId
        )
    ).toEqual(['frame1', 'frame2', 'frame3', 'frame4']);
    expect(calls.some(([cmd]) => cmd === 'geometry_delete')).toBe(false);
  });

  it('addAlignmentFrame still reports the original refusal when its compensating delete fails', async () => {
    const calls: string[] = [];
    restore = installBridge(async cmd => {
      calls.push(cmd);
      if (cmd === 'board_geometry') return geometry;
      if (
        cmd === 'geometry_add_drill' &&
        calls.filter(c => c === cmd).length < 3
      ) {
        return geometryEdit();
      }
      if (cmd === 'geometry_delete') {
        throw { code: 'rollback_refused', message: 'cannot delete drill' };
      }
      if (cmd === 'cam_context') return { schema: 'cam-context@2', layers: [] };
      throw {
        code: 'geometry_refused',
        message: 'drill layer is full'
      };
    });

    expect(
      await addAlignmentFrame({
        layerId: 'drill',
        x: 25,
        y: 20,
        diameter: 0.3
      })
    ).toBe(false);
    expect(calls).toEqual([
      'board_geometry',
      'geometry_add_drill',
      'geometry_add_drill',
      'geometry_add_drill',
      'geometry_delete',
      'cam_context'
    ]);
    expect(workbenchState.twoSidedRefusal).toEqual({
      code: 'geometry_refused',
      message: 'drill layer is full'
    });
    expect(workbenchState.statusMessage).toBe(
      'Error: geometry_refused: drill layer is full (2 of 4 drills added; rollback failed)'
    );
    expect(workbenchState.statusKind).toBe('error');
  });

  it("mirrorLayerX sends the selected layers' entity ids in one geometry_mirror step", async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'board_geometry') return geometry;
      if (cmd === 'geometry_mirror') return geometryEdit();
      if (cmd === 'cam_context') return { schema: 'cam-context@2', layers: [] };
      throw new Error(`unexpected command ${cmd}`);
    });

    const applied = await mirrorLayerX(['drill']);

    expect(applied).toBe(true);
    expect(calls).toEqual([
      ['board_geometry', {}],
      [
        'geometry_mirror',
        {
          request: {
            entityIds: ['D1', 'S1'],
            x: 0,
            y: 0,
            axis: 'X'
          }
        }
      ],
      ['cam_context', {}]
    ]);
    expect(workbenchState.document?.dirty).toBe(true);
    expect(workbenchState.boardRevision).toBe(1);
    expect(workbenchState.twoSidedRefusal).toBeNull();
    expect(workbenchState.statusMessage).toBe(
      'Reflected in X: 2 entities mirrored'
    );
    expect(workbenchState.statusKind).toBe('ok');
  });

  it('mirrorLayerX surfaces a refusal through normalizeCommandRefusal and writes nothing', async () => {
    const calls: string[] = [];
    restore = installBridge(async cmd => {
      calls.push(cmd);
      if (cmd === 'board_geometry') return geometry;
      throw {
        code: 'mirror_refused',
        message: 'the selection is empty'
      };
    });

    const applied = await mirrorLayerX(['drill']);

    expect(applied).toBe(false);
    expect(calls).toEqual(['board_geometry', 'geometry_mirror']);
    expect(workbenchState.document?.dirty).toBe(false);
    expect(workbenchState.boardRevision).toBe(0);
    expect(workbenchState.twoSidedRefusal).toEqual({
      code: 'mirror_refused',
      message: 'the selection is empty'
    });
    expect(workbenchState.statusMessage).toBe(
      'Error: mirror_refused: the selection is empty'
    );
    expect(workbenchState.statusKind).toBe('error');
  });
});

// 154 T7 (S7, gap B6): the command console runs script lines over the open document through
// `script_run_inline` as one transaction. Every run appends one bounded entry with the exact text
// and its report or refusal; a successful script may have changed the document, so the store
// refreshes `document` and `cam_context` the same way `invokeLayerEdit` does.
describe('workbench command console (154 T7, S7)', () => {
  let restore: (() => void) | null = null;
  const documentStatus: DocumentStatus = {
    schema: 'camcraft.document',
    documentSchema: 'camcraft.document/1',
    dirty: false,
    path: '/tmp/board.cmc',
    layerCount: 2,
    toolpathCount: 0,
    boardWidthMm: 100,
    boardHeightMm: 50,
    boardThicknessMm: 1.6
  };
  const camContext = {
    schema: 'cam-context@2',
    layers: [
      { id: 'top', effectiveName: 'F.Cu', role: 'copper_top', entityCount: 3 }
    ]
  };

  beforeEach(() => {
    setDocument(documentStatus);
    setStatus('Ready', 'ok');
    clearConsole();
    closeConsole();
    workbenchState.boardRevision = 0;
    workbenchState.browserSources = [];
  });

  afterEach(() => {
    restore?.();
    restore = null;
    closeConsole();
    clearConsole();
  });

  it('opens and closes the console and clears its log', () => {
    expect(workbenchState.consoleOpen).toBe(false);
    openConsole();
    expect(workbenchState.consoleOpen).toBe(true);
    closeConsole();
    expect(workbenchState.consoleOpen).toBe(false);

    workbenchState.consoleEntries = [
      { text: 'validate', ok: true, output: 'valid' }
    ];
    clearConsole();
    expect(workbenchState.consoleEntries).toEqual([]);
  });

  it('runs the exact text through script_run_inline and refreshes document and cam_context', async () => {
    const calls: [string, unknown][] = [];
    const changed = { ...documentStatus, dirty: true, layerCount: 3 };
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'script_run_inline') {
        return {
          schema: 'cam-script-run@1',
          report: 'valid: document is valid',
          notices: 'wrote things'
        };
      }
      if (cmd === 'document_status') return changed;
      if (cmd === 'cam_context') return camContext;
      throw new Error(`unexpected command ${cmd}`);
    });

    const ok = await runConsoleScript('import board.dxf');

    expect(ok).toBe(true);
    expect(calls).toEqual([
      ['script_run_inline', { request: { text: 'import board.dxf' } }],
      ['document_status', {}],
      ['cam_context', {}]
    ]);
    expect(workbenchState.consoleEntries).toEqual([
      {
        text: 'import board.dxf',
        ok: true,
        output: 'valid: document is valid\nwrote things'
      }
    ]);
    expect(workbenchState.document).toEqual(changed);
    expect(workbenchState.boardRevision).toBe(1);
    expect(workbenchState.browserSources.map(row => row.entityCount)).toEqual([
      3
    ]);
    expect(workbenchState.statusMessage).toBe(
      'valid: document is valid\nwrote things'
    );
    expect(workbenchState.statusKind).toBe('ok');
  });

  it('appends the refusal through normalizeCommandRefusal and leaves the document untouched', async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'script_run_inline') {
        throw {
          code: 'script_refused',
          message: 'line 1:1: unknown command "validte"'
        };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    const ok = await runConsoleScript('validte');

    expect(ok).toBe(false);
    expect(calls).toEqual([
      ['script_run_inline', { request: { text: 'validte' } }]
    ]);
    expect(workbenchState.consoleEntries).toEqual([
      {
        text: 'validte',
        ok: false,
        output: 'script_refused: line 1:1: unknown command "validte"'
      }
    ]);
    expect(workbenchState.document).toEqual(documentStatus);
    expect(workbenchState.boardRevision).toBe(0);
    expect(workbenchState.statusMessage).toBe(
      'Error: script_refused: line 1:1: unknown command "validte"'
    );
    expect(workbenchState.statusKind).toBe('error');
  });

  it('reports the script result after an earlier refusal when the refreshes are healthy', async () => {
    let calls = 0;
    restore = installBridge(async cmd => {
      if (cmd === 'script_run_inline') {
        calls += 1;
        if (calls === 1) {
          throw {
            code: 'script_refused',
            message: 'line 1:1: unknown command "validte"'
          };
        }
        return {
          schema: 'cam-script-run@1',
          report: 'valid: document is valid',
          notices: ''
        };
      }
      // The second refresh succeeds without publishing a document, leaving the refusal's
      // error status untouched unless the run establishes its own baseline.
      if (cmd === 'document_status') return calls === 1 ? documentStatus : null;
      if (cmd === 'cam_context') return camContext;
      throw new Error(`unexpected command ${cmd}`);
    });

    expect(await runConsoleScript('validte')).toBe(false);
    expect(workbenchState.statusKind).toBe('error');
    expect(await runConsoleScript('validate')).toBe(true);
    expect(workbenchState.statusMessage).toBe('valid: document is valid');
    expect(workbenchState.statusKind).toBe('ok');
  });

  it('reports a post-commit refresh failure without rejecting the script or appending a refusal', async () => {
    const calls: [string, unknown][] = [];
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'script_run_inline') {
        return {
          schema: 'cam-script-run@1',
          report: 'import: board imported',
          notices: ''
        };
      }
      if (cmd === 'document_status') {
        throw new Error('document refresh offline');
      }
      if (cmd === 'cam_context') return camContext;
      throw new Error(`unexpected command ${cmd}`);
    });

    const ok = await runConsoleScript('import board.dxf');

    expect(ok).toBe(true);
    expect(calls).toEqual([
      ['script_run_inline', { request: { text: 'import board.dxf' } }],
      ['document_status', {}],
      ['cam_context', {}]
    ]);
    expect(workbenchState.consoleEntries).toEqual([
      {
        text: 'import board.dxf',
        ok: true,
        output: 'import: board imported'
      }
    ]);
    expect(workbenchState.boardRevision).toBe(1);
    expect(workbenchState.statusMessage).toBe(
      'Script ran, but refreshing the view failed: document refresh offline'
    );
    expect(workbenchState.statusKind).toBe('error');
  });

  it('reports a cam_context refresh failure distinctly after a committed script', async () => {
    restore = installBridge(async cmd => {
      if (cmd === 'script_run_inline') {
        return {
          schema: 'cam-script-run@1',
          report: 'ncc: toolpaths written',
          notices: ''
        };
      }
      if (cmd === 'document_status') return documentStatus;
      if (cmd === 'cam_context') throw new Error('cam_context offline');
      throw new Error(`unexpected command ${cmd}`);
    });

    const ok = await runConsoleScript('ncc');

    expect(ok).toBe(true);
    expect(workbenchState.consoleEntries).toEqual([
      { text: 'ncc', ok: true, output: 'ncc: toolpaths written' }
    ]);
    expect(workbenchState.statusMessage).toBe(
      'Script ran, but refreshing the view failed: cam_context unavailable: Error: cam_context offline'
    );
    expect(workbenchState.statusKind).toBe('error');
  });

  it('keeps the log bounded to the newest entries', async () => {
    restore = installBridge(async (cmd, args) => {
      if (cmd === 'script_run_inline') {
        return {
          schema: 'cam-script-run@1',
          report: String((args as { request: { text: string } }).request.text),
          notices: ''
        };
      }
      if (cmd === 'document_status') return documentStatus;
      if (cmd === 'cam_context') return camContext;
      throw new Error(`unexpected command ${cmd}`);
    });

    for (let n = 1; n <= CONSOLE_MAX_ENTRIES + 3; n += 1) {
      await runConsoleScript(`validate ${n}`);
    }

    expect(workbenchState.consoleEntries).toHaveLength(CONSOLE_MAX_ENTRIES);
    expect(workbenchState.consoleEntries[0].text).toBe('validate 4');
    expect(workbenchState.consoleEntries.at(-1)?.text).toBe(
      `validate ${CONSOLE_MAX_ENTRIES + 3}`
    );
  });

  it('closes the console when the project is cleared', () => {
    openConsole();
    clearProject();
    expect(workbenchState.consoleOpen).toBe(false);
  });
});
