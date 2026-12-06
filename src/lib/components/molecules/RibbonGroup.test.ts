import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { describe, expect, it } from 'vitest';
import RibbonGroup from './RibbonGroup.svelte';

const commands = (html: string) =>
  createRawSnippet(() => ({ render: () => html }));

// Molecule contract (124 T2, S3): one labelled group of the ribbon band. It composes atoms only and
// owns nothing: the commands arrive as a snippet, so the group decides the layout and the caption and
// never which commands exist or what they do.
describe('RibbonGroup', () => {
  it('is a labelled group with a commands row and its caption', () => {
    render(RibbonGroup, {
      label: 'File',
      children: commands('<button type="button">New</button>')
    });

    const group = screen.getByRole('group', { name: 'File' });
    expect(group.getAttribute('aria-label')).toBe('File');
    expect(group.contains(screen.getByRole('button', { name: 'New' }))).toBe(
      true
    );
    // The caption is the visible counterpart of the accessible name, spelled once in the DOM.
    expect(screen.getByText('File').tagName).toBe('SPAN');
  });

  it('renders exactly the commands it is given, owning none of its own', () => {
    render(RibbonGroup, {
      label: 'Job',
      children: commands(
        '<span><button type="button">Generate plan</button><button type="button">Theme</button></span>'
      )
    });

    const group = screen.getByRole('group', { name: 'Job' });
    expect(group.querySelectorAll('button')).toHaveLength(2);
  });
});
