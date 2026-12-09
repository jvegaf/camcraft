<script lang="ts">
// DS-only preview wrapper (041 T5, S10). Renders the real ToolLibraryWindow with realistic
// mock data injected through the panel's source seam. This file lives under src/lib/ds/ so the
// fixtures never leak into product code. It restores the previous workbench store state on
// unmount so visiting the sheet leaves nothing behind.
import { onDestroy, onMount } from 'svelte';
import ToolLibraryWindow from '$lib/components/organisms/ToolLibraryWindow.svelte';
import { workbenchState } from '$lib/components/workbench/workbench.svelte';
import { makeToolLibraryFixtureSource } from '$lib/ds/fixtures/toolLibrary';

const source = makeToolLibraryFixtureSource();
const prevOpen = workbenchState.toolLibraryOpen;
const prevTheme =
  typeof document === 'undefined'
    ? ''
    : (document.documentElement.dataset.theme ?? '');

onMount(() => {
  workbenchState.toolLibraryOpen = true;
});

onDestroy(() => {
  workbenchState.toolLibraryOpen = prevOpen;
  if (typeof document === 'undefined') return;
  if (prevTheme) document.documentElement.dataset.theme = prevTheme;
  else delete document.documentElement.dataset.theme;
});
</script>

<ToolLibraryWindow {source} />
