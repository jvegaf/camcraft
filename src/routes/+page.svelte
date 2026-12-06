<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { css } from 'styled-system/css';
import { goto } from '$app/navigation';
import {
  RibbonToolbar,
  StartScreen,
  StatusBar
} from '$lib/components/organisms';
import {
  openSettings,
  setStatus,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';

type RecentProject = {
  name: string;
  path: string;
  lastOpened: string;
};

// `open_board_sources` replaces the document and reports the folder import's own counts, so the
// operator sees how many layers entered and what was left out.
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

let error = $state('');
let recents = $state<RecentProject[]>([]);
let collapsed = $state(false);

function formatError(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e && typeof e === 'object' && 'message' in e) {
    const err = e as { code?: string; message: string };
    return err.code ? `${err.code}: ${err.message}` : err.message;
  }
  return String(e);
}

async function refreshRecents() {
  try {
    recents = await invoke<RecentProject[]>('list_recents');
  } catch {
    // non-fatal
  }
}

async function createDocument() {
  error = '';
  try {
    // A new document declares no stock: the backend creates it from the domain's default board, and
    // the stock a real job uses arrives with the document that is imported or opened.
    await invoke('new_document');
    await goto('/workspace');
  } catch (e) {
    error = formatError(e);
  }
}

async function openDocument() {
  error = '';
  try {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Camcraft document', extensions: ['cmc', 'json'] }]
    });
    if (typeof selected !== 'string') return;
    await invoke('open_document', { path: selected });
    await goto('/workspace');
  } catch (e) {
    error = formatError(e);
  }
}

async function openBoardSources() {
  error = '';
  try {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected !== 'string') return;
    const result = await invoke<BoardSourcesResult>('open_board_sources', {
      path: selected
    });
    setStatus(boardSourcesSummary(result), 'ok');
    await goto('/workspace');
  } catch (e) {
    error = formatError(e);
  }
}

async function openRecent(path: string) {
  error = '';
  try {
    await invoke('open_document', { path });
    await goto('/workspace');
  } catch (e) {
    error = formatError(e);
  }
}

void refreshRecents();
workbenchState.statusMessage = 'Ready';
workbenchState.statusKind = 'ok';

const shell = css({
  w: '100%',
  h: '100vh',
  position: 'relative',
  overflow: 'hidden',
  bg: 'canvas',
  color: 'text',
  fontSize: '13px',
  lineHeight: '1.4',
  fontFamily: 'sans'
});
const content = css({
  position: 'absolute',
  top: 'var(--ribbon-h)',
  left: '0',
  right: '0',
  bottom: '34px',
  overflow: 'auto'
});
</script>

<div class={shell} data-ribbon={collapsed ? 'collapsed' : 'expanded'}>
  <RibbonToolbar
    projectName="Camcraft"
    {collapsed}
    onNew={createDocument}
    onOpen={openDocument}
    onSettings={openSettings}
  />
  <div class={content}>
    <StartScreen
      {recents}
      {error}
      onCreate={createDocument}
      onOpen={openDocument}
      onOpenBoardSources={openBoardSources}
      onOpenRecent={openRecent}
      onSettings={openSettings}
    />
  </div>
  <StatusBar />
</div>
