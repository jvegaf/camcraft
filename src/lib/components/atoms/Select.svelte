<script lang="ts">
import { css, cx } from 'styled-system/css';
import { input as inputRecipe } from 'styled-system/recipes';

// Atom: native select styled as a dark form control. It stays a real <select> (keyboard/focus and
// platform semantics intact) but suppresses the browser's light chrome: appearance is cleared and
// the background, border, text and chevron are drawn from theme tokens so it renders dark in both
// themes. Shape matches the tool-library input rows (30px / 9px padding / control radius / 12px).
export type SelectOption = { value: string; label: string; disabled?: boolean };

interface Props {
  value: string;
  options: readonly SelectOption[];
  onchange?: (value: string) => void;
  disabled?: boolean;
  id?: string;
  name?: string;
  /** Accessible name when no visible <label for> is present. */
  ariaLabel?: string;
  class?: string;
}

let {
  value,
  options,
  onchange,
  disabled = false,
  id,
  name,
  ariaLabel,
  class: className = ''
}: Props = $props();

const wrap = css({
  position: 'relative',
  display: 'block',
  minW: '0'
});

// Token-driven shape: mirrors the tool-library input row (h 30px, px 9px, 12px text) on top of the
// shared input recipe (font, control radius, border, bg, focus ring). `appearance: none` drops the
// platform arrow/background so the theme colours actually show.
const field = css({
  appearance: 'none',
  WebkitAppearance: 'none',
  w: '100%',
  h: '30px',
  pl: '9px',
  pr: '28px',
  py: '0',
  bg: 'panel',
  borderColor: 'border',
  color: 'textHi',
  fontSize: '12px',
  lineHeight: '30px',
  cursor: 'pointer',
  _disabled: { cursor: 'not-allowed' }
});

const chevron = css({
  position: 'absolute',
  right: '8px',
  top: '50%',
  transform: 'translateY(-50%)',
  pointerEvents: 'none',
  color: 'textDim',
  flexShrink: '0'
});
</script>

<span class={wrap}>
  <select
    class={cx(inputRecipe(), field, className)}
    {id}
    {name}
    {disabled}
    aria-label={ariaLabel}
    value={value}
    onchange={event => onchange?.(event.currentTarget.value)}
  >
    {#each options as option (option.value)}
      <option value={option.value} disabled={option.disabled}>{option.label}</option>
    {/each}
  </select>
  <svg
    class={chevron}
    width="12"
    height="12"
    viewBox="0 0 12 12"
    fill="none"
    aria-hidden="true"
    focusable="false"
  >
    <path
      d="M3 4.5 6 7.5 9 4.5"
      stroke="currentColor"
      stroke-width="1.4"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  </svg>
</span>
