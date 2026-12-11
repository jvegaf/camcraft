<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import { onMount } from 'svelte';
import {
  BoardCanvas,
  BoardEmptyState,
  CamObjectBrowser,
  OperationInspector,
  RibbonToolbar,
  StatusBar,
  ViewportHud
} from '$lib/components/organisms';
import { WorkbenchTemplate } from '$lib/components/templates';
import {
  bumpBoardRevision,
  clearProject,
  normalizeCommandRefusal,
  openSettings,
  openToolLibrary,
  refreshCamContext,
  refreshDocumentStatus,
  refreshOperations,
  refreshRecents,
  setDocument,
  setStatus,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';

// Workbench page (101 T2, S2): the body of the old `WorkbenchShell` component, now the route screen
// the `atomic-design` skill asks for ("Route screen wiring data/actions → Page in `src/routes/`").
// Every Tauri handler, the mount-time bridge calls and the document status wiring live here;
// `WorkbenchTemplate` (atomic tier: Template) only supplies the frame, the backdrop and the region
// slots.
//
// The page still declares `projectName` as an optional prop with its historical default so a
// consumer can mount it with a different label without the page hard-coding one.
interface Props {
  projectName?: string;
}

let { projectName = 'document.cam' }: Props = $props();

// `open_board_sources` replaces the document and reports the folder import's own counts, so the
// status bar can say how many layers entered and what was left out.
type BoardSourcesResult = {
  schema: string;
  document: NonNullable<typeof workbenchState.document>;
  importedCount: number;
  unrecognizedCount: number;
  warningCount: number;
};

function boardSourcesSummary(result: BoardSourcesResult): string {
  return `Board sources opened: ${result.document.layerCount} layers from ${result.importedCount} files · ${result.unrecognizedCount} unrecognized · ${result.warningCount} warnings`;
}

// 124 T4 (S6): the page root carries the geometry attribute and the page owns the collapsed state.
let collapsed = $state(false);

onMount(() => {
  void refreshDocumentStatus();
  void refreshCamContext();
  // The toolpaths the Browser lists and the Inspector edits are the ones `cam_operations` publishes:
  // `cam_context` carries layers, not toolpaths (`src-tauri/src/lib.rs:208-232`).
  void refreshOperations();
  // The viewport's empty state offers the recents the store already reads; this is the only
  // `list_recents` call the screen makes.
  void refreshRecents();
});

async function handleOpen() {
  try {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Camcraft document', extensions: ['cmc'] }]
    });
    if (!selected || Array.isArray(selected)) return;
    const status = await invoke<typeof workbenchState.document>(
      'open_document',
      { path: selected }
    );
    setDocument(status);
    setStatus('Document opened', 'ok');
    void refreshCamContext();
    void refreshOperations();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

// 131 T1 (S2): `New project` asks for the Gerber/Excellon folder and imports it. The folder picker
// and `open_board_sources` are the same body the ribbon's `Open board sources` command uses, so both
// commands reach one handler. A cancelled picker does nothing at all: no `new_document`, no document
// mutation, no status claim.
async function handleOpenBoardSources() {
  try {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected !== 'string') return;
    const result = await invoke<BoardSourcesResult>('open_board_sources', {
      path: selected
    });
    setDocument(result.document);
    // 131 T3 (S9): an import replaces the geometry the viewport shows, and the new document may keep
    // the previous path (`null`) and layer count, so the board view gets an explicit signal.
    bumpBoardRevision();
    setStatus(boardSourcesSummary(result), 'ok');
    void refreshCamContext();
    void refreshOperations();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

// 131 T1 (S8): the empty state's recents reopen a saved `.cmc` through the same command
// `Open project` uses.
async function handleOpenRecent(path: string) {
  try {
    const status = await invoke<typeof workbenchState.document>(
      'open_document',
      { path }
    );
    setDocument(status);
    setStatus('Document opened', 'ok');
    void refreshCamContext();
    void refreshOperations();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

async function handleSave() {
  // 131 S12: `Back` closes the project by dropping the document. A save with no document open
  // must not reach `save_document`: the backend falls back to its own path when `path` is `null`
  // (`src-tauri/src/lib.rs:928-933`), which would re-attach and re-save the closed project.
  if (!workbenchState.document) {
    setStatus('No project open', 'info');
    return;
  }
  try {
    const path = workbenchState.document.path ?? null;
    const status = await invoke<typeof workbenchState.document>(
      'save_document',
      { path }
    );
    setDocument(status);
    setStatus('Document saved', 'ok');
    void refreshCamContext();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

async function handleSaveAs() {
  // 131 S12: same refusal as `handleSave`; a closed project has nothing to save under a new name.
  if (!workbenchState.document) {
    setStatus('No project open', 'info');
    return;
  }
  try {
    const target = await save({
      filters: [{ name: 'Camcraft document', extensions: ['cmc'] }]
    });
    if (!target) return;
    const status = await invoke<typeof workbenchState.document>(
      'save_document',
      { path: target }
    );
    setDocument(status);
    setStatus('Document saved', 'ok');
    void refreshCamContext();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

async function handleNew() {
  // 131 T1 (S2): there is no empty document to create. A project starts from the board folder it
  // imports, so `New project` is the folder picker, not a `new_document` with invented contents.
  await handleOpenBoardSources();
}

// 129 T6 (S4 + S9): the program write the IPC exposes, reached from the page. Both paths are the
// ones the host's dialogs returned — the post-processor from an open dialog, the destination from a
// save dialog — which is exactly what `ProgramWriteRequest` asks for; nothing is derived here. A
// cancelled picker invokes nothing and changes nothing, and the page does not restate the command's
// rules: it repeats the code and the message the command answered with. The refusals this path can
// meet are the command's own — `no_toolpaths` for a document with no toolpath, `post_unreadable`
// and `post_invalid` for a file that is not a usable dialect, `toolpath_generate_failed`,
// `program_emit_failed`, `program_write_failed`, and the tool-library and poisoned-state codes. It
// is not the whole catalogue: `post_not_selected` is not reachable from here, because the open
// dialog below answers a path or a cancel and never "none selected".
type ProgramFile = {
  schema: string;
  path: string;
  lines: number;
  blocks: number;
};

// `SettingsDto` as `get_settings` / `update_settings` exchange it (`src-tauri/src/lib.rs:SettingsDto`),
// camelCase by its `serde(rename_all = "camelCase")`. The post path is absent until a post is
// chosen, and the page sends it back with the `theme` it read so the stored settings stay whole.
type AppSettings = { theme: string; postProcessorPath?: string | null };

async function handleExportGcode() {
  try {
    // 129 T6 + post preference: the open dialog starts where the operator last chose, so the post
    // path the settings remembered is the dialog's `defaultPath`. No stored path means no
    // `defaultPath` at all: the dialog keeps its own last directory.
    const settings = await invoke<AppSettings>('get_settings');
    const lastPost = settings.postProcessorPath ?? null;
    const post = await open({
      multiple: false,
      filters: [{ name: 'Post-processor', extensions: ['pp'] }],
      ...(lastPost ? { defaultPath: lastPost } : {})
    });
    if (typeof post !== 'string') return;
    const target = await save({
      filters: [{ name: 'G-code program', extensions: ['gcode', 'nc'] }]
    });
    if (!target) return;
    // The post was chosen and is not the failure, so it is remembered before the write: an export
    // that the command then refuses still leaves the next dialog on the post the operator picked.
    // Remembering it is a convenience for that next dialog, never a precondition for this export, so
    // its failure is contained here on purpose: a settings file that cannot be written (read-only
    // app data, a failing `update_settings`) loses the preference and not the program. It stays out
    // of the handler's `error` status for the same reason — the write below is what the operator
    // asked for, and the preference was not part of that request.
    try {
      await invoke<AppSettings>('update_settings', {
        settings: { ...settings, postProcessorPath: post }
      });
    } catch {
      // Swallowed on purpose, not by accident: surfacing it would turn an unsaved setting into a
      // failed export, and re-throwing would abort a write that is still valid.
    }
    const written = await invoke<ProgramFile>('cam_program_write', {
      request: { postPath: post, outPath: target }
    });
    setStatus(
      `Program written: ${written.path} · ${written.lines} lines · ${written.blocks} blocks`,
      'ok'
    );
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
  }
}

function handleSettings() {
  openSettings();
}

function handleToolLibrary() {
  openToolLibrary();
}

// 131 T1 (S12): `Back` closes the project where it is. The ribbon keeps its command, and the
// workbench falls back to its empty state without navigating anywhere.
function handleBack() {
  clearProject();
  setStatus('No project open', 'info');
}
</script>

<!--
  Page controller: every Tauri handler, the mount-time bridge calls and the document status
  wiring stay here. `WorkbenchTemplate` (atomic tier: Template) only supplies the frame, the
  backdrop and the region slots.
-->
<div data-ribbon={collapsed ? 'collapsed' : 'expanded'} style="display: contents">
  <WorkbenchTemplate ariaLabel="Camcraft Floating Studio">
    {#snippet viewport()}
      {#if !workbenchState.document || workbenchState.document.layerCount === 0}
        <BoardEmptyState
          recents={workbenchState.recents}
          onopenboardfolder={handleOpenBoardSources}
          onopenproject={handleOpen}
          onopenrecent={handleOpenRecent}
        />
      {:else}
        <BoardCanvas />
      {/if}
    {/snippet}
    {#snippet topBar()}
      <RibbonToolbar
        projectName={workbenchState.document?.path?.split('/').pop() ?? projectName}
        {collapsed}
        ontogglecollapse={() => (collapsed = !collapsed)}
        onNew={handleNew}
        onOpen={handleOpen}
        onSave={handleSave}
        onSaveAs={handleSaveAs}
        onImport={handleOpenBoardSources}
        onExportGcode={handleExportGcode}
        onSettings={handleSettings}
        onToolLibrary={handleToolLibrary}
        onBack={handleBack}
      />
    {/snippet}
    {#snippet viewportHud()}
      <ViewportHud />
    {/snippet}
    {#snippet browser()}
      <CamObjectBrowser />
    {/snippet}
    {#snippet inspector()}
      <OperationInspector />
    {/snippet}
    {#snippet statusBar()}
      <StatusBar />
    {/snippet}
  </WorkbenchTemplate>
</div>
