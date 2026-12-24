import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { CamOperation } from '../workbench/workbench.svelte';
import {
  selectBrowserObject,
  selectOperation,
  setOperations,
  setStatus,
  workbenchState
} from '../workbench/workbench.svelte';
import OperationInspector from './OperationInspector.svelte';

// Organism contract (095 T4, S5 + S7 / 129 T4): the Inspector shows the artboard's operation fields
// with its exact labels and, for every value the app does not know, an em dash instead of a plausible
// constant. 129 T4 makes it editable: the name and the bound tool are the two authoring steps whose
// whole input is published, and each one sends its own command and then renders the *answer*
// (`cam-operations@1`), never a local guess. The «Estado» block shows the real workbench status.
/** The drilling operation as `cam-operations@2` publishes it verbatim. */
const drillingOperation = {
  kind: 'drilling',
  cut_depth: -1.8,
  peck_depth: 0,
  dwell: 0
};

/** The isolation operation as `cam-operations@2` publishes it verbatim. */
const isolationOperation = {
  kind: 'isolation',
  passes: 1,
  overlap: 0.5,
  direction: 'climb',
  isolation_kind: 'full',
  cut_depth: 0.1,
  keep_pours: false
};

const known: CamOperation = {
  id: 'op-2',
  index: 2,
  name: 'Drill 0.8 / 1.0',
  operationType: 'drilling',
  tool: 'T1',
  operation: drillingOperation,
  zCutMm: -1.8,
  plungeFeedMmPerMin: 120,
  spindleRpm: 12000,
  hits: 6,
  durationS: 42
};

const unknown: CamOperation = {
  id: 'op-3',
  index: 3,
  name: 'Isolation top',
  operationType: 'isolation',
  tool: 'T2',
  operation: null,
  zCutMm: null,
  plungeFeedMmPerMin: null,
  spindleRpm: null,
  hits: null,
  durationS: null
};

/** A source layer as the Browser publishes it: the selection a new toolpath is authored from. */
const layerRow = {
  kind: 'source' as const,
  id: 'l1',
  name: 'top.gtl',
  role: 'copper_top',
  side: 'top',
  visible: true,
  entityCount: 1284,
  authorableOperations: ['isolation', 'non_copper_clear', 'cutout'],
  provenance: null
};

const sectionOf = (title: string) =>
  screen
    .getByRole('heading', { level: 3, name: title })
    .closest('section') as HTMLElement;

/** One `CamOperationDto` as `cam-operations@1` serializes it. */
function operationRow(over: Record<string, unknown> = {}) {
  return {
    id: 'op-2',
    index: 2,
    name: 'Drill 0.8 / 1.0',
    operationType: 'drilling',
    tool: 'T1',
    operation: drillingOperation,
    zCutMm: -1.8,
    plungeFeedMmPerMin: null,
    spindleRpm: null,
    hits: null,
    durationS: null,
    ...over
  };
}

const operationsPayload = (operations: unknown[]) => ({
  schema: 'cam-operations@1',
  operations
});

/** The tool tree `tool_library_tree` answers: the only published list of tools to bind. */
const toolTree = {
  schema: 'tool-tree@1',
  groups: [
    {
      kind: 'flat-end-mill',
      label: 'Flat end mill',
      count: 2,
      tools: [
        { id: 'tool-1', number: 1, name: 'Flat 0.8 mm', meta: '1F' },
        { id: 'tool-2', number: 2, name: 'Flat 0.4 mm', meta: '2F' }
      ]
    },
    {
      kind: 'drill',
      label: 'Drill',
      count: 1,
      tools: [
        { id: 'tool-9', number: null, name: 'Unnumbered drill', meta: '118°' }
      ]
    }
  ]
};

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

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

/** Every command a test saw, minus the mount-time tool read every Inspector performs. */
function writesIn(calls: [string, unknown][]): [string, unknown][] {
  return calls.filter(([cmd]) => cmd !== 'tool_library_tree');
}

/** A bridge that answers the tool tree and hands every other command to `answer`. */
function bridgeWith(
  calls: [string, unknown][],
  answer: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>
): () => void {
  return installBridge(async (cmd, args) => {
    calls.push([cmd, args]);
    if (cmd === 'tool_library_tree') return toolTree;
    return answer(cmd, args);
  });
}

describe('OperationInspector', () => {
  let restore: (() => void) | null = null;

  beforeEach(() => {
    workbenchState.operations = [];
    workbenchState.selectedOperationId = null;
    workbenchState.browserSources = [];
    workbenchState.browserSelectedId = null;
    workbenchState.collapsedSections = [];
    workbenchState.operationsLoad = { status: 'idle' };
    workbenchState.operationsRefusal = null;
    setStatus('Ready', 'ok');
  });

  afterEach(() => {
    restore?.();
    restore = null;
  });

  it('shows an honest empty state when no operation is selected', () => {
    render(OperationInspector);

    expect(
      screen.getByRole('heading', { level: 2, name: 'Inspector' })
    ).toBeTruthy();

    const operacion = sectionOf('Operation');
    const empty = operacion.querySelector('[data-empty="operation"]');
    expect(empty).not.toBeNull();
    expect(empty?.textContent).toMatch(/No toolpath selected/);

    // No field is rendered for an operation the app does not have, so no plausible constant either.
    expect(within(operacion).queryByText('Type')).toBeNull();
    expect(within(operacion).queryByText('Drill cycle G81')).toBeNull();
    expect(within(operacion).queryByText('120')).toBeNull();
    // No toolpath selected means no editing controls either.
    expect(
      screen.queryByRole('heading', { level: 3, name: 'Toolpath' })
    ).toBeNull();
  });

  it('renders the exact field labels and values of the selected operation', () => {
    setOperations([known]);
    selectOperation('op-2');
    render(OperationInspector);

    const inspector = screen.getByLabelText('Inspector');
    expect(within(inspector).getByText('Drill 0.8 / 1.0')).toBeTruthy();

    for (const label of [
      'Type',
      'Tool',
      'Z cut',
      'Feed plunge',
      'Spindle',
      'Hits',
      'Time'
    ]) {
      expect(within(inspector).getAllByText(label).length).toBeGreaterThan(0);
    }

    expect(within(inspector).getByText('drilling')).toBeTruthy();
    expect(within(inspector).getByText('T1')).toBeTruthy();
    expect(within(inspector).getByText('-1.8')).toBeTruthy();
    expect(within(inspector).getByText('120')).toBeTruthy();
    expect(within(inspector).getByText('mm/min')).toBeTruthy();
    expect(within(inspector).getByText('12000')).toBeTruthy();
    expect(within(inspector).getByText('rpm')).toBeTruthy();
    expect(within(inspector).getByText('6')).toBeTruthy();
    expect(within(inspector).getByText('0:42')).toBeTruthy();
  });

  // The invariant the panel owes the operator: for an operation whose parameters the app does not
  // have, every labelled value reads as unknown and no plausible number or unit is rendered. The
  // published payload carries `null` for all five of them (`src-tauri/src/lib.rs:286-295`).
  it('renders no fabricated value for the parameters the operation does not expose', () => {
    setOperations([unknown]);
    selectOperation('op-3');
    render(OperationInspector);

    const inspector = screen.getByLabelText('Inspector');

    const fieldValue = (label: string): string => {
      const labelEl = within(inspector).getByText(label);
      const box = labelEl.parentElement as HTMLElement;
      return (box.textContent ?? '').replace(label, '').trim();
    };
    const rowValue = (label: string): string => {
      const term = within(inspector).getByText(label);
      return term.nextElementSibling?.textContent?.trim() ?? '';
    };

    for (const label of ['Type', 'Tool', 'Z cut', 'Feed plunge', 'Spindle']) {
      // 'Type' is published and present; the rest of these four are the operation's own and are not.
      if (label === 'Type') continue;
      expect(fieldValue(label) !== '').toBe(true);
    }
    // Z cut, feed plunge and spindle are absent in this payload: an em dash and no unit.
    const zCut = within(inspector)
      .getByText('Z cut')
      .closest('[data-field]') as HTMLElement;
    expect(zCut.textContent?.replace('Z cut', '').trim()).toBe('—');
    const feed = within(inspector)
      .getByText('Feed plunge')
      .closest('[data-field]') as HTMLElement;
    expect(feed.textContent?.replace('Feed plunge', '').trim()).toBe('—');
    const spindle = within(inspector)
      .getByText('Spindle')
      .closest('[data-field]') as HTMLElement;
    expect(spindle.textContent?.replace('Spindle', '').trim()).toBe('—');

    for (const label of ['Hits', 'Time']) {
      expect(rowValue(label), `${label} shows a fabricated value`).toBe('—');
    }

    // No unit is claimed for a value the app does not have, and none of the artboard's sample
    // parameters leak into the panel.
    expect(within(inspector).queryByText('mm')).toBeNull();
    expect(within(inspector).queryByText('mm/min')).toBeNull();
    expect(within(inspector).queryByText('rpm')).toBeNull();
    expect(within(inspector).queryByText('-1.8')).toBeNull();
    expect(within(inspector).queryByText('12000')).toBeNull();
    expect(within(inspector).queryByText('0:42')).toBeNull();
  });

  // A toolpath the payload reports without an operation type or a tool is kept, not hidden: the
  // store leaves the field `null` rather than dropping the row (`workbench.svelte.ts`, missing
  // fields stay absence). Absence has one rendering in this panel — the em dash — and its
  // accessible name says the value was not reported, so a screen reader never lands on an empty
  // region where a value belongs.
  it('renders an absent operation type and tool as an em dash named as not reported', () => {
    setOperations([{ ...unknown, operationType: null, tool: null }]);
    selectOperation('op-3');
    render(OperationInspector);

    const inspector = screen.getByLabelText('Inspector');
    const fieldBox = (label: string): HTMLElement =>
      within(inspector).getByText(label).closest('[data-field]') as HTMLElement;

    expect(fieldBox('Type').textContent?.replace('Type', '').trim()).toBe('—');
    expect(fieldBox('Tool').textContent?.replace('Tool', '').trim()).toBe('—');

    // The dash is not a blank to a screen reader: each one is named as a value that was not
    // reported, the way the Browser names its unknown-kind badge.
    expect(
      within(inspector).getByLabelText('Operation type not reported')
        .textContent
    ).toBe('—');
    expect(
      within(inspector).getByLabelText('Tool not reported').textContent
    ).toBe('—');
  });

  it('renders the real workbench status message in the Status block', async () => {
    setStatus('Valid toolpath, no collisions detected', 'ok');
    render(OperationInspector);

    const estado = sectionOf('Status');
    expect(
      within(estado).getByText('Valid toolpath, no collisions detected')
    ).toBeTruthy();

    setStatus('Error: no document open', 'error');
    await waitFor(() =>
      expect(
        within(sectionOf('Status')).getByText('Error: no document open')
      ).toBeTruthy()
    );
  });

  // 129 T4: renaming sends `toolpath_set_name` with the flat body the command proved, and the panel
  // then renders the operations document the command answered with — including the toolpath it did
  // not touch. The store does not patch the row from the request.
  it('renames through toolpath_set_name and renders the answer, not the request', async () => {
    const user = userEvent.setup();
    setOperations([known]);
    selectOperation('op-2');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        // The command answers the whole list, re-indexed: the panel must show *this*.
        operationRow({ name: 'Spindle side', index: 1 }),
        operationRow({
          id: 'op-9',
          index: 2,
          name: 'Returned by the command',
          operationType: 'cutout',
          tool: 'T2',
          zCutMm: -1.6
        })
      ])
    );

    render(OperationInspector);

    const name = screen.getByLabelText('Name') as HTMLInputElement;
    expect(name.value).toBe('Drill 0.8 / 1.0');
    await user.clear(name);
    await user.type(name, 'Spindle side');
    await user.click(screen.getByRole('button', { name: 'Apply' }));

    // The renamed toolpath now reads the name the command stored, in the panel's heading too.
    await waitFor(() =>
      expect(
        within(screen.getByLabelText('Inspector')).getByText('Spindle side')
      ).toBeTruthy()
    );
    // The mount-time tool read is not what this test is about: the mutations are.
    expect(writesIn(calls)).toEqual([
      ['toolpath_set_name', { toolpathId: 'op-2', name: 'Spindle side' }]
    ]);
    // The renamed toolpath is the returned one, index included.
    expect(workbenchState.operations.map(o => [o.id, o.name, o.index])).toEqual(
      [
        ['op-2', 'Spindle side', 1],
        ['op-9', 'Returned by the command', 2]
      ]
    );
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('shows a refusal as the command wrote it and leaves the panel unchanged', async () => {
    const user = userEvent.setup();
    setOperations([known]);
    selectOperation('op-2');

    restore = bridgeWith([], async () => {
      throw {
        code: 'toolpath_command_refused',
        message: "a toolpath's name must not be empty"
      };
    });

    render(OperationInspector);

    const name = screen.getByLabelText('Name') as HTMLInputElement;
    await user.clear(name);
    await user.type(name, '   ');
    await user.click(screen.getByRole('button', { name: 'Apply' }));

    const refusal = await screen.findByText(
      "a toolpath's name must not be empty"
    );
    expect(refusal.closest('[data-refusal]')?.getAttribute('data-code')).toBe(
      'toolpath_command_refused'
    );
    // Untouched: the operation still reads what the payload said, not what the draft hoped.
    expect(workbenchState.operations).toEqual([known]);
    expect(screen.getByLabelText('Name')).toHaveProperty(
      'value',
      'Drill 0.8 / 1.0'
    );
  });

  it('binds a tool from the library tree and renders the tool the command returned', async () => {
    const user = userEvent.setup();
    setOperations([known]);
    selectOperation('op-2');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([operationRow({ tool: 'T2', name: 'Drill 0.8 / 1.0' })])
    );

    render(OperationInspector);

    const select = (await screen.findByLabelText('Tool')) as HTMLSelectElement;
    // The current binding is the tool id the payload publishes.
    expect(select.value).toBe('tool-1');
    // A tool the library holds without a program number cannot be bound, and says so.
    const unnumbered = within(select).getByRole('option', {
      name: /Unnumbered drill/
    }) as HTMLOptionElement;
    expect(unnumbered.disabled).toBe(true);
    expect(unnumbered.textContent).toMatch(/no tool number/);

    await user.selectOptions(select, 'tool-2');

    await waitFor(() => expect(workbenchState.operations[0].tool).toBe('T2'));
    expect(writesIn(calls)).toEqual([
      [
        'toolpath_set_tool',
        { toolpathId: 'op-2', toolId: 'tool-2', toolNumber: 2 }
      ]
    ]);
  });

  it('deletes the toolpath through toolpath_delete and renders the answer', async () => {
    const user = userEvent.setup();
    setOperations([known]);
    selectOperation('op-2');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([]));

    render(OperationInspector);
    await user.click(screen.getByRole('button', { name: 'Delete toolpath' }));

    await waitFor(() =>
      expect(
        sectionOf('Operation').querySelector('[data-empty="operation"]')
      ).not.toBeNull()
    );
    expect(writesIn(calls)).toEqual([
      ['toolpath_delete', { toolpathId: 'op-2' }]
    ]);
  });

  it('says why no tool can be bound outside the desktop app', async () => {
    setOperations([known]);
    selectOperation('op-2');

    const w = window as unknown as Record<string, unknown>;
    const prev = w.__TAURI_INTERNALS__;
    delete w.__TAURI_INTERNALS__;
    try {
      render(OperationInspector);
      const note = await screen.findByText(/tool list/i);
      expect(
        note.closest('[data-unavailable]')?.getAttribute('data-unavailable')
      ).toBe('tool-list');
      expect(screen.queryByLabelText('Tool')).toBeNull();
    } finally {
      if (prev !== undefined) w.__TAURI_INTERNALS__ = prev;
    }
  });

  it('formats a structured tool-list refusal as a readable message', async () => {
    setOperations([known]);
    selectOperation('op-2');
    restore = installBridge(async cmd => {
      if (cmd === 'tool_library_tree') {
        throw {
          code: 'tool_library_unreadable',
          message:
            'tool library tools.sqlite cannot be used: it is in WAL journal mode'
        };
      }
      return operationsPayload([known]);
    });

    render(OperationInspector);
    const note = await screen.findByText(/The tool list is not available:/);
    expect(note.textContent).toBe(
      'The tool list is not available: tool_library_unreadable: tool library tools.sqlite cannot be used: it is in WAL journal mode'
    );
    expect(note.textContent).not.toContain('[object Object]');
    expect(screen.queryByLabelText('Tool')).toBeNull();
  });

  // 129 T4 (S4, S6): the create action. The Browser's selection addresses a layer, and the form
  // turns it into a toolpath. A new toolpath has no parameters until the operator supplies them, so
  // every field starts unset and a submit with one missing is refused, naming it — no depth or
  // overlap is prefilled.
  it('creates a toolpath from the selected layer and renders the returned document', async () => {
    const user = userEvent.setup();
    workbenchState.operations = [];
    workbenchState.browserSources = [layerRow];
    selectBrowserObject('l1');

    const created = { ...isolationOperation, passes: 2, cut_depth: 0.18 };
    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'TP-TOP-ISOLATION',
          name: 'Top isolation',
          operationType: 'isolation',
          operation: created,
          zCutMm: 0.18
        })
      ])
    );

    render(OperationInspector);
    await user.type(
      (await screen.findByLabelText('Name')) as HTMLInputElement,
      'Top isolation'
    );
    await user.selectOptions(screen.getByLabelText('Operation'), 'isolation');
    await user.selectOptions(
      (await screen.findByLabelText('Tool')) as HTMLSelectElement,
      'tool-1'
    );
    await user.type(screen.getByLabelText('Passes'), '2');
    await user.type(screen.getByLabelText('Overlap'), '0.5');
    await user.selectOptions(screen.getByLabelText('Direction'), 'climb');
    await user.selectOptions(screen.getByLabelText('Isolation kind'), 'full');
    await user.type(screen.getByLabelText('Cut depth'), '0.18');
    await user.selectOptions(screen.getByLabelText('Keep pours'), 'false');
    await user.click(screen.getByRole('button', { name: 'Create toolpath' }));

    await waitFor(() =>
      expect(workbenchState.selectedOperationId).toBe('TP-TOP-ISOLATION')
    );
    // One request, nested under `request`, addressing the layer rather than entity ids.
    expect(writesIn(calls)).toEqual([
      [
        'toolpath_add',
        {
          request: {
            toolpathId: 'TP-TOP-ISOLATION',
            name: 'Top isolation',
            layerId: 'l1',
            toolId: 'tool-1',
            toolNumber: 1,
            operation: created
          }
        }
      ]
    ]);
    // The panel renders the answer: the operation the command published, and its cut depth.
    const inspector = screen.getByLabelText('Inspector');
    expect(within(inspector).getByText('Top isolation')).toBeTruthy();
    expect(within(inspector).getByText('isolation')).toBeTruthy();
    expect(workbenchState.operations[0].zCutMm).toBe(0.18);
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('refuses to create while a required parameter is unset, naming every missing one', async () => {
    const user = userEvent.setup();
    workbenchState.operations = [];
    workbenchState.browserSources = [layerRow];
    selectBrowserObject('l1');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([]));

    render(OperationInspector);
    await user.type(
      (await screen.findByLabelText('Name')) as HTMLInputElement,
      'Top isolation'
    );
    await user.selectOptions(screen.getByLabelText('Operation'), 'isolation');
    await user.selectOptions(
      (await screen.findByLabelText('Tool')) as HTMLSelectElement,
      'tool-1'
    );
    // Passes and cut depth are filled; the rest are not, and overlap is never given a default.
    await user.type(screen.getByLabelText('Passes'), '1');
    await user.type(screen.getByLabelText('Cut depth'), '0.1');
    await user.click(screen.getByRole('button', { name: 'Create toolpath' }));

    const missing = await screen.findByText(/^Missing: /);
    for (const label of [
      'Overlap',
      'Direction',
      'Isolation kind',
      'Keep pours'
    ]) {
      expect(missing.textContent).toContain(label);
    }
    // Filled fields are not named, and nothing was sent.
    expect(missing.textContent).not.toContain('Passes');
    expect(missing.textContent).not.toContain('Cut depth');
    expect(calls.filter(([cmd]) => cmd === 'toolpath_add')).toEqual([]);
    expect(workbenchState.operations).toEqual([]);
  });

  it('offers only the operation variants this panel has a form for', async () => {
    const user = userEvent.setup();
    workbenchState.operations = [];
    workbenchState.browserSources = [layerRow];
    selectBrowserObject('l1');
    render(OperationInspector);

    const select = (await screen.findByLabelText(
      'Operation'
    )) as HTMLSelectElement;
    expect(Array.from(select.options).map(option => option.value)).toEqual([
      '',
      'isolation',
      'non_copper_clear',
      'cutout'
    ]);
    // Paint and panelize have no authoring strategy at all, so no form offers them.
    for (const refused of ['paint', 'panelize']) {
      expect(
        within(select).queryByRole('option', { name: refused })
      ).toBeNull();
    }
    await user.selectOptions(select, 'cutout');
    expect(screen.getByLabelText('Margin')).toBeTruthy();
  });

  // 154 T4 (S2, gap B1): non-copper clearing is the FlatCAM clearing flow, so the Inspector has to
  // author it from a selected layer through `toolpath_add` with the model's own serde field names.
  // `copper_offset` is the one optional field: leaving it blank sends `null`, not an invented 0.
  it('creates a non_copper_clear toolpath with copper_offset left unset', async () => {
    const user = userEvent.setup();
    workbenchState.operations = [];
    workbenchState.browserSources = [layerRow];
    selectBrowserObject('l1');

    const created = {
      kind: 'non_copper_clear',
      overlap: 0.6,
      margin: 0.5,
      method: 'standard',
      connect: true,
      contour: false,
      copper_offset: null,
      direction: 'climb',
      cut_depth: 0.1,
      rest: false
    };
    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'TP-CLEAR-NON-COPPER',
          name: 'Clear non-copper',
          operationType: 'non_copper_clear',
          operation: created,
          zCutMm: 0.1
        })
      ])
    );

    render(OperationInspector);
    await user.type(
      (await screen.findByLabelText('Name')) as HTMLInputElement,
      'Clear non-copper'
    );
    await user.selectOptions(
      screen.getByLabelText('Operation'),
      'non_copper_clear'
    );
    await user.selectOptions(
      (await screen.findByLabelText('Tool')) as HTMLSelectElement,
      'tool-1'
    );
    await user.type(screen.getByLabelText('Overlap'), '0.6');
    await user.type(screen.getByLabelText('Margin'), '0.5');
    await user.selectOptions(screen.getByLabelText('Method'), 'standard');
    await user.selectOptions(screen.getByLabelText('Connect'), 'true');
    await user.selectOptions(screen.getByLabelText('Contour'), 'false');
    // Copper offset is optional: leaving it blank is not a missing parameter.
    await user.selectOptions(screen.getByLabelText('Direction'), 'climb');
    await user.type(screen.getByLabelText('Cut depth'), '0.1');
    await user.selectOptions(screen.getByLabelText('Rest'), 'false');
    await user.click(screen.getByRole('button', { name: 'Create toolpath' }));

    await waitFor(() =>
      expect(workbenchState.selectedOperationId).toBe('TP-CLEAR-NON-COPPER')
    );
    expect(writesIn(calls)).toEqual([
      [
        'toolpath_add',
        {
          request: {
            toolpathId: 'TP-CLEAR-NON-COPPER',
            name: 'Clear non-copper',
            layerId: 'l1',
            toolId: 'tool-1',
            toolNumber: 1,
            operation: created
          }
        }
      ]
    ]);
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('refuses a non_copper_clear create while a required field is unset, without naming copper_offset', async () => {
    const user = userEvent.setup();
    workbenchState.operations = [];
    workbenchState.browserSources = [layerRow];
    selectBrowserObject('l1');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([]));

    render(OperationInspector);
    await user.type(
      (await screen.findByLabelText('Name')) as HTMLInputElement,
      'Clear non-copper'
    );
    await user.selectOptions(
      screen.getByLabelText('Operation'),
      'non_copper_clear'
    );
    await user.selectOptions(
      (await screen.findByLabelText('Tool')) as HTMLSelectElement,
      'tool-1'
    );
    await user.click(screen.getByRole('button', { name: 'Create toolpath' }));

    const missing = await screen.findByText(/^Missing: /);
    for (const label of [
      'Overlap',
      'Margin',
      'Method',
      'Connect',
      'Contour',
      'Direction',
      'Cut depth',
      'Rest'
    ]) {
      expect(missing.textContent).toContain(label);
    }
    expect(missing.textContent).not.toContain('Copper offset');
    expect(calls.filter(([cmd]) => cmd === 'toolpath_add')).toEqual([]);
  });

  it('saves a non_copper_clear edit whole, including clearing copper_offset to null', async () => {
    const user = userEvent.setup();
    const stored = {
      kind: 'non_copper_clear',
      overlap: 0.6,
      margin: 0.5,
      method: 'standard',
      connect: false,
      contour: true,
      copper_offset: 0.2,
      direction: 'climb',
      cut_depth: 0.1,
      rest: false
    };
    const edited = {
      ...stored,
      method: 'lines',
      copper_offset: null,
      rest: true
    };
    setOperations([
      {
        ...known,
        id: 'op-12',
        name: 'Clear non-copper',
        operationType: 'non_copper_clear',
        operation: stored,
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-12');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'op-12',
          name: 'Clear non-copper',
          operationType: 'non_copper_clear',
          operation: edited
        })
      ])
    );

    render(OperationInspector);
    expect(
      (screen.getByLabelText('Copper offset') as HTMLInputElement).value
    ).toBe('0.2');
    await user.clear(screen.getByLabelText('Copper offset'));
    await user.selectOptions(screen.getByLabelText('Method'), 'lines');
    await user.selectOptions(screen.getByLabelText('Rest'), 'true');
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));

    await waitFor(() =>
      expect(workbenchState.operations[0].operation).toEqual(edited)
    );
    expect(writesIn(calls)).toEqual([
      ['toolpath_set_operation', { toolpathId: 'op-12', operation: edited }]
    ]);
  });

  // 129 T3 (S7): the layer the operator selected decides which operations are offered, and it does so
  // through the list `cam_context` publishes, not through a rule the panel keeps. A drill layer's
  // entities are holes, so isolating over it is not on the menu at all.
  it('offers exactly the operations the selected layer publishes', async () => {
    const drillLayer = {
      ...layerRow,
      id: 'l2',
      name: 'drill.drl',
      role: 'drill',
      entityCount: 42,
      authorableOperations: ['drilling']
    };
    workbenchState.operations = [];
    workbenchState.browserSources = [drillLayer];
    selectBrowserObject('l2');
    render(OperationInspector);

    const select = (await screen.findByLabelText(
      'Operation'
    )) as HTMLSelectElement;
    expect(Array.from(select.options).map(option => option.value)).toEqual([
      '',
      'drilling'
    ]);
    expect(
      within(select).queryByRole('option', { name: 'Isolation' })
    ).toBeNull();
    expect(within(select).queryByRole('option', { name: 'Cutout' })).toBeNull();
  });

  it('offers no operation for a layer the payload says carries none', async () => {
    const keepoutLayer = {
      ...layerRow,
      id: 'l3',
      name: 'keepout.gbr',
      role: 'keepout',
      entityCount: 3,
      authorableOperations: []
    };
    workbenchState.operations = [];
    workbenchState.browserSources = [keepoutLayer];
    selectBrowserObject('l3');
    render(OperationInspector);

    const select = (await screen.findByLabelText(
      'Operation'
    )) as HTMLSelectElement;
    expect(Array.from(select.options).map(option => option.value)).toEqual([
      ''
    ]);
  });

  // 129 T3b (S7): absence is not permission. A row that omits `authorableOperations` altogether is a
  // payload that cannot say what the layer carries, and the selector offers the empty option and
  // nothing else — the same answer a published `[]` gets. Guessing "everything is allowed" would let
  // the operator choose an operation the guard then refuses.
  it('offers no operation for a source row that omits authorableOperations', async () => {
    const undeclared = {
      kind: 'source' as const,
      id: 'l4',
      name: 'silk.gto',
      role: 'silk',
      side: 'top',
      visible: true,
      entityCount: 7,
      provenance: null
    };
    workbenchState.operations = [];
    workbenchState.browserSources = [undeclared];
    selectBrowserObject('l4');
    render(OperationInspector);

    const select = (await screen.findByLabelText(
      'Operation'
    )) as HTMLSelectElement;
    expect(Array.from(select.options).map(option => option.value)).toEqual([
      ''
    ]);
  });

  // 129 T4 (S4, S6): editing one parameter sends the operation object back whole — the published
  // shape, with the one field the operator changed — and the panel renders the answer.
  it('edits one operation parameter, sends the whole object and renders the answer', async () => {
    const user = userEvent.setup();
    const stored = { ...isolationOperation };
    setOperations([
      {
        ...known,
        id: 'op-4',
        name: 'Top isolation',
        operationType: 'isolation',
        operation: stored,
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-4');

    const edited = { ...stored, cut_depth: 0.2 };
    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'op-4',
          name: 'Top isolation',
          operation: edited,
          zCutMm: 0.2
        })
      ])
    );

    render(OperationInspector);

    const cutDepth = screen.getByLabelText('Cut depth') as HTMLInputElement;
    // The form shows what the model published, not a suggestion.
    expect(cutDepth.value).toBe('0.1');
    await user.clear(cutDepth);
    await user.type(cutDepth, '0.2');
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));

    await waitFor(() =>
      expect(workbenchState.operations[0].operation).toEqual(edited)
    );
    expect(writesIn(calls)).toEqual([
      ['toolpath_set_operation', { toolpathId: 'op-4', operation: edited }]
    ]);
    // Rendered from the answer, so the field reads the value the document now holds.
    expect((screen.getByLabelText('Cut depth') as HTMLInputElement).value).toBe(
      '0.2'
    );
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('shows a parameter refusal as the crate wrote it and leaves the panel unchanged', async () => {
    const user = userEvent.setup();
    setOperations([
      {
        ...known,
        id: 'op-4',
        name: 'Top isolation',
        operationType: 'isolation',
        operation: { ...isolationOperation },
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-4');

    // The selection the toolpath already holds cannot carry the operation: the crate's sentence.
    const message =
      'toolpath "op-4" cites entity "e1", which is a drill hole, not a contour';
    restore = bridgeWith([], async () => {
      throw { code: 'toolpath_entity_kind_mismatch', message };
    });

    render(OperationInspector);

    const cutDepth = screen.getByLabelText('Cut depth') as HTMLInputElement;
    await user.clear(cutDepth);
    await user.type(cutDepth, '0.2');
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));

    const refusal = await screen.findByText(message);
    expect(refusal.closest('[data-refusal]')?.getAttribute('data-code')).toBe(
      'toolpath_entity_kind_mismatch'
    );
    // Unchanged: the panel reads the published value, not the refused draft.
    expect((screen.getByLabelText('Cut depth') as HTMLInputElement).value).toBe(
      '0.1'
    );
    expect(workbenchState.operations[0].operation).toEqual(isolationOperation);
  });

  it('renders a published variant the backend cannot author as read-only fields', () => {
    setOperations([
      {
        ...known,
        id: 'op-6',
        name: 'Paint the mask',
        operationType: 'paint',
        operation: {
          kind: 'paint',
          overlap: 0.5,
          offset: 0,
          method: 'standard',
          connect: false,
          contour: true,
          cut_depth: 0.1
        }
      }
    ]);
    selectOperation('op-6');

    render(OperationInspector);

    // The model's own field names, the values it published, and no editable control.
    expect(screen.getByText('cut_depth')).toBeTruthy();
    expect(screen.getByText('0.1')).toBeTruthy();
    expect(
      screen.queryByRole('button', { name: 'Save parameters' })
    ).toBeNull();
  });

  // R2-002: the field and the request must carry one number. Integer fields were validated with
  // Number but serialized with parseInt, so `1e3` showed a thousand and submitted one, and `0x10`
  // showed sixteen and submitted zero: the operator's parameter became different machine motion.
  // One parse decides both, and a value it cannot reproduce is refused by name, not coerced.
  it('refuses a numeric value it cannot send unchanged and sends the integer it shows', async () => {
    const user = userEvent.setup();
    const stored = { ...isolationOperation };
    setOperations([
      {
        ...known,
        id: 'op-4',
        name: 'Top isolation',
        operationType: 'isolation',
        operation: stored,
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-4');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'op-4',
          name: 'Top isolation',
          operationType: 'isolation',
          operation: { ...stored, passes: 3 }
        })
      ])
    );

    render(OperationInspector);

    const passes = screen.getByLabelText('Passes') as HTMLInputElement;
    expect(passes.value).toBe('1');

    // Each of these denotes a number the field shows and a different one it would submit.
    for (const coercion of ['1e3', '0x10']) {
      await user.clear(passes);
      await user.type(passes, coercion);
      await user.click(screen.getByRole('button', { name: 'Save parameters' }));
      const refusal = await screen.findByText(/^Missing: /);
      expect(refusal.textContent).toContain('Passes');
      expect(writesIn(calls)).toEqual([]);
      expect(workbenchState.operations[0].operation).toEqual(stored);
    }

    // A value the parse reproduces is submitted as itself.
    await user.clear(passes);
    await user.type(passes, '3');
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));
    await waitFor(() =>
      expect(writesIn(calls)).toEqual([
        [
          'toolpath_set_operation',
          { toolpathId: 'op-4', operation: { ...stored, passes: 3 } }
        ]
      ])
    );
  });

  // R2-002, the other half of the same rule: a decimal the field shows is sent as that number, so
  // the fix refuses the syntaxes the field never displayed without refusing the operator's input.
  it('sends a decimal as the number it shows', async () => {
    const user = userEvent.setup();
    const stored = { ...isolationOperation };
    setOperations([
      {
        ...known,
        id: 'op-5',
        name: 'Top isolation',
        operationType: 'isolation',
        operation: stored,
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-5');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'op-5',
          name: 'Top isolation',
          operationType: 'isolation',
          operation: { ...stored, cut_depth: 0.2 }
        })
      ])
    );

    render(OperationInspector);

    const cutDepth = screen.getByLabelText('Cut depth') as HTMLInputElement;
    await user.clear(cutDepth);
    await user.type(cutDepth, '0.20');
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));

    await waitFor(() =>
      expect(writesIn(calls)).toEqual([
        [
          'toolpath_set_operation',
          { toolpathId: 'op-5', operation: { ...stored, cut_depth: 0.2 } }
        ]
      ])
    );
  });

  // R2-002 advisory: the notation is narrower than what a value needs. `.5` and `+3` are plain
  // decimals an operator types, and they denote exactly what they show, so the panel accepts them
  // and sends that number. The syntax the field never displays stays refused, by field name.
  it('accepts a leading-dot decimal and a leading plus as the numbers they show', async () => {
    const user = userEvent.setup();
    const stored = { ...isolationOperation };
    setOperations([
      {
        ...known,
        id: 'op-10',
        name: 'Top isolation',
        operationType: 'isolation',
        operation: stored,
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-10');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'op-10',
          name: 'Top isolation',
          operationType: 'isolation',
          operation: { ...stored, cut_depth: 0.5, passes: 3 }
        })
      ])
    );

    render(OperationInspector);

    const cutDepth = screen.getByLabelText('Cut depth') as HTMLInputElement;
    await user.clear(cutDepth);
    await user.type(cutDepth, '.5');
    const passes = screen.getByLabelText('Passes') as HTMLInputElement;
    await user.clear(passes);
    await user.type(passes, '+3');
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));

    await waitFor(() =>
      expect(writesIn(calls)).toEqual([
        [
          'toolpath_set_operation',
          {
            toolpathId: 'op-10',
            operation: { ...stored, cut_depth: 0.5, passes: 3 }
          }
        ]
      ])
    );
  });

  it('refuses exponent and hex notation by the field name', async () => {
    const user = userEvent.setup();
    const stored = { ...isolationOperation };
    setOperations([
      {
        ...known,
        id: 'op-11',
        name: 'Top isolation',
        operationType: 'isolation',
        operation: stored,
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-11');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([]));

    render(OperationInspector);

    const passes = screen.getByLabelText('Passes') as HTMLInputElement;
    for (const coercion of ['1e3', '0x10']) {
      await user.clear(passes);
      await user.type(passes, coercion);
      await user.click(screen.getByRole('button', { name: 'Save parameters' }));
      const refusal = await screen.findByText(/^Missing: /);
      expect(refusal.textContent).toContain('Passes');
      expect(writesIn(calls)).toEqual([]);
      expect(workbenchState.operations[0].operation).toEqual(stored);
    }
  });

  // R2-001: the field table restates the backend's serde contract and cannot import it, so the
  // coupling is made visible: anything the published object carries that the table does not
  // describe is named, the object is shown as published, and no save can build a partial one.
  it('names a published field the panel does not know and refuses to save it', async () => {
    setOperations([
      {
        ...known,
        id: 'op-7',
        name: 'Top isolation',
        operationType: 'isolation',
        operation: { ...isolationOperation, plunge_rate: 300 },
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-7');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([]));

    render(OperationInspector);

    const drift = await screen.findByText(
      /this panel's field table does not know/
    );
    expect(drift.closest('[data-drift]')?.getAttribute('data-drift')).toBe(
      'operation-fields'
    );
    expect(drift.textContent).toContain('plunge_rate');
    // Still visible as published, and the editor that would drop or invent it is not offered.
    expect(screen.getByText('plunge_rate')).toBeTruthy();
    expect(
      screen.queryByRole('button', { name: 'Save parameters' })
    ).toBeNull();
  });

  it("names a published enum value outside the panel's choices and refuses to save it", async () => {
    setOperations([
      {
        ...known,
        id: 'op-8',
        name: 'Top isolation',
        operationType: 'isolation',
        operation: { ...isolationOperation, direction: 'zigzag' },
        zCutMm: 0.1
      }
    ]);
    selectOperation('op-8');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([]));

    render(OperationInspector);

    const drift = await screen.findByText(
      /this panel's field table does not know/
    );
    expect(drift.textContent).toContain('zigzag');
    expect(drift.textContent).toContain('direction');
    expect(
      screen.queryByRole('button', { name: 'Save parameters' })
    ).toBeNull();
  });

  it('names a published variant the panel does not author and refuses to save it', async () => {
    setOperations([
      {
        ...known,
        id: 'op-9',
        name: 'Helical bore',
        operationType: 'helical',
        operation: { kind: 'helical', pitch: 0.5 },
        zCutMm: null
      }
    ]);
    selectOperation('op-9');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([]));

    render(OperationInspector);

    const drift = await screen.findByText(/does not author/);
    expect(drift.closest('[data-drift]')?.getAttribute('data-drift')).toBe(
      'operation-variant'
    );
    expect(drift.textContent).toContain('helical');
    expect(screen.getByText('pitch')).toBeTruthy();
    expect(
      screen.queryByRole('button', { name: 'Save parameters' })
    ).toBeNull();
  });

  // 154 T6 (S6, gap B5): a cutout needs the model's `extracut_length` (and the mouse-bite
  // dimensions) to clean the closing seam and size perforations. They are serde-defaulted lengths,
  // not `Option<Length>`, so a blank field omits the key rather than sending `null`.
  it('creates a cutout toolpath with extracut_length and mouse-bite dimensions when filled', async () => {
    const user = userEvent.setup();
    workbenchState.operations = [];
    workbenchState.browserSources = [layerRow];
    selectBrowserObject('l1');

    const created = {
      kind: 'cutout',
      margin: 0.5,
      tabs: [],
      tab_kind: 'mouse_bites',
      pass_depth: 0.2,
      cut_depth: 1.6,
      cut_interiors: false,
      extracut_length: 0.4,
      mouse_bite_diameter: 0.8,
      mouse_bite_pitch: 1.6
    };
    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'TP-TOP-CUTOUT',
          name: 'Top cutout',
          operationType: 'cutout',
          operation: created,
          zCutMm: -1.6
        })
      ])
    );

    render(OperationInspector);
    await user.type(
      (await screen.findByLabelText('Name')) as HTMLInputElement,
      'Top cutout'
    );
    await user.selectOptions(screen.getByLabelText('Operation'), 'cutout');
    await user.selectOptions(
      (await screen.findByLabelText('Tool')) as HTMLSelectElement,
      'tool-1'
    );
    await user.type(screen.getByLabelText('Margin'), '0.5');
    await user.selectOptions(screen.getByLabelText('Tabs'), 'none');
    await user.selectOptions(screen.getByLabelText('Tab kind'), 'mouse_bites');
    await user.type(screen.getByLabelText('Pass depth'), '0.2');
    await user.type(screen.getByLabelText('Cut depth'), '1.6');
    await user.selectOptions(screen.getByLabelText('Cut interiors'), 'false');
    await user.type(screen.getByLabelText('Extracut length'), '0.4');
    await user.type(screen.getByLabelText('Mouse-bite diameter'), '0.8');
    await user.type(screen.getByLabelText('Mouse-bite pitch'), '1.6');
    await user.click(screen.getByRole('button', { name: 'Create toolpath' }));

    await waitFor(() =>
      expect(workbenchState.selectedOperationId).toBe('TP-TOP-CUTOUT')
    );
    expect(writesIn(calls)).toEqual([
      [
        'toolpath_add',
        {
          request: {
            toolpathId: 'TP-TOP-CUTOUT',
            name: 'Top cutout',
            layerId: 'l1',
            toolId: 'tool-1',
            toolNumber: 1,
            operation: created
          }
        }
      ]
    ]);
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('omits blank cutout length fields on create instead of sending null', async () => {
    const user = userEvent.setup();
    workbenchState.operations = [];
    workbenchState.browserSources = [layerRow];
    selectBrowserObject('l1');

    const created = {
      kind: 'cutout',
      margin: 0.5,
      tabs: [],
      tab_kind: 'straight',
      pass_depth: 0.2,
      cut_depth: 1.6,
      cut_interiors: false
    };
    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'TP-TOP-CUTOUT',
          name: 'Top cutout',
          operationType: 'cutout',
          operation: created
        })
      ])
    );

    render(OperationInspector);
    await user.type(
      (await screen.findByLabelText('Name')) as HTMLInputElement,
      'Top cutout'
    );
    await user.selectOptions(screen.getByLabelText('Operation'), 'cutout');
    await user.selectOptions(
      (await screen.findByLabelText('Tool')) as HTMLSelectElement,
      'tool-1'
    );
    await user.type(screen.getByLabelText('Margin'), '0.5');
    await user.selectOptions(screen.getByLabelText('Tabs'), 'none');
    await user.selectOptions(screen.getByLabelText('Tab kind'), 'straight');
    await user.type(screen.getByLabelText('Pass depth'), '0.2');
    await user.type(screen.getByLabelText('Cut depth'), '1.6');
    await user.selectOptions(screen.getByLabelText('Cut interiors'), 'false');
    await user.click(screen.getByRole('button', { name: 'Create toolpath' }));

    await waitFor(() =>
      expect(workbenchState.selectedOperationId).toBe('TP-TOP-CUTOUT')
    );
    expect(writesIn(calls)).toHaveLength(1);
    const sent = (writesIn(calls)[0][1] as { request: { operation: unknown } })
      .request.operation as Record<string, unknown>;
    expect(sent).toEqual(created);
    for (const key of [
      'extracut_length',
      'mouse_bite_diameter',
      'mouse_bite_pitch'
    ]) {
      expect(key in sent).toBe(false);
    }
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('saves extracut_length when filled and clears it by omitting the key when blank', async () => {
    const user = userEvent.setup();
    const stored = {
      kind: 'cutout',
      margin: 0.5,
      tabs: [],
      tab_kind: 'straight',
      pass_depth: 0.2,
      cut_depth: 1.6,
      cut_interiors: false,
      extracut_length: 0.3
    };
    setOperations([
      {
        ...known,
        id: 'op-13',
        name: 'Top cutout',
        operationType: 'cutout',
        operation: stored,
        zCutMm: -1.6
      }
    ]);
    selectOperation('op-13');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async (_cmd, args) =>
      operationsPayload([
        operationRow({
          id: 'op-13',
          name: 'Top cutout',
          operationType: 'cutout',
          operation: (args as { operation: unknown }).operation
        })
      ])
    );

    render(OperationInspector);
    const extracut = screen.getByLabelText(
      'Extracut length'
    ) as HTMLInputElement;
    expect(extracut.value).toBe('0.3');

    await user.clear(extracut);
    await user.type(extracut, '0.45');
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));
    await waitFor(() =>
      expect(writesIn(calls)).toEqual([
        [
          'toolpath_set_operation',
          {
            toolpathId: 'op-13',
            operation: { ...stored, extracut_length: 0.45 }
          }
        ]
      ])
    );

    await user.clear(screen.getByLabelText('Extracut length'));
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));
    await waitFor(() => expect(writesIn(calls)).toHaveLength(2));
    const { extracut_length: _omitted, ...cleared } = stored;
    expect(writesIn(calls)[1]).toEqual([
      'toolpath_set_operation',
      { toolpathId: 'op-13', operation: cleared }
    ]);
    expect(
      'extracut_length' in
        (writesIn(calls)[1][1] as { operation: Record<string, unknown> })
          .operation
    ).toBe(false);
  });

  // 154 T6 (S6, gap B5): generation refuses a non-zero dwell (`DwellUnsupported`), so the drilling
  // form must not offer it. `DrillingParams.dwell` is still required by the model, so the payload
  // keeps sending the default 0 it always sent.
  it('creates a drilling toolpath without offering Dwell, sending the model default dwell 0', async () => {
    const user = userEvent.setup();
    const drillLayer = {
      ...layerRow,
      id: 'l5',
      name: 'drill.drl',
      role: 'drill',
      authorableOperations: ['drilling']
    };
    workbenchState.operations = [];
    workbenchState.browserSources = [drillLayer];
    selectBrowserObject('l5');

    const created = {
      kind: 'drilling',
      cut_depth: -1.8,
      peck_depth: 0,
      dwell: 0
    };
    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({
          id: 'TP-DRILL-0-8',
          name: 'Drill 0.8',
          operationType: 'drilling',
          operation: created,
          zCutMm: -1.8
        })
      ])
    );

    render(OperationInspector);
    await user.type(
      (await screen.findByLabelText('Name')) as HTMLInputElement,
      'Drill 0.8'
    );
    await user.selectOptions(screen.getByLabelText('Operation'), 'drilling');
    await user.selectOptions(
      (await screen.findByLabelText('Tool')) as HTMLSelectElement,
      'tool-1'
    );
    expect(screen.queryByLabelText('Dwell')).toBeNull();
    expect(screen.queryByText('Dwell')).toBeNull();
    await user.type(screen.getByLabelText('Cut depth'), '-1.8');
    await user.type(screen.getByLabelText('Peck depth'), '0');
    await user.click(screen.getByRole('button', { name: 'Create toolpath' }));

    await waitFor(() =>
      expect(workbenchState.selectedOperationId).toBe('TP-DRILL-0-8')
    );
    expect(writesIn(calls)).toEqual([
      [
        'toolpath_add',
        {
          request: {
            toolpathId: 'TP-DRILL-0-8',
            name: 'Drill 0.8',
            layerId: 'l5',
            toolId: 'tool-1',
            toolNumber: 1,
            operation: created
          }
        }
      ]
    ]);
    expect(workbenchState.operationsRefusal).toBeNull();
  });

  it('saves a drilling edit without offering Dwell and keeps dwell 0 in the payload', async () => {
    const user = userEvent.setup();
    const stored = { ...drillingOperation };
    const edited = { ...stored, peck_depth: 0.5 };
    setOperations([
      {
        ...known,
        id: 'op-14',
        name: 'Drill 0.8 / 1.0',
        operationType: 'drilling',
        operation: stored
      }
    ]);
    selectOperation('op-14');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () =>
      operationsPayload([
        operationRow({ id: 'op-14', operation: edited, zCutMm: -1.8 })
      ])
    );

    render(OperationInspector);
    expect(screen.queryByLabelText('Dwell')).toBeNull();
    expect(screen.queryByText('Dwell')).toBeNull();
    const peck = screen.getByLabelText('Peck depth') as HTMLInputElement;
    await user.clear(peck);
    await user.type(peck, '0.5');
    await user.click(screen.getByRole('button', { name: 'Save parameters' }));

    await waitFor(() =>
      expect(workbenchState.operations[0].operation).toEqual(edited)
    );
    expect(writesIn(calls)).toEqual([
      ['toolpath_set_operation', { toolpathId: 'op-14', operation: edited }]
    ]);
    expect(edited.dwell).toBe(0);
  });

  it('refuses to edit a published non-zero dwell instead of silently zeroing it', () => {
    setOperations([
      {
        ...known,
        id: 'op-15',
        operationType: 'drilling',
        operation: { ...drillingOperation, dwell: 1.5 }
      }
    ]);
    selectOperation('op-15');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([]));

    render(OperationInspector);
    const drift = screen.getByText(/this panel's field table does not know/);
    expect(drift.closest('[data-drift]')?.getAttribute('data-drift')).toBe(
      'operation-fields'
    );
    expect(drift.textContent).toContain('dwell');
    expect(writesIn(calls)).toEqual([]);
    expect(
      screen.queryByRole('button', { name: 'Save parameters' })
    ).toBeNull();
  });
});
