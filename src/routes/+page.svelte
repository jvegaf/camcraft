<script lang="ts">
import WorkbenchPage from './workbench/+page.svelte';

// `/` mounts the workbench screen (131 T1, S1 + S2). The start screen is gone: the application opens
// straight into the workbench, and a project arrives by opening a board folder or a saved `.cmc`
// through its own actions. Like `/workspace` (101 T2, L4), the route mounts the page instead of a
// duplicated copy of its handlers.
</script>

<WorkbenchPage />
