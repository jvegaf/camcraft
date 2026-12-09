// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { readFileSync } from 'node:fs';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { resolve } from 'node:path';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import process from 'node:process';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { createRawSnippet } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import ToolLibraryPage from './ToolLibraryPage.svelte';

// Organism contract (107 T4, S8): the three-column page shell of
// `design/camcraft-workbench-v2/05-settings-tool-library.html` — the `Tool library` container with
// one column per pane, each with its own real heading and its own body. The bodies are empty
// placeholders here (T5/T6/T7 fill them through the named snippet props), so the tests assert the
// structure by role and accessible name instead of the CSS text: the grid may not be read in jsdom,
// and the meaningful fact is that every heading sits inside the column that also holds that
// column's body.
//
// The two header affordances are props, not decorations: `+ New` runs the create callback the caller
// composes, and the `Valid` badge is only claimed when the caller says the selected tool is valid.
// Both are asserted here because a header that advertises an inert action or a validity nobody
// checked is a promise this shell cannot keep.
const COLUMNS = ['Tools', 'Detail', 'Preview'] as const;

/** The column whose accessible name is `name` (each column is a labelled `<section>`). */
const columnOf = (name: string): HTMLElement =>
  screen.getByRole('region', { name });

/** The body of a column, identified by its own marker rather than by its position. */
const bodyOf = (name: string): HTMLElement | null =>
  columnOf(name).querySelector(`[data-column-body="${name.toLowerCase()}"]`);

/** A one-off snippet prop, the way a later task injects its column content. */
const snippet = (html: string) =>
  createRawSnippet(() => ({ render: () => html }));

const pageSource = readFileSync(
  resolve(process.cwd(), 'src/lib/components/organisms/ToolLibraryPage.svelte'),
  'utf8'
);

describe('ToolLibraryPage S11 artboard geometry', () => {
  it('keeps the 4-track grid flush (no padded card wrapper) and the artboard track sizes', () => {
    expect(pageSource).toContain(
      "gridTemplateColumns: '196px 292px minmax(0, 1fr) 264px'"
    );
    // No inner card wrapper: the grid sits flush inside the window.
    expect(pageSource).not.toMatch(
      /library4\s*=\s*css\(\{[^}]*borderRadius:\s*'panel'/s
    );
    expect(pageSource).not.toMatch(
      /library4\s*=\s*css\(\{[^}]*border:\s*'1px solid'/s
    );
    expect(pageSource).not.toMatch(/library4\s*=\s*css\(\{[^}]*bg:\s*'app'/s);
    expect(pageSource).not.toMatch(
      /library3\s*=\s*css\(\{[^}]*borderRadius:\s*'panel'/s
    );
  });

  it('gives the rail the darker canvas wash and 12px/8px padding', () => {
    expect(pageSource).toMatch(/railBody\s*=\s*css\(\{[^}]*px:\s*'8px'/s);
    expect(pageSource).toMatch(/railBody\s*=\s*css\(\{[^}]*py:\s*'12px'/s);
    expect(pageSource).toMatch(
      /railBody\s*=\s*css\(\{[^}]*bg:\s*'canvas\/72'/s
    );
  });

  it('gives column headers 10px/12px padding, 42px min height, and panel/45 wash', () => {
    expect(pageSource).toMatch(/columnHead\s*=\s*css\(\{[^}]*px:\s*'12px'/s);
    expect(pageSource).toMatch(/columnHead\s*=\s*css\(\{[^}]*py:\s*'10px'/s);
    expect(pageSource).toMatch(/columnHead\s*=\s*css\(\{[^}]*minH:\s*'42px'/s);
    expect(pageSource).toMatch(
      /columnHead\s*=\s*css\(\{[^}]*bg:\s*'panel\/45'/s
    );
  });

  it('gives the preview body 14px padding', () => {
    expect(pageSource).toMatch(/previewBody\s*=\s*css\(\{[^}]*p:\s*'14px'/s);
  });
});

describe('ToolLibraryPage', () => {
  it('renders the Tool library region with three headed columns and their empty bodies', () => {
    render(ToolLibraryPage);

    expect(screen.getByRole('region', { name: 'Tool library' })).toBeTruthy();
    expect(screen.getAllByRole('region')).toHaveLength(4);

    for (const name of COLUMNS) {
      const column = columnOf(name);
      // The column header is a real heading, and it belongs to the column it names.
      expect(
        within(column).getByRole('heading', { level: 4, name })
      ).toBeTruthy();
      // The column also holds its body; the body is the placeholder the later tasks fill.
      const body = bodyOf(name);
      expect(body).not.toBeNull();
    }

    // Detail and Preview start empty (no snippet content).
    expect(bodyOf('Detail')?.textContent?.trim()).toBe('');
    expect(bodyOf('Preview')?.textContent?.trim()).toBe('');
    // Tools hosts the library actions row; with no selection Duplicate is disabled.
    const dup = within(columnOf('Tools')).getByRole('button', {
      name: 'Duplicate'
    });
    expect((dup as HTMLButtonElement).disabled).toBe(true);
  });

  it('renders the + New button in the Tools column and the Valid badge in the Detail column', () => {
    render(ToolLibraryPage, { valid: true });

    expect(
      within(columnOf('Tools')).getByRole('button', { name: '+ New' })
    ).toBeTruthy();
    expect(within(columnOf('Detail')).getByText('Valid')).toBeTruthy();

    // No column borrows another column's header control.
    expect(within(columnOf('Detail')).queryByRole('button')).toBeNull();
    expect(within(columnOf('Preview')).queryByRole('button')).toBeNull();
    expect(within(columnOf('Tools')).queryByText('Valid')).toBeNull();
  });

  it('claims Valid only when the caller says the selected tool is valid', () => {
    // Nothing is selected: the header must not assert a validity it was not told about.
    render(ToolLibraryPage);

    expect(within(columnOf('Detail')).queryByText('Valid')).toBeNull();
    expect(screen.queryByText('Valid')).toBeNull();
    // The column header itself is still there; only the claim is absent.
    expect(
      within(columnOf('Detail')).getByRole('heading', {
        level: 4,
        name: 'Detail'
      })
    ).toBeTruthy();
  });

  it('runs the create action the + New button is wired to', async () => {
    const user = userEvent.setup();
    const create = vi.fn();
    render(ToolLibraryPage, { oncreate: create });

    await user.click(
      within(columnOf('Tools')).getByRole('button', { name: '+ New' })
    );

    expect(create).toHaveBeenCalledTimes(1);
    // The action stays in the Tools header; no other column grew a button.
    expect(within(columnOf('Detail')).queryByRole('button')).toBeNull();
  });

  it('disables Duplicate without a selection and runs it with a selection', async () => {
    const user = userEvent.setup();
    const onduplicate = vi.fn();
    const { rerender } = render(ToolLibraryPage, {
      onduplicate,
      hasSelection: false
    });

    const dup = within(columnOf('Tools')).getByRole('button', {
      name: 'Duplicate'
    });
    expect((dup as HTMLButtonElement).disabled).toBe(true);
    await user.click(dup);
    expect(onduplicate).not.toHaveBeenCalled();

    await rerender({ onduplicate, hasSelection: true });
    const dupOn = within(columnOf('Tools')).getByRole('button', {
      name: 'Duplicate'
    });
    expect((dupOn as HTMLButtonElement).disabled).toBe(false);
    await user.click(dupOn);
    expect(onduplicate).toHaveBeenCalledTimes(1);
  });

  it('disables Duplicate when a tool is selected but no handler is wired', async () => {
    render(ToolLibraryPage, { hasSelection: true });

    const dup = within(columnOf('Tools')).getByRole('button', {
      name: 'Duplicate'
    });
    expect((dup as HTMLButtonElement).disabled).toBe(true);
  });

  it('renders Import/Export/Replace actions with disabled rules and invokes handlers', async () => {
    const user = userEvent.setup();
    const onimport = vi.fn();
    const onexport = vi.fn();
    const onreplace = vi.fn();
    const { rerender } = render(ToolLibraryPage, {
      hasSelection: false
    });

    const imp = within(columnOf('Tools')).getByRole('button', {
      name: 'Import…'
    });
    const exp = within(columnOf('Tools')).getByRole('button', {
      name: 'Export…'
    });
    const rep = within(columnOf('Tools')).getByRole('button', {
      name: 'Replace…'
    });
    // No handlers wired => disabled.
    expect((imp as HTMLButtonElement).disabled).toBe(true);
    expect((exp as HTMLButtonElement).disabled).toBe(true);
    expect((rep as HTMLButtonElement).disabled).toBe(true);

    await rerender({ hasSelection: false, onimport, onexport, onreplace });
    const impOn = within(columnOf('Tools')).getByRole('button', {
      name: 'Import…'
    });
    const expOn = within(columnOf('Tools')).getByRole('button', {
      name: 'Export…'
    });
    const repOn = within(columnOf('Tools')).getByRole('button', {
      name: 'Replace…'
    });
    expect((impOn as HTMLButtonElement).disabled).toBe(false);
    expect((expOn as HTMLButtonElement).disabled).toBe(false);
    expect((repOn as HTMLButtonElement).disabled).toBe(false);
    // Import/Export/Replace work without selection.
    await user.click(impOn);
    await user.click(expOn);
    await user.click(repOn);
    expect(onimport).toHaveBeenCalledTimes(1);
    expect(onexport).toHaveBeenCalledTimes(1);
    expect(onreplace).toHaveBeenCalledTimes(1);
  });

  it('injects one snippet per column body without reshaping the layout', () => {
    render(ToolLibraryPage, {
      tools: snippet('<p>Tool rows</p>'),
      detail: snippet('<p>Detail fields</p>'),
      preview: snippet('<p>Preview drawing</p>')
    });

    // Each snippet lands in its own column body, exactly once, and the headers stay in place.
    for (const [name, text] of [
      ['Tools', 'Tool rows'],
      ['Detail', 'Detail fields'],
      ['Preview', 'Preview drawing']
    ] as const) {
      expect(within(bodyOf(name) as HTMLElement).getByText(text)).toBeTruthy();
      expect(screen.getAllByText(text)).toHaveLength(1);
      expect(
        within(columnOf(name)).getByRole('heading', { level: 4, name })
      ).toBeTruthy();
    }
  });
});
