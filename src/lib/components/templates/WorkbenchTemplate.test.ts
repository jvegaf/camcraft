import { render } from '@testing-library/svelte';
import { workbenchTemplate } from 'styled-system/recipes';
import { createRawSnippet } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { camcraftPreset } from '../../ds/camcraft.preset';
import { workbenchView } from '../workbench/workbenchView.svelte';
import WorkbenchTemplate from './WorkbenchTemplate.svelte';

// Template contract (095 T2, S1 + S4): the frame of
// `design/camcraft-workbench-v2/02-floating-studio.html` — the rounded `.shell` surface with its
// primary border and shadow, plus the `.canvas-bg` grid/radial wash as a layer beneath the
// viewport — and one named region per slot the artboard names. Layout and slots only: no Tauri, no
// document state, so every assertion here is pure DOM.
//
// jsdom computes no layout, so the artboard's pixel geometry (the `.board-svg` inset that lets the
// backdrop read in the frame gutter) is not observable in the DOM. It is pinned one layer down, in
// the template recipe that emits the viewport class — the way `src/lib/ds/camcraft.preset.test.ts`
// pins the radii to the system scale — and the rendered region is checked to wear that class.
const snippet = (text: string) =>
  createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));

const regions = {
  topBar: 'top bar region',
  viewport: 'viewport region',
  viewportHud: 'hud region',
  browser: 'browser region',
  inspector: 'inspector region',
  statusBar: 'status bar region'
} as const;

describe('WorkbenchTemplate', () => {
  it('renders the floating shell frame for the app application region', () => {
    const { container } = render(WorkbenchTemplate, {});

    const frame = container.querySelector('[data-region="frame"]');
    expect(frame).not.toBeNull();
    expect(frame?.getAttribute('role')).toBe('application');
    expect(frame?.getAttribute('aria-label')).toBe('Camcraft Floating Studio');
    expect(frame?.getAttribute('class')).toContain(workbenchTemplate().root);
  });

  it('renders the grid/radial backdrop beneath the viewport', () => {
    const { container } = render(WorkbenchTemplate, {
      viewport: snippet(regions.viewport)
    });

    const backdrop = container.querySelector(
      '[data-region="backdrop"]'
    ) as HTMLElement;
    const viewport = container.querySelector(
      '[data-slot="viewport"]'
    ) as HTMLElement;

    expect(backdrop).not.toBeNull();
    expect(backdrop.getAttribute('aria-hidden')).toBe('true');
    expect(backdrop.getAttribute('class')).toContain(
      workbenchTemplate().backdrop
    );
    expect(viewport).not.toBeNull();
    // Painter's order is DOM order here: the backdrop must come first so the viewport sits on top.
    expect(
      backdrop.compareDocumentPosition(viewport) &
        Node.DOCUMENT_POSITION_FOLLOWING
    ).toBeTruthy();
  });

  it('renders the content of every named region slot', () => {
    const { container } = render(WorkbenchTemplate, {
      topBar: snippet(regions.topBar),
      browser: snippet(regions.browser),
      inspector: snippet(regions.inspector),
      viewport: snippet(regions.viewport),
      viewportHud: snippet(regions.viewportHud),
      statusBar: snippet(regions.statusBar)
    });

    for (const [slot, text] of Object.entries(regions)) {
      const region = container.querySelector(`[data-slot="${slot}"]`);
      expect(region, `missing region slot: ${slot}`).not.toBeNull();
      expect(region?.textContent).toBe(text);
    }
  });

  // 124 T5 (S3 + S7): the old viewport `ToolRail` was folded into the ribbon's `Board` group and
  // deleted, so the frame must not promise a region nothing fills any more.
  it('keeps the frame when a region has no content', () => {
    const { container } = render(WorkbenchTemplate, {});

    expect(container.querySelector('[data-slot="toolRail"]')).toBeNull();
    expect(container.querySelectorAll('[data-slot]')).toHaveLength(6);
    for (const region of container.querySelectorAll('[data-slot]')) {
      expect(region.textContent).toBe('');
    }
  });

  // The viewport is a region of the frame (not a sibling overlay): the canvas it hosts paints above
  // the backdrop and inside the frame the artboard draws the gutter around.
  it('nests a single viewport region inside the frame', () => {
    const { container } = render(WorkbenchTemplate, {
      viewport: snippet(regions.viewport)
    });

    const frame = container.querySelector(
      '[data-region="frame"]'
    ) as HTMLElement;
    const viewportRegions = frame.querySelectorAll('[data-slot="viewport"]');

    expect(viewportRegions).toHaveLength(1);
    expect(viewportRegions[0].getAttribute('class')).toContain(
      workbenchTemplate().viewport
    );
    expect(viewportRegions[0].textContent).toBe(regions.viewport);
    expect(viewportRegions[0].parentElement).toBe(frame);
    expect(frame.querySelectorAll('[data-region="backdrop"]')).toHaveLength(1);
  });

  // 124 T5 (S3 + S7): the rail's commands live in the ribbon's `Board` group now, so the recipe must
  // not keep generating a slot and a `display: contents` rule for a region nothing renders.
  it('declares no recipe slot for the removed tool rail', () => {
    const recipe = (
      camcraftPreset as unknown as {
        theme: {
          extend: {
            slotRecipes: {
              workbenchTemplate: {
                slots: string[];
                base: Record<string, unknown>;
              };
            };
          };
        };
      }
    ).theme.extend.slotRecipes.workbenchTemplate;

    expect(recipe.slots).not.toContain('toolRail');
    expect(recipe.base).not.toHaveProperty('toolRail');
  });

  // The frame insets the viewport below the ribbon plus the 4px gutter the artboard drew, and by
  // the 34px side/bottom gutter, so the gridded backdrop reads in the gutter (095 T3 item 6 / L8c,
  // 124 T4 S6). The values are pinned on the recipe that emits the viewport class, and that class is
  // checked above to be the one the rendered region wears.
  it('resolves the viewport inset to the ribbon height plus 4px and the 34px gutter', () => {
    const recipe = (
      camcraftPreset as unknown as {
        theme: {
          extend: {
            slotRecipes: {
              workbenchTemplate: {
                base: Record<string, Record<string, string>>;
              };
            };
          };
        };
      }
    ).theme.extend.slotRecipes.workbenchTemplate;

    expect(recipe.base.viewport).toMatchObject({
      top: 'calc(var(--ribbon-h) + 4px)',
      right: '34px',
      bottom: '34px',
      left: '34px'
    });
  });

  // 145 T2 (S6): «Ocultar el browser deja el lienzo con el ancho liberado … ocultar los dos paneles
  // no deja ninguna zona muerta sobre el dibujo.» A shown panel reserves the column its card
  // occupies (16px outer gap + the card + 16px inner gap) and a hidden one hands it back, so the
  // four combinations are four pairs of edges and the last one is the frame's own gutter.
  it('resolves the viewport insets of each panel combination to the columns it reserves', () => {
    const recipe = (
      camcraftPreset as unknown as {
        theme: {
          extend: {
            slotRecipes: {
              workbenchTemplate: {
                variants: {
                  panels: Record<string, { viewport: Record<string, string> }>;
                };
                defaultVariants: Record<string, string>;
              };
            };
          };
        };
      }
    ).theme.extend.slotRecipes.workbenchTemplate;

    expect(recipe.variants.panels).toEqual({
      both: { viewport: { left: '352px', right: '356px' } },
      browser: { viewport: { left: '352px', right: '34px' } },
      inspector: { viewport: { left: '34px', right: '356px' } },
      none: { viewport: { left: '34px', right: '34px' } }
    });
    // The workbench opens with both panels, which is the combination the base layout already drew.
    expect(recipe.defaultVariants).toEqual({ panels: 'both' });
  });

  it('wears the panel class of the combination the page is showing', () => {
    const combinations = [
      { browserVisible: true, inspectorVisible: true, panels: 'both' },
      { browserVisible: true, inspectorVisible: false, panels: 'browser' },
      { browserVisible: false, inspectorVisible: true, panels: 'inspector' },
      { browserVisible: false, inspectorVisible: false, panels: 'none' }
    ] as const;

    for (const { panels, ...visible } of combinations) {
      workbenchView.browserVisible = visible.browserVisible;
      workbenchView.inspectorVisible = visible.inspectorVisible;
      const { container, unmount } = render(WorkbenchTemplate, {});
      const viewport = container.querySelector(
        '[data-slot="viewport"]'
      ) as HTMLElement;
      expect(viewport.getAttribute('class'), panels).toContain(
        workbenchTemplate({ panels }).viewport
      );
      unmount();
    }
  });

  // 145 T2 (S5 + S6): a hidden region renders nothing inside its slot; the frame and the slot keep
  // their place, so the layout never depends on whether the operator has the HUD or a panel on.
  it('renders nothing inside a region the operator hid', () => {
    workbenchView.hudVisible = false;
    workbenchView.browserVisible = false;
    const { container } = render(WorkbenchTemplate, {
      viewportHud: snippet(regions.viewportHud),
      browser: snippet(regions.browser),
      inspector: snippet(regions.inspector)
    });

    expect(
      container.querySelector('[data-slot="viewportHud"]')?.textContent
    ).toBe('');
    expect(container.querySelector('[data-slot="browser"]')?.textContent).toBe(
      ''
    );
    expect(
      container.querySelector('[data-slot="inspector"]')?.textContent
    ).toBe(regions.inspector);
    expect(container.querySelectorAll('[data-slot]')).toHaveLength(6);
  });

  afterEach(() => {
    workbenchView.hudVisible = true;
    workbenchView.browserVisible = true;
    workbenchView.inspectorVisible = true;
  });
});
