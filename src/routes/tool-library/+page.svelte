<script lang="ts">
import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import { openToolLibrary } from '$lib/components/workbench/workbench.svelte';

onMount(() => {
  openToolLibrary();
  void goto('/', { replaceState: true });
});
</script>
