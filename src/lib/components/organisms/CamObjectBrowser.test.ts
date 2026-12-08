import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import type {
  CamContextLayer,
  CamContextToolpath
} from '../workbench/workbench.svelte';
import {
  applyCamContext,
  setBrowserError,
  workbenchState
} from '../workbench/workbench.svelte';
import CamObjectBrowser from './CamObjectBrowser.svelte';

// 129 T2b / L10: Browser shows real cam_context rows. No fabricated rows.

const layers: CamContextLayer[] = [
  {
    id: 'l1',
    effectiveName: 'top.gtl',
    role: 'copper_top',
    side: 'top',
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

describe('CamObjectBrowser', () => {
  beforeEach(() => {
    workbenchState.browserSources = [];
    workbenchState.browserToolpaths = [];
    workbenchState.browserSelectedId = null;
    workbenchState.browserTab = 'sources';
    workbenchState.browserLoad = { status: 'idle' };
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
    expect(
      screen.getByRole('listbox', { name: 'Source objects' })
    ).toBeTruthy();
    expect(
      screen.queryByRole('listbox', { name: 'Toolpath objects' })
    ).toBeNull();

    // switch tab
    await user.click(toolpathsTab);
    expect(sourcesTab.getAttribute('aria-selected')).toBe('false');
    expect(toolpathsTab.getAttribute('aria-selected')).toBe('true');
    expect(
      screen.queryByRole('listbox', { name: 'Source objects' })
    ).toBeNull();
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
    const listbox = screen.getByRole('listbox', { name: 'Source objects' });
    const options = within(listbox).getAllByRole('option');
    expect(options).toHaveLength(3);
    expect(options[0].textContent).toContain('top.gtl');
    expect(options[1].textContent).toContain('top-rev2.gtl');
    expect(options[2].textContent).toContain('drill.drl');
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

    await user.click(screen.getByRole('option', { name: /top\.gtl/ }));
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
    const listbox = screen.getByRole('listbox', { name: 'Source objects' });
    const opt = within(listbox).getByRole('option');
    // name absent -> fallback label, not invented
    expect(opt.textContent).toContain('Unnamed source');
    // entity count absent -> em dash with accessible name
    expect(within(opt).getByLabelText('entity count unknown')).toBeTruthy();
    // role missing -> Unknown role group
    expect(screen.getByText('Unknown role')).toBeTruthy();

    // select it: provenance absent -> dashes, not fabricated
    await userEvent.click(opt);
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
});
