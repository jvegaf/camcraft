import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  applyCamContext,
  closeLayers,
  openLayers,
  setDocument,
  workbenchState
} from '../workbench/workbench.svelte';
import LayersDialog from './LayersDialog.svelte';

// 154 T3 (S4, gap B3): the Layers dialog lists the open document's real `cam_context` layers and
// edits them through the existing layer commands, rendering the re-read `cam_context` rows.
const documentStatus = {
  schema: 'camcraft.document',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/controller-board.cmc',
  layerCount: 2,
  toolpathCount: 0,
  boardWidthMm: 100,
  boardHeightMm: 50,
  boardThicknessMm: 1.6
};

type Layer = {
  id: string;
  effectiveName: string;
  role: string | null;
  side: string | null;
  color: string | null;
  visible: boolean;
  entityCount: number;
};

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

describe('LayersDialog', () => {
  let layers: Layer[] = [];
  let restore: (() => void) | null = null;
  let calls: [string, unknown][] = [];

  function loadContext() {
    applyCamContext({
      schema: 'cam-context@2',
      layers,
      setupOrigin: 'bottom_left'
    });
  }

  function bridge(
    overrides: Record<
      string,
      (args: Record<string, unknown>) => Promise<unknown>
    > = {}
  ) {
    return installBridge(async (cmd, args = {}) => {
      calls.push([cmd, args]);
      if (overrides[cmd]) return overrides[cmd](args);
      switch (cmd) {
        case 'layer_set_visible':
          layers = layers.map(layer =>
            layer.id === args.layerId
              ? { ...layer, visible: args.visible === true }
              : layer
          );
          return { schema: 'cam-geometry@1', document: documentStatus };
        case 'layer_rename':
          layers = layers.map(layer =>
            layer.id === args.layerId
              ? { ...layer, effectiveName: String(args.name) }
              : layer
          );
          return { schema: 'cam-geometry@1', document: documentStatus };
        case 'layer_set_role':
          layers = layers.map(layer =>
            layer.id === args.layerId
              ? { ...layer, role: String(args.role) }
              : layer
          );
          return { schema: 'cam-geometry@1', document: documentStatus };
        case 'layer_set_side':
          layers = layers.map(layer =>
            layer.id === args.layerId
              ? { ...layer, side: String(args.side) }
              : layer
          );
          return { schema: 'cam-geometry@1', document: documentStatus };
        case 'layer_set_color':
          layers = layers.map(layer =>
            layer.id === args.layerId
              ? { ...layer, color: String(args.color) }
              : layer
          );
          return { schema: 'cam-geometry@1', document: documentStatus };
        case 'cam_context':
          return {
            schema: 'cam-context@2',
            layers,
            setupOrigin: 'bottom_left'
          };
        default:
          throw new Error(`no bridge for ${cmd}`);
      }
    });
  }

  beforeEach(() => {
    calls = [];
    layers = [
      {
        id: 'l1',
        effectiveName: 'top.gtl',
        role: 'copper_top',
        side: 'top',
        color: '#dc5a5a',
        visible: true,
        entityCount: 1284
      },
      {
        id: 'l2',
        effectiveName: 'drill.drl',
        role: 'drill',
        side: 'bottom',
        color: '#7cc7ff',
        visible: false,
        entityCount: 312
      }
    ];
    setDocument(documentStatus);
    loadContext();
    openLayers();
  });

  afterEach(() => {
    closeLayers();
    restore?.();
    restore = null;
  });

  it('lists every layer from cam_context with its name, role, side, visibility, color and entity count', async () => {
    restore = bridge();
    render(LayersDialog);

    const dialog = screen.getByRole('dialog', { name: 'Layers' });
    expect(
      await within(dialog).findByRole('textbox', { name: 'Name of top.gtl' })
    ).toHaveProperty('value', 'top.gtl');
    expect(
      within(dialog).getByRole('combobox', { name: 'Role of top.gtl' })
    ).toHaveProperty('value', 'copper_top');
    expect(
      within(dialog).getByRole('combobox', { name: 'Side of top.gtl' })
    ).toHaveProperty('value', 'top');
    expect(
      within(dialog).getByRole('checkbox', { name: 'Visible of top.gtl' })
    ).toHaveProperty('checked', true);
    expect(
      within(dialog).getByRole('textbox', { name: 'Color of top.gtl' })
    ).toHaveProperty('value', '#dc5a5a');
    expect(within(dialog).getByText('1284')).toBeTruthy();

    expect(
      within(dialog).getByRole('checkbox', { name: 'Visible of drill.drl' })
    ).toHaveProperty('checked', false);
    expect(within(dialog).getByText('312')).toBeTruthy();
  });

  it('shows a clear empty state when no document is open', () => {
    restore = bridge();
    setDocument(null);
    applyCamContext({ schema: 'cam-context@2', layers: [] });
    render(LayersDialog);

    expect(screen.getByText(/no document is open/i)).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: /Name of/ })).toBeNull();
  });

  it('sends layer_set_visible and reflects the re-read cam_context', async () => {
    const user = userEvent.setup();
    restore = bridge();
    render(LayersDialog);

    await user.click(
      await screen.findByRole('checkbox', { name: 'Visible of top.gtl' })
    );

    await waitFor(() =>
      expect(calls).toContainEqual([
        'layer_set_visible',
        { layerId: 'l1', visible: false }
      ])
    );
    await waitFor(() =>
      expect(
        screen.getByRole('checkbox', { name: 'Visible of top.gtl' })
      ).toHaveProperty('checked', false)
    );
  });

  it('sends layer_rename and reflects the re-read cam_context', async () => {
    const user = userEvent.setup();
    restore = bridge();
    render(LayersDialog);

    const name = await screen.findByRole('textbox', {
      name: 'Name of top.gtl'
    });
    await user.clear(name);
    await user.type(name, 'front copper');
    await user.tab();

    await waitFor(() =>
      expect(calls).toContainEqual([
        'layer_rename',
        { layerId: 'l1', name: 'front copper' }
      ])
    );
    await waitFor(() =>
      expect(
        screen.getByRole('textbox', { name: 'Name of front copper' })
      ).toBeTruthy()
    );
  });

  it('sends layer_set_role and reflects the re-read cam_context', async () => {
    const user = userEvent.setup();
    restore = bridge();
    render(LayersDialog);

    await user.selectOptions(
      await screen.findByRole('combobox', { name: 'Role of top.gtl' }),
      'drill'
    );

    await waitFor(() =>
      expect(calls).toContainEqual([
        'layer_set_role',
        { layerId: 'l1', role: 'drill' }
      ])
    );
    await waitFor(() =>
      expect(workbenchState.browserSources[0].role).toBe('drill')
    );
  });

  it('sends layer_set_side and reflects the re-read cam_context', async () => {
    const user = userEvent.setup();
    restore = bridge();
    render(LayersDialog);

    await user.selectOptions(
      await screen.findByRole('combobox', { name: 'Side of top.gtl' }),
      'bottom'
    );

    await waitFor(() =>
      expect(calls).toContainEqual([
        'layer_set_side',
        { layerId: 'l1', side: 'bottom' }
      ])
    );
    await waitFor(() =>
      expect(workbenchState.browserSources[0].side).toBe('bottom')
    );
  });

  it('sends layer_set_color and reflects the re-read cam_context', async () => {
    const user = userEvent.setup();
    restore = bridge();
    render(LayersDialog);

    const color = await screen.findByRole('textbox', {
      name: 'Color of top.gtl'
    });
    await user.clear(color);
    await user.type(color, '#12ab34');
    await user.tab();

    await waitFor(() =>
      expect(calls).toContainEqual([
        'layer_set_color',
        { layerId: 'l1', color: '#12ab34' }
      ])
    );
    await waitFor(() =>
      expect(workbenchState.browserSources[0].color).toBe('#12ab34')
    );
  });

  it('shows a refusal readable through normalizeCommandRefusal and keeps the published row', async () => {
    const user = userEvent.setup();
    const before = [...workbenchState.browserSources];
    restore = bridge({
      layer_set_color: async () => {
        throw {
          code: 'layer_color_invalid',
          message: 'a layer\'s color must be #RRGGBB, got "red"'
        };
      }
    });
    render(LayersDialog);

    const color = await screen.findByRole('textbox', {
      name: 'Color of top.gtl'
    });
    await user.clear(color);
    await user.type(color, 'red');
    await user.tab();

    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('layer_color_invalid');
    expect(alert.textContent).toContain(
      'a layer\'s color must be #RRGGBB, got "red"'
    );
    expect(workbenchState.statusKind).toBe('error');
    expect(workbenchState.statusMessage).toContain('layer_color_invalid');
    expect(workbenchState.browserSources[0].color).toBe(before[0].color);
  });

  it('closes on Escape', async () => {
    const user = userEvent.setup();
    restore = bridge();
    render(LayersDialog);

    await user.keyboard('{Escape}');

    expect(workbenchState.layersOpen).toBe(false);
    expect(screen.queryByRole('dialog', { name: 'Layers' })).toBeNull();
  });
});
