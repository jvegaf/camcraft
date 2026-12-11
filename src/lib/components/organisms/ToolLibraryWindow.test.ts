// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { readFileSync } from 'node:fs';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { resolve } from 'node:path';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import process from 'node:process';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  closeToolLibrary,
  openToolLibrary
} from '../workbench/workbench.svelte';
import { ICONS } from '../atoms/icons';
import ToolLibraryWindow from './ToolLibraryWindow.svelte';

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

const tree = {
  schema: 'tool-tree@1',
  groups: [
    {
      kind: 'flat-end-mill',
      label: 'Flat end mill',
      count: 1,
      tools: [{ id: 'flat-1', number: 1, name: 'Flat 1.0 mm', meta: '1F' }]
    }
  ]
};

const windowSource = readFileSync(
  resolve(
    process.cwd(),
    'src/lib/components/organisms/ToolLibraryWindow.svelte'
  ),
  'utf8'
);

describe('ToolLibraryWindow S12 border-colour tokens', () => {
  it('declares border width/style and a token colour together (no shorthand+separate-borderColor split)', () => {
    // S12/L14: a side shorthand like `borderLeft: '1px solid'` resets that side's
    // colour to currentColor, and a sibling `borderColor` compiles to an equal-
    // specificity class whose winner depends on stylesheet order, so the divider
    // can inherit the text colour (#c3ccd8) instead of the hairline token.
    const files = [
      'src/lib/components/organisms/ToolLibraryPage.svelte',
      'src/lib/components/organisms/ToolLibraryWindow.svelte',
      'src/lib/components/organisms/ToolLibraryTree.svelte',
      'src/lib/components/organisms/ToolLibraryDetail.svelte',
      'src/lib/components/organisms/ToolLibraryPreview.svelte'
    ];
    for (const file of files) {
      const source = readFileSync(resolve(process.cwd(), file), 'utf8');
      // A border shorthand that sets width+style but carries no colour token
      // (e.g. '1px solid'). Resets ('0', 'none') are not a colour split.
      const shorthand =
        /\bborder(?:Top|Right|Bottom|Left)?:\s*'(?=[^']*(?:solid|dashed|dotted))([^']*)'/g;
      for (const match of source.matchAll(shorthand)) {
        const value = match[1].trim().split(/\s+/);
        expect(
          value.length,
          `${file}: "${match[0]}" carries no colour; set borderWidth/borderStyle/borderColor instead`
        ).toBeGreaterThan(2);
      }
    }
  });
});

describe('ToolLibraryWindow S11 artboard geometry', () => {
  it('keeps the body flush (no padding around the grid)', () => {
    expect(windowSource).toMatch(
      /const body = css\(\{[^}]*overflow:\s*'hidden'/s
    );
    expect(windowSource).not.toMatch(/const body = css\(\{[^}]*p:\s*'16px'/s);
  });

  it('uses artboard title bar padding 0 12px 0 16px', () => {
    expect(windowSource).toMatch(/titlebar\s*=\s*css\(\{[^}]*pl:\s*'16px'/s);
    expect(windowSource).toMatch(/titlebar\s*=\s*css\(\{[^}]*pr:\s*'12px'/s);
    expect(windowSource).not.toMatch(
      /titlebar\s*=\s*css\(\{[^}]*px:\s*'16px'/s
    );
  });

  it('caps the window at 1328x812 with viewport guards', () => {
    expect(windowSource).toContain("w: 'min(1328px, calc(100vw - 48px))'");
    expect(windowSource).toContain("h: 'min(812px, calc(100vh - 48px))'");
  });
});

describe('ToolLibraryWindow', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    closeToolLibrary();
    invokeMock.mockImplementation(async (command: string) => {
      if (command === 'tool_library_tree') return tree;
      if (command === 'tool_detail') return null;
      throw new Error(`no bridge for ${command}`);
    });
  });

  it('renders nothing when closed', () => {
    render(ToolLibraryWindow);
    expect(screen.queryByRole('dialog', { name: 'Tool library' })).toBeNull();
  });

  it('opens as its own window with the library panel and closes', async () => {
    const user = userEvent.setup();
    render(ToolLibraryWindow);

    openToolLibrary();

    await screen.findByRole('dialog', { name: 'Tool library' });
    expect(screen.getByRole('heading', { name: 'Tool library' })).toBeTruthy();
    // Hosts the existing library panel body (tools column) unchanged.
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    const closeButtons = screen.getAllByRole('button', { name: 'Close' });
    await user.click(closeButtons[closeButtons.length - 1]);
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Tool library' })).toBeNull()
    );
  });

  it('shows the S4 titlebar anatomy: count pill, search with ⌘F hint, and a close window button', async () => {
    render(ToolLibraryWindow);
    openToolLibrary();
    await screen.findByRole('dialog', { name: 'Tool library' });

    // Count pill reflects the loaded library size.
    expect(await screen.findByText('1 tools')).toBeTruthy();
    // Search field is present with the artboard's keyboard hint.
    expect(
      screen.getByRole('searchbox', { name: 'Search tools' })
    ).toBeTruthy();
    expect(screen.getByText('⌘F')).toBeTruthy();
    // Window chrome close button exists (icon button, distinct from footer Close).
    expect(
      screen.getAllByRole('button', { name: 'Close' }).length
    ).toBeGreaterThanOrEqual(1);
  });

  it('gets the count from the panel (single source of truth, no duplicate tree read) (041 S13 R2-001)', async () => {
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn(),
      duplicate: vi.fn()
    };
    render(ToolLibraryWindow, { props: { source } });
    openToolLibrary();
    await screen.findByRole('dialog', { name: 'Tool library' });

    // Count comes from the panel's loaded tree.
    expect(await screen.findByText('1 tools')).toBeTruthy();
    // The panel owns the source read; the window must not issue its own.
    expect(source.tree).toHaveBeenCalledTimes(1);
    expect(invokeMock).not.toHaveBeenCalledWith('tool_library_tree');
  });

  it('disables import/export/replace when the source provides no handlers (S6: nothing is faked)', async () => {
    const source = {
      tree: vi.fn().mockResolvedValue(tree),
      detail: vi.fn().mockResolvedValue(null),
      save: vi.fn(),
      create: vi.fn()
      // no duplicate/import/export/peek/pick/confirm handlers
    };
    render(ToolLibraryWindow, { props: { source } });
    openToolLibrary();
    await screen.findByRole('dialog', { name: 'Tool library' });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    // No backend command exists for these artboard affordances.
    expect(screen.queryByRole('button', { name: /Delete tool/i })).toBeNull();
    // Duplicate is disabled with no handler (and no selection).
    const dup = screen.getByRole('button', { name: /Duplicate/i });
    expect((dup as HTMLButtonElement).disabled).toBe(true);
    // Import/Export/Replace are disabled when no handlers are wired.
    const imp = screen.getByRole('button', { name: 'Import…' });
    const exp = screen.getByRole('button', { name: 'Export…' });
    const rep = screen.getByRole('button', { name: 'Replace…' });
    expect((imp as HTMLButtonElement).disabled).toBe(true);
    expect((exp as HTMLButtonElement).disabled).toBe(true);
    expect((rep as HTMLButtonElement).disabled).toBe(true);
    expect(screen.queryByText(/^Used by$/i)).toBeNull();
    // The "Source" / "Fusion archive" / "Project library" rail entries are artboard
    // sample data with no backing source-selection command.
    expect(
      screen.queryByRole('button', { name: /Project library/i })
    ).toBeNull();
    expect(
      screen.queryByRole('button', { name: /Fusion archive/i })
    ).toBeNull();
  });

  it('enables import/export/replace with the default real source wiring (S6)', async () => {
    // The default tauriSource wires import/export/replace/peek/pickers/confirm to real commands,
    // so the actions must be enabled (not faked-dead). Commands themselves are the mocked invoke.
    render(ToolLibraryWindow);
    openToolLibrary();
    await screen.findByRole('dialog', { name: 'Tool library' });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    const imp = screen.getByRole('button', { name: 'Import…' });
    const exp = screen.getByRole('button', { name: 'Export…' });
    const rep = screen.getByRole('button', { name: 'Replace…' });
    expect((imp as HTMLButtonElement).disabled).toBe(false);
    expect((exp as HTMLButtonElement).disabled).toBe(false);
    expect((rep as HTMLButtonElement).disabled).toBe(false);
    // Duplicate still disabled with no selection.
    const dup = screen.getByRole('button', { name: /Duplicate/i });
    expect((dup as HTMLButtonElement).disabled).toBe(true);
  });

  it('uses the tool-library artboard mark (not layers) in the title bar', async () => {
    render(ToolLibraryWindow);
    openToolLibrary();
    const dialog = await screen.findByRole('dialog', { name: 'Tool library' });
    const heading = within(dialog).getByRole('heading', {
      name: 'Tool library'
    });
    // The mark is the decorative icon immediately before the title.
    const mark = heading.previousElementSibling as HTMLElement | null;
    const path = mark?.querySelector('path');
    // Shared contract: the title bar renders the tool-library pictogram from the icon set,
    // not a hardcoded path, so the next icon swap cannot break this test.
    expect(path?.getAttribute('d')).toBe(ICONS['tool-library'].shapes[0].d);
  });
});
