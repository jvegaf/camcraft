import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import Select from './Select.svelte';

const options = [
  { value: 'flat-end-mill', label: 'Flat end mill' },
  { value: 'v-bit', label: 'V-bit' },
  { value: 'drill', label: 'Drill' }
];

// Atom contract: a native <select> styled as a dark control (no light platform chrome), matching
// the tool-library input row shape. It exposes the current value, options, a change callback, and
// label/id/name pass-through so it sits in a labelled form row like the existing inputs.
describe('Select', () => {
  it('renders a labelled native select with the current value and all options', () => {
    render(Select, {
      id: 'tool-type',
      ariaLabel: 'Type',
      value: 'flat-end-mill',
      options
    });

    const select = screen.getByRole('combobox', { name: 'Type' });
    expect(select.tagName).toBe('SELECT');
    expect((select as HTMLSelectElement).value).toBe('flat-end-mill');
    expect(select.getAttribute('id')).toBe('tool-type');
    const rendered = Array.from(select.querySelectorAll('option'));
    expect(rendered.map(o => (o as HTMLOptionElement).value)).toEqual([
      'flat-end-mill',
      'v-bit',
      'drill'
    ]);
    expect(rendered.map(o => o.textContent?.trim())).toEqual([
      'Flat end mill',
      'V-bit',
      'Drill'
    ]);
  });

  it('calls onchange with the new value when another option is chosen', async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    render(Select, {
      ariaLabel: 'Type',
      value: 'flat-end-mill',
      options,
      onchange
    });

    await user.selectOptions(
      screen.getByRole('combobox', { name: 'Type' }),
      'v-bit'
    );

    expect(onchange).toHaveBeenCalledTimes(1);
    expect(onchange).toHaveBeenCalledWith('v-bit');
  });

  it('does not call onchange when disabled', async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    render(Select, {
      ariaLabel: 'Type',
      value: 'flat-end-mill',
      options,
      onchange,
      disabled: true
    });

    const select = screen.getByRole('combobox', { name: 'Type' });
    expect((select as HTMLSelectElement).disabled).toBe(true);
    await user.selectOptions(select, 'v-bit').catch(() => {});
    expect(onchange).not.toHaveBeenCalled();
  });

  it('is reachable by keyboard focus as a native form control', () => {
    render(Select, { ariaLabel: 'Type', value: 'flat-end-mill', options });
    const select = screen.getByRole('combobox', { name: 'Type' });
    (select as HTMLElement).focus();
    expect(document.activeElement).toBe(select);
  });
});
