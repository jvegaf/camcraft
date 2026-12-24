import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  closeAbout,
  closeBugReport,
  closeCalculators,
  closeSimulation,
  setDocument,
  setStatus,
  setViewportZoom,
  workbenchState
} from '../workbench/workbench.svelte';
import { workbenchView } from '../workbench/workbenchView.svelte';
import { registerBoardViewSurface } from './boardViewCommands';
import RibbonToolbar from './RibbonToolbar.svelte';

// Organism contract (124 T3 + T4, S1 + S2 + S3 + S5 + S6 + S7). Reference:
// `design/ribbon-toolbar/02-tabbed-ribbon.html` — a 32px tab strip over the command band, with
// the collapsed 34px row swapping the labelled commands for the same commands at mini size.
//
// The file actions still call the page handlers; the theme action applies *and persists* the theme
// through the shared mechanism (`src/lib/ds/theme.ts`, `update_settings`), so opening Settings after
// a toggle never reverts the visible theme. The tab strip is data: only the populated `Home` tab is
// rendered, because an empty tab is the affordance lie S7 forbids.
const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

const resetTheme = () => document.documentElement.removeAttribute('data-theme');

describe('RibbonToolbar', () => {
  beforeEach(() => {
    resetTheme();
    setDocument(null);
    setStatus('Ready', 'ok');
    invokeMock.mockReset();
    // The backend echoes what it stored, exactly like `update_settings_impl` does.
    invokeMock.mockImplementation(
      (command: string, args?: { settings?: { theme: string } }) =>
        command === 'update_settings'
          ? Promise.resolve({ theme: args?.settings?.theme })
          : Promise.reject(new Error(`no bridge for ${command}`))
    );
  });
  afterEach(resetTheme);

  it('renders the file actions as named icon actions that still call their handlers', async () => {
    const user = userEvent.setup();
    const onNew = vi.fn();
    const onOpen = vi.fn();
    const onSave = vi.fn();
    const onSaveAs = vi.fn();
    render(RibbonToolbar, { onNew, onOpen, onSave, onSaveAs });

    const actions = [
      ['New', onNew],
      ['Open', onOpen],
      ['Save', onSave],
      ['Save as', onSaveAs]
    ] as const;

    for (const [name, handler] of actions) {
      const button = screen.getByRole('button', { name });
      expect(button.querySelector('svg'), `${name} has no icon`).not.toBeNull();
      await user.click(button);
      expect(handler).toHaveBeenCalledTimes(1);
    }
  });

  it('gives Save and Save as their own glyphs', () => {
    render(RibbonToolbar, { onSave: vi.fn(), onSaveAs: vi.fn() });

    const glyphOf = (name: string) =>
      screen.getByRole('button', { name }).querySelector('svg');

    // 095 T5 (L8d): both actions import the same file, so they must not look identical.
    expect(glyphOf('Save')?.getAttribute('data-icon')).toBe('save');
    expect(glyphOf('Save as')?.getAttribute('data-icon')).toBe('save-as');
  });

  it('omits Save as on a page that has no such handler', () => {
    render(RibbonToolbar, { onNew: vi.fn(), onOpen: vi.fn(), onSave: vi.fn() });

    expect(screen.queryByRole('button', { name: 'Save as' })).toBeNull();
    // The actions the start screen does pass keep rendering.
    expect(screen.getByRole('button', { name: 'New' })).toBeTruthy();
  });

  it('renders the populated Home and View tabs and marks Home selected', () => {
    render(RibbonToolbar, {});

    const tablist = screen.getByRole('tablist');
    const tabs = within(tablist).getAllByRole('tab');
    expect(tabs.map(tab => tab.textContent)).toEqual(['Home', 'View']);
    expect(tabs[0].getAttribute('aria-selected')).toBe('true');
    expect(tabs[1].getAttribute('aria-selected')).toBe('false');
    // `Board` is structure in the artboard, not commands the app can back yet (L3).
    expect(screen.queryByRole('tab', { name: 'Board' })).toBeNull();
  });

  it('renders the band groups by their accessible labels', () => {
    render(RibbonToolbar, {});

    const band = screen.getByRole('tabpanel', { name: 'Home commands' });
    expect(
      within(band)
        .getAllByRole('group')
        .map(group => group.getAttribute('aria-label'))
    ).toEqual(['File', 'Board', 'Job', 'App']);
    const file = screen.getByRole('group', { name: 'File' });
    const job = screen.getByRole('group', { name: 'Job' });
    expect(within(file).getByRole('button', { name: 'New' })).toBeTruthy();
    expect(
      within(job).getByRole('button', { name: 'Generate plan' })
    ).toBeTruthy();
    const app = screen.getByRole('group', { name: 'App' });
    expect(within(app).getByRole('button', { name: 'Settings' })).toBeTruthy();
  });

  // 149 T1 (S1 · G-UI-22): the Calculators row of the command surface, in the App group beside the
  // other windows. It opens the dialog through the store, the way the code editor does.
  it('opens the calculators dialog from the App group', async () => {
    const user = userEvent.setup();
    closeCalculators();
    render(RibbonToolbar, {});

    const app = screen.getByRole('group', { name: 'App' });
    await user.click(within(app).getByRole('button', { name: 'Calculators' }));

    expect(workbenchState.calculatorsOpen).toBe(true);
    closeCalculators();
  });

  // 149 T2 (S2 · G-UI-18): the About row of the command surface, in the App group beside the
  // other windows. It opens the dialog through the store, like the calculators do.
  it('opens the about dialog from the App group', async () => {
    const user = userEvent.setup();
    closeAbout();
    render(RibbonToolbar, {});

    const app = screen.getByRole('group', { name: 'App' });
    await user.click(within(app).getByRole('button', { name: 'About' }));

    expect(workbenchState.aboutOpen).toBe(true);
    closeAbout();
  });

  // 149 T3 (S3 · G-UI-17): the Report a bug row of the command surface, in the App group beside
  // the other windows. It opens the dialog through the store, like About does.
  it('opens the bug report dialog from the App group', async () => {
    const user = userEvent.setup();
    closeBugReport();
    render(RibbonToolbar, {});

    const app = screen.getByRole('group', { name: 'App' });
    await user.click(within(app).getByRole('button', { name: 'Report a bug' }));

    expect(workbenchState.bugReportOpen).toBe(true);
    closeBugReport();
  });

  // 124 T5: the viewport tool rail is folded into the ribbon. `Open board sources`, Layers and
  // Origin land in a Board group between File and Job; only the folder action has a command behind
  // it, and it is the handler the page used to hand the rail.
  it('folds the rail into the Board group between File and Job', async () => {
    const user = userEvent.setup();
    const onImport = vi.fn();
    render(RibbonToolbar, { onImport });

    const board = screen.getByRole('group', { name: 'Board' });
    const buttons = within(board).getAllByRole('button');
    expect(buttons.map(button => button.getAttribute('aria-label'))).toEqual([
      'Open board sources',
      'Layers',
      'Origin',
      '2-Sided'
    ]);

    await user.click(
      within(board).getByRole('button', { name: 'Open board sources' })
    );
    expect(onImport).toHaveBeenCalledTimes(1);
  });

  it('omits Open board sources on a page that has no such handler', () => {
    render(RibbonToolbar, {});

    expect(
      screen.queryByRole('button', { name: 'Open board sources' })
    ).toBeNull();
    // The commands the Board group always shows keep rendering.
    expect(screen.getByRole('button', { name: 'Layers' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Origin' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '2-Sided' })).toBeTruthy();
  });

  // 154 T3 (S4, gap B3): Layers and Origin are real commands; they are dead only when there is no
  // document to configure, and then say why instead of claiming the tree or setup is not wired.
  it('disables Layers and Origin with a clear reason only when no document is open', async () => {
    const user = userEvent.setup();
    const onLayers = vi.fn();
    const onOrigin = vi.fn();
    const { rerender } = render(RibbonToolbar, { onLayers, onOrigin });

    const layers = screen.getByRole('button', { name: 'Layers' });
    expect((layers as HTMLButtonElement).disabled).toBe(true);
    expect(layers.textContent).toContain('— no document is open to configure.');

    const origin = screen.getByRole('button', { name: 'Origin' });
    expect((origin as HTMLButtonElement).disabled).toBe(true);
    expect(origin.textContent).toContain('— no document is open to configure.');

    setDocument({
      schema: 'camcraft.document',
      documentSchema: 'camcraft.document/1',
      dirty: false,
      path: '/tmp/board.cmc',
      layerCount: 2,
      toolpathCount: 0,
      boardWidthMm: 100,
      boardHeightMm: 50,
      boardThicknessMm: 1.6
    });
    await rerender({ onLayers, onOrigin });

    expect(
      (screen.getByRole('button', { name: 'Layers' }) as HTMLButtonElement)
        .disabled
    ).toBe(false);
    expect(
      (screen.getByRole('button', { name: 'Origin' }) as HTMLButtonElement)
        .disabled
    ).toBe(false);
    await user.click(screen.getByRole('button', { name: 'Layers' }));
    await user.click(screen.getByRole('button', { name: 'Origin' }));
    expect(onLayers).toHaveBeenCalledTimes(1);
    expect(onOrigin).toHaveBeenCalledTimes(1);

    await rerender({ collapsed: true, onLayers, onOrigin });
    const miniLayers = screen.getByRole('button', { name: 'Layers' });
    const miniOrigin = screen.getByRole('button', { name: 'Origin' });
    expect((miniLayers as HTMLButtonElement).disabled).toBe(false);
    expect((miniOrigin as HTMLButtonElement).disabled).toBe(false);
    await user.click(miniLayers);
    await user.click(miniOrigin);
    expect(onLayers).toHaveBeenCalledTimes(2);
    expect(onOrigin).toHaveBeenCalledTimes(2);
  });

  // 154 T6 (S6, gap B5): 2-Sided opens the alignment-frame / X-reflection dialog; like Layers and
  // Origin it is dead only without a document, in both ribbon states, and says why.
  it('enables 2-Sided with a document and disables it with a reason without one', async () => {
    const user = userEvent.setup();
    const onTwoSided = vi.fn();
    const { rerender } = render(RibbonToolbar, { onTwoSided });

    const twoSided = screen.getByRole('button', { name: '2-Sided' });
    expect((twoSided as HTMLButtonElement).disabled).toBe(true);
    expect(twoSided.textContent).toContain(
      '— no document is open to configure.'
    );

    setDocument({
      schema: 'camcraft.document',
      documentSchema: 'camcraft.document/1',
      dirty: false,
      path: '/tmp/board.cmc',
      layerCount: 2,
      toolpathCount: 0,
      boardWidthMm: 100,
      boardHeightMm: 50,
      boardThicknessMm: 1.6
    });
    await rerender({ onTwoSided });

    expect(
      (screen.getByRole('button', { name: '2-Sided' }) as HTMLButtonElement)
        .disabled
    ).toBe(false);
    await user.click(screen.getByRole('button', { name: '2-Sided' }));
    expect(onTwoSided).toHaveBeenCalledTimes(1);

    await rerender({ collapsed: true, onTwoSided });
    const mini = screen.getByRole('button', { name: '2-Sided' });
    expect((mini as HTMLButtonElement).disabled).toBe(false);
    await user.click(mini);
    expect(onTwoSided).toHaveBeenCalledTimes(2);

    setDocument(null);
    await rerender({ collapsed: true, onTwoSided });
    const miniDisabled = screen.getByRole('button', { name: '2-Sided' });
    expect((miniDisabled as HTMLButtonElement).disabled).toBe(true);
    expect(miniDisabled.textContent).toContain(
      '— no document is open to configure.'
    );
  });

  it('renders Generate plan disabled with its reason when the document has no toolpath', () => {
    render(RibbonToolbar, {});

    const button = screen.getByRole('button', { name: 'Generate plan' });
    expect((button as HTMLButtonElement).disabled).toBe(true);
    expect(button.textContent).toContain('— no toolpath to plan yet');

    setDocument({
      schema: 'camcraft.document',
      documentSchema: 'camcraft.document/1',
      dirty: false,
      path: '/tmp/board.cmc',
      layerCount: 2,
      toolpathCount: 0,
      boardWidthMm: 100,
      boardHeightMm: 50,
      boardThicknessMm: 1.6
    });
    expect((button as HTMLButtonElement).disabled).toBe(true);
    expect(button.textContent).toContain('— no toolpath to plan yet');
  });

  // 154 T4 (S2, gap B1): with a toolpath in the document, `Generate plan` reaches the page's
  // `onGeneratePlan` handler in both the band and the collapsed mini row.
  it('enables Generate plan when the document has toolpaths and calls onGeneratePlan', async () => {
    const user = userEvent.setup();
    const onGeneratePlan = vi.fn();
    setDocument({
      schema: 'camcraft.document',
      documentSchema: 'camcraft.document/1',
      dirty: false,
      path: '/tmp/board.cmc',
      layerCount: 2,
      toolpathCount: 1,
      boardWidthMm: 100,
      boardHeightMm: 50,
      boardThicknessMm: 1.6
    });
    const { rerender } = render(RibbonToolbar, { onGeneratePlan });

    const button = screen.getByRole('button', { name: 'Generate plan' });
    expect((button as HTMLButtonElement).disabled).toBe(false);
    expect(button.getAttribute('title')).toBeNull();
    await user.click(button);
    expect(onGeneratePlan).toHaveBeenCalledTimes(1);

    await rerender({ collapsed: true, onGeneratePlan });
    const mini = screen.getByRole('button', { name: 'Generate plan' });
    expect((mini as HTMLButtonElement).disabled).toBe(false);
    await user.click(mini);
    expect(onGeneratePlan).toHaveBeenCalledTimes(2);
  });

  // 129 T6 (S4 + S9): `Export G-code` is the Job command that reaches `cam_program_write` through
  // the page's dialogs. It is enabled because the command behind it exists; the refusal rules
  // (`no_toolpaths`, `post_not_selected`) are the command's, not this button's.
  it('renders Export G-code in the Job group next to Generate plan and calls its handler', async () => {
    const user = userEvent.setup();
    const onExportGcode = vi.fn();
    render(RibbonToolbar, { onExportGcode });

    const job = screen.getByRole('group', { name: 'Job' });
    expect(
      within(job)
        .getAllByRole('button')
        .map(button => button.getAttribute('aria-label'))
    ).toEqual(['Generate plan', 'Export G-code']);

    const button = within(job).getByRole('button', { name: 'Export G-code' });
    expect((button as HTMLButtonElement).disabled).toBe(false);
    await user.click(button);
    expect(onExportGcode).toHaveBeenCalledTimes(1);
  });

  // 129 T6 (S4 + S9): two commands of the same band group must not look identical. The `Job` group
  // is where the collapsed row drops both labels and leaves only the glyphs side by side, so the
  // export command gets a save-to-file drawing of its own instead of the run arrow of `Generate
  // plan` — a different drawing, not the same shape relabelled.
  it('draws Generate plan and Export G-code as two different glyphs', () => {
    render(RibbonToolbar, { onExportGcode: vi.fn() });

    const buttonOf = (name: string) => screen.getByRole('button', { name });

    expect(
      buttonOf('Generate plan').querySelector('svg')?.getAttribute('data-icon')
    ).toBe('arrow-right');
    expect(
      buttonOf('Export G-code').querySelector('svg')?.getAttribute('data-icon')
    ).toBe('export-file');

    const drawn = (name: string) =>
      Array.from(buttonOf(name).querySelectorAll('path, circle, rect')).map(
        shape => shape.getAttribute('d') ?? shape.tagName
      );

    expect(drawn('Generate plan').length).toBeGreaterThan(0);
    expect(drawn('Export G-code').length).toBeGreaterThan(0);
    expect(drawn('Generate plan')).not.toEqual(drawn('Export G-code'));
  });

  it('omits Export G-code on a page that has no such handler', () => {
    render(RibbonToolbar, { onSettings: vi.fn() });

    expect(screen.queryByRole('button', { name: 'Export G-code' })).toBeNull();
    // The Job group keeps its own command.
    expect(screen.getByRole('button', { name: 'Generate plan' })).toBeTruthy();
  });

  // 129 T6: the collapsed row is the state that drops the visible labels, so a dead command there
  // has nothing but its glyph to be judged by. The guard is the handler, not the collapse state.
  it('omits Export G-code from the collapsed row on a page that has no such handler', () => {
    render(RibbonToolbar, { collapsed: true, onSettings: vi.fn() });

    const row = screen.getByRole('group', {
      name: 'Home commands, collapsed'
    });
    expect(
      within(row).queryByRole('button', { name: 'Export G-code' })
    ).toBeNull();
    // The Job group's own command stays reachable in the collapsed row.
    expect(
      within(row).getByRole('button', { name: 'Generate plan' })
    ).toBeTruthy();
  });

  // 148 T1 (S1 · G-EXP-02): the document export is a File action like Save as — the drawing goes
  // out the way the document went in — and its command reaches the page's handler, the one that
  // opens the save dialog and drives `document_export_write`.
  it('renders Export DXF in the File group next to Save as and calls its handler', async () => {
    const user = userEvent.setup();
    const onExportDocument = vi.fn();
    render(RibbonToolbar, { onSaveAs: vi.fn(), onExportDocument });

    const file = screen.getByRole('group', { name: 'File' });
    expect(
      within(file)
        .getAllByRole('button')
        .map(button => button.getAttribute('aria-label'))
    ).toEqual(['New', 'Open', 'Save', 'Save as', 'Export DXF']);

    const button = within(file).getByRole('button', { name: 'Export DXF' });
    expect((button as HTMLButtonElement).disabled).toBe(false);
    await user.click(button);
    expect(onExportDocument).toHaveBeenCalledTimes(1);
  });

  // 148 T7 (S13 · G-UI-01): a G-code program is opened as a job, not as a document: the action
  // reads it through the reader and shows its summary in the code editor window, so it sits
  // beside `Open` in the File group and reaches the page's handler.
  it('renders Open G-Code in the File group next to Open and calls its handler', async () => {
    const user = userEvent.setup();
    const onOpenGcode = vi.fn();
    render(RibbonToolbar, { onOpenGcode });

    const file = screen.getByRole('group', { name: 'File' });
    expect(
      within(file)
        .getAllByRole('button')
        .map(button => button.getAttribute('aria-label'))
    ).toEqual(['New', 'Open', 'Open G-Code', 'Save']);

    const button = within(file).getByRole('button', { name: 'Open G-Code' });
    expect((button as HTMLButtonElement).disabled).toBe(false);
    await user.click(button);
    expect(onOpenGcode).toHaveBeenCalledTimes(1);
  });

  // 148 T2 (S3 · G-EXP-04): the print is a File action like the document export — one save dialog,
  // one command — so it rides the same group and reaches the page's handler the same way.
  it('renders Print (PDF) in the File group next to Export DXF and calls its handler', async () => {
    const user = userEvent.setup();
    const onPrintPdf = vi.fn();
    render(RibbonToolbar, {
      onSaveAs: vi.fn(),
      onExportDocument: vi.fn(),
      onPrintPdf
    });

    const file = screen.getByRole('group', { name: 'File' });
    expect(
      within(file)
        .getAllByRole('button')
        .map(button => button.getAttribute('aria-label'))
    ).toEqual(['New', 'Open', 'Save', 'Save as', 'Export DXF', 'Print (PDF)']);

    const button = within(file).getByRole('button', { name: 'Print (PDF)' });
    expect((button as HTMLButtonElement).disabled).toBe(false);
    await user.click(button);
    expect(onPrintPdf).toHaveBeenCalledTimes(1);
  });

  it('renders Print (PDF) in the collapsed mini row when a handler is provided', async () => {
    const user = userEvent.setup();
    const onPrintPdf = vi.fn();
    render(RibbonToolbar, {
      collapsed: true,
      onPrintPdf
    });

    const row = screen.getByRole('group', { name: 'Home commands, collapsed' });
    const button = within(row).getByRole('button', { name: 'Print (PDF)' });
    expect(button.querySelector('svg')).not.toBeNull();
    await user.click(button);
    expect(onPrintPdf).toHaveBeenCalledTimes(1);
  });

  it('omits Print (PDF) on a page that has no such handler', () => {
    render(RibbonToolbar, { onSave: vi.fn(), onSaveAs: vi.fn() });

    expect(screen.queryByRole('button', { name: 'Print (PDF)' })).toBeNull();
    // The File group's own commands keep rendering.
    expect(screen.getByRole('button', { name: 'Save as' })).toBeTruthy();
  });

  // The collapsed row keeps the same command set as the band (124 T6, S2), so the new File command
  // is in both states, glyph and all.
  it('renders Export DXF in the collapsed mini row when a handler is provided', async () => {
    const user = userEvent.setup();
    const onExportDocument = vi.fn();
    render(RibbonToolbar, { collapsed: true, onExportDocument });

    const row = screen.getByRole('group', { name: 'Home commands, collapsed' });
    const button = within(row).getByRole('button', { name: 'Export DXF' });
    expect(button.querySelector('svg')).not.toBeNull();
    await user.click(button);
    expect(onExportDocument).toHaveBeenCalledTimes(1);
  });

  it('omits Export DXF on a page that has no such handler', () => {
    render(RibbonToolbar, { onSave: vi.fn(), onSaveAs: vi.fn() });

    expect(screen.queryByRole('button', { name: 'Export DXF' })).toBeNull();
    // The File group's own commands keep rendering.
    expect(screen.getByRole('button', { name: 'Save as' })).toBeTruthy();
  });

  // 095 T5 follow-up: the bar passes no query handler, so the search renders the artboard
  // placeholder in an honest disabled state instead of accepting text nobody consumes.
  it('renders the command search with the artboard placeholder', () => {
    render(RibbonToolbar, {});

    const landmark = screen.getByRole('search');
    expect(landmark.getAttribute('aria-label')).toBe('Search command');

    const field = screen.getByRole('searchbox') as HTMLInputElement;
    expect(field.getAttribute('placeholder')).toBe(
      'Search command, layer or operation…'
    );
    expect(field.disabled).toBe(true);
    expect(landmark.textContent).toMatch(/not available yet/);
  });

  it('flips data-theme on the document element from the theme action', async () => {
    const user = userEvent.setup();
    render(RibbonToolbar, {});

    const toggle = screen.getByRole('button', { name: 'Theme' });

    expect(document.documentElement.dataset.theme).toBeUndefined();
    await user.click(toggle);
    expect(document.documentElement.dataset.theme).toBe('light');
    await user.click(toggle);
    expect(document.documentElement.dataset.theme).toBe('dark');
  });

  // The regression the independent verification found: a toggle that only flips the attribute is
  // lost as soon as a surface reads the stored preference (the Settings dialog does).
  it('persists the theme it applies through the settings command', async () => {
    const user = userEvent.setup();
    render(RibbonToolbar, {});

    await user.click(screen.getByRole('button', { name: 'Theme' }));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('update_settings', {
        settings: { theme: 'light' }
      })
    );
    expect(document.documentElement.dataset.theme).toBe('light');
  });

  // Two rapid clicks used to overlap two writes, so the display was decided by whichever promise
  // resolved last. They are serialized now: the second write does not even start until the first
  // settles, and the stored preference follows the clicks.
  it('stores two rapid toggles in click order', async () => {
    const user = userEvent.setup();
    const pending: Array<() => void> = [];
    invokeMock.mockImplementation(
      (_command: string, args?: { settings?: { theme: string } }) =>
        new Promise(resolve =>
          pending.push(() => resolve({ theme: args?.settings?.theme }))
        )
    );
    render(RibbonToolbar, {});

    const toggle = screen.getByRole('button', { name: 'Theme' });
    await user.click(toggle);
    await user.click(toggle);

    // Only the first write is in flight; a racing second one would already be here.
    await waitFor(() => expect(pending).toHaveLength(1));
    pending[0]();

    await waitFor(() => expect(pending).toHaveLength(2));
    pending[1]();

    await waitFor(() => expect(invokeMock).toHaveBeenCalledTimes(2));
    expect(invokeMock).toHaveBeenNthCalledWith(1, 'update_settings', {
      settings: { theme: 'light' }
    });
    expect(invokeMock).toHaveBeenNthCalledWith(2, 'update_settings', {
      settings: { theme: 'dark' }
    });
    await waitFor(() =>
      expect(document.documentElement.dataset.theme).toBe('dark')
    );
  });

  // A write the backend refused leaves nothing to restore from the click itself, so the bar goes
  // back to the preference the backend confirmed and says so on the status line.
  it('reports a failed theme write and restores the stored theme', async () => {
    const user = userEvent.setup();
    // The failure depends on the value written, so the test does not depend on which write runs first;
    // `get_settings` reports what the backend really kept, which is where the bar rolls back to.
    const persisted = { theme: 'dark' };
    invokeMock.mockImplementation(
      (command: string, args?: { settings?: { theme: string } }) => {
        if (command === 'get_settings') return Promise.resolve(persisted);
        const theme = args?.settings?.theme ?? '';
        if (theme === 'dark') {
          return Promise.reject(new Error('permission denied'));
        }
        persisted.theme = theme;
        return Promise.resolve({ theme });
      }
    );
    render(RibbonToolbar, {});

    const toggle = screen.getByRole('button', { name: 'Theme' });
    await user.click(toggle);
    await waitFor(() =>
      expect(document.documentElement.dataset.theme).toBe('light')
    );

    await user.click(toggle);

    await waitFor(() =>
      expect(workbenchState.statusMessage).toBe(
        'Error: could not save the theme (Error: permission denied)'
      )
    );
    expect(workbenchState.statusKind).toBe('error');
    expect(document.documentElement.dataset.theme).toBe('light');
  });

  // 124 T7: the passive layout pill was decoration with no command behind it, so it is gone. The
  // settings action is no longer an icon button in the tab strip: it is a labelled command of its
  // own `App` band group.
  it('drops the layout pill and hosts settings in the App band group', async () => {
    const user = userEvent.setup();
    const onSettings = vi.fn();
    render(RibbonToolbar, { onSettings });

    expect(screen.queryByLabelText('Floating layout')).toBeNull();
    const band = screen.getByRole('tabpanel', { name: 'Home commands' });
    expect(band.textContent).not.toContain('Floating');

    const app = within(band).getByRole('group', { name: 'App' });
    const settings = within(app).getByRole('button', { name: 'Settings' });
    expect(settings.textContent).toContain('Settings');
    await user.click(settings);
    expect(onSettings).toHaveBeenCalledTimes(1);
  });

  // 041 T2 (S2): the tool library is its own window, reachable from the ribbon through its own
  // icon in the same App group as Settings. A caller with no handler gets no dead button (same as
  // Save as / Open board sources).
  it('renders a Tool library command in the App group when a handler is provided', async () => {
    const user = userEvent.setup();
    const onToolLibrary = vi.fn();
    render(RibbonToolbar, { onToolLibrary });

    const app = screen.getByRole('group', { name: 'App' });
    const button = within(app).getByRole('button', { name: 'Tool library' });
    expect(button.querySelector('svg')?.getAttribute('data-icon')).toBe(
      'tool-library'
    );
    await user.click(button);
    expect(onToolLibrary).toHaveBeenCalledTimes(1);
  });

  it('omits Tool library on a page that has no such handler', () => {
    render(RibbonToolbar, { onSettings: vi.fn() });

    expect(screen.queryByRole('button', { name: 'Tool library' })).toBeNull();
    // The App group keeps rendering its other commands.
    expect(screen.getByRole('button', { name: 'Settings' })).toBeTruthy();
  });

  it('renders the Tool library command in the collapsed mini row when a handler is provided', async () => {
    const user = userEvent.setup();
    const onToolLibrary = vi.fn();
    render(RibbonToolbar, { collapsed: true, onToolLibrary });

    const row = screen.getByRole('group', {
      name: 'Home commands, collapsed'
    });
    const button = within(row).getByRole('button', { name: 'Tool library' });
    expect(button.querySelector('svg')?.getAttribute('data-icon')).toBe(
      'tool-library'
    );
    await user.click(button);
    expect(onToolLibrary).toHaveBeenCalledTimes(1);
  });

  it('omits Tool library from the collapsed mini row on a page that has no such handler', () => {
    render(RibbonToolbar, { collapsed: true, onSettings: vi.fn() });

    const row = screen.getByRole('group', {
      name: 'Home commands, collapsed'
    });
    expect(
      within(row).queryByRole('button', { name: 'Tool library' })
    ).toBeNull();
  });

  it('renders no collapse control when the page passes no handler', () => {
    render(RibbonToolbar, {});

    expect(
      screen.queryByRole('button', { name: 'Collapse ribbon' })
    ).toBeNull();
    expect(screen.queryByRole('button', { name: 'Expand ribbon' })).toBeNull();
  });

  it('flips the collapse control and swaps the commands to mini size', async () => {
    const user = userEvent.setup();
    const ontogglecollapse = vi.fn();
    const { rerender } = render(RibbonToolbar, {
      collapsed: false,
      ontogglecollapse
    });

    const collapse = screen.getByRole('button', { name: 'Collapse ribbon' });
    expect(collapse.getAttribute('aria-expanded')).toBe('true');
    await user.click(collapse);
    expect(ontogglecollapse).toHaveBeenCalledTimes(1);

    await rerender({ collapsed: true, ontogglecollapse });

    const expand = screen.getByRole('button', { name: 'Expand ribbon' });
    expect(expand.getAttribute('aria-expanded')).toBe('false');
    // Same commands, same order; the mini size drops the visible label.
    expect(
      screen.getByRole('button', { name: 'New' }).textContent?.trim()
    ).toBe('');
    expect(
      screen.getByRole('button', { name: 'Generate plan' }).textContent
    ).toContain('— no toolpath to plan yet');
    expect(screen.queryByRole('group', { name: 'File' })).toBeNull();
  });

  // 124 T5: the mini row keeps the same commands in the same group order as the band. 129 T6 adds
  // `Export G-code` to that order, right after `Generate plan` in the Job group, 149 T1 adds
  // `Calculators` and 149 T2 `About` to the App group before `Settings`, and 149 T3 adds
  // `Report a bug` beside `About`.
  it('keeps the Board commands in the collapsed mini row', async () => {
    const user = userEvent.setup();
    const onImport = vi.fn();
    const onExportGcode = vi.fn();
    const onLayers = vi.fn();
    const onOrigin = vi.fn();
    const onTwoSided = vi.fn();
    render(RibbonToolbar, {
      collapsed: true,
      onImport,
      onExportGcode,
      onLayers,
      onOrigin,
      onTwoSided
    });

    const row = screen.getByRole('group', {
      name: 'Home commands, collapsed'
    });
    expect(
      within(row)
        .getAllByRole('button')
        .map(button => button.getAttribute('aria-label'))
    ).toEqual([
      'New',
      'Open',
      'Save',
      'Open board sources',
      'Layers',
      'Origin',
      '2-Sided',
      'Generate plan',
      'Export G-code',
      'Calculators',
      'About',
      'Report a bug',
      'Settings'
    ]);

    await user.click(
      within(row).getByRole('button', { name: 'Open board sources' })
    );
    expect(onImport).toHaveBeenCalledTimes(1);
    await user.click(
      within(row).getByRole('button', { name: 'Export G-code' })
    );
    expect(onExportGcode).toHaveBeenCalledTimes(1);
    expect(
      (within(row).getByRole('button', { name: 'Layers' }) as HTMLButtonElement)
        .disabled
    ).toBe(true);
    expect(
      within(row).getByRole('button', { name: 'Origin' }).textContent
    ).toContain('— no document is open to configure.');
  });

  // 145 T1 (S1 + S2 + S3): the `View` tab is where the three view commands live. The transform
  // belongs to `BoardCanvas`, so the band's presses are pinned against the command surface the
  // canvas registers; `boardViewCommands.test.ts` drives that surface through the real canvas.
  describe('View tab', () => {
    function surface() {
      return {
        fitToBoard: vi.fn(() => true),
        zoomByStep: vi.fn(() => true),
        centreOnPoint: vi.fn(() => true),
        // 148 T1 (S2): the capture command rides the same registration; the ribbon never captures.
        capturePng: vi.fn(() => null)
      };
    }

    afterEach(() => {
      registerBoardViewSurface(null);
      setViewportZoom(null);
    });

    // 154 T7 (S7, gap B6): Console rides the View tab beside Code editor, in both ribbon states,
    // and reaches the page's `onConsole` handler when a document is open.
    it('offers Console beside Code editor in the View tab and collapsed row', async () => {
      const user = userEvent.setup();
      const onConsole = vi.fn();
      const { rerender } = render(RibbonToolbar, { onConsole });

      await user.click(screen.getByRole('tab', { name: 'View' }));
      const code = screen.getByRole('group', { name: 'Code' });
      expect(
        within(code)
          .getAllByRole('button')
          .map(button => button.getAttribute('aria-label'))
      ).toEqual(['Code editor', 'Console']);
      const consoleButton = within(code).getByRole('button', {
        name: 'Console'
      });
      expect((consoleButton as HTMLButtonElement).disabled).toBe(true);
      expect(consoleButton.textContent).toContain(
        '— no document is open to configure.'
      );

      setDocument({
        schema: 'camcraft.document',
        documentSchema: 'camcraft.document/1',
        dirty: false,
        path: '/tmp/board.cmc',
        layerCount: 2,
        toolpathCount: 0,
        boardWidthMm: 100,
        boardHeightMm: 50,
        boardThicknessMm: 1.6
      });
      await rerender({ onConsole });
      expect(
        (screen.getByRole('button', { name: 'Console' }) as HTMLButtonElement)
          .disabled
      ).toBe(false);
      await user.click(screen.getByRole('button', { name: 'Console' }));
      expect(onConsole).toHaveBeenCalledTimes(1);

      await rerender({ collapsed: true, onConsole });
      await user.click(screen.getByRole('tab', { name: 'View' }));
      const mini = screen.getByRole('button', { name: 'Console' });
      expect((mini as HTMLButtonElement).disabled).toBe(false);
      await user.click(mini);
      expect(onConsole).toHaveBeenCalledTimes(2);
      setDocument(null);
    });

    it('opens the 3D simulation window from the View tab', async () => {
      const user = userEvent.setup();
      closeSimulation();
      render(RibbonToolbar, {});

      await user.click(screen.getByRole('tab', { name: 'View' }));
      await user.click(screen.getByRole('button', { name: '3D Area' }));

      expect(workbenchState.simulationOpen).toBe(true);
      closeSimulation();
    });

    it('renders the layer, panel and display groups of the band', async () => {
      const user = userEvent.setup();
      render(RibbonToolbar, {});

      await user.click(screen.getByRole('tab', { name: 'View' }));

      const labels = (group: string) =>
        within(screen.getByRole('group', { name: group }))
          .getAllByRole('button')
          .map(button => button.getAttribute('aria-label'));

      expect(labels('Layers')).toEqual(['Show all layers', 'Hide all layers']);
      expect(labels('Panels')).toEqual(['Toggle browser', 'Toggle inspector']);
      expect(labels('Display')).toEqual(['Toggle HUD', 'Toggle fullscreen']);

      // 145 T2 (S5 + S6): the chrome commands flip the presentation state the page renders, and
      // the bulk visibility commands need a document, so they are disabled with their reason here.
      workbenchView.hudVisible = true;
      workbenchView.browserVisible = true;
      workbenchView.inspectorVisible = true;
      await user.click(screen.getByRole('button', { name: 'Toggle HUD' }));
      await user.click(screen.getByRole('button', { name: 'Toggle browser' }));
      await user.click(
        screen.getByRole('button', { name: 'Toggle inspector' })
      );
      expect(workbenchView.hudVisible).toBe(false);
      expect(workbenchView.browserVisible).toBe(false);
      expect(workbenchView.inspectorVisible).toBe(false);
      expect(
        (
          screen.getByRole('button', {
            name: 'Show all layers'
          }) as HTMLButtonElement
        ).disabled
      ).toBe(true);
    });

    it('renders the View commands and reports each press to the canvas', async () => {
      const user = userEvent.setup();
      const commands = surface();
      registerBoardViewSurface(commands);
      setViewportZoom(8);
      render(RibbonToolbar, {});

      await user.click(screen.getByRole('tab', { name: 'View' }));

      const zoom = screen.getByRole('group', { name: 'Zoom' });
      expect(
        within(zoom)
          .getAllByRole('button')
          .map(button => button.getAttribute('aria-label'))
      ).toEqual(['Zoom fit', 'Zoom in', 'Zoom out']);

      await user.click(screen.getByRole('button', { name: 'Zoom fit' }));
      expect(commands.fitToBoard).toHaveBeenCalledTimes(1);
      await user.click(screen.getByRole('button', { name: 'Zoom in' }));
      expect(commands.zoomByStep).toHaveBeenLastCalledWith('in');
      await user.click(screen.getByRole('button', { name: 'Zoom out' }));
      expect(commands.zoomByStep).toHaveBeenLastCalledWith('out');

      await user.type(
        screen.getByRole('textbox', { name: 'Jump to location (x, y)' }),
        '(30, 40)'
      );
      await user.click(
        screen.getByRole('button', { name: 'Jump to location' })
      );
      expect(commands.centreOnPoint).toHaveBeenCalledWith(30, 40);
    });

    it('disables the zoom commands with their reason when no board is open', async () => {
      const user = userEvent.setup();
      setViewportZoom(null);
      render(RibbonToolbar, {});

      await user.click(screen.getByRole('tab', { name: 'View' }));

      for (const label of ['Zoom fit', 'Zoom in', 'Zoom out']) {
        const command = screen.getByRole('button', { name: label });
        expect((command as HTMLButtonElement).disabled, label).toBe(true);
        expect(command.textContent, label).toContain('— no board is open.');
      }
    });

    // 145 T3 (S9): the `Measure` command enters and leaves the two-click mode, and like every
    // command that acts on the canvas it is dead while no board is open.
    it('toggles Measure and disables it when no board is open', async () => {
      const user = userEvent.setup();
      setViewportZoom(8);
      const first = render(RibbonToolbar, {});

      await user.click(screen.getByRole('tab', { name: 'View' }));
      const measure = screen.getByRole('button', { name: 'Measure' });
      expect(measure.querySelector('svg')).not.toBeNull();

      await user.click(measure);
      expect(workbenchView.measuring).toBe(true);
      await user.click(measure);
      expect(workbenchView.measuring).toBe(false);
      expect(workbenchView.measureSegment).toBeNull();

      first.unmount();
      setViewportZoom(null);
      render(RibbonToolbar, {});
      await user.click(screen.getByRole('tab', { name: 'View' }));
      const withoutBoard = screen.getByRole('button', { name: 'Measure' });
      expect((withoutBoard as HTMLButtonElement).disabled).toBe(true);
      expect(withoutBoard.textContent).toContain('— no board is open.');
    });

    // 145 T8 (S20): the visible affordance of the entity delete. It is dead until a canvas click
    // has named an entity, and its press goes through the one registered command.
    it('offers Delete selection, dead until an entity is selected, and deletes through the command', async () => {
      const user = userEvent.setup();
      invokeMock.mockImplementation((command: string) => {
        if (command === 'geometry_delete') {
          return Promise.resolve({
            schema: 'cam-geometry@1',
            document: null,
            historyDepth: 1,
            canUndo: true,
            canRedo: false,
            createdEntities: [],
            removedEntities: ['c1']
          });
        }
        if (command === 'cam_context') {
          return Promise.resolve({ layers: [], toolpaths: [] });
        }
        return Promise.reject(new Error(`no bridge for ${command}`));
      });
      const first = render(RibbonToolbar, {});

      await user.click(screen.getByRole('tab', { name: 'View' }));
      const command = screen.getByRole('button', { name: 'Delete selection' });
      expect((command as HTMLButtonElement).disabled).toBe(true);

      workbenchView.entitySelection = { layerId: 'l1', entityId: 'c1' };
      await tick();
      expect((command as HTMLButtonElement).disabled).toBe(false);

      await user.click(command);
      await waitFor(() =>
        expect(
          invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_delete')
            .length
        ).toBe(1)
      );
      expect(
        invokeMock.mock.calls.find(([cmd]) => cmd === 'geometry_delete')?.[1]
      ).toEqual({
        request: { entityIds: ['c1'] }
      });
      expect(workbenchView.entitySelection).toBeNull();

      first.unmount();
      workbenchView.entitySelection = null;
    });

    // 148 T1 (S2 · G-EXP-03): `Save view` captures what the canvas shows right now. It acts on the
    // mounted canvas like the zoom commands, so it is dead without a board and says why.
    it('offers Save view in the Capture group and calls its handler', async () => {
      const user = userEvent.setup();
      const onSaveView = vi.fn();
      setViewportZoom(8);
      render(RibbonToolbar, { onSaveView });

      await user.click(screen.getByRole('tab', { name: 'View' }));

      const capture = screen.getByRole('group', { name: 'Capture' });
      const button = within(capture).getByRole('button', { name: 'Save view' });
      expect((button as HTMLButtonElement).disabled).toBe(false);
      await user.click(button);
      expect(onSaveView).toHaveBeenCalledTimes(1);
    });

    it('disables Save view with its reason when no board is open', async () => {
      const user = userEvent.setup();
      setViewportZoom(null);
      render(RibbonToolbar, { onSaveView: vi.fn() });

      await user.click(screen.getByRole('tab', { name: 'View' }));

      const button = screen.getByRole('button', { name: 'Save view' });
      expect((button as HTMLButtonElement).disabled).toBe(true);
      expect(button.textContent).toContain('— no board is open.');
    });

    it('keeps the View commands reachable in the collapsed row', async () => {
      const user = userEvent.setup();
      setViewportZoom(8);
      // 148 T1 (S2): `Save view` needs the page's handler like every other command that opens a
      // dialog, so the pin passes it to keep the whole set in view.
      render(RibbonToolbar, {
        collapsed: true,
        onSaveView: vi.fn(),
        ontogglecollapse: vi.fn()
      });

      await user.click(screen.getByRole('tab', { name: 'View' }));

      const row = screen.getByRole('group', {
        name: 'View commands, collapsed'
      });
      expect(
        within(row)
          .getAllByRole('button')
          .map(
            button => button.getAttribute('aria-label') ?? button.textContent
          )
      ).toEqual([
        'Zoom fit',
        'Zoom in',
        'Zoom out',
        'Jump to location',
        'Measure',
        'Delete selection',
        'Show all layers',
        'Hide all layers',
        'Toggle browser',
        'Toggle inspector',
        // O20, S15 (G-JOB-17): the `Toggle Code Editor` affordance the roadmap names.
        'Code editor',
        // S2 · G-DOC-11: the 3D preview of the simulated surface.
        '3D Area',
        'Toggle HUD',
        'Toggle fullscreen',
        // 148 T1 (S2): the view capture rides the View tab with the commands it acts beside.
        'Save view'
      ]);
      // The Home commands belong to the Home tab: collapsing does not merge the two bands.
      expect(
        screen.queryByRole('group', { name: 'Home commands, collapsed' })
      ).toBeNull();
    });
  });
});
