import { afterEach, describe, expect, it } from 'vitest';
import { isDebugView } from './debug';

// Shared mechanism contract: a single predicate decides whether developer chrome (the scene/FPS
// readout of `BoardCanvas.svelte`) is drawn at all. It is true in a development build and in any
// build that was opened with `?debug=1`; every other case is the operator's normal view. The
// predicate takes the two inputs explicitly so the non-development branch is testable without
// rebuilding the app, and the defaults are pinned below.
const originalSearch = window.location.search;

const withSearch = (search: string) =>
  window.history.replaceState(null, '', `/${search}`);

describe('isDebugView', () => {
  afterEach(() => withSearch(originalSearch));

  it('is on in a development build even without the query flag', () => {
    expect(isDebugView('', true)).toBe(true);
    expect(isDebugView('?debug=0', true)).toBe(true);
  });

  it('is off in a non-development build without the query flag', () => {
    expect(isDebugView('', false)).toBe(false);
    expect(isDebugView('?debug=0', false)).toBe(false);
    expect(isDebugView('?other=1', false)).toBe(false);
  });

  it('turns on in any build when the URL carries ?debug=1', () => {
    expect(isDebugView('?debug=1', false)).toBe(true);
    expect(isDebugView('?foo=1&debug=1', false)).toBe(true);
  });

  it('reads window.location.search and the build flag by default', () => {
    withSearch('?debug=1');
    expect(isDebugView(undefined, false)).toBe(true);

    withSearch('?debug=1');
    expect(isDebugView()).toBe(true);

    withSearch('');
    expect(isDebugView('', false)).toBe(false);
  });
});
