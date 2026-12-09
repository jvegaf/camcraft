// DS-only fixtures for the Tool library window sheet (041 T5, S10).
// These payloads are shaped like the real Tauri commands (`tool_library_tree`, `tool_detail`,
// `tool_library_save`, `tool_library_create`) and carry realistic PCB-CAM content. They live under
// src/lib/ds/ ONLY so a boundary test can prove product code never imports them.

import type { ToolLibrarySource } from '$lib/components/organisms/ToolLibraryPanel.svelte';
import type { ToolDetail } from '$lib/components/organisms/toolLibrary';

export type ToolRow = {
  id: string;
  number: number | null;
  name: string;
  meta: string;
};

export type ToolGroup = {
  kind: string;
  label: string;
  count: number;
  tools: ToolRow[];
};

export type ToolTree = { schema: string; groups: ToolGroup[] };

export type ToolSaveRequest = {
  id: string;
  name: string;
  number: number | null;
  flutes: number | null;
};

const detail = (
  p: Omit<
    ToolDetail,
    'schema' | 'stepoverPercent' | 'includedAngleDeg' | 'flatDiameterMm'
  > &
    Partial<
      Pick<
        ToolDetail,
        'stepoverPercent' | 'includedAngleDeg' | 'flatDiameterMm'
      >
    >
): ToolDetail => ({
  schema: 'tool-detail@1',
  stepoverPercent: null,
  includedAngleDeg: null,
  flatDiameterMm: null,
  ...p
});

// Realistic PCB-CAM content named by S10. Values: spindle 18000 rpm, feed 800, plunge 200,
// stepover 0.4, flute length 8.0, shank 3.175, overall length 38.0. (Stepdown is an operation
// parameter, not a tool field; it is not part of the tool_detail payload.)
const DETAILS: Record<string, ToolDetail> = {
  'flat-1': detail({
    id: 'flat-1',
    name: 'End mill 0.8 mm',
    kind: 'flat-end-mill',
    kindLabel: 'Flat end mill',
    number: 1,
    diameterMm: 0.8,
    flutes: 2,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: 0.4
  }),
  'flat-2': detail({
    id: 'flat-2',
    name: 'End mill 1.5 mm',
    kind: 'flat-end-mill',
    kindLabel: 'Flat end mill',
    number: 2,
    diameterMm: 1.5,
    flutes: 2,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: 0.4
  }),
  'flat-3': detail({
    id: 'flat-3',
    name: 'End mill 2.0 mm',
    kind: 'flat-end-mill',
    kindLabel: 'Flat end mill',
    number: 3,
    diameterMm: 2.0,
    flutes: 2,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: 0.4
  }),
  'flat-22': detail({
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
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: 0.4
  }),
  'drill-4': detail({
    id: 'drill-4',
    name: 'Drill 0.8 mm',
    kind: 'drill',
    kindLabel: 'Drill',
    number: 4,
    diameterMm: 0.8,
    flutes: 2,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    includedAngleDeg: 118,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: null
  }),
  'drill-5': detail({
    id: 'drill-5',
    name: 'Drill 1.0 mm',
    kind: 'drill',
    kindLabel: 'Drill',
    number: 5,
    diameterMm: 1.0,
    flutes: 2,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    includedAngleDeg: 118,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: null
  }),
  'drill-7': detail({
    id: 'drill-7',
    name: 'Drill 1.2 mm',
    kind: 'drill',
    kindLabel: 'Drill',
    number: 7,
    diameterMm: 1.2,
    flutes: 2,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    includedAngleDeg: 118,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: null
  }),
  'drill-8': detail({
    id: 'drill-8',
    name: 'Drill 1.5 mm',
    kind: 'drill',
    kindLabel: 'Drill',
    number: 8,
    diameterMm: 1.5,
    flutes: 2,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    includedAngleDeg: 118,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: null
  }),
  'drill-9': detail({
    id: 'drill-9',
    name: 'Drill 2.0 mm',
    kind: 'drill',
    kindLabel: 'Drill',
    number: 9,
    diameterMm: 2.0,
    flutes: 2,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    includedAngleDeg: 118,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: null
  }),
  'vbit-6': detail({
    id: 'vbit-6',
    name: 'V-bit 30° 0.1 mm',
    kind: 'v-bit',
    kindLabel: 'V-bit',
    number: 6,
    diameterMm: 0.1,
    flutes: 1,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    includedAngleDeg: 30,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: null
  }),
  'vbit-10': detail({
    id: 'vbit-10',
    name: 'V-bit 60° 0.2 mm',
    kind: 'v-bit',
    kindLabel: 'V-bit',
    number: 10,
    diameterMm: 0.2,
    flutes: 1,
    cutLengthMm: 8.0,
    shankMm: 3.175,
    overallLengthMm: 38.0,
    includedAngleDeg: 60,
    spindleRpm: 18000,
    cutFeedMmPerMin: 800,
    plungeFeedMmPerMin: 200,
    stepoverMm: null
  })
};

const row = (d: ToolDetail): ToolRow => ({
  id: d.id,
  number: d.number,
  name: d.name,
  meta:
    d.kind === 'drill' ? `${d.includedAngleDeg ?? ''}°` : `${d.flutes ?? 0}F`
});

export function toolLibraryFixtureTree(
  groups: ToolGroup[] = [
    {
      kind: 'flat-end-mill',
      label: 'Flat end mill',
      count: 4,
      tools: [
        DETAILS['flat-1'],
        DETAILS['flat-2'],
        DETAILS['flat-3'],
        DETAILS['flat-22']
      ].map(row)
    },
    {
      kind: 'drill',
      label: 'Drill',
      count: 5,
      tools: [
        DETAILS['drill-4'],
        DETAILS['drill-5'],
        DETAILS['drill-7'],
        DETAILS['drill-8'],
        DETAILS['drill-9']
      ].map(row)
    },
    {
      kind: 'v-bit',
      label: 'V-bit',
      count: 2,
      tools: [DETAILS['vbit-6'], DETAILS['vbit-10']].map(row)
    }
  ]
): ToolTree {
  return { schema: 'tool-tree@1', groups };
}

const defaultTree = toolLibraryFixtureTree();

const KIND_ORDER = ['flat-end-mill', 'drill', 'v-bit'] as const;
const KIND_LABEL: Record<string, string> = {
  'flat-end-mill': 'Flat end mill',
  drill: 'Drill',
  'v-bit': 'V-bit'
};

function treeFromStore(
  store: Map<string, ToolDetail>,
  baseGroups: ToolGroup[] = defaultTree.groups
): ToolTree {
  // Start from the base group structure (preserves order/labels) and include every tool in the
  // store that belongs to the group — including ones created after the fixture was built (R2-002).
  const groups: ToolGroup[] = baseGroups.map(g => {
    const tools = Array.from(store.values())
      .filter(d => d.kind === g.kind)
      .map(row);
    // Preserve the original row order for known tools, append newly created ones at the end.
    const knownOrder = new Map(g.tools.map((t, i) => [t.id, i]));
    tools.sort((a, b) => {
      const ai = knownOrder.get(a.id);
      const bi = knownOrder.get(b.id);
      if (ai !== undefined && bi !== undefined) return ai - bi;
      if (ai !== undefined) return -1;
      if (bi !== undefined) return 1;
      return a.id.localeCompare(b.id);
    });
    return { ...g, tools, count: tools.length };
  });
  // Include any kinds present in the store but absent from the base groups (e.g. empty source).
  for (const kind of KIND_ORDER) {
    if (groups.some(g => g.kind === kind)) continue;
    const tools = Array.from(store.values())
      .filter(d => d.kind === kind)
      .map(row);
    if (tools.length > 0) {
      groups.push({
        kind,
        label: KIND_LABEL[kind] ?? kind,
        count: tools.length,
        tools
      });
    }
  }
  return { schema: 'tool-tree@1', groups };
}

/** Builds a fresh source over a copy of the realistic fixture data (mutation stays in-memory). */
export function makeToolLibraryFixtureSource(): ToolLibrarySource {
  const store = new Map<string, ToolDetail>(
    Object.values(DETAILS).map(d => [d.id, { ...d }])
  );
  return {
    async tree() {
      return treeFromStore(store);
    },
    async detail(id: string) {
      return store.get(id) ?? null;
    },
    async save(request: ToolSaveRequest) {
      const current = store.get(request.id);
      if (!current) throw new Error(`unknown tool: ${request.id}`);
      const stored = { ...current, ...request, name: `${request.name}` };
      store.set(request.id, stored);
      return stored;
    },
    async create(request: { name: string }) {
      const created = detail({
        id: 'new-tool',
        name: request.name,
        kind: 'flat-end-mill',
        kindLabel: 'Flat end mill',
        number: 99,
        diameterMm: 1.0,
        flutes: 2,
        cutLengthMm: 8.0,
        shankMm: 3.175,
        overallLengthMm: 38.0,
        spindleRpm: 18000,
        cutFeedMmPerMin: 800,
        plungeFeedMmPerMin: 200,
        stepoverMm: 0.4
      });
      store.set(created.id, created);
      return created;
    }
  };
}

/** Default instance (fresh per module load). Prefer makeToolLibraryFixtureSource() for isolation. */
export const toolLibraryFixtureSource: ToolLibrarySource =
  makeToolLibraryFixtureSource();

/** A source whose reads fail the way the panel already reports (S10: failure shape). */
export function makeFailingToolLibrarySource(
  message: string
): ToolLibrarySource {
  const err = () => Promise.reject(new Error(message));
  return { tree: err, detail: err, save: err, create: err };
}

/** A source over an empty library (S10: empty shape). Owns its store (R3-001). */
export function makeEmptyToolLibrarySource(): ToolLibrarySource {
  const store = new Map<string, ToolDetail>();
  return {
    async tree() {
      // Empty store => no groups, matching the original empty shape.
      if (store.size === 0) return toolLibraryFixtureTree([]);
      return treeFromStore(store, []);
    },
    async detail(id: string) {
      return store.get(id) ?? null;
    },
    async save(request) {
      const current = store.get(request.id);
      if (!current) throw new Error(`unknown tool: ${request.id}`);
      const stored = { ...current, ...request, name: `${request.name}` };
      store.set(request.id, stored);
      return stored;
    },
    async create(request) {
      const created = detail({
        id: 'new-tool',
        name: request.name,
        kind: 'flat-end-mill',
        kindLabel: 'Flat end mill',
        number: 99,
        diameterMm: 1.0,
        flutes: 2,
        cutLengthMm: 8.0,
        shankMm: 3.175,
        overallLengthMm: 38.0,
        spindleRpm: 18000,
        cutFeedMmPerMin: 800,
        plungeFeedMmPerMin: 200,
        stepoverMm: 0.4
      });
      store.set(created.id, created);
      return created;
    }
  };
}

// Realistic machine/operation defaults named by S10 (DS-only metadata; not tool_detail fields).
export const FIXTURE_MACHINE = {
  name: 'Genmitsu PROVerXL 4030',
  controller: 'grbl'
} as const;

export const FIXTURE_OPERATION_DEFAULTS = {
  spindleRpm: 18000,
  feedMmPerMin: 800,
  plungeMmPerMin: 200,
  stepdownMm: 0.2,
  stepoverMm: 0.4,
  fluteLengthMm: 8.0,
  shankMm: 3.175,
  overallLengthMm: 38.0
} as const;

// Named export used by the boundary test to locate the module by path.
export const FIXTURE_MODULE_PATH = 'src/lib/ds/fixtures/toolLibrary.ts';
