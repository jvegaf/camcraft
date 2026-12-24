<script lang="ts">
import { css, cx } from 'styled-system/css';
import { input as inputRecipe } from 'styled-system/recipes';
import { onMount } from 'svelte';
import { Button, Select } from '../atoms';
import { FloatCard, PanelSection } from '../molecules';
import type { CamOperation } from '../workbench/workbench.svelte';
import {
  addToolpath,
  deleteToolpath,
  normalizeCommandRefusal,
  renameToolpath,
  retoolToolpath,
  setToolpathOperation,
  toolpathIdFor,
  workbenchState
} from '../workbench/workbench.svelte';

// Organism (095 T4, S5 + S7 / 129 T4, S4 + S6) — the Inspector of
// `design/camcraft-workbench-v2/02-floating-studio.html` (`.float.inspector`) as an *operation*
// inspector: «Operación» (Tipo, Herramienta, Z cut, Feed plunge, Spindle, Hits, Tiempo) plus a
// «Toolpath» block that edits it and the «Estado» block, with the artboard's exact labels.
//
// The subject is `CamOperationDto` (`src-tauri/src/lib.rs:273-296`), which the five authoring
// commands and `cam_operations` all answer. Every value the payload does not carry is `null` and
// renders as an em dash — never as a zero, never as the artboard's sample numbers.
//
// What this panel may edit is what the IPC publishes whole:
//
// - the name (`toolpath_set_name { toolpathId, name }`) and the bound tool
//   (`toolpath_set_tool { toolpathId, toolId, toolNumber }`), whose whole input the payload and
//   `tool_library_tree` carry;
// - the operation's own parameters. `cam-operations@2` publishes the operation object verbatim, in
//   the same serde shape `toolpath_set_operation` accepts, so the form renders the fields of its
//   variant and sends the same object back with the edited fields. Nothing is flattened and no
//   field name is re-spelled.
//
// That shape is restated in `AUTHORABLE_OPERATIONS` below, because the frontend cannot import the
// Rust model. The coupling is therefore checked at runtime instead of assumed: when the published
// object carries a variant, a field or an enum value the table does not describe, the panel names
// it and refuses to save (see `contractDrift`). A table that drifts silently would build an
// operation object the backend never described, or hide one it can author.
//
// Creation is where "no invented values" bites (129 T4): a new toolpath has no parameters until the
// operator supplies them, so every field starts unset and a submit with one missing is refused,
// naming it. No depth, overlap or feed is prefilled and no enum is preselected.
//
// Every answer is rendered, not assumed: after a mutation the list the command returned replaces the
// panel's state, and a refusal (`{ code, message }`) is shown as the crate wrote it while the list
// stays as it was.
const UNKNOWN = '—';

const panelPos = css({
  top: 'calc(var(--ribbon-h) + 16px)',
  right: '16px',
  w: '324px',
  maxH: 'calc(100% - var(--ribbon-h) - 66px)'
});
const field = css({ display: 'grid', gap: '4px', mb: '10px' });
const fieldLabel = css({
  textStyle: 'small',
  color: 'textDim',
  px: '1px'
});
const fieldValue = css({
  h: '30px',
  px: '10px',
  display: 'flex',
  alignItems: 'center',
  justifyContent: 'space-between',
  gap: '8px',
  borderRadius: 'control',
  background: 'app',
  border: '1px solid',
  borderColor: 'border',
  textStyle: 'small',
  color: 'text'
});
const unit = css({
  flex: 'none',
  textStyle: 'mono',
  color: 'textOff'
});
const kv = css({
  display: 'grid',
  gridTemplateColumns: '1fr auto',
  gap: '6px 12px',
  m: '0',
  pt: '10px',
  borderTop: '1px solid',
  borderColor: 'hairline',
  textStyle: 'small',
  '& dt': { color: 'textDim' },
  '& dd': { m: '0', textStyle: 'mono', color: 'text' }
});
const empty = css({
  px: '8px',
  py: '6px',
  textStyle: 'small',
  lineHeight: '1.45',
  color: 'textOff'
});
const stateCard = css({
  p: '10px',
  borderRadius: 'panel',
  border: '1px solid',
  textStyle: 'small',
  lineHeight: '1.45',
  color: 'text'
});
const stateOk = css({ background: 'ok/8', borderColor: 'ok/22' });
const stateError = css({ background: 'danger/8', borderColor: 'danger/22' });
const stateInfo = css({
  background: 'raised',
  borderColor: 'hairline',
  color: 'textDim'
});
const inputBox = css({
  h: '30px',
  px: '10px',
  py: '0',
  bg: 'panel',
  borderColor: 'border',
  textStyle: 'small',
  minW: '0'
});
const inputClass = cx(inputRecipe(), inputBox);
const actions = css({
  display: 'flex',
  alignItems: 'center',
  gap: '8px',
  mt: '2px'
});
const note = css({
  m: '0 0 10px',
  textStyle: 'small',
  lineHeight: '1.45',
  color: 'textOff'
});
const paramRow = css({ display: 'flex', alignItems: 'center', gap: '6px' });
const tabRow = css({
  display: 'grid',
  gridTemplateColumns: 'repeat(3, 1fr) auto',
  gap: '4px',
  alignItems: 'center',
  mb: '6px'
});
const entryLine = css({ display: 'flex', gap: '8px', lineHeight: '1.6' });
const entryKey = css({ color: 'textOff', minW: '84px', flex: '0 0 auto' });
const entryValue = css({ color: 'text', minW: '0', wordBreak: 'break-word' });
const missingNote = css({
  m: '0 0 10px',
  p: '8px 10px',
  borderRadius: 'control',
  border: '1px solid',
  borderColor: 'danger/22',
  background: 'danger/8',
  textStyle: 'small',
  lineHeight: '1.45',
  color: 'text'
});

/** A form value: the raw string the operator typed or picked. Empty means "not supplied". */
type FormValues = Record<string, string>;

type TabMode = '' | 'none' | 'rows';

type TabDraft = { position: string; width: string; height: string };

type ParamKind = 'integer' | 'decimal' | 'length' | 'boolean' | 'enum' | 'tabs';

type ParamField = {
  /** The key in the model's own serde object; never a UI spelling. */
  key: string;
  label: string;
  kind: ParamKind;
  /** An optional field allows a blank instead of blocking the form. */
  optional?: boolean;
  /** A serde-defaulted field omits its key when blank (it cannot receive `null`). */
  omitWhenBlank?: boolean;
  unit?: string;
  choices?: { value: string; label: string }[];
  rows?: { key: keyof TabDraft; label: string; kind: 'decimal' | 'length' }[];
};

type OperationSchema = {
  kind: string;
  label: string;
  fields: ParamField[];
  /**
   * Model-required fields this form deliberately does not offer, fixed to the one value generation
   * accepts. A published object carrying a different value is reported as drift rather than
   * silently rewritten to the fixed one.
   */
  fixed?: Record<string, unknown>;
};

const DIRECTION_CHOICES = [
  { value: 'climb', label: 'Climb' },
  { value: 'conventional', label: 'Conventional' }
];

/**
 * The operation variants this panel has a form for, with the model's own field names.
 *
 * Four variants: `isolation`, `non_copper_clear` (154 T4, S2, gap B1 — the FlatCAM clearing flow),
 * `cutout` and `drilling`. `paint` and `panelize` have no authoring strategy at all, so
 * `cam_app::authoring` refuses them with its own reasons. Which of these a layer offers is not this
 * table's decision: `cam_context` publishes the operations the layer carries and the creation
 * selector offers the intersection — the payload decides enabling, this table decides what the
 * panel can render.
 */
const AUTHORABLE_OPERATIONS: OperationSchema[] = [
  {
    kind: 'isolation',
    label: 'Isolation',
    fields: [
      { key: 'passes', label: 'Passes', kind: 'integer' },
      { key: 'overlap', label: 'Overlap', kind: 'decimal' },
      {
        key: 'direction',
        label: 'Direction',
        kind: 'enum',
        choices: DIRECTION_CHOICES
      },
      {
        key: 'isolation_kind',
        label: 'Isolation kind',
        kind: 'enum',
        choices: [
          { value: 'exterior', label: 'Exterior' },
          { value: 'interior', label: 'Interior' },
          { value: 'full', label: 'Full' }
        ]
      },
      { key: 'cut_depth', label: 'Cut depth', kind: 'length', unit: 'mm' },
      { key: 'keep_pours', label: 'Keep pours', kind: 'boolean' }
    ]
  },
  {
    kind: 'non_copper_clear',
    label: 'Non-copper clear',
    fields: [
      { key: 'overlap', label: 'Overlap', kind: 'decimal' },
      { key: 'margin', label: 'Margin', kind: 'length', unit: 'mm' },
      {
        key: 'method',
        label: 'Method',
        kind: 'enum',
        choices: [
          { value: 'standard', label: 'Standard' },
          { value: 'seed', label: 'Seed' },
          { value: 'lines', label: 'Lines' }
        ]
      },
      { key: 'connect', label: 'Connect', kind: 'boolean' },
      { key: 'contour', label: 'Contour', kind: 'boolean' },
      {
        key: 'copper_offset',
        label: 'Copper offset',
        kind: 'length',
        unit: 'mm',
        optional: true
      },
      {
        key: 'direction',
        label: 'Direction',
        kind: 'enum',
        choices: DIRECTION_CHOICES
      },
      { key: 'cut_depth', label: 'Cut depth', kind: 'length', unit: 'mm' },
      { key: 'rest', label: 'Rest', kind: 'boolean' }
    ]
  },
  {
    kind: 'cutout',
    label: 'Cutout',
    fields: [
      { key: 'margin', label: 'Margin', kind: 'length', unit: 'mm' },
      {
        key: 'tabs',
        label: 'Tabs',
        kind: 'tabs',
        rows: [
          { key: 'position', label: 'Position', kind: 'decimal' },
          { key: 'width', label: 'Width', kind: 'length' },
          { key: 'height', label: 'Height', kind: 'length' }
        ]
      },
      {
        key: 'tab_kind',
        label: 'Tab kind',
        kind: 'enum',
        choices: [
          { value: 'straight', label: 'Straight' },
          { value: 'thin', label: 'Thin' },
          { value: 'mouse_bites', label: 'Mouse bites' }
        ]
      },
      { key: 'pass_depth', label: 'Pass depth', kind: 'length', unit: 'mm' },
      { key: 'cut_depth', label: 'Cut depth', kind: 'length', unit: 'mm' },
      { key: 'cut_interiors', label: 'Cut interiors', kind: 'boolean' },
      {
        key: 'extracut_length',
        label: 'Extracut length',
        kind: 'length',
        unit: 'mm',
        optional: true,
        omitWhenBlank: true
      },
      {
        key: 'mouse_bite_diameter',
        label: 'Mouse-bite diameter',
        kind: 'length',
        unit: 'mm',
        optional: true,
        omitWhenBlank: true
      },
      {
        key: 'mouse_bite_pitch',
        label: 'Mouse-bite pitch',
        kind: 'length',
        unit: 'mm',
        optional: true,
        omitWhenBlank: true
      }
    ]
  },
  {
    kind: 'drilling',
    label: 'Drilling',
    fields: [
      { key: 'cut_depth', label: 'Cut depth', kind: 'length', unit: 'mm' },
      { key: 'peck_depth', label: 'Peck depth', kind: 'length', unit: 'mm' }
    ],
    // `DrillingParams.dwell` is required by the model, but generation refuses a non-zero dwell
    // (`DwellUnsupported`). Keep sending the default 0 without offering the parameter.
    fixed: { dwell: 0 }
  }
];

const BOOLEAN_CHOICES = [
  { value: 'true', label: 'Yes' },
  { value: 'false', label: 'No' }
];

type ParamForm = {
  /** `new:<layerId>` for a toolpath being created, `op:<toolpathId>` for one being edited. */
  key: string;
  name: string;
  toolId: string;
  kind: string;
  values: FormValues;
  tabsMode: TabMode;
  tabs: TabDraft[];
  /** Labels of the fields a refused submit named; empty until one is refused. */
  missing: string[];
};

/** One tool row of `tool_library_tree`, the only published list of bindable tools. */
type ToolRow = { id: string; number: number | null; name: string };
type ToolTree = {
  groups: { tools: { id: string; number: number | null; name: string }[] }[];
};

let operation = $derived(
  workbenchState.operations.find(
    candidate => candidate.id === workbenchState.selectedOperationId
  ) ?? null
);
let stateClass = $derived(
  cx(
    stateCard,
    workbenchState.statusKind === 'ok'
      ? stateOk
      : workbenchState.statusKind === 'error'
        ? stateError
        : stateInfo
  )
);

// The name draft is keyed by the toolpath it belongs to, so selecting another toolpath or receiving
// another document never shows one row's edit on another row. `null` means "show what the payload
// says", which is also the state a refusal returns to.
let draft = $state<{ id: string; name: string } | null>(null);
let nameValue = $derived(
  draft !== null && draft.id === operation?.id
    ? draft.name
    : (operation?.name ?? '')
);
let nameDirty = $derived(operation !== null && nameValue !== operation.name);

let tools = $state<ToolRow[]>([]);
let toolsLoad = $state<'loading' | 'ready' | 'unavailable'>('loading');
let toolsUnavailable = $state<string | null>(null);

onMount(() => {
  void loadTools();
});

async function loadTools() {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const payload = await invoke<unknown>('tool_library_tree');
    tools = readToolRows(payload);
    if (tools.length === 0) {
      toolsUnavailable =
        'The tool list is empty: the library holds no tool to bind.';
      toolsLoad = 'unavailable';
      return;
    }
    toolsUnavailable = null;
    toolsLoad = 'ready';
  } catch (e) {
    // Tauri rejects a command with its `CommandErrorDto` object (`{ code, message }`), which
    // `String(e)` would render as `[object Object]`; use the same refusal shape as the other panels.
    const refusal = normalizeCommandRefusal(e);
    const reason =
      refusal.code === 'command_failed'
        ? refusal.message
        : `${refusal.code}: ${refusal.message}`;
    toolsUnavailable = `The tool list is not available: ${reason}`;
    toolsLoad = 'unavailable';
  }
}

/** The tree's rows flattened, in the library's own order; a row without an id is not a row. */
function readToolRows(payload: unknown): ToolRow[] {
  const tree = payload as ToolTree | null;
  if (!tree || !Array.isArray(tree.groups)) return [];
  const rows: ToolRow[] = [];
  for (const group of tree.groups) {
    if (!group || !Array.isArray(group.tools)) continue;
    for (const tool of group.tools) {
      if (!tool || typeof tool.id !== 'string' || typeof tool.name !== 'string')
        continue;
      rows.push({
        id: tool.id,
        number: typeof tool.number === 'number' ? tool.number : null,
        name: tool.name
      });
    }
  }
  return rows;
}

/** The option the payload's `tool` names: a library id, or the number in `T` notation. */
function selectedToolId(current: CamOperation): string {
  const match = tools.find(
    tool =>
      tool.id === current.tool ||
      (tool.number !== null && `T${tool.number}` === current.tool)
  );
  return match?.id ?? '';
}

function optionLabel(tool: ToolRow): string {
  if (tool.number === null) {
    return `${tool.name} — no tool number, so it cannot be bound`;
  }
  return `T${tool.number} · ${tool.name}`;
}

async function applyName() {
  if (!operation) return;
  const target = operation.id;
  const name = nameValue;
  // Drop the draft first: whatever the command answers (a document or a refusal) is what the field
  // must show afterwards, not the text that was typed into it.
  draft = null;
  await renameToolpath(target, name);
}

async function bindTool(id: string) {
  if (!operation) return;
  const tool = tools.find(candidate => candidate.id === id);
  if (!tool || tool.number === null) return;
  await retoolToolpath(operation.id, tool.id, tool.number);
}

async function removeToolpath() {
  if (!operation) return;
  await deleteToolpath(operation.id);
}

/** The artboard prints `0:42`; minutes plus zero-padded seconds keeps that shape for real values. */
function timecode(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`;
}

// --- Operation parameters and creation (129 T4, S4 + S6) ----------------------------------------

/** The source layer the Browser selected, when nothing else is selected in its place. */
let selectedSource = $derived(
  workbenchState.browserSelectedId === null
    ? null
    : (workbenchState.browserSources.find(
        row => row.id === workbenchState.browserSelectedId
      ) ?? null)
);

/** The form's subject: a layer being turned into a toolpath, or one toolpath being edited. */
let subjectKey = $derived(
  operation !== null
    ? `op:${operation.id}`
    : selectedSource !== null
      ? `new:${selectedSource.id}`
      : ''
);

/** The subject is a toolpath being created, not one being edited. */
let creating = $derived(operation === null && selectedSource !== null);

/**
 * The operations the creation selector offers: exactly those `cam_context` says the selected layer
 * can carry, named by the model's own tags (129 T3, S7).
 *
 * A layer the payload did not describe offers nothing: the enabling the operator sees is the guard's
 * own matrix, so this panel cannot enable an operation the command would refuse, and an absent list
 * is not read as "everything is allowed". The server-side refusal stays as the backstop for anything
 * that reaches `toolpath_add` anyway.
 */
let offeredOperations = $derived(
  selectedSource === null
    ? []
    : AUTHORABLE_OPERATIONS.filter(candidate =>
        (selectedSource.authorableOperations ?? []).includes(candidate.kind)
      )
);

/** The operation object the payload published, when it published one. */
let publishedOperation = $derived(
  operation?.operation !== null && operation?.operation !== undefined
    ? operation.operation
    : null
);

/**
 * The selected form, or `null` before the operator touched one.
 *
 * It is keyed by the subject, so selecting another object never shows one row's edit on another.
 */
let form = $state<ParamForm | null>(null);

let activeForm = $derived(
  form !== null && form.key === subjectKey ? form : null
);

/** The variant this subject has, from the draft or from what the document published. */
let kind = $derived(
  activeForm !== null
    ? activeForm.kind
    : publishedOperation === null
      ? ''
      : String(publishedOperation.kind ?? operation?.operationType ?? '')
);

let schema = $derived(
  AUTHORABLE_OPERATIONS.find(candidate => candidate.kind === kind) ?? null
);

/** How the published object disagrees with the field table, in the table's own terms. */
let drift = $derived(
  schema !== null && publishedOperation !== null
    ? contractDrift(schema, publishedOperation)
    : []
);

/** The model's published values, as the strings the form edits. */
function publishedValues(
  operationSchema: OperationSchema,
  published: Record<string, unknown>
): FormValues {
  const values: FormValues = {};
  for (const param of operationSchema.fields) {
    if (param.kind === 'tabs') continue;
    const value = published[param.key];
    if (value === undefined || value === null) continue;
    values[param.key] = String(value);
  }
  return values;
}

function publishedTabs(published: Record<string, unknown>): {
  mode: TabMode;
  rows: TabDraft[];
} {
  const value = published.tabs;
  if (!Array.isArray(value)) return { mode: '', rows: [] };
  if (value.length === 0) return { mode: 'none', rows: [] };
  return {
    mode: 'rows',
    rows: value.map(tab => {
      const entry = (tab ?? {}) as Record<string, unknown>;
      const row = (key: keyof TabDraft) =>
        entry[key] === undefined || entry[key] === null
          ? ''
          : String(entry[key]);
      return {
        position: row('position'),
        width: row('width'),
        height: row('height')
      };
    })
  };
}

/** What the form shows with no draft: the published object, or nothing for a new toolpath. */
let values = $derived.by((): FormValues => {
  if (activeForm !== null) return activeForm.values;
  if (schema !== null && publishedOperation !== null) {
    return publishedValues(schema, publishedOperation);
  }
  return {};
});

let tabs = $derived.by((): { mode: TabMode; rows: TabDraft[] } => {
  if (activeForm !== null) {
    return { mode: activeForm.tabsMode, rows: activeForm.tabs };
  }
  if (
    schema !== null &&
    publishedOperation !== null &&
    schema.fields.some(param => param.kind === 'tabs')
  ) {
    return publishedTabs(publishedOperation);
  }
  return { mode: '', rows: [] };
});

/** The draft a change is applied to: the current one, or the values on screen as a new draft. */
function editForm(): ParamForm {
  const base: ParamForm = {
    key: subjectKey,
    name: activeForm?.name ?? '',
    toolId: activeForm?.toolId ?? '',
    kind,
    values: { ...values },
    tabsMode: tabs.mode,
    tabs: tabs.rows.map(row => ({ ...row })),
    missing: []
  };
  return base;
}

function setValue(key: string, value: string) {
  const next = editForm();
  next.values = { ...next.values, [key]: value };
  form = next;
}

function chooseVariant(nextKind: string) {
  const next = editForm();
  next.kind = nextKind;
  // Another variant has other fields: keeping the last one's values would send fields it has not
  // asked for and leave the ones it does ask for silently unset.
  next.values = {};
  next.tabsMode = '';
  next.tabs = [];
  form = next;
}

function setTabsMode(mode: TabMode) {
  const next = editForm();
  next.tabsMode = mode;
  if (mode === 'none') next.tabs = [];
  form = next;
}

function addTabRow() {
  const next = editForm();
  next.tabsMode = 'rows';
  next.tabs = [...next.tabs, { position: '', width: '', height: '' }];
  form = next;
}

function setTabValue(index: number, key: keyof TabDraft, value: string) {
  const next = editForm();
  next.tabs = next.tabs.map((row, position) =>
    position === index ? { ...row, [key]: value } : row
  );
  form = next;
}

function removeTabRow(index: number) {
  const next = editForm();
  next.tabs = next.tabs.filter((_, position) => position !== index);
  form = next;
}

function setName(value: string) {
  const next = editForm();
  next.name = value;
  form = next;
}

function chooseTool(id: string) {
  const next = editForm();
  next.toolId = id;
  form = next;
}

const INTEGER_LITERAL = /^[+-]?\d+$/;
const DECIMAL_LITERAL = /^[+-]?(?:\d+(?:\.\d+)?|\.\d+)$/;

/**
 * The number a form value denotes, or `null` when this panel cannot send it as the text shows it.
 *
 * One function decides both "is it filled" and "what is submitted", so the two can never disagree:
 * the old split (`Number` for the check, `parseInt` for the request) let `1e3` display a thousand
 * and submit one. Only the plain decimal the field shows is accepted, in the notation an operator
 * types: an optional leading sign (`+3`) and a leading-dot decimal (`.5`) are fine. `1e3` and
 * `0x10` are JS number syntaxes the field never displayed, and they are refused by name instead
 * of being coerced. An integer beyond the safe range parses to different digits, so it is refused
 * too. Trailing zeros (`0.20`) are the same number and are accepted.
 */
function parseNumber(
  kind: 'integer' | 'decimal' | 'length',
  raw: string
): number | null {
  const text = raw.trim();
  const literal = kind === 'integer' ? INTEGER_LITERAL : DECIMAL_LITERAL;
  if (!literal.test(text)) return null;
  const value = Number(text);
  if (!Number.isFinite(value)) return null;
  if (kind === 'integer' && !Number.isSafeInteger(value)) return null;
  return value;
}

function isFilled(param: ParamField, raw: string | undefined): boolean {
  const value = raw ?? '';
  if (value === '') return Boolean(param.optional);
  if (
    param.kind === 'integer' ||
    param.kind === 'decimal' ||
    param.kind === 'length'
  ) {
    return parseNumber(param.kind, value) !== null;
  }
  return true;
}

/** The labels of the parameters this form cannot submit yet, in the variant's own order. */
function missingParameters(
  operationSchema: OperationSchema,
  current: FormValues,
  tabsMode: TabMode,
  rows: TabDraft[]
): string[] {
  const missing: string[] = [];
  for (const param of operationSchema.fields) {
    if (param.kind === 'tabs') {
      if (tabsMode === '') missing.push(param.label);
      else if (tabsMode === 'rows' && rows.length === 0) {
        missing.push(`${param.label} (at least one)`);
      } else if (tabsMode === 'rows') {
        rows.forEach((row, position) => {
          for (const sub of param.rows ?? []) {
            if (parseNumber(sub.kind, row[sub.key] ?? '') === null) {
              missing.push(
                `${param.label} ${position + 1} ${sub.label.toLowerCase()}`
              );
            }
          }
        });
      }
      continue;
    }
    if (!isFilled(param, current[param.key])) missing.push(param.label);
    else if (param.optional && (current[param.key] ?? '') !== '') {
      // An optional numeric field that was filled still has to parse to the number shown.
      if (
        (param.kind === 'integer' ||
          param.kind === 'decimal' ||
          param.kind === 'length') &&
        parseNumber(param.kind, current[param.key] ?? '') === null
      ) {
        missing.push(param.label);
      }
    }
  }
  return missing;
}

/**
 * The operation object with the variant's own serde shape.
 *
 * Authorability is decided before the call: both callers resolve `operationSchema` from
 * `AUTHORABLE_OPERATIONS` first, and a variant that is not in that table is rendered as published
 * and never reaches here. It therefore always returns the object and never `null`.
 *
 * The precondition is the form `missingParameters` accepted, so every numeric field parses; that is
 * what keeps the submitted number equal to the one the field shows.
 */
function buildOperation(
  operationSchema: OperationSchema,
  current: FormValues,
  tabsMode: TabMode,
  rows: TabDraft[],
  base?: Record<string, unknown>
): Record<string, unknown> {
  const built: Record<string, unknown> = {
    ...(base ?? {}),
    kind: operationSchema.kind,
    ...(operationSchema.fixed ?? {})
  };
  for (const param of operationSchema.fields) {
    const raw = current[param.key] ?? '';
    if (param.omitWhenBlank && raw === '') {
      // A serde-defaulted length has no `None`: omitting the key restores the model's default and
      // clears a value the published object previously carried, without sending an invalid `null`.
      delete built[param.key];
      continue;
    }
    switch (param.kind) {
      case 'integer':
      case 'decimal':
      case 'length':
        // An `Option` field left blank becomes `null` (the model's `None`), never an invented 0,
        // and clears a value the published object previously carried.
        built[param.key] =
          param.optional && raw === '' ? null : parseNumber(param.kind, raw);
        break;
      case 'boolean':
        built[param.key] = raw === 'true';
        break;
      case 'enum':
        built[param.key] = raw;
        break;
      case 'tabs':
        built[param.key] =
          tabsMode === 'none'
            ? []
            : rows.map(row =>
                Object.fromEntries(
                  (param.rows ?? []).map(sub => [
                    sub.key,
                    parseNumber(sub.kind, row[sub.key] ?? '')
                  ])
                )
              );
        break;
    }
  }
  return built;
}

/**
 * What the published object carries that `AUTHORABLE_OPERATIONS` does not describe, if anything.
 *
 * This is the runtime half of the coupling the panel cannot express in types: the frontend cannot
 * import the Rust model, so the same contract lives twice. When the two disagree — a renamed field,
 * a new variant, a changed enum value — the published object names it here, and the panel says so
 * and stops editing rather than rendering a partial editor or building an object the backend never
 * described.
 */
function contractDrift(
  operationSchema: OperationSchema,
  published: Record<string, unknown>
): string[] {
  const drift: string[] = [];
  const described = new Set(operationSchema.fields.map(param => param.key));
  const fixed = operationSchema.fixed ?? {};
  for (const key of Object.keys(published)) {
    if (key === 'kind' || described.has(key)) continue;
    if (key in fixed) {
      // A hidden fixed field is only safe to omit when the published value already equals it.
      if (published[key] !== fixed[key]) {
        drift.push(`value "${String(published[key])}" for field "${key}"`);
      }
      continue;
    }
    drift.push(`field "${key}"`);
  }
  for (const param of operationSchema.fields) {
    const value = published[param.key];
    if (value === undefined) continue;
    if (param.kind === 'enum' && value !== null) {
      const choices = param.choices ?? [];
      if (!choices.some(choice => choice.value === String(value))) {
        drift.push(`value "${String(value)}" for field "${param.key}"`);
      }
    }
    if (param.kind === 'tabs' && Array.isArray(value)) {
      const rowKeys = new Set((param.rows ?? []).map(sub => sub.key as string));
      for (const tab of value) {
        if (!tab || typeof tab !== 'object') continue;
        for (const key of Object.keys(tab)) {
          if (!rowKeys.has(key)) drift.push(`field "${param.key}[].${key}"`);
        }
      }
    }
  }
  return drift;
}

/**
 * Create the toolpath from the selected layer.
 *
 * The submit is refused while any field the variant needs is unset, and says which ones: a request
 * with an invented depth or overlap would store a cut nobody chose. The toolpath id is derived from
 * the typed name (`toolpathIdFor`), so a collision is the command's duplicate-id refusal on screen,
 * not a counter the UI invented to dodge it.
 */
async function createToolpath() {
  if (!selectedSource) return;
  const next = editForm();
  const missing: string[] = [];
  if (next.name.trim() === '') missing.push('Name');
  const tool = tools.find(candidate => candidate.id === next.toolId);
  if (!tool || tool.number === null) missing.push('Tool');
  const operationSchema = AUTHORABLE_OPERATIONS.find(
    candidate => candidate.kind === next.kind
  );
  if (!operationSchema) missing.push('Operation');
  else
    missing.push(
      ...missingParameters(
        operationSchema,
        next.values,
        next.tabsMode,
        next.tabs
      )
    );
  if (missing.length > 0 || !operationSchema || !tool || tool.number === null) {
    next.missing = missing;
    form = next;
    return;
  }
  const operation = buildOperation(
    operationSchema,
    next.values,
    next.tabsMode,
    next.tabs
  );
  // Drop the draft first: the document the command answers with is what the panel shows next.
  form = null;
  await addToolpath({
    toolpathId: toolpathIdFor(next.name),
    name: next.name,
    layerId: selectedSource.id,
    toolId: tool.id,
    toolNumber: tool.number,
    operation
  });
}

/**
 * Save the edited parameters.
 *
 * The whole published object goes back, with the fields the form renders replaced by their values:
 * the shape `toolpath_set_operation` accepts is the shape `cam-operations@2` published.
 */
async function saveParameters() {
  if (!operation || publishedOperation === null || schema === null) return;
  const next = editForm();
  const missing = missingParameters(
    schema,
    next.values,
    next.tabsMode,
    next.tabs
  );
  if (missing.length > 0) {
    next.missing = missing;
    form = next;
    return;
  }
  const operationToSend = buildOperation(
    schema,
    next.values,
    next.tabsMode,
    next.tabs,
    publishedOperation
  );
  form = null;
  await setToolpathOperation(operation.id, operationToSend);
}

/** A read-only rendering of a published variant the backend refuses to author. */
function displayValue(value: unknown): string {
  if (value === null || value === undefined) return UNKNOWN;
  if (typeof value === 'boolean') return value ? 'Yes' : 'No';
  if (Array.isArray(value)) {
    return `${value.length} ${value.length === 1 ? 'item' : 'items'}`;
  }
  if (typeof value === 'object') return JSON.stringify(value);
  return String(value);
}
</script>

  {#snippet parameters(
    operationSchema: OperationSchema,
    current: FormValues,
    tabState: { mode: TabMode; rows: TabDraft[] }
  )}
    {#each operationSchema.fields as param (param.key)}
      {#if param.kind === 'tabs'}
        <div class={field} data-field="param-tabs">
          <label class={fieldLabel} for="param-tabs">{param.label}</label>
          <Select
            id="param-tabs"
            value={tabState.mode}
            options={[
              { value: '', label: 'Choose…' },
              { value: 'none', label: 'No tabs' },
              { value: 'rows', label: 'Tabs, listed below' }
            ]}
            onchange={value => setTabsMode(value as TabMode)}
          />
        </div>
        {#if tabState.mode === 'rows'}
          {#each tabState.rows as row, index (index)}
            <div class={tabRow}>
              {#each param.rows ?? [] as sub (sub.key)}
                <input
                  class={inputClass}
                  aria-label={`Tab ${index + 1} ${sub.label}`}
                  value={row[sub.key]}
                  oninput={event =>
                    setTabValue(index, sub.key, event.currentTarget.value)}
                />
              {/each}
              <Button variant="ghost" size="sm" onclick={() => removeTabRow(index)}>
                Remove
              </Button>
            </div>
          {/each}
          <div class={actions}>
            <Button variant="ghost" size="sm" onclick={addTabRow}>Add tab</Button>
          </div>
        {/if}
      {:else if param.kind === 'enum' || param.kind === 'boolean'}
        <div class={field} data-field={`param-${param.key}`}>
          <label class={fieldLabel} for={`param-${param.key}`}>{param.label}</label>
          <Select
            id={`param-${param.key}`}
            value={String(current[param.key] ?? '')}
            options={[
              { value: '', label: 'Choose…' },
              ...(param.kind === 'boolean' ? BOOLEAN_CHOICES : (param.choices ?? []))
            ]}
            onchange={value => setValue(param.key, value)}
          />
        </div>
      {:else}
        <div class={field} data-field={`param-${param.key}`}>
          <label class={fieldLabel} for={`param-${param.key}`}>{param.label}</label>
          {#if param.unit}
            <div class={paramRow}>
              <input
                class={inputClass}
                id={`param-${param.key}`}
                inputmode={param.kind === 'integer' ? 'numeric' : 'decimal'}
                value={current[param.key] ?? ''}
                placeholder={UNKNOWN}
                oninput={event => setValue(param.key, event.currentTarget.value)}
              />
              <span class={unit}>{param.unit}</span>
            </div>
          {:else}
            <input
              class={inputClass}
              id={`param-${param.key}`}
              inputmode={param.kind === 'integer' ? 'numeric' : 'decimal'}
              value={current[param.key] ?? ''}
              placeholder={UNKNOWN}
              oninput={event => setValue(param.key, event.currentTarget.value)}
            />
          {/if}
        </div>
      {/if}
    {/each}
  {/snippet}

  {#snippet publishedFields(published: Record<string, unknown>)}
    {#each Object.entries(published) as [key, value] (key)}
      <div class={entryLine}>
        <span class={entryKey}>{key}</span>
        <span class={entryValue}>{displayValue(value)}</span>
      </div>
    {/each}
  {/snippet}

<FloatCard
  title="Inspector"
  meta={operation?.name ?? undefined}
  class={panelPos}
  ariaLabel="Inspector"
>
  <PanelSection title="Operation">
    {#if workbenchState.operationsRefusal}
      <p
        class={cx(stateCard, stateError)}
        data-refusal="true"
        data-code={workbenchState.operationsRefusal.code}
        role="alert"
      >
        {workbenchState.operationsRefusal.message}
      </p>
    {/if}
    {#if workbenchState.operationsLoad.status === 'error'}
      <p class={empty} data-error="operations">{workbenchState.operationsLoad.message}</p>
    {:else if operation}
      <div class={field} data-field="type">
        <span class={fieldLabel}>Type</span>
        <div class={fieldValue}>
          <span
            aria-label={operation.operationType === null
              ? 'Operation type not reported'
              : undefined}>{operation.operationType ?? UNKNOWN}</span
          >
        </div>
      </div>
      <div class={field} data-field="tool">
        <span class={fieldLabel}>Tool</span>
        <div class={fieldValue}>
          <span
            aria-label={operation.tool === null
              ? 'Tool not reported'
              : undefined}>{operation.tool ?? UNKNOWN}</span
          >
        </div>
      </div>
      <div class={field} data-field="z-cut">
        <span class={fieldLabel}>Z cut</span>
        <div class={fieldValue}>
          <span>{operation.zCutMm ?? UNKNOWN}</span>
          {#if operation.zCutMm !== null}<span class={unit}>mm</span>{/if}
        </div>
      </div>
      <div class={field} data-field="feed-plunge">
        <span class={fieldLabel}>Feed plunge</span>
        <div class={fieldValue}>
          <span>{operation.plungeFeedMmPerMin ?? UNKNOWN}</span>
          {#if operation.plungeFeedMmPerMin !== null}<span class={unit}>mm/min</span>{/if}
        </div>
      </div>
      <div class={field} data-field="spindle">
        <span class={fieldLabel}>Spindle</span>
        <div class={fieldValue}>
          <span>{operation.spindleRpm ?? UNKNOWN}</span>
          {#if operation.spindleRpm !== null}<span class={unit}>rpm</span>{/if}
        </div>
      </div>
      <dl class={kv}>
        <dt>Hits</dt>
        <dd>{operation.hits ?? UNKNOWN}</dd>
        <dt>Time</dt>
        <dd>{operation.durationS === null ? UNKNOWN : timecode(operation.durationS)}</dd>
      </dl>
      {#if publishedOperation === null}
        <p class={note} data-unavailable="operation-parameters">
          The payload carries no operation object, so its parameters are unknown here rather than
          editable: an edit would have to invent the values the backend never sent.
        </p>
      {:else if schema === null}
        <!-- The panel's table restates the model's serde contract and cannot import it, so a
             variant it does not describe is named and shown as published rather than offered as a
             form the backend did not describe. -->
        <p class={note} data-drift="operation-variant">
          The backend published the operation variant “{kind || UNKNOWN}”, which this panel does not
          author: its field table does not describe it. Its parameters are shown as published and
          cannot be saved here, because a form built from this table would send a shape the backend
          never described.
        </p>
        {@render publishedFields(publishedOperation)}
      {:else if drift.length > 0}
        <!-- Same coupling, the other direction: the table describes the variant but not everything
             the published object carries, so an edit here would drop or change a field nobody
             described. Named, shown as published, and not editable. -->
        <p class={note} data-drift="operation-fields">
          The published operation carries what this panel's field table does not know:
          {drift.join(', ')}. Its parameters are shown as published and cannot be saved here,
          because a save would build an operation object the backend did not describe.
        </p>
        {@render publishedFields(publishedOperation)}
      {/if}
    {:else if creating}
      <p class={empty} data-empty="operation">
        No toolpath selected for editing. Pick one in the Toolpaths tab, or create one from the
        selected layer below.
      </p>
    {:else}
      <p class={empty} data-empty="operation">
        No toolpath selected. Pick one in the Browser to edit it.
      </p>
    {/if}
  </PanelSection>

  {#if operation}
    <PanelSection title="Toolpath">
      <div class={field} data-field="name">
        <label class={fieldLabel} for="inspector-toolpath-name">Name</label>
        <input
          class={inputClass}
          id="inspector-toolpath-name"
          value={nameValue}
          oninput={event => {
            if (!operation) return;
            draft = { id: operation.id, name: event.currentTarget.value };
          }}
        />
      </div>
      <div class={actions}>
        <Button
          variant="secondary"
          size="sm"
          disabled={!nameDirty}
          onclick={() => void applyName()}
        >
          Apply
        </Button>
      </div>
      {#if draft !== null && !nameDirty}
        <p class={note} data-unavailable="name-unchanged">
          Nothing to apply: the draft matches the stored name.
        </p>
      {/if}

      <div class={field} data-field="bind-tool">
        {#if toolsLoad === 'loading'}
          <p class={note} data-unavailable="tool-list">Reading the tool list…</p>
        {:else if toolsUnavailable}
          <p class={note} data-unavailable="tool-list">{toolsUnavailable}</p>
        {:else}
          <label class={fieldLabel} for="inspector-toolpath-tool">Tool</label>
          <Select
            id="inspector-toolpath-tool"
            value={selectedToolId(operation)}
            options={[
              ...(selectedToolId(operation) === ''
                ? [{ value: '', label: UNKNOWN }]
                : []),
              ...tools.map(tool => ({
                value: tool.id,
                label: optionLabel(tool),
                disabled: tool.number === null
              }))
            ]}
            onchange={value => void bindTool(value)}
          />
        {/if}
      </div>

      <div class={actions}>
        <Button variant="ghost" size="sm" onclick={() => void removeToolpath()}>
          Delete toolpath
        </Button>
      </div>
    </PanelSection>
  {/if}

  {#if operation && schema !== null && publishedOperation !== null && drift.length === 0}
    <PanelSection title="Parameters">
      {#if activeForm !== null && activeForm.missing.length > 0}
        <p class={missingNote} data-missing="parameters" role="alert">
          Missing: {activeForm.missing.join(', ')}
        </p>
      {/if}
      {@render parameters(schema, values, tabs)}
      <div class={actions}>
        <Button variant="primary" size="sm" onclick={() => void saveParameters()}>
          Save parameters
        </Button>
      </div>
    </PanelSection>
  {/if}

  {#if creating && selectedSource}
    <PanelSection title="New toolpath">
      <p class={note} data-field="new-toolpath-layer">
        From layer {selectedSource.name ?? selectedSource.id}
      </p>
      <div class={field} data-field="new-toolpath-name">
        <label class={fieldLabel} for="new-toolpath-name">Name</label>
        <input
          class={inputClass}
          id="new-toolpath-name"
          value={activeForm?.name ?? ''}
          oninput={event => setName(event.currentTarget.value)}
        />
      </div>

      <div class={field} data-field="new-toolpath-operation">
        <label class={fieldLabel} for="new-toolpath-operation">Operation</label>
        <Select
          id="new-toolpath-operation"
          value={kind}
          options={[
            { value: '', label: 'Choose…' },
            ...offeredOperations.map(candidate => ({
              value: candidate.kind,
              label: candidate.label
            }))
          ]}
          onchange={value => chooseVariant(value)}
        />
      </div>

      <div class={field} data-field="new-toolpath-tool">
        {#if toolsLoad === 'loading'}
          <p class={note} data-unavailable="tool-list">Reading the tool list…</p>
        {:else if toolsUnavailable}
          <p class={note} data-unavailable="tool-list">{toolsUnavailable}</p>
        {:else}
          <label class={fieldLabel} for="new-toolpath-tool">Tool</label>
          <Select
            id="new-toolpath-tool"
            value={activeForm?.toolId ?? ''}
            options={[
              { value: '', label: 'Choose…' },
              ...tools.map(tool => ({
                value: tool.id,
                label: optionLabel(tool),
                disabled: tool.number === null
              }))
            ]}
            onchange={value => chooseTool(value)}
          />
        {/if}
      </div>

      {#if schema !== null}
        {#if activeForm !== null && activeForm.missing.length > 0}
          <p class={missingNote} data-missing="new-toolpath" role="alert">
            Missing: {activeForm.missing.join(', ')}
          </p>
        {/if}
        {@render parameters(schema, values, tabs)}
      {/if}

      <div class={actions}>
        <Button variant="primary" size="sm" onclick={() => void createToolpath()}>
          Create toolpath
        </Button>
      </div>
    </PanelSection>
  {/if}



  <PanelSection title="Status">
    <div class={stateClass}>{workbenchState.statusMessage}</div>
  </PanelSection>
</FloatCard>
