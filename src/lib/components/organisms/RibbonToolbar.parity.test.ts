// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { readFileSync } from 'node:fs';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { resolve } from 'node:path';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import process from 'node:process';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import WorkbenchPage from '../../../routes/workbench/+page.svelte';
import { setStatus, workbenchState } from '../workbench/workbench.svelte';
import RibbonToolbar from './RibbonToolbar.svelte';

// Regression pin for the four defects independent verification found in 124 T6 (S2 + S3 + S6 + S7).
// It keeps the tree-level properties under test, not the shapes they happened to have:
//   1. the two floating panels derive their height from `--ribbon-h`, never a hand-compensated
//      literal, so the collapsed ribbon moves them together with every other consumer;
//   2. collapsing the ribbon keeps the exact same command set in the same order, and the theme and
//      settings actions stay reachable;
//   3. exactly one command is the primary CAM action, and it is `Generate plan` in both states;
//   4. the single Home tab is a real, idempotent selection wired to the local active-tab state.
// The source-level assertions read the files that own geometry because jsdom does not resolve CSS
// custom properties: the pin has to see the expression the browser would evaluate.

const sourceOf = (path: string) =>
  readFileSync(resolve(process.cwd(), path), 'utf8');

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const resetTheme = () => document.documentElement.removeAttribute('data-theme');

const handlers = () => ({
  onNew: vi.fn(),
  onOpen: vi.fn(),
  onSave: vi.fn(),
  onSaveAs: vi.fn(),
  onImport: vi.fn(),
  onExportGcode: vi.fn(),
  // 148 T7 (S13): the G-code open rides both states like every other File action.
  onOpenGcode: vi.fn(),
  // 148 T1 (S1): the document export rides both states like every other File action.
  onExportDocument: vi.fn(),
  // 148 T2 (S3): the print rides both states too, as the File action it is.
  onPrintPdf: vi.fn(),
  onSettings: vi.fn(),
  onToolLibrary: vi.fn(),
  // 154 T3 (S4): the two wired Board commands ride both states like the folder action.
  onLayers: vi.fn(),
  onOrigin: vi.fn(),
  // 154 T6 (S6, gap B5): 2-Sided rides both states beside them.
  onTwoSided: vi.fn(),
  // 154 T7 (S7, gap B6): Console rides the View tab beside Code editor in both states.
  onConsole: vi.fn()
});

const commandLabels = (root: HTMLElement) =>
  within(root)
    .queryAllByRole('button')
    .map(button => button.getAttribute('aria-label'))
    .filter((label): label is string => label !== null);

describe('RibbonToolbar parity', () => {
  beforeEach(() => {
    resetTheme();
    setStatus('Ready', 'ok');
    workbenchState.recents = [];
    invokeMock.mockReset();
    invokeMock.mockImplementation(
      (command: string, args?: { settings?: { theme: string } }) => {
        if (command === 'update_settings') {
          return Promise.resolve({ theme: args?.settings?.theme });
        }
        if (command === 'document_status') {
          return Promise.resolve({
            schema: 'cam-document-status@1',
            documentSchema: 'camcraft.document/1',
            dirty: false,
            path: '/tmp/controller-board.cmc',
            layerCount: 4,
            toolpathCount: 3,
            boardWidthMm: 100,
            boardHeightMm: 80,
            boardThicknessMm: 1.6
          });
        }
        if (command === 'list_recents') return Promise.resolve([]);
        return Promise.reject(new Error(`no bridge for ${command}`));
      }
    );
  });

  // --- Defect 1: the panels never compensate the ribbon height by hand (S6) ---------------------

  it('derives both floating panels from --ribbon-h and reproduces the old 114px at 48px', () => {
    const topGap = 16;
    const bottomGap = 16;
    const status = 34;
    const ribbon = 112;
    const reservation = topGap + bottomGap + status;

    // The proof the old literal was the 48px ribbon plus this same reservation.
    expect(48 + reservation).toBe(114);
    expect(ribbon + reservation).toBe(178);

    for (const path of [
      'src/lib/components/organisms/CamObjectBrowser.svelte',
      'src/lib/components/organisms/OperationInspector.svelte'
    ]) {
      const source = sourceOf(path);
      expect(source, path).toContain("top: 'calc(var(--ribbon-h) + 16px)'");
      expect(source, path).toContain(
        "maxH: 'calc(100% - var(--ribbon-h) - 66px)'"
      );
      // The hand-compensated literal that let the panel reach over the status bar.
      expect(source, path).not.toContain("maxH: 'calc(100% - 114px)'");
    }
  });

  // --- Defect 2: collapse keeps the command set and the theme/settings actions (S2) -------------

  it('keeps the same command set in the same order when the ribbon collapses', async () => {
    const { rerender } = render(RibbonToolbar, {
      ...handlers(),
      collapsed: false,
      ontogglecollapse: vi.fn()
    });

    const band = screen.getByRole('tabpanel', { name: 'Home commands' });
    const expanded = within(band)
      .getAllByRole('group')
      .flatMap(group => commandLabels(group));

    await rerender({
      ...handlers(),
      collapsed: true,
      ontogglecollapse: vi.fn()
    });

    const row = screen.getByRole('group', {
      name: 'Home commands, collapsed'
    });
    const collapsed = commandLabels(row);

    expect(collapsed).toEqual(expanded);
    expect(collapsed.filter(label => !expanded.includes(label))).toEqual([]);
    expect(expanded.filter(label => !collapsed.includes(label))).toEqual([]);
    // 129 T6: the equality above holds even when both states drop a command, so the export command
    // entering the set is named here instead of being inferred from it.
    expect(expanded).toContain('Export G-code');
    // 148 T1 (S1): the document export is in both states too.
    expect(expanded).toContain('Export DXF');
    // 148 T2 (S3): and so is the print.
    expect(expanded).toContain('Print (PDF)');
    // 148 T7 (S13): and the G-code open.
    expect(expanded).toContain('Open G-Code');
    // 154 T3 (S4): Layers and Origin are in both states too.
    expect(expanded).toContain('Layers');
    expect(expanded).toContain('Origin');
    expect(expanded).toContain('2-Sided');
    expect(collapsed).toContain('Layers');
    expect(collapsed).toContain('Origin');
    expect(collapsed).toContain('2-Sided');
  });

  // 154 T7 (S7, gap B6): the View band keeps the same command set and order when it collapses,
  // including `Console` beside `Code editor`.
  it('keeps the View command set including Console in the same order when the ribbon collapses', async () => {
    const { rerender } = render(RibbonToolbar, {
      ...handlers(),
      collapsed: false,
      ontogglecollapse: vi.fn()
    });

    await userEvent.setup().click(screen.getByRole('tab', { name: 'View' }));
    const band = screen.getByRole('tabpanel', { name: 'View commands' });
    const expanded = within(band)
      .getAllByRole('group')
      .flatMap(group => commandLabels(group));

    await rerender({
      ...handlers(),
      collapsed: true,
      ontogglecollapse: vi.fn()
    });
    await userEvent.setup().click(screen.getByRole('tab', { name: 'View' }));
    const row = screen.getByRole('group', {
      name: 'View commands, collapsed'
    });

    expect(commandLabels(row)).toEqual(expanded);
    expect(expanded).toContain('Console');
    expect(expanded.indexOf('Console')).toBe(
      expanded.indexOf('Code editor') + 1
    );
  });

  it('keeps Theme and Settings reachable while the ribbon is collapsed', async () => {
    const user = userEvent.setup();
    const props = handlers();
    render(RibbonToolbar, { ...props, collapsed: true });

    await user.click(screen.getByRole('button', { name: 'Theme' }));
    expect(document.documentElement.dataset.theme).toBe('light');

    await user.click(screen.getByRole('button', { name: 'Settings' }));
    expect(props.onSettings).toHaveBeenCalledTimes(1);
  });

  // 124 T7: Settings left the tab strip and became the last mini command of the row, so the
  // collapsed order is commands, separator, Settings, then search, Theme and expand.
  it('orders the collapsed row as commands, Settings, search, Theme, expand', () => {
    render(RibbonToolbar, {
      ...handlers(),
      collapsed: true,
      ontogglecollapse: vi.fn()
    });

    const group = screen.getByRole('group', {
      name: 'Home commands, collapsed'
    });
    const row = group.parentElement as HTMLElement;
    const commands = commandLabels(group);
    const search = within(row).getByRole('search');
    const theme = within(row).getByRole('button', { name: 'Theme' });
    const settings = within(row).getByRole('button', { name: 'Settings' });
    const expand = within(row).getByRole('button', {
      name: 'Expand ribbon'
    });

    const follows = (first: Node, second: Node) =>
      Boolean(
        first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING
      );

    expect(commands.at(-1)).toBe('Settings');
    expect(follows(settings, search)).toBe(true);
    expect(follows(search, theme)).toBe(true);
    expect(follows(theme, expand)).toBe(true);
  });

  // 124 T7: Settings is a command now, not a tab-strip action. Expanded it lives in the band's
  // `App` group; collapsed it lives in the mini row. The tab strip never renders it.
  it('keeps Settings out of the tab strip in either state', () => {
    const { unmount } = render(RibbonToolbar, {
      ...handlers(),
      collapsed: false
    });
    const expandedStrip = screen.getByRole('tablist')
      .parentElement as HTMLElement;
    expect(
      within(expandedStrip).queryByRole('button', { name: 'Settings' })
    ).toBeNull();
    unmount();

    render(RibbonToolbar, { ...handlers(), collapsed: true });
    expect(
      within(screen.getByRole('tablist')).queryByRole('button', {
        name: 'Settings'
      })
    ).toBeNull();
    expect(
      sourceOf('src/lib/components/organisms/RibbonToolbar.svelte')
    ).not.toContain('ariaLabel="Settings"');
  });

  // --- Defect 3: one primary CAM action, drawn with the cut accent (S3 + S7) --------------------

  it('marks exactly one command as the cut primary action, Generate plan, in both states', async () => {
    const { container, rerender } = render(RibbonToolbar, {
      ...handlers(),
      collapsed: false,
      ontogglecollapse: vi.fn()
    });

    const primaryLabels = () =>
      [...container.querySelectorAll('button.ribbonCommand--tone_cut')].map(
        button => button.getAttribute('aria-label')
      );

    expect(primaryLabels()).toEqual(['Generate plan']);
    // 129 T6: the new Job command is not a second primary action; the single `cut` accent stays the
    // plan's, so adding a command cannot turn the accent into decoration.
    expect(primaryLabels()).not.toContain('Export G-code');
    // 154 T6 (S6, gap B5): 2-Sided is a configuration command, not a second primary action.
    expect(primaryLabels()).not.toContain('2-Sided');

    await rerender({
      ...handlers(),
      collapsed: true,
      ontogglecollapse: vi.fn()
    });

    expect(primaryLabels()).toEqual(['Generate plan']);
  });

  it('gives the cut recipe a wash and a dimmed disabled state with no hover deception', () => {
    const source = sourceOf('src/lib/ds/primitives.ts');
    const recipe = source.slice(
      source.indexOf('export const ribbonCommandRecipe'),
      source.indexOf('export const ribbonTabRecipe')
    );
    const cut = recipe.slice(
      recipe.indexOf('cut: {'),
      recipe.indexOf('\n  },', recipe.indexOf('cut: {'))
    );

    expect(cut).toContain("color: 'cut'");
    expect(cut).toContain("background: 'cutSoft'");
    expect(cut).toContain('_disabled');
    expect(cut).toContain("opacity: '0.5'");
    expect(cut).toContain("_hover: { background: 'cutSoft'");
  });

  // --- Defect 4: the Home tab is a real selection (S7) ------------------------------------------

  it('makes the Home tab a real, idempotent selection', async () => {
    const user = userEvent.setup();
    render(RibbonToolbar, {});

    const tab = screen.getByRole('tab', { name: 'Home' });
    expect(tab.getAttribute('aria-selected')).toBe('true');
    await user.click(tab);
    expect(tab.getAttribute('aria-selected')).toBe('true');
    await user.click(tab);
    expect(tab.getAttribute('aria-selected')).toBe('true');
  });

  it('wires every rendered tab strip to the local active-tab state', () => {
    const toolbar = sourceOf(
      'src/lib/components/organisms/RibbonToolbar.svelte'
    );
    const tabStrips = toolbar.match(/<RibbonTabs[^>]*>/g) ?? [];

    expect(tabStrips.length).toBeGreaterThan(0);
    for (const strip of tabStrips) {
      expect(strip).toContain('onselect=');
    }
    expect(toolbar).toContain('active = id');
  });

  // --- The single height source and every consumer reading it (S6) ------------------------------

  it('declares --ribbon-h once and has every consumer read it', () => {
    const app = sourceOf('src/app.css');
    expect(app).toContain('--ribbon-h: 112px;');
    expect(app).toContain('--ribbon-h-collapsed: 34px;');
    expect(app).toContain("[data-ribbon='collapsed']");
    expect(app).toContain('--ribbon-h: var(--ribbon-h-collapsed);');

    for (const path of [
      'src/lib/components/organisms/ViewportHud.svelte',
      'src/lib/components/organisms/CamObjectBrowser.svelte',
      'src/lib/components/organisms/OperationInspector.svelte',
      'src/lib/ds/templates.ts'
    ]) {
      expect(sourceOf(path), path).toContain('var(--ribbon-h)');
    }
  });

  it('puts the HUD, browser, inspector and viewport under the workbench data-ribbon root', () => {
    const { container } = render(WorkbenchPage, {});

    const root = container.querySelector('[data-ribbon]') as HTMLElement;
    expect(root).not.toBeNull();
    expect(root.getAttribute('data-ribbon')).toBe('expanded');

    const hud = screen.getByLabelText('Viewport status');
    const browser = screen.getByLabelText('Browser');
    const inspector = screen.getByLabelText('Inspector');
    const viewport = container.querySelector(
      '[data-slot="viewport"]'
    ) as HTMLElement;

    for (const element of [hud, browser, inspector, viewport]) {
      expect(root.contains(element)).toBe(true);
    }
  });
});
