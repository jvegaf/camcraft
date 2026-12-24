<script lang="ts">
import { css } from 'styled-system/css';
import { saveThemePreference, toggleTheme } from '$lib/ds/theme';
import { Button, Icon, IconButton } from '../atoms';
import RibbonCommand from '../atoms/RibbonCommand.svelte';
import { CommandSearch, RibbonGroup, RibbonTabs } from '../molecules';
import {
  openAbout,
  openBugReport,
  openCalculators,
  openProgram,
  openSimulation,
  setStatus,
  workbenchState
} from '../workbench/workbench.svelte';
import {
  deleteSelectedEntity,
  setAllLayersVisible,
  toggleBrowserPanel,
  toggleFullscreen,
  toggleHud,
  toggleInspectorPanel,
  toggleMeasure,
  workbenchView
} from '../workbench/workbenchView.svelte';
import {
  fitBoardView,
  jumpBoardView,
  zoomBoardView
} from './boardViewCommands';

// Organism (124 T3 + T4 + T5, S1 + S2 + S3 + S5 + S6 + S7): the ribbon toolbar of
// `design/ribbon-toolbar/02-tabbed-ribbon.html` — a 32px tab strip over the command band,
// collapsing to the 34px mini row. It replaces `TopBar` and keeps its prop names so the routes only
// change the import and the tag. 124 T5 folds the old viewport `ToolRail` into the `Board` group:
// `Open board sources` carries the page's folder-dialog handler, and `Layers` / `Origin` open the
// two configuration dialogs when a document is open. `Generate plan` already lives in `Job`; 154 T4
// (S2, gap B1) enables it when the document holds a toolpath and wires it to `onGeneratePlan`, and
// 154 T3 (S4, gap B3) wires Layers and Origin to `onLayers` / `onOrigin`, and 154 T6 (S6, gap B5)
// adds 2-Sided beside Origin as `onTwoSided`. 129 T6 puts `Export G-code` beside it, carrying the page's handler for
// `cam_program_write` and its own save-to-file glyph.
//
// It owns no document state: the file actions are the page's handlers, the active tab is local UI
// state and `collapsed` is a prop because the page root carries the geometry attribute. The theme
// action applies *and stores* the theme through the shared mechanism in `src/lib/ds/theme.ts` — the
// `update_settings` path `SettingsDialog` writes with — so the two surfaces cannot disagree.
//
// The tab strip is data, not a fixed set of buttons: only `Home` has commands behind it. `Board` and
// `View` are structure in the artboard, and rendering an empty tab would be the affordance lie S7
// forbids, so they enter when their commands do.
interface Props {
  projectName?: string;
  onNew?: () => void;
  onOpen?: () => void;
  onSave?: () => void;
  onSaveAs?: () => void;
  onImport?: () => void;
  /** 154 T3 (S4, gap B3): open the Layers dialog for the open document. */
  onLayers?: () => void;
  /** 154 T3 (S4, gap B3): open the Origin dialog for the open document. */
  onOrigin?: () => void;
  /** 154 T6 (S6, gap B5): open the 2-Sided alignment-frame / X-reflection dialog. */
  onTwoSided?: () => void;
  /** 154 T4 (S2, gap B1): generate the machining plan through `refreshPlan`. */
  onGeneratePlan?: () => void;
  onExportGcode?: () => void;
  /** 148 T7 (S13 · G-UI-01): open an existing G-code program and show its summary. */
  onOpenGcode?: () => void;
  /** 148 T1 (S1): the document export, a File action like Save as. */
  onExportDocument?: () => void;
  /** 148 T2 (S3 · G-EXP-04): the PDF print, a File action like the document export. */
  onPrintPdf?: () => void;
  /** 148 T3 (S5): run a .cam script over the open document through the CLI's engine. */
  onRunScript?: () => void;
  /** 154 T7 (S7, gap B6): open the command console for the open document. */
  onConsole?: () => void;
  /** 148 T1 (S2): the view capture, a command on the mounted canvas like the zoom commands. */
  onSaveView?: () => void;
  onSettings?: () => void;
  onToolLibrary?: () => void;
  onBack?: () => void;
  collapsed?: boolean;
  ontogglecollapse?: () => void;
}

let {
  projectName = 'controller-board.cam',
  onNew,
  onOpen,
  onSave,
  onSaveAs,
  onImport,
  onLayers,
  onOrigin,
  onTwoSided,
  onGeneratePlan,
  onExportGcode,
  onOpenGcode,
  onExportDocument,
  onPrintPdf,
  onRunScript,
  onConsole,
  onSaveView,
  onSettings,
  onToolLibrary,
  onBack,
  collapsed = false,
  ontogglecollapse
}: Props = $props();

// 145 T1 (S1 + S2 + S3): the `View` tab enters with the three view commands `Zoom fit`, `Zoom in`,
// `Zoom out` and the `Jump to location` field. The view transform itself belongs to `BoardCanvas`,
// so the commands go through `boardViewCommands` and this file only decides the band and reports
// the refusal of a command that has no board to act on.
//
// The tab strip is data, not a fixed set of buttons: `Home` and `View` have commands behind them.
// `Board` is still structure in the artboard, and rendering an empty tab would be the affordance lie
// S7 forbids, so it enters when its commands do.
const tabs = [
  { id: 'home', label: 'Home' },
  { id: 'view', label: 'View' }
];
let active = $state('home');

// A tab press is a real selection of the local active tab, idempotent while the tab has a band.
function selectTab(id: string) {
  active = id;
}

// The view commands act on the mounted canvas: with no board open there is nothing to fit or zoom,
// and a disabled command says why instead of moving a view that is not there. The published zoom is
// the canvas's own claim that it is drawing a board (`ViewportHud` reads the same value).
const NO_BOARD_REASON = '— no board is open.';
let hasBoardView = $derived(workbenchState.viewportZoom !== null);
let jumpText = $state('');

// 145 T2 (S4): the bulk visibility commands act on the document's own layers, so they need a
// document with layers rather than a mounted view. 145 T2 (S5, S6, S7): the chrome toggles are
// about the window, so they are always available — hiding the HUD or leaving fullscreen needs no
// board.
let hasLayers = $derived((workbenchState.document?.layerCount ?? 0) > 0);

// 154 T4 (S2, gap B1): planning needs at least one toolpath in the open document; without one the
// command stays disabled with its reason instead of reaching a backend refusal from a dead click.
const NO_TOOLPATH_REASON = '— no toolpath to plan yet';
let hasToolpaths = $derived((workbenchState.document?.toolpathCount ?? 0) > 0);

// 154 T3 (S4, gap B3): Layers and Origin configure the open document's layers and setup origin, so
// the only thing that disables them is having no document to configure.
const NO_DOCUMENT_REASON = '— no document is open to configure.';
let hasDocument = $derived(workbenchState.document !== null);

// 145 T8 (S20): the entity delete has a visible affordance beside its keyboard path, and it is
// dead until a canvas click has named one entity — with nothing selected the key does nothing and
// so does the command.
let hasEntitySelection = $derived(workbenchView.entitySelection !== null);

function handleJump() {
  jumpBoardView(jumpText);
}

function handleJumpKeydown(event: KeyboardEvent) {
  if (event.key !== 'Enter') return;
  event.preventDefault();
  handleJump();
}

const ribbon = css({
  position: 'absolute',
  top: '0',
  left: '0',
  right: '0',
  h: 'var(--ribbon-h)',
  display: 'flex',
  flexDirection: 'column',
  background: 'panel',
  backdropFilter: 'blur(8px)',
  borderBottom: '1px solid',
  borderColor: 'hairline',
  zIndex: '30'
});
const tabstrip = css({
  h: '32px',
  flex: 'none',
  display: 'flex',
  alignItems: 'center',
  gap: '8px',
  px: '12px',
  borderBottom: '1px solid',
  borderColor: 'hairline'
});
const collapsedRow = css({
  h: 'var(--ribbon-h)',
  display: 'flex',
  alignItems: 'center',
  gap: '8px',
  px: '12px'
});
const mark = css({
  w: '22px',
  h: '22px',
  borderRadius: 'panel',
  display: 'grid',
  placeItems: 'center',
  background: 'raised',
  border: '1px solid',
  borderColor: 'border',
  color: 'sel',
  textStyle: 'label',
  fontWeight: 'bold',
  flex: 'none',
  cursor: 'pointer'
});
const product = css({
  textStyle: 'title',
  color: 'textHi',
  letterSpacing: '-0.01em'
});
const sep = css({ w: '1px', h: '16px', bg: 'hairline', flex: 'none' });
const workspace = css({
  display: 'flex',
  alignItems: 'center',
  gap: '6px',
  px: '8px',
  py: '5px',
  borderRadius: 'panel',
  color: 'text',
  textStyle: 'small',
  border: '1px solid transparent',
  cursor: 'pointer',
  whiteSpace: 'nowrap',
  _hover: { bg: 'raised', borderColor: 'hairline' }
});
const muted = css({ color: 'textOff' });
const spacer = css({ flex: '1' });
const band = css({
  h: 'calc(var(--ribbon-h) - 32px)',
  display: 'flex',
  alignItems: 'stretch',
  px: '12px'
});
const bandRight = css({
  display: 'flex',
  alignItems: 'center',
  pl: '10px'
});
const miniRow = css({
  display: 'flex',
  alignItems: 'center',
  gap: '2px',
  ml: '6px'
});
const miniSep = css({ w: '1px', h: '14px', bg: 'hairline', flex: 'none' });
const collapseButton = css({
  w: '26px',
  h: '26px',
  display: 'grid',
  placeItems: 'center',
  borderRadius: 'panel',
  color: 'textDim',
  border: '1px solid transparent',
  cursor: 'pointer',
  _hover: { bg: 'raised', borderColor: 'hairline', color: 'textHi' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const collapseGlyph = css({ transform: 'rotate(-90deg)' });
const expandGlyph = css({ transform: 'rotate(90deg)' });
// 154 T6 (S6, gap B5): the 2-Sided reflection flips the arrow glyph horizontally, so it borrows
// an existing pictogram without adding a duplicate of Origin's icon.
const reflectedGlyph = css({ '& svg': { transform: 'scaleX(-1)' } });
const jumpForm = css({
  display: 'flex',
  alignItems: 'center',
  gap: '6px',
  px: '4px'
});
const jumpInput = css({
  w: '108px',
  h: '26px',
  px: '8px',
  borderRadius: 'panel',
  border: '1px solid',
  borderColor: 'border',
  bg: 'canvas',
  color: 'textHi',
  fontFamily: 'mono',
  fontSize: '12px',
  _placeholder: { color: 'textOff' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});

async function handleTheme() {
  // Apply first so the bar answers the click immediately, then store the preference: the dialog
  // reads it back through `get_settings`, so a theme that is not stored would be reverted there.
  const next = toggleTheme();
  try {
    await saveThemePreference(next);
  } catch (e) {
    setStatus(`Error: could not save the theme (${String(e)})`, 'error');
  }
}
</script>

<header class={ribbon}>
  {#snippet zoomCommands(size: 'big' | 'mini')}
    <RibbonCommand
      icon="zoom-fit"
      label="Zoom fit"
      {size}
      disabled={!hasBoardView}
      reason={hasBoardView ? undefined : NO_BOARD_REASON}
      onclick={() => fitBoardView()}
    />
    <RibbonCommand
      icon="zoom-in"
      label="Zoom in"
      {size}
      disabled={!hasBoardView}
      reason={hasBoardView ? undefined : NO_BOARD_REASON}
      onclick={() => zoomBoardView('in')}
    />
    <RibbonCommand
      icon="zoom-out"
      label="Zoom out"
      {size}
      disabled={!hasBoardView}
      reason={hasBoardView ? undefined : NO_BOARD_REASON}
      onclick={() => zoomBoardView('out')}
    />
  {/snippet}
  {#snippet layerCommands(size: 'big' | 'mini')}
    <RibbonCommand
      icon="layers-all"
      label="Show all layers"
      {size}
      disabled={!hasLayers}
      reason={hasLayers ? undefined : NO_BOARD_REASON}
      onclick={() => setAllLayersVisible(true)}
    />
    <RibbonCommand
      icon="layers-none"
      label="Hide all layers"
      {size}
      disabled={!hasLayers}
      reason={hasLayers ? undefined : NO_BOARD_REASON}
      onclick={() => setAllLayersVisible(false)}
    />
  {/snippet}
  {#snippet panelCommands(size: 'big' | 'mini')}
    <RibbonCommand
      icon="panel"
      label="Toggle browser"
      {size}
      onclick={toggleBrowserPanel}
    />
    <RibbonCommand
      icon="panel-right"
      label="Toggle inspector"
      {size}
      onclick={toggleInspectorPanel}
    />
  {/snippet}
  {#snippet codeCommands(size: 'big' | 'mini')}
    <!-- O20, S15 (G-JOB-17): `Toggle Code Editor` (Shift+E) shows the open document's G-code by
         reading it through the real `cam_program` command. It is a window toggle like the panel
         commands beside it, so it is always available: a document with no toolpath is a refusal
         the window states, not a command to disable. -->
    <RibbonCommand
      icon="code"
      label="Code editor"
      {size}
      onclick={openProgram}
    />
    <!-- 154 T7 (S7, gap B6): the command console next to the code editor, dead only when there is
         no document to run script lines over. -->
    {#if onConsole}
      <RibbonCommand
        icon="code"
        label="Console"
        {size}
        disabled={!hasDocument}
        reason={hasDocument ? undefined : NO_DOCUMENT_REASON}
        onclick={onConsole}
      />
    {/if}
  {/snippet}
  {#snippet simulationCommands(size: 'big' | 'mini')}
    <!-- S2 · G-DOC-11: the 3D preview of the simulated surface, a window toggle like the code
         editor beside it. No document is a refusal the window states, not a disabled command. -->
    <RibbonCommand
      icon="hud"
      label="3D Area"
      {size}
      onclick={openSimulation}
    />
  {/snippet}
  {#snippet displayCommands(size: 'big' | 'mini')}
    <RibbonCommand
      icon="hud"
      label="Toggle HUD"
      {size}
      onclick={toggleHud}
    />
    <RibbonCommand
      icon="fullscreen"
      label="Toggle fullscreen"
      {size}
      onclick={() => toggleFullscreen()}
    />
  {/snippet}
  <!-- 148 T1 (S2 · G-EXP-03): the view capture. It acts on the mounted canvas like the zoom
       commands, so it rides the View tab and is dead without a board, with the same reason. -->
  {#snippet captureCommands(size: 'big' | 'mini')}
    {#if onSaveView}
      <RibbonCommand
        icon="save"
        label="Save view"
        {size}
        disabled={!hasBoardView}
        reason={hasBoardView ? undefined : NO_BOARD_REASON}
        onclick={onSaveView}
      />
    {/if}
  {/snippet}
  {#snippet jumpField()}
    <div class={jumpForm}>
      <input
        class={jumpInput}
        type="text"
        aria-label="Jump to location (x, y)"
        placeholder="(30, 40)"
        bind:value={jumpText}
        onkeydown={handleJumpKeydown}
      />
      <Button size="sm" onclick={handleJump}>Jump to location</Button>
    </div>
  {/snippet}
  <!-- 145 T3 (S9): the `Measure` command, one press to enter or leave the two-click distance mode
       on the canvas. It acts on the mounted canvas like the zoom commands, so it is dead without a
       board. -->
  {#snippet measureCommands(size: 'big' | 'mini')}
    <RibbonCommand
      icon="measure"
      label="Measure"
      {size}
      disabled={!hasBoardView}
      reason={hasBoardView ? undefined : NO_BOARD_REASON}
      onclick={() => toggleMeasure()}
    />
  {/snippet}
  <!-- 145 T8 (S20): the entity delete's visible affordance. It is a labelled command like the
       ribbon's `Jump to location`, because the icon set has no delete glyph and `icons.ts` is not
       this unit's surface; the keyboard path (`Delete`/`Backspace`) is the other way in, and both
       run the one registered command through `deleteSelectedEntity`. -->
  {#snippet editCommands(size: 'big' | 'mini')}
    <Button size="sm" disabled={!hasEntitySelection} onclick={() => void deleteSelectedEntity()}>
      Delete selection
    </Button>
  {/snippet}
  {#snippet bandTail()}
    <div class={spacer}></div>
    <div class={bandRight}>
      {#if ontogglecollapse}
        <button
          type="button"
          class={collapseButton}
          aria-label="Collapse ribbon"
          aria-expanded={!collapsed}
          onclick={ontogglecollapse}
        >
          <Icon name="arrow-right" size="sm" class={collapseGlyph} />
        </button>
      {/if}
    </div>
  {/snippet}
  {#if collapsed}
    <div class={collapsedRow}>
      <button class={mark} aria-label="Home" onclick={onBack}>C</button>
      <div class={product}>Camcraft</div>
      <div class={sep} aria-hidden="true"></div>
      <button class={workspace} aria-label="Current project" onclick={onOpen}>
        <span>{projectName}{workbenchState.document?.dirty ? ' •' : ''}</span>
        <span class={muted}>▾</span>
      </button>
      <RibbonTabs {tabs} active={active} onselect={selectTab} />
      {#if active === 'view'}
        <div class={miniRow} role="group" aria-label="View commands, collapsed">
          {@render zoomCommands('mini')}
          <div class={miniSep} aria-hidden="true"></div>
          {@render jumpField()}
          <div class={miniSep} aria-hidden="true"></div>
          {@render measureCommands('mini')}
          <div class={miniSep} aria-hidden="true"></div>
          {@render editCommands('mini')}
          <div class={miniSep} aria-hidden="true"></div>
          {@render layerCommands('mini')}
          <div class={miniSep} aria-hidden="true"></div>
          {@render panelCommands('mini')}
          <div class={miniSep} aria-hidden="true"></div>
          {@render codeCommands('mini')}
          <div class={miniSep} aria-hidden="true"></div>
          {@render simulationCommands('mini')}
          <div class={miniSep} aria-hidden="true"></div>
          {@render displayCommands('mini')}
          <div class={miniSep} aria-hidden="true"></div>
          {@render captureCommands('mini')}
        </div>
      {:else}
        <div class={miniRow} role="group" aria-label="Home commands, collapsed">
          <RibbonCommand icon="plus" label="New" size="mini" onclick={onNew} />
          <RibbonCommand icon="folder" label="Open" size="mini" onclick={onOpen} />
          {#if onOpenGcode}
            <RibbonCommand
              icon="import"
              label="Open G-Code"
              size="mini"
              onclick={onOpenGcode}
            />
          {/if}
          <RibbonCommand icon="save" label="Save" size="mini" onclick={onSave} />
          {#if onSaveAs}
            <RibbonCommand
              icon="save-as"
              label="Save as"
              size="mini"
              onclick={onSaveAs}
            />
          {/if}
          {#if onExportDocument}
            <RibbonCommand
              icon="export-file"
              label="Export DXF"
              size="mini"
              onclick={onExportDocument}
            />
          {/if}
          {#if onPrintPdf}
            <!-- The set has no printer glyph (137 T4); the print writes a file like the export,
                 so it borrows the export glyph in the same solid language. -->
            <RibbonCommand
              icon="export-file"
              label="Print (PDF)"
              size="mini"
              onclick={onPrintPdf}
            />
          {/if}
          {#if onRunScript}
            <RibbonCommand
              icon="code"
              label="Run script"
              size="mini"
              onclick={onRunScript}
            />
          {/if}
          <div class={miniSep} aria-hidden="true"></div>
          {#if onImport}
            <RibbonCommand
              icon="import"
              label="Open board sources"
              size="mini"
              onclick={onImport}
            />
          {/if}
          <RibbonCommand
            icon="layers"
            label="Layers"
            size="mini"
            disabled={!hasDocument}
            reason={hasDocument ? undefined : NO_DOCUMENT_REASON}
            onclick={onLayers}
          />
          <RibbonCommand
            icon="origin"
            label="Origin"
            size="mini"
            disabled={!hasDocument}
            reason={hasDocument ? undefined : NO_DOCUMENT_REASON}
            onclick={onOrigin}
          />
          <RibbonCommand
            icon="arrow-right"
            label="2-Sided"
            class={reflectedGlyph}
            size="mini"
            disabled={!hasDocument}
            reason={hasDocument ? undefined : NO_DOCUMENT_REASON}
            onclick={onTwoSided}
          />
          <div class={miniSep} aria-hidden="true"></div>
          <RibbonCommand
            icon="arrow-right"
            label="Generate plan"
            size="mini"
            tone="cut"
            disabled={!hasToolpaths}
            reason={hasToolpaths ? undefined : NO_TOOLPATH_REASON}
            onclick={onGeneratePlan}
          />
          {#if onExportGcode}
            <RibbonCommand
              icon="export-file"
              label="Export G-code"
              size="mini"
              onclick={onExportGcode}
            />
          {/if}
          <div class={miniSep} aria-hidden="true"></div>
          {#if onToolLibrary}
            <RibbonCommand
              icon="tool-library"
              label="Tool library"
              size="mini"
              onclick={onToolLibrary}
            />
          {/if}
          <RibbonCommand
            icon="calculator"
            label="Calculators"
            size="mini"
            onclick={openCalculators}
          />
          <RibbonCommand
            icon="info"
            label="About"
            size="mini"
            onclick={openAbout}
          />
          <Button size="sm" ariaLabel="Report a bug" onclick={openBugReport}>
            Report a bug
          </Button>
          <RibbonCommand
            icon="settings"
            label="Settings"
            size="mini"
            onclick={onSettings}
          />
        </div>
      {/if}
      <div class={spacer}></div>
      <CommandSearch />
      <IconButton ariaLabel="Theme" icon="theme" onclick={handleTheme} />
      {#if ontogglecollapse}
        <button
          type="button"
          class={collapseButton}
          aria-label="Expand ribbon"
          aria-expanded={!collapsed}
          onclick={ontogglecollapse}
        >
          <Icon name="arrow-right" size="sm" class={expandGlyph} />
        </button>
      {/if}
    </div>
  {:else}
    <div class={tabstrip}>
      <button class={mark} aria-label="Home" onclick={onBack}>C</button>
      <div class={product}>Camcraft</div>
      <div class={sep} aria-hidden="true"></div>
      <button class={workspace} aria-label="Current project" onclick={onOpen}>
        <span>{projectName}{workbenchState.document?.dirty ? ' •' : ''}</span>
        <span class={muted}>▾</span>
      </button>
      <RibbonTabs {tabs} active={active} onselect={selectTab} />
      <div class={spacer}></div>
      <CommandSearch />
      <IconButton ariaLabel="Theme" icon="theme" onclick={handleTheme} />
    </div>
    {#if active === 'view'}
      <div class={band} role="tabpanel" aria-label="View commands">
        <RibbonGroup label="Zoom">
          {@render zoomCommands('big')}
        </RibbonGroup>
        <RibbonGroup label="Jump">
          {@render jumpField()}
        </RibbonGroup>
        <RibbonGroup label="Measure">
          {@render measureCommands('big')}
        </RibbonGroup>
        <RibbonGroup label="Edit">
          {@render editCommands('big')}
        </RibbonGroup>
        <RibbonGroup label="Layers">
          {@render layerCommands('big')}
        </RibbonGroup>
        <RibbonGroup label="Panels">
          {@render panelCommands('big')}
        </RibbonGroup>
        <RibbonGroup label="Code">
          {@render codeCommands('big')}
        </RibbonGroup>
        <RibbonGroup label="Simulation">
          {@render simulationCommands('big')}
        </RibbonGroup>
        <RibbonGroup label="Display">
          {@render displayCommands('big')}
        </RibbonGroup>
        <RibbonGroup label="Capture">
          {@render captureCommands('big')}
        </RibbonGroup>
        {@render bandTail()}
      </div>
    {:else}
      <div class={band} role="tabpanel" aria-label="Home commands">
        <RibbonGroup label="File">
          <RibbonCommand icon="plus" label="New" onclick={onNew} />
          <RibbonCommand icon="folder" label="Open" onclick={onOpen} />
          <!-- 148 T7 (S13 · G-UI-01): a G-code program is not a document, so this opens the code
               editor window with the reader's summary instead of replacing the open document.
               The reader's refusal (naming the line) is the command's, not this button's. -->
          {#if onOpenGcode}
            <RibbonCommand
              icon="import"
              label="Open G-Code"
              onclick={onOpenGcode}
            />
          {/if}
          <RibbonCommand icon="save" label="Save" onclick={onSave} />
          {#if onSaveAs}
            <RibbonCommand icon="save-as" label="Save as" onclick={onSaveAs} />
          {/if}
          <!-- 148 T1 (S1 · G-EXP-02): the document export beside Save as — the drawing goes out the
               way the document went in. The refusal rules (`export_refused` naming the format's
               reason) are the command's, not this button's, so it stays enabled. -->
          {#if onExportDocument}
            <RibbonCommand
              icon="export-file"
              label="Export DXF"
              onclick={onExportDocument}
            />
          {/if}
          <!-- 148 T2 (S3 · G-EXP-04): the print beside the document export — the document goes to
               paper the way it went to the drawing. The refusal rules (`pdf_refused` naming the
               export crate's reason) are the command's, not this button's, so it stays enabled. -->
          {#if onPrintPdf}
            <RibbonCommand
              icon="export-file"
              label="Print (PDF)"
              onclick={onPrintPdf}
            />
          {/if}
          <!-- 148 T3 (S5): run a .cam script on the open document through the same engine the CLI
               uses. The script is picked with the host's open dialog; the report/diagnostic is the
               engine's own. -->
          {#if onRunScript}
            <RibbonCommand
              icon="code"
              label="Run script"
              onclick={onRunScript}
            />
          {/if}
        </RibbonGroup>
        <RibbonGroup label="Board">
          {#if onImport}
            <RibbonCommand
              icon="import"
              label="Open board sources"
              onclick={onImport}
            />
          {/if}
          <RibbonCommand
            icon="layers"
            label="Layers"
            disabled={!hasDocument}
            reason={hasDocument ? undefined : NO_DOCUMENT_REASON}
            onclick={onLayers}
          />
          <RibbonCommand
            icon="origin"
            label="Origin"
            disabled={!hasDocument}
            reason={hasDocument ? undefined : NO_DOCUMENT_REASON}
            onclick={onOrigin}
          />
          <RibbonCommand
            icon="arrow-right"
            label="2-Sided"
            class={reflectedGlyph}
            disabled={!hasDocument}
            reason={hasDocument ? undefined : NO_DOCUMENT_REASON}
            onclick={onTwoSided}
          />
        </RibbonGroup>
        <RibbonGroup label="Job">
          <RibbonCommand
            icon="arrow-right"
            label="Generate plan"
            tone="cut"
            disabled={!hasToolpaths}
            reason={hasToolpaths ? undefined : NO_TOOLPATH_REASON}
            onclick={onGeneratePlan}
          />
          {#if onExportGcode}
            <RibbonCommand
              icon="export-file"
              label="Export G-code"
              onclick={onExportGcode}
            />
          {/if}
        </RibbonGroup>
        <RibbonGroup label="App">
          {#if onToolLibrary}
            <RibbonCommand
              icon="tool-library"
              label="Tool library"
              onclick={onToolLibrary}
            />
          {/if}
          <!-- 149 T1 (S1 · G-UI-22): the Calculators row of the command surface. It opens the
               V-bit depth dialog through the store, like the code editor, so no route owns it. -->
          <RibbonCommand
            icon="calculator"
            label="Calculators"
            onclick={openCalculators}
          />
          <!-- 149 T2 (S2 · G-UI-18): the About row, beside the other windows. Both values it
               shows come from the backend, never from this bundle. -->
          <RibbonCommand icon="info" label="About" onclick={openAbout} />
          <!-- 149 T3 (S3 · G-UI-17): the bug report, beside About. The icon set has no bug
               glyph, so it is a labelled command like `Delete selection` in the View band. -->
          <Button size="sm" ariaLabel="Report a bug" onclick={openBugReport}>
            Report a bug
          </Button>
          <RibbonCommand
            icon="settings"
            label="Settings"
            onclick={onSettings}
          />
        </RibbonGroup>
        {@render bandTail()}
      </div>
    {/if}
  {/if}
</header>
