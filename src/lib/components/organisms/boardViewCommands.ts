import { setStatus } from '../workbench/workbench.svelte';
import { parseJumpTarget } from './boardView';

// The three view commands of the ribbon `View` tab (145 T1, S1 + S2 + S3): fit the board, zoom one
// fixed step in or out, and centre the canvas on a typed coordinate.
//
// The commands are thin on purpose. The transform belongs to the mounted `BoardCanvas`, which owns
// the payload, the viewport size and the drawing, so the canvas registers the operations a command
// needs while it is on screen. With no board open there is nothing to register and every command
// answers `false`, which is the refusal the ribbon reports instead of moving a view that is not
// there.

/**
 * The frame the canvas draws with: the transform plus the viewport it was fitted into, in CSS
 * pixels. Published here so a command's result is readable view state — where the board landed —
 * instead of a canvas internal; `null` means no view is showing a board.
 */
export type BoardViewFrame = {
  /** Pixels per millimetre, the same on both axes. */
  scale: number;
  offsetX: number;
  offsetY: number;
  width: number;
  height: number;
};

/** One board point, in millimetres. */
export type BoardViewSurface = {
  /** Fit the board the canvas is showing. `false` when no board is loaded. */
  fitToBoard(): boolean;
  /** One fixed zoom step, around the centre of the canvas. `false` when there is no view. */
  zoomByStep(direction: 'in' | 'out'): boolean;
  /** Put a board point at the centre of the canvas without touching the scale. */
  centreOnPoint(xMm: number, yMm: number): boolean;
  /**
   * The canvas's own pixels as a PNG data URL — the frame on screen at the moment of the call — or
   * `null` when there is no view to capture (148 T1, S2).
   */
  capturePng(): string | null;
};

let surface: BoardViewSurface | null = null;
let frame: BoardViewFrame | null = null;

/** Called by `BoardCanvas` on mount, and with `null` when it unmounts. */
export function registerBoardViewSurface(next: BoardViewSurface | null) {
  surface = next;
}

/** The frame `BoardCanvas` is drawing with, as published after every fit, zoom and jump. */
export function boardViewFrame(): BoardViewFrame | null {
  return frame;
}

/** Called by `BoardCanvas` with the transform it draws with (145 T1). */
export function setBoardViewFrame(next: BoardViewFrame | null) {
  frame = next;
}

/**
 * 148 T1 (S2 · G-EXP-03): the canvas's own pixels as the PNG the webview encoded, base64 as
 * `toDataURL` spells it after its prefix.
 *
 * The string crosses the IPC boundary as it is: the webview already holds these characters and
 * the host decodes them once. The old hop decoded them here into an array of numbers, a decimal
 * number and a comma per byte allocated on the UI thread (DEBT-009); base64 is 4/3 characters per
 * byte and nothing is allocated beyond the string the encoder already produced. `null` when there
 * is no view to capture, which is the same state the ribbon disables the command for.
 */
export function captureViewPng(): string | null {
  const dataUrl = surface?.capturePng() ?? null;
  if (!dataUrl?.startsWith(PNG_DATA_URL_PREFIX)) return null;
  return dataUrl.slice(PNG_DATA_URL_PREFIX.length);
}

/** The prefix the canvas's own PNG encoder puts on its data URLs. */
const PNG_DATA_URL_PREFIX = 'data:image/png;base64,';

/** 145 S1: `Zoom fit`, the board's own extent inside the canvas. */
export function fitBoardView(): boolean {
  return surface?.fitToBoard() ?? false;
}

/** 145 S2: `Zoom in` / `Zoom out`, one fixed step per press. */
export function zoomBoardView(direction: 'in' | 'out'): boolean {
  return surface?.zoomByStep(direction) ?? false;
}

/**
 * 145 S3: `Jump to location`. The typed coordinate is centred with the scale untouched.
 *
 * A value that is not two numbers is refused before the view is touched: the refused text never
 * reaches the canvas, so a typo cannot move the drawing by a guessed amount. The refusal is an
 * operator-facing sentence on the status line, the same channel every other command reports on.
 */
export function jumpBoardView(text: string): boolean {
  const target = parseJumpTarget(text);
  if (!target) {
    setStatus('Error: expected a coordinate like (30, 40)', 'error');
    return false;
  }
  if (!surface?.centreOnPoint(target.x, target.y)) {
    setStatus('Error: no board is open to centre on', 'error');
    return false;
  }
  return true;
}
