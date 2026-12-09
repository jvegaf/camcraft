// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { readFileSync } from 'node:fs';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { resolve } from 'node:path';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import process from 'node:process';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import ToolLibraryDetail from './ToolLibraryDetail.svelte';

// Organism contract (107 T6, S10 + S14): the `Detail` column of
// `design/camcraft-workbench-v2/05-settings-tool-library.html`, fed by the `tool_detail` command's
// payload (`src-tauri/src/lib.rs:886-923`). The payload below is that command's JSON, key for key:
// `schema`, `id`, `name`, `kind`, `kindLabel`, then the geometry (`number`, `diameterMm`, `flutes`,
// `cutLengthMm`, `shankMm`, `overallLengthMm`, `includedAngleDeg`, `flatDiameterMm`), the feeds
// (`spindleRpm`, `cutFeedMmPerMin`, `plungeFeedMmPerMin`, `stepoverMm`) and `stepoverPercent`, which
// the model does not hold and T1 publishes as `null`.
//
// What is editable is read off the artboard's own markup: its `<input>` rows are `Name`, `Number` and
// `Flutes`; every other row is a `.ro` text row. That selection is not a UI preference — the write
// command's payload (107 T2, `ToolSaveRequest`) accepts exactly `name`, `number` and `flutes` and
// denies unknown fields, so a wider form would offer edits the backend rejects. The component is
// prop-driven and reports edits through `onedit`; it never calls a command and writes nothing.
const detail = {
  schema: 'tool-detail@1',
  id: 'flat-22',
  name: 'End mill 1.0 mm',
  kind: 'flat-end-mill',
  kindLabel: 'Flat end mill',
  number: 22,
  diameterMm: 1.0,
  flutes: 1,
  cutLengthMm: 8.0,
  shankMm: 3.175,
  overallLengthMm: 38.0,
  includedAngleDeg: null,
  flatDiameterMm: null,
  tipRadiusMm: null,
  spindleRpm: 18000,
  cutFeedMmPerMin: 800,
  plungeFeedMmPerMin: 200,
  stepoverMm: 0.4,
  stepoverPercent: null
};

/** S10's labels, in the order the artboard lists them, split by section. */
const IDENTIFICATION_LABELS = ['Name', 'Tool number'] as const;
const GEOMETRY_LABELS = [
  'Type',
  'Diameter',
  'Flutes',
  'Cut length',
  'Shank',
  'Overall length'
] as const;
const FEEDS_LABELS = [
  'Spindle',
  'Cut feed',
  'Feed plunge',
  'Stepover'
] as const;

/** The fields the artboard renders as `.ro` text rather than as an `<input>`. */
const READ_ONLY_FIELDS = [
  'type',
  'spindle',
  'cut-feed',
  'feed-plunge',
  'stepover'
] as const;

const fieldOf = (container: HTMLElement, field: string): HTMLElement => {
  const element = container.querySelector(`[data-field="${field}"]`);
  if (!(element instanceof HTMLElement)) {
    throw new Error(`no field rendered for ${field}`);
  }
  return element;
};

const detailSource = readFileSync(
  resolve(
    process.cwd(),
    'src/lib/components/organisms/ToolLibraryDetail.svelte'
  ),
  'utf8'
);

describe('ToolLibraryDetail S11 artboard geometry', () => {
  it('uses 9px horizontal padding for inputs and read-only fields', () => {
    expect(detailSource).toMatch(/inputBox\s*=\s*css\(\{[^}]*px:\s*'9px'/s);
    expect(detailSource).toMatch(/readonlyBox\s*=\s*css\(\{[^}]*px:\s*'9px'/s);
  });
});

describe('ToolLibraryDetail', () => {
  it('renders the tool title, its number badge and the S4 section headings', () => {
    render(ToolLibraryDetail, { detail });

    // S10's title is the tool's name, and the badge carries the program number in `T` notation.
    expect(
      screen.getByRole('heading', { level: 4, name: 'End mill 1.0 mm' })
    ).toBeTruthy();
    expect(screen.getByText('T22')).toBeTruthy();

    // Real headings, not styled spans: the sections can be navigated by heading.
    expect(
      screen.getByRole('heading', { level: 5, name: 'Identification' })
    ).toBeTruthy();
    expect(
      screen.getByRole('heading', { level: 5, name: 'Geometry' })
    ).toBeTruthy();
    expect(
      screen.getByRole('heading', { level: 5, name: 'Cutting data' })
    ).toBeTruthy();
  });

  it('renders every S4 field label in Identification, Geometry and Cutting data sections', () => {
    render(ToolLibraryDetail, { detail });

    expect(
      screen.getByRole('heading', { level: 5, name: 'Identification' })
    ).toBeTruthy();
    expect(
      screen.getByRole('heading', { level: 5, name: 'Geometry' })
    ).toBeTruthy();
    expect(
      screen.getByRole('heading', { level: 5, name: 'Cutting data' })
    ).toBeTruthy();
    for (const label of [
      ...IDENTIFICATION_LABELS,
      ...GEOMETRY_LABELS,
      ...FEEDS_LABELS
    ]) {
      expect(screen.getByText(label)).toBeTruthy();
    }
  });

  it('renders Name/Number/Flutes and the Geometry fields as inputs, and Cutting data as read-only', () => {
    const { container } = render(ToolLibraryDetail, { detail });

    const name = screen.getByRole('textbox', { name: 'Name' });
    expect((name as HTMLInputElement).value).toBe('End mill 1.0 mm');
    expect(
      (
        screen.getByRole('spinbutton', {
          name: 'Tool number'
        }) as HTMLInputElement
      ).value
    ).toBe('22');
    expect(
      (screen.getByRole('spinbutton', { name: 'Flutes' }) as HTMLInputElement)
        .value
    ).toBe('1');

    // Geometry values shown with their units (S12). Inputs, not read-only text.
    expect(
      (screen.getByRole('spinbutton', { name: 'Diameter' }) as HTMLInputElement)
        .value
    ).toBe('1');
    expect(within(fieldOf(container, 'diameter')).getByText('mm')).toBeTruthy();
    expect(
      (
        screen.getByRole('spinbutton', {
          name: 'Cut length'
        }) as HTMLInputElement
      ).value
    ).toBe('8');
    expect(
      (screen.getByRole('spinbutton', { name: 'Shank' }) as HTMLInputElement)
        .value
    ).toBe('3.175');
    expect(
      (
        screen.getByRole('spinbutton', {
          name: 'Overall length'
        }) as HTMLInputElement
      ).value
    ).toBe('38');

    // Always-present geometry inputs (fillable even when value is absent).
    expect(
      screen.getByRole('spinbutton', { name: 'Included angle' })
    ).toBeTruthy();
    expect(
      screen.getByRole('spinbutton', { name: 'Flat diameter' })
    ).toBeTruthy();
    expect(screen.getByRole('spinbutton', { name: 'Tip radius' })).toBeTruthy();

    // Cutting data stays read-only text.
    for (const field of READ_ONLY_FIELDS) {
      expect(fieldOf(container, field).querySelector('input')).toBeNull();
      expect(fieldOf(container, field).querySelector('select')).toBeNull();
    }
    expect(
      within(fieldOf(container, 'spindle')).getByText('18000')
    ).toBeTruthy();
    expect(within(fieldOf(container, 'spindle')).getByText('rpm')).toBeTruthy();
    expect(
      within(fieldOf(container, 'cut-feed')).getByText('800')
    ).toBeTruthy();
    expect(
      within(fieldOf(container, 'cut-feed')).getByText('mm/min')
    ).toBeTruthy();
    expect(
      within(fieldOf(container, 'feed-plunge')).getByText('200')
    ).toBeTruthy();
    expect(
      within(fieldOf(container, 'stepover')).getByText('0.4')
    ).toBeTruthy();
    expect(within(fieldOf(container, 'stepover')).getByText('mm')).toBeTruthy();
    // S10's `Type` shows the kind's own word; the shape word is absent from the payload.
    expect(
      within(fieldOf(container, 'type')).getByText('Flat end mill')
    ).toBeTruthy();
  });

  it('reports edits of editable fields through onedit (one key per call) and writes nothing itself', async () => {
    const onedit = vi.fn();
    render(ToolLibraryDetail, { detail, onedit });

    // Rendering is not an edit: opening a tool never reports a change.
    expect(onedit).not.toHaveBeenCalled();

    const name = screen.getByRole('textbox', { name: 'Name' });
    await userEvent.clear(name);
    await userEvent.type(name, 'End mill 1.0 mm - 3.175 mm');
    expect(onedit).toHaveBeenLastCalledWith({
      name: 'End mill 1.0 mm - 3.175 mm'
    });

    const number = screen.getByRole('spinbutton', { name: 'Tool number' });
    await userEvent.clear(number);
    // A cleared box is an absence, which the save payload expresses as `null`, not as `0`.
    expect(onedit).toHaveBeenLastCalledWith({ number: null });
    await userEvent.type(number, '23');
    expect(onedit).toHaveBeenLastCalledWith({ number: 23 });

    const flutes = screen.getByRole('spinbutton', { name: 'Flutes' });
    await userEvent.clear(flutes);
    await userEvent.type(flutes, '2');
    expect(onedit).toHaveBeenLastCalledWith({ flutes: 2 });

    // Geometry (S12): typing reports that key only; clearing reports explicit null.
    const diameter = screen.getByRole('spinbutton', { name: 'Diameter' });
    await userEvent.clear(diameter);
    await userEvent.type(diameter, '2.5');
    expect(onedit).toHaveBeenLastCalledWith({ diameterMm: 2.5 });

    const cutLength = screen.getByRole('spinbutton', { name: 'Cut length' });
    await userEvent.clear(cutLength);
    expect(onedit).toHaveBeenLastCalledWith({ cutLengthMm: null });

    // The callback is the whole write path: no command, one key per patch.
    for (const call of onedit.mock.calls) {
      expect(Object.keys(call[0])).toHaveLength(1);
      expect([
        'name',
        'number',
        'flutes',
        'kind',
        'diameterMm',
        'cutLengthMm',
        'shankMm',
        'overallLengthMm',
        'includedAngleDeg',
        'flatDiameterMm',
        'tipRadiusMm'
      ]).toContain(Object.keys(call[0])[0]);
    }
  });

  it('renders absent values as the app dash instead of a zero or an empty cell', () => {
    const { container } = render(ToolLibraryDetail, {
      detail: { ...detail, stepoverMm: null }
    });

    // Absent stepover renders as dash with its real unit — never a fabricated number.
    const stepover = fieldOf(container, 'stepover');
    expect(within(stepover).getByText('—')).toBeTruthy();
    expect(within(stepover).queryByText('0.4')).toBeNull();
    expect(within(stepover).getByText('mm')).toBeTruthy();

    // The shape word of the type is absent too: the kind's word is shown, the shape is the dash.
    const type = fieldOf(container, 'type');
    expect(within(type).getByText('—')).toBeTruthy();
    expect(within(type).queryByText('flat')).toBeNull();
  });

  it('renders a tool held without a number with the dash badge, never Tnull or an empty badge', () => {
    const { container } = render(ToolLibraryDetail, {
      detail: { ...detail, number: null }
    });

    const badge = container.querySelector('[data-tool-number]');
    expect(badge?.textContent?.trim()).toBe('—');
    expect(screen.queryByText(/Tnull/)).toBeNull();
  });

  it('renders a type select with every kind and the current one selected, reporting the slug on change', async () => {
    const kindOptions = [
      { schema: 'tool-kind@1', slug: 'flat-end-mill', label: 'Flat end mill' },
      { schema: 'tool-kind@1', slug: 'ball-nose', label: 'Ball nose' },
      { schema: 'tool-kind@1', slug: 'corner-radius', label: 'Corner radius' },
      { schema: 'tool-kind@1', slug: 'v-bit', label: 'V-bit' },
      { schema: 'tool-kind@1', slug: 'engraving', label: 'Engraving' },
      { schema: 'tool-kind@1', slug: 'drill', label: 'Drill' },
      { schema: 'tool-kind@1', slug: 'isolation-mill', label: 'Isolation mill' }
    ];
    const onedit = vi.fn();
    const { container } = render(ToolLibraryDetail, {
      detail,
      kindOptions,
      onedit
    });

    const select = screen.getByRole('combobox', { name: 'Type' });
    const options = Array.from(select.querySelectorAll('option'));
    expect(options.map(o => (o as HTMLOptionElement).value)).toEqual(
      kindOptions.map(k => k.slug)
    );
    expect(options.map(o => o.textContent?.trim())).toEqual(
      kindOptions.map(k => k.label)
    );
    expect((select as HTMLSelectElement).value).toBe('flat-end-mill');

    const typeField = fieldOf(container, 'type');
    expect(within(typeField).queryByText('—')).toBeNull();

    await userEvent.selectOptions(select, 'v-bit');
    expect(onedit).toHaveBeenLastCalledWith({ kind: 'v-bit' });
  });

  it('keeps the type row read-only when no kind options are supplied', () => {
    const { container } = render(ToolLibraryDetail, { detail });
    const typeField = fieldOf(container, 'type');
    expect(typeField.querySelector('select')).toBeNull();
    expect(within(typeField).getByText('Flat end mill')).toBeTruthy();
    expect(within(typeField).getByText('—')).toBeTruthy();
  });

  it('shows geometry fields as editable inputs with values and units (S12), including angle/flat/tip when present', () => {
    const { container } = render(ToolLibraryDetail, {
      detail: {
        ...detail,
        kind: 'v-bit',
        kindLabel: 'V-bit',
        includedAngleDeg: 30,
        flatDiameterMm: 0.1,
        tipRadiusMm: null
      }
    });
    const angle = screen.getByRole('spinbutton', {
      name: 'Included angle'
    }) as HTMLInputElement;
    expect(angle.value).toBe('30');
    expect(
      within(fieldOf(container, 'included-angle')).getByText('°')
    ).toBeTruthy();

    const flat = screen.getByRole('spinbutton', {
      name: 'Flat diameter'
    }) as HTMLInputElement;
    expect(flat.value).toBe('0.1');
    expect(
      within(fieldOf(container, 'flat-diameter')).getByText('mm')
    ).toBeTruthy();

    // tip radius is editable even when absent (shows empty, not 0).
    const tip = screen.getByRole('spinbutton', {
      name: 'Tip radius'
    }) as HTMLInputElement;
    expect(tip.value).toBe('');
  });

  it('keeps angle/flat-diameter fillable when absent (e.g. switching to v-bit/drill) and clearing sends explicit null', async () => {
    const onedit = vi.fn();
    const { container } = render(ToolLibraryDetail, {
      detail: {
        ...detail,
        includedAngleDeg: null,
        flatDiameterMm: null,
        tipRadiusMm: null
      },
      onedit
    });
    // Fields are present and editable even when the stored value is null.
    const angle = screen.getByRole('spinbutton', { name: 'Included angle' });
    expect((angle as HTMLInputElement).value).toBe('');
    await userEvent.type(angle, '90');
    expect(onedit).toHaveBeenLastCalledWith({ includedAngleDeg: 90 });

    const flat = screen.getByRole('spinbutton', { name: 'Flat diameter' });
    expect((flat as HTMLInputElement).value).toBe('');
    await userEvent.type(flat, '0.2');
    expect(onedit).toHaveBeenLastCalledWith({ flatDiameterMm: 0.2 });

    // Clearing an existing value sends explicit null (never 0 / never omitted).
    onedit.mockClear();
    render(ToolLibraryDetail, {
      detail: {
        ...detail,
        diameterMm: 3.175,
        includedAngleDeg: 118,
        flatDiameterMm: null,
        tipRadiusMm: null
      },
      onedit
    });
    const diam2 = screen
      .getAllByRole('spinbutton', { name: 'Diameter' })
      .at(-1) as HTMLElement;
    await userEvent.clear(diam2);
    expect(onedit).toHaveBeenLastCalledWith({ diameterMm: null });
  });
});
