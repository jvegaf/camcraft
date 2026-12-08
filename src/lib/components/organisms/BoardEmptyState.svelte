<script lang="ts">
import { css } from 'styled-system/css';
import { Button } from '$lib/components/atoms';
import type { RecentProject } from '../workbench/workbench.svelte';

// Organism (131 T1, S8 + S12): the viewport's empty state. With no document open the viewport says
// so and offers the two real ways to get one — the board folder (Gerber/Excellon) and a saved
// `.cmc` — instead of drawing a board nobody imported. It also keeps the start screen's recents
// list alive (`src/routes/+page.svelte` before 131): the page reads `list_recents` once through the
// store and hands the entries down here, so there is no second fetch.
interface Props {
  recents?: RecentProject[];
  onopenboardfolder?: () => void;
  onopenproject?: () => void;
  onopenrecent?: (path: string) => void;
}

let {
  recents = [],
  onopenboardfolder,
  onopenproject,
  onopenrecent
}: Props = $props();

const shell = css({
  position: 'absolute',
  inset: '0',
  display: 'grid',
  placeItems: 'center',
  bg: 'canvas',
  color: 'text',
  fontSize: '13px',
  lineHeight: '1.4',
  fontFamily: 'sans',
  overflow: 'auto'
});
const card = css({
  w: '420px',
  maxW: 'calc(100% - 48px)',
  p: '24px',
  borderRadius: '12px',
  bg: 'panel',
  border: '1px solid',
  borderColor: 'border',
  boxShadow: '0 1px 0 rgba(255,255,255,.03), 0 12px 32px rgba(0,0,0,.42)'
});
const eyebrow = css({
  fontSize: '11px',
  letterSpacing: '0.08em',
  textTransform: 'uppercase',
  color: 'textOff',
  m: '0 0 6px'
});
const heading = css({
  m: '0',
  fontSize: '20px',
  fontWeight: '600',
  color: 'textHi'
});
const lead = css({
  mt: '8px',
  mb: '16px',
  color: 'textDim',
  fontSize: '13px',
  lineHeight: '1.5'
});
const actions = css({ display: 'flex', gap: '8px', flexWrap: 'wrap' });
const recentHeading = css({
  mt: '20px',
  mb: '8px',
  textStyle: 'caption',
  color: 'textOff'
});
const recentList = css({ display: 'grid', gap: '1px', m: '0', p: '0' });
const recentBtn = css({
  w: '100%',
  display: 'flex',
  gap: '12px',
  alignItems: 'center',
  py: '8px',
  borderBottom: '1px solid',
  borderColor: 'hairline',
  textAlign: 'left',
  bg: 'transparent',
  borderX: 'none',
  borderTop: 'none',
  cursor: 'pointer',
  color: 'inherit',
  _last: { borderBottom: '0' },
  _hover: { bg: 'raised' }
});
const recentName = css({ fontSize: '13px', color: 'text', fontWeight: '500' });
const recentPath = css({
  fontSize: '11px',
  color: 'textOff',
  fontFamily: 'mono',
  mt: '2px'
});
const recentWhen = css({ ml: 'auto', fontSize: '11px', color: 'textOff' });
</script>

<div class={shell}>
  <div class={card}>
    <p class={eyebrow}>Camera view</p>
    <h2 class={heading}>No board is open</h2>
    <p class={lead}>
      Open the folder that holds the Gerber and Excellon files to see its layers, or
      open a saved Camcraft project.
    </p>
    <div class={actions}>
      <Button variant="primary" onclick={() => onopenboardfolder?.()}>
        Open board folder
      </Button>
      <Button onclick={() => onopenproject?.()}>Open project (.cmc)</Button>
    </div>
    {#if recents.length > 0}
      <div class={recentHeading}>Recent projects</div>
      <ul class={recentList} aria-label="Recent projects">
        {#each recents as recent (recent.path)}
          <li>
            <button
              class={recentBtn}
              type="button"
              onclick={() => onopenrecent?.(recent.path)}
            >
              <div>
                <div class={recentName}>{recent.name}</div>
                <div class={recentPath}>{recent.path}</div>
              </div>
              <div class={recentWhen}>{recent.lastOpened}</div>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>
