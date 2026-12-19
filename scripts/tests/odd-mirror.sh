#!/usr/bin/env bash
# `scripts/odd-mirror.mjs` projects a task document into the canonical shape the Engram sidebar
# parses, under the topic key it looks for, without losing the memory it found there. These cases judge
# exactly that from the outside: the document it prints, the arguments `engram save` receives, and the
# exit code when there is nothing to write.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

if ! command -v node >/dev/null 2>&1; then
  echo "skip  node is not on PATH"
  exit 0
fi

# `build_repo` provides the fixture repository and an `engram` stub on PATH. The mirror needs three
# commands the stub does not have: `export` (what is already in memory) and `save` (what it writes) —
# plus a `ps` that can report a stopped daemon. Everything is recorded, so a case reads the exact
# arguments and the exact content of one save.
build_repo
cp "$REPO_ROOT/scripts/odd-mirror.mjs" "$MAIN/scripts/"
mkdir -p "$WORK/saved"

cat >"$WORK/bin/engram" <<'STUB'
#!/usr/bin/env bash
set -uo pipefail
case "${1:-}" in
  ps)
    if [ "${ENGRAM_PS:-running}" = "down" ]; then
      echo "engram daemon: not running"
    else
      echo "engram daemon: running (pid 1) on port 7437"
    fi
    ;;
  search)
    echo "Found 1 memory for '${2:-}'"
    ;;
  export)
    if [ -n "${ENGRAM_EXPORT_JSON:-}" ] && [ -f "$ENGRAM_EXPORT_JSON" ]; then
      cp "$ENGRAM_EXPORT_JSON" "$2"
    else
      printf '{"version":"0.2.0","sessions":[],"observations":[]}' >"$2"
    fi
    ;;
  save)
    # save <title> <content> --type T --project P --topic K
    title=$2
    content=$3
    shift 3
    count=$(( $(cat "$ENGRAM_SAVE_DIR/count" 2>/dev/null || echo 0) + 1 ))
    printf '%s' "$count" >"$ENGRAM_SAVE_DIR/count"
    printf '%s' "$content" >"$ENGRAM_SAVE_DIR/$count.content"
    printf 'save\t%d\nTITLE\t%s\n' "$count" "$title" >>"$ENGRAM_SAVE_LOG"
    while [ "$#" -gt 0 ]; do
      case "$1" in
        --type|--project|--topic) printf '%s\t%s\n' "${1#--}" "$2" >>"$ENGRAM_SAVE_LOG"; shift 2 ;;
        *) shift ;;
      esac
    done
    echo "Memory saved: #1 \"$title\""
    ;;
  *)
    echo "engram stub: unhandled command ${1:-}" >&2
    ;;
esac
exit 0
STUB
chmod +x "$WORK/bin/engram"
export ENGRAM_SAVE_LOG="$WORK/saved.log"
export ENGRAM_SAVE_DIR="$WORK/saved"
: >"$ENGRAM_SAVE_LOG"

# The fixture index is replaced wholesale: one open feature with a commit column, one delivered
# feature, one delivered feature whose prose mentions parked work, and one document with no Tasks
# section. The documents `build_repo` writes beyond these are removed so the notes about unindexed
# documents do not drown the output of every case.
rm -f "$MAIN"/odd/tasks/10[4-9]-*.md

cat >"$MAIN/odd/tasks/INDEX.md" <<'MD'
# Índice de tareas

| # | tarea | estado | desde | último commit |
| --- | --- | --- | --- | --- |
| 100 | [alpha](100-alpha.md) | in progress (T1 of 2) | 2026-12-10 | — |
| 101 | [beta](101-beta.md) | delivered | 2026-12-11 | `abc1234` |
| 102 | [gamma](102-gamma.md) | delivered (T1) | 2026-12-12 | `abc1234` |
| 103 | [empty](103-empty.md) | in progress | 2026-12-12 | — |
MD

cat >"$MAIN/odd/tasks/100-alpha.md" <<'MD'
# 100 — Alpha feature

## Specs

- **S1** — verbatim.

## Tasks

| ID  | Specs | What it delivers                       | Route  | Commit    |
| --- | ----- | -------------------------------------- | ------ | --------- |
| T1  | S1    | the first half of the work             | inline | `def5678` |
| T2  | S1    | the second half, still unwritten       | inline | —         |

## Log

- **L1** — fixture.
MD

cat >"$MAIN/odd/tasks/101-beta.md" <<'MD'
# 101 — Beta feature

## Tasks

- **T1 · S1** — a delivered bullet task. Route: writer. Commit: `abc1234`.

## Log

- **L1** — fixture.
MD

cat >"$MAIN/odd/tasks/102-gamma.md" <<'MD'
# 102 — Gamma feature

## Tasks

- **T1 · S1** — parked work finished in a later session, which is prose about the work and not its
  state.

## Log

- **L1** — fixture.
MD

cat >"$MAIN/odd/tasks/103-empty.md" <<'MD'
# 103 — Empty

## Specs

- **S1** — no tasks here.

## Log

- **L1** — fixture.
MD

mirror() {
  ( cd "$MAIN" && node scripts/odd-mirror.mjs "$@" )
}

saves() {
  grep -c '^save	' "$ENGRAM_SAVE_LOG" 2>/dev/null || true
}

# --- dry run prints the canonical document and writes nothing -----------------------------------

if mirror --dry-run --only 100 >"$WORK/out" 2>"$WORK/err"; then pass "dry run exits 0"; else
  fail "dry run exits 0 (exit $?)"
  sed 's/^/      /' "$WORK/err" >&2
fi

expect_contains "dry run prints the canonical heading" "$WORK/out" "# ODD Feature: Alpha feature"
expect_contains "dry run prints the Tasks section" "$WORK/out" "## Tasks"
expect_contains "a task with commit evidence is done" "$WORK/out" '- [x] `T1` **done** — the first half of the work'
expect_contains "an unproven task is the one in progress" "$WORK/out" '- [ ] `T2` **in_progress** — the second half, still unwritten'
expect_contains "the index state is quoted, not invented" "$WORK/out" "in progress (T1 of 2)"
if [ "$(saves)" -eq 0 ]; then pass "dry run writes nothing"; else fail "dry run writes nothing"; fi

# The sidebar's own line grammar, spelled out: a dry run that does not match it is the bug this
# script exists to avoid.
if grep -qE '^- \[[ x]\] `[^`]+` \*\*[^*]+\*\* — \S' "$WORK/out"; then
  pass "every task line matches the canonical grammar"
else
  fail "every task line matches the canonical grammar"
  sed 's/^/      /' "$WORK/out" >&2
fi

if [ "$(grep -c '^# ODD Feature:' "$WORK/out")" -eq 1 ] && [ "$(grep -c '^## Tasks$' "$WORK/out")" -eq 1 ]; then
  pass "one feature heading and one Tasks section"
else
  fail "one feature heading and one Tasks section"
  sed 's/^/      /' "$WORK/out" >&2
fi

# --- a delivered feature shows every task done, and prose about parked work is not a state -------

mirror --dry-run --only 101 >"$WORK/out" 2>"$WORK/err"
expect_contains "a delivered feature is done" "$WORK/out" '- [x] `T1` **done** — a delivered bullet task.'

mirror --dry-run --only 102 >"$WORK/out" 2>"$WORK/err"
expect_contains "prose about parked work does not park the task" "$WORK/out" '- [x] `T1` **done** — parked work finished in a later session'

# --- a document with no Tasks section is skipped, and nothing selected is an error ---------------

mirror --dry-run --only 103 >"$WORK/out" 2>"$WORK/err"
if [ "$?" -eq 1 ]; then pass "no task line exits 1"; else fail "no task line exits 1"; fi
expect_contains "the skip names the document" "$WORK/err" "103-empty: skipped"
expect_contains "the skip names the reason" "$WORK/err" 'no `## Tasks` section'

# --- a document with no index row is named, because the index declares its state -----------------

cp "$MAIN/odd/tasks/103-empty.md" "$MAIN/odd/tasks/104-orphan.md"
mirror --dry-run --only 100 >"$WORK/out" 2>"$WORK/err"
expect_contains "an unindexed document is named" "$WORK/err" "odd/tasks/104-orphan.md has no row in odd/tasks/INDEX.md"
rm "$MAIN/odd/tasks/104-orphan.md"

# --- writing: the topic key the sidebar reads, and the memory it found kept under Source ---------

cat >"$WORK/previous.json" <<'JSON'
{
  "version": "0.2.0",
  "sessions": [],
  "observations": [
    {
      "id": 7,
      "type": "architecture",
      "title": "Alpha feature delivery",
      "project": "camcraft",
      "topic_key": "odd/100-alpha/tasks",
      "content": "**What**: the narrative this mirror must not destroy.\n\n## Tasks\n\nstale checklist\n\n# ODD Feature: something else"
    }
  ]
}
JSON
export ENGRAM_EXPORT_JSON="$WORK/previous.json"
mkdir -p "$MAIN/.engram"
printf '{"project_name":"camcraft"}' >"$MAIN/.engram/config.json"

if mirror --only 100 >"$WORK/out" 2>"$WORK/err"; then pass "write exits 0"; else
  fail "write exits 0 (exit $?)"
  sed 's/^/      /' "$WORK/err" >&2
fi

expect_contains "the topic key is the one the sidebar parses" "$ENGRAM_SAVE_LOG" $'topic\todd/100-alpha/tasks'
expect_contains "the project comes from .engram/config.json" "$ENGRAM_SAVE_LOG" $'project\tcamcraft'
expect_contains "the stored type is kept" "$ENGRAM_SAVE_LOG" $'type\tarchitecture'
expect_contains "the previous narrative is kept" "$ENGRAM_SAVE_DIR/1.content" "**What**: the narrative this mirror must not destroy."
expect_contains "an old feature heading is renamed" "$ENGRAM_SAVE_DIR/1.content" "# ODD Feature (previous): something else"
expect_contains "an old Tasks heading is renamed" "$ENGRAM_SAVE_DIR/1.content" "## Tasks (previous)"

# A second `## Tasks` from the old memory would make the sidebar drop the whole feature, so the count
# is the assertion: exactly one real section, in every saved document.
if [ "$(grep -c '^## Tasks$' "$ENGRAM_SAVE_DIR/1.content")" -eq 1 ]; then
  pass "the saved document has exactly one Tasks section"
else
  fail "the saved document has exactly one Tasks section"
  sed 's/^/      /' "$ENGRAM_SAVE_DIR/1.content" >&2
fi

# --- a second run over unchanged documents writes nothing ---------------------------------------

# Feeding the mirror its own output back as the stored memory is the state a re-run finds in Engram;
# rewriting text nobody changed would bump a revision for nothing.
cp "$ENGRAM_SAVE_DIR/1.content" "$WORK/written.txt"
python3 - "$WORK/written.txt" >"$WORK/same.json" <<'JSONOUT'
import json, sys
content = open(sys.argv[1], encoding="utf-8").read()
print(json.dumps({"version": "0.2.0", "sessions": [], "observations": [
    {"id": 7, "type": "architecture", "title": "Alpha", "project": "camcraft",
     "topic_key": "odd/100-alpha/tasks", "content": content}]}))
JSONOUT
export ENGRAM_EXPORT_JSON="$WORK/same.json"
: >"$ENGRAM_SAVE_LOG"
rm -f "$ENGRAM_SAVE_DIR"/*.content "$ENGRAM_SAVE_DIR/count"
mirror --only 100 >"$WORK/out" 2>"$WORK/err"
expect_contains "an unchanged document is reported as same" "$WORK/out" "already mirrored"
if [ "$(saves)" -eq 0 ]; then pass "an unchanged document is not rewritten"; else fail "an unchanged document is not rewritten"; fi
export ENGRAM_EXPORT_JSON="$WORK/previous.json"

# --- a stopped daemon is a refusal, not an empty write -------------------------------------------

: >"$ENGRAM_SAVE_LOG"
ENGRAM_PS=down mirror --only 101 >"$WORK/out" 2>"$WORK/err"
status=$?
if [ "$status" -eq 2 ]; then pass "a stopped daemon exits 2"; else fail "a stopped daemon exits 2 (exit $status)"; fi
expect_contains "the refusal says how to start it" "$WORK/err" "engram serve"
if [ "$(saves)" -eq 0 ]; then pass "the refusal wrote nothing"; else fail "the refusal wrote nothing"; fi

summary
