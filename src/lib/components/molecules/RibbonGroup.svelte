<script lang="ts">
import { cx } from 'styled-system/css';
import { ribbonGroup as ribbonGroupRecipe } from 'styled-system/recipes';
import type { Snippet } from 'svelte';

// Molecule (124 T2, S3): one labelled group of the ribbon band. It composes atoms only and owns
// nothing: the commands arrive as a snippet, so the group decides the layout and the caption and
// never which commands exist or what they do.
interface Props {
  label: string;
  children: Snippet;
  class?: string;
}

let { label, children, class: className = '' }: Props = $props();

const styles = ribbonGroupRecipe();
</script>

<div class={cx(styles.root, className)} role="group" aria-label={label}>
  <div class={styles.row}>
    {@render children()}
  </div>
  <span class={styles.caption}>{label}</span>
</div>
