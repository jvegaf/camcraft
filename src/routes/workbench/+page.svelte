<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import { onMount } from 'svelte';
import {
  BoardCanvas,
  BoardEmptyState,
  CamObjectBrowser,
  EntityDiagnostics,
  OperationInspector,
  RibbonToolbar,
  StatusBar,
  ViewportHud
} from '$lib/components/organisms';
import { captureViewPng } from '$lib/components/organisms/boardViewCommands';
import ConsoleDialog from '$lib/components/organisms/ConsoleDialog.svelte';
import LayersDialog from '$lib/components/organisms/LayersDialog.svelte';
import OriginDialog from '$lib/components/organisms/OriginDialog.svelte';
import TwoSidedDialog from '$lib/components/organisms/TwoSidedDialog.svelte';
import { WorkbenchTemplate } from '$lib/components/templates';
import {
  AUTOSAVE_INTERVAL_MS,
  bumpBoardRevision,
  clearProject,
  type GcodeFileSummary,
  normalizeCommandRefusal,
  openConsole,
  openLayers,
  openOrigin,
  openProgram,
  openSettings,
  openToolLibrary,
  openTwoSided,
  refreshCamContext,
  refreshDocumentStatus,
  refreshOperations,
  refreshPlan,
  refreshRecents,
  runAutosave,
  setDocument,
  setGcodeFile,
  setStatus,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';
import { workbenchView } from '$lib/components/workbench/workbenchView.svelte';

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

// 145 T5 (S14): the discard barrier lives at the command boundary, not in a dialog. Every
// document-replacing command is asked first with `confirmed: false`; only that command's structured
// refusal (`document_unsaved`) leads to the operator question, and only an explicit yes re-invokes
// the command with `confirmed: true`. A decline, a cancelled question or any other refusal leaves
// the open document exactly as it was.
async function askToDiscardUnsaved(): Promise<boolean> {
  return ask(
    'The open document has unsaved changes. Discard them and continue?',
    {
      title: 'Unsaved changes',
      kind: 'warning'
    }
  );
}

// The confirmed board-sources path does not discard: the import merges into the open document and
// the unsaved changes stay (review R3-003) — the question names that, not a discard.
async function askBeforeImportAddsToDocument(): Promise<boolean> {
  return ask(
    'The import adds to the open document. Your unsaved changes stay. Continue?',
    {
      title: 'Unsaved changes',
      kind: 'warning'
    }
  );
}

function isUnsavedDiscardRefusal(error: unknown): boolean {
  return normalizeCommandRefusal(error).code === 'document_unsaved';
}

// 145 T7 (S19): while the import command is pending, the page polls `import_progress` and shows
// the stage through the status message the bar already renders; no event channel, no listener,
// no new dependency — one read command, a few times a second. The stage names are the ones the
// backend's `ImportStage` publishes (`src-tauri/src/lib.rs`); a stage this build does not know is
// left off the bar instead of being guessed.
type ImportProgress = {
  schema: string;
  active: boolean;
  stage: string | null;
};

const IMPORT_PROGRESS_POLL_MS = 150;

const IMPORT_STAGE_COPY: Record<string, string> = {
  reading: 'Importing board sources… reading the folder',
  applying: 'Importing board sources… applying to the document'
};

/** Shows and ends the polled import progress around one import command. */
class ImportProgressTracker {
  // Bumped on every end, so a poll that was in flight when the import settled can never write
  // the stage over the summary, the error or the cancelled message: the settled guard is the
  // first thing a poll checks after its read comes back.
  private generation = 0;
  private timer: ReturnType<typeof setInterval> | null = null;

  start(): void {
    const token = ++this.generation;
    setStatus('Importing board sources…', 'info');
    this.timer = setInterval(
      () => void this.poll(token),
      IMPORT_PROGRESS_POLL_MS
    );
  }

  /** Ends the polling and cancels every poll still in flight. */
  stop(): void {
    this.generation += 1;
    if (this.timer) {
      clearInterval(this.timer);
      this.timer = null;
    }
  }

  private async poll(token: number): Promise<void> {
    try {
      const progress = await invoke<ImportProgress>('import_progress');
      // Settled guard: the import finished or a later import started while this read was on the
      // wire — its answer belongs to a progress nobody is showing anymore.
      if (token !== this.generation || !progress.active) return;
      const message = progress.stage ? IMPORT_STAGE_COPY[progress.stage] : null;
      if (message) setStatus(message, 'info');
    } catch {
      // A failed poll is silence, not an error on the bar: the import's own answer carries the
      // outcome, and the stage read failing must not turn an import into a fake failure.
    }
  }
}

const importProgress = new ImportProgressTracker();

function reportRefusal(error: unknown): void {
  const refusal = normalizeCommandRefusal(error);
  setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
}

/** Install the document a confirmed open answered with. */
function installOpenedDocument(status: typeof workbenchState.document): void {
  setDocument(status);
  setStatus('Document opened', 'ok');
  void refreshCamContext();
  void refreshOperations();
}

/** Install the board sources a confirmed import answered with. */
function installBoardSources(result: BoardSourcesResult): void {
  setDocument(result.document);
  // 131 T3 (S9): the import replaces the geometry the viewport shows, so the board view gets an
  // explicit signal even when path and layer count look unchanged.
  bumpBoardRevision();
  setStatus(boardSourcesSummary(result), 'ok');
  void refreshCamContext();
  void refreshOperations();
}

/** Open one `.cmc` path through the discard barrier. */
async function openDocumentAt(path: string): Promise<void> {
  try {
    const status = await invoke<typeof workbenchState.document>(
      'open_document',
      {
        path,
        confirmed: false
      }
    );
    installOpenedDocument(status);
  } catch (e) {
    if (!isUnsavedDiscardRefusal(e)) {
      reportRefusal(e);
      return;
    }
    let confirmed = false;
    try {
      confirmed = await askToDiscardUnsaved();
    } catch (dialogError) {
      reportRefusal(dialogError);
      return;
    }
    if (!confirmed) {
      setStatus(
        'Open cancelled: the document keeps its unsaved changes.',
        'info'
      );
      return;
    }
    try {
      const status = await invoke<typeof workbenchState.document>(
        'open_document',
        {
          path,
          confirmed: true
        }
      );
      installOpenedDocument(status);
    } catch (confirmedError) {
      reportRefusal(confirmedError);
    }
  }
}

/** Import one fabrication folder or artefact through the discard barrier. */
async function importBoardSourcesAt(path: string): Promise<void> {
  importProgress.start();
  try {
    const result = await invoke<BoardSourcesResult>('open_board_sources', {
      path,
      confirmed: false
    });
    installBoardSources(result);
    // Stopped after the install: a poll in flight is cancelled before its next write, and the
    // summary is the last thing this block writes on the bar.
    importProgress.stop();
  } catch (e) {
    if (!isUnsavedDiscardRefusal(e)) {
      reportRefusal(e);
      importProgress.stop();
      return;
    }
    let confirmed = false;
    try {
      confirmed = await askBeforeImportAddsToDocument();
    } catch (dialogError) {
      reportRefusal(dialogError);
      importProgress.stop();
      return;
    }
    if (!confirmed) {
      setStatus(
        'Import cancelled: the document keeps its unsaved changes.',
        'info'
      );
      importProgress.stop();
      return;
    }
    try {
      const result = await invoke<BoardSourcesResult>('open_board_sources', {
        path,
        confirmed: true
      });
      installBoardSources(result);
      importProgress.stop();
    } catch (confirmedError) {
      reportRefusal(confirmedError);
      importProgress.stop();
    }
  }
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
  // 145 T5 (S14): the autosave tick is the page's only timer. Whether a tick writes is the
  // `autosave_document` command's decision (autosave on, unsaved changes, a file to write into);
  // the page only offers ticks, and it stops offering the moment it unmounts, so nothing outlives
  // the screen.
  const autosaveTimer = setInterval(
    () => void runAutosave(),
    AUTOSAVE_INTERVAL_MS
  );
  return () => {
    clearInterval(autosaveTimer);
    // 145 T7 (S19): an import in flight at unmount stops being polled with the screen.
    importProgress.stop();
  };
});

async function handleOpen() {
  try {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Camcraft document', extensions: ['cmc'] }]
    });
    if (!selected || Array.isArray(selected)) return;
    await openDocumentAt(selected);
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
    await importBoardSourcesAt(selected);
  } catch (e) {
    setStatus(`Error: ${String(e)}`, 'error');
  }
}

// 131 T1 (S8): the empty state's recents reopen a saved `.cmc` through the same command and the
// same discard barrier `Open project` uses.
async function handleOpenRecent(path: string) {
  await openDocumentAt(path);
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
    // 152 T3 (S3): the post is a preference, not a per-export question. `get_settings` already
    // carries the post the operator chose last time — the picker below, or an explicit change in
    // the program window's selector through `select_post` — so it is reused directly and the post
    // dialog opens only when nothing is stored yet. An explicit selection therefore wins over
    // asking again.
    const settings = await invoke<AppSettings>('get_settings');
    const stored = settings.postProcessorPath ?? null;
    let post = stored;
    if (!post) {
      const picked = await pickPost();
      if (!picked) return;
      post = picked;
    }
    const target = await save({
      filters: [{ name: 'G-code program', extensions: ['gcode', 'nc'] }]
    });
    if (!target) return;
    // Only a post chosen in this export is remembered: with one already stored there is nothing
    // new to write, and re-writing it would let the picker's answer overwrite an explicit choice.
    // The post was chosen and is not the failure, so it is remembered before the write: an export
    // that the command then refuses still leaves the next export on the post the operator picked.
    if (!stored) await rememberPost(settings, post);
    try {
      reportProgramWritten(
        await invoke<ProgramFile>('cam_program_write', {
          request: { postPath: post, outPath: target }
        })
      );
    } catch (e) {
      // R3-001: only a refusal the post itself caused (stale path, missing file, wrong dialect)
      // is a dead end worth recovering from. The refusal stays on the bar, the picker offers a
      // replacement, and the write is retried once with it. Cancelling leaves the refusal in
      // place; a second failure propagates to the outer handler, so the recovery never loops.
      // Anything else (an unwritable destination, a failed emit) is not the post's fault: it goes
      // to the outer handler exactly as before, with no picker, no stored change and no retry.
      const refusal = normalizeCommandRefusal(e);
      if (!stored || !POST_REFUSAL_CODES.includes(refusal.code)) throw e;
      setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
      const replacement = await pickPost();
      if (!replacement) return;
      // The stored post is exactly what was just rejected, so the replacement does replace it.
      await rememberPost(settings, replacement);
      reportProgramWritten(
        await invoke<ProgramFile>('cam_program_write', {
          request: { postPath: replacement, outPath: target }
        })
      );
    }
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
  }
}

// The refusals `cam_program_write` answers with when the post is what it could not use
// (`src-tauri/src/program.rs`): the file could not be read, or it is not a usable dialect. Only
// these say the stored post was rejected; every other code is about the document or the write.
const POST_REFUSAL_CODES = ['post_unreadable', 'post_invalid'];

// The `.pp` dialog both the first export and the R3-001 recovery use: one filter, one file.
async function pickPost(): Promise<string | null> {
  const picked = await open({
    multiple: false,
    filters: [{ name: 'Post-processor', extensions: ['pp'] }]
  });
  return typeof picked === 'string' ? picked : null;
}

// A post chosen in this export becomes the next export's preference. Its failure is contained on
// purpose: a settings file that cannot be written (read-only app data, a failing `update_settings`)
// loses the preference and not the program, so it stays out of the handler's `error` status.
async function rememberPost(
  settings: AppSettings,
  post: string
): Promise<void> {
  try {
    await invoke<AppSettings>('update_settings', {
      settings: { ...settings, postProcessorPath: post }
    });
  } catch {
    // Swallowed on purpose, not by accident: surfacing it would turn an unsaved setting into a
    // failed export, and re-throwing would abort a write that is still valid.
  }
}

function reportProgramWritten(written: ProgramFile): void {
  setStatus(
    `Program written: ${written.path} · ${written.lines} lines · ${written.blocks} blocks`,
    'ok'
  );
}

// 148 T1 (S1 · G-EXP-02): the document export. One save dialog — defaulting to the name the
// criterion names — and one command: the same producer `cam-cli export --format dxf` calls, so the
// bytes the window writes are the CLI's by construction. The page repeats the code and the message
// the command answered with (`dxf refused: <reason>`), never its own re-wording, and a cancelled
// dialog invokes nothing and changes nothing.
type ExportFile = {
  schema: string;
  path: string;
  bytes: number;
};

async function handleExportDocument() {
  try {
    const target = await save({
      defaultPath: 'out.dxf',
      filters: [{ name: 'DXF drawing', extensions: ['dxf'] }]
    });
    if (!target) return;
    const written = await invoke<ExportFile>('document_export_write', {
      request: { outPath: target }
    });
    setStatus(
      `Document exported: ${written.path} · ${written.bytes} bytes`,
      'ok'
    );
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
  }
}

// 148 T2 (S3 · G-EXP-04): the print. One save dialog and one command: the export crate's own PDF
// producer, one page per toolpath, each page carrying the toolpath's geometry and its bounds. The
// page repeats the code and the message the command answered with (`pdf_refused: <reason>`),
// never its own re-wording, and a cancelled dialog invokes nothing and changes nothing.
type PdfFile = {
  schema: string;
  path: string;
  bytes: number;
};

async function handlePrintPdf() {
  try {
    const target = await save({
      filters: [{ name: 'PDF document', extensions: ['pdf'] }]
    });
    if (!target) return;
    const written = await invoke<PdfFile>('pdf_print_write', {
      request: { outPath: target }
    });
    setStatus(`Printed: ${written.path} · ${written.bytes} bytes`, 'ok');
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
  }
}

// 148 T3 (S5 · G-EXP-06): run a .cam script on the open document through the same engine the CLI
// uses. The report is the engine's own stdout and a failure carries the engine's own `line L:C`
// diagnostic — the same text `cam-cli script` produces for the same file and document.
type ScriptRunResult = {
  schema: string;
  report: string;
  notices: string;
};

async function handleRunScript() {
  try {
    const target = await open({
      multiple: false,
      directory: false,
      filters: [{ name: 'CAM script', extensions: ['cam'] }]
    });
    if (!target) return;
    const scriptPath = Array.isArray(target) ? target[0] : target;
    const result = await invoke<ScriptRunResult>('script_run', {
      request: { scriptPath }
    });
    await refreshDocumentStatus();
    await refreshCamContext();
    await refreshOperations();
    bumpBoardRevision();
    // Show the report text exactly as the engine wrote it (S5).
    setStatus(result.report, 'ok');
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    // Show the same `line L:C` diagnostic string the CLI prints to stderr (S5).
    setStatus(`error: ${refusal.message}`, 'error');
  }
}

// 148 T1 (S2 · G-EXP-03): the view capture. The payload is the canvas's own `toDataURL` base64 —
// no re-render, no decode in the window — sent as the string it is and decoded once by the host
// command (DEBT-009), captured only after the save dialog returns, so the framing inside the file
// is the framing on screen at the moment of saving. A capture with no view behind it is a refusal
// on the status line, not a file of nothing.
type ViewImageFile = {
  schema: string;
  path: string;
  bytes: number;
};

async function handleSaveView() {
  try {
    const target = await save({
      filters: [{ name: 'PNG image', extensions: ['png'] }]
    });
    if (!target) return;
    const pngBase64 = captureViewPng();
    if (!pngBase64) {
      setStatus('Error: no board is open to save the view of', 'error');
      return;
    }
    const written = await invoke<ViewImageFile>('view_image_write', {
      request: { outPath: target, pngBase64 }
    });
    setStatus(`View saved: ${written.path} · ${written.bytes} bytes`, 'ok');
  } catch (e) {
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
  }
}

// 148 T7 (S13 · G-UI-01): open an existing G-code program. The backend reads it through the
// reader and answers the summary of the move stream it rebuilt; the open document is not
// touched, so the summary is shown in the code editor window, not in the board.
async function handleOpenGcode() {
  try {
    const target = await open({
      multiple: false,
      directory: false,
      filters: [{ name: 'G-code program', extensions: ['gcode', 'nc', 'tap'] }]
    });
    if (!target) return;
    const path = Array.isArray(target) ? target[0] : target;
    const summary = await invoke<GcodeFileSummary>('open_gcode', {
      request: { path }
    });
    setGcodeFile(summary);
    openProgram();
    setStatus(
      `G-code opened: ${summary.path} · ${summary.moves} moves · ${summary.seconds.toFixed(1)} s`,
      'ok'
    );
  } catch (e) {
    // The reader's own refusal: it names the line it stopped at, and no partial program is shown.
    const refusal = normalizeCommandRefusal(e);
    setStatus(`Error: ${refusal.code}: ${refusal.message}`, 'error');
  }
}

// 154 T4 (S2, gap B1): generate the plan and let the store publish it to the 2D canvas; the
// command's own refusal (e.g. `no_toolpaths`) is formatted and shown by `refreshPlan`.
function handleGeneratePlan() {
  void refreshPlan();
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
        onLayers={openLayers}
        onOrigin={openOrigin}
        onTwoSided={openTwoSided}
        onGeneratePlan={handleGeneratePlan}
        onExportGcode={handleExportGcode}
        onOpenGcode={handleOpenGcode}
        onExportDocument={handleExportDocument}
        onPrintPdf={handlePrintPdf}
        onRunScript={handleRunScript}
        onConsole={openConsole}
        onSaveView={handleSaveView}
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
      <!-- 147 T2 (S5): the selected entity's diagnostics take the inspector slot — the selection
           context the shell already shows there — and the operation inspector is back the moment
           the canvas click that names no entity clears the selection. -->
      {#if workbenchView.entitySelection}
        <EntityDiagnostics />
      {:else}
        <OperationInspector />
      {/if}
    {/snippet}
    {#snippet statusBar()}
      <StatusBar />
    {/snippet}
  </WorkbenchTemplate>
  <!-- 154 T3 (S4, gap B3): the two configuration dialogs mounted here, like the other windows in
       the layout; their open flags and commands live in the shared workbench store. 154 T6 (S6, gap
       B5) mounts the 2-Sided dialog on open so its form starts from the FlatCAM defaults. -->
  <LayersDialog />
  <OriginDialog />
  <!-- 154 T7 (S7, gap B6): the command console, mounted once so its session log survives
       closing and reopening the window. -->
  <ConsoleDialog />
  {#if workbenchState.twoSidedOpen}
    <TwoSidedDialog />
  {/if}
</div>
