import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  closeToolLibrary,
  openToolLibrary
} from '../workbench/workbench.svelte';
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

  it('omits S4 affordances that have no backing command (S6: nothing is faked)', async () => {
    render(ToolLibraryWindow);
    openToolLibrary();
    await screen.findByRole('dialog', { name: 'Tool library' });
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });

    // No backend command exists for these artboard affordances.
    expect(screen.queryByRole('button', { name: /Delete tool/i })).toBeNull();
    expect(screen.queryByRole('button', { name: /Duplicate/i })).toBeNull();
    expect(
      screen.queryByRole('button', { name: /Import library/i })
    ).toBeNull();
    expect(
      screen.queryByRole('button', { name: /Export library/i })
    ).toBeNull();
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
    expect(path?.getAttribute('d')).toBe(
      'M14.7 6.3a4 4 0 0 0-5.66 5.66L3 18l3 3 6.04-6.04a4 4 0 0 0 5.66-5.66l-3 3-2.7-2.7z'
    );
  });
});
