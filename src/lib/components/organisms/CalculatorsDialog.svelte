<script lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { css } from 'styled-system/css';
import { iconButton as iconButtonRecipe } from 'styled-system/recipes';
import { Glyph, Icon } from '../atoms';
import {
  closeCalculators,
  normalizeCommandRefusal,
  workbenchState
} from '../workbench/workbench.svelte';

// 149 T1 (S1 · G-UI-22): the V-bit depth calculator. It asks the `vbit_isolation_depth` command,
// whose number is the derivation `cam-cli isolate` applies to `--diameter` with `--vbit-angle` and
// `--vbit-tip` (O19, G-JOB-12), so the window and the CLI cannot disagree: nothing is re-derived
// here. The fields are exactly the three numbers that derivation takes; an empty field is refused
// here instead of being read as zero, and the command's own refusal is shown verbatim.

let cutWidth = $state('');
let includedAngle = $state('');
let tipDiameter = $state('');

let depth = $state<number | null>(null);
let refusal = $state('');

/** The field's number, or `null` when it is empty or not a finite number. */
function numberIn(text: string): number | null {
  const trimmed = text.trim();
  if (trimmed === '') return null;
  const value = Number(trimmed);
  return Number.isFinite(value) ? value : null;
}

/** An answer belongs to the numbers that produced it: editing one never leaves it on screen. */
function forgetAnswer() {
  depth = null;
  refusal = '';
}

async function calculate(event: SubmitEvent) {
  event.preventDefault();
  const width = numberIn(cutWidth);
  const angle = numberIn(includedAngle);
  const tip = numberIn(tipDiameter);
  if (width === null || angle === null || tip === null) {
    depth = null;
    refusal = 'Enter a number in every field.';
    return;
  }
  try {
    depth = await invoke<number>('vbit_isolation_depth', {
      targetDiameterMm: width,
      includedAngleDeg: angle,
      tipDiameterMm: tip
    });
    refusal = '';
  } catch (error) {
    depth = null;
    refusal = normalizeCommandRefusal(error).message;
  }
}

function handleKeydown(event: KeyboardEvent) {
  if (!workbenchState.calculatorsOpen) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    closeCalculators();
  }
}

const overlay = css({
  position: 'fixed',
  inset: '0',
  zIndex: '100',
  display: 'grid',
  placeItems: 'center',
  bg: 'rgba(8,10,14,.45)'
});
const dialog = css({
  w: 'min(460px, calc(100vw - 48px))',
  maxW: 'calc(100vw - 48px)',
  bg: 'panel',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  borderRadius: 'panel',
  boxShadow: 'float',
  display: 'flex',
  flexDirection: 'column',
  overflow: 'hidden',
  color: 'text',
  fontFamily: 'sans',
  textStyle: 'body',
  _motionReduce: {
    '& *': { transition: 'none', animation: 'none' }
  }
});
const titlebar = css({
  display: 'flex',
  alignItems: 'center',
  gap: '10px',
  pl: '16px',
  pr: '12px',
  py: '10px',
  borderBottomWidth: '1px',
  borderBottomStyle: 'solid',
  borderColor: 'hairline'
});
const mark = css({
  w: '22px',
  h: '22px',
  borderRadius: '5px',
  bg: 'cutSoft',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'cut/28',
  display: 'grid',
  placeItems: 'center',
  color: 'cut',
  flex: 'none'
});
const title = css({ m: '0', textStyle: 'title', color: 'textHi' });
const spacer = css({ flex: '1' });
const closeButton = iconButtonRecipe({ size: 'md' });
const form = css({
  display: 'grid',
  gridTemplateColumns: '1fr 1fr',
  gap: '10px 12px',
  p: '16px'
});
const field = css({
  display: 'flex',
  flexDirection: 'column',
  gap: '4px',
  minW: '0'
});
const fieldLabel = css({ textStyle: 'small', color: 'textDim' });
const input = css({
  h: '30px',
  px: '8px',
  borderRadius: 'panel',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  bg: 'canvas',
  color: 'textHi',
  fontFamily: 'mono',
  fontSize: '12px',
  _placeholder: { color: 'textOff' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const submit = css({
  gridColumn: '1 / -1',
  h: '30px',
  borderRadius: 'panel',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'border',
  bg: 'raised',
  color: 'textHi',
  textStyle: 'small',
  cursor: 'pointer',
  _hover: { bg: 'panel', borderColor: 'sel' },
  _focusVisible: {
    outline: '2px solid',
    outlineColor: 'sel',
    outlineOffset: '-1px'
  }
});
const answer = css({
  px: '16px',
  pb: '16px',
  minH: '20px',
  display: 'flex',
  alignItems: 'center',
  gap: '8px'
});
const depthText = css({
  textStyle: 'mono',
  fontSize: '13px',
  color: 'cut',
  fontWeight: '600'
});
const refusalText = css({ m: '0', textStyle: 'small', color: 'danger' });
</script>

<svelte:window onkeydown={handleKeydown} />

{#if workbenchState.calculatorsOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={overlay}
    onclick={event => {
      if (event.target === event.currentTarget) closeCalculators();
    }}
  >
    <div class={dialog} role="dialog" aria-label="Calculators">
      <div class={titlebar}>
        <span class={mark} aria-hidden="true">
          <Icon name="calculator" />
        </span>
        <h2 class={title}>V-bit depth</h2>
        <span class={spacer}></span>
        <button
          type="button"
          class={closeButton}
          aria-label="Close"
          onclick={closeCalculators}
        >
          <Glyph name="close" />
        </button>
      </div>
      <form class={form} onsubmit={calculate}>
        <label class={field}>
          <span class={fieldLabel}>Cut width (mm)</span>
          <input
            class={input}
            type="text"
            inputmode="decimal"
            placeholder="1.0"
            bind:value={cutWidth}
            oninput={forgetAnswer}
          />
        </label>
        <label class={field}>
          <span class={fieldLabel}>Included angle (deg)</span>
          <input
            class={input}
            type="text"
            inputmode="decimal"
            placeholder="30"
            bind:value={includedAngle}
            oninput={forgetAnswer}
          />
        </label>
        <label class={field}>
          <span class={fieldLabel}>Tip diameter (mm)</span>
          <input
            class={input}
            type="text"
            inputmode="decimal"
            placeholder="0.2"
            bind:value={tipDiameter}
            oninput={forgetAnswer}
          />
        </label>
        <button class={submit} type="submit">Calculate</button>
      </form>
      <div class={answer}>
        {#if depth !== null}
          <output data-testid="vbit-depth" class={depthText}>
            {depth.toFixed(4)} mm
          </output>
        {/if}
        {#if refusal}
          <p class={refusalText} role="alert">{refusal}</p>
        {/if}
      </div>
    </div>
  </div>
{/if}
