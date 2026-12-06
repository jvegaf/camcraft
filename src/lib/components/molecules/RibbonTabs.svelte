<script lang="ts">
import { css, cx } from 'styled-system/css';
import RibbonTab from '../atoms/RibbonTab.svelte';

// Molecule (124 T2, S3): the ribbon tab strip. It composes `RibbonTab`s, receives the active id and
// reports the press; it owns no selection state and makes no host calls.
export type RibbonTabItem = { id: string; label: string };

interface Props {
  tabs: RibbonTabItem[];
  active: string;
  onselect?: (id: string) => void;
  class?: string;
}

let { tabs, active, onselect, class: className = '' }: Props = $props();

const list = css({
  display: 'flex',
  alignItems: 'stretch',
  gap: '2px',
  h: '32px'
});
</script>

<div class={cx(list, className)} role="tablist" aria-label="Command tabs">
  {#each tabs as tab (tab.id)}
    <RibbonTab
      label={tab.label}
      selected={tab.id === active}
      onclick={() => onselect?.(tab.id)}
    />
  {/each}
</div>
