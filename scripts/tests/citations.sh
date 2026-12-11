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
# asserted exactly. The gate's verdicts are 0 and 1; the only other exit is 2, for an argument it does
# not know, which is a usage error and never means "citations are fine".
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

# The counterpart of `expect_contains`: a line the gate must *not* print, so "it reported nothing" is
# asserted instead of being read into an empty file.
expect_not_contains() {
  local label=$1 file=$2 needle=$3
  if grep -Fq -- "$needle" "$file" 2>/dev/null; then
    fail "$label («$needle» is in $file)"
    sed 's/^/      /' "$file" >&2
  else pass "$label"; fi
}

# The default output is what `scripts/check.sh` and the CI step consume, so it is compared whole: a
# measurement line leaking onto stdout without `--symbols` would be a change in the interface, not a
# cosmetic difference.
expect_stdout_is() {
  local label=$1 want=$2
  if diff -u <(printf '%s\n' "$want") "$WORK/out" >"$WORK/diff" 2>&1; then pass "$label"; else
    fail "$label (stdout is not exactly the expected line)"
    sed 's/^/      /' "$WORK/diff" >&2
  fi
}

# The gate reads the tree it is run from, so the fixture is the working directory. Its flags are
# passed through: `--symbols` and `--symbols-strict` are the two the symbol measure reads.
gate() {
  ( cd "$MAIN" && ./scripts/check-citations.sh "$@" )
}

# A repository-shaped tree: the gate, a three-line C-like file, a four-line one that only the crate's
# own path names, a four-line file that carries identifiers a page can name beside the number
# (`symbols.rs`), a root file a page may name without its directory (`justfile`), three files that share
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
  # Line 2 carries `open_document` and not `read_dir_sorted`; line 3 carries `read_dir_sorted`. The
  # symbol cases cite one name at the other line, which is the difference the measure has to tell apart.
  printf '// fixture\nfn open_document(store: &Store) {}\nfn read_dir_sorted(path: &Path) {}\nstruct Board;\n' \
    >"$MAIN/src/symbols.rs"
  printf 'x\n' >"$MAIN/src/util.rs"
  printf 'x\n' >"$MAIN/other/src/util.rs"
  printf 'x\n' >"$MAIN/other/document.rs"
  printf 'recipe:\n\tpnpm tauri dev\n' >"$MAIN/justfile"
  # A second file of the same name in a subdirectory: the root one is still the one a bare name means.
  printf 'old recipe:\n' >"$MAIN/prev/justfile"
  # Three files the skip rules need: an axis label a page may name beside a number (`Y` is on line 2), a
  # component named after its own file, and a struct whose field sits on a line of the range a page
  # cites instead of on its first line.
  printf 'X axis\nY axis\n' >"$MAIN/src/axes.rs"
  printf '<script>let ViewportHud = 1;</script>\n' >"$MAIN/src/ViewportHud.svelte"
  printf 'pub struct Board {\n    pub geometry: Option<u8>,\n    pub flat_diameter: f64,\n    pub width: f64,\n}\n' \
    >"$MAIN/src/board.rs"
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

# ---------------------------------------------------------------- the symbol measure
# A page that names a symbol beside the number claims more than "the line exists": that the line is
# about that name. `--symbols` measures that claim and exits 0 whatever it finds, so the shape can be
# judged on the real pages before anything fails on it; `--symbols-strict` is the same pass as a defect.
# Neither runs without its flag, which the default-output case at the end of this block proves.
build_fixture
page 'Nombrado: `open_document` (`src/symbols.rs:2`).'
expect_exit "--symbols passes when the cited line carries the symbol" 0 gate --symbols
expect_contains "the matched citation is counted" "$WORK/out" \
  "symbols: 1 matched, 0 not-in-line, 0 no-symbol"
expect_contains "the measure says it does not fail" "$WORK/out" \
  "measurement only: it reports, it does not fail"
expect_not_contains "a match prints no symbol-miss" "$WORK/out" "symbol-miss"
expect_empty "a match is not a defect" "$WORK/err"
expect_exit "--symbols-strict passes when the symbol is in the line" 0 gate --symbols-strict
expect_contains "a strict pass with no miss says it has nothing to fail" "$WORK/out" \
  "symbols: 1 matched, 0 not-in-line, 0 no-symbol — strict: no miss(es), nothing to fail"

# A symbol the page names beside the number, on a line that does not carry it: the measure reports it
# and keeps exiting 0, because the false-positive rate of the shape is the open question.
build_fixture
page 'Desplazado: `read_dir_sorted` (`src/symbols.rs:2`).'
expect_exit "a symbol the cited line does not carry does not fail the measure" 0 gate --symbols
expect_contains "the miss is counted apart from the matches" "$WORK/out" \
  "symbols: 0 matched, 1 not-in-line, 0 no-symbol"
expect_contains "the miss names the page, the symbol and the line" "$WORK/out" \
  "symbol-miss  docs/page.md:1  read_dir_sorted → src/symbols.rs:2"
expect_empty "the measure prints no defect" "$WORK/err"

# The strict flag is the same pass turned into a defect: it is the gate, wired into `scripts/check.sh`
# and into both cheap jobs of the workflow. The claims it cannot pair are recorded by the page itself
# with the narrow marker tested at the end of this block.
build_fixture
page 'Desplazado: `read_dir_sorted` (`src/symbols.rs:2`).'
expect_exit "--symbols-strict fails on the miss" 1 gate --symbols-strict
expect_contains "the strict line says the misses are defects" "$WORK/out" \
  "symbols: 0 matched, 1 not-in-line, 0 no-symbol — strict: 1 miss(es) are defects"
expect_contains "strict prints the same miss line" "$WORK/out" \
  "symbol-miss  docs/page.md:1  read_dir_sorted → src/symbols.rs:2"

# A citation the page writes with no name beside the number is counted in its own class: the measure has
# to say how much of the repository it can even look at, or "N matched" would be read as "N citations
# checked against their sentence".
build_fixture
page 'Sin nombre: `src/symbols.rs:2`.'
expect_exit "a citation with no symbol beside it does not fail" 0 gate --symbols
expect_contains "a citation with no symbol is counted as such" "$WORK/out" \
  "symbols: 0 matched, 0 not-in-line, 1 no-symbol"
expect_not_contains "a no-symbol citation prints no miss" "$WORK/out" "symbol-miss"
expect_empty "a no-symbol citation is not a defect" "$WORK/err"

# Only a name that looks like an identifier is compared. A crate in kebab-case, a prose word set in code
# style and the call syntax `read_dir_sorted()` are the page's own words, not its claim about the line,
# so they leave the citation `no-symbol` instead of manufacturing a miss.
build_fixture
page 'Crate: `cam-units` (`src/symbols.rs:2`) y prosa `read_dir_sorted` y luego `src/symbols.rs:2`.'
expect_exit "a non-identifier beside the number does not fail" 0 gate --symbols
expect_contains "a kebab-case crate name and prose between the spans are no symbol" "$WORK/out" \
  "symbols: 0 matched, 0 not-in-line, 2 no-symbol"
expect_not_contains "a non-identifier prints no miss" "$WORK/out" "symbol-miss"

# A page names an identifier with its qualification and the line writes only the member: the last `::`
# segment is compared as well as the whole path, because `Failure::input` over `pub fn input` is exactly
# what the pages mean. This is the largest single class of false positive the measurement found.
build_fixture
page 'Cualificado: `Store::open_document` (`src/symbols.rs:2`).'
expect_exit "a qualified name matches its line's bare member" 0 gate --symbols
expect_contains "the qualified name is counted as matched" "$WORK/out" \
  "symbols: 1 matched, 0 not-in-line, 0 no-symbol"
expect_not_contains "a matched qualified name prints no miss" "$WORK/out" "symbol-miss"

# And the last segment is not a wildcard: a name whose member is not on the line is still a miss, and the
# miss quotes the name as the page wrote it.
build_fixture
page 'Cualificado y ausente: `Board::read_dir_sorted` (`src/symbols.rs:2`).'
expect_exit "a qualified name whose member is absent is still a miss" 0 gate --symbols
expect_contains "the qualified miss is counted" "$WORK/out" \
  "symbols: 0 matched, 1 not-in-line, 0 no-symbol"
expect_contains "the qualified miss quotes the whole name" "$WORK/out" \
  "symbol-miss  docs/page.md:1  Board::read_dir_sorted → src/symbols.rs:2"
expect_empty "a qualified miss is not a defect in the measure" "$WORK/err"

# A range is read whole: the identifier may sit on any line of it, which is how `Document::validate`
# over a span of an impl block is meant to be judged. `read_dir_sorted` is on the second line here.
build_fixture
page 'Rango: `read_dir_sorted` (`src/symbols.rs:2-3`).'
expect_exit "a range whose symbol is deeper inside it passes" 0 gate --symbols
expect_contains "the range is judged over all its lines" "$WORK/out" \
  "symbols: 1 matched, 0 not-in-line, 0 no-symbol"
expect_not_contains "a range that carries the symbol prints no miss" "$WORK/out" "symbol-miss"

# The range is still a bound, not the whole file: `Board` is on line 4 and the citation ends at 3, so it
# misses, and the miss line names the range that was read instead of only its first line.
build_fixture
page 'Rango corto: `Board` (`src/symbols.rs:2-3`).'
expect_exit "a symbol outside the cited range is a miss" 0 gate --symbols
expect_contains "the out-of-range symbol is counted as a miss" "$WORK/out" \
  "symbols: 0 matched, 1 not-in-line, 0 no-symbol"
expect_contains "the miss names the range it read" "$WORK/out" \
  "symbol-miss  docs/page.md:1  Board → src/symbols.rs:2-3"

# Without either flag the gate is the gate it was: on the fixture that misses under `--symbols`, the
# default run prints today's one summary line and nothing else, and exits 0.
build_fixture
page 'Desplazado: `read_dir_sorted` (`src/symbols.rs:2`).'
expect_exit "the default gate passes the fixture that misses under --symbols" 0 gate
expect_stdout_is "the default run prints today's summary and nothing more" \
  "citations ok: 1 verified, 0 skipped (0 bare with no anchor, 0 ambiguous, 0 unanchored), 1 file(s) judged, 0 excluded (odd/, docs/old/) — paths and line numbers only, not what the lines say"
expect_empty "the default run prints no defect" "$WORK/err"

# A flag that exists to fail a tree must not swallow a typo of itself: `--symbol-strict` would
# otherwise run the plain gate, print `citations ok` and exit 0 on a page full of misses.
build_fixture
page 'Desplazado: `read_dir_sorted` (`src/symbols.rs:2`).'
expect_exit "an unknown flag is a usage error, not a verdict" 2 gate --symbol-strict
expect_contains "the usage error names the argument it did not understand" "$WORK/err" \
  "check-citations: unknown argument \`--symbol-strict\`"
expect_contains "the usage error names the flags the gate knows" "$WORK/err" \
  "usage: scripts/check-citations.sh [--symbols | --symbols-strict]"
expect_empty "a usage error prints nothing on stdout" "$WORK/out"

# The printed list is deduplicated (one line per distinct page line, name and cited span) while the
# counts are per citation, so the truncation note has to count the list it is talking about: 22 claims,
# one of them written twice on its page line, is 21 distinct miss lines and "showing 20 of 21". The
# default run on the same fixture is the outside view of the gating: the symbol machinery leaves no
# trace at all when neither flag is given.
build_fixture
{
  printf 'M1: `Board` (`src/lib.rs:1`) y otra vez `Board` (`src/lib.rs:1`).\n'
  for i in $(seq 2 21); do printf 'M%s: `Board` (`src/lib.rs:1`).\n' "$i"; done
} >"$DOC"
expect_exit "a page of misses passes the measure" 0 gate --symbols
expect_contains "every claim is counted, duplicates included" "$WORK/out" \
  "symbols: 0 matched, 22 not-in-line, 0 no-symbol"
expect_contains "the truncation note counts the lines it prints" "$WORK/out" \
  "(showing 20 of 21)"
expect_not_contains "the note never offers a total above the distinct misses" "$WORK/out" \
  "(showing 20 of 22)"
if [ "$(grep -c '^symbol-miss' "$WORK/out")" -eq 20 ]; then
  pass "the cap prints 20 miss lines"
else
  fail "the cap does not print 20 miss lines ($(grep -c '^symbol-miss' "$WORK/out") printed)"
fi
expect_empty "a page of misses is not a defect in the measure" "$WORK/err"
expect_exit "the same page passes the default gate" 0 gate
expect_stdout_is "the default gate prints the summary and no trace of the measure" \
  "citations ok: 22 verified, 0 skipped (0 bare with no anchor, 0 ambiguous, 0 unanchored), 1 file(s) judged, 0 excluded (odd/, docs/old/) — paths and line numbers only, not what the lines say"
expect_empty "the default gate prints no defect either" "$WORK/err"

# ---------------------------------------------------------------- the shapes the pairing must not guess
# Some pages put a name and a number next to each other without pairing them, and the pass cannot read
# which number the name claims. Those shapes are skipped as `no-symbol` instead of being reported as a
# miss the measure cannot justify. Each case names a symbol its cited line really carries, so what it
# proves is the *pairing*: before the rule the first four counted as `matched`. The prose mention was
# skipped already, and its case pins where that boundary lies, which is where the residue stays.
#
# A page that lists names and then numbers pairs them by order, and the name the pass finds beside the
# first number belongs to another one of the list: `alpha_name`, `open_document` (`src/symbols.rs:2`,
# `:3`) says nothing about line 2.
build_fixture
page 'Lista de nombres: `alpha_name`, `open_document` (`src/symbols.rs:2`, `:3`).'
expect_exit "a names-then-numbers list does not fail the measure" 0 gate --symbols
expect_contains "a name in a run beside a run of numbers is not compared" "$WORK/out" \
  "symbols: 0 matched, 0 not-in-line, 2 no-symbol"
expect_not_contains "the skipped list prints no miss" "$WORK/out" "symbol-miss"
expect_empty "a skipped list is not a defect" "$WORK/err"

# The same list wrapped over two lines, which is how the pages write a long enumeration: the name opens
# the second line, so the run it belongs to ends the line above.
build_fixture
printf 'Lista: `alpha_name`, `undo_name` /\n`open_document` (`src/symbols.rs:2`, `:3`).\n' >"$DOC"
expect_exit "a wrapped names-then-numbers list does not fail the measure" 0 gate --symbols
expect_contains "a name opening the second line joins the run above it" "$WORK/out" \
  "symbols: 0 matched, 0 not-in-line, 2 no-symbol"
expect_not_contains "the wrapped list prints no miss" "$WORK/out" "symbol-miss"
expect_empty "a wrapped list is not a defect" "$WORK/err"

# A name that is the cited file's own name is a reference to the file, not a claim about a line of it:
# `ViewportHud` over `ViewportHud.svelte`. The file is named after the component and its body has no
# reason to write the word again, so the line cannot be asked to carry it.
build_fixture
page 'Componente: `ViewportHud` (`src/ViewportHud.svelte:1`).'
expect_exit "a component name beside its own file does not fail the measure" 0 gate --symbols
expect_contains "a name equal to the cited file's stem is not compared" "$WORK/out" \
  "symbols: 0 matched, 0 not-in-line, 1 no-symbol"
expect_not_contains "the file reference prints no miss" "$WORK/out" "symbol-miss"
expect_empty "the file reference is not a defect" "$WORK/err"

# A one-character span is an axis label or a table cell — `X`, `Y` — not an identifier a page claims a
# line for, even where the line happens to carry the letter.
build_fixture
page 'Etiqueta: `Y` (`src/axes.rs:2`).'
expect_exit "a one-character span does not fail the measure" 0 gate --symbols
expect_contains "a one-character span is not compared" "$WORK/out" \
  "symbols: 0 matched, 0 not-in-line, 1 no-symbol"
expect_not_contains "the axis label prints no miss" "$WORK/out" "symbol-miss"
expect_empty "the axis label is not a defect" "$WORK/err"

# A prose mention is skipped rather than guessed: the name sits in the sentence but not beside the
# number, so nothing says which line the sentence means. `board_geometry` (`workbench.svelte.ts:218`)
# and `Path` (`src-tauri/src/lib.rs:938`) are this shape in the real pages, and the measure cannot tell
# them from a claim — which is why a person has to read them, and why the page that has read one says
# so on the line with `citations-check: no-symbol` (the block below this one).
build_fixture
page 'La función `open_document` es la que lee el fichero (`src/symbols.rs:2`).'
expect_exit "a prose mention does not fail the measure" 0 gate --symbols
expect_contains "a name separated from its number by prose is not compared" "$WORK/out" \
  "symbols: 0 matched, 0 not-in-line, 1 no-symbol"
expect_empty "a prose mention is not a defect" "$WORK/err"

# ---------------------------------------------------------------- the narrow marker
# A page can say on the line that its number is right and the pairing is not knowable:
# `citations-check: no-symbol`. It is the narrow counterpart of `docs-check: ignore`, which stops the
# line from being read at all: this one speaks only to the symbol pass, so the citation is still
# verified, still fails past EOF, and only the name beside the number stops being compared. It exists
# for the name the pass cannot pair — a signature in a table cell, the type of an error a line reports
# — and the page, not the script, is where that judgement belongs.
build_fixture
page 'Desplazado: `read_dir_sorted` (`src/symbols.rs:2`). <!-- citations-check: no-symbol -->'
expect_exit "a no-symbol mark clears a symbol miss" 0 gate --symbols-strict
expect_contains "the marked claim is counted as no-symbol" "$WORK/out" \
  "symbols: 0 matched, 0 not-in-line, 1 no-symbol — strict: no miss(es), nothing to fail"
expect_not_contains "the marked claim prints no miss" "$WORK/out" "symbol-miss"
expect_empty "the marked claim is not a defect" "$WORK/err"

# The mark buys the symbol claim and nothing else: the citation on the marked line is still read, so a
# number the file does not reach is still the defect it would be without the mark. The gate prints
# exactly two stderr lines here: the `line …` defect, naming the page line and the file line it could not
# reach, and the `N defect(s) in citations (…)` summary that counts it. Both are asserted, so a case
# that lost either one, or that grew a third, fails.
build_fixture
page 'Pasado el final: `read_dir_sorted` (`src/symbols.rs:9`). <!-- citations-check: no-symbol -->'
expect_exit "a no-symbol mark does not stop the line check" 1 gate --symbols-strict
expect_contains "the marked line is still checked against its file" "$WORK/err" \
  "line  docs/page.md:1  \`src/symbols.rs:9\` line 9 is past EOF (the file has 4 lines)"
expect_contains "the marked line's defect is the one the summary counts" "$WORK/err" \
  "1 defect(s) in citations (0 verified, 0 skipped (0 bare with no anchor, 0 ambiguous, 0 unanchored), 1 file(s) judged, 0 excluded)"
expect_err_lines "the marked line prints the defect and the summary, and nothing else" 2

# The mark is the line's, not the page's: the unmarked line beside it is judged exactly as before.
build_fixture
{
  printf 'Sin marca: `read_dir_sorted` (`src/symbols.rs:2`).\n'
  printf 'Con marca: `Board` (`src/symbols.rs:2`). <!-- citations-check: no-symbol -->\n'
} >"$DOC"
expect_exit "a line without the mark still fails beside a marked one" 1 gate --symbols-strict
expect_contains "the unmarked line is still a miss" "$WORK/out" \
  "symbol-miss  docs/page.md:1  read_dir_sorted → src/symbols.rs:2"
expect_contains "the marked line beside it is counted as no-symbol" "$WORK/out" \
  "symbols: 0 matched, 1 not-in-line, 1 no-symbol — strict: 1 miss(es) are defects"
expect_not_contains "the marked line prints no miss of its own" "$WORK/out" \
  "symbol-miss  docs/page.md:2"

# The shapes that must keep matching, one per kind, so a later skip cannot swallow them: a function
# definition beside its line, a struct field inside a cited range (the range is read whole and the field
# is not on its first line) and a qualified name whose line writes only the member.
build_fixture
page 'Definición: `open_document` (`src/symbols.rs:2`).'
expect_exit "a function definition beside its line still passes" 0 gate --symbols
expect_contains "a function definition is still matched" "$WORK/out" \
  "symbols: 1 matched, 0 not-in-line, 0 no-symbol"
expect_not_contains "a function definition prints no miss" "$WORK/out" "symbol-miss"

build_fixture
page 'Campo: `flat_diameter` (`src/board.rs:1-4`).'
expect_exit "a field inside a cited range still passes" 0 gate --symbols
expect_contains "a field inside a range is still matched" "$WORK/out" \
  "symbols: 1 matched, 0 not-in-line, 0 no-symbol"

build_fixture
page 'Cualificado: `Store::open_document` (`src/symbols.rs:2`).'
expect_exit "a qualified name still passes" 0 gate --symbols
expect_contains "a qualified name is still matched" "$WORK/out" \
  "symbols: 1 matched, 0 not-in-line, 0 no-symbol"

# The skips move no defect line: `--symbols-strict` still fails on the miss and still passes over the
# shapes this unit taught the pass to leave alone.
build_fixture
page 'Etiqueta: `Y` (`src/axes.rs:2`) y desplazado `read_dir_sorted` (`src/symbols.rs:2`).'
expect_exit "strict still fails only on the miss" 1 gate --symbols-strict
expect_contains "the skipped shape is counted, not failed" "$WORK/out" \
  "symbols: 0 matched, 1 not-in-line, 1 no-symbol — strict: 1 miss(es) are defects"
expect_contains "strict prints the miss it fails on" "$WORK/out" \
  "symbol-miss  docs/page.md:1  read_dir_sorted → src/symbols.rs:2"

# ---------------------------------------------------------------- the summary
summary
