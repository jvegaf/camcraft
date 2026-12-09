import { render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import {
  closeToolLibrary,
  workbenchState
} from '$lib/components/workbench/workbench.svelte';
import ToolLibraryWindowPreview from './ToolLibraryWindowPreview.svelte';

// DS-only preview wrapper (041 T5, S10): opens the real ToolLibraryWindow with realistic fixture
// data and restores workbench store state on unmount so visiting the sheet leaves nothing behind.
describe('ToolLibraryWindowPreview', () => {
  afterEach(() => {
    closeToolLibrary();
  });

  it('renders the real window with realistic fixture data (loaded PCB library)', async () => {
    render(ToolLibraryWindowPreview);

    await screen.findByRole('dialog', { name: 'Tool library' });
    expect(screen.getByRole('heading', { name: 'Tool library' })).toBeTruthy();
    // realistic S10 content visible: groups and named tools.
    await screen.findByRole('heading', { level: 5, name: /^End mills\b/ });
    expect(screen.getByRole('button', { name: /T22\b/ })).toBeTruthy();
    expect(screen.getByRole('button', { name: /T4\b/ })).toBeTruthy();
  });

  it('restores the previous store state on unmount', async () => {
    workbenchState.toolLibraryOpen = false;
    const view = render(ToolLibraryWindowPreview);
    await screen.findByRole('dialog', { name: 'Tool library' });
    expect(workbenchState.toolLibraryOpen).toBe(true);

    view.unmount();
    expect(workbenchState.toolLibraryOpen).toBe(false);
  });

  it('restores an already-open state on unmount', async () => {
    workbenchState.toolLibraryOpen = true;
    const view = render(ToolLibraryWindowPreview);
    await screen.findByRole('dialog', { name: 'Tool library' });
    view.unmount();
    expect(workbenchState.toolLibraryOpen).toBe(true);
  });

  it('restores theme-relevant document state on unmount', async () => {
    document.documentElement.dataset.theme = 'light';
    const view = render(ToolLibraryWindowPreview);
    await screen.findByRole('dialog', { name: 'Tool library' });
    view.unmount();
    expect(document.documentElement.dataset.theme).toBe('light');
    delete document.documentElement.dataset.theme;
  });
});
