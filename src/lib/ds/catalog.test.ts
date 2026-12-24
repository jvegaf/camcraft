import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import RibbonToolbar from '$lib/components/organisms/RibbonToolbar.svelte';
import { setDocument } from '$lib/components/workbench/workbench.svelte';
import {
  buildBoard,
  CATALOG,
  type CatalogEntry,
  findCatalogEntry
} from './catalog';
import type { ComponentEntry } from './inventory';
import { layerForPath } from './inventory';
import { inventory } from './inventory.generated';

// The ribbon toolbar reads the theme store through Tauri; render it below with the same bridge the
// component tests use.
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

beforeEach(() => {
  setDocument(null);
  document.documentElement.removeAttribute('data-theme');
});
afterEach(() => {
  setDocument(null);
  document.documentElement.removeAttribute('data-theme');
});

// Contract for the catalog manifest and the progress board (097 T2 + T3, S2). Two honesty rules are
// pinned here: the manifest covers exactly the components the inventory derived, and a component
// that cannot render without host IPC, a live store or a canvas is declared `renderable: false`
// with a reason instead of posing as covered.
describe('catalog manifest', () => {
  it('has a unique slug and one entry per atomic component', () => {
    const slugs = CATALOG.map(entry => entry.slug);
    expect(new Set(slugs).size).toBe(slugs.length);

    const catalogPaths = new Set(CATALOG.map(entry => entry.path));
    for (const component of inventory) {
      if (component.layer === 'unclassified') continue;
      expect(
        catalogPaths.has(component.path),
        `missing catalog entry: ${component.path}`
      ).toBe(true);
    }
  });

  it('declares the layer the inventory derived for every component', () => {
    for (const entry of CATALOG) {
      expect(entry.layer, entry.slug).toBe(layerForPath(entry.path));
    }
  });

  it('derives at least one state per component from its real props', () => {
    for (const entry of CATALOG) {
      expect(entry.states.length, entry.slug).toBeGreaterThan(0);
      const labels = entry.states.map(state => state.label);
      expect(new Set(labels).size, entry.slug).toBe(labels.length);
    }
  });

  it('gives every non-isolatable component a reason and no rendered states', () => {
    const notRenderable = CATALOG.filter(entry => !entry.renderable);

    expect(notRenderable.map(entry => entry.slug).sort()).toEqual([
      'board-canvas',
      'cam-object-browser',
      'operation-inspector',
      'ribbon-toolbar',
      'settings-dialog',
      'status-bar',
      'tool-library-panel',
      'viewport-hud'
    ]);
    for (const entry of notRenderable) {
      expect(entry.reason, entry.slug).toBeTruthy();
      expect(entry.states.length, entry.slug).toBeGreaterThan(0);
    }
  });

  // --- Exact consumers (102 T3, S2) --------------------------------------------------------------

  it('credits an atom only to the file that names it, not to its barrel siblings', () => {
    // Before 102 every importer of `atoms/index.ts` counted as a consumer of all six atoms: three
    // files x six atoms. With the named binding, a component no longer credits `Glyph`, `KeyHint`
    // or `StatusDot` through the barrel, and each atom keeps only its real importers. The tool
    // library page names `Button` alone through the barrel, so it credits no other atom. 124 T5
    // removes `ToolRail`, so its `Button` and `Icon` credits go with it.
    const atoms = Object.fromEntries(
      inventory
        .filter(component => component.layer === 'atom')
        .map(component => [
          component.name,
          component.consumers.map(consumer => consumer.split('/').pop())
        ])
    );

    expect(atoms).toEqual({
      Button: [
        'BoardEmptyState.svelte',
        'OperationInspector.svelte',
        'SettingsDialog.svelte',
        'ToolLibraryPage.svelte',
        'ToolLibraryWindow.svelte'
      ],
      Glyph: ['SettingsDialog.svelte', 'ToolLibraryWindow.svelte'],
      Icon: [
        'IconButton.svelte',
        'RibbonCommand.svelte',
        'CommandSearch.svelte',
        'PanelRow.svelte',
        'RibbonToolbar.svelte',
        'SettingsDialog.svelte',
        'ToolLibraryWindow.svelte'
      ],
      IconButton: ['RibbonToolbar.svelte'],
      KeyHint: ['CommandSearch.svelte'],
      RibbonCommand: ['RibbonToolbar.svelte'],
      RibbonTab: ['RibbonTabs.svelte'],
      Select: ['OperationInspector.svelte', 'ToolLibraryDetail.svelte'],
      StatusDot: ['PanelRow.svelte']
    });
  });

  it('counts in-use from those exact consumers and reports every zero honestly', () => {
    const board = buildBoard(inventory, CATALOG);
    const inUse = inventory.filter(component => component.consumers.length > 0);
    const zero = inventory.filter(
      component => component.consumers.length === 0
    );

    expect(board.layers.reduce((total, layer) => total + layer.inUse, 0)).toBe(
      inUse.length
    );
    // 102 S3: no fallback re-inflates a zero. 124 L7 shipped the two ribbon atoms together with the
    // two molecules so the atoms already had a real consumer; 124 T3 makes `RibbonToolbar` the file
    // that names the molecules and the command atom it fills their rows with, so the list is empty.
    // The assertion stays so any component that ends at zero is reported instead of hidden.
    expect(zero.map(component => component.name)).toEqual(['PanelRow']);
  });

  it('finds an entry by slug and returns undefined for anything else', () => {
    expect(findCatalogEntry('button')?.name).toBe('Button');
    expect(findCatalogEntry('nope')).toBeUndefined();
    expect(findCatalogEntry('')).toBeUndefined();
  });

  it('pins the RibbonCommand disabled reason to the wired ribbon truth (154 T8)', async () => {
    // The catalog used to advertise `Layers` as disabled with «— not available yet: the layer
    // tree is not wired.». All five commands are now wired; only the absence of a document (or
    // toolpath for Generate plan) disables them, with the reasons RibbonToolbar actually uses.
    // Assert through the rendered toolbar instead of scanning its source text, so a refactor that
    // keeps the behavior cannot break this contract.
    const disabled = findCatalogEntry('ribbon-command')?.states.find(
      state => state.label === 'disabled with reason'
    );
    const catalogReason = disabled?.props.reason;
    expect(catalogReason).toBe('— no document is open to configure.');
    expect(catalogReason).not.toContain('not available yet');

    const user = userEvent.setup();
    const handlers = {
      onLayers: vi.fn(),
      onOrigin: vi.fn(),
      onTwoSided: vi.fn(),
      onGeneratePlan: vi.fn(),
      onConsole: vi.fn()
    };
    render(RibbonToolbar, handlers);

    // With no document, the four document-gated commands carry the catalog's exact reason.
    for (const label of ['Layers', 'Origin', '2-Sided']) {
      const button = screen.getByRole('button', { name: label });
      expect((button as HTMLButtonElement).disabled, label).toBe(true);
      expect(button.getAttribute('title'), label).toBe(catalogReason);
    }
    const plan = screen.getByRole('button', { name: 'Generate plan' });
    expect((plan as HTMLButtonElement).disabled).toBe(true);
    expect(plan.getAttribute('title')).toBe('— no toolpath to plan yet');

    // Console lives in the View band.
    await user.click(screen.getByRole('tab', { name: 'View' }));
    const consoleButton = screen.getByRole('button', { name: 'Console' });
    expect((consoleButton as HTMLButtonElement).disabled).toBe(true);
    expect(consoleButton.getAttribute('title')).toBe(catalogReason);

    // With a document holding a toolpath, all five wired commands are enabled.
    setDocument({
      schema: 'camcraft.document',
      documentSchema: 'camcraft.document/1',
      dirty: false,
      path: '/tmp/board.cmc',
      layerCount: 2,
      toolpathCount: 1,
      boardWidthMm: 100,
      boardHeightMm: 50,
      boardThicknessMm: 1.6
    });
    await tick();
    expect((consoleButton as HTMLButtonElement).disabled).toBe(false);
    expect(consoleButton.getAttribute('title')).toBeNull();

    await user.click(screen.getByRole('tab', { name: 'Home' }));
    for (const label of ['Layers', 'Origin', '2-Sided', 'Generate plan']) {
      const button = screen.getByRole('button', { name: label });
      expect((button as HTMLButtonElement).disabled, label).toBe(false);
      expect(button.getAttribute('title'), label).toBeNull();
    }
  });

  it('keeps tool library fixtures DS-only and renders the window through the DS preview (041 T5 S10)', () => {
    // Boundary: no product component or route imports the DS fixtures/preview source.
    // Source-scan via Vite glob (no node:fs types needed) so this fails if product code imports it.
    const productModules = import.meta.glob(
      [
        '/src/lib/components/**/*.{svelte,ts,js}',
        '/src/routes/**/*.{svelte,ts,js}'
      ],
      { query: '?raw', import: 'default', eager: true }
    ) as Record<string, string>;
    const offenders = Object.entries(productModules)
      .filter(
        ([, source]) =>
          source.includes('ds/fixtures/toolLibrary') ||
          source.includes('ds/previews/ToolLibraryWindowPreview')
      )
      .map(([path]) => path);
    expect(offenders).toEqual([]);

    // No route passes the preview source (route renders catalog entry generically).
    const slugPage = productModules['/src/routes/ds/[slug]/+page.svelte'] ?? '';
    expect(slugPage).not.toContain('toolLibraryFixtureSource');
    expect(slugPage).not.toContain('ToolLibraryWindowPreview');

    const entry = findCatalogEntry('tool-library-window');
    expect(entry?.renderable).toBe(true);
    expect(entry?.reason).toBeUndefined();
    expect(entry?.states.some(s => /loaded pcb library/i.test(s.label))).toBe(
      true
    );
  });
  // --- Classification closure (101 T3, S3) ------------------------------------------------------

  it('leaves zero unclassified components in the derived inventory', () => {
    const board = buildBoard(inventory, CATALOG);

    expect(board.unclassified.map(component => component.path)).toEqual([]);
  });

  it('gives the four components that remain components a sheet in their layer', () => {
    const expected = [
      {
        slug: 'glyph',
        path: 'src/lib/components/atoms/Glyph.svelte',
        layer: 'atom',
        renderable: true
      },
      {
        slug: 'settings-dialog',
        path: 'src/lib/components/organisms/SettingsDialog.svelte',
        layer: 'organism',
        renderable: false
      },
      {
        slug: 'board-canvas',
        path: 'src/lib/components/organisms/BoardCanvas.svelte',
        layer: 'organism',
        renderable: false
      },
      {
        slug: 'board-empty-state',
        path: 'src/lib/components/organisms/BoardEmptyState.svelte',
        layer: 'organism',
        renderable: true
      }
    ];

    for (const item of expected) {
      const entry = findCatalogEntry(item.slug);
      expect(entry?.path, item.slug).toBe(item.path);
      expect(entry?.layer, item.slug).toBe(item.layer);
      expect(entry?.renderable, item.slug).toBe(item.renderable);
    }
  });

  it('stops counting the workbench page as a component', () => {
    // The shell became the body of `src/routes/workbench/+page.svelte` (101 T2), so the derived
    // inventory dropped from 21 to 20 components and nothing carries the old name. 124 T0 registers
    // the five `ToolLibrary*` organisms that were committed without a catalog entry, so the same
    // derived inventory counted 25. 124 T1 + T2 add the two ribbon atoms and the two ribbon
    // molecules delivered as one unit (L7), which makes 29. 124 T3 swaps `TopBar` for
    // `RibbonToolbar`, so the count stays 29: one organism out, one in. 124 T5 folds `ToolRail`
    // into the ribbon and deletes it, so the derived count drops to 28. 131 T1 removes
    // `StartScreen` and adds `BoardEmptyState`, so the count stays 28. 041 T1 extracts the tool
    // library into its own window, adding `ToolLibraryWindow` (count 29). 039 T1 adds the `Select`
    // atom (native dark form control), so the derived count rises to 30.
    expect(inventory).toHaveLength(30);
    expect(
      inventory.some(component => component.name === 'WorkbenchShell')
    ).toBe(false);
  });
});

describe('buildBoard', () => {
  const atomA: ComponentEntry = {
    path: 'src/lib/components/atoms/A.svelte',
    name: 'A',
    layer: 'atom',
    test: 'src/lib/components/atoms/A.test.ts',
    consumers: ['src/lib/components/templates/T.svelte']
  };
  const atomB: ComponentEntry = {
    path: 'src/lib/components/atoms/B.svelte',
    name: 'B',
    layer: 'atom',
    test: null,
    consumers: []
  };
  const molecule: ComponentEntry = {
    path: 'src/lib/components/molecules/M.svelte',
    name: 'M',
    layer: 'molecule',
    test: 'src/lib/components/molecules/M.test.ts',
    consumers: []
  };
  const unclassified: ComponentEntry = {
    path: 'src/lib/components/legacy/Z.svelte',
    name: 'Z',
    layer: 'unclassified',
    test: null,
    consumers: []
  };
  const entries = [atomA, atomB, molecule, unclassified];

  const catalog = [
    { slug: 'a', path: atomA.path, layer: 'atom', renderable: true },
    { slug: 'm', path: molecule.path, layer: 'molecule', renderable: false }
  ] as unknown as CatalogEntry[];

  it('counts totals and the three coverage facts per layer', () => {
    const board = buildBoard(entries, catalog);
    const atom = board.layers.find(layer => layer.layer === 'atom');
    const moleculeLayer = board.layers.find(
      layer => layer.layer === 'molecule'
    );

    expect(atom).toMatchObject({
      total: 2,
      withSheet: 1,
      withTest: 1,
      inUse: 1
    });
    expect(moleculeLayer).toMatchObject({
      total: 1,
      withSheet: 1,
      withTest: 1,
      inUse: 0
    });
    expect(board.layers.map(layer => layer.layer)).toEqual([
      'atom',
      'molecule',
      'organism',
      'template',
      'unclassified'
    ]);
  });

  it('counts the renderable: false bucket separately', () => {
    const board = buildBoard(entries, catalog);
    const atom = board.layers.find(layer => layer.layer === 'atom');
    const moleculeLayer = board.layers.find(
      layer => layer.layer === 'molecule'
    );

    expect(atom).toMatchObject({ renderable: 1, notRenderable: 0 });
    expect(moleculeLayer).toMatchObject({ renderable: 0, notRenderable: 1 });
  });

  it('lists the unclassified components explicitly', () => {
    const board = buildBoard(entries, catalog);

    expect(board.unclassified.map(item => item.path)).toEqual([
      unclassified.path
    ]);
  });
});
