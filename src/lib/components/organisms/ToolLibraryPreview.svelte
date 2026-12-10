<script lang="ts">
import { css } from 'styled-system/css';
import type { ToolDetail } from './toolLibrary';

// Organism (107 T7, S11) — the `Preview` column of
// `design/camcraft-workbench-v2/05-settings-tool-library.html`: a drawing of the selected tool's
// cutting geometry plus its metadata. Props only: the caller hands over the `tool_detail` payload
// and this organism calls no command, reads no store and writes nothing.
//
// The drawing answers the owner's correction `jn6b7oo5` verbatim: «los 8mm serian en la zona
// amarilla que es la zona de corte de la herramienta, la zona gris es el vastago. ademas si el
// vastago es de 3.175mm y el diametro de corte es 1mm deberia de ser mas estrecha horizontalmente la
// zona amarilla». One units-per-mm scale is derived from the real cut length, and the same scale
// sizes every feature, so the 3.175 mm shank is visibly wider than the 1 mm cutting zone and the
// 8 mm zone is eight times as tall as it is wide. Nothing is hard-coded from the artboard's sample
// tool: the values come from the payload.
//
// The other three corrections are also honoured: `8` is the cutting zone's vertical dimension
// (over the ochre body, never the grey shank), `Ø1` is the cutter's diameter callout, the guide
// lines the owner deleted (`murjejbx`, `4njc681b`, `hojbo985`, `vzripwjo`) are absent, the drawing
// is centred and fills its card (`1f6b1bi3`), and the SVG is capped at its container's width
// (`op02kggo`).
//
// S14 answers the owner's correction `L13` verbatim: «la visualizacion de las v-bit se siguen
// representando como una fresa flat en lugar de tener la forma de una v bit». The cutting zone now
// draws the silhouette its kind declares, from the payload's own numbers: the cone of the V-bit
// *and* of the engraving bit at their included angle and flat (an engraving bit that declares an
// angle *is* a cone), the drill's point at its included angle, the ball-nose's hemisphere at its
// tip radius, the corner-radius end at its corner radius, and the straight body for the mill
// kinds. One scale still sizes every feature, so a 1 mm tool is still smaller than a 6 mm one.
//
// A value the payload does not hold renders as the app's dash (`—`), never an invented one. The
// backend publishes no shape word for the type (T1's handoff), and the only settled `Typical use`
// copy is S11's end-mill sentence; other kinds read the dash rather than borrow a claim about PCB
// work the model never states.
//
// The payload type is the page's shared contract (`./toolLibrary`), the same declaration the panel
// invokes the command with and the detail form reads.
type Props = {
  /** The `tool_detail` command's payload for the selected tool. */
  detail: ToolDetail;
};

let { detail }: Props = $props();

const UNKNOWN = '—';

// Drawing constants, in user units of the SVG's own coordinate system. The cutting zone is always
// 100 units long; that anchor is what turns millimetres into units, and every other real value is
// multiplied by the same factor. The shank's *length* is the only dimension the payload does not
// carry, so it keeps the artboard's 1.2 proportion to the cutting zone rather than inventing a
// measurement.
const CUT_UNITS = 100;
const SHANK_LENGTH_RATIO = 1.2;
const PAD = 6;
const DIM_GAP = 5;
const DIM_ROOM = 7;
const TEXT_UNITS = 5;
const STROKE_UNITS = 0.8;

/** S11's only settled `Typical use` sentence, keyed by the kind the payload publishes. */
const TYPICAL_USE: Record<string, string> = {
  'flat-end-mill': 'contour and isolation on PCB.'
};

type Point = [number, number];

/**
 * The cutting zone's silhouette (S14), built from the numbers the payload publishes rather than
 * from a per-kind picture: a `rect` for the kinds that declare a straight body, a `polygon` for the
 * tapered bodies (`v-bit`, `engraving` and `drill`) whose `points` follow the tool's included angle,
 * a `path` for the rounded ones (`ball-nose` and `corner-radius`) whose arcs carry the tool's tip
 * radius.
 * `label` and `gap` say, in the accessible name, what was drawn and what the payload could not give
 * the drawing — a missing angle or radius is never filled with an invented one.
 */
type Silhouette = {
  bodyShape: 'rect' | 'polygon' | 'path';
  /** The `points` of a tapered body, in drawing units. */
  bodyPoints: string | null;
  /** The `d` of a rounded body, in drawing units. */
  bodyPath: string | null;
  /** What the drawing shows, for the accessible label. */
  label: string;
  /** What the payload could not give the silhouette; `null` when the shape is the tool's own. */
  gap: string | null;
};

type Drawing = {
  viewBox: string;
  silhouette: Silhouette;
  shankX: number;
  shankY: number;
  shankWidth: number;
  shankLength: number;
  cutX: number;
  cutY: number;
  cutWidth: number;
  cutLength: number;
  /** The `8` callout: the cutting zone's real length at the library's precision. */
  cutLabel: string;
  /** The `Ø1` callout: the cutter's real diameter at the library's precision. */
  diameterLabel: string;
  dimX: number;
  dimTop: number;
  dimBottom: number;
  dimTextX: number;
  dimTextY: number;
  diameterDimY: number;
  diameterTextX: number;
  diameterTextY: number;
};

/** A stored number at the library's precision, trimmed of the zeroes a reader does not need. */
function trimmedNumber(value: number): string {
  const text = value.toFixed(3).replace(/0+$/, '').replace(/\.$/, '');
  return text.length > 0 ? text : '0';
}

/**
 * A stored length as the library holds it: up to its three-decimal precision, with the trailing
 * zeroes a reader does not need removed and padded to at least one decimal (`1.0 mm`, `3.175 mm`,
 * `8.0 mm`). Nothing is rounded here — the value is only trimmed and padded for display — and the
 * dash is returned when the library holds no value.
 */
function lengthText(value: number | null): string {
  if (value === null) {
    return UNKNOWN;
  }
  const [whole, fraction = ''] = value.toFixed(3).split('.');
  const trimmed = fraction.replace(/0+$/, '');
  return `${whole}.${trimmed.padEnd(1, '0')}`;
}

/** A positive length from the payload, or `null` when it is absent or unusable. */
function usableLength(value: number | null | undefined): number | null {
  return typeof value === 'number' && Number.isFinite(value) && value > 0
    ? value
    : null;
}

/** An included angle a cone can be drawn from (`0°, 180°`), or `null`. */
function usableAngle(value: number | null | undefined): number | null {
  return typeof value === 'number' && value > 0 && value < 180 ? value : null;
}

/** A drawing unit at the library's precision, so the markup carries numbers, not float noise. */
function unit(value: number): string {
  return trimmedNumber(value);
}

/**
 * The taper a conical body carries: how tall the cone is, and how wide its tip ends up. The cone is
 * needed as tall as the angle demands; a cutting zone shorter than that cones to the zone's bottom,
 * and the tip is whatever width is left there. Nothing is invented: no radius, no angle, no flat.
 *
 * A sharp V (30° on a 6 mm tool needs about 11 mm of cone) is taller than a typical cut length, so
 * it cannot be drawn whole without lying about the cut length. The drawing keeps the true slope and
 * truncates the cone at the zone's bottom instead of widening its angle; `truncated` lets the
 * accessible label say so rather than claim a tip flat the picture does not show.
 */
function taper(
  width: number,
  height: number,
  tanHalfAngle: number,
  tipWidth: number
): { taperHeight: number; tipWidth: number; truncated: boolean } {
  const needed = (width - tipWidth) / (2 * tanHalfAngle);
  if (needed <= height) {
    return { taperHeight: Math.max(0, needed), tipWidth, truncated: false };
  }
  return {
    taperHeight: height,
    tipWidth: Math.max(0, width - 2 * height * tanHalfAngle),
    truncated: true
  };
}

/**
 * The `points` of a tapered body: a straight flank from the top down to the shoulder the cone starts
 * at, then the taper to its tip. A body whose cone starts at the top is just the taper.
 */
function taperedBody(
  x: number,
  width: number,
  top: number,
  height: number,
  taperHeight: number,
  tipWidth: number
): string {
  const bottom = top + height;
  const coneTop = bottom - taperHeight;
  const centerX = x + width / 2;
  const points: Point[] = [
    [x, top],
    [x + width, top],
    [x + width, coneTop]
  ];
  if (tipWidth > 0) {
    points.push([centerX + tipWidth / 2, bottom]);
    points.push([centerX - tipWidth / 2, bottom]);
  } else {
    points.push([centerX, bottom]);
  }
  points.push([x, coneTop]);

  // A vertex the cone's shoulder coincides with is one vertex, not two.
  const unique: Point[] = [];
  for (const point of points) {
    const previous = unique[unique.length - 1];
    if (!previous || previous[0] !== point[0] || previous[1] !== point[1]) {
      unique.push(point);
    }
  }
  const first = unique[0];
  const last = unique[unique.length - 1];
  if (unique.length > 1 && first[0] === last[0] && first[1] === last[1]) {
    unique.pop();
  }
  return unique.map(([px, py]) => `${unit(px)},${unit(py)}`).join(' ');
}

/**
 * The `d` of a ball-nose body: a cylinder at the published diameter that ends in a hemisphere of
 * the tool's tip radius. The body keeps the published diameter even when a stored tip radius says
 * otherwise (a legacy row), so the picture never contradicts the `Ø` callout next to it; a radius
 * narrower than the body steps in to the narrower ball at its own brim.
 */
function ballBody(
  x: number,
  width: number,
  top: number,
  height: number,
  radius: number
): string {
  const bottom = top + height;
  const centerX = x + width / 2;
  const arcTop = bottom - radius;
  if (Math.abs(radius - width / 2) < 1e-9) {
    return [
      `M ${unit(x)} ${unit(top)}`,
      `L ${unit(x + width)} ${unit(top)}`,
      `L ${unit(x + width)} ${unit(arcTop)}`,
      `A ${unit(radius)} ${unit(radius)} 0 0 1 ${unit(x)} ${unit(arcTop)}`,
      'Z'
    ].join(' ');
  }
  return [
    `M ${unit(x)} ${unit(top)}`,
    `L ${unit(x + width)} ${unit(top)}`,
    `L ${unit(x + width)} ${unit(arcTop)}`,
    `L ${unit(centerX + radius)} ${unit(arcTop)}`,
    `A ${unit(radius)} ${unit(radius)} 0 0 1 ${unit(centerX - radius)} ${unit(arcTop)}`,
    `L ${unit(x)} ${unit(arcTop)}`,
    'Z'
  ].join(' ');
}

/**
 * The `d` of the cap a cutting zone shorter than the ball's radius can show. The real sphere is
 * kept — the arc's radius is the tool's own, not the zone's height — and the zone clips it: the
 * cap's chord is the zone's top and its lowest point is the tool tip at the zone bottom. The
 * equator sits above the drawn zone, so the cap stays narrower than the sphere's full diameter.
 */
function clippedBallBody(
  x: number,
  width: number,
  top: number,
  height: number,
  radius: number
): string {
  const centerX = x + width / 2;
  const halfWidth = Math.sqrt(
    Math.max(0, radius * radius - (radius - height) * (radius - height))
  );
  return [
    `M ${unit(centerX + halfWidth)} ${unit(top)}`,
    `A ${unit(radius)} ${unit(radius)} 0 0 1 ${unit(centerX - halfWidth)} ${unit(top)}`,
    'Z'
  ].join(' ');
}

/** The `d` of a square end with its two bottom corners rounded at the tool's tip radius. */
function radiusedBody(
  x: number,
  width: number,
  top: number,
  height: number,
  radius: number
): string {
  const bottom = top + height;
  const right = x + width;
  return [
    `M ${unit(x)} ${unit(top)}`,
    `L ${unit(right)} ${unit(top)}`,
    `L ${unit(right)} ${unit(bottom - radius)}`,
    `A ${unit(radius)} ${unit(radius)} 0 0 1 ${unit(right - radius)} ${unit(bottom)}`,
    `L ${unit(x + radius)} ${unit(bottom)}`,
    `A ${unit(radius)} ${unit(radius)} 0 0 1 ${unit(x)} ${unit(bottom - radius)}`,
    'Z'
  ].join(' ');
}

/**
 * The silhouette the payload's kind and geometry declare.
 *
 * `v-bit` and `engraving` are a cone at their own included angle ending in their own flat — an
 * engraving bit that declares an angle is a cone, exactly like a V-bit; `drill` is a point at its
 * own included angle; `ball-nose` is a body at the published diameter ending in a hemisphere at its
 * tip radius (half the published diameter when the payload holds no radius, which is what a
 * ball-nose *is*). A ball taller than the cut keeps its real radius and the zone clips it to the
 * cap it can show, with that and any disagreement between the radius and the diameter disclosed;
 * `corner-radius` is a square end with the radius the tool carries;
 * `flat-end-mill` and `isolation-mill` keep the straight body. A kind whose needed dimension is
 * absent falls back to the straight body and says why in the accessible label instead of drawing a
 * fabricated angle, flat or radius.
 */
function silhouetteOf(
  detail: ToolDetail,
  cutX: number,
  cutY: number,
  cutWidth: number,
  unitsPerMm: number
): Silhouette {
  const height = CUT_UNITS;
  const straight = (gap: string | null = null): Silhouette => ({
    bodyShape: 'rect',
    bodyPoints: null,
    bodyPath: null,
    label: 'straight body at the real diameter and cut length',
    gap
  });

  if (detail.kind === 'v-bit' || detail.kind === 'engraving') {
    // One cone for both kinds (S14): an engraving bit with an included angle is a V-bit with a
    // different label, so it is drawn with the same geometry and the same truncation disclosure.
    const isV = detail.kind === 'v-bit';
    const shape = isV ? 'V tip' : 'engraving cone';
    const angle = usableAngle(detail.includedAngleDeg);
    if (angle === null) {
      return straight(
        `the library holds no included angle, so the ${shape} is drawn as a straight body`
      );
    }
    const flat = usableLength(detail.flatDiameterMm);
    const diameter = detail.diameterMm;
    if (flat === null || diameter === null || flat >= diameter) {
      return straight(
        flat === null
          ? `the library holds no flat diameter, so the ${shape} is drawn as a straight body`
          : `the published flat diameter is not smaller than the cutting diameter, so the ${shape} is drawn as a straight body`
      );
    }
    const taperOf = taper(
      cutWidth,
      height,
      Math.tan((angle * Math.PI) / 360),
      flat * unitsPerMm
    );
    const noun = isV ? 'conical V tip' : 'conical engraving tip';
    return {
      bodyShape: 'polygon',
      bodyPoints: taperedBody(
        cutX,
        cutWidth,
        cutY,
        height,
        taperOf.taperHeight,
        taperOf.tipWidth
      ),
      bodyPath: null,
      label: taperOf.truncated
        ? `${noun} drawn from the ${unit(angle)}° included angle, with a published ${lengthText(flat)} mm tip flat, truncated at the cutting zone because the cone is taller than the cut length`
        : `${noun} drawn from the ${unit(angle)}° included angle and the ${lengthText(flat)} mm tip flat`,
      gap: null
    };
  }

  if (detail.kind === 'drill') {
    const angle = usableAngle(detail.includedAngleDeg);
    if (angle === null) {
      return straight(
        'the library holds no included angle, so the point is not drawn'
      );
    }
    const taperOf = taper(
      cutWidth,
      height,
      Math.tan((angle * Math.PI) / 360),
      0
    );
    return {
      bodyShape: 'polygon',
      bodyPoints: taperedBody(
        cutX,
        cutWidth,
        cutY,
        height,
        taperOf.taperHeight,
        taperOf.tipWidth
      ),
      bodyPath: null,
      label: taperOf.truncated
        ? `tip drawn from the ${unit(angle)}° included angle, truncated at the cutting zone because the point is taller than the cut length`
        : `pointed tip drawn from the ${unit(angle)}° included angle`,
      gap: null
    };
  }

  if (detail.kind === 'ball-nose') {
    const diameter = detail.diameterMm;
    if (diameter === null) {
      return straight();
    }
    const half = diameter / 2;
    const published = usableLength(detail.tipRadiusMm);
    const radiusMm = published === null || published > half ? half : published;
    const radiusUnits = radiusMm * unitsPerMm;
    // A ball taller than the cutting zone is not a smaller ball: its real radius is kept and the
    // zone clips it to the cap the cutting zone can show. An exact fit is a whole hemisphere, not
    // a clipped one, so the comparison carries the same 1e-9 tolerance the drawing uses elsewhere.
    const clipped = radiusUnits - height > 1e-9;
    const bodyPath = clipped
      ? clippedBallBody(cutX, cutWidth, cutY, height, radiusUnits)
      : ballBody(cutX, cutWidth, cutY, height, radiusUnits);
    // The body stays the published diameter, so the picture and the `Ø` callout always agree; only
    // the tip follows the tool's own radius. A radius that disagrees with the diameter and a ball
    // clipped by the zone are independent facts — a legacy row can hold both — so each applicable
    // one is disclosed instead of the first the chain happens to match.
    const clipping = clipped
      ? 'the ball is taller than the cutting zone, so it is clipped to the cap the zone shows'
      : null;
    const radiusDisclosure =
      published === null
        ? clipped
          ? 'the library holds no tip radius, so the drawing uses half the published diameter'
          : 'the library holds no tip radius, so the ball is drawn at half the published diameter'
        : published > half
          ? clipped
            ? `the published tip radius of ${lengthText(published)} mm exceeds half the cutting diameter, so the drawing uses half the diameter`
            : `the published tip radius of ${lengthText(published)} mm exceeds half the cutting diameter, so the ball is drawn at half the diameter`
          : published < half
            ? clipped
              ? `the published tip radius of ${lengthText(published)} mm is not half the cutting diameter, so the body keeps the published diameter`
              : `the published tip radius of ${lengthText(published)} mm is not half the cutting diameter, so the body is drawn at the published diameter and the tip at its published radius`
            : null;
    const gap =
      radiusDisclosure === null
        ? clipping
        : clipping === null
          ? radiusDisclosure
          : `${radiusDisclosure}; ${clipping}`;
    return {
      bodyShape: 'path',
      bodyPoints: null,
      bodyPath,
      // The label names the radius the drawing actually carries: a clipped ball keeps the sphere's
      // own radius and the zone clips the shape, so it is not a different, smaller ball.
      label: `rounded tip of radius ${lengthText(radiusMm)} mm`,
      gap
    };
  }

  if (detail.kind === 'corner-radius') {
    const published = usableLength(detail.tipRadiusMm);
    if (published === null) {
      return straight(
        'the library holds no tip radius, so the corners are drawn square'
      );
    }
    const radius = Math.min(published * unitsPerMm, cutWidth / 2, height);
    return {
      bodyShape: 'path',
      bodyPoints: null,
      bodyPath: radiusedBody(cutX, cutWidth, cutY, height, radius),
      label: `square end with a ${lengthText(published)} mm corner radius`,
      gap:
        radius < published * unitsPerMm
          ? 'the published tip radius is larger than the cutting zone can show, so the corners are drawn at the largest radius the zone holds'
          : null
    };
  }

  return straight();
}

const drawing = $derived.by((): Drawing | null => {
  const diameter = detail.diameterMm;
  const shank = detail.shankMm;
  const cut = detail.cutLengthMm;
  if (
    diameter === null ||
    shank === null ||
    cut === null ||
    diameter <= 0 ||
    shank <= 0 ||
    cut <= 0
  ) {
    return null;
  }

  // One scale for the whole drawing: the cutting zone's real length is 100 units long, so a real
  // millimetre is `unitsPerMm` units everywhere.
  const unitsPerMm = CUT_UNITS / cut;
  const shankWidth = shank * unitsPerMm;
  const cutWidth = diameter * unitsPerMm;
  const maxWidth = Math.max(shankWidth, cutWidth);
  const shankLength = CUT_UNITS * SHANK_LENGTH_RATIO;

  const centerX = PAD + maxWidth / 2;
  const shankY = PAD;
  const cutY = shankY + shankLength;

  const dimX = PAD + maxWidth + DIM_GAP;
  const dimTop = cutY;
  const dimBottom = cutY + CUT_UNITS;
  const diameterDimY = dimBottom + DIM_GAP;
  const diameterTextY = diameterDimY + DIM_ROOM + TEXT_UNITS;
  const viewW = dimX + DIM_ROOM + PAD;
  const viewH = diameterTextY + PAD;

  return {
    viewBox: `0 0 ${viewW} ${viewH}`,
    // S14: the silhouette is the kind's own geometry at this drawing's one scale.
    silhouette: silhouetteOf(
      detail,
      centerX - cutWidth / 2,
      cutY,
      cutWidth,
      unitsPerMm
    ),
    shankX: centerX - shankWidth / 2,
    shankY,
    shankWidth,
    shankLength,
    cutX: centerX - cutWidth / 2,
    cutY,
    cutWidth,
    cutLength: CUT_UNITS,
    cutLabel: trimmedNumber(cut),
    diameterLabel: `Ø${trimmedNumber(diameter)}`,
    dimX,
    dimTop,
    dimBottom,
    dimTextX: dimX + DIM_ROOM,
    dimTextY: cutY + CUT_UNITS / 2,
    diameterDimY,
    diameterTextX: centerX,
    diameterTextY
  };
});

const typicalUse = (kind: string): string => TYPICAL_USE[kind] ?? UNKNOWN;

/**
 * The drawing's accessible name. A straight body keeps the artboard's own sentence; a shaped tip
 * names the shape it draws, and anything the payload could not give the silhouette is said here
 * rather than hidden behind an exact-looking picture.
 */
const drawingLabel = $derived.by((): string => {
  const base = `Zoomed view of the selected ${detail.kindLabel.toLowerCase()} cutting zone`;
  if (drawing === null) {
    return base;
  }
  if (
    drawing.silhouette.bodyShape === 'rect' &&
    drawing.silhouette.gap === null
  ) {
    return base;
  }
  const gap =
    drawing.silhouette.gap === null ? '' : ` — ${drawing.silhouette.gap}`;
  return `${base}: ${drawing.silhouette.label}${gap}`;
});

const root = css({
  display: 'flex',
  flexDirection: 'column',
  gap: '12px',
  minW: '0',
  maxW: '100%'
});
// The artboard's `.preview-card`: the drawing's surface, centred and clipped to its column.
const card = css({
  flex: '1',
  display: 'flex',
  alignItems: 'center',
  justifyContent: 'center',
  minH: '190px',
  minW: '0',
  maxW: '100%',
  p: '12px',
  overflow: 'hidden',
  bg: 'canvas',
  borderWidth: '1px',
  borderStyle: 'solid',
  borderColor: 'hairline',
  borderRadius: 'overlay'
});
// `op02kggo`: never wider than the container, and the height follows the proportional viewBox.
const svg = css({
  display: 'block',
  w: '100%',
  h: 'auto',
  maxW: '100%',
  maxH: '100%'
});
// `jn6b7oo5`: the shank is the grey body; the cutting zone is the ochre cutter.
const shankShape = css({ fill: 'textOff', stroke: 'text' });
const cuttingShape = css({ fill: 'cut', stroke: 'cut' });
// The dimension lines are the app's accent, not a lit guide line.
const dimension = css({ stroke: 'sel', fill: 'none' });
const dimensionText = css({ fill: 'sel' });
const previewMeta = css({
  fontSize: '11px',
  lineHeight: '1.6',
  color: 'textDim',
  minW: '0'
});
const metaRow = css({ minW: '0', overflowWrap: 'anywhere' });
const metaLabel = css({ fontWeight: '500', color: 'text' });
</script>

<section class={root} aria-label="Preview">
  <div class={card} data-preview-card>
    {#if drawing}
      <svg
        class={svg}
        viewBox={drawing.viewBox}
        role="img"
        aria-label={drawingLabel}
      >
        <!-- Grey shank: the real shank diameter at the drawing's one scale. -->
        <rect
          data-part="shank"
          class={shankShape}
          x={drawing.shankX}
          y={drawing.shankY}
          width={drawing.shankWidth}
          height={drawing.shankLength}
          stroke-width={STROKE_UNITS}
        />
        <!-- Ochre cutting zone: the real diameter wide, the real cut length long, and shaped as
             the tool's kind and geometry declare (S14). -->
        {#if drawing.silhouette.bodyShape === 'rect'}
          <rect
            data-part="cutting-zone"
            class={cuttingShape}
            x={drawing.cutX}
            y={drawing.cutY}
            width={drawing.cutWidth}
            height={drawing.cutLength}
            stroke-width={STROKE_UNITS}
          />
        {:else if drawing.silhouette.bodyShape === 'polygon'}
          <polygon
            data-part="cutting-zone"
            class={cuttingShape}
            points={drawing.silhouette.bodyPoints}
            stroke-width={STROKE_UNITS}
          />
        {:else}
          <path
            data-part="cutting-zone"
            class={cuttingShape}
            d={drawing.silhouette.bodyPath}
            stroke-width={STROKE_UNITS}
          />
        {/if}
        <!-- The `8` callout, over the ochre cutting zone and clear of the shank. -->
        <g class={dimension} stroke-width={STROKE_UNITS}>
          <line
            data-part="cut-dimension"
            x1={drawing.dimX}
            y1={drawing.dimTop}
            x2={drawing.dimX}
            y2={drawing.dimBottom}
          />
          <line
            x1={drawing.dimX - 2}
            y1={drawing.dimTop}
            x2={drawing.dimX + 2}
            y2={drawing.dimTop}
          />
          <line
            x1={drawing.dimX - 2}
            y1={drawing.dimBottom}
            x2={drawing.dimX + 2}
            y2={drawing.dimBottom}
          />
        </g>
        <text
          class={dimensionText}
          x={drawing.dimTextX}
          y={drawing.dimTextY}
          font-size={TEXT_UNITS}
          font-family="ui-monospace, SFMono-Regular, Menlo, monospace"
          text-anchor="middle"
          transform={`rotate(-90 ${drawing.dimTextX} ${drawing.dimTextY})`}
        >
          {drawing.cutLabel}
        </text>
        <!-- The `Ø1` callout, under the cutting edge. -->
        <g class={dimension} stroke-width={STROKE_UNITS}>
          <line
            data-part="diameter-dimension"
            x1={drawing.cutX}
            y1={drawing.diameterDimY}
            x2={drawing.cutX + drawing.cutWidth}
            y2={drawing.diameterDimY}
          />
          <line
            x1={drawing.cutX}
            y1={drawing.diameterDimY - 2}
            x2={drawing.cutX}
            y2={drawing.diameterDimY + 2}
          />
          <line
            x1={drawing.cutX + drawing.cutWidth}
            y1={drawing.diameterDimY - 2}
            x2={drawing.cutX + drawing.cutWidth}
            y2={drawing.diameterDimY + 2}
          />
        </g>
        <text
          class={dimensionText}
          x={drawing.diameterTextX}
          y={drawing.diameterTextY}
          font-size={TEXT_UNITS}
          font-family="ui-monospace, SFMono-Regular, Menlo, monospace"
          text-anchor="middle"
        >
          {drawing.diameterLabel}
        </text>
      </svg>
    {:else}
      <p class={previewMeta} data-preview-fallback>{UNKNOWN}</p>
    {/if}
  </div>

  <div class={previewMeta}>
    <div class={metaRow} data-meta="type">
      <span class={metaLabel}>Type:</span>
      <!-- The backend publishes no shape word, so the type is the kind plus the dash. -->
      {detail.kindLabel} · {UNKNOWN}
    </div>
    <div class={metaRow} data-meta="diameter">
      <span class={metaLabel}>Diameter:</span>
      {lengthText(detail.diameterMm)} mm
    </div>
    <div class={metaRow} data-meta="shank">
      <span class={metaLabel}>Shank:</span>
      {lengthText(detail.shankMm)} mm
    </div>
    <div class={metaRow} data-meta="cut">
      <span class={metaLabel}>Cut:</span>
      {lengthText(detail.cutLengthMm)} mm
    </div>
    <div class={metaRow} data-meta="typical-use">
      <span class={metaLabel}>Typical use:</span>
      {typicalUse(detail.kind)}
    </div>
  </div>
</section>
