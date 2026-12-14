import {
  type EntitySelection,
  measureDistanceMm,
  pruneEntitySelection
} from '../organisms/boardView';
import type { DocumentStatus } from './workbench.svelte';
import {
  bumpBoardRevision,
  normalizeCommandRefusal,
  refreshCamContext,
  selectBrowserObject,
  setDocument,
  setLayerVisible,
  setStatus,
  workbenchState
} from './workbench.svelte';

// 145 T2 (S4 + S5 + S6 + S7): the workbench view — the four things the `View` band of the ribbon
// shows and hides, plus the bulk layer visibility that belongs to the same band.
//
// It is presentation, never document data: `workbenchState` holds what the document and the panels
// read, and this module holds what the operator put on screen. Nothing here is saved, and closing a
// project keeps the chrome the operator chose — a HUD they hid stays hidden for the next board.
//
// The layer commands are the one exception in the other direction: they write the document, and
// they do it through `setLayerVisible`, the same command the Browser's per-row toggle uses. There is
// one way to change a layer's visibility, and the bulk command is that way called once per layer.

/** What the operator has on screen. All four start shown, which is how the workbench opens. */
export type WorkbenchView = {
  hudVisible: boolean;
  browserVisible: boolean;
  inspectorVisible: boolean;
  fullscreen: boolean;
  /** 145 S9: whether the canvas clicks measure a distance instead of selecting. */
  measuring: boolean;
  /** 145 S9: the board point the first measure click set, before the second one. */
  measureAnchor: { x: number; y: number } | null;
  /** 145 S9: the finished two-click segment, with its distance in millimetres. */
  measureSegment: MeasureSegment | null;
  /** 145 S10: the ids of the layers `Ctrl+A` selected in the browser panel. */
  layerSelection: string[];
  /** 145 S20: the entity a canvas click named, or `null` for an empty-space click. */
  entitySelection: EntitySelection | null;
};

export const workbenchView: WorkbenchView = $state({
  hudVisible: true,
  browserVisible: true,
  inspectorVisible: true,
  fullscreen: false,
  // 145 T3 (S9): the measuring canvas. `measuring` is the mode the `Measure` command toggles, the
  // anchor the first click sets, and the segment the second one publishes.
  measuring: false,
  measureAnchor: null as { x: number; y: number } | null,
  measureSegment: null as MeasureSegment | null,
  // 145 T3 (S10): the layers `Ctrl+A` selected, as the browser panel highlights them.
  layerSelection: [] as string[],
  // 145 T8 (S20): the entity a canvas click named, as the canvas highlights it and the delete
  // command addresses it.
  entitySelection: null as EntitySelection | null
});

/** 145 S5: `Toggle HUD`. It removes the cards and touches nothing else — no view, no document. */
export function toggleHud() {
  workbenchView.hudVisible = !workbenchView.hudVisible;
}

/** 145 S6: `Toggle browser`. The template hands the freed column back to the canvas. */
export function toggleBrowserPanel() {
  workbenchView.browserVisible = !workbenchView.browserVisible;
}

/** 145 S6: `Toggle inspector`, the same trade on the other side. */
export function toggleInspectorPanel() {
  workbenchView.inspectorVisible = !workbenchView.inspectorVisible;
}

/**
 * 145 S4: show or hide every source layer at once, as one undoable step per layer.
 *
 * It is `setLayerVisible` called once per layer that is not already in the asked state, so a bulk
 * command adds no second path to the document and a layer already in that state is not a history
 * step. With no layers — an empty document, or a `cam_context` that has not been read yet — it
 * invokes nothing and answers `true`, which is the "responds without error" half of the criterion.
 */
export async function setAllLayersVisible(visible: boolean): Promise<boolean> {
  const pending = workbenchState.browserSources.filter(
    layer => layer.visible !== visible
  );
  let applied = true;
  for (const layer of pending) {
    applied = (await setLayerVisible(layer.id, visible)) && applied;
  }
  return applied;
}

/**
 * 145 S7: enter or leave fullscreen (`window_set_fullscreen`).
 *
 * The window owns the state and the command answers what it applied, so the UI mirrors the answer
 * instead of its own guess: a refused change leaves the surface as it was and says why on the status
 * line. Fullscreen is never a document step and is never written to the document — the command takes
 * no document state at all.
 */
export async function toggleFullscreen(): Promise<boolean> {
  const next = !workbenchView.fullscreen;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const applied = await invoke<boolean>('window_set_fullscreen', {
      fullscreen: next
    });
    workbenchView.fullscreen = applied === true;
    return workbenchView.fullscreen;
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
    return false;
  }
}

// 145 T3 (O9): the measuring canvas and the browser selection the canvas clicks drive. Both are
// presentation state like the chrome above — nothing here is saved, and an empty document answers
// without error — but the selection channel is the one `selectBrowserObject` already owns, so the
// canvas reaches the browser through it instead of a second path to the same rows.

/** One measured two-click segment, in board millimetres. */
export type MeasureSegment = {
  ax: number;
  ay: number;
  bx: number;
  by: number;
  distanceMm: number;
};

/**
 * 145 S9: `Measure` enters or leaves the two-click distance mode. Leaving it erases the anchor and
 * the segment, so the canvas has nothing to draw after `Esc` or a second press of the command.
 */
export function toggleMeasure(): boolean {
  workbenchView.measuring = !workbenchView.measuring;
  if (!workbenchView.measuring) {
    workbenchView.measureAnchor = null;
    workbenchView.measureSegment = null;
  }
  return workbenchView.measuring;
}

/**
 * 145 S9: one click of the measuring canvas, in board millimetres.
 *
 * The first click sets the anchor and answers `null`; the second publishes the segment with the
 * distance `measureDistanceMm` computes — the same arithmetic the HUD's millimetre readout is built
 * on — and drops the anchor, so the next click starts a fresh measurement.
 */
export function recordMeasurePoint(
  xMm: number,
  yMm: number
): MeasureSegment | null {
  const anchor = workbenchView.measureAnchor;
  if (!anchor) {
    workbenchView.measureAnchor = { x: xMm, y: yMm };
    workbenchView.measureSegment = null;
    return null;
  }
  const segment: MeasureSegment = {
    ax: anchor.x,
    ay: anchor.y,
    bx: xMm,
    by: yMm,
    distanceMm: measureDistanceMm(anchor.x, anchor.y, xMm, yMm)
  };
  workbenchView.measureSegment = segment;
  workbenchView.measureAnchor = null;
  return segment;
}

/** 145 S9: `Esc` while measuring — the mode leaves and no trace is left on the canvas. */
export function cancelMeasure(): void {
  workbenchView.measuring = false;
  workbenchView.measureAnchor = null;
  workbenchView.measureSegment = null;
}

/**
 * 145 S8: the single object a canvas click named, or `null` for the empty-space click that clears.
 *
 * It is `selectBrowserObject` — the one selection channel the Browser rows and the Inspector share
 * — with the multi-selection handed back in, so the two ways of selecting never show at once.
 */
export function selectBoardObjectAt(id: string | null): void {
  workbenchView.layerSelection = [];
  selectBrowserObject(id);
}

/**
 * 145 S10: `Ctrl+A` selects every visible layer of the browser panel.
 *
 * The ids come from the `cam_context` rows the panel renders, never from a list this module keeps;
 * a layer the document has hidden is not selected. With no layers — an empty document, or a
 * `cam_context` that has not been read — the answer is an empty set and no error. It replaces a
 * single selection with the set: one panel, one selection.
 */
export function selectAllVisibleLayers(): string[] {
  const ids = workbenchState.browserSources
    .filter(layer => layer.visible !== false)
    .map(layer => layer.id);
  workbenchView.layerSelection = ids;
  selectBrowserObject(null);
  return ids;
}

/**
 * 145 S20: the single entity a canvas click named, or `null` for the empty-space click that clears.
 *
 * The click names a layer too, so the browser keeps showing the row through the same channel it
 * always has — `selectBoardObjectAt` — and a click that names no entity clears both channels at
 * once, exactly as the layer-only selection did.
 */
export function selectEntityAt(selection: EntitySelection | null): void {
  workbenchView.entitySelection = selection;
  selectBoardObjectAt(selection ? selection.layerId : null);
}

/**
 * 145 S20: delete the selected entity through the registered command, `geometry_delete`.
 *
 * One command, one undo step: the backend refuses in one piece an entity a toolpath cites, and the
 * answer it returns is the document it wrote, so this installs that document, bumps the board
 * revision so the canvas refetches a payload without the entity, lets the Browser re-read
 * `cam_context`, and clears the selection. A refusal — the cited entity above all — is the
 * command's own sentence on the status line, naming the toolpath, and nothing is written: the
 * document, the revision and the selection stay exactly as they were.
 *
 * With nothing selected it invokes nothing and answers `false`, so an empty selection or an empty
 * document is a no-op without error.
 */
export async function deleteSelectedEntity(): Promise<boolean> {
  const selection = workbenchView.entitySelection;
  if (!selection) return false;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const edit = await invoke<{ document: DocumentStatus }>('geometry_delete', {
      request: { entityIds: [selection.entityId] }
    });
    setDocument(edit.document);
    bumpBoardRevision();
    await refreshCamContext();
    workbenchView.entitySelection = null;
    return true;
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
    return false;
  }
}

/**
 * 145 S10: `Esc` with no measurement running, or the Browser's clear button. Both selection
 * channels are emptied; called with nothing selected it is a no-op without error.
 */
export function clearBrowserSelection(): void {
  workbenchView.layerSelection = [];
  selectBrowserObject(null);
}

/**
 * The picked ids the currently installed document still publishes (145 T3, S8 + S10).
 *
 * Layer ids are positional (`l1`, `l2`, …), so they collide across documents: a set carried over an
 * import, a clear or a switch would highlight rows the operator never picked in this document.
 * `selectedBoardObjectId` is cleared inside `setDocument` (`workbench.svelte.ts`), but that file is
 * append-only for this wave, so the pruning lives here instead: the published `cam_context` rows
 * are the definition of "the current document's layers", so the answer is self-healing at every
 * read, no matter who changed the document or when — including the unsaved-document switch that
 * `documentIdentity` cannot distinguish. A `cam_context` that has not been read prunes to nothing.
 */
export function pruneLayerSelection(): string[] {
  const rows = workbenchState.browserSources;
  return workbenchView.layerSelection.filter(id =>
    rows.some(row => row.id === id)
  );
}

/**
 * The entity selection the payload the canvas is drawing still answers for (145 T8, S20).
 *
 * The pruning arithmetic is `pruneEntitySelection` (`boardView.ts`), pure and tested there; the
 * canvas calls this with its own payload, so a selection whose entity is gone — deleted, or left
 * behind by a document switch the identity cannot distinguish — self-heals at the read, the same
 * rule `pruneLayerSelection` applies to the browser rows.
 */
export function pruneEntitySelectionInView(
  geometry: Parameters<typeof pruneEntitySelection>[0]
): EntitySelection | null {
  return pruneEntitySelection(geometry, workbenchView.entitySelection);
}
