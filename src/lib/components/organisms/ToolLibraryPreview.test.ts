// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { readFileSync } from 'node:fs';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import { resolve } from 'node:path';
// @ts-expect-error this repository has no @types/node; Vitest still provides node builtins
import process from 'node:process';
import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import ToolLibraryPreview from './ToolLibraryPreview.svelte';
import type { ToolDetail } from './toolLibrary';

// Organism contract (107 T7, S11): the `Preview` column of
// `design/camcraft-workbench-v2/05-settings-tool-library.html`, fed by the `tool_detail` command's
// payload (`src-tauri/src/lib.rs:886-923`). The payload below is that command's JSON, key for key:
// `schema`, `id`, `name`, `kind`, `kindLabel`, the geometry (`number`, `diameterMm`, `flutes`,
// `cutLengthMm`, `shankMm`, `overallLengthMm`, `includedAngleDeg`, `flatDiameterMm`, `tipRadiusMm`),
// the feeds and `stepoverPercent`, which the model does not hold and T1 publishes as `null`.
//
// The drawing's whole point is the owner correction `jn6b7oo5`: the grey shank is the 3.175 mm
// body and the ochre cutting zone is the 1 mm cutter, so at the same scale the shank must be
// genuinely wider. The assertions below read the rendered `width`/`height` geometry (the same
// units-per-mm scale on both axes) rather than a fill or a class name, so a cosmetically coloured
// but wrongly proportioned drawing fails.
const detail: ToolDetail = {
  schema: 'tool-detail@1',
  id: 'flat-22',
  name: 'End mill 1.0 mm',
  kind: 'flat-end-mill',
  kindLabel: 'Flat end mill',
  number: 22,
  diameterMm: 1.0,
  flutes: 1,
  cutLengthMm: 8.0,
  shankMm: 3.175,
  overallLengthMm: 38.0,
  includedAngleDeg: null,
  flatDiameterMm: null,
  tipRadiusMm: null,
  spindleRpm: 18000,
  cutFeedMmPerMin: 800,
  plungeFeedMmPerMin: 200,
  stepoverMm: 0.4,
  stepoverPercent: null
};

const partOf = (container: HTMLElement, name: string): SVGElement => {
  const element = container.querySelector(`[data-part="${name}"]`);
  if (!(element instanceof SVGElement)) {
    throw new Error(`no drawing part rendered for ${name}`);
  }
  return element;
};

const metaOf = (container: HTMLElement, name: string): HTMLElement => {
  const element = container.querySelector(`[data-meta="${name}"]`);
  if (!(element instanceof HTMLElement)) {
    throw new Error(`no metadata row rendered for ${name}`);
  }
  return element;
};

const numberOf = (element: Element, attribute: string): number => {
  const raw = element.getAttribute(attribute);
  if (raw === null) {
    throw new Error(
      `no ${attribute} attribute on the ${element.getAttribute('data-part')}`
    );
  }
  return Number(raw);
};

const textOf = (element: Element): string =>
  (element.textContent ?? '').replace(/\s+/g, ' ').trim();

// S14: the silhouette follows the numbers the payload publishes. The assertions below read the
// rendered SVG (a `points` polygon, a `d` path or a `rect`) rather than a helper name, so a shape
// that claims a kind in its label but keeps drawing a block fails.
const as = (overrides: Partial<ToolDetail>): ToolDetail => ({
  ...detail,
  ...overrides
});

/** A V-bit of `angle` degrees, at the arboard's 6.35 mm body and 8 mm cut length. */
const vBit = (angle: number | null, diameterMm = 6.35): ToolDetail =>
  as({
    id: 'v-1',
    name: 'V-bit 90°',
    kind: 'v-bit',
    kindLabel: 'V-bit',
    diameterMm,
    shankMm: 3.175,
    cutLengthMm: 8.0,
    includedAngleDeg: angle,
    flatDiameterMm: 0.2,
    tipRadiusMm: null
  });

const silhouetteOf = (container: HTMLElement): SVGElement =>
  partOf(container, 'cutting-zone');

/** The `<polygon points>` a tapered body (V-bit, drill) renders, as `[x, y]` pairs. */
const pointsOf = (element: Element): Array<[number, number]> => {
  const raw = element.getAttribute('points');
  if (raw === null) {
    throw new Error('the cutting zone rendered no points attribute');
  }
  return raw
    .trim()
    .split(/\s+/)
    .map(pair => {
      const [x, y] = pair.split(',').map(Number);
      return [x, y] as [number, number];
    });
};

/** The radii of the arcs a rounded body (ball-nose, corner-radius) renders. */
const arcRadiiOf = (element: Element): number[] => {
  const d = element.getAttribute('d');
  if (d === null) {
    throw new Error('the cutting zone rendered no path data');
  }
  return [...d.matchAll(/A\s+(-?[\d.]+)\s+(-?[\d.]+)/g)].map(match => {
    // A circular arc carries one radius twice; anything else is not the drawn tip.
    expect(match[1]).toBe(match[2]);
    return Number(match[1]);
  });
};

/**
 * The body's width at its widest: the rect's width, the polygon's top edge, or the first two
 * x coordinates of a rounded body's path (which start at the top left and top right corners).
 */
const bodyWidthOf = (element: Element): number => {
  const width = element.getAttribute('width');
  if (width !== null) {
    return Number(width);
  }
  if (element.getAttribute('points') === null) {
    const points = moveLinePoints(element);
    return points[1][0] - points[0][0];
  }
  const points = pointsOf(element);
  return points[1][0] - points[0][0];
};

/**
 * The taper a tapered body draws: `[left-top, right-top, right-shoulder, right-tip, left-tip,
 * left-shoulder]`, so the slope is the half-width lost per unit of taper height.
 */
/** The `M`/`L` endpoints of a path, so an arc's radii are never read as a point. */
const moveLinePoints = (element: Element): Array<[number, number]> => {
  const d = element.getAttribute('d') ?? '';
  return [...d.matchAll(/[ML]\s+(-?[\d.]+)\s+(-?[\d.]+)/g)].map(match => [
    Number(match[1]),
    Number(match[2])
  ]);
};

const taperSlope = (points: Array<[number, number]>): number => {
  const topWidth = points[1][0] - points[0][0];
  const tipWidth = points[3][0] - points[4][0];
  const taperHeight = points[3][1] - points[2][1];
  return (topWidth - tipWidth) / 2 / taperHeight;
};

const imageLabel = (container: HTMLElement): string => {
  const image = container.querySelector('svg[role="img"]');
  if (!(image instanceof SVGElement)) {
    throw new Error('the preview rendered no drawing');
  }
  const label = image.getAttribute('aria-label');
  if (label === null) {
    throw new Error('the drawing rendered no accessible label');
  }
  return label;
};

const previewSource = readFileSync(
  resolve(
    process.cwd(),
    'src/lib/components/organisms/ToolLibraryPreview.svelte'
  ),
  'utf8'
);

describe('ToolLibraryPreview S11 artboard geometry', () => {
  it('uses 190px min-height preview card', () => {
    expect(previewSource).toMatch(/card\s*=\s*css\(\{[^}]*minH:\s*'190px'/s);
  });
});

describe('ToolLibraryPreview', () => {
  it('renders the Preview region and a drawing named after the selected tool cutting zone', () => {
    render(ToolLibraryPreview, { detail });

    const preview = screen.getByRole('region', { name: 'Preview' });
    expect(preview).toBeTruthy();
    // The artboard's own accessible name for `role="img"`, with the kind read from the payload.
    expect(
      screen.getByRole('img', {
        name: 'Zoomed view of the selected flat end mill cutting zone'
      })
    ).toBeTruthy();
  });

  it('renders the five S11 metadata rows with the payload values', () => {
    const { container } = render(ToolLibraryPreview, { detail });

    for (const label of [
      'Type:',
      'Diameter:',
      'Shank:',
      'Cut:',
      'Typical use:'
    ]) {
      expect(screen.getByText(label)).toBeTruthy();
    }

    // The type's shape word is not in the payload (T1 publishes no shape family), so it is the
    // app's dash, never an invented `flat`.
    expect(textOf(metaOf(container, 'type'))).toBe('Type: Flat end mill · —');
    expect(textOf(metaOf(container, 'diameter'))).toBe('Diameter: 1.0 mm');
    expect(textOf(metaOf(container, 'shank'))).toBe('Shank: 3.175 mm');
    expect(textOf(metaOf(container, 'cut'))).toBe('Cut: 8.0 mm');
    expect(textOf(metaOf(container, 'typical-use'))).toBe(
      'Typical use: contour and isolation on PCB.'
    );
  });

  it('renders the cut-length 8 and the diameter Ø1 callouts', () => {
    const { container } = render(ToolLibraryPreview, { detail });

    const callouts = [...container.querySelectorAll('svg text')].map(textOf);
    expect(callouts).toContain('8');
    expect(callouts).toContain('Ø1');
  });

  it('draws the shank wider than the cutting zone from the payload values', () => {
    const { container } = render(ToolLibraryPreview, { detail });

    const shank = partOf(container, 'shank');
    const cut = partOf(container, 'cutting-zone');
    const shankWidth = numberOf(shank, 'width');
    const cutWidth = numberOf(cut, 'width');
    const cutHeight = numberOf(cut, 'height');

    expect(shankWidth).toBeGreaterThan(cutWidth);
    // Same scale on both axes: the shank/diameter width ratio is the real 3.175/1, and the
    // cutting zone's height/width ratio is the real cut length over diameter, 8/1.
    expect(shankWidth / cutWidth).toBeCloseTo(3.175 / 1.0, 6);
    expect(cutHeight / cutWidth).toBeCloseTo(8.0 / 1.0, 6);
  });

  it('draws a V-bit as a cone whose taper is the tool own included angle', () => {
    const wide = render(ToolLibraryPreview, { detail: vBit(90) });
    const narrow = render(ToolLibraryPreview, { detail: vBit(60) });

    const widePoints = pointsOf(silhouetteOf(wide.container));
    const narrowPoints = pointsOf(silhouetteOf(narrow.container));
    // A 90° V and a 60° V at the same diameter are different drawings, not the same block.
    expect(widePoints).not.toEqual(narrowPoints);
    expect(taperSlope(widePoints)).toBeCloseTo(Math.tan(Math.PI / 4), 3);
    expect(taperSlope(narrowPoints)).toBeCloseTo(Math.tan(Math.PI / 6), 3);
    // A wider included angle reaches its tip sooner: the 60° cone is the taller taper.
    expect(widePoints[2][1]).toBeGreaterThan(narrowPoints[2][1]);

    // The tip flat is the published flat diameter, at the cutting zone's real scale, sitting on the
    // cutting zone's bottom (the same line the cut-length callout spans).
    const diameter = 6.35;
    const topWidth = widePoints[1][0] - widePoints[0][0];
    const tipWidth = widePoints[3][0] - widePoints[4][0];
    expect((tipWidth / topWidth) * diameter).toBeCloseTo(0.2, 6);
    const cutDimension = partOf(wide.container, 'cut-dimension');
    expect(widePoints[3][1]).toBeCloseTo(numberOf(cutDimension, 'y2'), 3);
    expect(imageLabel(wide.container)).toContain('conical V tip');
    expect(imageLabel(wide.container)).toContain('90°');
  });

  it('draws a drill as a point at its own included angle', () => {
    const { container } = render(ToolLibraryPreview, {
      detail: as({
        id: 'drill-1',
        kind: 'drill',
        kindLabel: 'Drill',
        diameterMm: 6.0,
        shankMm: 6.0,
        cutLengthMm: 8.0,
        includedAngleDeg: 118,
        flatDiameterMm: null,
        tipRadiusMm: null
      })
    });

    const points = pointsOf(silhouetteOf(container));
    // The point is a single apex, exactly under the body's centre line.
    expect(points).toHaveLength(5);
    expect(points[3][0]).toBeCloseTo((points[0][0] + points[1][0]) / 2, 3);
    // Half the body's width over the height the point rises: the 118° tip's own slope.
    const slope =
      (points[1][0] - points[0][0]) / 2 / (points[3][1] - points[2][1]);
    expect(slope).toBeCloseTo(Math.tan((118 * Math.PI) / 180 / 2), 3);
    expect(imageLabel(container)).toContain('pointed tip');
    expect(imageLabel(container)).toContain('118°');
  });

  it('draws a ball-nose as a rounded tip carrying its published radius', () => {
    const ball = render(ToolLibraryPreview, {
      detail: as({
        id: 'ball-1',
        kind: 'ball-nose',
        kindLabel: 'Ball nose',
        diameterMm: 6.0,
        shankMm: 6.0,
        cutLengthMm: 8.0,
        includedAngleDeg: null,
        flatDiameterMm: null,
        tipRadiusMm: 3.0
      })
    });
    const radii = arcRadiiOf(silhouetteOf(ball.container));
    expect(radii).toHaveLength(1);
    // The ball's radius is half its real width, i.e. the tool's own radius at the drawing's scale.
    expect(radii[0]).toBeCloseTo(
      bodyWidthOf(silhouetteOf(ball.container)) / 2,
      6
    );
    // The hemisphere points down, to the cutting zone's bottom (the cut-length callout's end).
    const ballPoints = moveLinePoints(silhouetteOf(ball.container));
    expect(ballPoints[2][1] + radii[0]).toBeCloseTo(
      numberOf(partOf(ball.container, 'cut-dimension'), 'y2'),
      3
    );
    expect(imageLabel(ball.container)).toContain(
      'rounded tip of radius 3.0 mm'
    );

    // Twice the tool is twice the drawn radius: the scale stays the payload's, not a constant.
    const bigger = render(ToolLibraryPreview, {
      detail: as({
        id: 'ball-2',
        kind: 'ball-nose',
        kindLabel: 'Ball nose',
        diameterMm: 12.0,
        shankMm: 12.0,
        cutLengthMm: 8.0,
        includedAngleDeg: null,
        flatDiameterMm: null,
        tipRadiusMm: 6.0
      })
    });
    expect(arcRadiiOf(silhouetteOf(bigger.container))[0]).toBeCloseTo(
      radii[0] * 2,
      3
    );
  });

  it('draws a corner-radius end with the corner radius the tool carries', () => {
    const corner = render(ToolLibraryPreview, {
      detail: as({
        id: 'corner-1',
        kind: 'corner-radius',
        kindLabel: 'Corner radius',
        diameterMm: 6.0,
        shankMm: 6.0,
        cutLengthMm: 8.0,
        includedAngleDeg: null,
        flatDiameterMm: null,
        tipRadiusMm: 1.5
      })
    });
    const radii = arcRadiiOf(silhouetteOf(corner.container));
    // Two rounded corners on a square end, each half the tool's radius in drawn units.
    expect(radii).toHaveLength(2);
    expect(radii[0]).toBeCloseTo(radii[1], 6);
    const width = bodyWidthOf(
      silhouetteOf(
        render(ToolLibraryPreview, {
          detail: as({ diameterMm: 6.0, shankMm: 6.0, cutLengthMm: 8.0 })
        }).container
      )
    );
    expect(radii[0]).toBeCloseTo((1.5 / 3.0) * (width / 2), 6);
    // The rounded corners are at the bottom of the cutting zone, not the top.
    expect(moveLinePoints(silhouetteOf(corner.container))[3][1]).toBeCloseTo(
      numberOf(partOf(corner.container, 'cut-dimension'), 'y2'),
      3
    );
    expect(imageLabel(corner.container)).toContain('1.5 mm corner radius');
  });

  it('keeps the straight silhouette for the kinds that declare one', () => {
    let lastContainer: HTMLElement | undefined;
    for (const [kind, kindLabel] of [
      ['flat-end-mill', 'Flat end mill'],
      ['engraving', 'Engraving'],
      ['isolation-mill', 'Isolation mill']
    ]) {
      const { container } = render(ToolLibraryPreview, {
        detail: as({ id: `${kind}-1`, kind, kindLabel })
      });
      const body = silhouetteOf(container);
      // A straight body is a rect with a real width and height; a cone would carry `points` or `d`.
      expect(body.tagName.toLowerCase()).toBe('rect');
      expect(body.getAttribute('points')).toBeNull();
      expect(body.getAttribute('d')).toBeNull();
      expect(numberOf(body, 'width')).toBeGreaterThan(0);
      expect(numberOf(body, 'height')).toBeGreaterThan(0);
      lastContainer = container;
    }
    expect(imageLabel(lastContainer as HTMLElement)).toBe(
      'Zoomed view of the selected isolation mill cutting zone'
    );
  });

  it('draws a smaller tool smaller, not a fixed picture', () => {
    const small = render(ToolLibraryPreview, { detail: vBit(90, 1.0) });
    const large = render(ToolLibraryPreview, { detail: vBit(90, 6.0) });

    const smallWidth = bodyWidthOf(silhouetteOf(small.container));
    const largeWidth = bodyWidthOf(silhouetteOf(large.container));
    expect(largeWidth / smallWidth).toBeCloseTo(6.0, 3);
  });

  it('says what it could not draw instead of inventing the missing dimension', () => {
    const noAngle = render(ToolLibraryPreview, { detail: vBit(null) });
    expect(silhouetteOf(noAngle.container).tagName.toLowerCase()).toBe('rect');
    expect(imageLabel(noAngle.container)).toContain('no included angle');

    const noFlat = render(ToolLibraryPreview, {
      detail: as({
        id: 'v-2',
        kind: 'v-bit',
        kindLabel: 'V-bit',
        diameterMm: 6.35,
        shankMm: 3.175,
        cutLengthMm: 8.0,
        includedAngleDeg: 90,
        flatDiameterMm: null,
        tipRadiusMm: null
      })
    });
    expect(silhouetteOf(noFlat.container).tagName.toLowerCase()).toBe('rect');
    expect(imageLabel(noFlat.container)).toContain('no flat diameter');

    const noDrillAngle = render(ToolLibraryPreview, {
      detail: as({
        id: 'drill-2',
        kind: 'drill',
        kindLabel: 'Drill',
        diameterMm: 6.0,
        shankMm: 6.0,
        cutLengthMm: 8.0,
        includedAngleDeg: null,
        flatDiameterMm: null,
        tipRadiusMm: null
      })
    });
    expect(silhouetteOf(noDrillAngle.container).tagName.toLowerCase()).toBe(
      'rect'
    );
    expect(imageLabel(noDrillAngle.container)).toContain('no included angle');

    // No published tip radius is not a licence to invent one: a ball-nose is drawn at half the
    // published diameter (its definition), and the label says so.
    const noRadius = render(ToolLibraryPreview, {
      detail: as({
        id: 'ball-3',
        kind: 'ball-nose',
        kindLabel: 'Ball nose',
        diameterMm: 6.0,
        shankMm: 6.0,
        cutLengthMm: 8.0,
        includedAngleDeg: null,
        flatDiameterMm: null,
        tipRadiusMm: null
      })
    });
    expect(arcRadiiOf(silhouetteOf(noRadius.container))).toHaveLength(1);
    expect(imageLabel(noRadius.container)).toContain(
      'half the published diameter'
    );

    const noCornerRadius = render(ToolLibraryPreview, {
      detail: as({
        id: 'corner-2',
        kind: 'corner-radius',
        kindLabel: 'Corner radius',
        diameterMm: 6.0,
        shankMm: 6.0,
        cutLengthMm: 8.0,
        includedAngleDeg: null,
        flatDiameterMm: null,
        tipRadiusMm: null
      })
    });
    expect(silhouetteOf(noCornerRadius.container).tagName.toLowerCase()).toBe(
      'rect'
    );
    expect(imageLabel(noCornerRadius.container)).toContain('no tip radius');
  });

  it('renders the dash instead of a drawing when the library holds no cutting geometry', () => {
    const { container } = render(ToolLibraryPreview, {
      detail: { ...detail, diameterMm: null, cutLengthMm: null, shankMm: null }
    });

    expect(container.querySelector('svg')).toBeNull();
    const fallback = container.querySelector('[data-preview-fallback]');
    expect(fallback?.textContent?.trim()).toBe('—');
  });
});
