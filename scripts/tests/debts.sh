#!/usr/bin/env bash
# Behaviour tests for `scripts/check-debts.sh`, the gate over `odd/debts.md` and over the debt markers
# of the tracked tree.
#
# The gate exists so that a debt nobody wrote down cannot stay invisible, so every rule of task 142 S4
# gets a case that proves it *fails*: the exact defect line, the summary and the exit code, not merely
# "the command was not happy". The registry under test is a throwaway fixture built here — the real
# `odd/debts.md` grows a row every time a debt is declared, and a test that read it would go red for a
# reason that is not this gate. The one property a fixture cannot prove is the one S4 asks for — that
# the gate is born green on the real tree — so it is the one case that reads the real repository.
#
# It follows the convention of `scripts/tests/*.sh`: `common.sh` supplies the assertions and the
# `mktemp -d` work directory, `scripts/test-worktree-tooling.sh` picks the file up because it runs
# every `scripts/tests/*.sh`, and nothing is ever written inside the repository. The fixture is a git
# repository because the gate asks git which files are tracked.
#
# The fixture's marker lines are written through a quoted `printf`, never through a heredoc: this file
# is itself a tracked shell script, so a marker written here literally would be a debt of *this* file
# when the gate runs over the real tree. Inside the single quotes the gate reads a string, not a
# comment, which is exactly the distinction the marker rule draws.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"
# The fixture is a git repository and the gate asks git which files are tracked, so a caller's exported
# git environment (a pre-push hook exports GIT_DIR and friends) would point it at the real checkout.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_COMMON_DIR GIT_PREFIX

MAIN="$WORK/debts"
REG="$MAIN/odd/debts.md"
LIB="$MAIN/src/lib.rs"

# Exit codes and message shapes are what the CI step and `scripts/check.sh` consume, so they are
# asserted exactly. The gate has only two verdicts (0 and 1): a third one would be a crash, not a
# result.
expect_exit() {
  local label=$1 want=$2
  shift 2
  local status=0
  "$@" >"$WORK/out" 2>"$WORK/err" || status=$?
  if [ "$status" -eq "$want" ]; then pass "$label (exit $status)"; else
    fail "$label (expected exit $want, got $status)"
    sed 's/^/      /' "$WORK/err" >&2
  fi
}

# One defect means one line on stderr plus the summary line: counting them proves a case fails for the
# rule it names and for nothing else.
expect_err_lines() {
  local label=$1 want=$2
  local got
  got=$(wc -l <"$WORK/err")
  if [ "$got" -eq "$want" ]; then pass "$label ($want line(s) on stderr)"; else
    fail "$label (expected $want line(s) on stderr, got $got)"
    sed 's/^/      /' "$WORK/err" >&2
  fi
}

expect_empty() {
  local label=$1 file=$2
  if [ -s "$file" ]; then
    fail "$label ($file is not empty)"
    sed 's/^/      /' "$file" >&2
  else pass "$label"; fi
}

# The gate reads the tree it is run from, so the fixture is the working directory.
gate() {
  ( cd "$MAIN" && ./scripts/check-debts.sh )
}

# The registry in the shape `odd/debts.md` publishes: one row per debt, seven cells, the id and the
# state bare. Two rows so that `abierta` and `pagada` both exist and a case can move either.
write_registry() {
  cat >"$REG" <<'MD'
# Deuda técnica — registro (fixture del arnés)

Este archivo **no es** `odd/debts.md`: es el registro de relleno que escribe
`scripts/tests/debts.sh` para que el gate tenga algo que leer. No lo tomes por la deuda real.

| id | clase | qué la produce | tamaño | evidencia | se paga en | estado |
| --- | --- | --- | --- | --- | --- | --- |
| DEBT-001 | 4 | el paso de Rust del gate | una línea | medido en `08ee286`: `src/lib.rs:1` | la unidad que toque el gate | abierta |
| DEBT-002 | 3 | un artefacto que falta | un artefacto | medido en `08ee286`: `src/lib.rs:2` | la unidad que cierre la cláusula | pagada |
MD
}

# The line the row with <id> sits on, so a defect can be asserted with its `file:line` and not only by
# its text. A row's line moves whenever the fixture's rows change.
row_line() {
  grep -n "^| $1 |" "$REG" | cut -d: -f1 | head -1
}

# A repository-shaped tree: the gate, the registry with its two rows, and one source file whose
# markers the registry names by id. Committed, because the marker scan reads `git ls-files`.
build_fixture() {
  rm -rf "$MAIN"
  mkdir -p "$MAIN/scripts" "$MAIN/odd" "$MAIN/src"
  cp "$REPO_ROOT/scripts/check-debts.sh" "$MAIN/scripts/"
  chmod +x "$MAIN/scripts/check-debts.sh"
  write_registry
  printf '%s\n' \
    '// TODO(DEBT-001): the one marker the registry names' \
    'fn one() {}' \
    'fn two() {}' >"$LIB"
  git -C "$MAIN" init -q
  git -C "$MAIN" add -A
  git -C "$MAIN" -c user.email=t@t -c user.name=t commit -qm init
}

# A marker added to the only source file. It is staged and not committed: `git ls-files` already lists
# it, and that is the whole point — a debt is a debt before it is committed.
add_marker() {
  printf '%s\n' "$1" >>"$LIB"
  git -C "$MAIN" add -A
}

# ---------------------------------------------------------------- the passing case
build_fixture
expect_ok "the fixture registry and its one marker pass" gate
expect_contains "the pass line names what it counted" "$WORK/out" \
  "debts ok: 2 row(s), 1 marker(s), 2 evidence citation(s)"
expect_empty "the pass line is the only output" "$WORK/err"

# S4: the gate is born green on the tree as it is. This is the one case the fixture cannot make: it
# reads the real registry and the real tracked files.
echo "== the real tree passes =="
expect_ok "the real registry passes" run_in "$REPO_ROOT" ./scripts/check-debts.sh
expect_contains "the real pass line carries the shape of its siblings" "$WORK/out" "debts ok: "
expect_contains "the real tree carries no live marker" "$WORK/out" ", 0 marker(s), "

# ---------------------------------------------------------------- S4a: markers
build_fixture
add_marker '// FIXME: nobody registered me'
expect_exit "a marker with no id fails" 1 gate
expect_contains "a bare marker is reported as unregistered" "$WORK/err" \
  "unregistered  src/lib.rs:4  «FIXME» names no DEBT id"
expect_contains "the summary counts one defect" "$WORK/err" \
  "1 defect(s) in odd/debts.md and the tracked tree"
expect_err_lines "the bare marker is the only defect" 2

build_fixture
add_marker '// HACK(DEBT-009): nobody wrote that row'
expect_exit "a marker naming an id with no row fails" 1 gate
expect_contains "an unknown id is reported as unregistered" "$WORK/err" \
  "unregistered  src/lib.rs:4  DEBT-009 names no row in odd/debts.md"
expect_err_lines "the unknown id is the only defect" 2

# The marker rule reads comments. A marker inside a string literal is data the program matches or
# prints, not a claim on the code — and the registry measured exactly that shape as the only
# occurrences the tree had when the gate was written.
build_fixture
add_marker 'let note = "TODO: this is data, not debt";'
expect_ok "a marker inside a string literal is not a debt" gate

# The escape hatch is the one `scripts/check-docs.sh` already uses: a line that quotes a marker on
# purpose is not a marker.
build_fixture
add_marker '// quoting the convention to define it: TODO debts-check: ignore'
expect_ok "an escaped line is not a debt" gate

# A marker in a file the tree does not track is nobody's debt yet: `git ls-files` is the interface.
build_fixture
printf '%s\n' '// TODO: an untracked draft' >"$MAIN/src/draft.rs"
expect_ok "an untracked file is not read" gate

# ---------------------------------------------------------------- S4c: a paid row
build_fixture
add_marker '// TODO(DEBT-002): the debt this row says is paid'
expect_exit "a paid row with a live marker fails" 1 gate
expect_contains "the paid row is named" "$WORK/err" \
  "paid  src/lib.rs:4  DEBT-002 is pagada and its marker is still in the tree"
expect_err_lines "the live paid marker is the only defect" 2

# ---------------------------------------------------------------- S4b: the rows
build_fixture
sed -i 's/| la unidad que cierre la cláusula | pagada |$/| pagada |/' "$REG"
line=$(row_line DEBT-002)
expect_exit "a row with six cells fails" 1 gate
expect_contains "the short row is reported as a cell count" "$WORK/err" \
  "cells  odd/debts.md:$line  expected 7 cells, found 6"
expect_err_lines "the short row is the only defect" 2

build_fixture
sed -i 's/| una línea |/| |/' "$REG"
line=$(row_line DEBT-001)
expect_exit "a row with an empty cell fails" 1 gate
expect_contains "the empty cell is named" "$WORK/err" \
  "empty  odd/debts.md:$line  cell «tamaño» is empty"
expect_err_lines "the empty cell is the only defect" 2

build_fixture
sed -i 's/| una línea |/| — |/' "$REG"
line=$(row_line DEBT-001)
expect_exit "a row whose cell is a dash fails" 1 gate
expect_contains "the dash cell is named" "$WORK/err" \
  "dash  odd/debts.md:$line  cell «tamaño» is «—», a placeholder is not a value"
expect_err_lines "the dash cell is the only defect" 2

build_fixture
sed -i 's/^| DEBT-001 | 4 |/| DEBT-001 | 5 |/' "$REG"
line=$(row_line DEBT-001)
expect_exit "a class outside 1-4 fails" 1 gate
expect_contains "the class is reported" "$WORK/err" \
  "class  odd/debts.md:$line  «5» is not one of the four classes (1, 2, 3, 4)"
expect_err_lines "the class is the only defect" 2

build_fixture
sed -i 's/| abierta |$/| cerrada |/' "$REG"
line=$(row_line DEBT-001)
expect_exit "an unknown state fails" 1 gate
expect_contains "the state is reported" "$WORK/err" \
  "state  odd/debts.md:$line  «cerrada» is not one of the two states (abierta, pagada)"
expect_err_lines "the state is the only defect" 2

build_fixture
sed -i 's/^| DEBT-002 | 3 |/| DEBT-001 | 3 |/' "$REG"
line=$(grep -n '^| DEBT-001 |' "$REG" | cut -d: -f1 | tail -1)
first=$(row_line DEBT-001)
expect_exit "a repeated id fails" 1 gate
expect_contains "the second row is reported as a duplicate" "$WORK/err" \
  "duplicate  odd/debts.md:$line  DEBT-001 already has a row at line $first"
expect_err_lines "the duplicate is the only defect" 2

build_fixture
sed -i 's/^| DEBT-002 | 3 |/| DEBT-02 | 3 |/' "$REG"
line=$(row_line DEBT-02)
expect_exit "an id that is not DEBT- plus three digits fails" 1 gate
expect_contains "the id shape is reported" "$WORK/err" \
  "id  odd/debts.md:$line  «DEBT-02» is not DEBT- and three digits"
expect_err_lines "the malformed id is the only defect" 2

# ---------------------------------------------------------------- S3: the evidence
# The registry's own `path:line` evidence is unguarded by the citations gate, which excludes `odd/` as
# a record; these are the two halves of what this gate can cheaply check instead.
build_fixture
sed -i 's|`src/lib.rs:1`|`src/missing.rs:1`|' "$REG"
line=$(row_line DEBT-001)
expect_exit "evidence naming a file the tree does not have fails" 1 gate
expect_contains "the unresolved citation is reported" "$WORK/err" \
  'citation  odd/debts.md:'"$line"'  `src/missing.rs:1` does not resolve from the repository root'
expect_err_lines "the unresolved citation is the only defect" 2

build_fixture
sed -i 's|`src/lib.rs:2`|`src/lib.rs:99`|' "$REG"
line=$(row_line DEBT-002)
expect_exit "evidence naming a line past EOF fails" 1 gate
expect_contains "the past-EOF citation is reported" "$WORK/err" \
  'line  odd/debts.md:'"$line"'  `src/lib.rs:99` is past EOF (the file has 3 lines)'
expect_err_lines "the past-EOF citation is the only defect" 2

# ---------------------------------------------------------------- nothing to read
build_fixture
rm -f "$REG"
expect_exit "a missing registry fails" 1 gate
expect_contains "the missing registry is reported" "$WORK/err" \
  "missing  odd/debts.md  the registry does not exist"
expect_err_lines "the missing registry is the only defect" 2

summary
