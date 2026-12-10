import { act, render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  closeToolLibrary,
  openToolLibrary as openToolLibraryState
} from '../workbench/workbench.svelte';
import ToolLibraryPanel from './ToolLibraryPanel.svelte';
import ToolLibraryWindow from './ToolLibraryWindow.svelte';

// Wiring contract (107 S9, S10, S11, S13 + 096 draft semantics): the panel is the only place that
// calls the CAM library commands, and it composes the existing tree, detail and preview organisms
// into `ToolLibraryPage`'s three snippet props.
//
// The Tauri bridge is mocked at `@tauri-apps/api/core` — the module both this panel and the settings
// dialog import — with the same mechanism `SettingsDialog.test.ts` uses. The payloads below are the
// commands' JSON, key for key.
const tree = {
  schema: 'tool-tree@1',
  groups: [
    {
      kind: 'flat-end-mill',
      label: 'Flat end mill',
      count: 2,
      tools: [
        { id: 'flat-1', number: 1, name: 'Flat 1.0 mm', meta: '1F' },
        { id: 'flat-22', number: 22, name: 'End mill 1.0 mm', meta: '1F' }
      ]
    },
    {
      kind: 'drill',
      label: 'Drill',
      count: 1,
      tools: [{ id: 'drill-4', number: 4, name: 'Drill 0.8 mm', meta: '118°' }]
    }
  ]
};

const drillDetail = {
  schema: 'tool-detail@1',
  id: 'drill-4',
  name: 'Drill 0.8 mm',
  kind: 'drill',
  kindLabel: 'Drill',
  number: 4,
  diameterMm: 0.8,
  flutes: 2,
  cutLengthMm: 8.0,
  shankMm: 3.175,
  overallLengthMm: 38.0,
  includedAngleDeg: 118,
  flatDiameterMm: null,
  tipRadiusMm: null,
  spindleRpm: 12000,
  cutFeedMmPerMin: 400,
  plungeFeedMmPerMin: 100,
  stepoverMm: null,
  stepoverPercent: null
};

const detail = {
  schema: 'tool-detail@1',
  id: 'flat-22',
  name: 'End mill 1.0 mm',
  kind: 'flat-end-mill',
  kindLabel: 'Flat end mill',
  number: 22,
  diameterMm: 1.0,
  flutes: 1,
  cutLengthMm: 8.0,
  shankMm: 3.175,
  overallLengthMm: 38.0,
  includedAngleDeg: null,
  flatDiameterMm: null,
  tipRadiusMm: null,
  spindleRpm: 18000,
  cutFeedMmPerMin: 800,
  plungeFeedMmPerMin: 200,
  stepoverMm: 0.4,
  stepoverPercent: null
};

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

type BridgeHandler = (command: string, args?: unknown) => Promise<unknown>;

function bridge(handler: BridgeHandler) {
  invokeMock.mockImplementation((command: string, args?: unknown) =>
    handler(command, args)
  );
}

type SavedTool = {
  id: string;
  name: string;
  number: number | null;
  flutes: number | null;
};

/**
 * A mutable stand-in for the store: `tool_library_save` writes into `stored`, and `tool_detail`
 * reads it back, so a re-read after a save observes what the store holds rather than what the panel
 * typed.
 */
function libraryBridge() {
  let stored: Record<string, unknown> = { ...detail };
  const handler: BridgeHandler = async (command, args) => {
    if (command === 'tool_library_tree') return tree;
    if (command === 'tool_detail') {
      const { id } = args as { id: string };
      return stored.id === id ? { ...stored } : null;
    }
    if (command === 'tool_library_save') {
      const { request } = args as { request: SavedTool };
      // What the store would hold after its own write: deliberately not the typed string, so a
      // panel that skips the re-read keeps showing the draft instead of the stored record.
      stored = {
        ...stored,
        ...request,
        name: `${request.name} (stored)`
      };
      return { ...stored };
    }
    if (command === 'get_settings') return { theme: 'dark' };
    if (command === 'update_settings')
      return (args as { settings: unknown }).settings;
    throw new Error(`no bridge for ${command}`);
  };
  return { handler, stored: () => stored };
}

const rowOf = (text: RegExp) => screen.getByRole('button', { name: text });

async function openToolLibrary() {
  const user = userEvent.setup();
  render(ToolLibraryWindow);
  openToolLibraryState();
  await screen.findByRole('dialog', { name: 'Tool library' });
  return user;
}

async function selectFlat22(user: ReturnType<typeof userEvent.setup>) {
  await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
  await user.click(rowOf(/T22\b/));
  await screen.findByRole('heading', {
    level: 4,
    name: 'End mill 1.0 mm'
  });
}

describe('ToolLibraryPanel', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    closeToolLibrary();
    document.documentElement.removeAttribute('data-theme');
    bridge(libraryBridge().handler);
  });

  it('loads the tree on mount and renders the groups the command returned', async () => {
    render(ToolLibraryPanel);

    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    expect(invokeMock).toHaveBeenCalledWith('tool_library_tree');
    expect(
      screen.getByRole('heading', { level: 5, name: /^Drills\b/ })
    ).toBeTruthy();
    expect(rowOf(/T1\b/)).toBeTruthy();
    expect(rowOf(/T4\b/)).toBeTruthy();
  });

  it('filters the tree by the search query (name, number, or meta)', async () => {
    const { rerender } = render(ToolLibraryPanel, { props: { query: '' } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    await rerender({ query: 'drill' });
    // Only the drill group remains.
    expect(
      screen.getByRole('heading', { level: 5, name: /^Drills\b/ })
    ).toBeTruthy();
    expect(
      screen.queryByRole('heading', { level: 5, name: /^End mills\b/ })
    ).toBeNull();
    expect(rowOf(/T4\b/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: /T1\b/ })).toBeNull();

    // Matches by tool number.
    await rerender({ query: '22' });
    expect(
      screen.getByRole('heading', { level: 5, name: /^End mills\b/ })
    ).toBeTruthy();
    expect(rowOf(/T22\b/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: /T1\b/ })).toBeNull();
  });

  it('filters by type rail selection and shows counts', async () => {
    const user = userEvent.setup();
    render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    // Rail shows All tools with total count and per-kind counts.
    const all = screen.getByRole('button', { name: /All tools/i });
    expect(all.getAttribute('aria-current')).toBe('true');
    expect(all.textContent).toContain('3');
    const flatRail = screen.getByRole('button', { name: /Flat end mill/i });
    expect(flatRail.textContent).toContain('2');

    // Selecting a kind filters the list (pick the rail button, which shows the count).
    const drillRail = screen
      .getAllByRole('button', { name: /^Drill/i })
      .find(b => b.textContent?.includes('1'));
    if (!drillRail) throw new Error('drill rail button not found');
    await user.click(drillRail);
    expect(drillRail.getAttribute('aria-current')).toBe('true');
    expect(
      screen.queryByRole('heading', { level: 5, name: /^End mills\b/ })
    ).toBeNull();
    expect(
      screen.getByRole('heading', { level: 5, name: /^Drills\b/ })
    ).toBeTruthy();
  });

  it('uses an injected source instead of Tauri when provided (041 S10 seam)', async () => {
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(detail),
      save: vi.fn().mockResolvedValue(detail),
      create: vi.fn().mockResolvedValue(detail),
      duplicate: vi.fn().mockResolvedValue(detail)
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source } });

    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    expect(source.tree).toHaveBeenCalled();
    expect(invokeMock).not.toHaveBeenCalled();

    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });
    expect(source.detail).toHaveBeenCalledWith('flat-22');
  });

  it('loads the selected tool detail through tool_detail', async () => {
    const user = userEvent.setup();
    render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    await user.click(rowOf(/T22\b/));

    expect(
      await screen.findByRole('heading', {
        level: 4,
        name: 'End mill 1.0 mm'
      })
    ).toBeTruthy();
    expect(invokeMock).toHaveBeenCalledWith('tool_detail', { id: 'flat-22' });
    expect(rowOf(/T22\b/).getAttribute('aria-current')).toBe('true');
  });

  it('renders the empty state instead of sample rows when the library holds nothing', async () => {
    bridge(async command => {
      if (command === 'tool_library_tree')
        return { schema: 'tool-tree@1', groups: [] };
      throw new Error(`no bridge for ${command}`);
    });

    render(ToolLibraryPanel);

    expect(
      await screen.findByText('No tools in the library yet.')
    ).toBeTruthy();
    expect(screen.queryByText('Flat 1.0 mm')).toBeNull();
    expect(screen.queryByText('Drill 0.8 mm')).toBeNull();
  });

  it('never claims the library is empty when the tree read failed', async () => {
    const onerror = vi.fn();
    bridge(async command => {
      if (command === 'tool_library_tree') {
        throw {
          code: 'tool_library_unreadable',
          message: 'the library file is locked'
        };
      }
      throw new Error(`no bridge for ${command}`);
    });

    render(ToolLibraryPanel, { onerror });

    // A failed read is its own state: an unknown library is not an empty one.
    expect(
      await screen.findByText('The tool library could not be read.')
    ).toBeTruthy();
    expect(screen.queryByText('No tools in the library yet.')).toBeNull();
    expect(screen.queryByText('Loading tools…')).toBeNull();
    // The failure itself is not swallowed: it reaches the dialog's error line.
    expect(onerror).toHaveBeenCalledWith(
      'tool_library_unreadable: the library file is locked'
    );
  });

  it('creates a new tool from + New, selects it and refreshes the tree', async () => {
    // The command's own contract (107 T2): the store decides the id, number, shape and flutes, so the
    // only thing the page sends is a name.
    const created = {
      ...detail,
      id: 'tool-1',
      name: 'New tool',
      number: 23,
      flutes: 2
    };
    const grownTree = {
      schema: 'tool-tree@1',
      groups: [
        {
          kind: 'flat-end-mill',
          label: 'Flat end mill',
          count: 3,
          tools: [
            ...tree.groups[0].tools,
            { id: 'tool-1', number: 23, name: 'New tool', meta: '2F' }
          ]
        },
        ...tree.groups.slice(1)
      ]
    };
    let treeReads = 0;
    bridge(async (command, args) => {
      if (command === 'tool_library_tree') {
        treeReads += 1;
        return treeReads === 1 ? tree : grownTree;
      }
      if (command === 'tool_detail') {
        const { id } = args as { id: string };
        return id === created.id ? { ...created } : null;
      }
      if (command === 'tool_library_create') return { ...created };
      throw new Error(`no bridge for ${command}`);
    });

    const user = userEvent.setup();
    render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    await user.click(screen.getByRole('button', { name: '+ New' }));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('tool_library_create', {
        request: { name: 'New tool' }
      })
    );

    // The new tool becomes the selection, so its detail form is where the operator names it…
    expect(
      await screen.findByRole('heading', { level: 4, name: 'New tool' })
    ).toBeTruthy();
    // …and the left column shows the row the store created, not a stale tree.
    expect(rowOf(/T23\b/).getAttribute('aria-current')).toBe('true');
  });

  it('duplicates the selected tool, selects the copy, and refreshes the tree', async () => {
    const created = {
      ...detail,
      id: 'flat-99',
      name: 'End mill 1.0 mm (copy)',
      number: 23,
      flutes: 1
    };
    const grownTree = {
      schema: 'tool-tree@1',
      groups: [
        {
          kind: 'flat-end-mill',
          label: 'Flat end mill',
          count: 3,
          tools: [
            ...tree.groups[0].tools,
            {
              id: 'flat-99',
              number: 23,
              name: 'End mill 1.0 mm (copy)',
              meta: '1F'
            }
          ]
        },
        ...tree.groups.slice(1)
      ]
    };
    let treeReads = 0;
    bridge(async (command, args) => {
      if (command === 'tool_library_tree') {
        treeReads += 1;
        return treeReads === 1 ? tree : grownTree;
      }
      if (command === 'tool_detail') {
        const { id } = args as { id: string };
        if (id === created.id) return { ...created };
        if (id === 'flat-22') return { ...detail };
        return null;
      }
      if (command === 'tool_library_duplicate') return { ...created };
      throw new Error(`no bridge for ${command}`);
    });

    const user = userEvent.setup();
    render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    await user.click(screen.getByRole('button', { name: 'Duplicate' }));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('tool_library_duplicate', {
        request: { id: 'flat-22' }
      })
    );
    expect(
      await screen.findByRole('heading', {
        level: 4,
        name: 'End mill 1.0 mm (copy)'
      })
    ).toBeTruthy();
    expect(rowOf(/T23\b/).getAttribute('aria-current')).toBe('true');
  });

  it('reports a duplicate failure without losing the tree', async () => {
    const onerror = vi.fn();
    bridge(async (command, args) => {
      if (command === 'tool_library_tree') return tree;
      if (command === 'tool_detail') {
        const { id } = args as { id: string };
        return id === 'flat-22' ? { ...detail } : null;
      }
      if (command === 'tool_library_duplicate') {
        throw { code: 'tool_library_unwritable', message: 'read-only' };
      }
      throw new Error(`no bridge for ${command}`);
    });

    const user = userEvent.setup();
    render(ToolLibraryPanel, { onerror });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    await user.click(screen.getByRole('button', { name: 'Duplicate' }));

    await waitFor(() =>
      expect(onerror).toHaveBeenCalledWith('tool_library_unwritable: read-only')
    );
    // Tree and selection remain intact.
    expect(rowOf(/T22\b/).getAttribute('aria-current')).toBe('true');
    expect(
      screen.getByRole('heading', { level: 4, name: 'End mill 1.0 mm' })
    ).toBeTruthy();
  });

  it('claims Valid only while a selected tool has a non-empty name', async () => {
    const user = userEvent.setup();
    render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    // Nothing is selected yet: the header must not advertise a validity nobody checked.
    expect(screen.queryByText('Valid')).toBeNull();

    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', {
      level: 4,
      name: 'End mill 1.0 mm'
    });
    expect(screen.getByText('Valid')).toBeTruthy();

    // A blank drafted name is not a valid tool, so the badge stops claiming it.
    const name = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    expect(screen.queryByText('Valid')).toBeNull();

    await user.type(name, 'End mill 1.0 mm');
    expect(screen.getByText('Valid')).toBeTruthy();
  });

  it('shows an Unsaved badge only while a draft differs from the stored record (S4)', async () => {
    const user = userEvent.setup();
    render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    expect(screen.queryByText('Unsaved')).toBeNull();
    const name = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.type(name, 'End mill 1.0 mm renamed');
    expect(screen.getByText('Unsaved')).toBeTruthy();
  });

  it('keeps an edit in the draft until the dialog confirms, then saves exactly the allowed keys', async () => {
    const user = await openToolLibrary();
    await selectFlat22(user);

    const name = screen.getByRole('textbox', { name: 'Name' });
    const number = screen.getByRole('spinbutton', { name: 'Tool number' });
    const flutes = screen.getByRole('spinbutton', { name: 'Flutes' });

    await user.clear(name);
    await user.type(name, 'End mill 2.0 mm');
    await user.clear(number);
    await user.type(number, '23');
    await user.clear(flutes);
    await user.type(flutes, '2');

    // Editing only touches the dialog's draft: no save command has run.
    expect(invokeMock).not.toHaveBeenCalledWith(
      'tool_library_save',
      expect.anything()
    );

    const saveButtons = screen.getAllByRole('button', { name: 'Save changes' });
    await user.click(saveButtons[saveButtons.length - 1]);

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('tool_library_save', {
        request: {
          id: 'flat-22',
          name: 'End mill 2.0 mm',
          number: 23,
          flutes: 2
        }
      })
    );
  });

  it('re-reads the detail after a successful save so it shows what the store holds', async () => {
    const user = userEvent.setup();
    const result = render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', {
      level: 4,
      name: 'End mill 1.0 mm'
    });

    const name = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.type(name, 'Typed by the operator');

    await act(async () => {
      await result.component.save();
    });

    // The store wrote `Typed by the operator (stored)`; only a detail re-read can display that.
    expect((name as HTMLInputElement).value).toBe(
      'Typed by the operator (stored)'
    );
    const detailCalls = invokeMock.mock.calls.filter(
      call => call[0] === 'tool_detail'
    );
    expect(detailCalls.length).toBeGreaterThanOrEqual(2);
  });

  it('keeps an unconfirmed edit and saves it when Save changes is pressed in the window', async () => {
    const user = await openToolLibrary();
    await selectFlat22(user);

    const name = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.type(name, 'End mill kept');

    // Confirming from the window saves the draft.
    const saveButtons = screen.getAllByRole('button', { name: 'Save changes' });
    await user.click(saveButtons[saveButtons.length - 1]);

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('tool_library_save', {
        request: {
          id: 'flat-22',
          name: 'End mill kept',
          number: 22,
          flutes: 1
        }
      })
    );
  });

  it('discards a post-save re-read that arrives after another tool was selected', async () => {
    let flatDetailCalls = 0;
    let resolveReread: (value: unknown) => void = () => undefined;
    const reread = new Promise(resolve => {
      resolveReread = resolve;
    });

    bridge(async (command, args) => {
      if (command === 'tool_library_tree') return tree;
      if (command === 'tool_detail') {
        const { id } = args as { id: string };
        if (id === 'flat-22') {
          flatDetailCalls += 1;
          // The first read is the selection; the next one is the save's re-read, held open so the
          // operator can select another tool while it is in flight.
          return flatDetailCalls > 1 ? reread : { ...detail };
        }
        if (id === 'drill-4') return { ...drillDetail };
        return null;
      }
      if (command === 'tool_library_save') return { ...detail };
      throw new Error(`no bridge for ${command}`);
    });

    const user = userEvent.setup();
    const result = render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', {
      level: 4,
      name: 'End mill 1.0 mm'
    });

    const flatName = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(flatName);
    await user.type(flatName, 'Draft on the end mill');

    const saving = result.component.save();
    await waitFor(() => expect(flatDetailCalls).toBe(2));

    // A newer selection lands while the save's re-read is still pending.
    await user.click(rowOf(/T4\b/));
    await screen.findByRole('heading', { level: 4, name: 'Drill 0.8 mm' });
    const drillName = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(drillName);
    await user.type(drillName, 'Draft on the drill');

    resolveReread({ ...detail, name: 'End mill 1.0 mm (stored)' });
    await act(async () => {
      await saving;
    });

    // The late response belongs to the previous tool, so it cannot paint over the drill.
    expect(
      screen.getByRole('heading', { level: 4, name: 'Draft on the drill' })
    ).toBeTruthy();
    expect(
      (screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement).value
    ).toBe('Draft on the drill');
  });

  it('keeps the post-save re-read when the same tool is reselected while it is in flight', async () => {
    let flatDetailCalls = 0;
    let resolveReread: (value: unknown) => void = () => undefined;
    const reread = new Promise(resolve => {
      resolveReread = resolve;
    });
    const stored = { ...detail, name: 'End mill 1.0 mm (stored)' };

    bridge(async (command, args) => {
      if (command === 'tool_library_tree') return tree;
      if (command === 'tool_detail') {
        const { id } = args as { id: string };
        if (id !== 'flat-22') return null;
        flatDetailCalls += 1;
        // The first read is the selection, and the second is the save's authoritative re-read, held
        // open so the operator can reselect the very same row while it is in flight. A reselect is a
        // new read of the same tool, not a new selection: it answers with the pre-write snapshot.
        if (flatDetailCalls === 1) return { ...detail };
        if (flatDetailCalls === 2) return reread;
        return { ...detail, name: 'End mill 1.0 mm (pre-write snapshot)' };
      }
      if (command === 'tool_library_save') return stored;
      throw new Error(`no bridge for ${command}`);
    });

    const user = userEvent.setup();
    const result = render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', {
      level: 4,
      name: 'End mill 1.0 mm'
    });

    const name = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.type(name, 'Draft on the end mill');

    const saving = result.component.save();
    await waitFor(() => expect(flatDetailCalls).toBe(2));

    // The operator clicks the already-selected row: `selectedId` never changes.
    await user.click(rowOf(/T22\b/));
    await waitFor(() => expect(flatDetailCalls).toBe(3));

    resolveReread(stored);
    await act(async () => {
      await saving;
    });

    // The same tool is still selected, so the authoritative post-save read paints over both the
    // reselect's pre-write snapshot and the draft.
    expect(
      screen.getByRole('heading', { level: 4, name: stored.name })
    ).toBeTruthy();
    expect(
      (screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement).value
    ).toBe(stored.name);
  });

  it('shows the record the write answered with when the post-save re-read fails', async () => {
    const onerror = vi.fn();
    let writes = 0;
    let detailReads = 0;
    const written = { ...detail, name: 'End mill 2.0 mm (written)' };

    bridge(async (command, args) => {
      if (command === 'tool_library_tree') return tree;
      if (command === 'tool_detail') {
        const { id } = args as { id: string };
        detailReads += 1;
        if (id === 'flat-22' && detailReads > 1) {
          throw {
            code: 'tool_library_unreadable',
            message: 'the library could not be re-read'
          };
        }
        return id === 'flat-22' ? { ...detail } : null;
      }
      if (command === 'tool_library_save') {
        writes += 1;
        return written;
      }
      throw new Error(`no bridge for ${command}`);
    });

    const user = userEvent.setup();
    const result = render(ToolLibraryPanel, { onerror });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', {
      level: 4,
      name: 'End mill 1.0 mm'
    });

    const name = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.type(name, 'End mill 2.0 mm');

    let saved = false;
    await act(async () => {
      saved = await result.component.save();
    });

    // The write committed, so the save succeeded: the dialog closes instead of keeping a draft that
    // a retry would write a second time.
    expect(saved).toBe(true);
    expect(writes).toBe(1);
    // The form states what the store now holds — the record the write answered with — rather than
    // the pre-write snapshot…
    expect(
      screen.getByRole('heading', { level: 4, name: written.name })
    ).toBeTruthy();
    // …and the failed read is still reported.
    expect(onerror).toHaveBeenCalledWith(
      'tool_library_unreadable: the library could not be re-read'
    );
  });

  it('surfaces a structured save error and leaves the window open without a false success', async () => {
    bridge(async command => {
      if (command === 'tool_library_tree') return tree;
      if (command === 'tool_detail') return { ...detail };
      if (command === 'tool_library_save') {
        throw {
          code: 'tool_library_unwritable',
          message: 'the library file is read-only'
        };
      }
      throw new Error(`no bridge for ${command}`);
    });

    const user = await openToolLibrary();
    await selectFlat22(user);

    const name = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.type(name, 'End mill 2.0 mm');
    const saveButtons = screen.getAllByRole('button', { name: 'Save changes' });
    await user.click(saveButtons[saveButtons.length - 1]);

    const error = await screen.findByText(
      'tool_library_unwritable: the library file is read-only'
    );
    expect(error.getAttribute('aria-live')).toBe('assertive');
    expect(screen.getByRole('dialog', { name: 'Tool library' })).toBeTruthy();
  });
});

describe('ToolLibraryPanel tree refresh after save', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    closeToolLibrary();
    document.documentElement.removeAttribute('data-theme');
  });

  it('sends the selected kind slug on save and shows the recomputed detail returned by the store', async () => {
    const kindOptions = [
      { schema: 'tool-kind@1', slug: 'flat-end-mill', label: 'Flat end mill' },
      { schema: 'tool-kind@1', slug: 'ball-nose', label: 'Ball nose' },
      { schema: 'tool-kind@1', slug: 'corner-radius', label: 'Corner radius' },
      { schema: 'tool-kind@1', slug: 'v-bit', label: 'V-bit' },
      { schema: 'tool-kind@1', slug: 'engraving', label: 'Engraving' },
      { schema: 'tool-kind@1', slug: 'drill', label: 'Drill' },
      { schema: 'tool-kind@1', slug: 'isolation-mill', label: 'Isolation mill' }
    ];
    let stored: Record<string, unknown> = { ...detail };
    const source = {
      kinds: vi.fn().mockResolvedValue(kindOptions),
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi
        .fn()
        .mockImplementation(async (id: string) =>
          stored.id === id ? { ...stored } : null
        ),
      save: vi
        .fn()
        .mockImplementation(
          async (request: {
            kind?: string;
            name: string;
            number: number | null;
            flutes: number | null;
            id: string;
          }) => {
            if (request.kind === 'v-bit') {
              stored = {
                ...stored,
                ...request,
                kind: 'v-bit',
                kindLabel: 'V-bit',
                includedAngleDeg: 90,
                flatDiameterMm: 0.2
              };
            } else {
              stored = { ...stored, ...request };
            }
            return { ...stored };
          }
        ),
      create: vi.fn().mockResolvedValue(detail),
      duplicate: vi.fn().mockResolvedValue(detail)
    };
    const user = userEvent.setup();
    const result = render(ToolLibraryPanel, { props: { source } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    const typeSelect = await screen.findByRole('combobox', { name: 'Type' });
    await user.selectOptions(typeSelect, 'v-bit');

    // save not called yet (draft only)
    expect(source.save).not.toHaveBeenCalled();

    await act(async () => {
      await result.component.save();
    });

    expect(source.save).toHaveBeenCalledWith({
      id: 'flat-22',
      name: 'End mill 1.0 mm',
      number: 22,
      flutes: 1,
      kind: 'v-bit'
    });
    // after re-read, the recomputed fields from the store are shown
    expect(
      await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' })
    ).toBeTruthy();
    expect(
      (
        screen.getByRole('spinbutton', {
          name: 'Included angle'
        }) as HTMLInputElement
      ).value
    ).toBe('90');
    expect(
      (
        screen.getByRole('spinbutton', {
          name: 'Flat diameter'
        }) as HTMLInputElement
      ).value
    ).toBe('0.2');
  });

  it('shows the selected kind label immediately while the draft is unsaved', async () => {
    const kindOptions = [
      { schema: 'tool-kind@1', slug: 'flat-end-mill', label: 'Flat end mill' },
      { schema: 'tool-kind@1', slug: 'ball-nose', label: 'Ball nose' },
      { schema: 'tool-kind@1', slug: 'corner-radius', label: 'Corner radius' },
      { schema: 'tool-kind@1', slug: 'v-bit', label: 'V-bit' },
      { schema: 'tool-kind@1', slug: 'engraving', label: 'Engraving' },
      { schema: 'tool-kind@1', slug: 'drill', label: 'Drill' },
      { schema: 'tool-kind@1', slug: 'isolation-mill', label: 'Isolation mill' }
    ];
    const source = {
      kinds: vi.fn().mockResolvedValue(kindOptions),
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue({ ...detail }),
      save: vi.fn().mockResolvedValue(detail),
      create: vi.fn().mockResolvedValue(detail),
      duplicate: vi.fn().mockResolvedValue(detail)
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    const typeSelect = await screen.findByRole('combobox', { name: 'Type' });
    await user.selectOptions(typeSelect, 'v-bit');
    expect(screen.getByText('Unsaved')).toBeTruthy();
    // label shown comes from selected option, not stale stored label
    expect(
      (screen.getByRole('combobox', { name: 'Type' }) as HTMLSelectElement)
        .value
    ).toBe('v-bit');
    expect(source.save).not.toHaveBeenCalled();
  });

  it('surfaces a kind-save refusal as an error without losing the draft', async () => {
    const kindOptions = [
      { schema: 'tool-kind@1', slug: 'flat-end-mill', label: 'Flat end mill' },
      { schema: 'tool-kind@1', slug: 'laser', label: 'Laser' }
    ];
    const source = {
      kinds: vi.fn().mockResolvedValue(kindOptions),
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue({ ...detail }),
      save: vi.fn().mockRejectedValue({
        code: 'tool_kind_unknown',
        message: 'unknown tool kind slug: laser'
      }),
      create: vi.fn().mockResolvedValue(detail),
      duplicate: vi.fn().mockResolvedValue(detail)
    };
    const onerror = vi.fn();
    const user = userEvent.setup();
    const result = render(ToolLibraryPanel, { props: { source, onerror } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    const typeSelect = await screen.findByRole('combobox', { name: 'Type' });
    // force an option by changing value via selectOptions not possible since not in options; use fireEvent-like? skip
    // Instead: the component has the options we gave it (including laser) so select it.
    await user.selectOptions(typeSelect, 'laser');

    let ok: boolean | undefined;
    await act(async () => {
      ok = await result.component.save();
    });
    expect(ok).toBe(false);
    expect(onerror).toHaveBeenCalledWith(
      'tool_kind_unknown: unknown tool kind slug: laser'
    );
    // draft preserved: select still shows laser
    expect(
      (screen.getByRole('combobox', { name: 'Type' }) as HTMLSelectElement)
        .value
    ).toBe('laser');
  });

  it('sends only changed geometry keys on save (S12), including explicit null; refusal keeps draft', async () => {
    const kindOptions = [
      { schema: 'tool-kind@1', slug: 'flat-end-mill', label: 'Flat end mill' },
      { schema: 'tool-kind@1', slug: 'ball-nose', label: 'Ball nose' },
      { schema: 'tool-kind@1', slug: 'corner-radius', label: 'Corner radius' },
      { schema: 'tool-kind@1', slug: 'v-bit', label: 'V-bit' },
      { schema: 'tool-kind@1', slug: 'engraving', label: 'Engraving' },
      { schema: 'tool-kind@1', slug: 'drill', label: 'Drill' },
      { schema: 'tool-kind@1', slug: 'isolation-mill', label: 'Isolation mill' }
    ];
    let stored: Record<string, unknown> = { ...detail, tipRadiusMm: null };
    let rejectNext = true;
    const onerror = vi.fn();
    const source = {
      kinds: vi.fn().mockResolvedValue(kindOptions),
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi
        .fn()
        .mockImplementation(async (id: string) =>
          stored.id === id ? { ...stored } : null
        ),
      save: vi
        .fn()
        .mockImplementation(async (request: Record<string, unknown>) => {
          if (rejectNext) {
            rejectNext = false;
            throw { code: 'tool_invalid', message: 'diameter required' };
          }
          stored = { ...stored, ...request };
          return { ...stored };
        }),
      create: vi.fn().mockResolvedValue(detail),
      duplicate: vi.fn().mockResolvedValue(detail)
    };
    const user = userEvent.setup();
    const result = render(ToolLibraryPanel, { props: { source, onerror } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    // Change only diameter and clear cut length (explicit null). Do not touch others.
    const diameter = screen.getByRole('spinbutton', { name: 'Diameter' });
    await user.clear(diameter);
    await user.type(diameter, '2');
    const cutLength = screen.getByRole('spinbutton', { name: 'Cut length' });
    await user.clear(cutLength);

    // First save refused: error surfaced, draft preserved.
    let ok: boolean | undefined;
    await act(async () => {
      ok = await result.component.save();
    });
    expect(ok).toBe(false);
    expect(onerror).toHaveBeenCalledWith('tool_invalid: diameter required');
    // Draft still visible.
    expect(
      (screen.getByRole('spinbutton', { name: 'Diameter' }) as HTMLInputElement)
        .value
    ).toBe('2');
    expect(
      (
        screen.getByRole('spinbutton', {
          name: 'Cut length'
        }) as HTMLInputElement
      ).value
    ).toBe('');

    // Second save succeeds: only changed geometry keys sent, plus identity/name/number/flutes. No untouched geometry.
    await act(async () => {
      ok = await result.component.save();
    });
    expect(ok).toBe(true);
    expect(source.save).toHaveBeenLastCalledWith({
      id: 'flat-22',
      name: 'End mill 1.0 mm',
      number: 22,
      flutes: 1,
      diameterMm: 2,
      cutLengthMm: null
    });
  });

  it('choosing v-bit leaves its angle field usable (S12) and saves the drafted angle', async () => {
    const kindOptions = [
      { schema: 'tool-kind@1', slug: 'flat-end-mill', label: 'Flat end mill' },
      { schema: 'tool-kind@1', slug: 'ball-nose', label: 'Ball nose' },
      { schema: 'tool-kind@1', slug: 'corner-radius', label: 'Corner radius' },
      { schema: 'tool-kind@1', slug: 'v-bit', label: 'V-bit' },
      { schema: 'tool-kind@1', slug: 'engraving', label: 'Engraving' },
      { schema: 'tool-kind@1', slug: 'drill', label: 'Drill' },
      { schema: 'tool-kind@1', slug: 'isolation-mill', label: 'Isolation mill' }
    ];
    let stored: Record<string, unknown> = { ...detail, tipRadiusMm: null };
    const source = {
      kinds: vi.fn().mockResolvedValue(kindOptions),
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi
        .fn()
        .mockImplementation(async (id: string) =>
          stored.id === id ? { ...stored } : null
        ),
      save: vi
        .fn()
        .mockImplementation(async (request: Record<string, unknown>) => {
          stored = { ...stored, ...request };
          return { ...stored };
        }),
      create: vi.fn().mockResolvedValue(detail),
      duplicate: vi.fn().mockResolvedValue(detail)
    };
    const user = userEvent.setup();
    const result = render(ToolLibraryPanel, { props: { source } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    const typeSelect = await screen.findByRole('combobox', { name: 'Type' });
    await user.selectOptions(typeSelect, 'v-bit');

    // Angle field must be present and editable (not hidden because it was null).
    const angle = screen.getByRole('spinbutton', { name: 'Included angle' });
    await user.clear(angle);
    await user.type(angle, '60');

    await act(async () => {
      await result.component.save();
    });
    expect(source.save).toHaveBeenCalledWith({
      id: 'flat-22',
      name: 'End mill 1.0 mm',
      number: 22,
      flutes: 1,
      kind: 'v-bit',
      includedAngleDeg: 60
    });
  });

  it('reloads the tree after a successful save so the edited row matches the store', async () => {
    let stored: Record<string, unknown> = { ...detail };
    const currentTree = () => ({
      schema: 'tool-tree@1',
      groups: [
        {
          kind: 'flat-end-mill',
          label: 'Flat end mill',
          count: 1,
          tools: [
            {
              id: 'flat-22',
              number: stored.number,
              name: stored.name,
              meta: '1F'
            }
          ]
        }
      ]
    });
    bridge(async (command, args) => {
      if (command === 'tool_library_tree') return currentTree();
      if (command === 'tool_detail') {
        const { id } = args as { id: string };
        return stored.id === id ? { ...stored } : null;
      }
      if (command === 'tool_library_save') {
        const { request } = args as { request: SavedTool };
        stored = { ...stored, ...request };
        return { ...stored };
      }
      throw new Error(`no bridge for ${command}`);
    });

    const user = userEvent.setup();
    const result = render(ToolLibraryPanel);
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', {
      level: 4,
      name: 'End mill 1.0 mm'
    });

    const name = screen.getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.type(name, 'Renamed by the operator');

    await act(async () => {
      await result.component.save();
    });

    expect(
      await screen.findByRole('button', { name: /Renamed by the operator/ })
    ).toBeTruthy();
    expect(
      screen.queryByRole('button', { name: /End mill 1.0 mm/ })
    ).toBeNull();
  });

  it('imports tools (add) with the exact request and reloads the tree', async () => {
    const onnotice = vi.fn();
    const importedTree = {
      schema: 'tool-tree@1',
      groups: [
        {
          kind: 'flat-end-mill',
          label: 'Flat end mill',
          count: 3,
          tools: [
            ...tree.groups[0].tools,
            { id: 'flat-new', number: 7, name: 'New', meta: '1F' }
          ]
        },
        tree.groups[1]
      ]
    };
    let treeReads = 0;
    const source = {
      tree: vi.fn().mockImplementation(async () => {
        treeReads += 1;
        return treeReads === 1 ? tree : importedTree;
      }),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      duplicate: vi.fn(),
      import: vi.fn().mockResolvedValue({
        schema: 'tool-library-import@1',
        added: 1,
        skipped: 2,
        replaced: 0
      }),
      export: vi.fn(),
      pickImportFile: vi.fn().mockResolvedValue('/tmp/lib.json'),
      pickExportFile: vi.fn(),
      confirmReplace: vi.fn(),
      peekFile: vi.fn()
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source, onnotice } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    await user.click(screen.getByRole('button', { name: 'Import…' }));

    await waitFor(() =>
      expect(source.import).toHaveBeenCalledWith({
        path: '/tmp/lib.json',
        mode: 'add'
      })
    );
    expect(source.pickImportFile).toHaveBeenCalledTimes(1);
    expect(source.confirmReplace).not.toHaveBeenCalled();
    expect(onnotice).toHaveBeenCalledWith('Imported 1 tool, skipped 2.');
    await waitFor(() => expect(source.tree).toHaveBeenCalledTimes(2));
  });

  it('does nothing when import file picker is cancelled', async () => {
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      import: vi.fn(),
      pickImportFile: vi.fn().mockResolvedValue(null),
      confirmReplace: vi.fn()
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(screen.getByRole('button', { name: 'Import…' }));
    await waitFor(() => expect(source.pickImportFile).toHaveBeenCalled());
    expect(source.import).not.toHaveBeenCalled();
  });

  it('replace asks for confirmation with counts and invokes only after confirm', async () => {
    const onnotice = vi.fn();
    const replacedTree = {
      schema: 'tool-tree@1',
      groups: [
        {
          kind: 'v-bit',
          label: 'V-bit',
          count: 1,
          tools: [{ id: 'v1', number: 1, name: 'V 30', meta: '0.1' }]
        }
      ]
    };
    let treeReads = 0;
    const source = {
      tree: vi.fn().mockImplementation(async () => {
        treeReads += 1;
        return treeReads === 1 ? tree : replacedTree;
      }),
      detail: vi.fn().mockResolvedValue(detail),
      save: vi.fn(),
      create: vi.fn(),
      duplicate: vi.fn(),
      import: vi.fn().mockResolvedValue({
        schema: 'tool-library-import@1',
        added: 2,
        skipped: 0,
        replaced: 3
      }),
      export: vi.fn(),
      pickImportFile: vi.fn().mockResolvedValue('/tmp/repl.json'),
      pickExportFile: vi.fn(),
      confirmReplace: vi.fn().mockResolvedValue(true),
      peekFile: vi.fn().mockResolvedValue({
        schema: 'tool-library-import-peek@1',
        count: 2,
        fingerprint: 'abc123'
      })
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source, onnotice } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    await user.click(screen.getByRole('button', { name: 'Replace…' }));

    await waitFor(() => expect(source.confirmReplace).toHaveBeenCalled());
    const msg = (source.confirmReplace.mock.calls[0] as [string])[0];
    expect(msg).toContain('3 tools');
    expect(msg).toContain('2 tools');
    expect(source.confirmReplace.mock.invocationCallOrder[0]).toBeLessThan(
      source.import.mock.invocationCallOrder[0]
    );
    expect(source.import).toHaveBeenCalledWith({
      path: '/tmp/repl.json',
      mode: 'replace',
      expectedFingerprint: 'abc123'
    });
    expect(onnotice).toHaveBeenCalledWith('Replaced library with 2 tools.');
  });

  it('does not offer replace when the source cannot peek the file (135 S5)', async () => {
    // Without a peek there is no fingerprint to bind the destructive replace to, so the action is
    // not offered at all rather than importing unconfirmed bytes.
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      import: vi.fn(),
      pickImportFile: vi.fn(),
      confirmReplace: vi.fn()
    };
    render(ToolLibraryPanel, { props: { source } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    const replace = screen.getByRole('button', { name: 'Replace…' });
    expect((replace as HTMLButtonElement).disabled).toBe(true);
    expect(source.pickImportFile).not.toHaveBeenCalled();
    expect(source.confirmReplace).not.toHaveBeenCalled();
    expect(source.import).not.toHaveBeenCalled();
  });

  it('aborts through the error line when the peek yields no fingerprint (135 S5)', async () => {
    const onerror = vi.fn();
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      import: vi.fn(),
      pickImportFile: vi.fn().mockResolvedValue('/tmp/repl.json'),
      // A peek that answers a count but no fingerprint: nothing to confirm the replace against.
      peekFile: vi.fn().mockResolvedValue({
        schema: 'tool-library-import-peek@1',
        count: 2
      }),
      confirmReplace: vi.fn()
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source, onerror } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    await user.click(screen.getByRole('button', { name: 'Replace…' }));

    await waitFor(() =>
      expect(source.peekFile).toHaveBeenCalledWith('/tmp/repl.json')
    );
    await waitFor(() => expect(onerror).toHaveBeenCalled());
    expect(source.confirmReplace).not.toHaveBeenCalled();
    expect(source.import).not.toHaveBeenCalled();
  });

  it('declined replace or cancelled dialog invokes nothing destructive', async () => {
    const sourceDeclined = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      import: vi.fn(),
      pickImportFile: vi.fn().mockResolvedValue('/tmp/repl.json'),
      confirmReplace: vi.fn().mockResolvedValue(false),
      peekFile: vi.fn().mockResolvedValue({
        schema: 'tool-library-import-peek@1',
        count: 1,
        fingerprint: 'abc123'
      })
    };
    const user = userEvent.setup();
    const { unmount } = render(ToolLibraryPanel, {
      props: { source: sourceDeclined }
    });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(screen.getByRole('button', { name: 'Replace…' }));
    await waitFor(() =>
      expect(sourceDeclined.confirmReplace).toHaveBeenCalled()
    );
    expect(sourceDeclined.import).not.toHaveBeenCalled();
    unmount();

    const sourceCancelled = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      import: vi.fn(),
      pickImportFile: vi.fn().mockResolvedValue(null),
      confirmReplace: vi.fn(),
      peekFile: vi.fn().mockResolvedValue({
        schema: 'tool-library-import-peek@1',
        count: 1,
        fingerprint: 'abc123'
      })
    };
    render(ToolLibraryPanel, { props: { source: sourceCancelled } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    const user2 = userEvent.setup();
    await user2.click(screen.getByRole('button', { name: 'Replace…' }));
    await waitFor(() =>
      expect(sourceCancelled.pickImportFile).toHaveBeenCalled()
    );
    expect(sourceCancelled.confirmReplace).not.toHaveBeenCalled();
    expect(sourceCancelled.import).not.toHaveBeenCalled();
  });

  it('host refusal of a replace (tool_import_fingerprint_required) reaches the error line and changes nothing', async () => {
    // The panel sends the fingerprint, but the host can still refuse the replace; the refusal is not
    // a partial success, so the selection, the tree and the notice line stay exactly as they were.
    const onerror = vi.fn();
    const onnotice = vi.fn();
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(detail),
      save: vi.fn(),
      create: vi.fn(),
      import: vi.fn().mockRejectedValue({
        code: 'tool_import_fingerprint_required',
        message:
          'this replace would destroy the tools the library already holds, but the request carries no fingerprint'
      }),
      pickImportFile: vi.fn().mockResolvedValue('/tmp/repl.json'),
      confirmReplace: vi.fn().mockResolvedValue(true),
      peekFile: vi.fn().mockResolvedValue({
        schema: 'tool-library-import-peek@1',
        count: 1,
        fingerprint: 'abc123'
      })
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source, onerror, onnotice } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    await user.click(screen.getByRole('button', { name: 'Replace…' }));

    // The host's own message is what the operator reads, on the dialog's existing error line.
    await waitFor(() =>
      expect(onerror).toHaveBeenCalledWith(
        'tool_import_fingerprint_required: this replace would destroy the tools the library already holds, but the request carries no fingerprint'
      )
    );
    // Nothing was replaced, so nothing is cleared and nothing is re-read.
    expect(rowOf(/T22\b/).getAttribute('aria-current')).toBe('true');
    expect(
      screen.getByRole('heading', { level: 4, name: 'End mill 1.0 mm' })
    ).toBeTruthy();
    expect(source.tree).toHaveBeenCalledTimes(1);
    expect(onnotice).not.toHaveBeenCalled();
  });

  it('replace clears a selection that no longer exists', async () => {
    const replacedTree = {
      schema: 'tool-tree@1',
      groups: [
        {
          kind: 'v-bit',
          label: 'V-bit',
          count: 1,
          tools: [{ id: 'v1', number: 1, name: 'V 30', meta: '0.1' }]
        }
      ]
    };
    let treeReads = 0;
    const source = {
      tree: vi.fn().mockImplementation(async () => {
        treeReads += 1;
        return treeReads === 1 ? tree : replacedTree;
      }),
      detail: vi.fn().mockResolvedValue(detail),
      save: vi.fn(),
      create: vi.fn(),
      duplicate: vi.fn(),
      import: vi.fn().mockResolvedValue({
        schema: 'tool-library-import@1',
        added: 1,
        skipped: 0,
        replaced: 3
      }),
      export: vi.fn(),
      pickImportFile: vi.fn().mockResolvedValue('/tmp/repl.json'),
      confirmReplace: vi.fn().mockResolvedValue(true),
      peekFile: vi.fn().mockResolvedValue({
        schema: 'tool-library-import-peek@1',
        count: 1,
        fingerprint: 'deadbeef'
      })
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    await user.click(rowOf(/T22\b/));
    await screen.findByRole('heading', { level: 4, name: 'End mill 1.0 mm' });

    await user.click(screen.getByRole('button', { name: 'Replace…' }));

    await waitFor(() =>
      expect(source.import).toHaveBeenCalledWith({
        path: '/tmp/repl.json',
        mode: 'replace',
        expectedFingerprint: 'deadbeef'
      })
    );
    // Selection and detail are cleared because the selected tool may no longer exist.
    await waitFor(() =>
      expect(
        screen.queryByRole('heading', { level: 4, name: 'End mill 1.0 mm' })
      ).toBeNull()
    );
    expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
    expect(
      (screen.getByRole('button', { name: /Duplicate/i }) as HTMLButtonElement)
        .disabled
    ).toBe(true);
    expect(screen.queryByText('Valid')).toBeNull();
    // The tree still rendered after reload.
    expect(screen.getByRole('button', { name: /V 30/ })).toBeTruthy();
  });

  it('invalid-file import surfaces error and the tree survives', async () => {
    const onerror = vi.fn();
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      import: vi.fn().mockRejectedValue({
        code: 'tool_import_malformed_json',
        message: 'not json'
      }),
      pickImportFile: vi.fn().mockResolvedValue('/tmp/bad.json'),
      confirmReplace: vi.fn()
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source, onerror } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    await user.click(screen.getByRole('button', { name: 'Import…' }));

    await waitFor(() =>
      expect(onerror).toHaveBeenCalledWith(
        'tool_import_malformed_json: not json'
      )
    );
    expect(
      screen.getByRole('heading', { level: 5, name: /^End mills\b/ })
    ).toBeTruthy();
    expect(rowOf(/T22\b/)).toBeTruthy();
  });

  it('exports with the chosen path and reports the count', async () => {
    const onnotice = vi.fn();
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      export: vi
        .fn()
        .mockResolvedValue({ schema: 'tool-library-export@1', count: 3 }),
      pickExportFile: vi.fn().mockResolvedValue('/tmp/out.json')
    };
    const user = userEvent.setup();
    render(ToolLibraryPanel, { props: { source, onnotice } });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    await user.click(screen.getByRole('button', { name: 'Export…' }));

    await waitFor(() =>
      expect(source.export).toHaveBeenCalledWith({ path: '/tmp/out.json' })
    );
    expect(onnotice).toHaveBeenCalledWith('Exported 3 tools.');
  });
});
