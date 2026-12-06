<script lang="ts">
import { cx } from 'styled-system/css';
import { visuallyHidden } from 'styled-system/patterns';
import { ribbonCommand as ribbonCommandRecipe } from 'styled-system/recipes';
import Icon from './Icon.svelte';
import type { IconName } from './icons';

// Atom (124 T1, S3 + S5): one command of the ribbon band — glyph, label and, when the command
// cannot run, the reason it cannot. No store, no Tauri, no app state: the caller owns the action.
//
// The accessible name is always `aria-label`, never the visible label. The collapsed strip renders
// the `mini` size, which drops the label span, and a disabled command carries its reason twice: as
// visually hidden text and as the native `title`. The hidden text is what a screen reader gets, the
// `title` is what the pointer gets, so an operator looking at a dead button is told why it is dead
// instead of finding nothing. `aria-label` keeps the button named after the command, so neither
// channel renames it.
interface Props {
  icon: IconName;
  label: string;
  disabled?: boolean;
  reason?: string;
  size?: 'big' | 'mini';
  // The Cut accent marks the single primary CAM action; every other command keeps the default
  // chrome tone.
  tone?: 'default' | 'cut';
  onclick?: () => void;
  class?: string;
}

let {
  icon,
  label,
  disabled = false,
  reason,
  size = 'big',
  tone = 'default',
  onclick,
  class: className = ''
}: Props = $props();
</script>

<button
  type="button"
  class={cx(ribbonCommandRecipe({ size, tone }), className)}
  aria-label={label}
  title={reason}
  {disabled}
  {onclick}
>
  <Icon name={icon} size={size === 'big' ? 'lg' : 'sm'} />
  {#if size === 'big'}
    <span>{label}</span>
  {/if}
  {#if reason}
    <span class={visuallyHidden()}>{reason}</span>
  {/if}
</button>
