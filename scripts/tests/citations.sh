#!/usr/bin/env bash
# Behaviour tests for `scripts/check-citations.sh`, the gate over the `path:line` citations the
# documentation carries.
#
# The gate exists to fail when a citation names a file the tree does not have or a line the file does
# not reach, so every rule gets a case that proves it *fails*: the exact defect line, the exact
# summary and the exit code, not merely "the command was not happy". The counterpart cases prove what
# the gate must *not* do — a fenced example, a marked line, an absolute path, a citation without a
# line and a bare `:N` with no anchor do not become defects — because a gate that overstates itself
# is worse than none. The tree under test is a throwaway fixture built here, with its own `git init`
# (`git ls-files` is the interface the gate reads) and with files that only exist to share a suffix.
#
# It follows the convention of `scripts/tests/*.sh`: `common.sh` supplies the assertions and the
# `mktemp -d` work directory, `scripts/test-worktree-tooling.sh` picks the file up because it runs
# every `scripts/tests/*.sh`, and nothing is ever written inside the repository.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

MAIN="$WORK/citations"
DOC="$MAIN/docs/page.md"

# Exit codes and message shapes are what the CI step and `scripts/check.sh` consume, so they are
# asserted exactly. The gate has only two verdicts (0 and 1): a third one would be a crash.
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
  ( cd "$MAIN" && ./scripts/check-citations.sh )
}

# A repository-shaped tree: the gate, a three-line C-like file, a four-line one that only the crate's
# own path names, a root file a page may name without its directory (`justfile`), three files that share
# a suffix (two `util.rs`, two `document.rs`, so those names alone name no single file), and one tracked
# markdown page whose body each case rewrites. `git ls-files` is how the gate finds both the pages and
# the files they cite, so the fixture really is a repository.
build_fixture() {
  rm -rf "$MAIN"
  mkdir -p "$MAIN/scripts" "$MAIN/docs" "$MAIN/src" "$MAIN/prev" \
    "$MAIN/src-tauri/crates/cam-store/src" "$MAIN/other/src"
  cp "$REPO_ROOT/scripts/check-citations.sh" "$MAIN/scripts/"
  chmod +x "$MAIN/scripts/check-citations.sh"
  printf 'one\ntwo\nthree\n' >"$MAIN/src/lib.rs"
  printf 'alpha\nbeta\ngamma\ndelta\n' >"$MAIN/src-tauri/crates/cam-store/src/document.rs"
  printf 'x\n' >"$MAIN/src/util.rs"
  printf 'x\n' >"$MAIN/other/src/util.rs"
  printf 'x\n' >"$MAIN/other/document.rs"
  printf 'recipe:\n\tpnpm tauri dev\n' >"$MAIN/justfile"
  # A second file of the same name in a subdirectory: the root one is still the one a bare name means.
  printf 'old recipe:\n' >"$MAIN/prev/justfile"
  printf 'Placeholder: `src/lib.rs:1`.\n' >"$DOC"
  git -C "$MAIN" init -q
  git -C "$MAIN" add -A
  git -C "$MAIN" -c user.email=t@t -c user.name=t commit -qm init
}

# The page body is the whole input of every case, so it is rewritten instead of patched: no case can
# be explained by a previous one.
page() {
  printf '%s\n' "$1" >"$DOC"
}

# ---------------------------------------------------------------- a citation that holds
build_fixture
page 'Correcto: `src/lib.rs:2` y el rango `src/lib.rs:1-3`.'
expect_exit "a citation inside the file passes" 0 gate
expect_contains "the pass line counts both citations" "$WORK/out" "citations ok: 2 verified, 0 skipped"
expect_empty "a passing citation prints no defect" "$WORK/err"

# `odd/` and `docs/old/` describe the tree as it was when they were written — task records and
# retired documentation — so the gate does not judge them, and the summary says how many pages it left
# out instead of counting them as verified. A live page under `docs/` outside `docs/old/` stays in
# scope, which the cases above already prove on `docs/page.md`.
build_fixture
page 'Sin citas.'
mkdir -p "$MAIN/odd/tasks" "$MAIN/docs/old"
printf 'Registro: `src/lib.rs:9`.\n' >"$MAIN/odd/tasks/001-old.md"
printf 'Viejo: `src/lib.rs:9`.\n' >"$MAIN/docs/old/old.md"
git -C "$MAIN" add -A
git -C "$MAIN" -c user.email=t@t -c user.name=t commit -qm historical
expect_exit "a broken citation in a historical record does not fail" 0 gate
expect_contains "the excluded pages are counted in the summary" "$WORK/out" \
  "0 verified, 0 skipped (0 bare with no anchor, 0 ambiguous, 0 unanchored), 1 file(s) judged, 2 excluded (odd/, docs/old/)"
expect_empty "a historical record prints no defect" "$WORK/err"

# The docs cite a crate from the crate's own root (`cam-store/src/document.rs`) while the file lives
# under `src-tauri/crates/`, so a citation resolves to the one tracked file whose path ends with it.
build_fixture
page 'Lee `cam-store/src/document.rs:4`.'
expect_exit "a crate-relative citation resolves to its file" 0 gate
expect_contains "the crate-relative citation is verified" "$WORK/out" "citations ok: 1 verified, 0 skipped"

# ---------------------------------------------------------------- what it must reject
build_fixture
page 'Pasado el final: `src/lib.rs:9`.'
expect_exit "a line past EOF fails" 1 gate
expect_contains "a line past EOF is reported as line" "$WORK/err" \
  "line  docs/page.md:1  \`src/lib.rs:9\` line 9 is past EOF (the file has 3 lines)"
expect_contains "the failing summary counts one defect" "$WORK/err" "1 defect(s) in citations"
expect_err_lines "a line past EOF is the only defect" 2

build_fixture
page 'Una línea imposible: `src/lib.rs:0`.'
expect_exit "line 0 fails" 1 gate
expect_contains "line 0 is reported as out of range" "$WORK/err" \
  "line  docs/page.md:1  \`src/lib.rs:0\` line 0 is out of range (the file has 3 lines)"
expect_err_lines "line 0 is the only defect" 2

build_fixture
page 'Rango invertido: `src/lib.rs:3-1`.'
expect_exit "an inverted range fails" 1 gate
expect_contains "an inverted range is reported as line" "$WORK/err" \
  "line  docs/page.md:1  \`src/lib.rs:3-1\` the range is inverted (3 > 1)"
expect_err_lines "an inverted range is the only defect" 2

build_fixture
page 'Rango largo: `src/lib.rs:2-4`.'
expect_exit "a range past EOF fails" 1 gate
expect_contains "a range past EOF names the last line" "$WORK/err" \
  "line  docs/page.md:1  \`src/lib.rs:2-4\` line 4 is past EOF (the file has 3 lines)"
expect_err_lines "a range past EOF is the only defect" 2

build_fixture
page 'No existe: `src/nope.rs:1`.'
expect_exit "a citation naming a missing file fails" 1 gate
expect_contains "a missing file is reported as missing" "$WORK/err" \
  "missing  docs/page.md:1  \`src/nope.rs:1\` names no tracked file"
expect_err_lines "a missing file is the only defect" 2

# A missing file followed by a bare continuation is one defect, not two: the full `path:N` is the
# citation that names no file, and the `:N` after it belongs to that anchor — printed as a skip, the
# way a bare span on any other anchor this gate cannot read is, instead of reading as a second,
# unrelated error.
build_fixture
page 'Ancla rota (`src/nope.rs:1`, `:9`).'
expect_exit "a missing anchor with a continuation fails once" 1 gate
expect_contains "the missing file is the defect" "$WORK/err" \
  "missing  docs/page.md:1  \`src/nope.rs:1\` names no tracked file"
expect_contains "the continuation is reported as belonging to the missing anchor" "$WORK/out" \
  "unanchored  docs/page.md:1: :9"
expect_err_lines "the missing anchor is one defect, not two" 2
expect_contains "the continuation is counted as skipped, not as a defect" "$WORK/err" \
  "1 defect(s) in citations (0 verified, 1 skipped (0 bare with no anchor, 0 ambiguous, 1 unanchored)"

# The defect names the file the bare citation inherited, not just the `:N` the page happens to write.
build_fixture
page 'Continuación rota (`src/lib.rs:2`, `:9`).'
expect_exit "a bare continuation past EOF fails" 1 gate
expect_contains "a bare continuation is checked against its anchor" "$WORK/err" \
  "line  docs/page.md:1  \`src/lib.rs:9\` line 9 is past EOF (the file has 3 lines)"
expect_err_lines "a bare continuation is the only defect" 2

# ---------------------------------------------------------------- what it must not claim
# A bare `:N` inherits the file named by the nearest preceding full `path:N` on its line, which is the
# shape the docs write: `(`src-tauri/src/lib.rs:2264`, `:2304`)`.
build_fixture
page 'Continuación (`src/lib.rs:2`, `:3`).'
expect_exit "a bare continuation passes" 0 gate
expect_contains "the bare continuation is verified with its anchor" "$WORK/out" \
  "citations ok: 2 verified, 0 skipped"

build_fixture
page 'Suelta `:9` sin fichero que la nombre.'
expect_exit "an unattributable bare citation does not fail" 0 gate
expect_contains "an unattributable citation is reported on stdout" "$WORK/out" \
  "unattributable  docs/page.md:1: :9"
expect_contains "the summary counts it as skipped" "$WORK/out" "citations ok: 0 verified, 1 skipped"
expect_empty "an unattributable citation is not a defect" "$WORK/err"

# Two files share the suffix, so the citation names no single file: it is skipped, not failed, and it is
# *named* on stdout like an unattributable one, so a typo cannot live forever in silence.
build_fixture
page 'Ambigua: `src/util.rs:1`.'
expect_exit "an ambiguous suffix does not fail" 0 gate
expect_contains "an ambiguous suffix is printed" "$WORK/out" "ambiguous  docs/page.md:1: src/util.rs:1"
expect_contains "an ambiguous suffix is counted as such" "$WORK/out" \
  "citations ok: 0 verified, 1 skipped (0 bare with no anchor, 1 ambiguous, 0 unanchored)"
expect_empty "an ambiguous suffix is not a defect" "$WORK/err"

# A name without a directory resolves to the root file of that name when there is one — `prev/justfile`
# is the second file called `justfile` and does not win — so the citation is checked instead of being
# dropped. `document.rs` has no root file, so it is printed as ambiguous above: the same rule, applied
# without a special case for the missing `/`.
build_fixture
page 'Raíz: `justfile:1-2`.'
expect_exit "a root file named without its directory is checked" 0 gate
expect_contains "the root-file citation is verified" "$WORK/out" "citations ok: 1 verified, 0 skipped"
expect_empty "the root-file citation is not a defect" "$WORK/err"

build_fixture
page 'Ambigua sin directorio: `document.rs:1`.'
expect_exit "a no-directory name that ends two files does not fail" 0 gate
expect_contains "the no-directory ambiguous name is printed" "$WORK/out" \
  "ambiguous  docs/page.md:1: document.rs:1"
expect_contains "the no-directory ambiguous name is counted" "$WORK/out" \
  "citations ok: 0 verified, 1 skipped (0 bare with no anchor, 1 ambiguous, 0 unanchored)"
expect_empty "the no-directory ambiguous name is not a defect" "$WORK/err"

# A bare span whose anchor is not a claim about this tree (`outland.py` names no tracked file, so the
# `path:N` before it is not a citation) has no file to be checked against — but it is still a
# citation-shaped span, so it gets its own printed and counted class instead of falling out of the
# accounting between "not a claim" and the other skips.
build_fixture
page 'Fuera del árbol: `outland.py:5` y `:2`.'
expect_exit "a bare span on a foreign anchor does not fail" 0 gate
expect_contains "a bare span on a foreign anchor is printed" "$WORK/out" "unanchored  docs/page.md:1: :2"
expect_contains "a bare span on a foreign anchor is counted" "$WORK/out" \
  "citations ok: 0 verified, 1 skipped (0 bare with no anchor, 0 ambiguous, 1 unanchored)"
expect_empty "a bare span on a foreign anchor is not a defect" "$WORK/err"

# A comma-separated list is several citations of the same file, not one opaque span: every number is
# checked, and one bad number fails on its own.
build_fixture
page 'Lista: `src/lib.rs:1,3`.'
expect_exit "a comma list passes when every line is inside the file" 0 gate
expect_contains "every number of the comma list is counted" "$WORK/out" \
  "citations ok: 2 verified, 0 skipped"

build_fixture
page 'Lista rota: `src/lib.rs:1,9`.'
expect_exit "one bad number in a comma list fails" 1 gate
expect_contains "the bad number is the one reported" "$WORK/err" \
  "line  docs/page.md:1  \`src/lib.rs:9\` line 9 is past EOF (the file has 3 lines)"
expect_err_lines "the bad number is the only defect" 2

# The upper end of an en-dash range is written as its own span (``src/lib.rs:2`–`9``). It belongs to the
# citation on its left and is checked against the same file, instead of being read as a lone number and
# letting the lower end pass as the whole claim.
build_fixture
page 'Rango con guion: `src/lib.rs:1`–`3`.'
expect_exit "an en-dash range inside the file passes" 0 gate
expect_contains "the en-dash range is one citation" "$WORK/out" "citations ok: 1 verified, 0 skipped"

build_fixture
page 'Rango roto: `src/lib.rs:2`–`9`.'
expect_exit "an en-dash range past EOF fails" 1 gate
expect_contains "the en-dash range is checked against the file" "$WORK/err" \
  "line  docs/page.md:1  \`src/lib.rs:2-9\` line 9 is past EOF (the file has 3 lines)"
expect_err_lines "the en-dash range is the only defect" 2

# Only the typographic dash joins two spans. An ASCII `-` between a citation and a plain number is how
# a page writes "citation - 2024" (a year, a count), so it is not read as a range: the citation on the
# left is verified on its own and the number is not a citation end nobody claimed.
build_fixture
page 'Cita y año: `src/lib.rs:2` - `2024`.'
expect_exit "an ASCII hyphen between spans does not make a range" 0 gate
expect_contains "the citation is verified on its own, not as a range to 2024" "$WORK/out" \
  "citations ok: 1 verified, 0 skipped"
expect_empty "the ASCII-hyphen shape is not a defect" "$WORK/err"

# The count in the summary is the number of lines printed: the same broken citation twice on one line is
# one defect line, and the summary says one.
build_fixture
page 'Repetida: `src/lib.rs:9` y otra vez `src/lib.rs:9`.'
expect_exit "a repeated defect still fails" 1 gate
expect_err_lines "a repeated defect is printed once" 2
expect_contains "the summary counts printed lines" "$WORK/err" "1 defect(s) in citations"

build_fixture
page 'Sin línea: `src/lib.rs`.'
expect_exit "a path with no line is not a citation" 0 gate
expect_contains "a path with no line is not counted" "$WORK/out" "citations ok: 0 verified, 0 skipped"

build_fixture
page 'Fuera del repositorio: `/etc/passwd:1` y `https://example.com/x:1`.'
expect_exit "an absolute path and a URL are not citations" 0 gate
expect_contains "an absolute path and a URL are not counted" "$WORK/out" "citations ok: 0 verified, 0 skipped"

# A fenced block is an example, not a claim.
build_fixture
printf 'Un ejemplo:\n\n```rust\nsrc/lib.rs:9\n```\n\nY otro:\n\n~~~\n`src/lib.rs:9`\n~~~\n' >"$DOC"
expect_exit "a citation inside a fence is ignored" 0 gate
expect_contains "the fenced citation is not counted" "$WORK/out" "citations ok: 0 verified, 0 skipped"
expect_empty "the fenced citation is not a defect" "$WORK/err"

# The escape hatch of `check-docs.sh`, for the line that has to quote a citation on purpose.
build_fixture
page 'Roto a propósito: `src/lib.rs:9`. <!-- docs-check: ignore -->'
expect_exit "a marked line is skipped" 0 gate
expect_contains "a marked line is not counted" "$WORK/out" "citations ok: 0 verified, 0 skipped"
expect_empty "a marked line is not a defect" "$WORK/err"

# ---------------------------------------------------------------- the summary
summary
