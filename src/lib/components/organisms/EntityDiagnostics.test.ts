import { render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { workbenchView } from '../workbench/workbenchView.svelte';
import EntityDiagnostics from './EntityDiagnostics.svelte';

// Coverage for the selected entity's diagnostics (147 T2, S5). The panel reads the entity the
// canvas click named and asks the backend — the same `cam_geom::validate::inspect` `cam-cli check`
// prints — so the numbers it shows are the ones the CLI writes for the same document. The Tauri
// bridge is mocked at `@tauri-apps/api/core`, the module the panel imports, and the assertions are
// about the rendered text and the command that reaches the bridge.
const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

// The wire shape of `entity_check` (`src-tauri/src/lib.rs`, camelCase): closed or open gap in
// millimetres, self-intersections with their coordinate and segment pair, and degenerate segments.
const intersectionPayload = {
  schema: 'cam-entity-check@1',
  layerId: 'top-copper',
  entityId: 'E1',
  openGapMm: null,
  intersections: [{ x: 5, y: 5, first: 0, second: 2 }],
  degenerateSegments: []
};

describe('EntityDiagnostics', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    workbenchView.entitySelection = null;
  });

  afterEach(() => {
    workbenchView.entitySelection = null;
  });

  it('asks entity_check for the selected entity and shows the intersection cam-cli prints', async () => {
    invokeMock.mockResolvedValue(intersectionPayload);
    workbenchView.entitySelection = { layerId: 'top-copper', entityId: 'E1' };
    render(EntityDiagnostics, {});

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('entity_check', {
        request: { layerId: 'top-copper', entityId: 'E1' }
      })
    );
    // The contour is closed and cam-cli check prints the coordinate and the segment pair at three
    // decimals: `E1 self-intersection at 5.000, 5.000 (segments 0, 2)`.
    expect(
      await screen.findByText(
        'Self-intersection at 5.000, 5.000 (segments 0, 2)'
      )
    ).toBeTruthy();
    expect(screen.getByText('Closed')).toBeTruthy();
    expect(screen.queryByText('All vectors valid')).toBeNull();
  });

  it('shows an open contour with its gap in the millimetres cam-cli prints', async () => {
    // The gap cam-cli prints as `E1 open: gap 10.7703 mm` for the (0,0)→(10,0)→(10,4) contour.
    invokeMock.mockResolvedValue({
      ...intersectionPayload,
      openGapMm: 10.770329614269007,
      intersections: []
    });
    workbenchView.entitySelection = { layerId: 'top-copper', entityId: 'E1' };
    render(EntityDiagnostics, {});

    expect(await screen.findByText('Open · gap 10.7703 mm')).toBeTruthy();
    expect(screen.queryByText('Closed')).toBeNull();
  });

  it('shows a clean contour as clean, in the sentence cam-cli prints', async () => {
    invokeMock.mockResolvedValue({
      ...intersectionPayload,
      intersections: [],
      degenerateSegments: [3]
    });
    workbenchView.entitySelection = { layerId: 'top-copper', entityId: 'E1' };
    render(EntityDiagnostics, {});

    expect(await screen.findByText('Degenerate segment 3')).toBeTruthy();
  });

  it('answers All vectors valid for a contour with no issues', async () => {
    invokeMock.mockResolvedValue({
      ...intersectionPayload,
      intersections: []
    });
    workbenchView.entitySelection = { layerId: 'top-copper', entityId: 'E1' };
    render(EntityDiagnostics, {});

    expect(await screen.findByText('All vectors valid')).toBeTruthy();
  });

  it('shows the refusal the command crossed the boundary with', async () => {
    invokeMock.mockRejectedValue({
      code: 'entity_check_unknown_entity',
      message: 'entity "E9" is not in the layer'
    });
    workbenchView.entitySelection = { layerId: 'top-copper', entityId: 'E9' };
    render(EntityDiagnostics, {});

    expect(
      await screen.findByText('entity "E9" is not in the layer')
    ).toBeTruthy();
  });

  it('fetches again when the selection names another entity', async () => {
    invokeMock.mockResolvedValue(intersectionPayload);
    workbenchView.entitySelection = { layerId: 'top-copper', entityId: 'E1' };
    render(EntityDiagnostics, {});
    await screen.findByText(
      'Self-intersection at 5.000, 5.000 (segments 0, 2)'
    );

    invokeMock.mockResolvedValue({
      ...intersectionPayload,
      entityId: 'E2',
      openGapMm: 4,
      intersections: []
    });
    workbenchView.entitySelection = { layerId: 'top-copper', entityId: 'E2' };

    expect(await screen.findByText('Open · gap 4.0000 mm')).toBeTruthy();
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('entity_check', {
        request: { layerId: 'top-copper', entityId: 'E2' }
      })
    );
  });
});
