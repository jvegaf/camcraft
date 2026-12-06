// Shared mechanism: the one predicate that decides whether developer chrome is drawn at all.
//
// `BoardCanvas.svelte` used to mount its scene/FPS readout for every operator. That readout is
// development chrome, not a status message, so it is only drawn when this predicate is true:
//
//   - the app is running a development build (`import.meta.env.DEV`), or
//   - the page was opened with `?debug=1` in its URL.
//
// One predicate, one rule: a caller that needs to know whether it is showing developer chrome asks
// this function instead of testing the build mode or the query string itself. It reads the URL at
// call time, so a mount reads the query the page was loaded with; it is not a live preference and
// nothing persists it. Scene errors and the loading state are operator information, not developer
// chrome, and must never be gated on this.
export function isDebugView(
  search: string = globalThis.location?.search ?? '',
  devBuild: boolean = import.meta.env.DEV
): boolean {
  return devBuild || new URLSearchParams(search).get('debug') === '1';
}
