import { beforeEach, describe, expect, it } from 'vitest';
import type { CamOperation, DocumentStatus } from './workbench.svelte';
import {
  applyCamContext,
  normalizeCamContext,
  refreshCamContext,
  selectBoardObject,
  selectBrowserObject,
  selectOperation,
  setBrowserTab,
  setDocument,
  setOperations,
  setPointerPosition,
  setStatus,
  setStatusMessage,
  toggleSection,
  workbenchState
} from './workbench.svelte';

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
const operation: CamOperation = {
  id: 'op-1',
  index: 1,
  name: 'Profile outline',
  type: null,
  tool: null,
  zCutMm: null,
  plungeFeedMmPerMin: null,
  hitCount: null,
  tools: null,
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
      visible: true,
      entityCount: 1284,
      provenance: {
        file: 'top.gtl',
        format: 'gerber',
        date: '2026-01-01',
        hash: 'abc'
      }
    });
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
      visible: null,
      entityCount: null,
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
    const prev = (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    try {
      await refreshCamContext();
      expect(workbenchState.browserLoad).toEqual({
        status: 'error',
        message: 'Project objects are available only in the desktop app.'
      });
    } finally {
      if (prev === undefined) {
        delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
      } else {
        (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = prev;
      }
    }
  });

  it('surfaces the real cause when the command fails inside the desktop app', async () => {
    const prev = (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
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
        delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
      } else {
        (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = prev;
      }
    }
  });
});
