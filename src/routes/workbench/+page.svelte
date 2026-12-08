<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import {
  BoardCanvas,
  CamObjectBrowser,
  OperationInspector,
  RibbonToolbar,
  StatusBar,
  ViewportHud
} from '$lib/components/organisms';
import { WorkbenchTemplate } from '$lib/components/templates';
import {
  openSettings,
  refreshCamContext,
  refreshDocumentStatus,
  refreshRecents,
  setDocument,
  setStatus,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';

// Workbench page (101 T2, S2): the body of the old `WorkbenchShell` component, now the route screen
// the `atomic-design` skill asks for ("Route screen wiring data/actions → Page in `src/routes/`").
// Every Tauri handler, the mount-time bridge calls and the document status/recents wiring live here;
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
  void refreshRecents();
  void refreshCamContext();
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
    void refreshRecents();
    void refreshCamContext();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

async function handleOpenBoardSources() {
  try {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected !== 'string') return;
    const result = await invoke<BoardSourcesResult>('open_board_sources', {
      path: selected
    });
    setDocument(result.document);
    setStatus(boardSourcesSummary(result), 'ok');
    void refreshRecents();
    void refreshCamContext();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

async function handleOpenRecent(path: string) {
  try {
    const status = await invoke<typeof workbenchState.document>(
      'open_document',
      { path }
    );
    setDocument(status);
    setStatus('Document opened', 'ok');
    void refreshRecents();
    void refreshCamContext();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

async function handleSave() {
  try {
    const path = workbenchState.document?.path ?? null;
    const status = await invoke<typeof workbenchState.document>(
      'save_document',
      { path }
    );
    setDocument(status);
    setStatus('Document saved', 'ok');
    void refreshRecents();
    void refreshCamContext();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

async function handleSaveAs() {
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
    void refreshRecents();
    void refreshCamContext();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

async function handleNew() {
  try {
    // A new document declares no stock: the backend creates it from the domain's default board, and
    // the stock a real job uses arrives with the document that is imported or opened.
    const status = await invoke<typeof workbenchState.document>('new_document');
    setDocument(status);
    setStatus('New document', 'ok');
    void refreshRecents();
    void refreshCamContext();
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

function handleSettings() {
  openSettings();
}

async function handleBack() {
  await goto('/');
}
</script>

<!--
  Page controller: every Tauri handler, the mount-time bridge calls and the document status/recents
  wiring stay here. `WorkbenchTemplate` (atomic tier: Template) only supplies the frame, the
  backdrop and the region slots.
-->
<div data-ribbon={collapsed ? 'collapsed' : 'expanded'} style="display: contents">
  <WorkbenchTemplate ariaLabel="Camcraft Floating Studio">
    {#snippet viewport()}
      <BoardCanvas />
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
        onSettings={handleSettings}
        onBack={handleBack}
      />
    {/snippet}
    {#snippet viewportHud()}
      <ViewportHud />
    {/snippet}
    {#snippet browser()}
      <CamObjectBrowser onOpenRecent={handleOpenRecent} />
    {/snippet}
    {#snippet inspector()}
      <OperationInspector />
    {/snippet}
    {#snippet statusBar()}
      <StatusBar />
    {/snippet}
  </WorkbenchTemplate>
</div>
