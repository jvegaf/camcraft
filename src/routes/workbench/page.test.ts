import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  AUTOSAVE_INTERVAL_MS,
  clearConsole,
  closeConsole,
  closeTwoSided,
  setDocument,
  setStatus,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';
import { workbenchView } from '$lib/components/workbench/workbenchView.svelte';
import WorkbenchPage from './+page.svelte';

// Page contract (101 T2, S2): `WorkbenchShell` stopped being a component and became the body of
// `/workbench`, so this test lives next to the route it exercises. SvelteKit reserves every
// `+`-prefixed file under `src/routes`, so the test is `page.test.ts`: with `+page.test.ts` the
// router would try to serve it and `pnpm check` / `pnpm build` would break (task 097).
//
// The page keeps every Tauri handler the shell had and mounts the regions through `WorkbenchTemplate`. The bridge is mocked at `@tauri-apps/api/core` — the module
// the shell and `workbench.svelte.ts` both import — so the assertions are about the rendered DOM
// and the commands that reach the bridge, not internal component state.
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: vi.fn(),
  save: vi.fn(),
  ask: vi.fn()
}));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const documentStatus = {
  schema: 'camcraft.document',
  documentSchema: 'camcraft.document/1',
  dirty: false,
  path: '/tmp/controller-board.cmc',
  layerCount: 4,
  toolpathCount: 3,
  boardWidthMm: 100,
  boardHeightMm: 80,
  boardThicknessMm: 1.6
};

const recents = [
  {
    name: 'controller-board.cmc',
    path: '/tmp/controller-board.cmc',
    lastOpened: '2026-11-26T00:00:00Z'
  }
];

const camContext = {
  layers: [
    {
      id: 'layer-fcu',
      effectiveName: 'F.Cu',
      role: 'copper_top',
      side: 'top',
      visible: true,
      entityCount: 12
    }
  ],
  toolpaths: []
};

// jsdom has no `ResizeObserver` and no 2D context: the board view only needs to mount here, and the
// page must render without either. Stubbed once at module load so a mount effect that flushes after
// the test body still finds them.
class NoopResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}
vi.stubGlobal('ResizeObserver', NoopResizeObserver);
vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);

describe('workbench page', () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'open_document':
          return Promise.resolve(documentStatus);
        case 'open_board_sources':
          return Promise.resolve({
            schema: 'cam-board-sources@1',
            document: {
              ...documentStatus,
              dirty: true,
              path: null,
              layerCount: 8
            },
            importedCount: 8,
            unrecognizedCount: 2,
            warningCount: 0
          });
        case 'new_document':
          return Promise.resolve(documentStatus);
        case 'save_document':
          return Promise.resolve(documentStatus);
        case 'list_recents':
          return Promise.resolve(recents);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'cam_plan_generate':
          return Promise.resolve({
            schema: 'cam-plan@1',
            segments: [],
            timeS: 0,
            cutMm: 0,
            travelMm: 0
          });
        default:
          // `board_geometry` lands here: these tests mount the shell without a board, so
          // `BoardCanvas` takes its no-geometry path and the shell must render without it. jsdom
          // also has no 2D context (stubbed to null above), so the canvas is never painted.
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    setDocument(null);
    setStatus('Ready', 'info');
    workbenchState.recents = [];
    workbenchState.plan = null;
    workbenchState.planRefusal = null;
    workbenchState.planRevision = 0;
    closeConsole();
    clearConsole();
  });

  it('renders the frame and every region the artboard names', () => {
    const { container } = render(WorkbenchPage, {});

    expect(container.querySelector('[data-region="frame"]')).not.toBeNull();
    expect(container.querySelector('[data-region="backdrop"]')).not.toBeNull();
    // 124 T5: the rail is gone; its commands live in the ribbon's Board group.
    expect(screen.queryByLabelText('Quick actions')).toBeNull();
    expect(screen.getByLabelText('Viewport status')).toBeTruthy();
    expect(screen.getByLabelText('Browser')).toBeTruthy();
    expect(screen.getByLabelText('Inspector')).toBeTruthy();
    expect(screen.getByLabelText('Status bar')).toBeTruthy();
    expect(screen.getByText('Camcraft')).toBeTruthy();
  });

  // 147 T2 (S5): the selected entity's diagnostics take the inspector slot, because the entity the
  // canvas click named is the selection context the shell already shows there; with no entity
  // selected the operation inspector is back. The numbers the panel shows are the backend's own,
  // so they are the ones `cam-cli check` prints for the same entity.
  it('shows the entity diagnostics in the inspector slot while an entity is selected', async () => {
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'list_recents':
          return Promise.resolve(recents);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'board_geometry':
          // The canvas self-heals the selection against the payload it draws (pruneEntitySelection),
          // so the board has to publish the layer and the entity the selection names for the
          // diagnostics panel to stay on screen.
          return Promise.resolve({
            schema: 'cam-board-geometry@1',
            units: 'mm',
            bounds: { minX: 0, minY: 0, maxX: 10, maxY: 10 },
            layers: [
              {
                id: 'layer-fcu',
                name: 'F.Cu',
                role: 'copper_top',
                side: 'top',
                visible: true,
                color: '#dc5a5a',
                bounds: { minX: 0, minY: 0, maxX: 10, maxY: 10 },
                contours: [
                  {
                    id: 'E1',
                    points: [0, 0, 10, 0, 10, 10, 0, 10],
                    closed: true
                  }
                ],
                drills: [],
                slots: []
              }
            ]
          });
        case 'entity_check':
          return Promise.resolve({
            schema: 'cam-entity-check@1',
            layerId: 'layer-fcu',
            entityId: 'E1',
            openGapMm: null,
            intersections: [{ x: 5, y: 5, first: 0, second: 2 }],
            degenerateSegments: []
          });
        default:
          // `board_geometry` lands here: the shell mounts without a board, as above.
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    workbenchView.entitySelection = { layerId: 'layer-fcu', entityId: 'E1' };
    // jsdom has no `Path2D`, and this test is the one that hands the canvas a real payload: a
    // minimal stub keeps `buildLayerPaths` off the `Path2D is not defined` failure the other
    // mounts avoid by having no board at all.
    class MinimalPath2D {
      moveTo() {}
      lineTo() {}
      arc() {}
      closePath() {}
    }
    vi.stubGlobal('Path2D', MinimalPath2D);
    try {
      render(WorkbenchPage, {});

      // The canvas self-heals the selection against the payload it draws, so the selection is set
      // the way a click would: after the board the entity belongs to is on screen.
      await waitFor(() =>
        expect(invoke).toHaveBeenCalledWith('board_geometry')
      );
      workbenchView.entitySelection = { layerId: 'layer-fcu', entityId: 'E1' };

      expect(
        await screen.findByText(
          'Self-intersection at 5.000, 5.000 (segments 0, 2)'
        )
      ).toBeTruthy();
      expect(screen.getByLabelText('Entity diagnostics')).toBeTruthy();
      // The swap: with an entity selected the operation inspector is not on screen.
      expect(screen.queryByLabelText('Inspector')).toBeNull();
    } finally {
      workbenchView.entitySelection = null;
      vi.unstubAllGlobals();
    }
  });

  // 154 T4 (S2, gap B1): Generate plan reaches `cam_plan_generate` through the page, and its
  // refusal is shown verbatim on the status bar instead of leaving a dead button.
  it('generates a plan from the ribbon when the document has toolpaths', async () => {
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    const button = await screen.findByRole('button', { name: 'Generate plan' });
    await waitFor(() =>
      expect((button as HTMLButtonElement).disabled).toBe(false)
    );
    await user.click(button);

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_plan_generate')
    );
    expect(workbenchState.planRevision).toBeGreaterThan(0);
    expect(workbenchState.plan?.schema).toBe('cam-plan@1');
  });

  // 154 T7 (S7, gap B6): the View ribbon's Console opens the console dialog and runs lines
  // through `script_run_inline` over the open document.
  it('opens the console from the View tab and runs a script line over the open document', async () => {
    const user = userEvent.setup();
    const previous = invoke.getMockImplementation();
    invoke.mockImplementation((command: string, args?: unknown) =>
      command === 'script_run_inline'
        ? Promise.resolve({
            schema: 'cam-script-run@1',
            report: 'valid: document is valid',
            notices: ''
          })
        : previous?.(command, args)
    );
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('tab', { name: 'View' }));
    await user.click(screen.getByRole('button', { name: 'Console' }));
    const dialog = screen.getByRole('dialog', { name: 'Console' });
    await user.type(
      within(dialog).getByRole('textbox', { name: 'Script text' }),
      'validate'
    );
    await user.click(within(dialog).getByRole('button', { name: 'Run' }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('script_run_inline', {
        request: { text: 'validate' }
      })
    );
    expect(within(dialog).getByTestId('console-entry').textContent).toContain(
      'valid: document is valid'
    );
    closeConsole();
  });

  it('reports a plan refusal on the status bar', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'document_status') return Promise.resolve(documentStatus);
      if (command === 'cam_context') return Promise.resolve(camContext);
      if (command === 'cam_operations')
        return Promise.resolve({ operations: [] });
      if (command === 'list_recents') return Promise.resolve(recents);
      if (command === 'cam_plan_generate') {
        return Promise.reject({
          code: 'no_toolpaths',
          message: 'the document holds no toolpath to generate a plan from'
        });
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    const button = await screen.findByRole('button', { name: 'Generate plan' });
    await waitFor(() =>
      expect((button as HTMLButtonElement).disabled).toBe(false)
    );
    await user.click(button);

    await waitFor(() =>
      expect(
        within(screen.getByLabelText('Status bar')).getByText(/no_toolpaths/)
      ).toBeTruthy()
    );
    expect(workbenchState.plan).toBeNull();
    expect(workbenchState.planRefusal?.code).toBe('no_toolpaths');
  });

  it('asks the bridge for document status on mount', async () => {
    const { container } = render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    // The mocked status reaches the top bar through the existing store wiring.
    const topBar = container.querySelector('header') as HTMLElement;
    await waitFor(() =>
      expect(within(topBar).getByText(/controller-board\.cmc/)).toBeTruthy()
    );
  });

  it('still opens a document through the top bar action', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/otro.cmc');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    const [openButton] = screen.getAllByRole('button', { name: 'Open' });
    await user.click(openButton);

    // 145 T5 (S14): the page never decides a discard by itself, so the first ask is always
    // `confirmed: false` and the command owns the refusal.
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_document', {
        path: '/tmp/otro.cmc',
        confirmed: false
      })
    );
    await waitFor(() =>
      expect(
        within(screen.getByLabelText('Status bar')).getByText(/Document opened/)
      ).toBeTruthy()
    );
  });

  // 124 T5: `Import` was a second copy of `Open`. It is now the folder action the backend can back:
  // a directory picker and `open_board_sources`, with the import's own counts on the status bar.
  it('opens board sources through the ribbon folder action and reports the counts', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    await waitFor(() =>
      expect(dialog.open).toHaveBeenCalledWith({
        directory: true,
        multiple: false
      })
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_board_sources', {
        path: '/tmp/board-sources',
        confirmed: false
      })
    );
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/8 layers from 8 files/)).toBeTruthy()
    );
    expect(status.getByText(/2 unrecognized/)).toBeTruthy();
    expect(status.getByText(/0 warnings/)).toBeTruthy();
  });

  it('reports a refused board sources import on the status bar and keeps the document', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/empty-folder');
    invoke.mockImplementation((command: string) => {
      if (command === 'document_status') return Promise.resolve(documentStatus);
      if (command === 'open_board_sources') {
        return Promise.reject('no fabrication layer could be imported');
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(
        status.getByText(/no fabrication layer could be imported/)
      ).toBeTruthy()
    );
  });

  // 145 T7 (S19): while the import command is pending, the page polls `import_progress` and shows
  // the stage through the status message the bar already renders; the command's own summary
  // replaces it when the import settles. The mock scripts the stages, so the change the criterion
  // asks for is observed, not assumed.
  it('shows an import progress that changes while the import is pending and ends with the summary', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    let resolveImport: (result: unknown) => void = () => {};
    let progressCalls = 0;
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve(recents);
        case 'open_board_sources':
          return new Promise(resolve => {
            resolveImport = resolve;
          });
        case 'import_progress': {
          const stage = progressCalls++ === 0 ? 'reading' : 'applying';
          return Promise.resolve({
            schema: 'cam-import-progress@1',
            active: true,
            stage
          });
        }
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/Importing board sources/)).toBeTruthy()
    );
    await waitFor(() =>
      expect(status.getByText(/reading the folder/)).toBeTruthy()
    );
    // The progress changes while the same import is still pending: the stage advances.
    await waitFor(() =>
      expect(status.getByText(/applying to the document/)).toBeTruthy()
    );
    resolveImport({
      schema: 'cam-board-sources@1',
      document: { ...documentStatus, dirty: true, path: null, layerCount: 8 },
      importedCount: 8,
      unrecognizedCount: 2,
      warningCount: 0
    });
    await waitFor(() =>
      expect(status.getByText(/8 layers from 8 files/)).toBeTruthy()
    );
    expect(status.queryByText(/Importing board sources/)).toBeNull();
  });

  // A failed import must not leave the bar on the progress: the error has the last word (S19,
  // the progress ends cleanly).
  it('does not leave the status bar on the import progress when the import fails', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/broken-folder');
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve(recents);
        case 'open_board_sources':
          return new Promise((_, reject) => {
            setTimeout(
              () => reject('no fabrication layer could be imported'),
              50
            );
          });
        case 'import_progress':
          return Promise.resolve({
            schema: 'cam-import-progress@1',
            active: true,
            stage: 'reading'
          });
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/Importing board sources/)).toBeTruthy()
    );
    await waitFor(() =>
      expect(
        status.getByText(/no fabrication layer could be imported/)
      ).toBeTruthy()
    );
    expect(status.queryByText(/Importing board sources/)).toBeNull();
  });

  // The operator's decline ends the import before it starts, and the tracker riding the refusing
  // invoke must not leave the bar claiming an import that never ran (preserve test: the refusal
  // path's final message predates the progress tracker).
  it('does not leave the status bar on the import progress when the operator declines', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    vi.mocked(dialog.ask).mockResolvedValue(false);
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve(recents);
        case 'open_board_sources':
          return Promise.reject(unsavedRefusal);
        case 'import_progress':
          return Promise.resolve({
            schema: 'cam-import-progress@1',
            active: true,
            stage: 'reading'
          });
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/Import cancelled/)).toBeTruthy()
    );
    expect(status.queryByText(/Importing board sources/)).toBeNull();
  });

  // 095 T3: the file actions became icon actions. Their accessible names are the contract, and each
  // one must still reach the same Tauri command it reached as a text button (S8).
  it('wires every named file action to its Tauri command', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/otro.cmc');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/copiado.cmc');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    for (const name of ['New', 'Open', 'Save', 'Save as']) {
      expect(screen.getByRole('button', { name })).toBeTruthy();
    }

    await user.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_document', {
        path: documentStatus.path
      })
    );

    await user.click(screen.getByRole('button', { name: 'Save as' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_document', {
        path: '/tmp/copiado.cmc'
      })
    );
  });

  // 129 T6 (S4 + S9): the G-code emission the IPC already exposes becomes reachable from the page.
  // Both paths are the ones the host's dialogs returned — the post-processor from an open dialog and
  // the destination from a save dialog — so nothing is derived here and the command keeps its own
  // refusals (`post_not_selected`, `no_toolpaths`, …).
  const programFile = {
    schema: 'cam-program-file@1',
    path: '/tmp/board.gcode',
    lines: 412,
    blocks: 87
  };

  function bridgeWithProgramFile(
    settings: { theme: string; postProcessorPath?: string | null } = {
      theme: 'dark'
    }
  ) {
    invoke.mockImplementation(
      (command: string, args?: { settings?: typeof settings }) => {
        switch (command) {
          case 'document_status':
            return Promise.resolve(documentStatus);
          case 'cam_context':
            return Promise.resolve(camContext);
          case 'cam_operations':
            return Promise.resolve({ operations: [] });
          case 'list_recents':
            return Promise.resolve(recents);
          case 'get_settings':
            return Promise.resolve(settings);
          case 'update_settings':
            // `update_settings_impl` echoes what it stored, merged post path included.
            return Promise.resolve(args?.settings ?? settings);
          case 'cam_program_write':
            return Promise.resolve(programFile);
          default:
            return Promise.reject(new Error(`no bridge for ${command}`));
        }
      }
    );
  }

  // R3-001: shared setup for the export-recovery tests. The export reads a stored post, the
  // write fails as the test's `write` decides, and the page offers the `.pp` picker with the
  // test's `replacement`. Each test keeps its own scenario and assertions.
  async function exportWithWriteFailure(options: {
    storedPost: string;
    replacement: string | null;
    write: (request?: {
      postPath: string;
      outPath: string;
    }) => Promise<unknown>;
  }) {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockClear();
    vi.mocked(dialog.open).mockResolvedValue(options.replacement);
    vi.mocked(dialog.save).mockResolvedValue('/tmp/board.gcode');
    bridgeWithProgramFile({
      theme: 'dark',
      postProcessorPath: options.storedPost
    });
    const bridge = invoke.getMockImplementation();
    invoke.mockImplementation(
      (
        command: string,
        args?: { request?: { postPath: string; outPath: string } }
      ) => {
        if (command === 'cam_program_write') {
          return options.write(args?.request);
        }
        return bridge?.(command, args);
      }
    );
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));
    return dialog;
  }

  it('exports G-code through the post and output dialogs and reports the write', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/grbl.pp');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/board.gcode');
    bridgeWithProgramFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));

    await waitFor(() =>
      expect(dialog.open).toHaveBeenCalledWith({
        multiple: false,
        filters: [{ name: 'Post-processor', extensions: ['pp'] }]
      })
    );
    await waitFor(() =>
      expect(dialog.save).toHaveBeenCalledWith({
        filters: [{ name: 'G-code program', extensions: ['gcode', 'nc'] }]
      })
    );
    // The request shape is the Rust `ProgramWriteRequest`: `{ request: { postPath, outPath } }`,
    // camelCase by its `serde(rename_all = "camelCase")`.
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_program_write', {
        request: { postPath: '/tmp/posts/grbl.pp', outPath: '/tmp/board.gcode' }
      })
    );

    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/\/tmp\/board\.gcode/)).toBeTruthy()
    );
    expect(status.getByText(/412 lines/)).toBeTruthy();
    expect(status.getByText(/87 blocks/)).toBeTruthy();
    expect(workbenchState.statusKind).toBe('ok');
  });

  it('does nothing at all when the post-processor picker is cancelled', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue(null);
    bridgeWithProgramFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Export G-code' }));
    await waitFor(() => expect(dialog.open).toHaveBeenCalled());

    expect(dialog.save).not.toHaveBeenCalled();
    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'cam_program_write'
    );
    // A cancelled picker chose nothing, so nothing is remembered.
    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'update_settings'
    );
    expect(workbenchState.statusMessage).toBe('Ready');
  });

  // 152 T3 (S3): the stored post is a preference, not a starting hint. It is what the operator
  // chose last time (the picker below, or an explicit change in the program window's selector
  // through `select_post`), so the export reuses it and never asks again while it is stored.
  it('exports with the stored post-processor without opening the post picker', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockClear();
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/other.pp');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/board.gcode');
    bridgeWithProgramFile({
      theme: 'dark',
      postProcessorPath: '/tmp/posts/last.pp'
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));

    // The stored post goes straight to the write, even though the picker would have answered a
    // different file: an explicit selection is not re-asked.
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_program_write', {
        request: { postPath: '/tmp/posts/last.pp', outPath: '/tmp/board.gcode' }
      })
    );
    expect(dialog.open).not.toHaveBeenCalled();
    // Nothing was chosen in this export, so the stored preference is left exactly as it was.
    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'update_settings'
    );
  });

  // R3-001: a stored post the backend rejects is not a dead end. The error stays on the bar, the
  // `.pp` picker opens for a replacement, that choice is remembered and the write is retried once.
  it('recovers from a rejected stored post by offering a replacement and retrying once', async () => {
    const dialog = await exportWithWriteFailure({
      storedPost: '/tmp/posts/stale.pp',
      replacement: '/tmp/posts/fresh.pp',
      write: request =>
        request?.postPath === '/tmp/posts/stale.pp'
          ? Promise.reject({
              code: 'post_unreadable',
              message: '/tmp/posts/stale.pp: no such file'
            })
          : Promise.resolve(programFile)
    });

    await waitFor(() =>
      expect(dialog.open).toHaveBeenCalledWith({
        multiple: false,
        filters: [{ name: 'Post-processor', extensions: ['pp'] }]
      })
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_program_write', {
        request: {
          postPath: '/tmp/posts/fresh.pp',
          outPath: '/tmp/board.gcode'
        }
      })
    );
    // The replacement is the new preference, not a one-off for this export.
    expect(invoke).toHaveBeenCalledWith('update_settings', {
      settings: { theme: 'dark', postProcessorPath: '/tmp/posts/fresh.pp' }
    });
    await waitFor(() => expect(workbenchState.statusKind).toBe('ok'));
    // One offer, one retry: the recovery does not loop.
    expect(dialog.open).toHaveBeenCalledTimes(1);
  });

  // R3-001 follow-up (R2-1): the recovery belongs to a refusal the post caused, not to any
  // failure of the write. An unwritable destination with a valid stored post keeps baseline's
  // behavior exactly: the error is on the bar, no picker opens, no preference changes, no retry.
  it('reports an unrelated write failure without offering a post replacement', async () => {
    const dialog = await exportWithWriteFailure({
      storedPost: '/tmp/posts/last.pp',
      replacement: '/tmp/posts/fresh.pp',
      write: () =>
        Promise.reject({
          code: 'program_write_failed',
          message: '/tmp/board.gcode: Permission denied'
        })
    });

    await waitFor(() => expect(workbenchState.statusKind).toBe('error'));
    expect(workbenchState.statusMessage).toBe(
      'Error: program_write_failed: /tmp/board.gcode: Permission denied'
    );
    // The stored post was not the failure, so nothing offers to replace it…
    expect(dialog.open).not.toHaveBeenCalled();
    // …nothing is remembered over it…
    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'update_settings'
    );
    // …and the write is not retried.
    expect(
      invoke.mock.calls.filter(([command]) => command === 'cam_program_write')
    ).toHaveLength(1);
  });

  // R3-001: cancelling the replacement leaves the rejection on the bar, and writes nothing more.
  it('keeps the rejected stored post error when the replacement picker is cancelled', async () => {
    const dialog = await exportWithWriteFailure({
      storedPost: '/tmp/posts/stale.pp',
      replacement: null,
      write: () =>
        Promise.reject({
          code: 'post_unreadable',
          message: '/tmp/posts/stale.pp: no such file'
        })
    });

    await waitFor(() => expect(dialog.open).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(workbenchState.statusKind).toBe('error'));
    expect(workbenchState.statusMessage).toMatch(/post_unreadable/);
    expect(
      invoke.mock.calls.filter(([command]) => command === 'cam_program_write')
    ).toHaveLength(1);
    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'update_settings'
    );
  });

  // R3-001: a replacement that is rejected too ends on the error, not on another picker.
  it('does not loop when the replacement post is rejected too', async () => {
    const dialog = await exportWithWriteFailure({
      storedPost: '/tmp/posts/stale.pp',
      replacement: '/tmp/posts/fresh.pp',
      write: () =>
        Promise.reject({
          code: 'post_invalid',
          message: 'the post is not a usable dialect'
        })
    });

    await waitFor(() =>
      expect(
        invoke.mock.calls.filter(([command]) => command === 'cam_program_write')
      ).toHaveLength(2)
    );
    expect(dialog.open).toHaveBeenCalledTimes(1);
    expect(workbenchState.statusKind).toBe('error');
    expect(workbenchState.statusMessage).toMatch(/post_invalid/);
  });

  // With no stored post there is nothing to reuse, so the export still asks: the same `.pp`
  // dialog, and no invented starting directory.
  it('asks for the post-processor without a starting path when none is stored', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/grbl.pp');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/board.gcode');
    bridgeWithProgramFile({ theme: 'dark' });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));

    await waitFor(() => expect(dialog.open).toHaveBeenCalled());
    expect(vi.mocked(dialog.open).mock.calls.at(-1)?.[0]).not.toHaveProperty(
      'defaultPath'
    );
  });

  // 152 T3 (S3): the choice is remembered, so the next export in the same session reuses it. The
  // first export asks and stores; the second reads the stored post and writes with it directly.
  it('reuses the post chosen by the previous export', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockClear();
    vi.mocked(dialog.save).mockClear();
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/first.pp');
    vi.mocked(dialog.save)
      .mockResolvedValueOnce('/tmp/one.gcode')
      .mockResolvedValueOnce('/tmp/two.gcode');
    let settings: { theme: string; postProcessorPath?: string | null } = {
      theme: 'dark'
    };
    invoke.mockImplementation(
      (command: string, args?: { settings?: typeof settings }) => {
        switch (command) {
          case 'document_status':
            return Promise.resolve(documentStatus);
          case 'cam_context':
            return Promise.resolve(camContext);
          case 'cam_operations':
            return Promise.resolve({ operations: [] });
          case 'list_recents':
            return Promise.resolve(recents);
          case 'get_settings':
            return Promise.resolve(settings);
          case 'update_settings':
            settings = args?.settings ?? settings;
            return Promise.resolve(settings);
          case 'cam_program_write':
            return Promise.resolve(programFile);
          default:
            return Promise.reject(new Error(`no bridge for ${command}`));
        }
      }
    );
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_program_write', {
        request: { postPath: '/tmp/posts/first.pp', outPath: '/tmp/one.gcode' }
      })
    );

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_program_write', {
        request: { postPath: '/tmp/posts/first.pp', outPath: '/tmp/two.gcode' }
      })
    );
    // Asked once, for the first export only.
    expect(dialog.open).toHaveBeenCalledTimes(1);
  });

  // The path the operator picked is what the next export starts from, so the successful export
  // stores it through the settings command that already exists, keeping the theme it read.
  it('persists the chosen post-processor with a successful export', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/grbl.pp');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/board.gcode');
    bridgeWithProgramFile({ theme: 'light' });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('update_settings', {
        settings: { theme: 'light', postProcessorPath: '/tmp/posts/grbl.pp' }
      })
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_program_write', {
        request: { postPath: '/tmp/posts/grbl.pp', outPath: '/tmp/board.gcode' }
      })
    );
  });

  // The preference is a convenience for the next dialog, never a precondition for this export: a
  // settings file that cannot be written (read-only app data, a failing settings command) must not
  // cost the program the operator asked for. The write still runs, and the export is reported for
  // what it did — the lost preference is not an export failure.
  it('still exports the program when remembering the post-processor fails', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/grbl.pp');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/board.gcode');
    bridgeWithProgramFile({ theme: 'dark' });
    const bridge = invoke.getMockImplementation();
    invoke.mockImplementation((command: string, args?: unknown) =>
      command === 'update_settings'
        ? Promise.reject(new Error('the settings file is read-only'))
        : bridge?.(command, args)
    );
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));

    // The chosen post is still offered to the write, with the target the save dialog returned.
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('cam_program_write', {
        request: { postPath: '/tmp/posts/grbl.pp', outPath: '/tmp/board.gcode' }
      })
    );
    // The export completes: the status reports the program, not the preference failure.
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/\/tmp\/board\.gcode/)).toBeTruthy()
    );
    expect(workbenchState.statusKind).toBe('ok');
    expect(workbenchState.statusMessage).not.toMatch(/read-only/);
  });

  it('does nothing at all when the output picker is cancelled', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/grbl.pp');
    vi.mocked(dialog.save).mockResolvedValue(null);
    bridgeWithProgramFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Export G-code' }));
    await waitFor(() =>
      expect(dialog.save).toHaveBeenCalledWith({
        filters: [{ name: 'G-code program', extensions: ['gcode', 'nc'] }]
      })
    );

    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'cam_program_write'
    );
    expect(workbenchState.statusMessage).toBe('Ready');
  });

  // The page repeats the command's refusal; it does not restate the rule that produced it.
  it('reports a refused write with the command code and message verbatim', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/grbl.pp');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/board.gcode');
    const refusal = {
      code: 'no_toolpaths',
      message: 'the document holds no toolpath, so there is no program to emit'
    };
    invoke.mockImplementation((command: string, args?: unknown) => {
      if (command === 'document_status') return Promise.resolve(documentStatus);
      if (command === 'cam_context') return Promise.resolve(camContext);
      if (command === 'cam_operations')
        return Promise.resolve({ operations: [] });
      if (command === 'list_recents') return Promise.resolve(recents);
      if (command === 'get_settings') return Promise.resolve({ theme: 'dark' });
      if (command === 'update_settings') return Promise.resolve(args);
      if (command === 'cam_program_write') return Promise.reject(refusal);
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));

    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() => expect(status.getByText(/no_toolpaths/)).toBeTruthy());
    expect(
      status.getByText(
        /the document holds no toolpath, so there is no program to emit/
      )
    ).toBeTruthy();
    expect(workbenchState.statusKind).toBe('error');
    // The file was chosen and is not the failure: the chosen post is remembered before the write.
    expect(invoke).toHaveBeenCalledWith('update_settings', {
      settings: { theme: 'dark', postProcessorPath: '/tmp/posts/grbl.pp' }
    });
    const commands = invoke.mock.calls.map(([command]) => command);
    expect(commands.indexOf('update_settings')).toBeLessThan(
      commands.indexOf('cam_program_write')
    );
  });

  // 145 T9 (S21): a panicking command crosses as its own structured refusal whose message already
  // carries the panic's text and the log path; the bar shows both, nothing rewritten. The host
  // owns the panic itself — this pins only how the window reports what it received.
  it('reports a panicking command with its panic text and log path', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/grbl.pp');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/board.gcode');
    const refusal = {
      code: 'command_panicked',
      message:
        'the command panicked: forced panic for the test. The panic was logged to /tmp/camcraft-data/camcraft.log'
    };
    invoke.mockImplementation((command: string, args?: unknown) => {
      if (command === 'document_status') return Promise.resolve(documentStatus);
      if (command === 'cam_context') return Promise.resolve(camContext);
      if (command === 'cam_operations')
        return Promise.resolve({ operations: [] });
      if (command === 'list_recents') return Promise.resolve(recents);
      if (command === 'get_settings') return Promise.resolve({ theme: 'dark' });
      if (command === 'update_settings') return Promise.resolve(args);
      if (command === 'cam_program_write') return Promise.reject(refusal);
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Export G-code' }));

    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/command_panicked/)).toBeTruthy()
    );
    expect(status.getByText(/forced panic for the test/)).toBeTruthy();
    expect(status.getByText(/camcraft\.log/)).toBeTruthy();
    expect(workbenchState.statusKind).toBe('error');
  });

  // 129 T6: the dialogs are host code and can fail. Both pickers live inside the handler's `try`, so
  // a rejection lands on the page's error status with the dialog's own message — no command is
  // invoked, and nothing claims a program was written.
  it('reports a failing post-processor picker without invoking the command', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockRejectedValue(new Error('permission denied'));
    bridgeWithProgramFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Export G-code' }));
    await waitFor(() => expect(dialog.open).toHaveBeenCalled());

    expect(dialog.save).not.toHaveBeenCalled();
    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'cam_program_write'
    );
    expect(workbenchState.statusKind).toBe('error');
    expect(workbenchState.statusMessage).not.toBe('Ready');
    expect(workbenchState.statusMessage).not.toMatch(/Program written/);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(/permission denied/)
    ).toBeTruthy();
  });

  it('reports a failing output picker without invoking the command', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/posts/grbl.pp');
    vi.mocked(dialog.save).mockRejectedValue(
      new Error('the save dialog could not be opened')
    );
    bridgeWithProgramFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Export G-code' }));
    await waitFor(() => expect(dialog.save).toHaveBeenCalled());

    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'cam_program_write'
    );
    expect(workbenchState.statusKind).toBe('error');
    expect(workbenchState.statusMessage).not.toBe('Ready');
    expect(workbenchState.statusMessage).not.toMatch(/Program written/);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /the save dialog could not be opened/
      )
    ).toBeTruthy();
  });

  // 148 T1 (S1 · G-EXP-02): the document export the ribbon's File group reaches. One save dialog
  // (defaulting to `out.dxf`), one command — the same producer `cam-cli export --format dxf` calls —
  // and the page repeats the refusal the command answers with instead of restating its rules.
  const exportFile = {
    schema: 'cam-export-file@1',
    path: '/tmp/out.dxf',
    bytes: 412
  };

  function bridgeWithExportFile() {
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve(recents);
        case 'document_export_write':
          return Promise.resolve(exportFile);
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
  }

  it('exports the document through the save dialog and reports the write', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/out.dxf');
    bridgeWithExportFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Export DXF' }));

    // The dialog starts at the name the criterion names and offers the one format this command
    // writes; a cancelled dialog invokes nothing and changes nothing.
    await waitFor(() =>
      expect(dialog.save).toHaveBeenCalledWith({
        defaultPath: 'out.dxf',
        filters: [{ name: 'DXF drawing', extensions: ['dxf'] }]
      })
    );
    // The request shape is the Rust `ExportWriteRequest`:
    // `{ request: { outPath } }`, camelCase by its `serde(rename_all = "camelCase")`.
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('document_export_write', {
        request: { outPath: '/tmp/out.dxf' }
      })
    );
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() => expect(status.getByText(/out\.dxf/)).toBeTruthy());
    expect(status.getByText(/412 bytes/)).toBeTruthy();
    expect(workbenchState.statusKind).toBe('ok');
  });

  it('names the export refusal verbatim and invokes the write only through the command', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/out.dxf');
    const refusal = {
      code: 'export_refused',
      message:
        'dxf refused: the layer id "top\\u{7}" carries a control character, which would break the group-code stream'
    };
    invoke.mockImplementation((command: string) => {
      if (command === 'document_status') return Promise.resolve(documentStatus);
      if (command === 'cam_context') return Promise.resolve(camContext);
      if (command === 'cam_operations')
        return Promise.resolve({ operations: [] });
      if (command === 'list_recents') return Promise.resolve(recents);
      if (command === 'document_export_write') return Promise.reject(refusal);
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Export DXF' }));

    await waitFor(() => expect(workbenchState.statusKind).toBe('error'));
    // The reason the format refused, verbatim: the page never re-words it.
    expect(workbenchState.statusMessage).toContain(refusal.message);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /dxf refused: the layer id/
      )
    ).toBeTruthy();
  });

  it('does nothing at all when the export dialog is cancelled', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.save).mockResolvedValue(null);
    bridgeWithExportFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Export DXF' }));
    await waitFor(() => expect(dialog.save).toHaveBeenCalled());

    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'document_export_write'
    );
    expect(workbenchState.statusMessage).toBe('Ready');
  });

  // 148 T2 (S3 · G-EXP-04): the print. One save dialog and one command — the export crate's own
  // PDF producer — and the page repeats the refusal the command answers with instead of
  // restating its rules.
  const pdfFile = {
    schema: 'cam-pdf-file@1',
    path: '/tmp/out.pdf',
    bytes: 1240
  };

  function bridgeWithPdfFile() {
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve(recents);
        case 'pdf_print_write':
          return Promise.resolve(pdfFile);
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
  }

  it('prints the document through the save dialog and reports the write', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/out.pdf');
    bridgeWithPdfFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Print (PDF)' }));

    // The dialog offers the one format this command writes; a cancelled dialog invokes nothing
    // and changes nothing.
    await waitFor(() =>
      expect(dialog.save).toHaveBeenCalledWith({
        filters: [{ name: 'PDF document', extensions: ['pdf'] }]
      })
    );
    // The request shape is the Rust `PdfPrintRequest`:
    // `{ request: { outPath } }`, camelCase by its `serde(rename_all = "camelCase")`.
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('pdf_print_write', {
        request: { outPath: '/tmp/out.pdf' }
      })
    );
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() => expect(status.getByText(/out\.pdf/)).toBeTruthy());
    expect(status.getByText(/1240 bytes/)).toBeTruthy();
    expect(workbenchState.statusKind).toBe('ok');
  });

  it('names the print refusal verbatim and invokes the write only through the command', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.save).mockResolvedValue('/tmp/out.pdf');
    const refusal = {
      code: 'pdf_refused',
      message:
        'pdf refused: toolpath "TP1" names entity "E2", which the document does not hold'
    };
    invoke.mockImplementation((command: string) => {
      if (command === 'document_status') return Promise.resolve(documentStatus);
      if (command === 'cam_context') return Promise.resolve(camContext);
      if (command === 'cam_operations')
        return Promise.resolve({ operations: [] });
      if (command === 'list_recents') return Promise.resolve(recents);
      if (command === 'pdf_print_write') return Promise.reject(refusal);
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Print (PDF)' }));

    await waitFor(() => expect(workbenchState.statusKind).toBe('error'));
    // The reason the print refused, verbatim: the page never re-words it.
    expect(workbenchState.statusMessage).toContain(refusal.message);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /pdf refused: toolpath/
      )
    ).toBeTruthy();
  });

  it('does nothing at all when the print dialog is cancelled', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.save).mockResolvedValue(null);
    bridgeWithPdfFile();
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'Print (PDF)' }));
    await waitFor(() => expect(dialog.save).toHaveBeenCalled());

    expect(invoke.mock.calls.map(([command]) => command)).not.toContain(
      'pdf_print_write'
    );
    expect(workbenchState.statusMessage).toBe('Ready');
  });

  // 131 T1 (S2): `New project` no longer creates an empty document that the viewport answers with a
  // made-up scene. It asks for the Gerber/Excellon folder and imports it, exactly like the ribbon's
  // folder action.
  it('asks for the board folder through New and never creates a document', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'New' }));

    await waitFor(() =>
      expect(dialog.open).toHaveBeenCalledWith({
        directory: true,
        multiple: false
      })
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_board_sources', {
        path: '/tmp/board-sources',
        confirmed: false
      })
    );
    expect(invoke.mock.calls.filter(([cmd]) => cmd === 'new_document')).toEqual(
      []
    );
  });

  it('does nothing at all when the board folder picker is cancelled', async () => {
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue(null);
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('document_status'));
    await user.click(screen.getByRole('button', { name: 'New' }));
    await waitFor(() => expect(dialog.open).toHaveBeenCalled());

    const commands = invoke.mock.calls.map(([cmd]) => cmd);
    expect(commands).not.toContain('open_board_sources');
    expect(commands).not.toContain('new_document');
    expect(workbenchState.statusMessage).not.toMatch(
      /Board sources opened|New document/
    );
  });

  // 131 T1 (S8): with no document the viewport declares absence and offers the folder action instead
  // of drawing a board nobody imported.
  it('renders the empty board state with its folder action when no document is open', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'document_status') return Promise.resolve(null);
      if (command === 'list_recents') return Promise.resolve(recents);
      if (command === 'cam_context') {
        return Promise.resolve({ layers: [], toolpaths: [] });
      }
      if (command === 'cam_operations')
        return Promise.resolve({ operations: [] });
      if (command === 'open_board_sources') {
        return Promise.resolve({
          schema: 'cam-board-sources@1',
          document: {
            ...documentStatus,
            dirty: true,
            path: null,
            layerCount: 8
          },
          importedCount: 8,
          unrecognizedCount: 2,
          warningCount: 0
        });
      }
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    expect(await screen.findByText(/No board is open/)).toBeTruthy();
    // The recents the empty state shows are the page's own `list_recents` read, not a second fetch.
    expect(await screen.findByText(recents[0].name)).toBeTruthy();
    expect(
      invoke.mock.calls.filter(([cmd]) => cmd === 'list_recents')
    ).toHaveLength(1);

    await user.click(screen.getByRole('button', { name: 'Open board folder' }));

    await waitFor(() =>
      expect(dialog.open).toHaveBeenCalledWith({
        directory: true,
        multiple: false
      })
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_board_sources', {
        path: '/tmp/board-sources',
        confirmed: false
      })
    );
  });

  // 131 T1 (S12): `Back` used to navigate to `/`, the start screen. It now closes the project where
  // it is, so the ribbon keeps its command and the workbench shows its empty state.
  it('closes the project locally on Back without navigating', async () => {
    const navigation = await import('$app/navigation');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(workbenchState.document).not.toBeNull());
    const [home] = screen.getAllByLabelText('Home');
    await user.click(home);

    await waitFor(() => expect(workbenchState.document).toBeNull());
    expect(navigation.goto).not.toHaveBeenCalled();
    expect(workbenchState.operations).toEqual([]);
    expect(workbenchState.browserSources).toEqual([]);
    expect(workbenchState.browserToolpaths).toEqual([]);
    expect(
      within(screen.getByLabelText('Status bar')).getByText(/No project open/)
    ).toBeTruthy();
    expect(await screen.findByText(/No board is open/)).toBeTruthy();
  });

  // 131 S12: `Back` closes the project by dropping the document. Save and Save as must refuse
  // rather than reach `save_document`, whose `path: null` fallback would re-attach and re-save the
  // closed project (`src-tauri/src/lib.rs:928-933`).
  it('refuses Save and Save as with no project open and invokes nothing', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'document_status') return Promise.resolve(null);
      if (command === 'list_recents') return Promise.resolve([]);
      if (command === 'cam_context') {
        return Promise.resolve({ layers: [], toolpaths: [] });
      }
      if (command === 'cam_operations')
        return Promise.resolve({ operations: [] });
      return Promise.reject(new Error(`no bridge for ${command}`));
    });
    const dialog = await import('@tauri-apps/plugin-dialog');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    expect(await screen.findByText(/No board is open/)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Save' }));
    await user.click(screen.getByRole('button', { name: 'Save as' }));

    expect(invoke.mock.calls.map(([cmd]) => cmd)).not.toContain(
      'save_document'
    );
    expect(dialog.save).not.toHaveBeenCalled();
    expect(
      within(screen.getByLabelText('Status bar')).getByText(/No project open/)
    ).toBeTruthy();
  });

  it('does not re-save the closed project after Back', async () => {
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() => expect(workbenchState.document).not.toBeNull());
    const [home] = screen.getAllByLabelText('Home');
    await user.click(home);
    await waitFor(() => expect(workbenchState.document).toBeNull());

    const savesBefore = invoke.mock.calls.filter(
      ([cmd]) => cmd === 'save_document'
    ).length;
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(
      invoke.mock.calls.filter(([cmd]) => cmd === 'save_document').length
    ).toBe(savesBefore);
    expect(workbenchState.document).toBeNull();
    expect(
      within(screen.getByLabelText('Status bar')).getByText(/No project open/)
    ).toBeTruthy();
  });

  // 129: the Browser used to list recents and reopen one through the bridge (095 T5 / L8e).
  // The object browser was replaced by the cam_context Sources/Toolpaths view (approved design:
  // design/object-browser/01-grouped-tree.html). Recents are no longer rendered in the Browser and
  // there is no browser affordance to reopen one, so the reopen-by-click coverage is gone with that
  // affordance. The test asserts the real browser content and that the removed recents section is
  // absent.
  it('shows cam_context objects in the browser (no recent-reopen affordance)', async () => {
    render(WorkbenchPage, {});

    // The browser now renders the real cam_context objects, not recents.
    const browser = screen.getByLabelText('Browser');
    const sourceRow = await within(browser).findByRole('button', {
      name: /^F\.Cu/
    });
    expect(sourceRow).toBeTruthy();
    expect(within(browser).getByRole('tab', { name: /Sources/ })).toBeTruthy();
    expect(
      within(browser).getByRole('tab', { name: /Toolpaths/ })
    ).toBeTruthy();

    // The removed recents section is not present in the browser.
    expect(
      within(browser).queryByRole('button', { name: recents[0].name })
    ).toBeNull();
  });

  // 124 T4 (S6): the page owns the collapse state and the root carries the geometry attribute so
  // every chrome offset reads the same `--ribbon-h` source.
  it('flips the root data-ribbon attribute from the ribbon control', async () => {
    const user = userEvent.setup();
    const { container } = render(WorkbenchPage, {});

    const root = container.querySelector('[data-ribbon]') as HTMLElement;
    expect(root?.getAttribute('data-ribbon')).toBe('expanded');

    await user.click(screen.getByRole('button', { name: 'Collapse ribbon' }));

    expect(root?.getAttribute('data-ribbon')).toBe('collapsed');
    expect(screen.getByRole('button', { name: 'Expand ribbon' })).toBeTruthy();
  });

  // 095 T3 item 4/5: the HUD and status bar read real state only.
  it('renders the artboard chrome labels without inventing coordinates', () => {
    render(WorkbenchPage, {});

    const hud = screen.getByLabelText('Viewport status');
    // The HUD names the 2D board view the app draws; the 3D viewport claim went with the 3D renderer.
    expect(hud.textContent).toContain('2D Board');
    expect(hud.textContent).not.toContain('3D Viewport');
    expect(screen.getByText('X —')).toBeTruthy();
    expect(screen.getByText('mm · Grid 1 mm · GRBL')).toBeTruthy();
  });

  // 131 T3 (S9): an import is a fresh board even when the new document keeps the previous path and
  // layer count, so the page bumps the revision the 2D view watches and the geometry is read again.
  it('signals a fresh import so the board view refetches its geometry', async () => {
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(camContext);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve(recents);
        case 'board_geometry':
          return Promise.resolve({
            schema: 'cam-board-geometry@1',
            units: 'mm',
            bounds: null,
            layers: []
          });
        case 'open_board_sources':
          // Same path and layer count as the document already open: only the revision differs.
          return Promise.resolve({
            schema: 'cam-board-sources@1',
            document: documentStatus,
            importedCount: 8,
            unrecognizedCount: 0,
            warningCount: 0
          });
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await waitFor(() =>
      expect(
        invoke.mock.calls.filter(([cmd]) => cmd === 'board_geometry')
      ).toHaveLength(1)
    );

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    await waitFor(() =>
      expect(
        invoke.mock.calls.filter(([cmd]) => cmd === 'board_geometry')
      ).toHaveLength(2)
    );
  });

  // 145 T5 (S14): the discard barrier lives at the command boundary. The page asks first with
  // `confirmed: false`; only the command's structured refusal (`document_unsaved`) leads to the
  // operator question, and only an explicit yes re-invokes with `confirmed: true`.
  const unsavedRefusal = {
    code: 'document_unsaved',
    message:
      'the open document has unsaved changes; the request did not confirm discarding them'
  };

  function bridgeWithUnsavedDocument(): void {
    invoke.mockImplementation(
      (command: string, args?: { confirmed?: boolean; path?: string }) => {
        switch (command) {
          case 'document_status':
            return Promise.resolve(documentStatus);
          case 'cam_context':
            return Promise.resolve(camContext);
          case 'cam_operations':
            return Promise.resolve({ operations: [] });
          case 'list_recents':
            return Promise.resolve(recents);
          case 'open_document':
            return args?.confirmed
              ? Promise.resolve(documentStatus)
              : Promise.reject(unsavedRefusal);
          case 'open_board_sources':
            return args?.confirmed
              ? Promise.resolve({
                  schema: 'cam-board-sources@1',
                  document: { ...documentStatus, layerCount: 8 },
                  importedCount: 8,
                  unrecognizedCount: 0,
                  warningCount: 0
                })
              : Promise.reject(unsavedRefusal);
          default:
            return Promise.reject(new Error(`no bridge for ${command}`));
        }
      }
    );
  }

  it('asks the operator on the refusal and re-opens with an explicit confirmation', async () => {
    bridgeWithUnsavedDocument();
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/otro.cmc');
    vi.mocked(dialog.ask).mockResolvedValue(true);
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Open' }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_document', {
        path: '/tmp/otro.cmc',
        confirmed: false
      })
    );
    await waitFor(() => expect(dialog.ask).toHaveBeenCalled());
    expect(vi.mocked(dialog.ask).mock.calls[0]?.[0]).toMatch(/unsaved changes/);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_document', {
        path: '/tmp/otro.cmc',
        confirmed: true
      })
    );
    await waitFor(() =>
      expect(
        within(screen.getByLabelText('Status bar')).getByText(/Document opened/)
      ).toBeTruthy()
    );
  });

  it('keeps the document when the operator declines the discard', async () => {
    bridgeWithUnsavedDocument();
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/otro.cmc');
    vi.mocked(dialog.ask).mockResolvedValue(false);
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Open' }));

    await waitFor(() => expect(dialog.ask).toHaveBeenCalled());
    // One ask, one unconfirmed attempt, and nothing else: a decline changed nothing.
    const openCalls = invoke.mock.calls.filter(
      ([command]) => command === 'open_document'
    );
    expect(openCalls).toHaveLength(1);
    expect(openCalls[0][1]).toEqual({
      path: '/tmp/otro.cmc',
      confirmed: false
    });
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/keeps its unsaved changes/)).toBeTruthy()
    );
    expect(workbenchState.statusKind).toBe('info');
  });

  it('does not re-invoke when the discard question itself fails', async () => {
    bridgeWithUnsavedDocument();
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/otro.cmc');
    vi.mocked(dialog.ask).mockRejectedValue(new Error('dialog failed'));
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(screen.getByRole('button', { name: 'Open' }));

    await waitFor(() => expect(dialog.ask).toHaveBeenCalled());
    const openCalls = invoke.mock.calls.filter(
      ([command]) => command === 'open_document'
    );
    expect(openCalls).toHaveLength(1);
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() => expect(status.getByText(/dialog failed/)).toBeTruthy());
    expect(workbenchState.statusKind).toBe('error');
  });

  it('asks before a board-sources import replaces a dirty document', async () => {
    bridgeWithUnsavedDocument();
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    vi.mocked(dialog.ask).mockResolvedValue(true);
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_board_sources', {
        path: '/tmp/board-sources',
        confirmed: false
      })
    );
    await waitFor(() => expect(dialog.ask).toHaveBeenCalled());
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('open_board_sources', {
        path: '/tmp/board-sources',
        confirmed: true
      })
    );
    const status = within(screen.getByLabelText('Status bar'));
    await waitFor(() =>
      expect(status.getByText(/8 layers from 8 files/)).toBeTruthy()
    );
  });

  // The confirmed board-sources path merges into the open document; the question must say that,
  // not offer a discard the command will not perform (review R3-003).
  it('asks the board-sources question about the merge, not a discard', async () => {
    bridgeWithUnsavedDocument();
    const dialog = await import('@tauri-apps/plugin-dialog');
    vi.mocked(dialog.open).mockResolvedValue('/tmp/board-sources');
    vi.mocked(dialog.ask).mockResolvedValue(true);
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    await user.click(
      screen.getByRole('button', { name: 'Open board sources' })
    );

    await waitFor(() => expect(dialog.ask).toHaveBeenCalled());
    const question = String(vi.mocked(dialog.ask).mock.calls[0]?.[0]);
    expect(question).toMatch(/adds to the open document/);
    expect(question).toMatch(/unsaved changes stay/i);
    expect(question).not.toMatch(/Discard/);
  });

  // 145 T5 (S14): the autosave tick is the page's own timer: it offers the host one tick per
  // interval while the page lives and stops offering when it unmounts. Whether the host writes is
  // the command's decision, not the page's.
  it('offers the host an autosave tick on a timer and stops it on unmount', async () => {
    vi.useFakeTimers();
    try {
      invoke.mockImplementation((command: string) => {
        switch (command) {
          case 'document_status':
            return Promise.resolve(documentStatus);
          case 'cam_context':
            return Promise.resolve(camContext);
          case 'cam_operations':
            return Promise.resolve({ operations: [] });
          case 'list_recents':
            return Promise.resolve(recents);
          case 'autosave_document':
            return Promise.resolve(documentStatus);
          default:
            return Promise.reject(new Error(`no bridge for ${command}`));
        }
      });
      const autosaveCalls = () =>
        invoke.mock.calls.filter(([command]) => command === 'autosave_document')
          .length;
      const { unmount } = render(WorkbenchPage, {});

      await vi.advanceTimersByTimeAsync(AUTOSAVE_INTERVAL_MS);
      const afterOneInterval = autosaveCalls();
      expect(afterOneInterval).toBeGreaterThan(0);

      unmount();
      await vi.advanceTimersByTimeAsync(AUTOSAVE_INTERVAL_MS * 3);
      expect(autosaveCalls()).toBe(afterOneInterval);
    } finally {
      vi.useRealTimers();
    }
  });

  // 154 T3 (S4, gap B3): both Board commands open their dialogs from the ribbon and reach the
  // layer / origin commands with the document's own ids and corner vocabulary.
  it('opens the Layers dialog from the ribbon and lists cam_context layers', async () => {
    const user = userEvent.setup();
    render(WorkbenchPage, {});

    const button = await screen.findByRole('button', { name: 'Layers' });
    await waitFor(() =>
      expect((button as HTMLButtonElement).disabled).toBe(false)
    );
    await user.click(button);

    const dialog = await screen.findByRole('dialog', { name: 'Layers' });
    expect(
      within(dialog).getByRole('textbox', { name: 'Name of F.Cu' })
    ).toHaveProperty('value', 'F.Cu');
    expect(within(dialog).getByText('12')).toBeTruthy();
  });

  it('opens the Origin dialog and calls board_set_origin with the chosen corner', async () => {
    const user = userEvent.setup();
    let origin = 'bottom_left';
    invoke.mockImplementation(
      (command: string, args?: Record<string, unknown>) => {
        switch (command) {
          case 'document_status':
            return Promise.resolve(documentStatus);
          case 'cam_context':
            return Promise.resolve({ ...camContext, setupOrigin: origin });
          case 'cam_operations':
            return Promise.resolve({ operations: [] });
          case 'list_recents':
            return Promise.resolve(recents);
          case 'board_set_origin':
            origin = String(args?.corner);
            return Promise.resolve(documentStatus);
          case 'cam_plan_generate':
            return Promise.resolve({
              schema: 'cam-plan@1',
              segments: [],
              timeS: 0,
              cutMm: 0,
              travelMm: 0
            });
          default:
            return Promise.reject(new Error(`no bridge for ${command}`));
        }
      }
    );
    render(WorkbenchPage, {});

    const button = await screen.findByRole('button', { name: 'Origin' });
    await waitFor(() =>
      expect((button as HTMLButtonElement).disabled).toBe(false)
    );
    await user.click(button);

    const dialog = await screen.findByRole('dialog', { name: 'Origin' });
    await user.click(within(dialog).getByRole('button', { name: 'Center' }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('board_set_origin', {
        corner: 'center'
      })
    );
    expect(
      within(screen.getByLabelText('Status bar')).getByText(
        /Setup origin: Center/
      )
    ).toBeTruthy();
  });

  it('shows an origin refusal on the status bar', async () => {
    const user = userEvent.setup();
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve({ ...camContext, setupOrigin: 'bottom_left' });
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve(recents);
        case 'board_set_origin':
          return Promise.reject({
            code: 'origin_refused',
            message: 'the origin cannot be changed right now'
          });
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    render(WorkbenchPage, {});

    const button = await screen.findByRole('button', { name: 'Origin' });
    await waitFor(() =>
      expect((button as HTMLButtonElement).disabled).toBe(false)
    );
    await user.click(button);
    const dialog = await screen.findByRole('dialog', { name: 'Origin' });
    await user.click(within(dialog).getByRole('button', { name: 'Top left' }));

    await waitFor(() =>
      expect(
        within(screen.getByLabelText('Status bar')).getByText(/origin_refused/)
      ).toBeTruthy()
    );
    expect(within(dialog).getByRole('alert').textContent).toContain(
      'the origin cannot be changed right now'
    );
  });

  // 154 T6 (S6, gap B5): the 2-Sided dialog opens from the ribbon and reaches the two geometry
  // commands through the page's real wiring.
  it('opens the 2-Sided dialog and creates the alignment frame then reflects in X', async () => {
    const user = userEvent.setup();
    const geometryEdit = {
      schema: 'cam-geometry@1',
      document: { ...documentStatus, dirty: true },
      historyDepth: 1,
      canUndo: true,
      canRedo: false,
      createdEntities: [],
      removedEntities: []
    };
    const twoSidedContext = {
      ...camContext,
      layers: [
        ...camContext.layers,
        {
          id: 'drill',
          effectiveName: 'Excellon',
          role: 'drill',
          entityCount: 1
        }
      ]
    };
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'document_status':
          return Promise.resolve(documentStatus);
        case 'cam_context':
          return Promise.resolve(twoSidedContext);
        case 'cam_operations':
          return Promise.resolve({ operations: [] });
        case 'list_recents':
          return Promise.resolve(recents);
        case 'board_geometry':
          return Promise.resolve({
            schema: 'cam-board-geometry@1',
            units: 'mm',
            bounds: null,
            layers: [
              {
                id: 'layer-fcu',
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
          });
        case 'geometry_add_drill':
        case 'geometry_mirror':
          return Promise.resolve(geometryEdit);
        default:
          return Promise.reject(new Error(`no bridge for ${command}`));
      }
    });
    try {
      render(WorkbenchPage, {});

      const button = await screen.findByRole('button', { name: '2-Sided' });
      await waitFor(() =>
        expect((button as HTMLButtonElement).disabled).toBe(false)
      );
      await user.click(button);

      const dialog = await screen.findByRole('dialog', { name: '2-Sided' });
      await waitFor(() =>
        expect(
          (
            within(dialog).getByRole('combobox', {
              name: 'Frame layer'
            }) as HTMLSelectElement
          ).value
        ).toBe('drill')
      );
      await user.click(
        within(dialog).getByRole('button', { name: 'Create alignment frame' })
      );

      await waitFor(() =>
        expect(
          invoke.mock.calls.filter(([cmd]) => cmd === 'geometry_add_drill')
        ).toHaveLength(4)
      );

      await user.click(
        within(dialog).getByRole('button', { name: 'Reflect in X' })
      );

      await waitFor(() =>
        expect(invoke).toHaveBeenCalledWith('geometry_mirror', {
          request: { entityIds: ['D1'], x: 0, y: 0, axis: 'X' }
        })
      );
      expect(
        within(screen.getByLabelText('Status bar')).getByText(
          /Reflected in X: 1 entities mirrored/
        )
      ).toBeTruthy();
    } finally {
      closeTwoSided();
    }
  });
});
