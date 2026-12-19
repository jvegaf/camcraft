#!/usr/bin/env node
// Mirror the ODD task documents of this repository into Engram, in the shape the Engram sidebar reads.
//
// The sidebar never reads the filesystem. It derives its `ODD 3/8 done` line from observations whose
// topic key is exactly `odd/<feature-id>/tasks` and whose content is a canonical document: one
// `# ODD Feature: <title>` heading, exactly one `## Tasks` level-2 section, and one checklist line per
// task in the form `- [ ] ` + backticked ID + ` **status** — title`, with status one of
// `pending|in_progress|blocked|done|cancelled`. Anything else is counted as a diagnostic and the
// feature stays invisible, which is why a repository with forty task documents can still read
// "ODD no tracked feature".
//
// This repository keeps a richer document per feature in `odd/tasks/<NNN>-<slug>.md` (header, `##
// Surfaces`, `## Specs` with verbatim owner quotes, `## Tasks`, `## Log`). That document stays the
// document of record; this script only projects its tasks into the canonical shape and writes it to
// Engram under the topic key the sidebar looks for. The previous memory content is not thrown away:
// it is carried under `## Source`, after the Tasks section, where the sidebar does not read.
//
// The projection is a heuristic and says which part of it is one: a task's status comes from the
// commit evidence on its own line, from the status words that line uses, and from the `estado` column
// of `odd/tasks/INDEX.md` for the feature as a whole. It cannot know that a task is half done when
// nothing on the line says so, so it never invents a third state: an open feature shows its recorded
// work as `done`, its explicitly pending or parked work as is, and the first task with no evidence as
// `in_progress`.
//
// Usage:
//   node scripts/odd-mirror.mjs --dry-run        print what would be written, write nothing
//   node scripts/odd-mirror.mjs                  mirror the open features
//   node scripts/odd-mirror.mjs --all            mirror every row of the index
//   node scripts/odd-mirror.mjs --only 141,142   mirror these task numbers
//
// Options:
//   --project NAME   Engram project (default: `.engram/config.json`, else the repository directory)
//   --no-preserve    do not carry the previous condition content under `## Source`
//   --quiet          print only the summary
//
// Exit codes: 0 mirrored (or printed), 1 nothing could be mirrored, 2 Engram is not usable.

import { spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

const ROOT = resolve(dirname(new URL(import.meta.url).pathname), '..');
const INDEX = join(ROOT, 'odd/tasks/INDEX.md');
const TASKS = join(ROOT, 'odd/tasks');

const EM_DASH = '—';
const STATUSES = new Set([
  'pending',
  'in_progress',
  'blocked',
  'done',
  'cancelled'
]);
// Words that make a feature closed for this projection. The index column is free text ("delivered
// (T1–T7; dos pendientes declarados en la ficha)"), so the leading word is what decides.
const DONE_LEADING =
  /^(delivered|deliver|entregad|cerrad[oa]|closed|accepted|aceptad[oa]|archivad[oa]|archived)\b/i;
const PARKED = /\b(parked|blocked|bloquead[oa]|blockers?)\b/i;
const PENDING = /\b(pendientes?|pending)\b/i;
const SHA = /\b[0-9a-f]{7,40}\b/g;

// --- index -------------------------------------------------------------------------------------

/** Rows of `odd/tasks/INDEX.md`: number, slug, file, estado, desde, commit. */
export function parseIndex(markdown) {
  const rows = [];
  for (const [offset, line] of markdown.split(/\r?\n/).entries()) {
    if (!line.startsWith('|')) continue;
    const cells = line
      .split('|')
      .slice(1, -1)
      .map(cell => cell.trim());
    if (cells.length < 3) continue;
    const number = /^(\d{1,4})$/.exec(cells[0])?.[1];
    if (!number) continue; // header and separator rows
    const link = /\[([^\]]+)\]\(([^)]+)\)/.exec(cells[1]);
    if (!link) continue;
    rows.push({
      number,
      slug: link[1],
      file: link[2],
      estado: cells[2] ?? '',
      desde: cells[3] ?? '',
      commit: cells[4] ?? '',
      line: offset + 1
    });
  }
  return rows;
}

/** Feature ID as the sidebar and the topic key spell it: `141-tramo1-importacion`. */
export function featureId(row) {
  return `${row.number}-${row.slug}`;
}

export function isDoneState(estado) {
  return DONE_LEADING.test(estado.trim());
}

// --- task documents ----------------------------------------------------------------------------

/** Strip inline markdown that would confuse a single-line projection. */
function plain(text) {
  return text
    .replace(/`/g, '')
    .replace(/\*\*/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function truncate(text, limit = 160) {
  if (text.length <= limit) return text;
  const cut = text.slice(0, limit - 1);
  const space = cut.lastIndexOf(' ');
  // A cut inside a list leaves a dangling `,` or `;` that reads as a typo, so drop it with the tail.
  return `${(space > limit * 0.6 ? cut.slice(0, space) : cut).replace(/[\s,;:]+$/, '')}…`;
}

/** The `## Tasks` section of a task document, as its raw lines. */
export function tasksSection(markdown) {
  const lines = markdown.split(/\r?\n/);
  const start = lines.findIndex(line => /^##\s+Tasks\s*$/.test(line));
  if (start === -1) return null;
  let end = lines.length;
  for (let index = start + 1; index < lines.length; index += 1) {
    if (/^#{1,2}\s+\S/.test(lines[index])) {
      end = index;
      break;
    }
  }
  return lines.slice(start + 1, end);
}

/** Task ID at the start of a table cell or bullet: `T1`, `T2a`, `T10`. */
function taskId(text) {
  const clean = text.replace(/^[\s*`]+/, '');
  const match = /^([A-Za-z]{1,4}\d{1,3}[a-z]?)\b/.exec(clean);
  // The ID keeps the case the document uses (`T2a` is not `T2A`): it is quoted back to a human, and a
  // rewritten ID stops matching the task they are reading about.
  return match ? match[1] : null;
}

function firstSha(text) {
  return SHA.test(text) ? (text.match(SHA)?.[0] ?? null) : null;
}

/**
 * One entry per task line of the `## Tasks` section, in document order. Both shapes this repository
 * uses are read: the table (`| T1 | S1, S2 | what | route | `abc1234` |`) and the bullet
 * (`- **T1 · S1–S3** — what. Route: writer. Commit: sí.`).
 */
export function parseTasks(markdown) {
  const section = tasksSection(markdown);
  if (!section) return { tasks: [], reason: 'no `## Tasks` section' };
  const tasks = [];
  let structure = null;
  let current = null;
  // A bullet wraps: its deliverable continues on indented lines under it until the next bullet, table
  // row or heading. Reading only the first line truncates every multi-line task at a comma.
  const add = (id, text, evidence, state = '') => {
    const task = { id, text: plain(text), evidence, state };
    tasks.push(task);
    current = task;
  };
  for (const line of section) {
    if (/^\s*$/.test(line)) {
      current = null;
      continue;
    }
    if (/^\|/.test(line)) {
      const cells = line
        .split('|')
        .slice(1, -1)
        .map(cell => cell.trim());
      const id = cells.length ? taskId(cells[0]) : null;
      if (!id) continue; // header and separator rows
      structure = 'table';
      // The deliverable column is the longest one that is not an ID or a route; the commit column is
      // the last, which is why the SHA is looked for on the whole line rather than in a fixed cell.
      const body =
        cells
          .slice(1)
          .filter(
            cell => cell && !/^(inline|writer|worker|s[ií]|no)$/i.test(cell)
          )
          .sort((a, b) => b.length - a.length)[0] ?? '';
      // The last cell is where this repository writes the commit or the state (`pendiente`, `—`,
      // `sí`), and it is the only place a state word is the task's state rather than prose about it:
      // a row that says "parked work finished in a later session" is not parked.
      add(id, body, line, cells.length > 2 ? cells[cells.length - 1] : '');
      continue;
    }
    const bullet = /^\s*[-*+]\s+(.*)$/.exec(line);
    if (bullet) {
      const content = bullet[1];
      const id = taskId(content);
      if (!id) {
        current = null;
        continue;
      }
      structure = structure ?? 'bullet';
      // Drop the leading bold run that carries the ID and the spec references; what is left is what
      // the task delivers.
      const body = content.replace(/^\s*\*\*[^*]+\*\*\s*[—:-]?\s*/, '');
      add(id, body, line);
      continue;
    }
    // A continuation line belongs to the task above it; anything else ends the run.
    if (current) {
      current.text = plain(`${current.text} ${line}`);
      current.evidence = `${current.evidence} ${line}`;
      // A continuation line never carries the state: it is the deliverable wrapping, not the record.
    }
  }
  // `Route:` and `Commit:` are metadata of the delivery, not part of what the task gives, and they
  // would eat the visible width of every line in the sidebar.
  for (const task of tasks) {
    task.text = plain(
      task.text.replace(/\s*(Route|Ruta|Surfaces|Commit)\s*:.*$/i, '')
    );
    task.commit = firstSha(task.evidence);
  }

  // `T1` twice in one document (two waves of the same feature) would make the sidebar's duplicate-ID
  // diagnostic fire; the second one keeps its work but is spelled `T1b` so nothing is dropped.
  const seen = new Set();
  for (const task of tasks) {
    if (!seen.has(task.id)) {
      seen.add(task.id);
      continue;
    }
    let suffix = 'b';
    while (seen.has(`${task.id}${suffix}`))
      suffix = String.fromCharCode(suffix.charCodeAt(0) + 1);
    task.id = `${task.id}${suffix}`;
    seen.add(task.id);
  }
  return {
    tasks,
    structure,
    reason: tasks.length ? null : 'no task line under `## Tasks`'
  };
}

export function docTitle(markdown, number) {
  const heading = markdown.split(/\r?\n/).find(line => /^#\s+\S/.test(line));
  if (!heading) return null;
  let title = plain(heading.replace(/^#\s+/, ''));
  // `# 141 — Tramo 1: la puerta de importación` already names its number; the canonical heading should
  // not repeat it.
  const numbered = new RegExp(`^0*${Number(number)}\\s*[—–:-]\\s*(.+)$`).exec(
    title
  );
  if (numbered) title = numbered[1].trim();
  return title || null;
}

// --- projection --------------------------------------------------------------------------------

/**
 * Status per task: the evidence on its own line first, the feature's index state second. A delivered
 * feature whose line still says `pendiente` keeps that `pendiente`, because the document is the record
 * and the index is a summary of it.
 */
export function resolveStatuses(tasks, estado) {
  const featureDone = isDoneState(estado);
  const statuses = tasks.map(task => {
    const state = task.state ?? '';
    if (PARKED.test(state)) return 'blocked';
    if (PENDING.test(state)) return 'pending';
    if (featureDone || task.commit) return 'done';
    return null;
  });
  // With no evidence anywhere, one task is the one being worked on and the rest are not: only the
  // first line with nothing to show takes `in_progress`, and claiming it twice would overstate it.
  let opened = false;
  return tasks.map((_task, index) => {
    const status = statuses[index];
    if (status) return status;
    if (!opened) {
      opened = true;
      return 'in_progress';
    }
    return 'pending';
  });
}

/** The previous memory content, without the parts that would break the canonical document. */
export function previousSource(content) {
  if (!content) return '';
  const lines = content.split(/\r?\n/);
  const start = lines.findIndex(line => /^##\s+Source\s*$/.test(line));
  const body = start === -1 ? lines : lines.slice(start + 1);
  return body
    .join('\n')
    .replace(/^# ODD Feature:/gm, '# ODD Feature (previous):')
    .replace(/^## Tasks\s*$/gm, '## Tasks (previous)')
    .trim();
}

/** The canonical document the sidebar parses. */
export function renderMirror({
  title,
  file,
  estado,
  tasks,
  statuses,
  source = ''
}) {
  const lines = [`# ODD Feature: ${plain(title)}`, ''];
  lines.push(
    `Mirror of \`odd/tasks/${file}\`, which is the document of record.`
  );
  if (estado) lines.push(`\`odd/tasks/INDEX.md\` says: «${plain(estado)}».`);
  lines.push(
    'Generated by `scripts/odd-mirror.mjs` — edit the document and re-run it, never this text.'
  );
  lines.push('', '## Tasks', '');
  for (const [index, task] of tasks.entries()) {
    const status = statuses[index];
    if (!STATUSES.has(status))
      throw new Error(`unknown status ${status} for ${task.id}`);
    const box = status === 'done' || status === 'cancelled' ? 'x' : ' ';
    const text = truncate(plain(task.text) || plain(task.id));
    lines.push(`- [${box}] \`${task.id}\` **${status}** ${EM_DASH} ${text}`);
  }
  if (source) lines.push('', '## Source', '', source);
  return `${lines.join('\n')}\n`;
}

// --- engram ------------------------------------------------------------------------------------

function run(command, args, options = {}) {
  const result = spawnSync(command, args, {
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
    ...options
  });
  if (result.error)
    return { ok: false, error: result.error.message, stdout: '', stderr: '' };
  return {
    ok: result.status === 0,
    code: result.status,
    stdout: result.stdout ?? '',
    stderr: result.stderr ?? ''
  };
}

function daemonRunning() {
  const probe = run('engram', ['ps']);
  const status = probe.stdout ?? '';
  // The daemon prints either `running (pid N) on port P` or `not running`; matching bare `running`
  // would read the refusal as an approval.
  return (
    probe.ok && !/\bnot running\b/i.test(status) && /\brunning\b/i.test(status)
  );
}

/** Existing observations keyed by topic key, highest ID last: what a re-run must preserve. */
function existing(topicKeys, project) {
  const dir = mkdtempSync(join(tmpdir(), 'odd-mirror-'));
  const file = join(dir, 'export.json');
  try {
    const exported = run('engram', ['export', file, '--project', project]);
    if (!exported.ok)
      return {
        ok: false,
        error:
          exported.stderr.trim() || exported.stdout.trim() || 'export failed',
        map: new Map()
      };
    const parsed = JSON.parse(readFileSync(file, 'utf8'));
    const map = new Map();
    for (const observation of parsed.observations ?? []) {
      if (!topicKeys.has(observation.topic_key)) continue;
      const current = map.get(observation.topic_key);
      if (!current || observation.id > current.id)
        map.set(observation.topic_key, observation);
    }
    return { ok: true, map };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function detectProject() {
  const config = join(ROOT, '.engram/config.json');
  if (existsSync(config)) {
    try {
      const name = JSON.parse(readFileSync(config, 'utf8')).project_name;
      if (typeof name === 'string' && name.trim()) return name.trim();
    } catch {
      // A malformed project config is not a reason to guess silently; fall through to the directory.
    }
  }
  return ROOT.split('/').pop();
}

// --- cli ---------------------------------------------------------------------------------------

function parseArgs(argv) {
  const options = {
    dryRun: false,
    all: false,
    quiet: false,
    preserve: true,
    only: null,
    project: null,
    help: false
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--dry-run') options.dryRun = true;
    else if (arg === '--all') options.all = true;
    else if (arg === '--quiet') options.quiet = true;
    else if (arg === '--no-preserve') options.preserve = false;
    else if (arg === '--help' || arg === '-h') options.help = true;
    else if (arg === '--only')
      options.only = (argv[++index] ?? '')
        .split(',')
        .map(value => value.trim())
        .filter(Boolean);
    else if (arg.startsWith('--only='))
      options.only = arg
        .slice('--only='.length)
        .split(',')
        .map(value => value.trim())
        .filter(Boolean);
    else if (arg === '--project') options.project = argv[++index] ?? null;
    else if (arg.startsWith('--project='))
      options.project = arg.slice('--project='.length);
    else return { error: `unknown option ${arg}` };
  }
  if (options.only?.some(value => !/^\d{1,4}$/.test(value)))
    return { error: '--only takes task numbers, for example --only 141,142' };
  return { options };
}

const USAGE =
  'usage: node scripts/odd-mirror.mjs [--dry-run] [--all | --only NNN[,NNN]] [--project NAME] [--no-preserve] [--quiet]';

function main(argv) {
  const parsed = parseArgs(argv);
  if (parsed.error) {
    console.error(`odd-mirror: ${parsed.error}\n${USAGE}`);
    return 1;
  }
  const { options } = parsed;
  if (options.help) {
    console.log(USAGE);
    return 0;
  }
  if (!existsSync(INDEX)) {
    console.error(`odd-mirror: no task index at ${INDEX}`);
    return 1;
  }

  const project = options.project ?? detectProject();
  const rows = parseIndex(readFileSync(INDEX, 'utf8'));
  // A document with no index row cannot be mirrored: the index is what declares the feature's state,
  // and guessing it from the document alone would invent the very progress the sidebar reports.
  const indexed = new Set(rows.map(row => String(Number(row.number))));
  for (const file of readdirSync(TASKS).sort()) {
    const number = /^(\d{1,4})-.*\.md$/.exec(file)?.[1];
    if (!number || indexed.has(String(Number(number)))) continue;
    console.error(
      `odd-mirror: note — odd/tasks/${file} has no row in odd/tasks/INDEX.md, so it cannot be mirrored`
    );
  }
  const selected = rows.filter(row => {
    if (options.only)
      return options.only.map(Number).includes(Number(row.number));
    if (options.all) return true;
    return !isDoneState(row.estado);
  });
  if (selected.length === 0) {
    console.error(
      'odd-mirror: nothing selected — the index has no row this run would mirror'
    );
    return 1;
  }

  const prepared = [];
  for (const row of selected) {
    const path = join(TASKS, row.file);
    if (!existsSync(path)) {
      console.error(
        `odd-mirror: ${featureId(row)}: no document at odd/tasks/${row.file}`
      );
      continue;
    }
    const markdown = readFileSync(path, 'utf8');
    const title = docTitle(markdown, row.number);
    const { tasks, reason } = parseTasks(markdown);
    if (!title || tasks.length === 0) {
      console.error(
        `odd-mirror: ${featureId(row)}: skipped — ${reason ?? 'no title heading'}`
      );
      continue;
    }
    const statuses = resolveStatuses(tasks, row.estado);
    prepared.push({
      row,
      topicKey: `odd/${featureId(row)}/tasks`,
      title,
      tasks,
      statuses
    });
  }
  if (prepared.length === 0) {
    console.error(
      'odd-mirror: no feature could be projected; nothing was written'
    );
    return 1;
  }

  if (options.dryRun) {
    for (const item of prepared) {
      const content = renderMirror({
        ...item,
        file: item.row.file,
        estado: item.row.estado,
        source: ''
      });
      if (!options.quiet) {
        console.log(
          `--- odd/${featureId(item.row)}/tasks -------------------------------`
        );
        process.stdout.write(content);
      }
    }
    console.log(
      `\nodd-mirror: ${prepared.length} feature(s) projected, nothing written (--dry-run)`
    );
    return 0;
  }

  if (!daemonRunning()) {
    console.error(
      'odd-mirror: the Engram daemon is not running (engram ps did not say `running`); start it with `engram serve`, then re-run'
    );
    return 2;
  }
  const topics = new Set(prepared.map(item => item.topicKey));
  const stored = existing(topics, project);
  if (!stored.ok) {
    console.error(
      `odd-mirror: could not read the existing memories, so nothing was written: ${stored.error}`
    );
    return 2;
  }

  let written = 0;
  let unchanged = 0;
  for (const item of prepared) {
    const previous = stored.map.get(item.topicKey);
    const source = options.preserve ? previousSource(previous?.content) : '';
    const content = renderMirror({
      ...item,
      file: item.row.file,
      estado: item.row.estado,
      source
    });
    if (previous && previous.content === content) {
      unchanged += 1;
      if (!options.quiet)
        console.log(`same  ${featureId(item.row)}: already mirrored`);
      continue;
    }
    const saved = run('engram', [
      'save',
      item.title,
      content,
      '--type',
      previous?.type ?? 'architecture',
      '--project',
      project,
      '--topic',
      item.topicKey
    ]);
    if (!saved.ok) {
      console.error(
        `odd-mirror: ${featureId(item.row)}: engram save failed — ${(saved.stderr || saved.stdout).trim()}`
      );
      continue;
    }
    written += 1;
    const counts = {};
    for (const status of item.statuses)
      counts[status] = (counts[status] ?? 0) + 1;
    if (!options.quiet) {
      const progress = Object.entries(counts)
        .map(([status, count]) => `${count} ${status}`)
        .join(', ');
      console.log(
        `write ${featureId(item.row)}: ${item.tasks.length} task(s) (${progress}) → ${item.topicKey}`
      );
    }
  }
  console.log(
    `\nodd-mirror: ${written} written, ${unchanged} unchanged, ${prepared.length - written - unchanged} failed — project ${project}`
  );
  return written + unchanged === prepared.length ? 0 : 1;
}

if (
  import.meta.url === `file://${process.argv[1]}` ||
  process.argv[1]?.endsWith('odd-mirror.mjs')
) {
  process.exitCode = main(process.argv.slice(2));
}
