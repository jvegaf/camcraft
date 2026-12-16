<script lang="ts">
import { css, cx } from 'styled-system/css';
import { FloatCard, PanelSection } from '../molecules';
import {
  normalizeCommandRefusal,
  workbenchState
} from '../workbench/workbench.svelte';
import { workbenchView } from '../workbench/workbenchView.svelte';

// Organism (147 T2, S5) — the diagnostics of the entity the canvas click named, in the inspector
// slot the shell already shows selection context in.
//
// The subject is `EntityCheckDto` (`src-tauri/src/lib.rs`, `cam-entity-check@1`): the answer of
// `entity_check`, which is `cam_geom::validate::inspect`'s — the exact call `cam-cli check`
// prints — so the numbers here are the ones the CLI writes for the same document, by construction.
// This panel formats those numbers to the decimals `check` prints (gap at four, coordinates at
// three) and never recomputes a rule of its own: there is no second implementation of the
// geometry checks in TypeScript.
//
// A clean contour shows clean ("All vectors valid", the CLI's own sentence), a refusal crosses the
// boundary as the crate wrote it, and the panel renders only while an entity is selected — the
// page swaps it for the operation inspector the moment the selection is empty again.
type EntityIntersection = {
  x: number;
  y: number;
  first: number;
  second: number;
};

type EntityCheckPayload = {
  schema: string;
  layerId: string;
  entityId: string;
  openGapMm: number | null;
  intersections: EntityIntersection[];
  degenerateSegments: number[];
};

const panelPos = css({
  top: 'calc(var(--ribbon-h) + 16px)',
  right: '16px',
  w: '324px',
  maxH: 'calc(100% - var(--ribbon-h) - 66px)'
});
const kv = css({
  display: 'grid',
  gridTemplateColumns: '1fr auto',
  gap: '6px 12px',
  m: '0',
  textStyle: 'small',
  '& dt': { color: 'textDim' },
  '& dd': { m: '0', textStyle: 'mono', color: 'text' }
});
const line = css({
  m: '0 0 6px',
  textStyle: 'small',
  lineHeight: '1.45',
  color: 'text'
});
const cleanLine = css({
  m: '0',
  p: '8px 10px',
  borderRadius: 'panel',
  border: '1px solid',
  borderColor: 'ok/22',
  background: 'ok/8',
  textStyle: 'small',
  color: 'text'
});
const refusalNote = css({
  m: '0',
  p: '8px 10px',
  borderRadius: 'control',
  border: '1px solid',
  borderColor: 'danger/22',
  background: 'danger/8',
  textStyle: 'small',
  color: 'text'
});
const loadingNote = css({
  m: '0',
  textStyle: 'small',
  color: 'textDim'
});

let payload = $state<EntityCheckPayload | null>(null);
let refusal = $state<{ code: string; message: string } | null>(null);
let loading = $state(false);

// The diagnostics answer for the document that is open right now: the selection names the entity
// and the board revision says the geometry moved (a fresh import replaced it), so either change
// asks the backend again. Nothing here is cached across the two.
$effect(() => {
  const target = workbenchView.entitySelection;
  const _revision = workbenchState.boardRevision;
  let stale = false;
  const load = async () => {
    if (!target) {
      payload = null;
      refusal = null;
      loading = false;
      return;
    }
    loading = true;
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const answer = await invoke<unknown>('entity_check', {
        request: { layerId: target.layerId, entityId: target.entityId }
      });
      if (stale) return;
      payload = answer as EntityCheckPayload;
      refusal = null;
    } catch (error) {
      if (stale) return;
      payload = null;
      refusal = normalizeCommandRefusal(error);
    } finally {
      if (!stale) loading = false;
    }
  };
  void load();
  // A rerun (another selection, another board) leaves the in-flight answer of this run unread.
  return () => {
    stale = true;
  };
});

/** The gap cam-cli check prints: four decimals, the same f64 the command carried over. */
function gapLabel(openGapMm: number | null): string {
  return openGapMm === null
    ? 'Closed'
    : `Open · gap ${openGapMm.toFixed(4)} mm`;
}

/** The intersection line cam-cli check prints: `x, y` at three decimals and the segment pair. */
function intersectionLabel(intersection: EntityIntersection): string {
  return `Self-intersection at ${intersection.x.toFixed(3)}, ${intersection.y.toFixed(3)} (segments ${intersection.first}, ${intersection.second})`;
}

const clean = $derived(
  payload !== null &&
    payload.openGapMm === null &&
    payload.intersections.length === 0 &&
    payload.degenerateSegments.length === 0
);
</script>

{#if workbenchView.entitySelection}
  <FloatCard
    title="Diagnostics"
    meta={workbenchView.entitySelection.entityId}
    class={panelPos}
    ariaLabel="Entity diagnostics"
  >
    <PanelSection title="Entity">
      <dl class={kv}>
        <dt>Layer</dt>
        <dd>{workbenchView.entitySelection.layerId}</dd>
        <dt>Entity</dt>
        <dd>{workbenchView.entitySelection.entityId}</dd>
      </dl>
    </PanelSection>

    <PanelSection title="Check">
      {#if loading}
        <p class={loadingNote} data-load="diagnostics">Reading diagnostics…</p>
      {:else if refusal}
        <p class={refusalNote} role="alert" data-refusal={refusal.code}>
          {refusal.message}
        </p>
      {:else if payload}
        <p class={line} data-line="open">{gapLabel(payload.openGapMm)}</p>
        {#each payload.intersections as intersection (intersection)}
          <p class={line} data-line="intersection">
            {intersectionLabel(intersection)}
          </p>
        {/each}
        {#each payload.degenerateSegments as index (index)}
          <p class={line} data-line="degenerate">Degenerate segment {index}</p>
        {/each}
        {#if clean}
          <p class={cleanLine} data-line="clean">All vectors valid</p>
        {/if}
      {/if}
    </PanelSection>
  </FloatCard>
{/if}
