import {
  normalizeCommandRefusal,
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
};

export const workbenchView: WorkbenchView = $state({
  hudVisible: true,
  browserVisible: true,
  inspectorVisible: true,
  fullscreen: false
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
