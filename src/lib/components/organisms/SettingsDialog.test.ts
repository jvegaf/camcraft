import { open, save } from '@tauri-apps/plugin-dialog';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  closeSettings,
  openSettings,
  workbenchState
} from '../workbench/workbench.svelte';
import SettingsDialog, { DIALOG_SIZE_STANDARD } from './SettingsDialog.svelte';

// Coverage for the shared settings surface (095 T5 follow-up, risk item 6). The dialog is shared by
// the start screen and the workbench shell, and it is the surface that stores the theme preference,
// so it is asserted through the DOM: it loads the stored settings when opened, applies them, saves
// through `update_settings` and closes. The Tauri bridge is mocked at
// `@tauri-apps/api/core` — the module both the dialog and `src/lib/ds/theme.ts` import.
//
// `design/camcraft-workbench-v2/04-settings.html` is the visual reference (page list, title search,
// two-column rows, footer) and 05 adds the `Tool library` page inside it (107 T3, S5 + S6). The
// binding constraint of tasks 090/091 is "solo settings reales": a page is rendered only when it has
// something real behind it, so the list holds `Appearance` (the theme `SettingsDto` persists) and
// `Tool library` (the CAM library) and nothing else — the artboard's Layout, Canvas, Manufacturing
// and Import entries stay unrendered. Everything is asserted through the public surface: rendered
// roles/text and the command + payload the bridge received.
const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));
// 148 T5 (S10): the preferences import/export pick their file through the dialog plugin, the same
// seam the tool library uses.
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }));

const resetTheme = () => document.documentElement.removeAttribute('data-theme');

type BridgeHandler = (command: string, args?: unknown) => Promise<unknown>;

function bridge(handler: BridgeHandler) {
  invokeMock.mockImplementation((command: string, args?: unknown) =>
    handler(command, args)
  );
}

// `update_settings_impl` echoes what it stored; `get_settings` returns the stored file content.
// The autosave flag (145 T5, S14) travels in the same payload: absence is off, `true` is on.
const echoStored: BridgeHandler = async (command, args) => {
  if (command === 'get_settings') return { theme: 'light' };
  if (command === 'update_settings') {
    const settings = (
      args as {
        settings?: { theme?: string; autosave?: boolean };
      }
    ).settings;
    return { theme: settings?.theme ?? 'dark', autosave: settings?.autosave };
  }
  throw new Error(`no bridge for ${command}`);
};

/** The dialog footer of artboard 05 (107 S12): the five actions, in DOM order. */
function footerOf(dialog: HTMLElement): HTMLElement {
  return within(dialog).getByRole('button', { name: 'Restore defaults' })
    .parentElement as HTMLElement;
}

/** A footer action by its exact label. Scoped to the footer: the titlebar icon is also `Close`. */
function footerButton(dialog: HTMLElement, name: string): HTMLElement {
  return within(footerOf(dialog)).getByRole('button', { name });
}

const THEME_LABEL: Record<string, string> = {
  dark: 'Dark',
  light: 'Light',
  system: 'System'
};

// 145 T6 (S16 + S18): the display settings the View page owns and the language the Appearance page
// owns, on the wire and on the built-in defaults the dialog falls back to when the stored file
// names none of them.
const FULL_DEFAULT_SETTINGS = {
  theme: 'dark',
  autosave: false,
  gridX: 1,
  gridY: 1,
  snapMax: 0,
  workspace: null,
  units: 'mm',
  unitsPrecision: 2,
  language: 'en'
};

/** The theme segmented control (artboard `.seg`, `aria-pressed` per option). */
function themeGroup(): HTMLElement {
  return screen.getByRole('group', { name: 'Interface appearance' });
}

/** The theme the dialog would store: the single pressed option of the segmented control. */
function selectedTheme(): string {
  const pressed = within(themeGroup())
    .getAllByRole('button')
    .filter(button => button.getAttribute('aria-pressed') === 'true');
  expect(pressed).toHaveLength(1);
  return pressed[0].textContent?.trim() ?? '';
}

function storedTheme(): string {
  return (
    [...Object.entries(THEME_LABEL)].find(
      ([, label]) => label === selectedTheme()
    )?.[0] ?? ''
  );
}

describe('SettingsDialog', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    vi.mocked(open).mockReset();
    vi.mocked(save).mockReset();
    resetTheme();
    closeSettings();
    bridge(echoStored);
  });

  it('renders nothing until the settings surface is opened', () => {
    render(SettingsDialog);

    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('loads the stored settings and applies the stored theme when it opens', async () => {
    render(SettingsDialog);

    openSettings();

    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });
    await waitFor(() => expect(selectedTheme()).toBe('Light'));

    expect(invokeMock).toHaveBeenCalledWith('get_settings');
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(dialog.textContent).toContain('Appearance');
  });

  it('persists the chosen theme through update_settings and closes', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();

    await waitFor(() => expect(selectedTheme()).toBe('Light'));

    await user.click(
      within(themeGroup()).getByRole('button', { name: 'Dark' })
    );
    const dialog = screen.getByRole('dialog', { name: 'Preferences' });
    await user.click(footerButton(dialog, 'Save changes'));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: { theme: 'dark' }
      })
    );
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(workbenchState.settingsOpen).toBe(false);
    expect(document.documentElement.dataset.theme).toBe('dark');
  });

  it('closes on Close without storing anything', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', {
      name: 'Preferences'
    });
    await waitFor(() => expect(selectedTheme()).toBe('Light'));

    await user.click(footerButton(dialog, 'Close'));

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(invokeMock).not.toHaveBeenCalledWith(
      'update_settings',
      expect.anything()
    );
    expect(document.documentElement.dataset.theme).toBe('light');
  });

  it('shows the backend error instead of pretending the settings were read', async () => {
    bridge(async command => {
      if (command === 'get_settings') throw 'state poisoned';
      throw new Error(`no bridge for ${command}`);
    });
    render(SettingsDialog);

    openSettings();

    const error = await screen.findByText('state poisoned');
    // The failure is announced, not only painted (design/system.md, a11y rules).
    expect(error.getAttribute('aria-live')).toBe('assertive');
    expect(selectedTheme()).toBe('Dark');
  });

  // --- Real settings only (tasks 090/091) -------------------------------------------------------

  it('renders one page per real surface: only Appearance (tool library has its own window)', async () => {
    render(SettingsDialog);
    openSettings();

    const nav = await screen.findByRole('navigation', {
      name: 'Preferences pages'
    });
    const pages = within(nav).getAllByRole('button');

    // `SettingsDto` persists `theme`, `autosave` and the display settings (145 T6), so the list
    // holds the three pages that own them. The tool library was extracted to its own window
    // (041 T1, S1/S7) and must not appear here.
    expect(pages.map(page => page.textContent?.trim())).toEqual([
      'Appearance',
      'Document',
      'View'
    ]);
    expect(pages[0].getAttribute('aria-current')).toBe('page');
    expect(nav.textContent).toContain('General');
    expect(nav.textContent).not.toContain('CAM');
    for (const absent of [
      'Tool library',
      'Layout',
      'Canvas',
      'Manufacturing',
      'Import'
    ]) {
      expect(within(nav).queryByRole('button', { name: absent })).toBeNull();
    }
    expect(screen.queryByRole('checkbox')).toBeNull();
  });

  it('offers exactly the theme preferences the app stores', async () => {
    render(SettingsDialog);
    openSettings();
    await waitFor(() => expect(selectedTheme()).toBe('Light'));

    const pressed = THEME_LABEL[storedTheme()];
    const labels = within(themeGroup())
      .getAllByRole('button')
      .map(button => button.textContent?.trim());

    expect(pressed).toBe('Light');
    expect(labels).toEqual(['Dark', 'Light', 'System']);
    // A rejected/cancelled edit never writes: only the load command ran so far.
    expect(invokeMock).toHaveBeenCalledWith('get_settings');
    expect(invokeMock).not.toHaveBeenCalledWith(
      'update_settings',
      expect.anything()
    );
  });

  it('keeps the Appearance page at standard size (no tool-library wide variant)', async () => {
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });
    expect(dialog.getAttribute('data-dialog-size')).toBe(DIALOG_SIZE_STANDARD);
  });

  it('filters setting rows by label and hint, and shows a no-results state', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    await screen.findByRole('dialog', { name: 'Preferences' });

    const search = screen.getByRole('searchbox', {
      name: 'Search settings'
    });
    expect(search.getAttribute('placeholder')).toBe('Search settings…');
    expect(screen.getByText('⌘F')).toBeTruthy();
    expect(screen.getByText('Interface appearance')).toBeTruthy();

    // Label match.
    await user.type(search, 'appearance');
    expect(screen.getByText('Interface appearance')).toBeTruthy();

    // Hint-only match: the label does not contain the query.
    await user.clear(search);
    await user.type(search, 'default');
    expect(screen.getByText('Interface appearance')).toBeTruthy();

    // Case-insensitive.
    await user.clear(search);
    await user.type(search, 'APPEARANCE');
    expect(screen.getByText('Interface appearance')).toBeTruthy();

    // Nothing matches: the row is gone and the empty state says so instead of a blank column.
    await user.clear(search);
    await user.type(search, 'drill');
    expect(screen.queryByText('Interface appearance')).toBeNull();
    expect(screen.getByText(/No results for “drill”/)).toBeTruthy();
  });

  it('restores every row when the search is cleared or emptied', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    await screen.findByRole('dialog', { name: 'Preferences' });

    const search = screen.getByRole('searchbox', {
      name: 'Search settings'
    });

    await user.type(search, 'drill');
    await user.click(screen.getByRole('button', { name: 'Clear search' }));

    expect((search as HTMLInputElement).value).toBe('');
    expect(screen.queryByText(/No results/)).toBeNull();
    expect(screen.getByText('Interface appearance')).toBeTruthy();

    await user.type(search, 'drill');
    await user.clear(search);

    expect((search as HTMLInputElement).value).toBe('');
    expect(screen.getByText('Interface appearance')).toBeTruthy();
  });

  it('focuses the search field with ⌘F and Ctrl+F', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    await screen.findByRole('dialog', { name: 'Preferences' });

    const search = screen.getByRole('searchbox', {
      name: 'Search settings'
    });
    expect(document.activeElement).not.toBe(search);

    await user.keyboard('[ControlLeft>]f[/ControlLeft]');
    expect(document.activeElement).toBe(search);

    // The accelerator is a focus shortcut, not a new global hotkey: typing keeps working.
    await user.keyboard('default');
    expect((search as HTMLInputElement).value).toBe('default');

    (search as HTMLInputElement).blur();
    await user.keyboard('{Meta>}f{/Meta}');
    expect(document.activeElement).toBe(search);
  });

  // --- Footer -----------------------------------------------------------------------------------

  it('renders the artboard 05 footer: Restore defaults / Import… / Export… / Close / Save changes', async () => {
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', {
      name: 'Preferences'
    });

    // Exact labels and order, as artboard 05 draws them (107 S12).
    expect(
      within(footerOf(dialog))
        .getAllByRole('button')
        .map(button => button.textContent?.trim())
    ).toEqual([
      'Restore defaults',
      'Import…',
      'Export…',
      'Close',
      'Save changes'
    ]);

    // Same design-system hierarchy as the artboard: ghost secondaries, plain Close, primary save.
    const variants = [
      'Restore defaults',
      'Import…',
      'Export…',
      'Close',
      'Save changes'
    ].map(label => footerButton(dialog, label).getAttribute('data-variant'));
    expect(variants).toEqual([
      'ghost',
      'ghost',
      'ghost',
      'secondary',
      'primary'
    ]);
  });

  // 148 T5 (S10 · G-EXP-12): the preferences have their own export/import commands now, so the
  // footer actions are real.
  it('renders Import… and Export… enabled now that the settings commands exist', async () => {
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', {
      name: 'Preferences'
    });

    for (const label of ['Import…', 'Export…']) {
      const action = footerButton(dialog, label) as HTMLButtonElement;
      expect(action.disabled).toBe(false);
    }
  });

  it('exports the preferences to the file the operator picks', async () => {
    vi.mocked(save).mockResolvedValue('/tmp/camcraft-settings.json');
    bridge(async command => {
      if (command === 'get_settings') return { theme: 'light' };
      if (command === 'settings_export') return null;
      throw new Error(`no bridge for ${command}`);
    });
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });

    await user.click(footerButton(dialog, 'Export…'));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('settings_export', {
        request: { path: '/tmp/camcraft-settings.json' }
      })
    );
    expect(screen.getByText(/exported/i)).toBeTruthy();
  });

  it('imports the preferences from the file the operator picks and reloads them', async () => {
    vi.mocked(open).mockResolvedValue('/tmp/camcraft-settings.json');
    let stored = { theme: 'dark' };
    bridge(async command => {
      if (command === 'get_settings') return stored;
      if (command === 'settings_import') {
        stored = { theme: 'light' };
        return stored;
      }
      throw new Error(`no bridge for ${command}`);
    });
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });
    await waitFor(() => expect(selectedTheme()).toBe('Dark'));

    await user.click(footerButton(dialog, 'Import…'));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('settings_import', {
        request: { path: '/tmp/camcraft-settings.json' }
      })
    );
    // The imported file is the new stored set: the dialog re-reads it and applies its theme.
    await waitFor(() => expect(selectedTheme()).toBe('Light'));
    expect(document.documentElement.dataset.theme).toBe('light');
  });

  it('shows an invalid import refusal and keeps the current settings', async () => {
    vi.mocked(open).mockResolvedValue('/tmp/bad-settings.json');
    bridge(async command => {
      if (command === 'get_settings') return { theme: 'dark' };
      if (command === 'settings_import') {
        return Promise.reject({
          code: 'settings_import_invalid',
          message: '/tmp/bad-settings.json does not hold a settings document'
        });
      }
      throw new Error(`no bridge for ${command}`);
    });
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });

    await user.click(footerButton(dialog, 'Import…'));

    await waitFor(() =>
      expect(screen.getByText(/settings_import_invalid/)).toBeTruthy()
    );
    expect(selectedTheme()).toBe('Dark');
    expect(document.documentElement.dataset.theme).toBe('dark');
  });

  it('Restore defaults only resets the draft and still requires Save changes', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    await waitFor(() => expect(selectedTheme()).toBe('Light'));

    await user.click(
      footerButton(
        screen.getByRole('dialog', { name: 'Preferences' }),
        'Restore defaults'
      )
    );

    expect(selectedTheme()).toBe('Dark');
    // Nothing reached the backend, and the window theme is untouched: restore is a draft edit.
    expect(invokeMock).not.toHaveBeenCalledWith(
      'update_settings',
      expect.anything()
    );
    expect(document.documentElement.dataset.theme).toBe('light');
    // The operator is told the restore is not stored yet.
    expect(screen.getByText(/Unsaved changes/)).toBeTruthy();

    await user.click(
      footerButton(
        screen.getByRole('dialog', { name: 'Preferences' }),
        'Save changes'
      )
    );

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: { theme: 'dark' }
      })
    );
    expect(document.documentElement.dataset.theme).toBe('dark');
  });

  it('does not preview or store a theme until Save changes is pressed', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    await waitFor(() => expect(selectedTheme()).toBe('Light'));

    await user.click(
      within(themeGroup()).getByRole('button', { name: 'System' })
    );

    expect(selectedTheme()).toBe('System');
    expect(screen.getByText(/Unsaved changes/)).toBeTruthy();
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(invokeMock).not.toHaveBeenCalledWith(
      'update_settings',
      expect.anything()
    );
  });

  // --- Autosave (145 T5, S14) -------------------------------------------------------------------

  it('offers the autosave toggle on a real Document page', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });

    await user.click(
      within(
        screen.getByRole('navigation', { name: 'Preferences pages' })
      ).getByRole('button', { name: 'Document' })
    );

    const group = within(dialog).getByRole('group', { name: 'Autosave' });
    const options = within(group)
      .getAllByRole('button')
      .map(button => button.textContent?.trim());
    expect(options).toEqual(['Off', 'On']);
    // Absence is off: a payload that never chose answers Off, never an invented On.
    expect(
      within(group)
        .getAllByRole('button')
        .find(button => button.getAttribute('aria-pressed') === 'true')
        ?.textContent?.trim()
    ).toBe('Off');
  });

  it('shows the stored autosave flag when the dialog opens', async () => {
    bridge(async command => {
      if (command === 'get_settings') {
        return { theme: 'light', autosave: true };
      }
      throw new Error(`no bridge for ${command}`);
    });
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });

    await user.click(
      within(
        screen.getByRole('navigation', { name: 'Preferences pages' })
      ).getByRole('button', { name: 'Document' })
    );

    const group = within(dialog).getByRole('group', { name: 'Autosave' });
    expect(
      within(group)
        .getAllByRole('button')
        .find(button => button.getAttribute('aria-pressed') === 'true')
        ?.textContent?.trim()
    ).toBe('On');
  });

  it('stores the autosave flag through update_settings and keeps the stored theme', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });
    await waitFor(() => expect(selectedTheme()).toBe('Light'));

    await user.click(
      within(
        screen.getByRole('navigation', { name: 'Preferences pages' })
      ).getByRole('button', { name: 'Document' })
    );
    const group = within(dialog).getByRole('group', { name: 'Autosave' });
    await user.click(within(group).getByRole('button', { name: 'On' }));
    await user.click(footerButton(dialog, 'Save changes'));

    // The autosave write carries the theme the backend has stored right now, so the file is never
    // left half-written between the two commands; the theme write that follows is the one the
    // theme mechanism owns.
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: { ...FULL_DEFAULT_SETTINGS, theme: 'light', autosave: true }
      })
    );
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: { theme: 'light' }
      })
    );
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('keeps the dialog open with the error when the autosave write fails', async () => {
    bridge(async command => {
      if (command === 'get_settings') return { theme: 'light' };
      if (command === 'update_settings') throw 'the settings file is read-only';
      throw new Error(`no bridge for ${command}`);
    });
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });

    await user.click(
      within(
        screen.getByRole('navigation', { name: 'Preferences pages' })
      ).getByRole('button', { name: 'Document' })
    );
    const group = within(dialog).getByRole('group', { name: 'Autosave' });
    await user.click(within(group).getByRole('button', { name: 'On' }));
    await user.click(footerButton(dialog, 'Save changes'));

    expect(await screen.findByText(/read-only/)).toBeTruthy();
    expect(screen.queryByRole('dialog')).not.toBeNull();
  });

  // --- Language (145 T6, S18) --------------------------------------------------------------------

  /** The language segmented control on the Appearance page. */
  function languageGroup(dialog: HTMLElement): HTMLElement {
    return within(dialog).getByRole('group', { name: 'Interface language' });
  }

  it('offers the language selector on the Appearance page with the stored value', async () => {
    bridge(async command => {
      if (command === 'get_settings') {
        return { theme: 'light', language: 'es' };
      }
      throw new Error(`no bridge for ${command}`);
    });
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });

    const group = languageGroup(dialog);
    const labels = within(group)
      .getAllByRole('button')
      .map(button => button.textContent?.trim());
    expect(labels).toEqual(['English', 'Español']);
    await waitFor(() =>
      expect(
        within(group)
          .getAllByRole('button')
          .find(button => button.getAttribute('aria-pressed') === 'true')
          ?.textContent?.trim()
      ).toBe('Español')
    );
  });

  it('starts the language on English when the stored file names none', async () => {
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });

    const group = languageGroup(dialog);
    expect(
      within(group)
        .getAllByRole('button')
        .find(button => button.getAttribute('aria-pressed') === 'true')
        ?.textContent?.trim()
    ).toBe('English');
  });

  it('stores the chosen language through update_settings', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });

    await user.click(
      within(languageGroup(dialog)).getByRole('button', { name: 'Español' })
    );
    await user.click(footerButton(dialog, 'Save changes'));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: { ...FULL_DEFAULT_SETTINGS, theme: 'light', language: 'es' }
      })
    );
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  // --- Dismissal --------------------------------------------------------------------------------

  it('closes on Escape without writing', async () => {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    await waitFor(() => expect(selectedTheme()).toBe('Light'));

    await user.click(
      within(themeGroup()).getByRole('button', { name: 'Dark' })
    );
    await user.keyboard('{Escape}');

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(workbenchState.settingsOpen).toBe(false);
    expect(invokeMock).not.toHaveBeenCalledWith(
      'update_settings',
      expect.anything()
    );
    expect(document.documentElement.dataset.theme).toBe('light');
  });

  // --- Preserved behaviour ----------------------------------------------------------------------

  it('keeps closing on a backdrop click', async () => {
    const user = userEvent.setup();
    const { container } = render(SettingsDialog);
    openSettings();
    await screen.findByRole('dialog', { name: 'Preferences' });

    const backdrop = container.firstElementChild as HTMLElement;
    expect(backdrop).toBeTruthy();
    await user.click(backdrop);

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(invokeMock).not.toHaveBeenCalledWith(
      'update_settings',
      expect.anything()
    );
  });

  // --- View page (145 T6, S16 + S17) ------------------------------------------------------------

  /** Open the dialog and switch to the View page. */
  async function openViewPage() {
    const user = userEvent.setup();
    render(SettingsDialog);
    openSettings();
    const dialog = await screen.findByRole('dialog', { name: 'Preferences' });
    await user.click(
      within(
        screen.getByRole('navigation', { name: 'Preferences pages' })
      ).getByRole('button', { name: 'View' })
    );
    return { user, dialog };
  }

  it('shows the grid, snap, workspace and unit settings with the stored values', async () => {
    bridge(async command => {
      if (command === 'get_settings') {
        return {
          theme: 'light',
          gridX: 0.5,
          gridY: 2,
          snapMax: 0.05,
          workspace: 'A4',
          units: 'in',
          unitsPrecision: 3
        };
      }
      throw new Error(`no bridge for ${command}`);
    });
    const { dialog } = await openViewPage();

    expect(dialog.textContent).toContain('Grid X step (mm)');
    expect(dialog.textContent).toContain('Grid Y step (mm)');
    expect(dialog.textContent).toContain('Snap distance (mm)');
    expect(dialog.textContent).toContain('Workspace page');
    expect(dialog.textContent).toContain('Coordinate units');
    expect(dialog.textContent).toContain('Unit decimals');

    const gridX = within(dialog).getByRole('spinbutton', {
      name: 'Grid X step (mm)'
    }) as HTMLInputElement;
    expect(gridX.value).toBe('0.5');
    const units = within(dialog).getByRole('group', {
      name: 'Coordinate units'
    });
    expect(
      within(units)
        .getAllByRole('button')
        .find(button => button.getAttribute('aria-pressed') === 'true')
        ?.textContent?.trim()
    ).toBe('Inches');
    const workspace = within(dialog).getByRole('group', {
      name: 'Workspace page'
    });
    expect(
      within(workspace)
        .getAllByRole('button')
        .find(button => button.getAttribute('aria-pressed') === 'true')
        ?.textContent?.trim()
    ).toBe('A4');
  });

  it('starts the View page on the built-in defaults when the stored file names none', async () => {
    const { dialog } = await openViewPage();

    const gridX = within(dialog).getByRole('spinbutton', {
      name: 'Grid X step (mm)'
    }) as HTMLInputElement;
    expect(gridX.value).toBe('1');
    const units = within(dialog).getByRole('group', {
      name: 'Coordinate units'
    });
    expect(
      within(units)
        .getAllByRole('button')
        .find(button => button.getAttribute('aria-pressed') === 'true')
        ?.textContent?.trim()
    ).toBe('Millimetres');
    const workspace = within(dialog).getByRole('group', {
      name: 'Workspace page'
    });
    expect(
      within(workspace)
        .getAllByRole('button')
        .find(button => button.getAttribute('aria-pressed') === 'true')
        ?.textContent?.trim()
    ).toBe('Off');
  });

  it('writes the grid, snap, workspace and units through update_settings and installs them', async () => {
    bridge(async (command, args) => {
      if (command === 'get_settings') {
        return {
          theme: 'light',
          gridX: 0.5,
          gridY: 2,
          snapMax: 0.05,
          workspace: 'A4',
          units: 'in',
          unitsPrecision: 3
        };
      }
      if (command === 'update_settings') {
        return (args as { settings?: unknown })?.settings;
      }
      throw new Error(`no bridge for ${command}`);
    });
    const { user, dialog } = await openViewPage();

    await user.click(footerButton(dialog, 'Save changes'));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: {
          theme: 'light',
          autosave: false,
          gridX: 0.5,
          gridY: 2,
          snapMax: 0.05,
          workspace: 'A4',
          units: 'in',
          unitsPrecision: 3,
          // The stored file names no language, so the write carries the built-in English (S18).
          language: 'en'
        }
      })
    );
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    // The stored readouts are installed in the store: the HUD and the status bar read them without
    // opening the dialog again.
    expect(workbenchState.displaySettings).toEqual({
      gridX: 0.5,
      gridY: 2,
      snapMax: 0.05,
      workspace: 'A4',
      units: 'in',
      unitsPrecision: 3,
      // The stored file names no language, so the effective value is the built-in English (S18).
      language: 'en'
    });
  });

  it('edits a grid step and saves the parsed number', async () => {
    const { user, dialog } = await openViewPage();

    const gridX = within(dialog).getByRole('spinbutton', {
      name: 'Grid X step (mm)'
    }) as HTMLInputElement;
    await user.clear(gridX);
    await user.type(gridX, '0.25');
    await user.click(footerButton(dialog, 'Save changes'));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: { ...FULL_DEFAULT_SETTINGS, theme: 'light', gridX: 0.25 }
      })
    );
  });

  // 147 T2 (S4): the linked grid axes. While the link is on, typing X copies its value to Y, so
  // the two axes are edited in one move; typing Y changes Y only and leaves X as it is. The link
  // is a dialog convenience, not a stored setting: it starts off and is never written to the file.
  it('copies the typed X step into Y while the grid link is on', async () => {
    bridge(async (command, args) => {
      if (command === 'get_settings') return { theme: 'light' };
      if (command === 'update_settings') {
        return (args as { settings?: unknown })?.settings;
      }
      throw new Error(`no bridge for ${command}`);
    });
    const { user, dialog } = await openViewPage();

    const link = within(dialog).getByRole('group', { name: 'Link grid axes' });
    await user.click(within(link).getByRole('button', { name: 'On' }));

    const gridX = within(dialog).getByRole('spinbutton', {
      name: 'Grid X step (mm)'
    }) as HTMLInputElement;
    await user.clear(gridX);
    await user.type(gridX, '0.25');

    const gridY = within(dialog).getByRole('spinbutton', {
      name: 'Grid Y step (mm)'
    }) as HTMLInputElement;
    expect(gridY.value).toBe('0.25');

    await user.click(footerButton(dialog, 'Save changes'));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: {
          ...FULL_DEFAULT_SETTINGS,
          theme: 'light',
          gridX: 0.25,
          gridY: 0.25
        }
      })
    );
  });

  it('leaves the X step unchanged when Y is typed while the link is on', async () => {
    bridge(async (command, args) => {
      if (command === 'get_settings') return { theme: 'light' };
      if (command === 'update_settings') {
        return (args as { settings?: unknown })?.settings;
      }
      throw new Error(`no bridge for ${command}`);
    });
    const { user, dialog } = await openViewPage();

    const link = within(dialog).getByRole('group', { name: 'Link grid axes' });
    await user.click(within(link).getByRole('button', { name: 'On' }));

    const gridY = within(dialog).getByRole('spinbutton', {
      name: 'Grid Y step (mm)'
    }) as HTMLInputElement;
    await user.clear(gridY);
    await user.type(gridY, '2');

    // Typing Y is a Y-only edit even with the link on: the copy runs one way, X → Y.
    const gridX = within(dialog).getByRole('spinbutton', {
      name: 'Grid X step (mm)'
    }) as HTMLInputElement;
    expect(gridX.value).toBe('1');
  });

  it('keeps the dialog open with an error and writes nothing when a number is not a number', async () => {
    const { user, dialog } = await openViewPage();

    const gridX = within(dialog).getByRole('spinbutton', {
      name: 'Grid X step (mm)'
    }) as HTMLInputElement;
    // A number field yields an empty value for text the browser rejects: blank is not zero.
    await user.clear(gridX);
    await user.type(gridX, 'wide');
    await user.click(footerButton(dialog, 'Save changes'));

    expect(
      await screen.findByText('Grid X step must be a number.')
    ).toBeTruthy();
    expect(screen.queryByRole('dialog')).not.toBeNull();
    expect(invokeMock).not.toHaveBeenCalledWith(
      'update_settings',
      expect.anything()
    );
  });
});
