<script module lang="ts">
/**
 * The dialog's per-page geometry variant (107 S6): artboard 04's pages are `standard` (920×680).
 * The tool library moved to its own window (041 T1), so only `standard` remains.
 */
export const DIALOG_SIZE_STANDARD = 'standard';
export type DialogSize = typeof DIALOG_SIZE_STANDARD;
</script>

<script lang="ts">
import { css, cx } from 'styled-system/css';
import {
  iconButton as iconButtonRecipe,
  panelRow as panelRowRecipe
} from 'styled-system/recipes';
import { loadThemePreference, saveThemePreference } from '$lib/ds/theme';
import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import { Button, Glyph, Icon, type IconName } from '../atoms';
import { CommandSearch } from '../molecules';
import {
  closeSettings,
  DISPLAY_SETTINGS_DEFAULTS,
  type DisplaySettings,
  normalizeDisplaySettings,
  refreshDisplaySettings,
  workbenchState
} from '../workbench/workbench.svelte';

// Preferences dialog of `design/camcraft-workbench-v2/04-settings.html`: titlebar with a real search,
// a page list on the left, two-column setting rows on the right and the five-action footer of
// artboard 05 (107 S12): Restore defaults / Import… / Export… / Close / Save changes.
//
// **Real settings only (tasks 090 T2, 091, 107 T3).** A page is listed only when it has a real
// contract behind it: `Appearance` owns the `theme` field of `SettingsDto`
// (`src-tauri/src/lib.rs:93-104`) and `Tool library` owns the CAM library commands (107 T1/T2). The
// artboard's remaining entries (General, Layout, Canvas, Manufacturing, Import) are placeholders and
// are not rendered: a nav entry that stores nothing would be a promise the backend cannot keep.
// When a surface grows a contract, it is added here as one entry of `SETTINGS_GROUPS` — the nav, the
// search and the footer need no change.
//
// Each page also carries the dialog geometry its artboard draws (`size`): 04 draws 920×680 and 05
// needs 1040×720 so the library's three columns fit (107 S6). Width/height are the only per-page
// difference in the shell; the rows (`52px 1fr 56px`) and the columns (`220px 1fr`) are shared.
//
// The persistence contract is unchanged from the previous implementation and is owned by
// `src/lib/ds/theme.ts` (the same module the TopBar theme action writes with): the stored theme is
// read through `loadThemePreference()` when the dialog opens, written through
// `saveThemePreference()` **only** on `Save changes`, and `Close`/Escape/backdrop close without
// writing. Picking a segment or pressing `Restore defaults` edits the draft only — the footer says
// so ("Unsaved changes") instead of silently storing an unconfirmed preference.
//
// `Import…` and `Export…` (148 T5, S10 · G-EXP-12) act on the preferences file itself: the export
// writes the current settings in the settings file's own format, and the import validates the
// chosen file with the same rules the startup read uses before replacing anything. An invalid file
// is refused on the error line and the current settings stay untouched.
type SettingControl =
  | 'theme'
  | 'autosave'
  | 'number'
  | 'grid-link'
  | 'units'
  | 'workspace'
  | 'language';

/** The draft field a numeric row edits; the draft keeps text until `Save changes` parses it. */
type NumericField = 'gridX' | 'gridY' | 'snapMax' | 'unitsPrecision';

type SettingRow = {
  id: string;
  label: string;
  hint: string;
  control: SettingControl;
  /** The numeric draft field the row edits; only `number` rows carry one. */
  field?: NumericField;
};

type SettingsSection = { id: string; caption: string; rows: SettingRow[] };

type SettingsPage = {
  id: string;
  label: string;
  icon: IconName;
  title: string;
  description: string;
  size: DialogSize;
  sections: SettingsSection[];
};

type SettingsGroup = { id: string; caption: string; pages: SettingsPage[] };

const SETTINGS_GROUPS: SettingsGroup[] = [
  {
    id: 'general',
    caption: 'General',
    pages: [
      {
        id: 'appearance',
        label: 'Appearance',
        icon: 'theme',
        title: 'Appearance',
        description:
          'Camcraft visual configuration. Only the options the backend stores today are shown.',
        size: DIALOG_SIZE_STANDARD,
        sections: [
          {
            id: 'theme',
            caption: 'Theme',
            rows: [
              {
                id: 'theme',
                label: 'Interface appearance',
                hint: 'Pick the default Camcraft theme. It is stored when you apply the changes.',
                control: 'theme'
              }
            ]
          },
          {
            // 145 T6 (S18): the interface language is a stored `SettingsDto` field with a real
            // contract behind it, so the page that owns display copy carries it. It is here and
            // not on the View page because it is what the copy answers in everywhere, not how the
            // 2D board view draws, snaps or reads out.
            id: 'language',
            caption: 'Language',
            rows: [
              {
                id: 'language',
                label: 'Interface language',
                hint:
                  'Language the interface copy answers in. An unavailable catalogue falls back to English. It applies when you press Save changes.',
                control: 'language'
              }
            ]
          }
        ]
      },
      {
        // 145 T5 (S14): `SettingsDto` persists `autosave`, so the page has a real contract behind
        // it. The command the timer offers (`autosave_document`) writes only when this flag is on,
        // the document has unsaved changes and it names a file.
        id: 'document',
        label: 'Document',
        icon: 'save',
        title: 'Document',
        description:
          'How the open document is written to disk. Only the options the backend stores today are shown.',
        size: DIALOG_SIZE_STANDARD,
        sections: [
          {
            id: 'autosave',
            caption: 'Autosave',
            rows: [
              {
                id: 'autosave',
                label: 'Autosave',
                hint:
                  'Periodically save the open document while it has unsaved changes. It applies when you press Save changes.',
                control: 'autosave'
              }
            ]
          }
        ]
      },
      {
        // 145 T6 (S16 + S17): the viewport's grid, snap, workspace page and readout units are
        // stored settings (`SettingsDto.gridX`…), so the page has a real contract behind it. The
        // board payload stays in millimetres: only the readouts change unit.
        id: 'view',
        label: 'View',
        icon: 'origin',
        title: 'View',
        description:
          'How the 2D board view draws, snaps and reads out. Only the options the backend stores today are shown.',
        size: DIALOG_SIZE_STANDARD,
        sections: [
          {
            id: 'grid',
            caption: 'Grid',
            rows: [
              {
                id: 'grid-x',
                label: 'Grid X step (mm)',
                hint: 'Spacing of the minor grid lines along X, in millimetres.',
                control: 'number',
                field: 'gridX'
              },
              {
                id: 'grid-y',
                label: 'Grid Y step (mm)',
                hint: 'Spacing of the minor grid lines along Y, in millimetres.',
                control: 'number',
                field: 'gridY'
              },
              {
                // 147 T2 (S4): the linked grid axes. While it is on, typing X copies its value to
                // Y; typing Y changes Y only. It is a dialog convenience, never a stored setting.
                id: 'grid-link',
                label: 'Link grid axes',
                hint:
                  'While on, typing X copies its value to Y. Typing Y changes Y only.',
                control: 'grid-link'
              },
              {
                id: 'snap-max',
                label: 'Snap distance (mm)',
                hint:
                  'A click within this distance of a grid line snaps to it. 0 never snaps.',
                control: 'number',
                field: 'snapMax'
              }
            ]
          },
          {
            id: 'units',
            caption: 'Units',
            rows: [
              {
                id: 'units',
                label: 'Coordinate units',
                hint:
                  'Unit the HUD and the status bar read out. The board stays in millimetres.',
                control: 'units'
              },
              {
                id: 'units-precision',
                label: 'Unit decimals',
                hint: 'Decimals of the unit readouts, from 0 to 6.',
                control: 'number',
                field: 'unitsPrecision'
              }
            ]
          },
          {
            id: 'workspace',
            caption: 'Workspace',
            rows: [
              {
                id: 'workspace',
                label: 'Workspace page',
                hint:
                  'Draw an A4 sheet (210 × 297 mm) centred on the board origin, oriented after the board.',
                control: 'workspace'
              }
            ]
          }
        ]
      }
    ]
  }
];

/** The values `src/lib/ds/theme.ts` knows how to apply; the labels are the UI copy. */
const THEME_OPTIONS: ReadonlyArray<{ value: string; label: string }> = [
  { value: 'dark', label: 'Dark' },
  { value: 'light', label: 'Light' },
  { value: 'system', label: 'System' }
];

/** The languages the app declares a catalogue for; the labels are the UI copy. */
const LANGUAGE_OPTIONS: ReadonlyArray<{ value: string; label: string }> = [
  { value: 'en', label: 'English' },
  { value: 'es', label: 'Español' }
];

const SETTINGS_PAGES = SETTINGS_GROUPS.flatMap(group => group.pages);
const FIRST_PAGE = SETTINGS_PAGES[0];

// `stored` is what the backend last confirmed; `settings` is the draft `Save changes` writes.
// Keeping them apart is what makes the "Unsaved changes" note honest and what lets `Close` leave the
// stored preference untouched without a rollback to undo.
//
// The display settings (145 T6, S16 + S17) are draft text until the save parses them, so a half
// typed number is never written; the workspace and unit drafts are the exact values the app
// declares.
type Settings = {
  theme: string;
  autosave: boolean;
  gridX: string;
  gridY: string;
  snapMax: string;
  workspace: 'A4' | null;
  units: 'mm' | 'in';
  unitsPrecision: string;
  language: string;
};

// The built-in defaults mirror `DISPLAY_SETTINGS_DEFAULTS` (the store's, and through it the
// backend's `SettingsDto` defaults) plus the dialog-only fields, so a failed read still shows a
// real, selectable value instead of blank fields.
const DEFAULTS: Settings = {
  theme: 'dark',
  autosave: false,
  gridX: String(DISPLAY_SETTINGS_DEFAULTS.gridX),
  gridY: String(DISPLAY_SETTINGS_DEFAULTS.gridY),
  snapMax: String(DISPLAY_SETTINGS_DEFAULTS.snapMax),
  workspace: DISPLAY_SETTINGS_DEFAULTS.workspace,
  units: DISPLAY_SETTINGS_DEFAULTS.units,
  unitsPrecision: String(DISPLAY_SETTINGS_DEFAULTS.unitsPrecision),
  language: DISPLAY_SETTINGS_DEFAULTS.language
};

/** The draft shape of the display settings the host answers with. */
function draftOf(
  theme: string,
  autosave: boolean,
  display: DisplaySettings
): Settings {
  return {
    theme,
    autosave,
    gridX: String(display.gridX),
    gridY: String(display.gridY),
    snapMax: String(display.snapMax),
    workspace: display.workspace,
    units: display.units,
    unitsPrecision: String(display.unitsPrecision),
    language: display.language
  };
}

let stored = $state<Settings>({ ...DEFAULTS });
let settings = $state<Settings>({ ...DEFAULTS });
// 147 T2 (S4): the link between the grid axes, on only while the dialog drafts it. It is never
// written to the settings file and it starts off with every open.
let gridLink = $state(false);
let error = $state('');
let notice = $state('');
let query = $state('');
let activePageId = $state(FIRST_PAGE.id);
let searchSlot: HTMLDivElement | undefined = $state();

const uid = $props.id();
const pageRow = panelRowRecipe({ interactive: true });
const closeButton = iconButtonRecipe({ size: 'md' });

const normalizedQuery = $derived(query.trim().toLowerCase());
const activePage = $derived(
  SETTINGS_PAGES.find(page => page.id === activePageId) ?? FIRST_PAGE
);
const dirty = $derived(
  settings.theme !== stored.theme ||
    settings.autosave !== stored.autosave ||
    settings.gridX !== stored.gridX ||
    settings.gridY !== stored.gridY ||
    settings.snapMax !== stored.snapMax ||
    settings.workspace !== stored.workspace ||
    settings.units !== stored.units ||
    settings.unitsPrecision !== stored.unitsPrecision ||
    settings.language !== stored.language
);

function rowMatches(row: SettingRow, needle: string): boolean {
  return (
    row.label.toLowerCase().includes(needle) ||
    row.hint.toLowerCase().includes(needle)
  );
}

/** The active page's sections with the rows the search keeps; empty sections are dropped. */
const visibleSections = $derived(
  normalizedQuery === ''
    ? activePage.sections
    : activePage.sections
        .map(section => ({
          ...section,
          rows: section.rows.filter(row => rowMatches(row, normalizedQuery))
        }))
        .filter(section => section.rows.length > 0)
);

const visibleRowCount = $derived(
  visibleSections.reduce((count, section) => count + section.rows.length, 0)
);
const noResults = $derived(normalizedQuery !== '' && visibleRowCount === 0);

function formatError(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e && typeof e === 'object' && 'message' in e) {
    const err = e as { code?: string; message: string };
    return err.code ? `${err.code}: ${err.message}` : err.message;
  }
  return String(e);
}

async function loadSettings() {
  try {
    const theme = await loadThemePreference();
    // The display settings live in the same settings file (`SettingsDto.gridX`…), so the stored
    // values are read here and never invented: the answer carries the effective values.
    const storedSettings = await invoke<Record<string, unknown>>('get_settings');
    const autosave = storedSettings.autosave === true;
    const display = normalizeDisplaySettings(storedSettings);
    stored = draftOf(theme, autosave, display);
    settings = draftOf(theme, autosave, display);
  } catch (e) {
    // The draft keeps the documented default so the dialog still shows a real, selectable value.
    error = formatError(e);
  }
}

/** One numeric draft field: blank or non-numeric text is the dialog's refusal, never a zero. */
function parseNumberField(raw: string, label: string): number {
  const value = Number(raw);
  if (raw.trim() === '' || !Number.isFinite(value)) {
    throw new Error(`${label} must be a number.`);
  }
  return value;
}

async function exportPreferences() {
  error = '';
  notice = '';
  try {
    const path = await save({
      defaultPath: 'camcraft-settings.json',
      filters: [{ name: 'Camcraft settings', extensions: ['json'] }]
    });
    if (typeof path !== 'string') return;
    await invoke('settings_export', { request: { path } });
    notice = `Preferences exported to ${path}`;
  } catch (e) {
    error = formatError(e);
  }
}

async function importPreferences() {
  error = '';
  notice = '';
  try {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Camcraft settings', extensions: ['json'] }]
    });
    const path = typeof selected === 'string' ? selected : null;
    if (!path) return;
    await invoke('settings_import', { request: { path } });
    // The imported file is the new stored set: re-read it (the theme applies on the way) and
    // reinstall the display settings the viewport reads.
    await loadSettings();
    void refreshDisplaySettings();
    notice = `Preferences imported from ${path}`;
  } catch (e) {
    error = formatError(e);
  }
}

async function saveSettings() {
  error = '';
  notice = '';
  let payload: Record<string, unknown>;
  try {
    // 145 T6 (S16 + S17): the whole managed set is written through `update_settings` first,
    // carrying the theme the backend has stored right now so the file is never left half-written
    // between the two commands; the theme write that follows is the one the theme mechanism owns.
    payload = {
      theme: stored.theme,
      autosave: settings.autosave,
      gridX: parseNumberField(settings.gridX, 'Grid X step'),
      gridY: parseNumberField(settings.gridY, 'Grid Y step'),
      snapMax: parseNumberField(settings.snapMax, 'Snap distance'),
      workspace: settings.workspace,
      units: settings.units,
      unitsPrecision: parseNumberField(settings.unitsPrecision, 'Unit decimals'),
      // 145 T6 (S18): the language travels the same write as the rest of the managed set, so the
      // file is never left half-written between the display fields and the copy language.
      language: settings.language
    };
  } catch (e) {
    // A draft that does not parse writes nothing and keeps the dialog open with the reason.
    error = e instanceof Error ? e.message : String(e);
    return;
  }
  try {
    await invoke('update_settings', { settings: payload });
    const theme = await saveThemePreference(settings.theme);
    stored = { ...settings, theme };
    settings = { ...settings, theme };
    // The readouts and the canvas read the store: install what was just stored, so the HUD, the
    // status bar and the board view follow the save without being reopened.
    void refreshDisplaySettings();
    closeSettings();
  } catch (e) {
    error = formatError(e);
  }
}

/** Draft-only reset: the stored preference changes only when `Save changes` writes it. */
function restoreDefaults() {
  settings = { ...DEFAULTS };
  error = '';
}

function selectTheme(theme: string) {
  settings = { ...settings, theme };
  error = '';
}

function selectAutosave(autosave: boolean) {
  settings = { ...settings, autosave };
  error = '';
}

function selectUnits(units: 'mm' | 'in') {
  settings = { ...settings, units };
  error = '';
}

function selectLanguage(language: string) {
  settings = { ...settings, language };
  error = '';
}

function selectWorkspace(workspace: 'A4' | null) {
  settings = { ...settings, workspace };
  error = '';
}

function setNumberField(field: NumericField, value: string) {
  settings = { ...settings, [field]: value };
  // 147 T2 (S4): with the link on, an X edit copies the text the operator just typed into Y, so
  // both axes carry the same step until the save parses it. A Y edit runs one way only: X stays.
  if (field === 'gridX' && gridLink) {
    settings = { ...settings, gridY: value };
  }
  error = '';
}

function selectGridLink(linked: boolean) {
  gridLink = linked;
  error = '';
}

function clearSearch() {
  query = '';
}

function focusSearch() {
  searchSlot?.querySelector('input')?.focus();
}

function handleKeydown(event: KeyboardEvent) {
  if (!workbenchState.settingsOpen) return;
  // Dialog-local accelerators: they exist only while the dialog is open, so no global shortcut of
  // the app changes behaviour.
  if (
    (event.metaKey || event.ctrlKey) &&
    !event.altKey &&
    event.key.toLowerCase() === 'f'
  ) {
    event.preventDefault();
    focusSearch();
    return;
  }
  if (event.key === 'Escape') {
    event.preventDefault();
    closeSettings();
  }
}

$effect(() => {
  if (workbenchState.settingsOpen) {
    // A freshly opened dialog starts from the stored preference and an empty search.
    error = '';
    query = '';
    gridLink = false;
    activePageId = FIRST_PAGE.id;
    stored = { ...DEFAULTS };
    settings = { ...DEFAULTS };
    void loadSettings();
  }
});

const overlay = css({
  position: 'fixed',
  inset: '0',
  zIndex: '100',
  display: 'grid',
  placeItems: 'center',
  bg: 'rgba(8,10,14,.45)'
});
const dialog = css({
  maxW: 'calc(100vw - 48px)',
  maxH: 'calc(100vh - 48px)',
  bg: 'panel',
  border: '1px solid',
  borderColor: 'border',
  borderRadius: 'dialog',
  boxShadow: '0 1px 0 rgba(255,255,255,.03), 0 16px 48px rgba(0,0,0,.5)',
  display: 'grid',
  gridTemplateRows: '52px 1fr 56px',
  overflow: 'hidden',
  color: 'text',
  fontFamily: 'sans',
  textStyle: 'body',
  // design/system.md «Accesibilidad y comportamiento»: honoring the OS motion preference is a
  // requirement, and the atoms/recipes only animate through transitions.
  _motionReduce: {
    '& *': { transition: 'none', animation: 'none' }
  }
});
const DIALOG_SIZES: Record<DialogSize, string> = {
  standard: css({ w: '920px', h: '680px' })
};
const titlebar = css({
  display: 'flex',
  alignItems: 'center',
  gap: '12px',
  px: '16px',
  borderBottom: '1px solid',
  borderColor: 'hairline'
});
const title = css({ m: '0', textStyle: 'title', color: 'textHi' });
// The command search molecule owns the field's own metrics (380px in the app bar); the artboard
// sizes the dialog's chip at 260px, so the slot sets the width and the search follows it.
const searchArea = css({
  ml: 'auto',
  flex: 'none',
  w: '260px',
  maxW: '40vw',
  '& [role="search"]': { w: '100%' }
});
const content = css({
  display: 'grid',
  gridTemplateColumns: '220px 1fr',
  minH: '0'
});
const pages = css({
  display: 'flex',
  flexDirection: 'column',
  gap: '2px',
  bg: 'canvas',
  borderRight: '1px solid',
  borderColor: 'hairline',
  p: '12px 8px',
  overflow: 'auto'
});
const groupCaption = css({
  m: '10px 8px 6px',
  textStyle: 'caption',
  color: 'textOff'
});
// The `panelRow` recipe already supplies the wash, the hover and the `:focus-visible` ring; only
// the icon tone differs from a browser row (`TextDim` at rest, `Sel` when the page is current).
const pageIconTone = css({
  '& svg': { color: 'textDim' },
  '&[aria-current="page"] svg': { color: 'sel' }
});
const main = css({ p: '24px 28px', overflow: 'auto', minH: '0' });
const pageTitle = css({ m: '0', textStyle: 'dialog', color: 'textHi' });
const pageDescription = css({
  m: '6px 0 20px',
  textStyle: 'body',
  lineHeight: '1.5',
  color: 'textDim',
  maxW: '640px'
});
const section = css({
  py: '18px',
  borderTop: '1px solid',
  borderColor: 'hairline',
  _firstOfType: { borderTop: '0', pt: '0' }
});
const sectionCaption = css({
  m: '0 0 12px',
  textStyle: 'caption',
  color: 'textOff'
});
const setting = css({
  display: 'grid',
  gridTemplateColumns: '240px 1fr',
  gap: '16px',
  alignItems: 'start',
  py: '10px'
});
const settingLabel = css({ textStyle: 'label', color: 'textHi' });
const settingHint = css({ textStyle: 'small', color: 'textDim', mt: '3px' });
// The artboard's `.seg`. No design-system recipe covers a segmented control and the shared recipes
// are not this task's surface, so the pattern is drawn here from tokens only.
const seg = css({
  display: 'inline-flex',
  bg: 'app',
  border: '1px solid',
  borderColor: 'border',
  borderRadius: 'panel',
  overflow: 'hidden'
});
const segOption = css({
  h: '30px',
  px: '12px',
  border: 'none',
  borderRight: '1px solid',
  borderColor: 'hairline',
  bg: 'transparent',
  color: 'textDim',
  textStyle: 'small',
  cursor: 'pointer',
  _last: { borderRight: 'none' },
  _hover: { bg: 'raised', color: 'text' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  },
  '&[aria-pressed="true"]': { bg: 'selSoft', color: 'sel' }
});
// 145 T6 (S16 + S17): the numeric rows draw their own field from tokens, as the segmented control
// above does — the shared recipes do not cover a number input either.
const numberInput = css({
  h: '30px',
  px: '10px',
  w: '120px',
  bg: 'app',
  border: '1px solid',
  borderColor: 'border',
  borderRadius: 'panel',
  color: 'text',
  textStyle: 'small',
  fontFamily: 'mono',
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const emptyState = css({
  display: 'grid',
  justifyItems: 'start',
  gap: '8px',
  py: '24px 0'
});
const emptyTitle = css({ m: '0', textStyle: 'body', color: 'text' });
const emptyHint = css({ m: '0', textStyle: 'small', color: 'textDim' });
const footer = css({
  display: 'flex',
  alignItems: 'center',
  gap: '10px',
  px: '16px',
  borderTop: '1px solid',
  borderColor: 'hairline',
  bg: 'app/50'
});
const footerStatus = css({
  flex: '1',
  minW: '0',
  display: 'flex',
  alignItems: 'center',
  overflow: 'hidden'
});
const errorText = css({
  m: '0',
  textStyle: 'small',
  color: 'danger',
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  whiteSpace: 'nowrap'
});
const noteText = css({
  m: '0',
  textStyle: 'small',
  color: 'textDim',
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  whiteSpace: 'nowrap'
});
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.settingsOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeSettings();
    }}
  >
    <div
      class={cx(dialog, DIALOG_SIZES[activePage.size])}
      role="dialog"
      aria-label="Preferences"
      data-dialog-size={activePage.size}
    >
      <div class={titlebar}>
        <h2 class={title}>Preferences</h2>
        <div class={searchArea} bind:this={searchSlot}>
          <CommandSearch
            placeholder="Search settings…"
            shortcut="⌘F"
            ariaLabel="Search settings"
            value={query}
            onquery={value => {
              query = value;
            }}
          />
        </div>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeSettings}
        >
          <Glyph name="close" />
        </button>
      </div>

      <div class={content}>
        <nav class={pages} aria-label="Preferences pages">
          {#each SETTINGS_GROUPS as group (group.id)}
            <div class={groupCaption}>{group.caption}</div>
            {#each group.pages as page (page.id)}
              <button
                type="button"
                class={cx(pageRow.root, pageIconTone)}
                aria-current={activePageId === page.id ? 'page' : undefined}
                onclick={() => {
                  activePageId = page.id;
                }}
              >
                <Icon name={page.icon} />
                <span class={pageRow.label}>{page.label}</span>
              </button>
            {/each}
          {/each}
        </nav>

        <section class={main} aria-labelledby={`${uid}-page-title`}>
          <h3 class={pageTitle} id={`${uid}-page-title`}>{activePage.title}</h3>
          <p class={pageDescription}>{activePage.description}</p>

          {#if noResults}
            <div class={emptyState} role="status">
              <p class={emptyTitle}>
                No results for “{query.trim()}”
              </p>
              <p class={emptyHint}>
                Try another word or clear the search to see all the options.
              </p>
              <Button variant="ghost" size="sm" onclick={clearSearch}>
                Clear search
              </Button>
            </div>
          {:else}
            {#each visibleSections as sectionData (sectionData.id)}
              <div class={section}>
                <h4 class={sectionCaption}>{sectionData.caption}</h4>
                {#each sectionData.rows as row (row.id)}
                  <div class={setting}>
                    <div>
                      <div class={settingLabel}>{row.label}</div>
                      <div class={settingHint} id={`${uid}-${row.id}-hint`}>
                        {row.hint}
                      </div>
                    </div>
                    <div>
                      {#if row.control === 'theme'}
                        <div class={seg} role="group" aria-label={row.label}>
                          {#each THEME_OPTIONS as option (option.value)}
                            <button
                              type="button"
                              class={segOption}
                              aria-pressed={settings.theme === option.value}
                              aria-describedby={`${uid}-${row.id}-hint`}
                              onclick={() => selectTheme(option.value)}
                            >
                              {option.label}
                            </button>
                          {/each}
                        </div>
                      {:else if row.control === 'autosave'}
                        <div class={seg} role="group" aria-label={row.label}>
                          <button
                            type="button"
                            class={segOption}
                            aria-pressed={!settings.autosave}
                            aria-describedby={`${uid}-${row.id}-hint`}
                            onclick={() => selectAutosave(false)}
                          >
                            Off
                          </button>
                          <button
                            type="button"
                            class={segOption}
                            aria-pressed={settings.autosave}
                            aria-describedby={`${uid}-${row.id}-hint`}
                            onclick={() => selectAutosave(true)}
                          >
                            On
                          </button>
                        </div>
                      {:else if row.control === 'grid-link'}
                        <!-- 147 T2 (S4): the link is a draft-time convenience; it never reaches
                             the settings file, so it is not part of the write payload. -->
                        <div class={seg} role="group" aria-label={row.label}>
                          <button
                            type="button"
                            class={segOption}
                            aria-pressed={!gridLink}
                            aria-describedby={`${uid}-${row.id}-hint`}
                            onclick={() => selectGridLink(false)}
                          >
                            Off
                          </button>
                          <button
                            type="button"
                            class={segOption}
                            aria-pressed={gridLink}
                            aria-describedby={`${uid}-${row.id}-hint`}
                            onclick={() => selectGridLink(true)}
                          >
                            On
                          </button>
                        </div>
                      {:else if row.control === 'number' && row.field}
                        <!-- 145 T6 (S16 + S17): a numeric setting is typed, not toggled; the draft
                             keeps text and `Save changes` parses it, so a half typed number is
                             never written. -->
                        <input
                          class={numberInput}
                          type="number"
                          step="any"
                          value={settings[row.field]}
                          aria-label={row.label}
                          aria-describedby={`${uid}-${row.id}-hint`}
                          oninput={event =>
                            setNumberField(row.field!, event.currentTarget.value)}
                        />
                      {:else if row.control === 'units'}
                        <div class={seg} role="group" aria-label={row.label}>
                          <button
                            type="button"
                            class={segOption}
                            aria-pressed={settings.units === 'mm'}
                            aria-describedby={`${uid}-${row.id}-hint`}
                            onclick={() => selectUnits('mm')}
                          >
                            Millimetres
                          </button>
                          <button
                            type="button"
                            class={segOption}
                            aria-pressed={settings.units === 'in'}
                            aria-describedby={`${uid}-${row.id}-hint`}
                            onclick={() => selectUnits('in')}
                          >
                            Inches
                          </button>
                        </div>
                      {:else if row.control === 'language'}
                        <div class={seg} role="group" aria-label={row.label}>
                          {#each LANGUAGE_OPTIONS as option (option.value)}
                            <button
                              type="button"
                              class={segOption}
                              aria-pressed={settings.language === option.value}
                              aria-describedby={`${uid}-${row.id}-hint`}
                              onclick={() => selectLanguage(option.value)}
                            >
                              {option.label}
                            </button>
                          {/each}
                        </div>
                      {:else if row.control === 'workspace'}
                        <div class={seg} role="group" aria-label={row.label}>
                          <button
                            type="button"
                            class={segOption}
                            aria-pressed={settings.workspace === null}
                            aria-describedby={`${uid}-${row.id}-hint`}
                            onclick={() => selectWorkspace(null)}
                          >
                            Off
                          </button>
                          <button
                            type="button"
                            class={segOption}
                            aria-pressed={settings.workspace === 'A4'}
                            aria-describedby={`${uid}-${row.id}-hint`}
                            onclick={() => selectWorkspace('A4')}
                          >
                            A4
                          </button>
                        </div>
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
            {/each}
          {/if}
        </section>
      </div>

      <div class={footer}>
        <Button variant="ghost" onclick={restoreDefaults}>
          Restore defaults
        </Button>
        <!-- 148 T5 (S10): the preferences file's own export/import. -->
        <Button variant="ghost" onclick={importPreferences}>
          Import…
        </Button>
        <Button variant="ghost" onclick={exportPreferences}>
          Export…
        </Button>
        <div class={footerStatus}>
          {#if error}
            <p class={errorText} aria-live="assertive">{error}</p>
          {:else if notice}
            <p class={noteText} aria-live="polite">{notice}</p>
          {:else if dirty}
            <p class={noteText} aria-live="polite">
              Unsaved changes: use Save changes to store them.
            </p>
          {/if}
        </div>
        <Button onclick={closeSettings}>Close</Button>
        <Button variant="primary" onclick={saveSettings}>Save changes</Button>
      </div>
    </div>
  </div>
{/if}
