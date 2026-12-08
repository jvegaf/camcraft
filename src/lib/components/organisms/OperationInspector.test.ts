import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { CamOperation } from '../workbench/workbench.svelte';
import {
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
const known: CamOperation = {
  id: 'op-2',
  index: 2,
  name: 'Drill 0.8 / 1.0',
  operationType: 'drilling',
  tool: 'T1',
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
  zCutMm: null,
  plungeFeedMmPerMin: null,
  spindleRpm: null,
  hits: null,
  durationS: null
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
      within(inspector).getByLabelText('Operation type not reported').textContent
    ).toBe('—');
    expect(within(inspector).getByLabelText('Tool not reported').textContent).toBe(
      '—'
    );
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

  // S7 / requirement 3: nothing may offer an edit the IPC cannot publish. The operation's own
  // parameters are not in `cam-operations@1` (only the kind and Z cut are), so no control sends
  // `toolpath_set_operation`, and the panel says why instead of showing empty inputs.
  it('offers no operation-parameter edit and says why', async () => {
    const user = userEvent.setup();
    setOperations([known]);
    selectOperation('op-2');

    const calls: [string, unknown][] = [];
    restore = bridgeWith(calls, async () => operationsPayload([known]));

    const { container } = render(OperationInspector);
    // The tool select is populated by the mount-time tool read, so let it land first.
    await screen.findByLabelText('Tool');

    const note = screen.getByText(/operation's parameters/i);
    expect(
      note.closest('[data-unavailable]')?.getAttribute('data-unavailable')
    ).toBe('operation-parameters');

    // Walk every enabled control the panel puts on screen, not only the buttons: an
    // operation-parameter editor added as an input, a select, or an attribute-free button would
    // otherwise slip past this assertion.
    const controls = Array.from(
      container.querySelectorAll<HTMLElement>(
        'button, input, select, textarea'
      )
    );
    // The walk is only meaningful if it found the controls the panel really renders.
    expect(
      controls.some(control => control.id === 'inspector-toolpath-name')
    ).toBe(true);
    expect(
      controls.some(control => control.id === 'inspector-toolpath-tool')
    ).toBe(true);

    for (const control of controls) {
      if ((control as HTMLButtonElement).disabled) continue;
      if (control.tagName === 'BUTTON') {
        await user.click(control);
      } else if (control.tagName === 'INPUT') {
        await user.clear(control as HTMLInputElement);
        await user.type(control as HTMLInputElement, '0.25');
      } else if (control.tagName === 'SELECT') {
        const select = control as HTMLSelectElement;
        const option = Array.from(select.options).find(
          candidate =>
            !candidate.disabled &&
            candidate.value !== '' &&
            candidate.value !== select.value
        );
        if (option) await user.selectOptions(select, option);
      } else if (control.tagName === 'TEXTAREA') {
        await user.type(control as HTMLTextAreaElement, '0.25');
      }
    }

    expect(calls.some(([cmd]) => cmd === 'toolpath_set_operation')).toBe(false);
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
});
