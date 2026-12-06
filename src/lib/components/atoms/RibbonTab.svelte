<script lang="ts">
import { cx } from 'styled-system/css';
import { ribbonTab as ribbonTabRecipe } from 'styled-system/recipes';

// Atom (124 T1, S3): one tab of the ribbon strip. It draws the tab and reports the press; it never
// decides which tab is selected — `RibbonTabs` receives `active` and reports `onselect`. The active
// indicator is CSS (the 2px bottom border of the `selected` variant), not a second prop.
interface Props {
  label: string;
  selected?: boolean;
  onclick?: () => void;
  class?: string;
}

let {
  label,
  selected = false,
  onclick,
  class: className = ''
}: Props = $props();
</script>

<button
  type="button"
  role="tab"
  class={cx(ribbonTabRecipe({ selected }), className)}
  aria-selected={selected}
  {onclick}
>
  {label}
</button>
