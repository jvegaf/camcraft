#!/usr/bin/env bash
# Fails when a debt marker sits in a tracked source file without a row in `odd/debts.md` that names it
# by id, when a row of that registry loses one of its seven cells or repeats an id, and when a row
# marked `pagada` still has its marker alive in the tree.
#
# The registry states its own form (`odd/debts.md` §Forma) and says a checker consumes it "sin leer
# prosa". This is that checker, and it implements exactly what the form publishes: a row starts with
# `| DEBT-` and carries seven non-empty cells — id, class, cause, size, evidence, where it is paid and
# state — none of them a `—`; the class is one of the four and the state one of the two; the id is
# `DEBT-` plus three digits, unique in the file, never renumbered. Nothing else in the file is a row,
# which is why the form's own table does not trip it.
#
# A marker is one of the four words the registry names, and it is a marker only where a comment can
# start — `#`, `//`, `/*` or `<!--`. Two readings follow from that, and both are the registry's own:
#   * a word inside a string literal is data the program matches or prints, not a claim on the code.
#     The registry measured exactly that shape as the only occurrences the tree had when the gate was
#     written (`scripts/tests/ui-review-svelte.sh:438-441`), and those two lines are not this gate's to
#     edit, so the reading is also the only one that lets the gate be born green.
#   * a line carrying `debts-check: ignore` is not read at all, the same escape `scripts/check-docs.sh`
#     gives a document that quotes a citation on purpose: this gate needs it because its own source and
#     its own tests have to name the marker words to define them, and a comment is the only place a
#     shell script can do that. The four words are TODO, FIXME, XXX and HACK. debts-check: ignore
#
# The marker's binding is the id in parentheses immediately after it, `(DEBT-NNN)`, and that is what
# attaches the marker to its row. A marker with no id, or with an id no row carries, is a debt nobody
# wrote down — which is the whole point of S4a. A marker whose id belongs to a `pagada` row is S4c:
# paying a debt means removing its marker.
#
# The files read are the ones the registry publishes — `*.rs`, `*.ts`, `*.js`, `*.svelte`, `*.css`,
# `*.sh`, `*.yml`, `*.toml` — and only the tracked ones, because an untracked draft is nobody's debt
# yet. That list is the form's, not this script's: a marker in `*.py`, `*.yaml` or `*.md` is prose by
# the registry's own decision, and widening it here would make the gate disagree with what it points
# at.
#
# Two things the registry requires that this gate does NOT judge, said out loud instead of pretended:
# the commit where each row's evidence was measured, and the prose of a cell. The first is a
# `git cat-file` away, but CI checks out a shallow clone (`actions/checkout@v4` with its default
# depth), so a commit that cannot be resolved there says nothing about the registry; the second needs
# a reader. What it does judge is the part of a row's evidence that can be checked cheaply and that no
# other gate covers: the `path:line` citations. `scripts/check-citations.sh` excludes `odd/` as a
# record (`scripts/check-citations.sh:174`), so the registry's own evidence is otherwise unguarded, and
# a `path:line` that no longer resolves is exactly the drift that gate catches everywhere else. A
# citation resolves from the repository root as a regular file, with every cited line inside it. An
# evidence cell that carries no citation at all is not a defect here — telling a command from prose is
# a reader's job — so what this gate promises is every citation the cell does carry, not that the cell
# is evidence.
#
# Output follows `scripts/check-gaps-states.sh`: one defect per line on stderr as
# `<rule>  <where>  <detail>`, ordered by file, then line, then rule, plus a final summary, and exit 1.
# With no defect it prints `debts ok: <r> row(s), <m> marker(s), <c> evidence citation(s)` on stdout
# and exits 0. There is no third verdict: an unreadable registry or an unreadable file is a defect, not
# a crash. Standard library only, like `check-docs.sh`, so CI needs no toolchain.
set -euo pipefail
cd "$(dirname "$0")/.."

python3 - <<'PY'
import re
import subprocess
import sys
from pathlib import Path, PurePosixPath

ROOT = Path.cwd()
REGISTRY = "odd/debts.md"
CELLS = 7
NAMES = ("id", "clase", "qué la produce", "tamaño", "evidencia", "se paga en", "estado")
CLASSES = ("1", "2", "3", "4")
STATES = ("abierta", "pagada")
# Every dash the published placeholder could be written with. `—` is the registry's; the other two are
# what a hand-typed placeholder becomes, and all three mean "nothing here".
DASHES = ("—", "–", "-")
ID = re.compile(r"^DEBT-\d{3}$")
# The four markers, whole words: `DATABASE` and `TODOX` are not markers, and the list is the form's.
MARKER = re.compile(r"(?<![A-Za-z0-9_])(TODO|FIXME|XXX|HACK)(?![A-Za-z0-9_])")
# The binding: an id in parentheses immediately after the marker, nothing between them.
BIND = re.compile(r"^\((DEBT-\d{3})\)")
# Where a comment can start, in the eight languages the form lists. `<!--` is `*.svelte`, and `/**` is
# covered by `/*`.
COMMENT = ("#", "//", "/*", "<!--")
SKIP = "debts-check: ignore"
# The tracked files the form makes code, by the extensions it publishes.
CODE = ("*.rs", "*.ts", "*.js", "*.svelte", "*.css", "*.sh", "*.yml", "*.toml")
SPAN = re.compile(r"`([^`\n]+)`")
CITE = re.compile(r"^(\S*?):(\d+)(?:-(\d+))?$")
LIFETIME = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*")


def closes_on_line(line, at):
    """Whether the `'` at `at` closes again on this line, which is one of the two things that make it
    a string rather than a Rust lifetime."""
    at += 1
    while at < len(line):
        if line[at] == "\\":
            at += 2
            continue
        if line[at] == "'":
            return True
        at += 1
    return False


def lifetime(line, at):
    """Whether the `'` at `at` opens a Rust lifetime (`'a`) instead of a string.

    `'` quotes a string in bash and a char in Rust, and it also names a lifetime. What separates them
    is what follows: a lifetime is an identifier that no quote of its own closes, so `<'a>` and `&'a
    u8` stay code while `'text'` opens a string. Reading a lifetime as a string would hide a trailing
    comment; reading it as code cannot hide a marker, it can only report one the line did not mean.
    """
    match = LIFETIME.match(line[at + 1:])
    return bool(match) and line[at + 1 + match.end():at + 2 + match.end()] != "'"


def comment_start(line):
    """Where a comment starts on this line, or `None` when the line carries no comment.

    Quotes are tracked so that a marker inside a string is not read as a comment. Single quotes count
    only when they close on the same line and do not name a lifetime (see `lifetime`); a backslash
    escapes the next character inside a double or single quoted string, which is what bash and Rust
    both do.
    """
    quote = None
    at = 0
    while at < len(line):
        char = line[at]
        if quote is not None:
            if char == "\\" and quote != "'":
                at += 2
                continue
            if char == quote:
                quote = None
            at += 1
            continue
        if char == '"' or (char == "'" and closes_on_line(line, at) and not lifetime(line, at)):
            quote = char
            at += 1
            continue
        for opener in COMMENT:
            if line.startswith(opener, at):
                return at
        at += 1
    return None


def tracked():
    """The tracked files, or `None` when git could not answer."""
    try:
        listing = subprocess.run(["git", "ls-files", "-z"], capture_output=True, text=True, check=True)
    except (OSError, subprocess.CalledProcessError):
        return None
    return [name for name in listing.stdout.split("\0") if name]


def is_code(name):
    return any(name.endswith(pattern[1:]) for pattern in CODE)


_line_counts = {}


def line_count(name):
    """How many lines the file has, or `None` when it cannot be read. Read once per file."""
    if name not in _line_counts:
        try:
            text = (ROOT / name).read_text(encoding="utf-8", errors="replace")
        except OSError:
            _line_counts[name] = None
        else:
            _line_counts[name] = len(text.splitlines())
    return _line_counts[name]


def cells_of(text):
    """The cells of a `| DEBT-…` line, with the outer pipes and the padding removed."""
    body = text.strip()
    if body.startswith("|"):
        body = body[1:]
    if body.endswith("|"):
        body = body[:-1]
    return [cell.strip() for cell in body.split("|")]


def evidence_citations(evidence, where):
    """`(defects, checked)` for the `path:line` citations an evidence cell carries.

    A path resolves from the repository root, like every other citation in this repository, and the
    line — or every line of a range — has to exist inside it. A file the tree does not have, a
    directory, a path that leaves the root and a line past EOF are the four ways this fails; a span
    with no line number is not a citation and is not read.
    """
    defects = []
    checked = 0
    for span in SPAN.findall(evidence):
        span = span.strip()
        match = CITE.match(span)
        if match is None:
            continue
        checked += 1
        rel = match.group(1)
        path = PurePosixPath(rel)
        if path.is_absolute() or ".." in path.parts:
            defects.append(("citation", where, f"`{span}` is not a path from the repository root"))
            continue
        if not (ROOT / rel).exists():
            defects.append(("citation", where, f"`{span}` does not resolve from the repository root"))
            continue
        if not (ROOT / rel).is_file():
            defects.append(("citation", where, f"`{span}` resolves to a directory, not a file"))
            continue
        total = line_count(rel)
        if total is None:
            defects.append(("citation", where, f"`{span}` could not be read, so its line was not checked"))
            continue
        first = int(match.group(2))
        last = int(match.group(3)) if match.group(3) is not None else first
        if first < 1:
            defects.append(("line", where, f"`{span}` line 0 is out of range (the file has {total} lines)"))
        elif last < first:
            defects.append(("line", where, f"`{span}` the range is inverted ({first} > {last})"))
        elif last > total:
            defects.append(("line", where, f"`{span}` is past EOF (the file has {total} lines)"))
    return defects, checked


def read_registry():
    """`(rows, defects, checked, count)`; a row is `(id, state)`, kept once per id.

    A row that does not parse as seven cells is a defect and is not a row: the id it would have carried
    is then one no row carries, so a marker naming it is reported as unregistered instead of being
    silently accepted by a row nobody could read. A repeated id is the first row plus a defect — the
    repeat does not get to change what the id means, or one broken line would rewrite the state of a
    row that is intact.
    """
    try:
        text = (ROOT / REGISTRY).read_text(encoding="utf-8")
    except FileNotFoundError:
        return None, [("missing", REGISTRY, "the registry does not exist")], 0, 0
    except (OSError, UnicodeDecodeError) as exc:
        return None, [("missing", REGISTRY, f"the registry is unreadable ({exc.__class__.__name__})")], 0, 0

    defects = []
    rows = []
    seen = {}
    checked = 0
    count = 0
    for number, text_line in enumerate(text.splitlines(), start=1):
        if not text_line.startswith("| DEBT-"):
            continue
        where = f"{REGISTRY}:{number}"
        cells = cells_of(text_line)
        count += 1
        if len(cells) != CELLS:
            defects.append(("cells", where, f"expected {CELLS} cells, found {len(cells)}"))
            continue
        for index, cell in enumerate(cells):
            if not cell:
                defects.append(("empty", where, f"cell «{NAMES[index]}» is empty"))
            elif cell in DASHES:
                defects.append(("dash", where,
                                f"cell «{NAMES[index]}» is «{cell}», a placeholder is not a value"))
        if not ID.match(cells[0]):
            defects.append(("id", where, f"«{cells[0]}» is not DEBT- and three digits"))
        if cells[0] in seen:
            defects.append(("duplicate", where, f"{cells[0]} already has a row at line {seen[cells[0]]}"))
        else:
            seen[cells[0]] = number
            rows.append((cells[0], cells[CELLS - 1]))
        if cells[1] not in CLASSES:
            defects.append(("class", where, f"«{cells[1]}» is not one of the four classes (1, 2, 3, 4)"))
        if cells[CELLS - 1] not in STATES:
            defects.append(("state", where,
                            f"«{cells[CELLS - 1]}» is not one of the two states (abierta, pagada)"))
        citation_defects, citation_count = evidence_citations(cells[4], where)
        defects.extend(citation_defects)
        checked += citation_count
    return rows, defects, checked, count


def read_markers(names):
    """`(markers, defects)`; a marker is `(where, token, id or None)`."""
    defects = []
    markers = []
    for name in names:
        if not is_code(name) or not (ROOT / name).is_file():
            continue
        try:
            text = (ROOT / name).read_text(encoding="utf-8", errors="replace")
        except OSError:
            defects.append(("missing", name, "the file is tracked but could not be read"))
            continue
        for number, text_line in enumerate(text.splitlines(), start=1):
            if SKIP in text_line:
                continue
            start = comment_start(text_line)
            if start is None:
                continue
            for match in MARKER.finditer(text_line, start):
                bound = BIND.match(text_line[match.end():])
                markers.append((f"{name}:{number}", match.group(1), bound.group(1) if bound else None))
    return markers, defects


def defect_key(defect):
    """Order the list the way a reader opens the files: file, then line, then rule."""
    rule, where, detail = defect
    path, _, number = where.rpartition(":")
    return (path or where, int(number) if number.isdigit() else 0, rule, detail)


def main():
    names = tracked()
    if names is None:
        print("missing  .  `git ls-files` failed, so no tracked file was read", file=sys.stderr)
        print(f"1 defect(s) in {REGISTRY} and the tracked tree", file=sys.stderr)
        return 1

    rows, defects, citations, count = read_registry()
    if rows is None:
        # The registry could not be read, so no marker can be judged against it: reporting the missing
        # file and then every marker in the tree as unregistered would be several copies of one cause.
        for rule, where, detail in sorted(defects, key=defect_key):
            print(f"{rule}  {where}  {detail}", file=sys.stderr)
        print(f"{len(defects)} defect(s) in {REGISTRY} and the tracked tree", file=sys.stderr)
        return 1

    markers, marker_defects = read_markers(names)
    defects.extend(marker_defects)

    paid = {row[0] for row in rows if row[1] == "pagada"}
    known = {row[0] for row in rows}
    for where, token, bound in markers:
        if bound is None:
            defects.append(("unregistered", where, f"«{token}» names no DEBT id"))
        elif bound not in known:
            defects.append(("unregistered", where, f"{bound} names no row in {REGISTRY}"))
        elif bound in paid:
            defects.append(("paid", where, f"{bound} is pagada and its marker is still in the tree"))

    if defects:
        for rule, where, detail in sorted(defects, key=defect_key):
            print(f"{rule}  {where}  {detail}", file=sys.stderr)
        print(f"{len(defects)} defect(s) in {REGISTRY} and the tracked tree", file=sys.stderr)
        return 1
    print(f"debts ok: {count} row(s), {len(markers)} marker(s), {citations} evidence citation(s)")
    return 0


try:
    status = main()
except Exception as exc:  # an interpreter failure is not a gate verdict, and there is no third code
    print(f"missing  {REGISTRY}  the gate could not read the registry "
          f"({exc.__class__.__name__}: {exc})", file=sys.stderr)
    print(f"1 defect(s) in {REGISTRY} and the tracked tree", file=sys.stderr)
    status = 1
sys.exit(status)
PY
