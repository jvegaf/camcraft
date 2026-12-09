import { describe, expect, it } from 'vitest';
import {
  makeEmptyToolLibrarySource,
  makeFailingToolLibrarySource,
  toolLibraryFixtureSource,
  toolLibraryFixtureTree
} from './toolLibrary';

// DS-only fixture contract (041 T5, S10): realistic PCB-CAM data shaped like the real Tauri
// commands, including the failure and empty shapes the panel already handles. The fixture lives
// under src/lib/ds/ so the boundary test can prove product code never imports it.
describe('tool library DS fixtures', () => {
  it('exposes a tree shaped like tool_library_tree with realistic PCB-CAM groups', async () => {
    const tree = await toolLibraryFixtureSource.tree();
    expect(tree.schema).toBe('tool-tree@1');
    const labels = tree.groups.map(g => g.label);
    expect(labels).toEqual(['Flat end mill', 'Drill', 'V-bit']);
    const rows = tree.groups.flatMap(g => g.tools);
    const numbers = rows.map(r => r.number).sort((a, b) => (a ?? 0) - (b ?? 0));
    // S10 names the realistic content: End mills T1,T2,T3,T22; Drills T4,T5,T7,T8,T9; V-bits T6,T10.
    expect(numbers).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 22]);
    expect(rows.some(r => r.name.includes('1.0'))).toBe(true);
    expect(tree.groups.reduce((s, g) => s + g.count, 0)).toBe(rows.length);
  });

  it('returns tool_detail records with the realistic S10 values', async () => {
    const detail = await toolLibraryFixtureSource.detail('flat-22');
    expect(detail).not.toBeNull();
    expect(detail?.id).toBe('flat-22');
    expect(detail?.name).toBe('End mill 1.0 mm');
    expect(detail?.kindLabel).toBe('Flat end mill');
    expect(detail?.number).toBe(22);
    expect(detail?.diameterMm).toBe(1.0);
    expect(detail?.flutes).toBe(1);
    expect(detail?.cutLengthMm).toBe(8.0);
    expect(detail?.shankMm).toBe(3.175);
    expect(detail?.overallLengthMm).toBe(38.0);
    expect(detail?.spindleRpm).toBe(18000);
    expect(detail?.cutFeedMmPerMin).toBe(800);
    expect(detail?.plungeFeedMmPerMin).toBe(200);
    expect(detail?.stepoverMm).toBe(0.4);
    // stepdown 0.2 is an operation parameter, not a tool_detail field, so not part of this payload.
  });

  it('covers drill and v-bit kinds with the named S10 tools', async () => {
    const tree = await toolLibraryFixtureSource.tree();
    const drills = tree.groups.find(g => g.kind === 'drill');
    const vbits = tree.groups.find(g => g.kind === 'v-bit');
    expect(
      drills?.tools.map(t => t.number).sort((a, b) => (a ?? 0) - (b ?? 0))
    ).toEqual([4, 5, 7, 8, 9]);
    expect(
      vbits?.tools.map(t => t.number).sort((a, b) => (a ?? 0) - (b ?? 0))
    ).toEqual([6, 10]);
    const v6 = await toolLibraryFixtureSource.detail('vbit-6');
    expect(v6?.kind).toBe('v-bit');
    expect(v6?.includedAngleDeg).toBe(30);
  });

  it('includes the named machine/operation defaults as DS-only fixture metadata (S10)', async () => {
    const { FIXTURE_MACHINE, FIXTURE_OPERATION_DEFAULTS } = await import(
      './toolLibrary'
    );
    expect(FIXTURE_MACHINE).toEqual({
      name: 'Genmitsu PROVerXL 4030',
      controller: 'grbl'
    });
    expect(FIXTURE_OPERATION_DEFAULTS.stepdownMm).toBe(0.2);
    expect(FIXTURE_OPERATION_DEFAULTS.stepoverMm).toBe(0.4);
    expect(FIXTURE_OPERATION_DEFAULTS.spindleRpm).toBe(18000);
    expect(FIXTURE_OPERATION_DEFAULTS.feedMmPerMin).toBe(800);
    expect(FIXTURE_OPERATION_DEFAULTS.plungeMmPerMin).toBe(200);
  });

  it('exposes failure and empty shapes the panel already handles', async () => {
    const emptyTree = toolLibraryFixtureTree([]);
    expect(emptyTree.groups).toEqual([]);
    // missing detail returns null like the real command.
    const missing = await toolLibraryFixtureSource.detail('missing');
    expect(missing).toBeNull();

    const boom = await makeFailingToolLibrarySource(
      'tool_library_unreadable: locked'
    )
      .tree()
      .then(
        () => null,
        (e: unknown) => e
      );
    expect(String(boom)).toContain('tool_library_unreadable');

    const empty = makeEmptyToolLibrarySource();
    const emptyLoaded = await empty.tree();
    expect(emptyLoaded.groups).toEqual([]);
  });
});
