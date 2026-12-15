<script lang="ts">
import { cx } from 'styled-system/css';
import { icon as iconRecipe } from 'styled-system/recipes';

// Glyph atom (101 T1). `design/camcraft-workbench-v2/04-settings.html` draws a close cross
// (titlebar) that `$lib/components/atoms/icons.ts` does not have, and that file was a shared surface
// task 090 must not edit, so the few strokes it needs live in this atom. It started as a private
// file of the settings folder; 101 moved it to `atoms/` because it is a single visual primitive —
// the layer is the directory, so the board classifies it as an atom by where it lives (S3).
// The artboard's chevron and check marks are not drawn: they belong to the `select` and the
// checkbox rows, and neither control survived into the real settings contract (theme only), so
// drawing them would be decoration for options the app does not have.
//
// The drawing uses the `icon` recipe, so stroke width, caps and size come from the same token path
// as every atom glyph instead of a second copy of the artboard's SVG attributes.
type GlyphName = 'close' | 'refresh';

const GLYPHS: Record<GlyphName, string[]> = {
  close: ['M6 6l12 12', 'M18 6L6 18'],
  // O20, S15: the code editor's Refresh press. Two curved arrows chasing each other, drawn in the
  // same stroke language as `close` — this atom's own set, not the `icons.ts` fill set.
  refresh: [
    'M20 12a8 8 0 1 1-2.34-5.66',
    'M20 4v5h-5',
    'M4 12a8 8 0 1 0 2.34 5.66',
    'M4 20v-5h5'
  ]
};

interface Props {
  name?: GlyphName;
  size?: 'sm' | 'md' | 'lg';
  class?: string;
}

let { name = 'close', size = 'md', class: className = '' }: Props = $props();
</script>

<svg
  class={cx(iconRecipe({ size }), className)}
  viewBox="0 0 24 24"
  data-glyph={name}
  aria-hidden="true"
  stroke="currentColor"
  fill="none"
>
  {#each GLYPHS[name] as d}
    <path {d} />
  {/each}
</svg>
