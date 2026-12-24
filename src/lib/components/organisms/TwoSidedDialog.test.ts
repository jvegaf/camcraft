import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  clearProject,
  closeTwoSided,
  openTwoSided,
  setDocument,
  setStatus,
  workbenchState
} from '../workbench/workbench.svelte';
import TwoSidedDialog from './TwoSidedDialog.svelte';

// 154 T6 (S6, gap B5): the 2-Sided dialog's alignment frame and X reflection. The bridge is mocked
// once at the module boundary so the assertions see the exact request bodies that cross IPC.
const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

const documentStatus = {
  schema: 'camcraft.document',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/board.cmc',
  layerCount: 2,
  toolpathCount: 0,
  boardWidthMm: 100,
  boardHeightMm: 80,
  boardThicknessMm: 1.6
};

const camContext = {
  schema: 'cam-context@2',
  layers: [
    { id: 'top', effectiveName: 'F.Cu', role: 'copper_top', entityCount: 1 },
    { id: 'drill', effectiveName: 'Excellon', role: 'drill', entityCount: 2 }
  ]
};

const geometry = {
  schema: 'cam-board-geometry@1',
  units: 'mm',
  bounds: null,
  layers: [
    {
      id: 'top',
      name: 'F.Cu',
      role: 'copper_top',
      side: 'top',
      visible: true,
      color: '#f00',
      bounds: null,
      contours: [{ id: 'c1', points: [], closed: true }],
      drills: [],
      slots: []
    },
    {
      id: 'drill',
      name: 'Excellon',
      role: 'drill',
      side: 'both',
      visible: true,
      color: '#0f0',
      bounds: null,
      contours: [],
      drills: [{ id: 'D1', x: -25, y: 20, diameter: 0.3 }],
      slots: []
    }
  ]
};

const geometryEdit = {
  schema: 'cam-geometry@1',
  document: { ...documentStatus, dirty: true },
  historyDepth: 1,
  canUndo: true,
  canRedo: false,
  createdEntities: [],
  removedEntities: []
};

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(res => {
    resolve = res;
  });
  return { promise, resolve };
}

function bridge(overrides: Record<string, unknown> = {}) {
  invokeMock.mockImplementation((command: string) => {
    switch (command) {
      case 'cam_context':
        return Promise.resolve(camContext);
      case 'board_geometry':
        return Promise.resolve(geometry);
      case 'geometry_add_drill':
      case 'geometry_mirror':
        return Promise.resolve(geometryEdit);
      default:
        return Promise.reject(new Error(`no bridge for ${command}`));
    }
  });
  for (const [command, answer] of Object.entries(overrides)) {
    const previous = invokeMock.getMockImplementation();
    invokeMock.mockImplementation((cmd: string) =>
      cmd === command
        ? typeof answer === 'function'
          ? (answer as () => unknown)()
          : Promise.resolve(answer)
        : previous?.(cmd)
    );
  }
}

describe('TwoSidedDialog', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    bridge();
    setDocument(documentStatus);
    setStatus('Ready', 'ok');
    workbenchState.browserSources = [];
    workbenchState.boardRevision = 0;
    openTwoSided();
  });

  afterEach(() => {
    closeTwoSided();
  });

  it("prefills the FlatCAM alignment frame values and the document's drill layer", async () => {
    render(TwoSidedDialog);

    const dialog = await screen.findByRole('dialog', { name: '2-Sided' });
    await waitFor(() =>
      expect(workbenchState.browserSources.map(layer => layer.id)).toEqual([
        'top',
        'drill'
      ])
    );

    expect(
      within(dialog).getByRole('spinbutton', { name: 'Frame X (mm)' })
    ).toHaveProperty('value', '25');
    expect(
      within(dialog).getByRole('spinbutton', { name: 'Frame Y (mm)' })
    ).toHaveProperty('value', '20');
    expect(
      within(dialog).getByRole('spinbutton', { name: 'Drill diameter (mm)' })
    ).toHaveProperty('value', '0.3');
    expect(
      within(dialog).getByRole('combobox', { name: 'Frame layer' })
    ).toHaveProperty('value', 'drill');
    expect(
      within(dialog).getByText('(-25, 20), (25, 20), (-25, -20), (25, -20)')
    ).toBeTruthy();
    expect(
      within(dialog).getByRole('button', { name: 'Create alignment frame' })
    ).toBeTruthy();
    expect(
      within(dialog).getByRole('button', { name: 'Reflect in X' })
    ).toBeTruthy();
  });

  it('creates the four frame drills through geometry_add_drill with the prefilled corners', async () => {
    const user = userEvent.setup();
    render(TwoSidedDialog);
    const frame = await screen.findByRole('button', {
      name: 'Create alignment frame'
    });
    await waitFor(() =>
      expect(
        (
          screen.getByRole('combobox', {
            name: 'Frame layer'
          }) as HTMLSelectElement
        ).value
      ).toBe('drill')
    );

    await user.click(frame);

    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_add_drill')
      ).toHaveLength(4)
    );
    expect(
      invokeMock.mock.calls
        .filter(([cmd]) => cmd === 'geometry_add_drill')
        .map(([, args]) => args)
    ).toEqual([
      {
        request: {
          layerId: 'drill',
          entityId: 'frame1',
          x: -25,
          y: 20,
          diameter: 0.3
        }
      },
      {
        request: {
          layerId: 'drill',
          entityId: 'frame2',
          x: 25,
          y: 20,
          diameter: 0.3
        }
      },
      {
        request: {
          layerId: 'drill',
          entityId: 'frame3',
          x: -25,
          y: -20,
          diameter: 0.3
        }
      },
      {
        request: {
          layerId: 'drill',
          entityId: 'frame4',
          x: 25,
          y: -20,
          diameter: 0.3
        }
      }
    ]);
    expect(workbenchState.statusMessage).toBe(
      'Alignment frame: 4 drills added to drill'
    );
    expect(workbenchState.statusKind).toBe('ok');
  });

  it("uses the operator's frame fields and chosen layer", async () => {
    const user = userEvent.setup();
    render(TwoSidedDialog);
    await waitFor(() =>
      expect(
        (
          screen.getByRole('combobox', {
            name: 'Frame layer'
          }) as HTMLSelectElement
        ).value
      ).toBe('drill')
    );

    await user.clear(screen.getByRole('spinbutton', { name: 'Frame X (mm)' }));
    await user.type(
      screen.getByRole('spinbutton', { name: 'Frame X (mm)' }),
      '30'
    );
    await user.clear(screen.getByRole('spinbutton', { name: 'Frame Y (mm)' }));
    await user.type(
      screen.getByRole('spinbutton', { name: 'Frame Y (mm)' }),
      '15'
    );
    await user.clear(
      screen.getByRole('spinbutton', { name: 'Drill diameter (mm)' })
    );
    await user.type(
      screen.getByRole('spinbutton', { name: 'Drill diameter (mm)' }),
      '0.5'
    );
    await user.selectOptions(
      screen.getByRole('combobox', { name: 'Frame layer' }),
      'top'
    );
    await user.click(
      screen.getByRole('button', { name: 'Create alignment frame' })
    );

    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_add_drill')
      ).toHaveLength(4)
    );
    expect(
      invokeMock.mock.calls
        .filter(([cmd]) => cmd === 'geometry_add_drill')
        .map(([, args]) => (args as { request: unknown }).request)
    ).toEqual([
      { layerId: 'top', entityId: 'frame1', x: -30, y: 15, diameter: 0.5 },
      { layerId: 'top', entityId: 'frame2', x: 30, y: 15, diameter: 0.5 },
      { layerId: 'top', entityId: 'frame3', x: -30, y: -15, diameter: 0.5 },
      { layerId: 'top', entityId: 'frame4', x: 30, y: -15, diameter: 0.5 }
    ]);
  });

  it("reflects the chosen layer's entities in X in one geometry_mirror step", async () => {
    const user = userEvent.setup();
    render(TwoSidedDialog);
    await waitFor(() =>
      expect(
        (
          screen.getByRole('combobox', {
            name: 'Layers to reflect in X'
          }) as HTMLSelectElement
        ).value
      ).toBe('drill')
    );

    await user.click(screen.getByRole('button', { name: 'Reflect in X' }));

    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_mirror')
      ).toHaveLength(1)
    );
    expect(
      invokeMock.mock.calls.find(([cmd]) => cmd === 'geometry_mirror')?.[1]
    ).toEqual({
      request: { entityIds: ['D1'], x: 0, y: 0, axis: 'X' }
    });
  });

  it("reflects every layer's entities when All layers is chosen", async () => {
    const user = userEvent.setup();
    render(TwoSidedDialog);
    const select = (await waitFor(() => {
      const field = screen.getByRole('combobox', {
        name: 'Layers to reflect in X'
      }) as HTMLSelectElement;
      expect(field.value).toBe('drill');
      return field;
    })) as HTMLSelectElement;

    await user.selectOptions(select, '__all__');
    expect(select.value).toBe('__all__');
    await user.click(screen.getByRole('button', { name: 'Reflect in X' }));

    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_mirror')
      ).toHaveLength(1)
    );
    expect(
      invokeMock.mock.calls.find(([cmd]) => cmd === 'geometry_mirror')?.[1]
    ).toEqual({
      request: { entityIds: ['c1', 'D1'], x: 0, y: 0, axis: 'X' }
    });
  });

  it('shows a refusal verbatim in the dialog and on the status line without claiming success', async () => {
    const user = userEvent.setup();
    invokeMock.mockImplementation((command: string) => {
      if (command === 'cam_context') return Promise.resolve(camContext);
      if (command === 'board_geometry') return Promise.resolve(geometry);
      if (command === 'geometry_add_drill') {
        return Promise.reject({
          code: 'unknown_layer',
          message: 'layer "drill" is not in the document'
        });
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    render(TwoSidedDialog);
    const frame = await screen.findByRole('button', {
      name: 'Create alignment frame'
    });
    await waitFor(() =>
      expect(
        (
          screen.getByRole('combobox', {
            name: 'Frame layer'
          }) as HTMLSelectElement
        ).value
      ).toBe('drill')
    );

    await user.click(frame);

    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain(
      'unknown_layer: layer "drill" is not in the document'
    );
    expect(workbenchState.statusMessage).toBe(
      'Error: unknown_layer: layer "drill" is not in the document'
    );
    expect(workbenchState.statusKind).toBe('error');
    expect(workbenchState.document?.dirty).toBe(false);
  });

  it('disables the frame action with a reason when a numeric field is blank, zero, or negative', async () => {
    const user = userEvent.setup();
    render(TwoSidedDialog);

    const dialog = screen.getByRole('dialog', { name: '2-Sided' });
    const frame = within(dialog).getByRole('button', {
      name: 'Create alignment frame'
    }) as HTMLButtonElement;
    const x = within(dialog).getByRole('spinbutton', { name: 'Frame X (mm)' });
    const y = within(dialog).getByRole('spinbutton', { name: 'Frame Y (mm)' });
    const diameter = within(dialog).getByRole('spinbutton', {
      name: 'Drill diameter (mm)'
    });

    async function setFields(a: string, b: string, c: string) {
      for (const [field, value] of [
        [x, a],
        [y, b],
        [diameter, c]
      ] as const) {
        await user.clear(field);
        if (value !== '') await user.type(field, value);
      }
    }

    await waitFor(() => expect(frame.disabled).toBe(false));
    for (const [a, b, c] of [
      ['', '20', '0.3'],
      ['0', '20', '0.3'],
      ['25', '0', '0.3'],
      ['25', '20', '0'],
      ['-25', '20', '0.3']
    ]) {
      await setFields(a, b, c);
      expect(frame.disabled, `fields ${a}, ${b}, ${c}`).toBe(true);
      expect(screen.getByTestId('two-sided-frame-invalid').textContent).toMatch(
        /positive numbers/i
      );
    }
    expect(
      invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_add_drill')
    ).toHaveLength(0);

    await setFields('25', '20', '0.3');
    expect(frame.disabled).toBe(false);
    expect(screen.queryByTestId('two-sided-frame-invalid')).toBeNull();
  });

  it('does not dispatch a second Reflect in X while the first is awaiting IPC', async () => {
    const user = userEvent.setup();
    const mirror = deferred<typeof geometryEdit>();
    bridge({ geometry_mirror: () => mirror.promise });
    render(TwoSidedDialog);

    const button = (await screen.findByRole('button', {
      name: 'Reflect in X'
    })) as HTMLButtonElement;
    await waitFor(() =>
      expect(
        (
          screen.getByRole('combobox', {
            name: 'Layers to reflect in X'
          }) as HTMLSelectElement
        ).value
      ).toBe('drill')
    );

    await user.click(button);
    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_mirror')
      ).toHaveLength(1)
    );
    expect(button.disabled).toBe(true);
    await user.click(button);
    expect(
      invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_mirror')
    ).toHaveLength(1);

    mirror.resolve(geometryEdit);
    await waitFor(() => expect(button.disabled).toBe(false));
    await user.click(button);
    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_mirror')
      ).toHaveLength(2)
    );
  });

  it('does not dispatch a second alignment frame while the first is awaiting IPC', async () => {
    const user = userEvent.setup();
    const drill = deferred<typeof geometryEdit>();
    bridge({ geometry_add_drill: () => drill.promise });
    render(TwoSidedDialog);

    const frame = (await screen.findByRole('button', {
      name: 'Create alignment frame'
    })) as HTMLButtonElement;
    await waitFor(() =>
      expect(
        (
          screen.getByRole('combobox', {
            name: 'Frame layer'
          }) as HTMLSelectElement
        ).value
      ).toBe('drill')
    );

    await user.click(frame);
    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_add_drill')
      ).toHaveLength(1)
    );
    expect(frame.disabled).toBe(true);
    expect(
      (
        screen.getByRole('button', {
          name: 'Reflect in X'
        }) as HTMLButtonElement
      ).disabled
    ).toBe(true);
    await user.click(frame);
    expect(
      invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_add_drill')
    ).toHaveLength(1);

    drill.resolve(geometryEdit);
    await waitFor(() =>
      expect(
        invokeMock.mock.calls.filter(([cmd]) => cmd === 'geometry_add_drill')
      ).toHaveLength(4)
    );
    await waitFor(() => expect(frame.disabled).toBe(false));
  });

  it('closes on Escape and on the close button', async () => {
    const user = userEvent.setup();
    render(TwoSidedDialog);

    await screen.findByRole('dialog', { name: '2-Sided' });
    await user.keyboard('{Escape}');
    expect(workbenchState.twoSidedOpen).toBe(false);

    openTwoSided();
    await tick();
    await user.click(screen.getByRole('button', { name: 'Close' }));
    expect(workbenchState.twoSidedOpen).toBe(false);
  });

  it('disables both actions when no document is open', async () => {
    clearProject();
    closeTwoSided();
    openTwoSided();
    render(TwoSidedDialog);

    const dialog = screen.getByRole('dialog', { name: '2-Sided' });
    expect(screen.getByTestId('two-sided-empty')).toBeTruthy();
    expect(
      (
        within(dialog).getByRole('button', {
          name: 'Create alignment frame'
        }) as HTMLButtonElement
      ).disabled
    ).toBe(true);
    expect(
      (
        within(dialog).getByRole('button', {
          name: 'Reflect in X'
        }) as HTMLButtonElement
      ).disabled
    ).toBe(true);
  });
});
