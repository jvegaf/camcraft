import {
  fireEvent,
  render,
  screen,
  waitFor,
  within
} from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type {
  CamContextLayer,
  CamContextToolpath
} from '../workbench/workbench.svelte';
import {
  applyCamContext,
  clearProject,
  setBrowserError,
  workbenchState
} from '../workbench/workbench.svelte';
import {
  selectAllVisibleLayers,
  workbenchView
} from '../workbench/workbenchView.svelte';
import CamObjectBrowser from './CamObjectBrowser.svelte';

// 129 T2b / L10: Browser shows real cam_context rows. No fabricated rows.

const layers: CamContextLayer[] = [
  {
    id: 'l1',
    effectiveName: 'top.gtl',
    role: 'copper_top',
    side: 'top',
    color: '#dc5a5a',
    visible: true,
    entityCount: 1284,
    provenance: {
      file: 'top.gtl',
      format: 'gerber',
      date: '2026-01-01',
      hash: 'h1'
    }
  },
  {
    id: 'l2',
    effectiveName: 'top-rev2.gtl',
    role: 'copper_top',
    side: 'top',
    color: '#4a90d9',
    visible: true,
    entityCount: 902,
    provenance: {
      file: 'top-rev2.gtl',
      format: 'gerber',
      date: '2026-01-02',
      hash: 'h2'
    }
  },
  {
    id: 'l3',
    effectiveName: 'drill.drl',
    role: 'drill',
    side: null,
    color: '#7cc7ff',
    visible: true,
    entityCount: 312,
    provenance: {
      file: 'drill.drl',
      format: 'excellon',
      date: '2026-01-03',
      hash: 'h3'
    }
  }
];
const toolpaths: CamContextToolpath[] = [
  { id: 't1', name: 'top_iso', operation: 'isolation', tool: 'T1' },
  { id: 't2', name: 'drill_cnc', operation: 'drilling', tool: 'T2' }
];

function load(payload: unknown) {
  applyCamContext(payload);
}

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

/** The desktop bridge `@tauri-apps/api/core` talks to, so a test sees the exact request body. */
function installBridge(invoke: Invoke): () => void {
  const w = window as unknown as Record<string, unknown>;
  const previous = w.__TAURI_INTERNALS__;
  w.__TAURI_INTERNALS__ = { invoke };
  return () => {
    if (previous === undefined) {
      delete w.__TAURI_INTERNALS__;
    } else {
      w.__TAURI_INTERNALS__ = previous;
    }
  };
}

describe('CamObjectBrowser', () => {
  let restore: (() => void) | null = null;

  beforeEach(() => {
    workbenchState.browserSources = [];
    workbenchState.browserToolpaths = [];
    workbenchState.browserSelectedId = null;
    workbenchState.browserTab = 'sources';
    workbenchState.browserLoad = { status: 'idle' };
    workbenchView.layerSelection = [];
  });

  afterEach(() => {
    restore?.();
    restore = null;
  });

  it('renders Browser heading with no total counter and two tabs with own counts', () => {
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    const browser = screen.getByLabelText('Browser');
    expect(
      within(browser).getByRole('heading', { level: 2, name: 'Browser' })
    ).toBeTruthy();
    // No total counter like "5 objects"
    expect(within(browser).queryByText(/objects/i)).toBeNull();

    const tabs = within(browser).getAllByRole('tab');
    expect(tabs.map(t => t.textContent?.replace(/\s+/g, ' ').trim())).toEqual([
      'Sources 3',
      'Toolpaths 2'
    ]);
  });

  it('shows one list at a time and tab state is independent from row selection', async () => {
    const user = userEvent.setup();
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    const sourcesTab = screen.getByRole('tab', { name: /Sources/ });
    const toolpathsTab = screen.getByRole('tab', { name: /Toolpaths/ });
    expect(sourcesTab.getAttribute('aria-selected')).toBe('true');
    expect(toolpathsTab.getAttribute('aria-selected')).toBe('false');
    expect(screen.getByRole('list', { name: 'Source objects' })).toBeTruthy();
    expect(
      screen.queryByRole('listbox', { name: 'Toolpath objects' })
    ).toBeNull();

    // switch tab
    await user.click(toolpathsTab);
    expect(sourcesTab.getAttribute('aria-selected')).toBe('false');
    expect(toolpathsTab.getAttribute('aria-selected')).toBe('true');
    expect(screen.queryByRole('list', { name: 'Source objects' })).toBeNull();
    expect(
      screen.getByRole('listbox', { name: 'Toolpath objects' })
    ).toBeTruthy();

    // select a toolpath row: selection changes, tab meaning stays tab
    const opt = screen.getByRole('option', { name: /top_iso/ });
    await user.click(opt);
    expect(workbenchState.browserSelectedId).toBe('t1');
    expect(workbenchState.browserTab).toBe('toolpaths');
    // tab still active via aria-selected on tab role, option selected via aria-selected on option role
    expect(toolpathsTab.getAttribute('aria-selected')).toBe('true');
    expect(opt.getAttribute('aria-selected')).toBe('true');

    // switch back to sources tab: selection remains the same (single selection across both lists)
    await user.click(sourcesTab);
    expect(workbenchState.browserSelectedId).toBe('t1');
    expect(workbenchState.browserTab).toBe('sources');
    // selected toolpath is not visible on this tab, but selection is preserved
    expect(screen.queryByRole('option', { name: /top_iso/ })).toBeNull();
  });

  it('shows the tab holding the selection on load', () => {
    workbenchState.browserSelectedId = 't2';
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    expect(
      screen
        .getByRole('tab', { name: /Toolpaths/ })
        .getAttribute('aria-selected')
    ).toBe('true');
    expect(
      screen.getByRole('tab', { name: /Sources/ }).getAttribute('aria-selected')
    ).toBe('false');
    const selected = screen.getByRole('option', { name: /drill_cnc/ });
    expect(selected.getAttribute('aria-selected')).toBe('true');
  });

  it('groups source rows by role and keeps two sources sharing a role', () => {
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    // two copper_top rows grouped together under one role label
    expect(screen.getByText('Copper Top')).toBeTruthy();
    expect(screen.getByText('Drill')).toBeTruthy();
    const list = screen.getByRole('list', { name: 'Source objects' });
    const rows = within(list).getAllByRole('listitem');
    expect(rows).toHaveLength(3);
    expect(rows[0].textContent).toContain('top.gtl');
    expect(rows[1].textContent).toContain('top-rev2.gtl');
    expect(rows[2].textContent).toContain('drill.drl');
  });

  it('shows entity count as labelled quantity with accessible name and title, never a bare number', () => {
    load({ layers: [layers[0]], toolpaths: [] });
    render(CamObjectBrowser);

    // The count is presented with unit and accessible name/title
    const label = screen.getByLabelText('1,284 geometry entities');
    expect(label).toBeTruthy();
    expect(label.getAttribute('title')).toBe('1,284 geometry entities');
    expect(label.textContent).toContain('1,284');
    expect(label.textContent).toContain('ent.');
  });

  it('shows toolpath operation and tool, and reveals provenance only for selected row', async () => {
    const user = userEvent.setup();
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    await user.click(screen.getByRole('tab', { name: /Toolpaths/ }));
    const row = screen.getByRole('option', { name: /top_iso/ });
    expect(row.textContent).toContain('top_iso');
    expect(row.textContent).toContain('isolation');

    // no provenance detail before selection? selection is none
    expect(screen.queryByLabelText('Selected object details')).toBeNull();

    await user.click(row);
    const detail = screen.getByLabelText('Selected object details');
    expect(within(detail).getByText('Operation')).toBeTruthy();
    expect(within(detail).getByText('isolation')).toBeTruthy();
    expect(within(detail).getByText('Tool')).toBeTruthy();
    expect(within(detail).getByText('T1')).toBeTruthy();

    // other row has no detail
    const other = screen.getByRole('option', { name: /drill_cnc/ });
    expect(other.getAttribute('aria-selected')).toBe('false');
    // only one details block
    expect(screen.getAllByLabelText('Selected object details')).toHaveLength(1);
  });

  it('reveals source provenance (file, format, date) for the selected row only', async () => {
    const user = userEvent.setup();
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    await user.click(screen.getByRole('button', { name: /^top\.gtl/ }));
    const detail = screen.getByLabelText('Selected object details');
    expect(within(detail).getByText('File')).toBeTruthy();
    expect(within(detail).getByText('top.gtl')).toBeTruthy();
    expect(within(detail).getByText('Format')).toBeTruthy();
    expect(within(detail).getByText('gerber')).toBeTruthy();
    expect(within(detail).getByText('Date')).toBeTruthy();
    expect(within(detail).getByText('2026-01-01')).toBeTruthy();
    // only selected row shows detail
    expect(screen.getAllByLabelText('Selected object details')).toHaveLength(1);
  });

  it('renders absence for missing fields and error for bad payload / failure (no fabricated rows)', async () => {
    // missing fields
    load({ layers: [{ id: 'x' }], toolpaths: [{ id: 'p1' }] });
    render(CamObjectBrowser);
    const list = screen.getByRole('list', { name: 'Source objects' });
    const opt = within(list).getByRole('listitem');
    // name absent -> fallback label, not invented
    expect(opt.textContent).toContain('Unnamed source');
    // entity count absent -> em dash with accessible name
    expect(within(opt).getByLabelText('entity count unknown')).toBeTruthy();
    // role missing -> Unknown role group
    expect(screen.getByText('Unknown role')).toBeTruthy();

    // select it: provenance absent -> dashes, not fabricated
    await userEvent.click(
      within(opt).getByRole('button', { name: /^Unnamed source/ })
    );
    const detail = screen.getByLabelText('Selected object details');
    expect(within(detail).getAllByText('—').length).toBeGreaterThanOrEqual(1);

    // error state
    workbenchState.browserSources = [];
    workbenchState.browserToolpaths = [];
    workbenchState.browserSelectedId = null;
    workbenchState.browserTab = 'sources';
    setBrowserError('cam_context unavailable: boom');
    await tick();
    expect(screen.getByText('cam_context unavailable: boom')).toBeTruthy();
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('shows explicit empty state when cam_context reports no source objects', () => {
    load({ layers: [], toolpaths: [] });
    render(CamObjectBrowser);
    expect(
      screen.getByText('No source objects reported by cam_context.')
    ).toBeTruthy();
  });

  it('renders a real visibility toggle per source row and none on toolpath rows', async () => {
    const user = userEvent.setup();
    load({
      layers: layers.map(row =>
        row.id === 'l3' ? { ...row, visible: false } : row
      ),
      toolpaths
    });
    render(CamObjectBrowser);

    const list = screen.getByRole('list', { name: 'Source objects' });
    expect(within(list).getAllByRole('listitem')).toHaveLength(3);
    // Source rows are list items, not listbox options.
    expect(within(list).queryByRole('option')).toBeNull();

    const hide = screen.getByRole('button', {
      name: 'Visibility of layer top.gtl'
    });
    expect(hide.getAttribute('aria-pressed')).toBe('true');
    expect(hide.getAttribute('title')).toBe('Hide layer top.gtl');
    // The control is a sibling of the row's selection button, never a button inside it.
    expect(hide.closest('button')).toBe(hide);
    expect(hide.closest('[role="listitem"]')).not.toBeNull();

    const show = screen.getByRole('button', {
      name: 'Visibility of layer drill.drl'
    });
    expect(show.getAttribute('aria-pressed')).toBe('false');
    expect(show.getAttribute('title')).toBe('Show layer drill.drl');

    await user.click(screen.getByRole('tab', { name: /Toolpaths/ }));
    expect(
      screen.queryByRole('button', { name: /^Visibility of layer/ })
    ).toBeNull();
  });

  it('invokes layer_set_visible with exact arguments, keeps the selection, and renders the refreshed document', async () => {
    const user = userEvent.setup();
    workbenchState.browserSelectedId = 'l2';
    const calls: [string, unknown][] = [];
    const afterHide = layers.map(row =>
      row.id === 'l1' ? { ...row, visible: false } : row
    );

    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_visible') {
        return {
          schema: 'cam-geometry@1',
          document: {
            schema: 'cam-document-status@1',
            documentSchema: 'camcraft.document',
            dirty: true,
            path: null,
            layerCount: layers.length,
            toolpathCount: toolpaths.length,
            boardWidthMm: 100,
            boardHeightMm: 50,
            boardThicknessMm: 1.6
          },
          historyDepth: 1,
          canUndo: true,
          canRedo: false,
          createdEntities: [],
          removedEntities: []
        };
      }
      if (cmd === 'cam_context') {
        return { schema: 'cam-context@2', layers: afterHide, toolpaths };
      }
      throw new Error(`unexpected command ${cmd}`);
    });

    load({ layers, toolpaths });
    render(CamObjectBrowser);

    await user.click(
      screen.getByRole('button', { name: 'Visibility of layer top.gtl' })
    );

    await waitFor(() =>
      expect(calls[0]).toEqual([
        'layer_set_visible',
        { layerId: 'l1', visible: false }
      ])
    );
    await waitFor(() =>
      expect(calls.map(([cmd]) => cmd)).toContain('cam_context')
    );
    await waitFor(() =>
      expect(
        screen
          .getByRole('button', { name: 'Visibility of layer top.gtl' })
          .getAttribute('aria-pressed')
      ).toBe('false')
    );
    expect(workbenchState.browserSelectedId).toBe('l2');
  });

  // 145 T3 (S8 + S10): the panel shows what the canvas and `Ctrl+A` selected. A multi-selection
  // highlights every named row; the provenance detail stays a single-selection affordance.
  it('marks every row the select-all or a canvas click named and shows no detail for the set', () => {
    workbenchView.layerSelection = ['l1', 'l3'];
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    const marked = screen
      .getAllByRole('button', { name: /^top\.gtl|^top-rev2\.gtl|^drill\.drl/ })
      .filter(row => row.getAttribute('aria-current') === 'true');
    expect(marked).toHaveLength(2);
    expect(marked[0].textContent).toContain('top.gtl');
    expect(marked[1].textContent).toContain('drill.drl');
    // The provenance detail is the single selection's panel: a set of rows has none.
    expect(screen.queryByLabelText('Selected object details')).toBeNull();
  });

  // 145 T3 (S10): «…el botón de vaciar deja el panel sin selección.»
  it('empties both selection channels from the clear button', async () => {
    const user = userEvent.setup();
    workbenchView.layerSelection = ['l2', 'l3'];
    workbenchState.browserSelectedId = 't1';
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    await user.click(screen.getByRole('button', { name: 'Clear selection' }));

    expect(workbenchState.browserSelectedId).toBeNull();
    expect(workbenchView.layerSelection).toEqual([]);
  });

  // 145 T3 (S10): «…con el documento vacío ambas responden sin error.»
  it('answers the clear button without error when nothing is selected', async () => {
    const user = userEvent.setup();
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    await user.click(screen.getByRole('button', { name: 'Clear selection' }));

    expect(workbenchState.browserSelectedId).toBeNull();
    expect(workbenchView.layerSelection).toEqual([]);
  });

  // Layer ids are positional (`l1`, `l2`, …), so they collide across documents: a selection carried
  // over an import or a switch must not claim rows the operator never picked in this document.
  it('prunes a selection carried across documents to the rows the new document publishes', async () => {
    load({ layers, toolpaths });
    selectAllVisibleLayers();
    expect(workbenchView.layerSelection).toEqual(['l1', 'l2', 'l3']);

    // The operator installs a different document: cam_context now publishes l1 and l9 only.
    load({
      layers: [
        { id: 'l1', effectiveName: 'other.gtl', visible: true },
        { id: 'l9', effectiveName: 'new.gtl', visible: true }
      ],
      toolpaths: []
    });
    render(CamObjectBrowser);
    await tick();

    // The store no longer holds ids the current document does not publish.
    expect(workbenchView.layerSelection).toEqual(['l1']);
    // The new document's `l1` row is highlighted — it is published — and the row it never
    // selected (`l9`) is not.
    const marked = screen
      .getAllByRole('button', { name: /^other\.gtl|^new\.gtl/ })
      .filter(row => row.getAttribute('aria-current') === 'true');
    expect(marked).toHaveLength(1);
    expect(marked[0].textContent).toContain('other.gtl');
  });

  it('empties the selection the project clear left behind, without error', async () => {
    load({ layers, toolpaths });
    selectAllVisibleLayers();

    clearProject();
    render(CamObjectBrowser);
    await tick();

    expect(workbenchView.layerSelection).toEqual([]);
  });

  // 145 T5 (S15): the single-selection detail block is a layer form. Its role, side, color and
  // visible are read from `cam_context`, every writable field sends its own command, and the rows
  // after a write are the re-read `cam_context` rows — never a locally patched row.
  function editAnswer() {
    return {
      schema: 'cam-geometry@1',
      document: {
        schema: 'cam-document-status@1',
        documentSchema: 'camcraft.document',
        dirty: true,
        path: null,
        layerCount: layers.length,
        toolpathCount: toolpaths.length,
        boardWidthMm: 100,
        boardHeightMm: 50,
        boardThicknessMm: 1.6
      },
      historyDepth: 1,
      canUndo: true,
      canRedo: false,
      createdEntities: [],
      removedEntities: []
    };
  }

  async function openLayerForm(user: ReturnType<typeof userEvent.setup>) {
    await user.click(screen.getByRole('button', { name: /^top\.gtl/ }));
    return screen.getByLabelText('Selected object details');
  }

  it('opens a form for the selected layer reading role, side, color and visible from cam_context', async () => {
    const user = userEvent.setup();
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    const form = await openLayerForm(user);

    expect(form.getAttribute('data-layer-form')).toBe('l1');
    const role = within(form).getByLabelText('Role');
    expect((role as HTMLSelectElement).value).toBe('copper_top');
    const side = within(form).getByLabelText('Side');
    expect((side as HTMLSelectElement).value).toBe('top');
    const color = within(form).getByLabelText('Color');
    expect((color as HTMLInputElement).value).toBe('#dc5a5a');
    const visible = within(form).getByLabelText('Visible');
    expect((visible as HTMLInputElement).checked).toBe(true);
    // Provenance stays on the form as read-only context.
    expect(within(form).getByText('File')).toBeTruthy();
  });

  it('sends layer_set_role for the role field and renders the re-read row', async () => {
    const user = userEvent.setup();
    const calls: [string, unknown][] = [];
    const after = layers.map(row =>
      row.id === 'l1' ? { ...row, role: 'drill' } : row
    );
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_role') return editAnswer();
      if (cmd === 'cam_context')
        return { schema: 'cam-context@2', layers: after, toolpaths };
      throw new Error(`unexpected command ${cmd}`);
    });
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    const form = await openLayerForm(user);
    await user.selectOptions(within(form).getByLabelText('Role'), 'drill');

    await waitFor(() =>
      expect(calls[0]).toEqual([
        'layer_set_role',
        { layerId: 'l1', role: 'drill' }
      ])
    );
    await waitFor(() =>
      expect(
        (
          screen.getByLabelText('Selected object details') as HTMLElement
        ).getAttribute('data-layer-form')
      ).toBe('l1')
    );
    expect(
      (
        within(screen.getByLabelText('Selected object details')).getByLabelText(
          'Role'
        ) as HTMLSelectElement
      ).value
    ).toBe('drill');
  });

  it('sends layer_set_side for the side field and renders the re-read row', async () => {
    const user = userEvent.setup();
    const calls: [string, unknown][] = [];
    const after = layers.map(row =>
      row.id === 'l1' ? { ...row, side: 'bottom' } : row
    );
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_side') return editAnswer();
      if (cmd === 'cam_context')
        return { schema: 'cam-context@2', layers: after, toolpaths };
      throw new Error(`unexpected command ${cmd}`);
    });
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    const form = await openLayerForm(user);
    await user.selectOptions(within(form).getByLabelText('Side'), 'bottom');

    await waitFor(() =>
      expect(calls[0]).toEqual([
        'layer_set_side',
        { layerId: 'l1', side: 'bottom' }
      ])
    );
    await waitFor(() =>
      expect(
        (
          within(
            screen.getByLabelText('Selected object details')
          ).getByLabelText('Side') as HTMLSelectElement
        ).value
      ).toBe('bottom')
    );
  });

  it('sends layer_set_color for the color field and renders the re-read row', async () => {
    const user = userEvent.setup();
    const calls: [string, unknown][] = [];
    const after = layers.map(row =>
      row.id === 'l1' ? { ...row, color: '#12ab34' } : row
    );
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_color') return editAnswer();
      if (cmd === 'cam_context')
        return { schema: 'cam-context@2', layers: after, toolpaths };
      throw new Error(`unexpected command ${cmd}`);
    });
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    const form = await openLayerForm(user);
    fireEvent.change(within(form).getByLabelText('Color'), {
      target: { value: '#12ab34' }
    });

    await waitFor(() =>
      expect(calls[0]).toEqual([
        'layer_set_color',
        { layerId: 'l1', color: '#12ab34' }
      ])
    );
    await waitFor(() =>
      expect(
        (
          within(
            screen.getByLabelText('Selected object details')
          ).getByLabelText('Color') as HTMLInputElement
        ).value
      ).toBe('#12ab34')
    );
  });

  it('sends layer_set_visible for the form visible checkbox', async () => {
    const user = userEvent.setup();
    const calls: [string, unknown][] = [];
    const after = layers.map(row =>
      row.id === 'l1' ? { ...row, visible: false } : row
    );
    restore = installBridge(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'layer_set_visible') return editAnswer();
      if (cmd === 'cam_context')
        return { schema: 'cam-context@2', layers: after, toolpaths };
      throw new Error(`unexpected command ${cmd}`);
    });
    load({ layers, toolpaths });
    render(CamObjectBrowser);

    const form = await openLayerForm(user);
    await user.click(within(form).getByLabelText('Visible'));

    await waitFor(() =>
      expect(calls[0]).toEqual([
        'layer_set_visible',
        { layerId: 'l1', visible: false }
      ])
    );
    expect(
      (
        within(screen.getByLabelText('Selected object details')).getByLabelText(
          'Visible'
        ) as HTMLInputElement
      ).checked
    ).toBe(false);
  });
});
