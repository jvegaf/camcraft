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

/** An engraving bit as the factory catalogue stores one: a 30° cone with a 0.3 mm tip flat. */
const engraving = (
  angle: number | null,
  flatDiameterMm: number | null,
  diameterMm = 6.0
): ToolDetail =>
  as({
    id: 'engrave-1',
    name: 'Engraving 30°',
    kind: 'engraving',
    kindLabel: 'Engraving',
    diameterMm,
    shankMm: 3.175,
    cutLengthMm: 8.0,
    includedAngleDeg: angle,
    flatDiameterMm,
    tipRadiusMm: null
  });

/** A ball nose at the artboard's 6 mm body, its 8 mm cut length unless a test needs another. */
const ballNose = (
  tipRadiusMm: number | null,
  diameterMm = 6.0,
  cutLengthMm = 8.0
): ToolDetail =>
  as({
    id: 'ball-1',
    name: 'Ball nose 6 mm',
    kind: 'ball-nose',
    kindLabel: 'Ball nose',
    diameterMm,
    shankMm: diameterMm,
    cutLengthMm,
    includedAngleDeg: null,
    flatDiameterMm: null,
    tipRadiusMm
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
const arcRadiiOf = (element: Element): number[] =>
  arcsOf(element).map(arc => arc.radius);

/**
 * The `A` commands of a rounded body, with their flags and endpoint. jsdom does not rasterise, so
 * these flags are the only evidence of which way an arc bulges: `sweep` 1 draws it to the greater
 * y side of the chord (down the drawing) and 0 to the lesser side, and `large` 1 would take the
 * long way round. A flipped flag turns a convex tip or corner into a concave one.
 */
type Arc = {
  radius: number;
  large: number;
  sweep: number;
  to: [number, number];
};

const arcsOf = (element: Element): Arc[] => {
  const d = element.getAttribute('d');
  if (d === null) {
    throw new Error('the cutting zone rendered no path data');
  }
  return [
    ...d.matchAll(
      /A\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)\s+([01])\s+([01])\s+(-?[\d.]+)\s+(-?[\d.]+)/g
    )
  ].map(match => {
    // A circular arc carries one radius twice; anything else is not the drawn tip.
    expect(match[1]).toBe(match[2]);
    return {
      radius: Number(match[1]),
      large: Number(match[4]),
      sweep: Number(match[5]),
      to: [Number(match[6]), Number(match[7])]
    };
  });
};

/**
 * The lowest y a half-turn arc reaches, read from its own sweep flag: the ball's brim runs right to
 * left at the same height, so `sweep` 1 bulges the arc down and its tip lands one radius below the
 * brim, while `sweep` 0 bulges it up and the arc never passes its endpoints. The second number is
 * what a wrong flag would produce — the concave hemisphere this check exists to catch.
 */
const halfTurnLowestY = (arc: Arc): number =>
  arc.sweep === 1 ? arc.to[1] + arc.radius : arc.to[1];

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

/**
 * The taper a tapered body draws: the half-width lost per unit of taper height. The cone starts at
 * the top when it is truncated to the zone (a four-point trapezoid), so the tip is read from the
 * lowest vertices rather than from fixed indices.
 */
const taperSlope = (points: Array<[number, number]>): number => {
  const topWidth = points[1][0] - points[0][0];
  const topY = points[0][1];
  const bottomY = Math.max(...points.map(([, y]) => y));
  // With a shoulder the cone starts below the top edge; a cone truncated to the zone starts at it
  // and renders as a trapezoid (no separate shoulder vertex).
  const coneTopY = points.length >= 5 ? points[2][1] : topY;
  const bottomXs = points.filter(([, y]) => y === bottomY).map(([x]) => x);
  const tipWidth = Math.max(...bottomXs) - Math.min(...bottomXs);
  return (topWidth - tipWidth) / 2 / (bottomY - coneTopY);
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

  it('draws every V-bit angle at the slope the angle implies, never a straight body', () => {
    const bodies = [30, 45, 60, 90].map(angle => {
      const { container } = render(ToolLibraryPreview, { detail: vBit(angle) });
      return {
        angle,
        points: pointsOf(silhouetteOf(container)),
        label: imageLabel(container)
      };
    });

    for (const { angle, points } of bodies) {
      // The drawn flank is the tool's own half-angle: a 30° V is half as steep as a 60° one.
      expect(taperSlope(points)).toBeCloseTo(
        Math.tan((angle * Math.PI) / 360),
        3
      );
    }

    // A sharp V never renders identical to a wide one: 30° vs 90° differ in both height and slope.
    const sharp = bodies[0];
    const wide = bodies[3];
    expect(sharp.points).not.toEqual(wide.points);
    expect(taperSlope(sharp.points)).toBeLessThan(taperSlope(wide.points));

    // A 30° cone on this tool is taller than the cut length, so it is truncated and says so
    // rather than claiming the published tip flat is visible.
    expect(sharp.label).toContain('30°');
    expect(sharp.label).toContain('truncated');
    expect(sharp.label).not.toContain('and the 0.2 mm tip flat');
    expect(bodies[1].label).not.toContain('truncated');
  });

  it('draws an engraving bit that declares an included angle as the cone it is', () => {
    // 30° with a 0.3 mm flat on a 4 mm body fits the 8 mm cut length, so nothing is truncated.
    const engraved = render(ToolLibraryPreview, {
      detail: engraving(30, 0.3, 4.0)
    });
    const points = pointsOf(silhouetteOf(engraved.container));

    // Same cone as the V-bit: the tool's own half-angle and its own flat at the drawing's scale.
    expect(taperSlope(points)).toBeCloseTo(Math.tan((30 * Math.PI) / 360), 3);
    const topWidth = points[1][0] - points[0][0];
    const tipWidth = points[3][0] - points[4][0];
    expect((tipWidth / topWidth) * 4.0).toBeCloseTo(0.3, 6);
    expect(imageLabel(engraved.container)).toContain('conical engraving tip');
    expect(imageLabel(engraved.container)).toContain('30°');
    expect(imageLabel(engraved.container)).toContain('0.3 mm tip flat');
    expect(imageLabel(engraved.container)).not.toContain('truncated');

    // The factory catalogue's own 30°/0.3 mm engraving tool on a 6 mm body: the cone needs more
    // height than the cut length holds, so it is truncated and says so instead of claiming a flat
    // the picture does not show.
    const factory = render(ToolLibraryPreview, {
      detail: engraving(30, 0.3, 6.0)
    });
    const factoryPoints = pointsOf(silhouetteOf(factory.container));
    expect(taperSlope(factoryPoints)).toBeCloseTo(
      Math.tan((30 * Math.PI) / 360),
      3
    );
    expect(imageLabel(factory.container)).toContain('truncated');
    expect(imageLabel(factory.container)).not.toContain(
      'and the 0.3 mm tip flat'
    );
  });

  it('keeps an engraving bit straight and says so when it declares no angle', () => {
    const { container } = render(ToolLibraryPreview, {
      detail: engraving(null, 0.3)
    });

    const body = silhouetteOf(container);
    expect(body.tagName.toLowerCase()).toBe('rect');
    expect(imageLabel(container)).toContain('no included angle');
    expect(imageLabel(container)).toContain('straight body');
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
    // A 118° point fits the zone, so the truncation note must not leak into the normal case.
    expect(imageLabel(container)).not.toContain('truncated');
  });

  it('says when a drill point is truncated instead of claiming a drawn point', () => {
    const { container } = render(ToolLibraryPreview, {
      detail: as({
        id: 'drill-3',
        kind: 'drill',
        kindLabel: 'Drill',
        diameterMm: 6.0,
        shankMm: 6.0,
        cutLengthMm: 8.0,
        includedAngleDeg: 30,
        flatDiameterMm: null,
        tipRadiusMm: null
      })
    });

    const points = pointsOf(silhouetteOf(container));
    const bottomY = Math.max(...points.map(([, y]) => y));
    const bottomXs = points.filter(([, y]) => y === bottomY).map(([x]) => x);
    const tipWidth = Math.max(...bottomXs) - Math.min(...bottomXs);
    // A 30° point on a 6 mm tool needs 139.9519 units; the zone holds 100, so it is truncated at
    // 1.7128 mm wide while keeping the point's true slope.
    expect(points).toHaveLength(4);
    expect(tipWidth).toBeCloseTo(21.4102, 3);
    expect(taperSlope(points)).toBeCloseTo(Math.tan((30 * Math.PI) / 360), 3);
    expect(imageLabel(container)).toContain('30°');
    expect(imageLabel(container)).toContain('truncated');
    expect(imageLabel(container)).not.toContain('pointed tip');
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

  it('sweeps the ball arc down to the zone bottom instead of bulging it concave', () => {
    const ball = render(ToolLibraryPreview, { detail: ballNose(3.0) });
    const arcs = arcsOf(silhouetteOf(ball.container));
    expect(arcs).toHaveLength(1);
    const [arc] = arcs;

    // The brim runs right to left at one height; `sweep` 1 is what makes the hemisphere hang a
    // whole radius below it. A 0 here would draw the tip concave, ending at the brim itself.
    expect(arc.sweep).toBe(1);
    expect(arc.large).toBe(0);
    expect(halfTurnLowestY(arc)).toBeCloseTo(
      numberOf(partOf(ball.container, 'cut-dimension'), 'y2'),
      3
    );
    expect(halfTurnLowestY({ ...arc, sweep: 0 })).toBeCloseTo(arc.to[1], 6);
  });

  it('sweeps the stepped ball arc down to the zone bottom too', () => {
    // A narrower ball takes the stepped path: the cylinder keeps the published diameter and the
    // hemisphere steps in to the tool's own radius. That second arc needs the same direction as
    // the full-width one, and this is the only check that would notice a flip nobody asked for.
    const ball = render(ToolLibraryPreview, { detail: ballNose(1.5, 6.0) });
    const arcs = arcsOf(silhouetteOf(ball.container));
    expect(arcs).toHaveLength(1);
    const [arc] = arcs;

    // It really is the stepped path: the brim sits inside the body's own width.
    expect(arc.radius).toBeCloseTo(1.5 * (100 / 8.0), 3);
    expect(arc.radius).toBeLessThan(
      bodyWidthOf(silhouetteOf(ball.container)) / 2
    );
    // `sweep` 1 hangs the hemisphere a whole radius below its brim; a 0 would draw it concave.
    expect(arc.sweep).toBe(1);
    expect(arc.large).toBe(0);
    expect(halfTurnLowestY(arc)).toBeCloseTo(
      numberOf(partOf(ball.container, 'cut-dimension'), 'y2'),
      3
    );
  });

  it('draws the true cap of a ball taller than the zone, not a shrunken ball', () => {
    // A legacy row: a 2.5 mm tip radius on a Ø6 tool cut 2 mm long. The 2.5 mm sphere is 125
    // units tall at this drawing's scale and the cutting zone is only 100 units tall, so the zone
    // clips the real sphere instead of replacing it with a 2 mm ball.
    const ball = render(ToolLibraryPreview, {
      detail: ballNose(2.5, 6.0, 2.0)
    });
    const cutLine = partOf(ball.container, 'cut-dimension');
    const topY = numberOf(cutLine, 'y1');
    const bottomY = numberOf(cutLine, 'y2');
    const zoneHeight = bottomY - topY;
    const unitsPerMm = zoneHeight / 2.0;
    const trueRadius = 2.5 * unitsPerMm;
    const body = silhouetteOf(ball.container);
    const arc = arcsOf(body)[0];

    // The arc keeps the sphere's own radius; the zone only clips the shape.
    expect(arc.radius).toBeCloseTo(trueRadius, 3);
    expect(arc.radius).not.toBeCloseTo(zoneHeight, 3);
    // It is still a convex, minor arc of that circle.
    expect(arc.sweep).toBe(1);
    expect(arc.large).toBe(0);

    // The chord is the zone's top and the cap's sagitta is the zone's own height, so the arc
    // reaches the tool tip at the zone bottom instead of stopping at a shrunken equator.
    const start = moveLinePoints(body)[0];
    expect(start[1]).toBeCloseTo(topY, 3);
    expect(arc.to[1]).toBeCloseTo(topY, 3);
    const halfWidth = (start[0] - arc.to[0]) / 2;
    const sagitta = arc.radius - Math.sqrt(arc.radius ** 2 - halfWidth ** 2);
    // The path carries three-decimal units, so the sagitta read back from the markup is within
    // rounding of the zone's height rather than exactly equal to it.
    expect(sagitta).toBeCloseTo(zoneHeight, 2);

    // What the zone can show is a cap: its widest edge is narrower than the sphere's equator,
    // and it is not the old 2 × cut dome. At the zone bottom the cap is the tip (zero width).
    const capWidth = start[0] - arc.to[0];
    expect(capWidth).toBeLessThan(2 * trueRadius);
    expect(capWidth).not.toBeCloseTo(2 * zoneHeight, 3);

    // Two facts are true at once here: the radius disagrees with the diameter *and* the ball was
    // clipped. The label has to report both, not whichever one the chain tests first.
    expect(imageLabel(ball.container)).toContain(
      'not half the cutting diameter'
    );
    expect(imageLabel(ball.container)).toContain(
      'clipped to the cap the zone shows'
    );
    expect(imageLabel(ball.container)).toContain(
      'rounded tip of radius 2.5 mm'
    );
  });

  it('names the radius a clipped ball is actually drawn at', () => {
    const ball = render(ToolLibraryPreview, {
      detail: ballNose(2.5, 6.0, 2.0)
    });

    // The clipped cap keeps the sphere's real radius, so the label names that radius, not the
    // cutting zone's height (the shrunken ball's 2.0 mm).
    expect(imageLabel(ball.container)).toContain(
      'rounded tip of radius 2.5 mm'
    );
    expect(imageLabel(ball.container)).not.toContain(
      'rounded tip of radius 2.0 mm'
    );
  });

  it('treats a ball that fits the cutting zone exactly as not clipped', () => {
    const cases: Array<{
      tipRadiusMm: number | null;
      diameterMm: number;
      cutLengthMm: number;
      labelRadius: string;
      drawnRadiusMm: number;
    }> = [
      {
        tipRadiusMm: 2.4,
        diameterMm: 4.8,
        cutLengthMm: 2.4,
        labelRadius: '2.4',
        drawnRadiusMm: 2.4
      },
      {
        tipRadiusMm: 1.2,
        diameterMm: 6.0,
        cutLengthMm: 1.2,
        labelRadius: '1.2',
        drawnRadiusMm: 1.2
      },
      {
        tipRadiusMm: 2.7,
        diameterMm: 5.4,
        cutLengthMm: 2.7,
        labelRadius: '2.7',
        drawnRadiusMm: 2.7
      },
      {
        tipRadiusMm: null,
        diameterMm: 4.8,
        cutLengthMm: 2.4,
        labelRadius: '2.4',
        drawnRadiusMm: 2.4
      }
    ];

    for (const item of cases) {
      const ball = render(ToolLibraryPreview, {
        detail: ballNose(item.tipRadiusMm, item.diameterMm, item.cutLengthMm)
      });
      const label = imageLabel(ball.container);
      const cutLine = partOf(ball.container, 'cut-dimension');
      const zoneHeight = numberOf(cutLine, 'y2') - numberOf(cutLine, 'y1');
      const unitsPerMm = zoneHeight / item.cutLengthMm;

      // The hemisphere fits the zone exactly, so it is drawn whole, not clipped.
      expect(label).not.toContain('taller than the cutting zone');
      expect(label).not.toContain('clipped');
      expect(label).toContain(`rounded tip of radius ${item.labelRadius} mm`);
      expect(arcsOf(silhouetteOf(ball.container))[0].radius).toBeCloseTo(
        item.drawnRadiusMm * unitsPerMm,
        3
      );
    }
  });

  it('says a ball clipped by the zone is clipped, whatever its stored radius', () => {
    // Above half the diameter and with no radius at all, the chain used to claim a tip at half the
    // diameter while the arc was drawn clipped. Both are the same fact: the zone, not the radius,
    // is what limits the drawn ball.
    for (const tipRadiusMm of [4.0, null]) {
      const ball = render(ToolLibraryPreview, {
        detail: ballNose(tipRadiusMm, 6.0, 2.0)
      });
      const cutLine = partOf(ball.container, 'cut-dimension');
      const zoneHeight = numberOf(cutLine, 'y2') - numberOf(cutLine, 'y1');
      const unitsPerMm = zoneHeight / 2.0;

      expect(imageLabel(ball.container)).toContain('clipped');
      // The clipped cap is still the real 3 mm sphere (half the Ø6 body), not a 2 mm ball.
      expect(arcsOf(silhouetteOf(ball.container))[0].radius).toBeCloseTo(
        3.0 * unitsPerMm,
        3
      );
    }
  });

  it('draws a ball-nose body at its published diameter when the stored radius disagrees', () => {
    // A legacy row: 1.5 mm tip radius on a 6 mm tool. The body must stay as wide as the `Ø`
    // callout next to it, and the label must say the two numbers disagree.
    const { container } = render(ToolLibraryPreview, {
      detail: ballNose(1.5, 6.0)
    });
    const body = silhouetteOf(container);
    const diameterLine = partOf(container, 'diameter-dimension');

    expect(bodyWidthOf(body)).toBeCloseTo(
      numberOf(diameterLine, 'x2') - numberOf(diameterLine, 'x1'),
      6
    );
    const arcs = arcsOf(body);
    expect(arcs).toHaveLength(1);
    // The tip is still drawn at the tool's own radius: 1.5 mm at the drawing's 12.5 units/mm.
    expect(arcs[0].radius).toBeCloseTo(1.5 * (100 / 8), 3);
    expect(arcs[0].radius).toBeLessThan(bodyWidthOf(body) / 2);
    expect(imageLabel(container)).toContain('not half the cutting diameter');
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
    // Both corners round outward (`sweep` 1). A 0 would carve each corner concave, back into the
    // material, which jsdom cannot show but the flag records.
    const arcs = arcsOf(silhouetteOf(corner.container));
    expect(arcs.map(arc => arc.sweep)).toEqual([1, 1]);
    expect(arcs.map(arc => arc.large)).toEqual([0, 0]);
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
    // It says what is drawn — a straight body — not that a cone is missing its flat.
    expect(imageLabel(noFlat.container)).toContain('drawn as a straight body');
    expect(imageLabel(noFlat.container)).not.toContain('V tip flat');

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
